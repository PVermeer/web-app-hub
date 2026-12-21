pub mod category;
pub mod error;
mod key;
mod utils;

use crate::{
    app_dirs::AppDirs,
    browsers::{Base, Browser, BrowserConfigs},
    config::{self},
    utils::OnceLockExt,
};
use anyhow::{Context, Result, anyhow, bail};
use category::Category;
use error::{DesktopFileError, ValidationError};
use freedesktop_desktop_entry::DesktopEntry;
use gtk::{Image, prelude::WidgetExt};
pub use key::Key;
use rand::{RngExt, distr::Alphanumeric, rng};
use regex::Regex;
use semver::Version;
use std::{
    cell::RefCell,
    fs::{self},
    path::{Path, PathBuf},
    rc::Rc,
};
use tracing::{debug, error, info};
use url::Url;
use utils::{map_to_bool_option, map_to_path_option, map_to_string_option};

pub struct DesktopFileEntries {
    name: String,
    app_id: String,
    version: Version,
    browser: Rc<Browser>,
    url: String,
    url_path: String,
    domain: String,
    maximize: bool,
    icon_path: PathBuf,
    profile_path: Option<PathBuf>,
}

type OnChangeCallbackFn = dyn Fn(&DesktopFile, &Key, &str, &str);

#[derive(Clone)]
pub struct DesktopFile {
    desktop_entry: RefCell<DesktopEntry>,
    browser_configs: Rc<BrowserConfigs>,
    app_dirs: Rc<AppDirs>,
    on_change_callbacks: RefCell<Vec<Rc<OnChangeCallbackFn>>>,
}
impl DesktopFile {
    pub fn is_owned(desktop_file_path: &Path) -> Result<bool> {
        let desktop_entry = DesktopEntry::from_path(desktop_file_path, None::<&[String]>)?;
        let is_owned = desktop_entry
            .desktop_entry(&Key::Gwa.to_string())
            .and_then(map_to_bool_option)
            .is_some_and(|is_owned| is_owned);

        Ok(is_owned)
    }

    pub fn new(browser_configs: &Rc<BrowserConfigs>, app_dirs: &Rc<AppDirs>) -> Self {
        let mut desktop_entry = DesktopEntry::from_appid(String::new());

        let random_id: String = rng()
            .sample_iter(&Alphanumeric)
            .take(8)
            .map(char::from)
            .collect();
        desktop_entry.add_desktop_entry(Key::Id.to_string(), random_id);

        let version = config::VERSION.get_value().clone();
        desktop_entry.add_desktop_entry(Key::Version.to_string(), version);

        Self {
            desktop_entry: RefCell::new(desktop_entry),
            browser_configs: browser_configs.clone(),
            app_dirs: app_dirs.clone(),
            on_change_callbacks: RefCell::new(Vec::new()),
        }
    }

    pub fn from_path(
        path: &Path,
        browser_configs: &Rc<BrowserConfigs>,
        app_dirs: &Rc<AppDirs>,
    ) -> Result<Self> {
        let desktop_entry = DesktopEntry::from_path(path, None::<&[String]>)?;

        Ok(Self {
            desktop_entry: RefCell::new(desktop_entry),
            browser_configs: browser_configs.clone(),
            app_dirs: app_dirs.clone(),
            on_change_callbacks: RefCell::new(Vec::new()),
        })
    }

    pub fn from_string(
        path: &Path,
        str: &str,
        browser_configs: &Rc<BrowserConfigs>,
        app_dirs: &Rc<AppDirs>,
    ) -> Result<Self> {
        let desktop_entry = DesktopEntry::from_str(path, str, None::<&[String]>)?;

        Ok(Self {
            desktop_entry: RefCell::new(desktop_entry),
            browser_configs: browser_configs.clone(),
            app_dirs: app_dirs.clone(),
            on_change_callbacks: RefCell::new(Vec::new()),
        })
    }

    pub fn set_from_desktop_file(&self, desktop_entry: &DesktopFile) {
        // Run path methods to ensure paths are valid
        self.set_icon_path(&desktop_entry.get_icon_path().unwrap_or_default());
        self.set_profile_path(desktop_entry.get_profile_path().as_deref());

        *self.desktop_entry.borrow_mut() = desktop_entry.desktop_entry.borrow().clone();
    }

