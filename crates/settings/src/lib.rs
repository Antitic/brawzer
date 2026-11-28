//! Réglages de Brawzer.
//!
//! Tout ce que montre `about:settings` vit ici. Les réglages sont stockés dans
//! `~/.config/brawzer/settings.toml`. Chaque champ a une valeur par défaut, donc un
//! fichier incomplet ou écrit par une ancienne version se charge sans erreur.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("lecture ou écriture de {path} impossible : {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("fichier de réglages invalide ({path}) : {source}")]
    Parse { path: PathBuf, source: toml::de::Error },
    #[error("sérialisation des réglages impossible : {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("aucun dossier de configuration trouvé pour l'utilisateur")]
    NoConfigDir,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    /// Version du fichier, pour migrer les anciens réglages.
    pub schema: u32,
    pub general: General,
    pub appearance: Appearance,
    pub tabs: Tabs,
    pub shield: Shield,
    pub privacy: Privacy,
    pub dns: Dns,
    pub proton_pass: ProtonPass,
    pub snowflake: SnowflakeSettings,
    pub tor: TorSettings,
    /// Nom personnalisé des pages `about:` (identifiant de la page → nom).
    pub about_names: BTreeMap<String, String>,
    pub shortcuts: Shortcuts,
    pub updates: Updates,
    /// Réglages propres à un site, indexés par nom d'hôte.
    pub sites: BTreeMap<String, SiteOverrides>,
}

// ---------- Général ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub search_engine: SearchEngine,
    pub restore_session: bool,
    /// Dossier de téléchargement. `None` : le dossier Téléchargements de l'utilisateur.
    pub download_dir: Option<PathBuf>,
}

impl Default for General {
    fn default() -> Self {
        Self { search_engine: SearchEngine::DuckDuckGo, restore_session: true, download_dir: None }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SearchEngine {
    DuckDuckGo,
    Startpage,
    Brave,
    /// Modèle d'URL contenant `{q}`, remplacé par la requête encodée.
    Custom {
        name: String,
        template: String,
    },
}

impl SearchEngine {
    pub const BUILT_IN: [SearchEngine; 3] = [SearchEngine::DuckDuckGo, SearchEngine::Startpage, SearchEngine::Brave];

    pub fn name(&self) -> &str {
        match self {
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Startpage => "Startpage",
            Self::Brave => "Brave Search",
            Self::Custom { name, .. } => name,
        }
    }

    pub fn template(&self) -> &str {
        match self {
            Self::DuckDuckGo => "https://duckduckgo.com/?q={q}",
            Self::Startpage => "https://www.startpage.com/do/search?q={q}",
            Self::Brave => "https://search.brave.com/search?q={q}",
            Self::Custom { template, .. } => template,
        }
    }
}

// ---------- Apparence ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: Theme,
    pub layout: Layout,
    /// Largeur de la sidebar, en pixels logiques.
    pub sidebar_width: u32,
    /// Taille de l'interface, en pourcents.
    pub ui_scale: u32,
    /// La fenêtre prend la teinte du site ouvert.
    pub site_tint_line: bool,
    /// Boutons de fenêtre dessinés par Brawzer (sans barre de titre du système). Demande un redémarrage.
    pub custom_window_buttons: bool,
    pub animations: Animations,
    pub force_dark: ForceDark,
    /// Luminosité du fond recalculé par le mode sombre forcé, en pourcents.
    pub dark_intensity: u8,
}

impl Appearance {
    pub const SIDEBAR_MIN: u32 = 200;
    pub const SIDEBAR_MAX: u32 = 420;
    pub const SCALE_MIN: u32 = 80;
    pub const SCALE_MAX: u32 = 130;

    /// Ramène les valeurs numériques dans leurs bornes (fichier modifié à la main, par exemple).
    pub fn clamp(&mut self) {
        self.sidebar_width = self.sidebar_width.clamp(Self::SIDEBAR_MIN, Self::SIDEBAR_MAX);
        self.ui_scale = self.ui_scale.clamp(Self::SCALE_MIN, Self::SCALE_MAX);
        self.dark_intensity = self.dark_intensity.min(100);
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            layout: Layout::Sidebar,
            sidebar_width: 252,
            ui_scale: 85,
            site_tint_line: true,
            custom_window_buttons: false,
            animations: Animations::Rich,
            force_dark: ForceDark::IfMissing,
            dark_intensity: 70,
        }
    }
}

