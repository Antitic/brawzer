//! Moteur de blocage local, construit à partir des listes en cache.
//!
//! Ladybird bloque lui-même les requêtes à partir des mêmes fichiers. Ce moteur sert à
//! Brawzer pour classer ce qui a été bloqué (pub ou tracker), vérifier les règles du
//! zappeur et calculer les sélecteurs cosmétiques d'une page.

use std::collections::HashSet;

use adblock::Engine;
use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;

/// Ce que le moteur décide pour une requête.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub blocked: bool,
    /// Ressource neutre de remplacement (`$redirect`), si la règle en demande une.
    pub redirect: Option<String>,
    /// La règle qui a décidé, pour l'affichage dans le tableau de bord.
    pub filter: Option<String>,
}

pub struct Shield {
    engine: Engine,
    rule_count: usize,
}

impl Shield {
    /// Construit le moteur à partir du texte de plusieurs listes.
    pub fn from_lists<'a>(lists: impl IntoIterator<Item = &'a str>) -> Self {
        let mut set = FilterSet::new(true);
        let mut rule_count = 0;
        for text in lists {
            set.add_filter_list(text.to_owned(), ParseOptions::default());
            rule_count += crate::cache::count_rules(text);
        }
        Self { engine: Engine::new_with_filter_set(set), rule_count }
    }

    pub fn rule_count(&self) -> usize {
        self.rule_count
    }

    /// `kind` suit les types de ressource d'Adblock Plus : `script`, `image`, `xmlhttprequest`,
    /// `stylesheet`, `subdocument`, `media`, `font`, `ping`, `websocket`, `document`, `other`.
    pub fn check(&self, url: &str, source_url: &str, kind: &str) -> Verdict {
        let Ok(request) = Request::new(url, source_url, kind, "GET") else {
            return Verdict { blocked: false, redirect: None, filter: None };
        };
        let result = self.engine.check_network_request(&request);
        Verdict {
            blocked: result.filter.is_some() && (result.exception.is_none() || result.important),
            redirect: result.redirect,
            filter: result.filter.and_then(|f| f.raw_line),
        }
    }

    /// Sélecteurs CSS à masquer sur cette page (règles `##` propres au site).
    pub fn hidden_selectors(&self, page_url: &str) -> HashSet<String> {
        self.engine.url_cosmetic_resources(page_url).hide_selectors
    }
}

/// Règle de zappeur : masque `selector` sur `host` uniquement.
/// Renvoie `None` si le sélecteur ne donne pas une règle valide.
pub fn zapper_rule(host: &str, selector: &str) -> Option<String> {
    let host = host.trim().trim_start_matches("www.");
    let selector = selector.trim();
    if host.is_empty() || selector.is_empty() || host.contains(['#', ',', '/', ' ']) || selector.contains('\n') {
        return None;
    }
    let rule = format!("{host}##{selector}");
    match adblock::lists::parse_filter(&rule, true, ParseOptions::default()) {
        Ok(adblock::lists::ParsedLine::Cosmetic(_)) => Some(rule),
        _ => None,
    }
}

/// Classe les ressources bloquées par Ladybird en « pubs » ou « trackers ».
pub struct Classifier {
    trackers: Shield,
}

impl std::fmt::Debug for Classifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Classifier({} règles)", self.trackers.rule_count())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockedKind {
    Ad,
    Tracker,
}

impl Classifier {
    /// `tracker_lists` : le texte des listes anti-pistage (EasyPrivacy, uBlock Privacy, AdGuard Tracking).
    pub fn new<'a>(tracker_lists: impl IntoIterator<Item = &'a str>) -> Self {
        Self { trackers: Shield::from_lists(tracker_lists) }
    }

    pub fn classify(&self, blocked_host: &str, kind: &str, page_url: &str) -> BlockedKind {
        let url = format!("https://{blocked_host}/");
        if self.trackers.check(&url, page_url, kind).blocked { BlockedKind::Tracker } else { BlockedKind::Ad }
    }
}

/// Identifiants des listes du catalogue qui visent le pistage.
pub const TRACKER_LIST_IDS: &[&str] = &["easyprivacy", "ublock-privacy", "adguard-tracking"];

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "\
||ads.example.com^
||tracker.example.net^$third-party
@@||ads.example.com/allowed.js
example.org##.banner-pub
";

    #[test]
    fn blocks_and_allows() {
        let shield = Shield::from_lists([LIST]);
        assert_eq!(shield.rule_count(), 4);
        assert!(shield.check("https://ads.example.com/pub.js", "https://news.fr/", "script").blocked);
        assert!(!shield.check("https://ads.example.com/allowed.js", "https://news.fr/", "script").blocked);
        assert!(shield.check("https://tracker.example.net/p.gif", "https://news.fr/", "image").blocked);
        assert!(!shield.check("https://news.fr/logo.png", "https://news.fr/", "image").blocked);
    }

    #[test]
    fn cosmetic_selectors() {
        let shield = Shield::from_lists([LIST]);
        assert!(shield.hidden_selectors("https://example.org/page").contains(".banner-pub"));
        assert!(shield.hidden_selectors("https://other.org/").is_empty());
    }

    #[test]
    fn zapper_rules() {
        assert_eq!(zapper_rule("www.lemonde.fr", "div.pub > a").as_deref(), Some("lemonde.fr##div.pub > a"));
        assert_eq!(zapper_rule("", ".x"), None);
        assert_eq!(zapper_rule("a.com", ""), None);
        assert_eq!(zapper_rule("a.com/x", ".y"), None);
    }

    #[test]
    fn classifies_trackers() {
        let classifier = Classifier::new(["||stats.example^\n"]);
        assert_eq!(classifier.classify("stats.example", "script", "https://a.fr/"), BlockedKind::Tracker);
        assert_eq!(classifier.classify("ads.example", "script", "https://a.fr/"), BlockedKind::Ad);
    }
}
