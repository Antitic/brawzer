//! Téléchargement et cache local des listes de filtres.
//!
//! Chaque liste est gardée dans `<dossier>/<id>.txt`, avec à côté `<id>.json` qui retient
//! la date du dernier téléchargement et l'ETag du serveur. Ladybird lit ensuite ces
//! fichiers avec `--content-blocker-list`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::catalog::FilterList;

#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("accès au cache impossible ({path}) : {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("téléchargement de {url} impossible : {message}")]
    Download { url: String, message: String },
    #[error("{url} n'a pas renvoyé une liste de filtres")]
    NotAFilterList { url: String },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ListMeta {
    /// Secondes depuis l'époque Unix.
    pub fetched_at: u64,
    pub etag: Option<String>,
    pub rule_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateOutcome {
    Downloaded { rules: usize },
    NotModified,
}

pub struct FilterCache {
    dir: PathBuf,
}

impl FilterCache {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// `~/.cache/brawzer/filters`.
    pub fn default_dir() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "brawzer").map(|d| d.cache_dir().join("filters"))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn list_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.txt"))
    }

    fn meta_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    pub fn meta(&self, id: &str) -> Option<ListMeta> {
        let text = fs::read_to_string(self.meta_path(id)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn read(&self, id: &str) -> Option<String> {
        fs::read_to_string(self.list_path(id)).ok()
    }

    /// Vrai si la liste manque ou date de plus de `max_age`.
    pub fn is_stale(&self, id: &str, max_age: Duration) -> bool {
        match self.meta(id) {
            Some(meta) if self.list_path(id).exists() => now().saturating_sub(meta.fetched_at) > max_age.as_secs(),
            _ => true,
        }
    }

    /// Enregistre une liste déjà téléchargée.
    pub fn store(&self, id: &str, text: &str, etag: Option<String>) -> Result<ListMeta, CacheError> {
        let io_err = |path: PathBuf| move |source| CacheError::Io { path, source };
        fs::create_dir_all(&self.dir).map_err(io_err(self.dir.clone()))?;
        let meta = ListMeta { fetched_at: now(), etag, rule_count: count_rules(text) };
        write_atomic(&self.list_path(id), text.as_bytes()).map_err(io_err(self.list_path(id)))?;
        let json = serde_json::to_vec_pretty(&meta).expect("ListMeta se sérialise toujours");
        write_atomic(&self.meta_path(id), &json).map_err(io_err(self.meta_path(id)))?;
        Ok(meta)
    }

    /// Télécharge la liste si le serveur a une version plus récente que celle en cache.
    pub fn update(&self, list: &FilterList) -> Result<UpdateOutcome, CacheError> {
        let previous = self.meta(list.id).filter(|_| self.list_path(list.id).exists());
        let download_err = |message: String| CacheError::Download { url: list.url.into(), message };

        let agent: ureq::Agent =
            ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(60))).http_status_as_error(false).build().into();
        let mut request = agent.get(list.url).header("User-Agent", "Brawzer filter updater");
        if let Some(etag) = previous.as_ref().and_then(|m| m.etag.as_deref()) {
            request = request.header("If-None-Match", etag);
        }
        let mut response = request.call().map_err(|e| download_err(e.to_string()))?;

        match response.status().as_u16() {
            304 => {
                // Rien de neuf : on rafraîchit juste la date pour ne pas redemander tout de suite.
                if let Some(mut meta) = previous {
                    meta.fetched_at = now();
                    let json = serde_json::to_vec_pretty(&meta).expect("ListMeta se sérialise toujours");
                    write_atomic(&self.meta_path(list.id), &json).map_err(|source| CacheError::Io { path: self.meta_path(list.id), source })?;
                }
                Ok(UpdateOutcome::NotModified)
            }
            200 => {
                let etag = response.headers().get("etag").and_then(|v| v.to_str().ok()).map(str::to_owned);
                let text = response.body_mut().with_config().limit(64 * 1024 * 1024).read_to_string().map_err(|e| download_err(e.to_string()))?;
                if !looks_like_filter_list(&text) {
                    return Err(CacheError::NotAFilterList { url: list.url.into() });
                }
                let meta = self.store(list.id, &text, etag)?;
                Ok(UpdateOutcome::Downloaded { rules: meta.rule_count })
            }
            status => Err(download_err(format!("réponse HTTP {status}"))),
        }
    }

    /// Écrit les règles personnelles (zappeur compris) dans un fichier lisible par Ladybird.
    pub fn write_custom_rules(&self, rules: &[String]) -> Result<PathBuf, CacheError> {
        let path = self.dir.join("custom.txt");
        fs::create_dir_all(&self.dir).map_err(|source| CacheError::Io { path: self.dir.clone(), source })?;
        let mut text = String::from("! Règles personnelles de Brawzer\n");
        for rule in rules {
            text.push_str(rule.trim());
            text.push('\n');
        }
        write_atomic(&path, text.as_bytes()).map_err(|source| CacheError::Io { path: path.clone(), source })?;
        Ok(path)
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Nombre de règles : lignes non vides qui ne sont pas des commentaires.
pub fn count_rules(text: &str) -> usize {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('!') && !(l.starts_with('[') && l.ends_with(']'))).count()
}

/// Une page d'erreur HTML ou un portail captif ne doit pas remplacer une vraie liste.
fn looks_like_filter_list(text: &str) -> bool {
    let head = text.trim_start();
    let lower: String = head.chars().take(64).collect::<String>().to_ascii_lowercase();
    !lower.starts_with("<!doctype") && !lower.starts_with("<html") && count_rules(text) > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_read_and_staleness() {
        let dir = tempfile::tempdir().unwrap();
        let cache = FilterCache::new(dir.path());
        assert!(cache.is_stale("easylist", Duration::from_secs(3600)));
        let meta = cache.store("easylist", "! titre\n||ads.example^\n##.banner\n\n", Some("\"abc\"".into())).unwrap();
        assert_eq!(meta.rule_count, 2);
        assert_eq!(cache.read("easylist").unwrap().lines().count(), 4);
        assert!(!cache.is_stale("easylist", Duration::from_secs(3600)));
        assert_eq!(cache.meta("easylist").unwrap().etag.as_deref(), Some("\"abc\""));
    }

    #[test]
    fn rejects_html() {
        assert!(!looks_like_filter_list("<!DOCTYPE html><html>portail</html>"));
        assert!(!looks_like_filter_list("! seulement des commentaires\n"));
        assert!(looks_like_filter_list("[Adblock Plus 2.0]\n||x.com^\n"));
    }

    #[test]
    fn custom_rules_file() {
        let dir = tempfile::tempdir().unwrap();
        let cache = FilterCache::new(dir.path());
        let path = cache.write_custom_rules(&["example.com##.pub ".into()]).unwrap();
        assert!(fs::read_to_string(path).unwrap().contains("example.com##.pub\n"));
    }
}
