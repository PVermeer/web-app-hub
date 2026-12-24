use super::{SwitchRowAppExt, form::FormField};
use common::desktop_file::DesktopFile;
use gtk::{Image, prelude::WidgetExt};
use libadwaita::{SwitchRow, prelude::ActionRowExt};
use std::rc::Rc;
use tracing::debug;

pub struct IsolateRow {
    pub switch_row: SwitchRow,
    desktop_file: Rc<DesktopFile>,
    cannot_isolate_icon: Image,
    only_isolate_icon: Image,
}

impl IsolateRow {
    pub fn new(desktop_file: &Rc<DesktopFile>) -> Rc<Self> {
        let switch_row = SwitchRow::builder()
            .title(t!("web_apps.web_app_view.isolate.title"))
            .subtitle(t!("web_apps.web_app_view.isolate.subtitle"))
            .build()
            .fix_switch_focus();

        let cannot_isolate_icon = Image::from_icon_name("dialog-warning-symbolic");
        cannot_isolate_icon.set_tooltip_text(Some(&t!("web_apps.web_app_view.isolate.disabled")));
        cannot_isolate_icon.set_visible(false);
        switch_row.add_suffix(&cannot_isolate_icon);

        let only_isolate_icon = Image::from_icon_name("dialog-warning-symbolic");
        only_isolate_icon.set_tooltip_text(Some(&t!("web_apps.web_app_view.isolate.required")));
        only_isolate_icon.set_visible(false);
        switch_row.add_suffix(&only_isolate_icon);

        Rc::new(Self {
            switch_row,
            desktop_file: desktop_file.clone(),
            cannot_isolate_icon,
            only_isolate_icon,
        })
    }

    fn on_init(self: &Rc<Self>, web_app_view: &Rc<dyn super::WebAppViewShared>) {
        self.set_from_desktop_file();

        let self_clone = self.clone();
        let web_app_view_clone = web_app_view.clone();

        self.switch_row.connect_active_notify(move |_| {
            self_clone.on_active(&web_app_view_clone);
        });
    }

    fn on_active(&self, web_app_view: &Rc<dyn super::WebAppViewShared>) {
        let is_isolated = self.switch_row.is_active();

        let new_profile_path = if is_isolated {
            let Some(browser) = self.desktop_file.get_browser() else {
                web_app_view.error_message("Failed to get browser...", None);
                return;
            };

            match self.desktop_file.build_profile_path(&browser) {
                Err(error) => {
                    web_app_view.error_message("Could not set isolation", Some(&error));
                    return;
                }
                Ok(profile_path) => Some(profile_path),
            }
        } else {
            None
        };

        self.desktop_file
            .set_profile_path(new_profile_path.as_deref());
    }

    fn on_reset(&self, web_app_view: &Rc<dyn super::WebAppViewShared>) {
        debug!("Resetting isolate_row");

        self.set_from_desktop_file();
        self.on_active(web_app_view);
    }

    fn validate(&self) {
        self.set_from_desktop_file();
    }

    fn set_from_desktop_file(&self) {
        let browser = self.desktop_file.get_browser();
        let browser_can_isolate = browser.as_ref().is_some_and(|browser| browser.can_isolate);
        let browser_only_isolate = browser
            .as_ref()
            .is_some_and(|browser| browser.isolate_required);
        let is_isolated = self.desktop_file.get_profile_path().is_some();

        self.switch_row.set_active(is_isolated);
        self.switch_row
            .set_sensitive(browser_can_isolate && !browser_only_isolate);
        self.cannot_isolate_icon.set_visible(!browser_can_isolate);
        self.only_isolate_icon.set_visible(browser_only_isolate);

        if let Some(browser) = browser {
            if !browser.can_isolate && is_isolated {
                debug!("Found desktop file with isolate on a browser that is incapable");
                self.switch_row.set_active(false);
            }

            if browser.isolate_required && !is_isolated {
                debug!(
                    "Found desktop file with no isolation on a browser that is only works with isolation"
                );
                self.switch_row.set_active(true);
            }
        }
    }
}

impl FormField for IsolateRow {
    fn init(self: Rc<Self>, web_app_view: Rc<dyn super::WebAppViewShared>) {
        self.on_init(&web_app_view);
    }

    fn apply(self: Rc<Self>, web_app_view: Rc<dyn super::WebAppViewShared>) {
        self.on_active(&web_app_view);
    }

    fn touch(&self) {}

    fn reset(&self, web_app_view: Rc<dyn super::WebAppViewShared>) {
        self.on_reset(&web_app_view);
    }

    fn is_valid(&self, _do_dirty_check: bool, _apply_to_field: bool) -> bool {
        self.validate();
        true
    }

    fn is_dirty(&self) -> bool {
        false
    }
}