/// Thème de l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Suit le thème du système.
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    /// Deux lignes fines au-dessus de la page : onglets, puis adresse.
    Top,
    /// Sidebar à la Arc/Zen, largeur réglable.
    Sidebar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Animations {
    None,
    Subtle,
    Rich,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ForceDark {
    Never,
    /// Seulement pour les sites sans thème sombre.
    IfMissing,
    Always,
}

// ---------- Onglets et espaces ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tabs {
    pub spaces: Vec<Space>,
    /// Sites épinglés en panneaux, en haut de la sidebar.
    pub pins: Vec<String>,
    /// Maj+clic ouvre le lien dans une fenêtre flottante.
    pub link_preview: bool,
    pub split_view: bool,
    /// Mise en veille d'un onglet après ce nombre de minutes sans utilisation. 0 : jamais.
    pub sleep_after_minutes: u32,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            spaces: vec![
                Space { name: "Perso".into(), color: Rgb(0xff, 0x37, 0x5f), keep_session_cookies: true },
                Space { name: "Dev".into(), color: Rgb(0x0a, 0x84, 0xff), keep_session_cookies: false },
            ],
            pins: Vec::new(),
            link_preview: true,
            split_view: true,
            sleep_after_minutes: 30,
        }
    }
}

/// Un espace d'onglets. Chaque espace est un conteneur : cookies et stockage séparés.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Space {
    pub name: String,
    pub color: Rgb,
    /// `false` : espace éphémère, ses cookies sont effacés quand il se ferme.
    pub keep_session_cookies: bool,
}

/// Couleur RGB, écrite `"#rrggbb"` dans le fichier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Serialize for Rgb {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2))
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgb::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("couleur invalide : {s:?} (attendu #rrggbb)")))
    }
}

impl Rgb {
    pub fn parse(s: &str) -> Option<Self> {
        let hex = s.strip_prefix('#')?;
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        Some(Rgb(byte(0)?, byte(2)?, byte(4)?))
    }
}

// ---------- Bouclier ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shield {
    pub enabled: bool,
    /// Identifiants des listes du catalogue (voir `brawzer-shield`) et leur état.
    pub lists: BTreeMap<String, bool>,
    /// Règles personnelles, au format Adblock Plus / uBlock (zappeur compris).
    pub custom_rules: Vec<String>,
    /// Sites sur lesquels le bouclier est désactivé.
    pub disabled_sites: BTreeSet<String>,
    pub auto_update_lists: bool,
}

impl Default for Shield {
    fn default() -> Self {
        Self {
            enabled: true,
            // Vide : chaque liste du catalogue garde son état par défaut.
            lists: BTreeMap::new(),
            custom_rules: Vec::new(),
            disabled_sites: BTreeSet::new(),
            auto_update_lists: true,
        }
    }
}

impl Shield {
    pub fn list_enabled(&self, id: &str, default: bool) -> bool {
        self.lists.get(id).copied().unwrap_or(default)
    }

    pub fn enabled_for(&self, host: &str) -> bool {
        self.enabled && !self.disabled_sites.contains(host)
    }
}

// ---------- Vie privée ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Privacy {
    pub https_only: bool,
    pub clean_urls: bool,
    /// Désactivé par défaut : peut casser certains sites.
    pub anti_fingerprinting: bool,
}

impl Default for Privacy {
    fn default() -> Self {
        Self { https_only: true, clean_urls: true, anti_fingerprinting: false }
    }
}

// ---------- DNS ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dns {
    pub encrypted: bool,
    pub provider: DnsProvider,
}

impl Default for Dns {
    fn default() -> Self {
        Self { encrypted: true, provider: DnsProvider::DnsforgeNormal }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DnsProvider {
    DnsforgeNormal,
    DnsforgeClean,
    DnsforgeHard,
    Custom { host: String, port: u16 },
}

// ---------- Tor ----------

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TorSettings {
    /// Tout le navigateur passe par Tor (au démarrage suivant).
    pub enabled: bool,
    pub use_bridges: bool,
    /// Ponts, un par ligne, comme sur bridges.torproject.org.
    pub bridges: String,
}

// ---------- Snowflake ----------

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SnowflakeSettings {
    /// Lance le proxy Snowflake au démarrage de Brawzer.
    pub enabled: bool,
}

// ---------- Proton Pass ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProtonPass {
    pub autofill: bool,
    pub copy_totp_after_fill: bool,
}

impl Default for ProtonPass {
    fn default() -> Self {
        Self { autofill: true, copy_totp_after_fill: true }
    }
}

// ---------- Raccourcis ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Action {
    NewTab,
    CloseTab,
    ReopenClosedTab,
    FocusAddress,
    Reload,
    Back,
    Forward,
    ZenMode,
    ToggleLayout,
    NextSpace,
    PreviousSpace,
    NextTab,
    PreviousTab,
    ElementZapper,
    ReaderMode,
    PictureInPicture,
    SplitView,
    Downloads,
    FillPassword,
    PrivateTab,
    OpenSettings,
}

