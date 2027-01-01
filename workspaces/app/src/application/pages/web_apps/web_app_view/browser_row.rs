use super::form::FormField;
use crate::application::{
    App,
    ui::combo_row::{BoxedAnyObject, ComboRowApp, ComboRowItem, Image},
};
use anyhow::anyhow;
use common::{browsers::Browser, desktop_file::DesktopFile};
use std::rc::Rc;
use tracing::debug;

pub struct BrowserRow {
    pub combo_row_app: Rc<ComboRowApp>,
    desktop_file: Rc<DesktopFile>,
}

impl BrowserRow {
    pub fn new(desktop_file: &Rc<DesktopFile>, app: &Rc<App>) -> Rc<Self> {
        let mut browser_list = Vec::new();

        for browser in app.browser_configs.get_installed_browsers() {
            browser_list.push(ComboRowItem {
                id: browser.id.clone(),
                label: browser.get_name_with_installation(),
                icon: Some(browser.get_icon()),
                is_selectable: true,
                boxed_any: Some(BoxedAnyObject::new(browser.clone())),
            });
        }

        browser_list.push(ComboRowItem {
            id: "no_browser".to_string(),
            label: t!("web_apps.web_app_view.browser.no_browser").to_string(),
            icon: Some(Image::from_icon_name("dialog-warning-symbolic")),
            is_selectable: false,
            boxed_any: None,
        });

        let combo_row_app = ComboRowApp::new(
            &t!("web_apps.web_app_view.browser.title"),
            &t!("web_apps.web_app_view.browser.subtitle"),
            browser_list,
        );

        Rc::new(Self {
            combo_row_app,
            desktop_file: desktop_file.clone(),
        })
    }

    fn on_init(self: &Rc<Self>, web_app_view: &Rc<dyn super::WebAppViewShared>) {
        self.set_from_desktop_file(web_app_view);

        let self_clone = self.clone();
        let web_app_view_clone = web_app_view.clone();

        self.combo_row_app
            .connect_selected(move |_combo_row, _item| {
                self_clone.on_select(&web_app_view_clone);
            });
    }

    fn on_select(&self, web_app_view: &Rc<dyn super::WebAppViewShared>) {
        let Some(selected_item) = self.combo_row_app.get_selected() else {
            return;
        };
        let Some(ref boxed_any) = selected_item.boxed_any else {
            web_app_view.error_message(
                "Failed to save browser",
                Some(&anyhow!(
                    "Failed to get browser of selected item in browser_row"
                )),
            );
            return;
        };

        let browser = boxed_any.borrow::<Rc<Browser>>();
        self.desktop_file.set_browser(&browser);
    }

    fn set_from_desktop_file(&self, web_app_view: &Rc<dyn super::WebAppViewShared>) {
        if let Some(browser) = self.desktop_file.get_browser() {
            self.combo_row_app.set_selected_by_id(&browser.id);
            return;
        }

        if web_app_view.is_new()
            && let Some(item) = self.combo_row_app.list.first()
            && let Some(ref boxed_any) = item.boxed_any
        {
            // ComboRow has already selected the first item on load, so sync this if new.
            let browser = boxed_any.borrow::<Rc<Browser>>();
            self.desktop_file.set_browser(&browser);

            return;
        }

        self.combo_row_app.set_selected_last(); // No browser
    }

    fn on_reset(&self, web_app_view: &Rc<dyn super::WebAppViewShared>) {
        debug!("Resetting browser_row");

        self.set_from_desktop_file(web_app_view);
    }
}

impl FormField for BrowserRow {
    fn init(self: Rc<Self>, web_app_view: Rc<dyn super::WebAppViewShared>) {
        self.on_init(&web_app_view);
    }

    fn apply(self: Rc<Self>, web_app_view: Rc<dyn super::WebAppViewShared>) {
        self.on_select(&web_app_view);
    }

    fn touch(&self) {}

    fn reset(&self, web_app_view: Rc<dyn super::WebAppViewShared>) {
        self.on_reset(&web_app_view);
    }

    fn is_valid(&self, _do_dirty_check: bool, _apply_to_field: bool) -> bool {
        let Some(selected_item) = self.combo_row_app.get_selected() else {
            return false;
        };

        self.combo_row_app
            .set_validation(selected_item.is_selectable);

        selected_item.is_selectable
    }

    fn is_dirty(&self) -> bool {
        false
    }
}
