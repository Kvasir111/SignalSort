use crate::core::{Store, atomic_json};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub tmdb_token: String,
    #[serde(default)]
    pub locations: Vec<MediaLocation>,
    #[serde(default)]
    pub last_location: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaLocation {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(default = "include_subfolders")]
    pub recursive: bool,
}
fn include_subfolders() -> bool {
    true
}
impl MediaLocation {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.trim().is_empty(),
            "Give the media location a name"
        );
        ensure!(
            !self.path.trim().is_empty(),
            "Choose or enter a folder path"
        );
        ensure!(
            std::path::Path::new(&self.path).is_absolute()
                || self.path == "~"
                || self.path.starts_with("~/"),
            "Use an absolute folder path or ~/path. Mount network shares first, then choose their mounted folder; Windows also supports UNC paths."
        );
        // Do not contact the filesystem here: disconnected shares must remain saveable.
        Ok(())
    }
}
#[derive(Clone)]
pub struct Paths {
    pub settings: PathBuf,
    pub store: Store,
    pub legacy_settings: PathBuf,
}
impl Paths {
    pub fn user() -> Result<Self> {
        let config = dirs::config_dir().context("Cannot determine your settings folder")?;
        let data = dirs::data_local_dir().context("Cannot determine your data folder")?;
        // Keep the original storage paths so SignalSort retains tokens and durable undo.
        Ok(Self {
            settings: config.join("LocalTools/MediaRenamerRust/settings.json"),
            store: Store {
                folder: data.join("LocalTools/MediaRenamerRust/history"),
            },
            legacy_settings: config.join("LocalTools/MediaRenamer/settings.json"),
        })
    }
    pub fn load(&self) -> Result<Settings> {
        if self.settings.exists() {
            return serde_json::from_reader(fs::File::open(&self.settings)?)
                .context("Cannot read saved Rust settings");
        }
        // Copy the token on first launch; never modify legacy settings/history.
        if self.legacy_settings.exists() {
            let settings: Settings =
                serde_json::from_reader(fs::File::open(&self.legacy_settings)?)
                    .context("Cannot import the saved token from the legacy settings folder")?;
            self.save(&settings)?;
            return Ok(settings);
        }
        Ok(Settings::default())
    }
    pub fn save(&self, settings: &Settings) -> Result<()> {
        atomic_json(&self.settings, settings).context("Could not save your settings")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_settings_and_offline_locations_remain_compatible() {
        let old: Settings = serde_json::from_str(r#"{"tmdb_token":"existing-token"}"#).unwrap();
        assert_eq!(old.tmdb_token, "existing-token");
        assert!(old.locations.is_empty() && old.last_location.is_none());
        let location: MediaLocation =
            serde_json::from_str(r#"{"id":"nas","name":"NAS TV","path":"/mnt/offline-share/TV"}"#)
                .unwrap();
        assert!(location.recursive);
        assert!(location.validate().is_ok());
        let mut relative = location.clone();
        relative.path = "relative/folder".into();
        assert!(relative.validate().is_err());
        relative.path = "smb://user:password@nas/TV".into();
        assert!(relative.validate().is_err());
        relative.path = "~/Videos".into();
        assert!(relative.validate().is_ok());
        let settings = Settings {
            locations: vec![location],
            last_location: Some("nas".into()),
            ..old
        };
        let encoded = serde_json::to_vec(&settings).unwrap();
        let decoded: Settings = serde_json::from_slice(&encoded).unwrap();
        assert!(settings == decoded);
    }
    #[test]
    fn persistent_private_settings_and_one_time_import() {
        let temp = tempfile::tempdir().unwrap();
        let paths = Paths {
            settings: temp.path().join("rust/settings.json"),
            store: Store {
                folder: temp.path().join("history"),
            },
            legacy_settings: temp.path().join("legacy/settings.json"),
        };
        atomic_json(
            &paths.legacy_settings,
            &Settings {
                tmdb_token: "imported-token".into(),
                ..Settings::default()
            },
        )
        .unwrap();
        assert_eq!(paths.load().unwrap().tmdb_token, "imported-token");
        paths.save(&Settings::default()).unwrap();
        assert!(paths.load().unwrap().tmdb_token.is_empty());
        assert_eq!(
            serde_json::from_reader::<_, Settings>(fs::File::open(&paths.legacy_settings).unwrap())
                .unwrap()
                .tmdb_token,
            "imported-token"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&paths.settings).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }
}