    pub fn get_by_key(&self, key: &Key) -> Option<String> {
        let borrow = self.desktop_entry.borrow();
        borrow
            .desktop_entry(&key.to_string())
            .map(std::string::ToString::to_string)
    }

    /// For some reason this method does exist in the desktop-entry library
    fn remove_key(&self, key: &Key) {
        if let Some(keymap) = self
            .desktop_entry
            .borrow_mut()
            .groups
            .0
            .get_mut("Desktop Entry")
        {
            keymap.0.remove(&key.to_string());
        }
    }

    fn set_value_on_desktop_file_and_run_callbacks(&self, key: &Key, new_value: &str) {
        let previous_value = self.get_by_key(key).unwrap_or_default();

        if new_value.is_empty() {
            self.remove_key(key);
        } else {
            self.desktop_entry
                .borrow_mut()
                .add_desktop_entry(key.to_string(), new_value.to_string());
        }

        debug!(
            id = self.get_id(),
            new_value,
            previous_value,
            "Set '{}' on desktop file",
            &key.to_string(),
        );

        self.run_on_change_callbacks(key, new_value, &previous_value);
    }

    pub fn get_path(&self) -> PathBuf {
        self.desktop_entry.borrow().path.clone()
    }

    pub fn set_path(&self, path: &Path) {
        self.desktop_entry.borrow_mut().path = path.to_path_buf();

        debug!("Set a new 'path' for desktop file: {}", path.display());
    }

