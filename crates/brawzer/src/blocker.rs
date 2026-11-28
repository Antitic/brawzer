//! Préparation du bouclier au démarrage : listes en cache, règles personnelles, et options
//! Ladybird correspondantes.

use std::sync::Arc;
use std::time::Duration;

use brawzer_settings::Settings;
use brawzer_shield::{CATALOG, Classifier, FilterCache, UpdateOutcome, engine::TRACKER_LIST_IDS};

/// Âge au-delà duquel une liste est retéléchargée.
pub const MAX_AGE: Duration = Duration::from_secs(24 * 3600);

pub fn cache() -> Option<FilterCache> {
    FilterCache::default_dir().map(FilterCache::new)
}

fn enabled_lists(settings: &Settings) -> impl Iterator<Item = &'static brawzer_shield::FilterList> + '_ {
    CATALOG.iter().filter(|l| settings.shield.list_enabled(l.id, l.default_enabled))
}

/// Options Ladybird du bouclier : les listes en cache et les règles personnelles.
pub fn ladybird_args(settings: &Settings) -> Vec<String> {
    if !settings.shield.enabled {
        return vec!["--disable-content-blocker".into()];
    }
    let Some(cache) = cache() else { return Vec::new() };
    let mut args = Vec::new();
    for list in enabled_lists(settings) {
        let path = cache.list_path(list.id);
        if path.exists() {
            args.push("--content-blocker-list".into());
            args.push(path.display().to_string());
        }
    }
    if let Ok(path) = cache.write_custom_rules(&settings.shield.custom_rules) {
        args.push("--content-blocker-list".into());
        args.push(path.display().to_string());
    }
    args
}

/// Vrai si aucune liste activée n'est en cache (premier lancement).
pub fn nothing_cached(settings: &Settings) -> bool {
    cache().is_none_or(|c| enabled_lists(settings).all(|l| !c.list_path(l.id).exists()))
}

/// Met à jour les listes activées. `force` : même celles qui sont récentes.
/// Renvoie le nombre de listes téléchargées et les erreurs rencontrées.
pub fn update_lists(settings: &Settings, force: bool) -> (usize, Vec<String>) {
    let Some(cache) = cache() else { return (0, vec!["aucun dossier de cache".into()]) };
    let mut downloaded = 0;
    let mut errors = Vec::new();
    for list in enabled_lists(settings) {
        if !force && !cache.is_stale(list.id, MAX_AGE) {
            continue;
        }
        match cache.update(list) {
            Ok(UpdateOutcome::Downloaded { .. }) => downloaded += 1,
            Ok(UpdateOutcome::NotModified) => {}
            Err(e) => {
                log::warn!("{e}");
                errors.push(format!("{} : {e}", list.name));
            }
        }
    }
    (downloaded, errors)
}

/// Classe les ressources bloquées en pubs ou trackers, à partir des listes anti-pistage en cache.
pub fn classifier() -> Arc<Classifier> {
    let texts: Vec<String> = cache().map(|c| TRACKER_LIST_IDS.iter().filter_map(|id| c.read(id)).collect()).unwrap_or_default();
    Arc::new(Classifier::new(texts.iter().map(String::as_str)))
}