impl Action {
    pub const ALL: [Action; 21] = [
        Action::NewTab,
        Action::CloseTab,
        Action::ReopenClosedTab,
        Action::FocusAddress,
        Action::Reload,
        Action::Back,
        Action::Forward,
        Action::ZenMode,
        Action::ToggleLayout,
        Action::NextSpace,
        Action::PreviousSpace,
        Action::NextTab,
        Action::PreviousTab,
        Action::ElementZapper,
        Action::ReaderMode,
        Action::PictureInPicture,
        Action::SplitView,
        Action::Downloads,
        Action::FillPassword,
        Action::PrivateTab,
        Action::OpenSettings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Action::NewTab => "Nouvel onglet / recherche",
            Action::CloseTab => "Fermer l'onglet",
            Action::ReopenClosedTab => "Rouvrir l'onglet fermé",
            Action::FocusAddress => "Barre d'adresse",
            Action::Reload => "Recharger",
            Action::Back => "Page précédente",
            Action::Forward => "Page suivante",
            Action::ZenMode => "Mode zen",
            Action::ToggleLayout => "Basculer haut / sidebar",
            Action::NextSpace => "Espace suivant",
            Action::PreviousSpace => "Espace précédent",
            Action::NextTab => "Onglet suivant",
            Action::PreviousTab => "Onglet précédent",
            Action::ElementZapper => "Zappeur d'éléments",
            Action::ReaderMode => "Mode lecture",
            Action::PictureInPicture => "Picture-in-Picture",
            Action::SplitView => "Vue scindée",
            Action::Downloads => "Téléchargements",
            Action::FillPassword => "Remplir avec Proton Pass",
            Action::PrivateTab => "Nouvel onglet privé",
            Action::OpenSettings => "Réglages",
        }
    }

    pub fn default_shortcut(self) -> &'static str {
        match self {
            Action::NewTab => "Ctrl+T",
            Action::CloseTab => "Ctrl+W",
            Action::ReopenClosedTab => "Ctrl+Shift+T",
            Action::FocusAddress => "Ctrl+L",
            Action::Reload => "Ctrl+R",
            Action::Back => "Alt+Left",
            Action::Forward => "Alt+Right",
            Action::ZenMode => "Ctrl+Shift+Z",
            Action::ToggleLayout => "Ctrl+Shift+S",
            Action::NextSpace => "Ctrl+Alt+Right",
            Action::PreviousSpace => "Ctrl+Alt+Left",
            Action::NextTab => "Ctrl+Tab",
            Action::PreviousTab => "Ctrl+Shift+Tab",
            Action::ElementZapper => "Ctrl+Shift+X",
            Action::ReaderMode => "F9",
            Action::PictureInPicture => "Ctrl+Alt+P",
            Action::SplitView => "Ctrl+Shift+E",
            Action::Downloads => "Ctrl+Shift+J",
            Action::FillPassword => "Ctrl+Shift+L",
            Action::PrivateTab => "Ctrl+Shift+P",
            Action::OpenSettings => "Ctrl+Comma",
        }
    }
}

/// Raccourcis modifiés par l'utilisateur. Une action absente garde son raccourci par défaut.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Shortcuts(pub BTreeMap<Action, String>);

impl Shortcuts {
    pub fn get(&self, action: Action) -> &str {
        self.0.get(&action).map(String::as_str).unwrap_or(action.default_shortcut())
    }

    /// L'action liée à ce raccourci, s'il y en a une. Comparaison insensible à la casse.
    pub fn action_for(&self, chord: &str) -> Option<Action> {
        Action::ALL.into_iter().find(|a| self.get(*a).eq_ignore_ascii_case(chord))
    }
}

// ---------- Mises à jour ----------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
    pub auto_check: bool,
    pub channel: Channel,
}

