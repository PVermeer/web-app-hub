use crate::application::{
    App,
    ui::combo_row::{ComboRowApp, ComboRowItem},
};
use common::browsers::Browser;
use gtk::glib::BoxedAnyObject;
use libadwaita::{
    PreferencesDialog, PreferencesGroup, PreferencesPage,
    prelude::{AdwDialogExt, PreferencesDialogExt, PreferencesGroupExt, PreferencesPageExt},
};
use std::rc::Rc;
use tracing::error;

pub struct Settings {
    app: Rc<App>,
    dialog: PreferencesDialog,
    browser_row: Rc<ComboRowApp>,
}

impl Settings {
    pub fn new(app: &Rc<App>) -> Rc<Self> {
        let dialog = PreferencesDialog::builder()
            .title(t!("app_menu.settings.title"))
            .build();
        let pref_page = PreferencesPage::new();
        let pref_group = PreferencesGroup::builder()
            .title(t!("app_settings.web_apps.title"))
            .build();

        let browser_row = Self::build_browser_row(app);
        pref_group.add(browser_row.get_combo_row());

        pref_page.add(&pref_group);
        dialog.add(&pref_page);

        let this = Rc::new(Self {
            app: app.clone(),
            dialog: dialog.clone(),
            browser_row: browser_row.clone(),
        });

        this.connect_dialog();
        this.connect_browser_row();

        this.show_dialog();
        this
    }

    fn build_browser_row(app: &Rc<App>) -> Rc<ComboRowApp> {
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

        let no_browser = Rc::new(app.browser_configs.build_no_browser());
        browser_list.push(ComboRowItem {
            id: no_browser.id.clone(),
            label: no_browser.get_name_with_installation(),
            icon: Some(no_browser.get_icon()),
            is_selectable: true,
            boxed_any: Some(BoxedAnyObject::new(no_browser)),
        });

        ComboRowApp::new(
            &t!("app_settings.web_apps.browser.title"),
            &t!("app_settings.web_apps.browser.subtitle"),
            browser_list,
        )
    }

    pub fn show_dialog(&self) -> PreferencesDialog {
        self.dialog.present(Some(&self.app.window.adw_window));
        self.dialog.clone()
    }

    fn connect_dialog(self: &Rc<Self>) {
        let self_clone = self.clone();

        self.dialog.connect_closed(move |_dialog| {
            if let Err(error) = self_clone.app.config_settings.save() {
                error!(?error, "Failed to save config settings");
            }
        });
    }

    fn connect_browser_row(self: &Rc<Self>) {
        if let Some(browser_id) = self.app.config_settings.get_default_browser() {
            self.browser_row.set_selected_by_id(&browser_id);
        } else {
            self.browser_row.set_selected_last(); // No browser
        }

        let self_clone = self.clone();

        self.browser_row
            .connect_selected(move |_combo_row_app, item| {
                let browser_id = item.boxed_any.as_ref().and_then(|boxed_item| {
                    let browser = boxed_item.borrow::<Rc<Browser>>();
                    if browser.is_no_browser() {
                        None
                    } else {
                        Some(browser.id.clone())
                    }
                });

                self_clone
                    .app
                    .config_settings
                    .set_default_browser(browser_id);
            });
    }
}