    pub fn get_is_owned_app(&self) -> bool {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::Gwa.to_string())
            .and_then(map_to_bool_option)
            .is_some_and(|is_owned| is_owned)
    }

    fn set_is_owned_app(&self) {
        self.desktop_entry
            .borrow_mut()
            .add_desktop_entry(Key::Gwa.to_string(), true.to_string());

        debug!(
            "Set '{}' on desktop file: {}",
            &Key::Gwa.to_string(),
            &self
                .desktop_entry
                .borrow()
                .desktop_entry(&Key::Gwa.to_string())
                .unwrap_or_default()
        );
    }

    pub fn get_name(&self) -> Option<String> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::Name.to_string())
            .and_then(map_to_string_option)
    }

    pub fn set_name(&self, id: &str) {
        self.set_value_on_desktop_file_and_run_callbacks(&Key::Name, id);
    }

    pub fn get_version(&self) -> Option<Version> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::Version.to_string())
            .map(|result| Version::parse(result).unwrap_or(Version::new(0, 0, 0)))
    }

    fn set_version(&self, version: &Version) {
        self.desktop_entry
            .borrow_mut()
            .add_desktop_entry(Key::Version.to_string(), version.to_string());

        debug!(
            "Set '{}' on desktop file: {}",
            &Key::Version.to_string(),
            &self
                .desktop_entry
                .borrow()
                .desktop_entry(&Key::Version.to_string())
                .unwrap_or_default()
        );
    }

    pub fn get_exec(&self) -> Option<String> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::Exec.to_string())
            .and_then(map_to_string_option)
    }

    pub fn get_id(&self) -> Option<String> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::Id.to_string())
            .and_then(map_to_string_option)
    }

    fn get_id_with_app_short_name(&self) -> Option<String> {
        self.get_id()
            .map(|id| format!("{}-{id}", config::APP_NAME_SHORT.get_value()))
    }

    fn set_id(&self, id: &str) {
        self.desktop_entry
            .borrow_mut()
            .add_desktop_entry(Key::Id.to_string(), id.to_string());

        debug!(
            "Set '{}' on desktop file: {}",
            &Key::Id.to_string(),
            &self
                .desktop_entry
                .borrow()
                .desktop_entry(&Key::Id.to_string())
                .unwrap_or_default()
        );
    }

    pub fn get_url(&self) -> Option<String> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::Url.to_string())
            .and_then(map_to_string_option)
    }

    pub fn set_url(&self, url: &str) {
        let key = Key::Url;
        let value = url;
        let previous_value = self.get_by_key(&key).unwrap_or_default();

        self.desktop_entry
            .borrow_mut()
            .add_desktop_entry(key.to_string(), value.to_string());

        debug!(
            value,
            previous_value,
            "Set '{}' on desktop file",
            &key.to_string(),
        );

        self.run_on_change_callbacks(&key, value, &previous_value);
    }

    pub fn get_browser_id(&self) -> Option<String> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::BrowserId.to_string())
            .and_then(map_to_string_option)
    }

    pub fn get_browser(&self) -> Option<Rc<Browser>> {
        self.get_browser_id()
            .and_then(|browser_id| self.browser_configs.get_browser_by_id(&browser_id))
    }

    pub fn set_browser(&self, browser: &Rc<Browser>) {
        if !browser.can_isolate {
            self.set_profile_path(None);
        } else if self.get_profile_path().is_some() {
            self.set_profile_path(self.build_profile_path(browser).ok().as_deref());
        }

        self.set_value_on_desktop_file_and_run_callbacks(&Key::BrowserId, &browser.id);
    }

    pub fn get_maximized(&self) -> Option<bool> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::Maximize.to_string())
            .and_then(map_to_bool_option)
    }

    pub fn set_maximized(&self, is_maximized: bool) {
        self.set_value_on_desktop_file_and_run_callbacks(&Key::Maximize, &is_maximized.to_string());
    }

    pub fn get_icon(&self) -> Image {
        let fallback_icon = "image-missing-symbolic";
        if let Some(icon_path) = self.get_icon_path() {
            Image::from_file(icon_path)
        } else {
            let image = Image::from_icon_name(fallback_icon);
            image.add_css_class("error");
            image.set_use_fallback(true);
            image
        }
    }

    pub fn get_icon_path(&self) -> Option<PathBuf> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::Icon.to_string())
            .and_then(map_to_path_option)
    }

    pub fn set_icon_path(&self, path: &Path) {
        if let Some(old_icon_path) = self.get_icon_path()
            && old_icon_path != path
            && old_icon_path.is_file()
        {
            match fs::remove_file(&old_icon_path) {
                Ok(()) => {
                    debug!( old_icon_path = %old_icon_path.display(), "Removed old icon");
                }
                Err(error) => {
                    error!(%error, old_icon_path = %old_icon_path.display(), "Failed to remove old icon file when setting a new path");
                }
            }
        }

        self.set_value_on_desktop_file_and_run_callbacks(
            &Key::Icon,
            path.to_string_lossy().as_ref(),
        );
    }

    pub fn get_profile_path(&self) -> Option<PathBuf> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::Profile.to_string())
            .and_then(map_to_path_option)
    }

    pub fn set_profile_path(&self, path: Option<&Path>) {
        if let Some(old_profile_path) = &self.get_profile_path()
            && old_profile_path != path.unwrap_or(&PathBuf::new())
            && old_profile_path.is_dir()
        {
            match fs::remove_dir_all(old_profile_path) {
                Ok(()) => {
                    debug!( old_profile_path = %old_profile_path.display(), "Removed old browser profile");
                }
                Err(error) => {
                    error!(%error, old_icon_path = %old_profile_path.display(), "Failed to remove old profile dir when setting a new dir");
                }
            }
        }

        self.set_value_on_desktop_file_and_run_callbacks(
            &Key::Profile,
            &path.unwrap_or(&PathBuf::new()).to_string_lossy(),
        );
    }

    pub fn get_category(&self) -> Option<String> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::Categories.to_string())
            .and_then(map_to_string_option)
    }

    pub fn set_category(&self, category: &Category) {
        self.set_value_on_desktop_file_and_run_callbacks(&Key::Categories, &category.to_string());
    }

    fn set_category_str(&self, category: &str) {
        self.desktop_entry
            .borrow_mut()
            .add_desktop_entry(Key::Categories.to_string(), category.to_string());

        debug!(
            "Set '{}' on desktop file: {}",
            &Key::Categories.to_string(),
            &self
                .desktop_entry
                .borrow()
                .desktop_entry(&Key::Categories.to_string())
                .unwrap_or_default()
        );
    }

    pub fn get_comment(&self) -> Option<String> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::Comment.to_string())
            .and_then(map_to_string_option)
    }

    pub fn set_comment(&self, comment: &str) {
        self.set_value_on_desktop_file_and_run_callbacks(&Key::Comment, comment);
    }

    pub fn get_startup_wm_class(&self) -> Option<String> {
        self.desktop_entry
            .borrow()
            .desktop_entry(&Key::StartupWMClass.to_string())
            .and_then(map_to_string_option)
    }

    pub fn copy_profile_config_to_profile_path(
        &self,
        browser: &Rc<Browser>,
        profile_path: &Path,
    ) -> Result<()> {
        debug!(
            profile_path = %profile_path.display(),
            "Setup profile"
        );

        if !profile_path.is_dir() {
            debug!(
                path = profile_path.to_string_lossy().to_string(),
                "Creating profile path"
            );
            fs::create_dir_all(profile_path).context(format!(
                "Failed to create profile dir: {}",
                profile_path.display()
            ))?;
        }

        let copy_options = fs_extra::dir::CopyOptions {
            overwrite: true,
            content_only: true,
            ..fs_extra::dir::CopyOptions::default()
        };

        let copy_profile_config = move |config_path: &PathBuf| -> Result<()> {
            debug!(
                config_path = config_path.display().to_string(),
                profile_path = &profile_path.display().to_string(),
                "Copying profile config"
            );
            if config_path.is_dir() {
                fs_extra::dir::copy(config_path, profile_path, &copy_options)?;
            }
            Ok(())
        };

        let config_path = self
            .app_dirs
            .app_config
            .join("profiles")
            .join(&browser.config_name);
        if config_path.is_dir() {
            return copy_profile_config(&config_path);
        }

        match browser.base {
            Base::Chromium => {
                let config_path = self.app_dirs.app_config.join("profiles").join("chromium");
                copy_profile_config(&config_path)
            }
            Base::Firefox => {
                let config_path = self.app_dirs.app_config.join("profiles").join("firefox");
                copy_profile_config(&config_path)
            }
            Base::None => Ok(()),
        }
    }

    pub fn build_profile_path(&self, browser: &Rc<Browser>) -> Result<PathBuf> {
        debug!("Building profile path");

        if !browser.can_isolate {
            bail!("Browser cannot isolate")
        }

        let id = self.get_id().context("No id on DesktopFile")?;
        let profile_path = browser.get_profile_dir_path()?.join(&id);

        if !profile_path.is_dir() {
            debug!(
                path = profile_path.to_string_lossy().to_string(),
                "Creating profile path"
            );
            fs::create_dir_all(&profile_path).context(format!(
                "Failed to create profile dir: {}",
                profile_path.display()
            ))?;
        }

        debug!("Using profile path: {}", &profile_path.display());
        self.copy_profile_config_to_profile_path(browser, &profile_path)?;

        Ok(profile_path)
    }

    pub fn validate(&self) -> Result<(), DesktopFileError> {
        self.get_validated_entries()
            .inspect_err(|error| {
                error!(validation_error = error.to_string(), "Invalid DesktopFile");
            })
            .map(|_entries| {
                debug!("Desktop file is valid");
            })
    }

    pub fn save(&self) -> Result<(), DesktopFileError> {
        let new_desktop_file = self.to_new_from_browser()?;
        let mut desktop_entry = self.desktop_entry.borrow_mut();

        if desktop_entry.path.is_file() && !desktop_entry.path.is_symlink() {
            match fs::remove_file(&desktop_entry.path) {
                Ok(()) => {}
                Err(error) => {
                    error!(%error, "Failed to remove desktop file before saving new");
                }
            }
        }

        let new_desktop_entry = new_desktop_file.desktop_entry.borrow();
        let save_path = new_desktop_entry.path.clone();

        debug!(
            id = new_desktop_file.get_id(),
            name = new_desktop_file.get_name(),
            path = %save_path.display(),
            "Saving desktop file"
        );

        fs::write(&save_path, new_desktop_entry.to_string())
            .context("Failed to save desktop file")?;

        *desktop_entry = new_desktop_entry.clone();

        Ok(())
    }

    pub fn delete(&self) -> Result<()> {
        let mut is_error = false;

        {
            let desktop_entry = self.desktop_entry.borrow();
            if desktop_entry.path.is_file() {
                match fs::remove_file(&desktop_entry.path) {
                    Ok(()) => {}
                    Err(error) => {
                        error!("Failed to remove desktop file: {error:?}");
                        is_error = true;
                    }
                }
            }
        }

        if let Some(icon_path) = self.get_icon_path()
            && icon_path.is_file()
        {
            match fs::remove_file(icon_path) {
                Ok(()) => {}
                Err(error) => {
                    error!("Failed to remove icon file: {error:?}");
                    is_error = true;
                }
            }
        }

        if let Some(profile_path) = self.get_profile_path()
            && Path::new(&profile_path).is_dir()
        {
            match fs::remove_dir_all(profile_path) {
                Ok(()) => {}
                Err(error) => {
                    error!("Failed to remove profile: {error:?}");
                    is_error = true;
                }
            }
        }

        if is_error {
            bail!("Some files could not be removed, check logs")
        }

        info!(
            "Succesfully removed web app: {}",
            self.get_name().unwrap_or(
                self.get_id()
                    .unwrap_or("Failed to get name or id".to_string())
            )
        );
        Ok(())
    }

    /// Listen for changes on `DesktopFile`
    pub fn connect_changed<F: Fn(&DesktopFile, &Key, &str, &str) + 'static>(&self, callback: F) {
        self.on_change_callbacks
            .borrow_mut()
            .push(Rc::new(callback).clone());
    }

    fn run_on_change_callbacks(&self, key: &Key, new_value: &str, previous_value: &str) {
        let callbacks_borrow = self.on_change_callbacks.borrow();
        if callbacks_borrow.is_empty() {
            return;
        }

        if new_value == previous_value && !matches!(key, Key::Icon) {
            return;
        }

        debug!(%key, "Running connect_changed callbacks");

        for callback in callbacks_borrow.iter() {
            callback(self, key, new_value, previous_value);
        }
    }

    /// Run update actions when app has been updated, returns true if actions have been applied
    pub fn update(&self) -> Result<bool, DesktopFileError> {
        let app_version =
            Version::parse(config::VERSION.get_value()).context("Failed to get app version")?;
        let desktop_file_version = match self.get_version() {
            None => {
                let version = Version::new(0, 0, 0);
                self.set_version(&version);
                version
            }
            Some(version) => version,
        };

        if desktop_file_version < Version::new(0, 7, 0) {
            info!("Running updates for version 0.7.0");

            if let Some(browser_id) = self.get_browser_id()
                && let Some(browser) = self.browser_configs.get_browser_by_install_id(&browser_id)
            {
                info!(
                    "Updating browser id for {}",
                    self.get_name().unwrap_or("No name...?".to_string())
                );

                self.set_browser(&browser);
            }
        }

        if desktop_file_version < app_version {
            info!(
                "Older desktop file version detected, {} has been updated",
                config::APP_NAME.get_value()
            );

            if let Some(profile_path) = self.get_profile_path() {
                debug!(
                    profile_path = profile_path.to_string_lossy().to_string(),
                    "Updating profile config"
                );

                if let Some(browser) = self.get_browser() {
                    self.copy_profile_config_to_profile_path(&browser, &profile_path)?;
                }
            }
        } else {
            return Ok(false);
        }

        self.set_version(&app_version);
        self.save()?;
        Ok(true)
    }

    pub fn validate_url(url: &str) -> Result<Url> {
        Url::parse(url)
            .map_err(|error| anyhow!(error.to_string()))
            .and_then(|url| {
                if url.domain().is_none() && url.host_str().is_none() {
                    return Err(anyhow!("Failed to get domain or host"));
                }
                Ok(url)
            })
    }

    fn get_validated_entries(&self) -> Result<DesktopFileEntries, DesktopFileError> {
        let name = self.get_name().ok_or(ValidationError {
            field: Key::Name,
            message: "Missing".to_string(),
        })?;
        let app_id = self.get_id().ok_or(ValidationError {
            field: Key::Id,
            message: "Missing".to_string(),
        })?;
        let version = self.get_version().ok_or(ValidationError {
            field: Key::Version,
            message: "Missing".to_string(),
        })?;

        let url = self
            .get_url()
            .ok_or(ValidationError {
                field: Key::Url,
                message: "Missing".to_string(),
            })
            .and_then(|url| {
                let _ = Self::validate_url(&url).map_err(|_| ValidationError {
                    field: Key::Url,
                    message: "Invalid".to_string(),
                })?;
                Ok(url)
            })?;
        let url_object = self
            .get_url()
            .ok_or(ValidationError {
                field: Key::Url,
                message: "Missing".to_string(),
            })
            .and_then(|url| {
                Url::parse(&url).map_err(|_| ValidationError {
                    field: Key::Url,
                    message: "Invalid".to_string(),
                })
            })?;
        let domain = url_object
            .domain()
            .or_else(|| url_object.host_str())
            .ok_or(ValidationError {
                field: Key::Url,
                message: "Invalid domain".to_string(),
            })?
            .to_string();
        let url_path = url_object.path().to_string();

        let browser = self.get_browser().ok_or(ValidationError {
            field: Key::BrowserId,
            message: "Missing".to_string(),
        })?;
        let maximize = self.get_maximized().ok_or(ValidationError {
            field: Key::Maximize,
            message: "Missing".to_string(),
        })?;
        let icon = self.get_icon_path().ok_or(ValidationError {
            field: Key::Icon,
            message: "Missing".to_string(),
        })?;
        let profile_path = self.get_profile_path();

        if profile_path.is_some() && !browser.can_isolate {
            return Err(ValidationError {
                field: Key::Profile,
                message: "Profile path is set but browser cannot isolate".to_string(),
            }
            .into());
        }

        Ok(DesktopFileEntries {
            name,
            app_id,
            version,
            browser,
            url,
            url_path,
            domain,
            maximize,
            icon_path: icon,
            profile_path,
        })
    }

    fn get_save_path(&self) -> Result<PathBuf> {
        let applications_dir = &self.app_dirs.user_applications;
        let wm_class = self
            .get_startup_wm_class()
            .context("No `StartupWMClass` on DesktopEntry")?;
        let app_id_with_short_name = self
            .get_id_with_app_short_name()
            .context("No id on DesktopFile")?;

        let file_name = if wm_class.ends_with(&app_id_with_short_name) {
            wm_class
        } else {
            format!("{wm_class}-{app_id_with_short_name}")
        };

        let mut desktop_file_path = applications_dir.join(file_name);
        desktop_file_path.add_extension("desktop");

        Ok(desktop_file_path)
    }

    fn replace_conditional(
        conditional_key: &str,
        set_value: bool,
        with_value: Option<&str>,
        separator: Option<char>,
        d_str: &mut String,
    ) -> Result<()> {
        let separator = separator.unwrap_or('=');

        let optional_replace_value = Regex::new(&format!(r"%\{{{conditional_key}\s*\?\s*([^}}]+)"))
            .context(format!(
                "Failed to compile regex for captures with conditional key: {conditional_key}"
            ))
            .inspect_err(|error| error!(?error))?
            .captures(&*d_str)
            .and_then(|caps| caps.get(1).map(|value| value.as_str().to_string()));

        if let Some(replace_value) = optional_replace_value {
            let re = Regex::new(&format!(r"%\{{{conditional_key}\s*\?\s*[^}}]+\}}"))
                .context(format!(
                    "Failed to compile regex for replacement with conditional key:
                    {conditional_key}"
                ))
                .inspect_err(|error| error!(?error))?;

            let replacement = if set_value && let Some(with_value) = with_value {
                format!("{replace_value}{separator}{with_value}")
            } else if set_value {
                replace_value
            } else {
                String::new()
            };

            *d_str = re.replace_all(&*d_str, replacement).to_string();
        }

        Ok(())
    }

    fn to_new_from_browser(&self) -> Result<DesktopFile, DesktopFileError> {
        let entries = self.get_validated_entries()?;
        let app_id_with_short_name =
            format!("{}-{}", config::APP_NAME_SHORT.get_value(), entries.app_id);
        let browser = &entries.browser;

        // Edge case for firefox-esr that does not support 'param=profile-path'.
        // Normal firefox does supports this. Remove this when it's safe.
        let argument_separator = browser
            .executable
            .as_ref()
            .filter(|&executable| executable == "firefox-esr")
            .map(|_| ' ');

        let domain_path = match browser.base {
            Base::Chromium => {
                let domain = format!("{}/", entries.domain);
                let domain_path = format!("{}{}", domain, entries.url_path);
                domain_path.replace('/', "_")
            }
            // Not needed for other browser atm
            Base::Firefox | Base::None => {
                format!("{}{}", entries.domain, entries.url_path)
            }
        };

        let mut d_str = browser.desktop_file.clone().to_string();
        d_str = d_str.replace("%{command}", &entries.browser.get_run_command()?);
        d_str = d_str.replace("%{name}", &entries.name);
        d_str = d_str.replace("%{url}", &entries.url);
        d_str = d_str.replace("%{domain}", &entries.domain);
        d_str = d_str.replace("%{domain_path}", &domain_path);
        d_str = d_str.replace("%{icon}", &entries.icon_path.to_string_lossy());
        d_str = d_str.replace("%{app_id}", &app_id_with_short_name);

        if Self::replace_conditional(
            "is_isolated",
            entries.profile_path.is_some(),
            entries
                .profile_path
                .as_ref()
                .map(|profile_path| profile_path.to_string_lossy())
                .as_deref(),
            argument_separator,
            &mut d_str,
        )
        .is_err()
        {
            return Err(DesktopFileError::Other(anyhow!(
                "Failed to replace conditional 'is_isolated' in desktop file"
            )));
        }

        if Self::replace_conditional(
            "is_maximized",
            entries.maximize,
            None,
            argument_separator,
            &mut d_str,
        )
        .is_err()
        {
            return Err(DesktopFileError::Other(anyhow!(
                "Failed to replace conditional 'is_maximized' in desktop file"
            )));
        }

        // DesktopEntry::from_string() requires a .desktop file path
        let mut temp_desktop_file_path = self.app_dirs.app_temp.join(&app_id_with_short_name);
        temp_desktop_file_path.add_extension("desktop");

        let new_desktop_file = Self::from_string(
            &temp_desktop_file_path,
            &d_str,
            &self.browser_configs,
            &self.app_dirs,
        )?;

        new_desktop_file.set_is_owned_app();
        new_desktop_file.set_id(&entries.app_id);
        new_desktop_file.set_version(&entries.version);
        new_desktop_file.set_url(&entries.url);
        new_desktop_file.set_browser(&entries.browser);
        new_desktop_file.set_maximized(entries.maximize);
        new_desktop_file.set_profile_path(entries.profile_path.as_deref());

        if let Some(profile_path) = &entries.profile_path {
            new_desktop_file.set_profile_path(Some(profile_path));
        }
        if let Some(comment) = self.get_comment() {
            new_desktop_file.set_comment(&comment);
        }
        if let Some(category) = self.get_category() {
            new_desktop_file.set_category_str(&category);
        } else {
            new_desktop_file.set_category(&Category::Network);
        }

        let save_path = new_desktop_file.get_save_path()?;
        new_desktop_file.set_path(&save_path);

        Ok(new_desktop_file)
    }
}
impl std::fmt::Display for DesktopFile {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.desktop_entry.borrow(), f)
    }
}

