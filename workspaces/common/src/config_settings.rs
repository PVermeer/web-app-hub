use std::{cell::RefCell, fs, path::PathBuf};

use crate::app_dirs::AppDirs;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tracing::{debug, error, instrument};

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct ConfigSettingsYml {
    pub default_browser: Option<String>,
}

#[derive(Debug)]
pub struct ConfigSettings {
    pub settings: RefCell<ConfigSettingsYml>,
    settings_path: PathBuf,
}
impl ConfigSettings {
    const SETTINGS_FILE: &str = "settings.yml";

    pub fn new(app_dirs: &AppDirs) -> Self {
        let settings_path = app_dirs.app_config.join(Self::SETTINGS_FILE);

        let yaml_string = fs::read_to_string(&settings_path).unwrap_or_default();
        let settings: ConfigSettingsYml = serde_yaml::from_str(&yaml_string)
            .inspect_err(
                |error| error!(%error, path = %settings_path.display(), "Failed to parse cached settings yaml file"),
            )
            .unwrap_or_default();

        Self {
            settings: RefCell::new(settings),
            settings_path,
        }
    }

    pub fn set_default_browser(&self, browser_id: Option<String>) {
        self.settings.borrow_mut().default_browser = browser_id;
    }

    pub fn get_default_browser(&self) -> Option<String> {
        self.settings.borrow().default_browser.clone()
    }

    pub fn reset(&mut self) {
        *self.settings.borrow_mut() = ConfigSettingsYml::default();
        let _ = self.save();
    }

    #[instrument(err, skip(self))]
    pub fn save(&self) -> Result<()> {
        debug!("Saving settings in config");

        let dir_path = self.settings_path.parent().context(format!(
            "Failed to get parent of settings path: {}",
            self.settings_path.display()
        ))?;
        let file_path = dir_path.join(Self::SETTINGS_FILE);

        if !dir_path.is_dir() {
            fs::create_dir_all(dir_path).context(format!(
                "Failed to create cache dir for app: {}",
                dir_path.display()
            ))?;
        }

        let yaml_string = serde_yaml::to_string(&self.settings)
            .context("Failed to parse settings to yaml string")?;

        fs::write(&file_path, &yaml_string).context(format!(
            "Failed to write new settings file: {}",
            file_path.display()
        ))?;

        Ok(())
    }
}
