//! Historique de navigation : un fichier `history.jsonl` (une visite par ligne), jamais alimenté
//! par les onglets privés.

use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub url: String,
    pub title: String,
    /// Secondes depuis 1970.
    pub time: u64,
}

const MAX: usize = 10_000;

fn path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    Some(data.join("brawzer/history.jsonl"))
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn load() -> Vec<Entry> {
    let Some(text) = path().and_then(|p| std::fs::read_to_string(p).ok()) else { return Vec::new() };
    let mut all: Vec<Entry> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    if all.len() > MAX {
        all.drain(..all.len() - MAX);
    }
    all
}

pub fn append(entry: &Entry) {
    let Some(p) = path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p)
        && let Ok(line) = serde_json::to_string(entry)
    {
        let _ = writeln!(f, "{line}");
    }
}

pub fn clear() {
    if let Some(p) = path() {
        let _ = std::fs::remove_file(p);
    }
}

/// « il y a 5 min », « il y a 2 h », « il y a 3 j ».
pub fn ago(time: u64, now: u64) -> String {
    let s = now.saturating_sub(time);
    match s {
        0..=59 => "à l'instant".to_owned(),
        60..=3599 => format!("il y a {} min", s / 60),
        3600..=86_399 => format!("il y a {} h", s / 3600),
        _ => format!("il y a {} j", s / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_times() {
        assert_eq!(ago(100, 130), "à l'instant");
        assert_eq!(ago(0, 300), "il y a 5 min");
        assert_eq!(ago(0, 7300), "il y a 2 h");
        assert_eq!(ago(0, 3 * 86_400 + 5), "il y a 3 j");
    }
}
