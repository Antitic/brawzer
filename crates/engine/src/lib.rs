//! Pilotage du moteur de rendu.
//!
//! Brawzer dessine son interface en Rust ; les pages sont rendues par Ladybird. Ce crate
//! cache la différence entre deux moteurs :
//! - `ladybird` (feature `ladybird`) : le vrai moteur, par le pont C++ de `bridge/` ;
//! - `stub` : un moteur factice qui accepte les commandes et renvoie des événements de
//!   navigation, pour développer l'interface sans compiler Ladybird.
//!
//! Le moteur tourne sur son propre fil. Les commandes peuvent être envoyées depuis
//! n'importe quel fil ; les événements arrivent par le rappel passé à [`start`].

use std::sync::Arc;

pub mod keycodes;
#[cfg(feature = "ladybird")]
mod ladybird;
mod stub;

pub type ViewId = u64;

/// Image d'une page, en RGBA 8 bits, lignes contiguës.
#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

impl std::fmt::Debug for Frame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Frame({}x{})", self.width, self.height)
    }
}

#[derive(Debug, Clone)]
pub enum Event {
    /// Le moteur est prêt à créer des vues.
    Ready,
    Frame {
        view: ViewId,
        frame: Frame,
    },
    Title {
        view: ViewId,
        title: String,
    },
    Url {
        view: ViewId,
        url: String,
    },
    /// Icône du site (`None` : plus d'icône).
    Favicon {
        view: ViewId,
        frame: Option<Frame>,
    },
    LoadStart {
        view: ViewId,
    },
    LoadFinish {
        view: ViewId,
        url: String,
    },
    /// La page a ouvert une nouvelle fenêtre ou un nouvel onglet ; le moteur a déjà créé la vue.
    NewView {
        opener: ViewId,
        view: ViewId,
    },
    /// Le bloqueur de Ladybird a empêché le chargement d'une ressource.
    Blocked {
        view: ViewId,
        host: String,
        kind: String,
    },
    Cursor {
        view: ViewId,
        cursor: Cursor,
    },
    /// Le processus qui rendait la page s'est arrêté.
    Crashed {
        view: ViewId,
    },
    /// Le moteur s'est arrêté (code de sortie).
    Exited {
        code: i32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    Default,
    Pointer,
    Text,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub logo: bool,
}

impl Modifiers {
    /// Masque `Web::UIEvents::KeyModifier` de Ladybird.
    pub fn bits(self) -> i32 {
        (self.alt as i32) | (self.ctrl as i32) << 1 | (self.shift as i32) << 2 | (self.logo as i32) << 3
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    None = 0,
    Primary = 1,
    Secondary = 2,
    Middle = 4,
    Back = 8,
    Forward = 16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
    Down = 0,
    Up = 1,
    Move = 2,
    Leave = 3,
    Wheel = 5,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseEvent {
    pub kind: MouseKind,
    /// Position en pixels physiques, relative au coin de la page.
    pub x: i32,
    pub y: i32,
    pub button: MouseButton,
    /// Boutons enfoncés (somme des valeurs de [`MouseButton`]).
    pub buttons: i32,
    pub modifiers: Modifiers,
    pub wheel_x: f64,
    pub wheel_y: f64,
    pub click_count: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub pressed: bool,
    /// Code Ladybird, voir [`keycodes`].
    pub code: u32,
    /// Caractère produit, `0` sinon.
    pub code_point: u32,
    pub modifiers: Modifiers,
    pub repeat: bool,
}

/// Options de démarrage, passées à Ladybird comme sur sa ligne de commande.
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub args: Vec<String>,
}

pub trait Engine: Send + Sync {
    /// Crée une vue. `private` : sans cookies ni historique persistants.
    fn create_view(&self, width: u32, height: u32, private: bool) -> ViewId;
    fn close_view(&self, view: ViewId);
    fn load(&self, view: ViewId, url: &str);
    /// `delta` : -1 pour revenir en arrière, 1 pour avancer.
    fn traverse_history(&self, view: ViewId, delta: i32);
    fn reload(&self, view: ViewId);
    fn stop(&self, view: ViewId);
    /// Taille en pixels physiques et facteur d'échelle de l'écran.
    fn resize(&self, view: ViewId, width: u32, height: u32, scale: f64);
    fn set_visible(&self, view: ViewId, visible: bool);
    fn mouse(&self, view: ViewId, event: MouseEvent);
    fn key(&self, view: ViewId, event: KeyEvent);
    fn run_javascript(&self, view: ViewId, script: &str);
    /// Mode sombre forcé pour l'hôte affiché dans cette vue.
    fn set_force_dark(&self, view: ViewId, enabled: bool);
    /// Mode sombre forcé par défaut, pour les hôtes sans réglage propre.
    fn set_force_dark_default(&self, enabled: bool);
    /// Active ou désactive le bloqueur de Ladybird pour un site.
    fn set_shield_for_site(&self, host: &str, enabled: bool);
    /// Nom du moteur, pour about:settings.
    fn name(&self) -> &'static str;
    /// Vrai si les pages sont vraiment rendues (faux pour le moteur factice).
    fn renders_pages(&self) -> bool;
    fn quit(&self);
}

pub type EventSink = Box<dyn Fn(Event) + Send + Sync + 'static>;

/// Démarre le moteur sur un fil dédié. Le vrai moteur Ladybird s'il a été compilé, le
/// moteur factice sinon.
pub fn start(config: Config, sink: EventSink) -> Arc<dyn Engine> {
    #[cfg(feature = "ladybird")]
    {
        ladybird::start(config, sink)
    }
    #[cfg(not(feature = "ladybird"))]
    {
        let _ = config;
        stub::start(sink)
    }
}

/// Démarre le moteur factice, quel que soit le moteur compilé (tests).
pub fn start_stub(sink: EventSink) -> Arc<dyn Engine> {
    stub::start(sink)
}