impl Default for Updates {
    fn default() -> Self {
        Self { auto_check: true, channel: Channel::Stable }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Channel {
    /// Versions testées par la CI.
    Stable,
    /// Ladybird le plus récent, compilé chaque nuit.
    Nightly,
}

// ---------- Par site ----------

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteOverrides {
    /// `None` : suit le réglage global.
    pub force_dark: Option<bool>,
}

// ---------- Chargement / sauvegarde ----------

impl Settings {
    /// `~/.config/brawzer/settings.toml` (ou `$XDG_CONFIG_HOME/brawzer/settings.toml`).
    pub fn default_path() -> Result<PathBuf, Error> {
        let dirs = directories::ProjectDirs::from("", "", "brawzer").ok_or(Error::NoConfigDir)?;
        Ok(dirs.config_dir().join("settings.toml"))
    }

    /// Charge les réglages. Un fichier absent donne les réglages par défaut.
    pub const SCHEMA: u32 = 2;

    pub fn load(path: &Path) -> Result<Self, Error> {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self { schema: Self::SCHEMA, ..Self::default() }),
            Err(source) => return Err(Error::Io { path: path.into(), source }),
        };
        let mut settings: Settings = toml::from_str(&text).map_err(|source| Error::Parse { path: path.into(), source })?;
        if settings.schema < 2 {
            // Anciens réglages : interface moins grande, et plus d'onglets épinglés par défaut.
            if settings.appearance.ui_scale == 100 {
                settings.appearance.ui_scale = 85;
            }
            if settings.tabs.pins == ["https://mail.proton.me/", "https://calendar.proton.me/"] {
                settings.tabs.pins.clear();
            }
        }
        settings.schema = Self::SCHEMA;
        settings.appearance.clamp();
        Ok(settings)
    }

    /// Écrit les réglages de façon atomique : fichier temporaire puis renommage.
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        let io_err = |source| Error::Io { path: path.into(), source };
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(io_err)?;
        }
        let text = toml::to_string_pretty(self)?;
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, text).map_err(io_err)?;
        fs::rename(&tmp, path).map_err(io_err)
    }

    /// Le mode sombre doit-il être forcé sur cet hôte ?
    /// `site_has_dark_theme` : le site déclare lui-même un thème sombre.
    pub fn force_dark_for(&self, host: &str, site_has_dark_theme: bool) -> bool {
        if let Some(choice) = self.sites.get(host).and_then(|s| s.force_dark) {
            return choice;
        }
        match self.appearance.force_dark {
            ForceDark::Never => false,
            ForceDark::IfMissing => !site_has_dark_theme,
            ForceDark::Always => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/settings.toml");
        let mut s = Settings { schema: Settings::SCHEMA, ..Settings::default() };
        s.appearance.layout = Layout::Top;
        s.appearance.theme = Theme::Dark;
        s.dns.provider = DnsProvider::DnsforgeHard;
        s.shield.lists.insert("easylist".into(), false);
        s.shortcuts.0.insert(Action::ZenMode, "Alt+Z".into());
        s.sites.insert("example.com".into(), SiteOverrides { force_dark: Some(false) });
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), s);
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(&dir.path().join("nope.toml")).unwrap(), Settings { schema: Settings::SCHEMA, ..Settings::default() });
    }

    #[test]
    fn partial_file_keeps_defaults_and_clamps() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "[appearance]\nsidebar_width = 9000\nlayout = \"top\"\n").unwrap();
        let s = Settings::load(&path).unwrap();
        assert_eq!(s.appearance.layout, Layout::Top);
        assert_eq!(s.appearance.sidebar_width, Appearance::SIDEBAR_MAX);
        assert!(s.privacy.https_only);
        assert_eq!(s.tabs.spaces.len(), 2);
    }

    #[test]
    fn bad_color_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "[[tabs.spaces]]\nname = \"X\"\ncolor = \"rouge\"\nkeep_session_cookies = true\n").unwrap();
        assert!(matches!(Settings::load(&path), Err(Error::Parse { .. })));
    }

    #[test]
    fn force_dark_policy() {
        let mut s = Settings::default();
        assert!(s.force_dark_for("a.com", false));
        assert!(!s.force_dark_for("a.com", true));
        s.sites.insert("a.com".into(), SiteOverrides { force_dark: Some(true) });
        assert!(s.force_dark_for("a.com", true));
        s.appearance.force_dark = ForceDark::Never;
        assert!(!s.force_dark_for("b.com", false));
    }

    #[test]
    fn shortcuts_lookup() {
        let mut s = Shortcuts::default();
        assert_eq!(s.action_for("ctrl+t"), Some(Action::NewTab));
        s.0.insert(Action::NewTab, "Alt+T".into());
        assert_eq!(s.action_for("Ctrl+T"), None);
        assert_eq!(s.action_for("Alt+T"), Some(Action::NewTab));
    }
}
