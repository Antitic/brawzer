//! Bouclier de Brawzer : pubs (YouTube compris) et trackers.
//!
//! - [`catalog`] : les listes de filtres proposées.
//! - [`cache`] : leur téléchargement et leur stockage local, lus ensuite par Ladybird.
//! - [`engine`] : un moteur local pour classer, vérifier les règles du zappeur et les sélecteurs.
//! - [`youtube`] : le script qui retire les pubs du lecteur YouTube.

pub mod cache;
pub mod catalog;
pub mod engine;
pub mod youtube;

pub use cache::{FilterCache, UpdateOutcome};
pub use catalog::{CATALOG, Category, FilterList};
pub use engine::{BlockedKind, Classifier, Shield, Verdict, zapper_rule};

/// Statistiques du bouclier pour une page ou une période.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub ads: u64,
    pub trackers: u64,
}

impl Stats {
    pub fn record(&mut self, kind: BlockedKind) {
        match kind {
            BlockedKind::Ad => self.ads += 1,
            BlockedKind::Tracker => self.trackers += 1,
        }
    }

    pub fn total(&self) -> u64 {
        self.ads + self.trackers
    }

    /// Estimation grossière des données économisées, en octets : une pub pèse en moyenne
    /// bien plus qu'un pixel de suivi.
    pub fn estimated_bytes_saved(&self) -> u64 {
        self.ads * 38_000 + self.trackers * 12_000
    }
}