impl std::fmt::Debug for DesktopFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DesktopFile")
            .field("desktop_entry", &self.desktop_entry)
            .field("browser_configs", &self.browser_configs)
            .field("app_dirs", &self.app_dirs)
            .field(
                "on_change_callbacks",
                &self.on_change_callbacks.borrow().len(),
            )
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browsers::BrowserIconTheme;

    struct IconThemeMock {}
    impl BrowserIconTheme for IconThemeMock {
        fn new() -> Self
        where
            Self: Sized,
        {
            Self {}
        }
        fn has_icon(&self, _icon_name: &str) -> bool {
            true
        }
        fn add_search_path(&self, _path: &Path) {}
    }

    fn desktop_file_is_correct(
        expected_desktop_file: &str,
        expected_file_name: &str,
        browser_id: &str,
    ) -> Result<()> {
        let expected_desktop_file = expected_desktop_file.trim();
        config::init();

        let icon_theme = Rc::new(IconThemeMock::new());
        let app_dirs = Rc::new(AppDirs::new().expect("Failed to create AppDirs"));
        let browser_configs = BrowserConfigs::new(icon_theme, &app_dirs);
        browser_configs.init();
        let app_name_dense = config::APP_NAME_DENSE.get_value();

        let mut desktop_file = DesktopFile::new(&browser_configs, &app_dirs);
        let browser = browser_configs
            .get_browser_by_id(browser_id)
            .expect("Failed to get a browser");
        let test_profile_path_str = &format!("/tmp/{app_name_dense}/test_profile");
        let profile_path = Path::new(test_profile_path_str);

        desktop_file.set_is_owned_app();
        desktop_file.set_id("some-test-id");
        desktop_file.set_category(&Category::Network);
        desktop_file.set_browser(&browser);
        desktop_file.set_icon_path(Path::new("../../dev-assets/icons/YouTube.png"));
        desktop_file.set_name("Test app");
        desktop_file.set_url("https://some.nice.url");
        desktop_file.set_maximized(true);
        desktop_file.set_profile_path(Some(profile_path));

        desktop_file = desktop_file.to_new_from_browser()?;

        let desktop_file_string = desktop_file.to_string();
        let desktop_file_string = desktop_file_string.trim();

        let desktop_file_path = desktop_file.get_path();
        let file_name_string = desktop_file_path
            .file_name()
            .context("Failed to get filename on desktop file")?
            .to_string_lossy();

        println!("\n=== Test case:\n{expected_desktop_file}\n===");
        println!("\n=== Generated:\n{desktop_file_string}\n===");
        println!("\n=== Filename:\n{file_name_string}\n");

        assert_eq!(desktop_file_string, expected_desktop_file);
        assert_eq!(file_name_string, expected_file_name);

        Ok(())
    }

    #[test]
    fn chromium_desktop_file_is_correct() -> Result<()> {
        config::init();
        let app_version = config::VERSION.get_value();
        let browser_id = "org.chromium.Chromium_chromium";
        let file_name =
            "org.chromium.Chromium.chrome-some.nice.url__-Default-wah-some-test-id.desktop";

        let expected_desktop_file = format!(
            r#"
[Desktop Entry]
Categories=Network
Exec=env CHROME_WEB_APP_DESKTOP_ID_PREFIX="org.chromium.Chromium." flatpak run org.chromium.Chromium --no-first-run --app="https://some.nice.url" --class=chrome-some.nice.url__-Default --name=chrome-some.nice.url__-Default --user-data-dir=/tmp/WebAppHub/test_profile --start-maximized
Icon=../../dev-assets/icons/YouTube.png
Name=Test app
StartupWMClass=org.chromium.Chromium.chrome-some.nice.url__-Default
Terminal=false
Type=Application
Version=1.0
X-MultipleArgs=false
X-Purism-FormFactor=Workstation;Mobile;
X-WAH=true
X-WAH-BROWSER-ID={browser_id}
X-WAH-ID=some-test-id
X-WAH-MAXIMIZE=true
X-WAH-PROFILE=/tmp/WebAppHub/test_profile
X-WAH-URL=https://some.nice.url
X-WAH-VERSION={app_version}
"#
        );

        desktop_file_is_correct(&expected_desktop_file, file_name, browser_id)
    }

    #[test]
    fn firefox_desktop_file_is_correct() -> Result<()> {
        config::init();
        let app_version = config::VERSION.get_value();
        let browser_id = "org.mozilla.firefox_firefox";
        let file_name = "org.mozilla.firefox.firefox-wah-some-test-id.desktop";

        let expected_desktop_file = format!(
            r"
[Desktop Entry]
Categories=Network
Exec=flatpak run org.mozilla.firefox --class=org.mozilla.firefox.firefox-wah-some-test-id --name=org.mozilla.firefox.firefox-wah-some-test-id --profile=/tmp/WebAppHub/test_profile --no-remote https://some.nice.url
Icon=../../dev-assets/icons/YouTube.png
Name=Test app
StartupWMClass=org.mozilla.firefox.firefox-wah-some-test-id
Terminal=false
Type=Application
Version=1.0
X-MultipleArgs=false
X-Purism-FormFactor=Workstation;Mobile;
X-WAH=true
X-WAH-BROWSER-ID={browser_id}
X-WAH-ID=some-test-id
X-WAH-MAXIMIZE=true
X-WAH-PROFILE=/tmp/WebAppHub/test_profile
X-WAH-URL=https://some.nice.url
X-WAH-VERSION={app_version}
"
        );

        desktop_file_is_correct(&expected_desktop_file, file_name, browser_id)
    }
}
