use super::combo_row::{ComboRowApp, ComboRowItem};
use crate::application::App;
use common::browsers::Browser;
use gtk::{Image, glib::BoxedAnyObject};
use std::rc::Rc;

pub fn build_browser_combo_row(app: &Rc<App>) -> Rc<ComboRowApp> {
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
        id: Browser::NO_BROWSER_ID.to_string(),
        label: t!("web_apps.web_app_view.browser.no_browser").to_string(),
        icon: Some(Image::from_icon_name(Browser::NO_BROWSER_ICON)),
        is_selectable: false,
        boxed_any: None,
    });

    ComboRowApp::new(
        &t!("web_apps.web_app_view.browser.title"),
        &t!("web_apps.web_app_view.browser.subtitle"),
        browser_list,
    )
}
