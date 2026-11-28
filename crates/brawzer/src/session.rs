//! Sauvegarde et restauration de la session : espaces, onglets ouverts, onglet actif.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub spaces: Vec<SpaceSession>,
    pub active_space: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SpaceSession {
    pub urls: Vec<String>,
    pub active: usize,
}

impl Session {
    pub fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "brawzer").map(|d| d.data_dir().join("session.json"))
    }

    pub fn load() -> Option<Self> {
        let text = fs::read_to_string(Self::path()?).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let tmp = path.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_vec_pretty(self)
            && fs::write(&tmp, json).is_ok()
        {
            let _ = fs::rename(&tmp, &path);
        }
    }
}
