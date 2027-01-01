pub use gtk::{Image, glib::BoxedAnyObject};
use gtk::{
    Label, ListItem, SignalListItemFactory,
    gio::ListStore,
    glib::{SignalHandlerId, object::Cast},
    prelude::{BoxExt, ListItemExt, WidgetExt},
};
use libadwaita::{
    ComboRow,
    prelude::{ComboRowExt, PreferencesRowExt},
};
use std::rc::Rc;
use tracing::error;

#[derive(Debug, Clone)]
pub struct ComboRowItem {
    pub id: String,
    pub label: String,
    pub icon: Option<Image>,
    pub is_selectable: bool,
    pub boxed_any: Option<BoxedAnyObject>,
}

pub struct ComboRowApp {
    pub list: Vec<ComboRowItem>,
    combo_row: ComboRow,
    title: String,
}

#[allow(unused)]
impl ComboRowApp {
    pub fn new(title: &str, subtitle: &str, list: Vec<ComboRowItem>) -> Rc<Self> {
        // Some weird factory setup where the list calls factory methods...
        // First create all data structures, then set data from ListStore.
        // Why is this so unnecessary complicated? ¯\_(ツ)_/¯
        // Let's re-implement it with with a sane interface.

        let list_store = ListStore::new::<BoxedAnyObject>();
        for item in &list {
            let boxed = BoxedAnyObject::new(item.clone());
            list_store.append(&boxed);
        }

        let factory = SignalListItemFactory::new();
        factory.connect_bind(|_, list_item| {
            let Some(list_item) = list_item.downcast_ref::<ListItem>() else {
                error!(?list_item, "Failed to downcast list item");
                return;
            };
            let Some(item_state_boxed) = list_item
                .item()
                .and_then(|item| item.downcast::<BoxedAnyObject>().ok())
            else {
                error!(?list_item, "Failed to downcast boxed list item");
                return;
            };

            let item_borrow = item_state_boxed.borrow::<ComboRowItem>();
            let box_container = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let label = Label::new(Some(&item_borrow.label));
            let icon = item_borrow.icon.as_ref().and_then(|image| {
                // Image is refcounted and causes issue when this function runs twice.
                // So clone the underlying data instead of the widget.
                match (image.paintable(), image.icon_name()) {
                    (Some(paintable), _) => Some(Image::from_paintable(Some(&paintable))),
                    (None, Some(icon_name)) => Some(Image::from_icon_name(&icon_name)),
                    (None, None) => None,
                }
            });

            if let Some(icon) = &icon {
                box_container.append(icon);
            }
            box_container.append(&label);

            if !item_borrow.is_selectable {
                icon.inspect(|icon| icon.add_css_class("error"));
                box_container.add_css_class("dimmed");
                list_item.set_activatable(false);
                list_item.set_selectable(false);
            }

            list_item.set_child(Some(&box_container));
        });

        let combo_row = ComboRow::builder()
            .title(title)
            .subtitle(subtitle)
            .model(&list_store)
            .factory(&factory)
            .build();

        Rc::new(Self {
            list,
            combo_row,
            title: title.to_string(),
        })
    }

    pub fn get_combo_row(self: &Rc<Self>) -> &ComboRow {
        &self.combo_row
    }

    pub fn get_selected(self: &Rc<Self>) -> Option<&ComboRowItem> {
        let index = self.combo_row.selected();
        if index == u32::MAX {
            return None;
        }
        self.list.get(index as usize)
    }

    pub fn get_item_by_id(self: &Rc<Self>, id: &str) -> Option<&ComboRowItem> {
        self.list
            .iter()
            .position(|item| item.id == id)
            .and_then(|position| self.list.get(position))
    }

    pub fn set_selected_by_id(self: &Rc<Self>, id: &str) {
        if let Some(position) = self.list.iter().position(|item| item.id == id)
            && let Ok(index) = u32::try_from(position)
        {
            self.combo_row.set_selected(index);
        } else {
            error!(id, "Failed to set select id ComboRow");
        }
    }

    pub fn set_selected_last(self: &Rc<Self>) {
        let last_index = self
            .list
            .len()
            .checked_sub(1)
            .and_then(|index| u32::try_from(index).ok());

        if let Some(index) = last_index {
            self.combo_row.set_selected(index);
        } else {
            error!("Failed to select last on ComboRow");
        }
    }

    pub fn connect_selected<F: Fn(&Self, &ComboRowItem) + 'static>(
        self: &Rc<Self>,
        f: F,
    ) -> SignalHandlerId {
        let self_clone = self.clone();

        self.combo_row
            .connect_selected_item_notify(move |_combo_row| {
                let selected_item = self_clone.get_selected();
                let Some(selected_item) = selected_item else {
                    return;
                };

                f(&self_clone, selected_item);
            })
    }

    pub fn set_validation(self: &Rc<Self>, valid: bool) {
        if valid {
            self.combo_row.remove_css_class("error");
            self.combo_row.set_title(&self.title);
        } else {
            self.combo_row.add_css_class("error");
            self.combo_row
                .set_title(&t!("forms.validation.empty", field = &self.title));
        }
    }
}
