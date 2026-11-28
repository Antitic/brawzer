//! Catalogue des listes de filtres proposées dans about:settings.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// Pubs et trackers.
    Base,
    /// Listes maintenues par l'équipe uBlock Origin (dont les correctifs YouTube).
    UBlock,
    /// Listes pour les sites français.
    French,
    /// Bandeaux cookies, popups de newsletter et autres nuisances.
    Annoyances,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::Base => "EasyList + EasyPrivacy",
            Category::UBlock => "Listes uBlock Origin",
            Category::French => "AdGuard + listes FR",
            Category::Annoyances => "Bandeaux cookies et popups",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilterList {
    /// Identifiant stable, utilisé dans le fichier de réglages et comme nom de fichier en cache.
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub url: &'static str,
    pub category: Category,
    pub default_enabled: bool,
}

const fn list(id: &'static str, name: &'static str, description: &'static str, url: &'static str, category: Category) -> FilterList {
    FilterList { id, name, description, url, category, default_enabled: true }
}

/// Toutes les listes connues. Toutes sont activées par défaut.
pub const CATALOG: &[FilterList] = &[
    list("easylist", "EasyList", "Pubs sur les sites anglophones et internationaux.", "https://easylist.to/easylist/easylist.txt", Category::Base),
    list(
        "easyprivacy",
        "EasyPrivacy",
        "Scripts de pistage, pixels espions et requêtes de mesure d'audience.",
        "https://easylist.to/easylist/easyprivacy.txt",
        Category::Base,
    ),
    list(
        "ublock-filters",
        "uBlock filters",
        "Filtres principaux de uBlock Origin, dont les pubs vidéo.",
        "https://ublockorigin.github.io/uAssets/filters/filters.txt",
        Category::UBlock,
    ),
    list(
        "ublock-privacy",
        "uBlock filters – Privacy",
        "Pistage non couvert par EasyPrivacy.",
        "https://ublockorigin.github.io/uAssets/filters/privacy.txt",
        Category::UBlock,
    ),
    list(
        "ublock-badware",
        "uBlock filters – Badware risks",
        "Sites d'arnaque, faux téléchargements, malwares.",
        "https://ublockorigin.github.io/uAssets/filters/badware.txt",
        Category::UBlock,
    ),
    list(
        "ublock-quick-fixes",
        "uBlock filters – Quick fixes",
        "Correctifs rapides, souvent pour YouTube.",
        "https://ublockorigin.github.io/uAssets/filters/quick-fixes.txt",
        Category::UBlock,
    ),
    list(
        "ublock-unbreak",
        "uBlock filters – Unbreak",
        "Exceptions qui réparent les sites cassés par les autres listes.",
        "https://ublockorigin.github.io/uAssets/filters/unbreak.txt",
        Category::UBlock,
    ),
    list("adguard-base", "AdGuard Base", "Liste de base d'AdGuard.", "https://filters.adtidy.org/extension/ublock/filters/2.txt", Category::French),
    list(
        "adguard-tracking",
        "AdGuard Tracking Protection",
        "Protection contre le pistage d'AdGuard.",
        "https://filters.adtidy.org/extension/ublock/filters/3.txt",
        Category::French,
    ),
    list(
        "adguard-french",
        "AdGuard Français",
        "Pubs sur les sites français.",
        "https://filters.adtidy.org/extension/ublock/filters/16.txt",
        Category::French,
    ),
    list(
        "liste-fr",
        "EasyList Liste FR",
        "Pubs sur les sites français, par l'équipe EasyList.",
        "https://easylist-downloads.adblockplus.org/liste_fr.txt",
        Category::French,
    ),
    list(
        "ublock-cookies",
        "uBlock – Cookie notices",
        "Masque les bandeaux de consentement aux cookies.",
        "https://ublockorigin.github.io/uAssets/filters/annoyances-cookies.txt",
        Category::Annoyances,
    ),
    list(
        "fanboy-cookiemonster",
        "EasyList Cookie",
        "Bandeaux cookies, liste EasyList.",
        "https://secure.fanboy.co.nz/fanboy-cookiemonster.txt",
        Category::Annoyances,
    ),
    list(
        "ublock-annoyances",
        "uBlock – Other annoyances",
        "Popups de newsletter, demandes de notifications, bannières d'application.",
        "https://ublockorigin.github.io/uAssets/filters/annoyances-others.txt",
        Category::Annoyances,
    ),
];

pub fn find(id: &str) -> Option<&'static FilterList> {
    CATALOG.iter().find(|l| l.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_file_safe() {
        let mut ids: Vec<_> = CATALOG.iter().map(|l| l.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), CATALOG.len());
        for id in ids {
            assert!(id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{id}");
        }
    }

    #[test]
    fn every_category_has_lists() {
        for c in [Category::Base, Category::UBlock, Category::French, Category::Annoyances] {
            assert!(CATALOG.iter().any(|l| l.category == c));
        }
    }
}
