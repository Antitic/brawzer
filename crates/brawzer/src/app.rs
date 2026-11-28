//! État de Brawzer et traitement des messages.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use brawzer_engine::{Engine, Event, KeyEvent, Modifiers as EngineModifiers, MouseButton, MouseEvent, MouseKind, ViewId};
use brawzer_settings::{Action, Animations, Channel, DnsProvider, ForceDark, Layout, SearchEngine, Settings, Space, Theme as ThemeSetting};
use brawzer_shield::{BlockedKind, Classifier, Stats};
use iced::futures::channel::mpsc;
use iced::futures::{Stream, StreamExt};
use iced::keyboard::{self, key::Named};
use iced::widget::{image, operation};
use iced::{Animation, Point, Size, Subscription, Task, mouse, window};

use crate::omnibox::{self, Target};
use crate::session::{Session, SpaceSession};
use crate::{blocker, chord};

pub const SETTINGS_URL: &str = "about:settings";
pub const ADDRESS_ID: &str = "address";
pub const PALETTE_ID: &str = "palette";
pub const SETTINGS_SEARCH_ID: &str = "settings-search";

// ---------- Modèle ----------

/// Second panneau d'un onglet (vue scindée ou aperçu de lien).
pub struct Split {
    pub view: ViewId,
    pub url: String,
    pub frame: Option<image::Handle>,
}

pub static PRIVATE_WINDOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn is_private_window() -> bool {
    PRIVATE_WINDOW.load(std::sync::atomic::Ordering::Relaxed)
}

pub struct Tab {
    /// Dernière image reçue, pas encore convertie : les images arrivent plus vite qu'on ne peut les afficher.
    pub pending_frame: Option<brawzer_engine::Frame>,
    /// Image précédente de la page, dessinée sous la nouvelle : évite un éclair blanc si la nouvelle n'est pas prête.
    pub prev_frame: Option<image::Handle>,
    /// Onglet de navigation privée : cookies et historique jetés à la fermeture.
    pub private: bool,
    /// Icône du site, envoyée par le moteur.
    pub icon: Option<image::Handle>,
    pub split: Option<Split>,
    /// `None` pour les pages internes (about:settings), dessinées par Brawzer.
    pub view: Option<ViewId>,
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub frame: Option<image::Handle>,
    pub stats: Stats,
    /// Apparition animée de l'onglet.
    pub shown: Animation<bool>,
    pub last_used: Instant,
    /// Vue fermée pour libérer la mémoire ; rouverte au retour sur l'onglet.
    pub asleep: bool,
}

impl Tab {
    pub fn host(&self) -> String {
        url::Url::parse(&self.url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_owned())).unwrap_or_default()
    }

    pub fn is_settings(&self) -> bool {
        self.url.starts_with(SETTINGS_URL)
    }

    pub fn label(&self) -> &str {
        if self.is_settings() {
            "Réglages"
        } else if self.title.is_empty() {
            &self.url
        } else {
            &self.title
        }
    }
}

pub struct SpaceState {
    pub tabs: Vec<Tab>,
    pub active: usize,
    /// Onglets fermés, pour Ctrl+Maj+T.
    pub closed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Overlay {
    None,
    /// Recherche façon Zen (Ctrl+T).
    Palette,
    /// Bouclier du site affiché.
    Shield,
    /// Liste des téléchargements.
    Downloads,
}

/// Notification en haut à gauche (identifiants Proton Pass).
#[derive(Debug, Clone)]
pub enum Notice {
    Fill { host: String, creds: Vec<crate::pass::Credentials> },
    Save { host: String, creds: crate::pass::Credentials },
    Info(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    General,
    Appearance,
    Tabs,
    Shield,
    Privacy,
    Dns,
    ProtonPass,
    Shortcuts,
    Updates,
    Snowflakes,
    Tor,
    History,
    AboutPages,
}

impl Section {
    pub const ALL: [Section; 13] = [
        Section::General,
        Section::Appearance,
        Section::Tabs,
        Section::Shield,
        Section::Privacy,
        Section::Dns,
        Section::ProtonPass,
        Section::Shortcuts,
        Section::History,
        Section::Tor,
        Section::Snowflakes,
        Section::AboutPages,
        Section::Updates,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::General => "Général",
            Section::Appearance => "Apparence",
            Section::Tabs => "Onglets et espaces",
            Section::Shield => "Bouclier",
            Section::Privacy => "Vie privée",
            Section::Dns => "DNS",
            Section::ProtonPass => "Proton Pass",
            Section::Shortcuts => "Raccourcis",
            Section::Updates => "Mises à jour",
            Section::Snowflakes => "Snowflakes",
            Section::Tor => "Tor",
            Section::History => "Historique",
            Section::AboutPages => "Pages about:",
        }
    }

    /// Mots qui mènent à cette section depuis la recherche des réglages.
    fn keywords(self) -> &'static [&'static str] {
        match self {
            Section::History => &["historique", "history", "visité", "récent", "effacer"],
            Section::Tor => &["tor", "oignon", "onion", "pont", "bridge", "anonyme", "circuit", "obfs4"],
            Section::AboutPages => &["about", "page", "adresse", "renommer", "alias"],
            Section::Snowflakes => &["snowflake", "tor", "proxy", "censure", "bénévole"],
            Section::General => &["recherche", "moteur", "session", "téléchargement", "telechargement", "démarrage"],
            Section::Appearance => &["sombre", "dark", "thème", "theme", "largeur", "sidebar", "taille", "animation", "disposition", "couleur"],
            Section::Tabs => &["onglet", "espace", "cookie", "veille", "épingl", "conteneur", "aperçu", "scind"],
            Section::Shield => &["pub", "tracker", "filtre", "liste", "bloqu", "youtube", "zappeur", "bouclier", "cookie"],
            Section::Privacy => &["https", "fingerprint", "empreinte", "url", "pistage", "vie privée"],
            Section::Dns => &["dns", "dnsforge", "doh", "dot", "chiffr"],
            Section::ProtonPass => &["proton", "pass", "mot de passe", "identifiant", "2fa"],
            Section::Shortcuts => &["raccourci", "clavier", "touche"],
            Section::Updates => &["mise à jour", "mise a jour", "version", "ladybird", "canal", "nightly"],
        }
    }

    pub fn matching(query: &str) -> Option<Section> {
        let q = query.trim().to_lowercase();
        if q.len() < 2 {
            return None;
        }
        Section::ALL.into_iter().find(|s| s.label().to_lowercase().contains(&q) || s.keywords().iter().any(|k| k.contains(&q) || q.contains(k)))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available { version: String, ladybird: Option<String>, date: String },
    Installing,
    Installed { version: String },
    Failed(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ListsState {
    Idle,
    Updating,
    Done { downloaded: usize, errors: Vec<String> },
}

/// Une suggestion de la recherche Ctrl+T.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub label: String,
    pub detail: &'static str,
    pub action: SuggestionAction,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SuggestionAction {
    Open(String),
    SwitchTo { space: usize, tab: usize },
}

pub struct App {
    pub settings: Settings,
    pub settings_path: PathBuf,
    pub engine: Arc<dyn Engine>,
    pub engine_ready: bool,
    pub spaces: Vec<SpaceState>,
    pub space: usize,
    /// Panneaux épinglés (sites de `settings.tabs.pins`), ouverts à la demande.
    pub pins: Vec<Option<Tab>>,
    pub active_pin: Option<usize>,
    pub overlay: Overlay,
    pub zen: bool,
    pub address: Option<String>,
    pub palette_query: String,
    pub palette_selected: usize,
    pub section: Section,
    pub settings_query: String,
    pub zapper_input: String,
    /// Action dont on enregistre le nouveau raccourci.
    pub recording: Option<Action>,
    pub restart_needed: bool,
    pub update_state: UpdateState,
    pub lists_state: ListsState,
    pub classifier: Option<Arc<Classifier>>,
    pub session_stats: Stats,
    pub site_stats: HashMap<String, Stats>,
    pub window_scale: f32,
    /// Le système est en thème sombre (utile quand le réglage est « Système »).
    pub system_dark: bool,
    pub page_size: Size,
    pub downloads: crate::downloads::Downloads,
    /// Dernière erreur de Proton Pass, affichée dans les réglages.
    pub pass_error: Option<String>,
    pub pass_message: Option<String>,
    pub vault_path: String,
    pub notice: Option<Notice>,
    pub pass_cache: std::collections::HashMap<String, (Instant, Vec<crate::pass::Credentials>)>,
    pub snowflake: crate::snowflake::Snowflake,
    pub snowflake_running: bool,
    pub snowflake_summary: Option<String>,
    pub snowflake_error: Option<String>,
    pub snowflake_stats: crate::snowflake::Stats,
    pub snowflake_uptime: Option<std::time::Duration>,
    pub history: Vec<crate::history::Entry>,
    pub history_query: String,
    pub tor_status: Option<crate::tor::Status>,
    pub tor_circuits: u32,
    pub tor_error: Option<String>,
    pub bridges_content: iced::widget::text_editor::Content,
    pub cursor: Point,
    /// Panneau qui reçoit la souris et le clavier : 0 la page, 1 le second panneau.
    pub pane: u8,
    pub shift: bool,
    pub split_size: Size,
    pub buttons: i32,
    pub dragging_sidebar: Option<(f32, u32)>,
    pub switches: HashMap<String, Animation<bool>>,
    pub space_slide: Animation<bool>,
}

// ---------- Messages ----------

#[derive(Debug, Clone)]
pub enum Message {
    Engine(Event),
    // Navigation
    NewTab,
    OpenUrl(String),
    AddressFocus,
    AddressInput(String),
    AddressSubmit,
    SelectTab(usize),
    CloseTab(usize),
    SelectPin(usize),
    PinActiveTab,
    SelectSpace(usize),
    NewSpace,
    FlushFrames,
    ImportVault,
    VaultPath(String),
    Back,
    Forward,
    Reload,
    Stop,
    // Recherche Ctrl+T
    PaletteInput(String),
    PaletteSubmit,
    PalettePick(usize),
    CloseOverlay,
    // Disposition
    ToggleShield,
    SidebarGrab,
    // Page
    PageResized(Size),
    SplitResized(Size),
    SplitMoved(Point),
    CloseSplit,
    CancelDownload(usize),
    SnowflakeTick,
    TorTick,
    HistoryQuery(String),
    ClearHistory,
    TorNewCircuit,
    ApplyBridges,
    BridgesAction(iced::widget::text_editor::Action),
    AboutName(String, String),
    NoticeDismiss,
    NoticeFill(usize),
    NoticeSave,
    PassList(String, Result<Vec<crate::pass::Credentials>, String>),
    PassSavePrompt(String, crate::pass::Credentials, Result<Vec<crate::pass::Credentials>, String>),
    PassSaved(Result<(), String>),
    PassResult(ViewId, Result<crate::pass::Credentials, String>),
    OpenFolder,
    WindowDrag,
    WindowMinimize,
    WindowMaximize,
    WindowClose,
    PageMoved(Point),
    PagePress(mouse::Button),
    PageRelease(mouse::Button),
    PageScroll(mouse::ScrollDelta),
    PageExit,
    // Clavier, fenêtre, temps
    Keyboard(keyboard::Event),
    MouseMoved(Point),
    MouseReleased,
    WindowScale(f32),
    SystemTheme(iced::theme::Mode),
    Tick,
    SleepCheck,
    // Réglages
    Edit(Edit),
    Section(Section),
    SettingsSearch(String),
    ZapperInput(String),
    ZapperAdd,
    RecordShortcut(Action),
    ResetShortcut(Action),
    RemoveRule(usize),
    UpdateLists,
    ListsUpdated(usize, Vec<String>),
    ClassifierReady(Arc<Classifier>),
    CheckUpdates,
    UpdateChecked(Result<Option<(String, Option<String>, String)>, String>),
    InstallUpdate,
    UpdateInstalled(Result<String, String>),
    Restart,
}

/// Modification d'un réglage depuis about:settings ou le bouclier.
#[derive(Debug, Clone)]
pub enum Edit {
    Layout(Layout),
    SidebarWidth(u32),
    UiScale(u32),
    SnowflakeEnabled(bool),
    TorEnabled(bool),
    TorBridges(bool),
    TintLine(bool),
    WindowButtons(bool),
    Theme(ThemeSetting),
    Animations(Animations),
    ForceDark(ForceDark),
    SpaceCookies(usize, bool),
    RestoreSession(bool),
    SearchEngine(SearchEngine),
    ShieldEnabled(bool),
    List(&'static str, bool),
    AutoUpdateLists(bool),
    HttpsOnly(bool),
    CleanUrls(bool),
    AntiFingerprinting(bool),
    DnsEncrypted(bool),
    DnsProvider(DnsProvider),
    PassAutofill(bool),
    AutoCheckUpdates(bool),
    Channel(Channel),
    SiteShield(String, bool),
    SiteDark(String, bool),
}

impl Edit {
    /// Identifiant de l'interrupteur à animer, s'il y en a un.
    fn switch_key(&self) -> Option<(String, bool)> {
        let (key, on) = match self {
            Edit::TintLine(v) => ("tint".to_owned(), *v),
            Edit::SnowflakeEnabled(v) => ("snowflake".to_owned(), *v),
            Edit::TorEnabled(v) => ("tor".to_owned(), *v),
            Edit::TorBridges(v) => ("tor-bridges".to_owned(), *v),
            Edit::WindowButtons(v) => ("winbtn".to_owned(), *v),
            Edit::SpaceCookies(i, v) => (format!("cookies-{i}"), *v),
            Edit::RestoreSession(v) => ("restore".into(), *v),
            Edit::ShieldEnabled(v) => ("shield".into(), *v),
            Edit::List(id, v) => (format!("list-{id}"), *v),
            Edit::AutoUpdateLists(v) => ("autolists".into(), *v),
            Edit::HttpsOnly(v) => ("https".into(), *v),
            Edit::CleanUrls(v) => ("clean".into(), *v),
            Edit::AntiFingerprinting(v) => ("fp".into(), *v),
            Edit::DnsEncrypted(v) => ("dns".into(), *v),
            Edit::PassAutofill(v) => ("autofill".into(), *v),
            Edit::AutoCheckUpdates(v) => ("autoupdate".into(), *v),
            Edit::SiteShield(_, v) => ("site-shield".into(), *v),
            Edit::SiteDark(_, v) => ("site-dark".into(), *v),
            _ => return None,
        };
        Some((key, on))
    }
}

// ---------- Lien avec le moteur ----------

static EVENTS: OnceLock<Mutex<Option<mpsc::UnboundedReceiver<Event>>>> = OnceLock::new();

/// Démarre le moteur. Ses événements arrivent dans l'application par [`App::subscription`].
pub fn start_engine(settings: &Settings) -> Arc<dyn Engine> {
    let (tx, rx) = mpsc::unbounded();
    EVENTS.get_or_init(|| Mutex::new(None)).lock().expect("canal du moteur").replace(rx);
    let mut args = blocker::ladybird_args(settings);
    // Avec le routeur local (socks5h), les noms sont résolus par lui : DNS-over-TLS en direct, ou par Tor.
    if crate::tor::get().is_none() {
        args.extend(brawzer_privacy::dns::ladybird_args(&settings.dns));
    }
    args.extend(brawzer_privacy::fingerprint::ladybird_args(settings.privacy.anti_fingerprinting));
    log::info!("options Ladybird : {args:?}");
    brawzer_engine::start(
        brawzer_engine::Config { args },
        Box::new(move |event| {
            let _ = tx.unbounded_send(event);
        }),
    )
}

fn engine_events() -> impl Stream<Item = Message> {
    let rx = EVENTS.get().and_then(|m| m.lock().ok()?.take());
    iced::futures::stream::iter(rx).flatten().map(Message::Engine)
}

fn ui_events(event: iced::Event, status: iced::event::Status, _: window::Id) -> Option<Message> {
    match event {
        iced::Event::Keyboard(e @ keyboard::Event::KeyPressed { .. }) => {
            // Une touche prise par un champ de saisie ne va ni aux raccourcis simples ni à la page.
            // Restent actifs partout : les raccourcis avec Ctrl/Alt, Échap (fermer) et les flèches
            // haut/bas (choisir une suggestion).
            let keyboard::Event::KeyPressed { modifiers, key, .. } = &e else { unreachable!() };
            let always = matches!(key.as_ref(), keyboard::Key::Named(Named::Escape | Named::ArrowUp | Named::ArrowDown));
            (status == iced::event::Status::Ignored || modifiers.control() || modifiers.alt() || always).then_some(Message::Keyboard(e))
        }
        iced::Event::Keyboard(e @ keyboard::Event::KeyReleased { .. }) => (status == iced::event::Status::Ignored).then_some(Message::Keyboard(e)),
        iced::Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::MouseMoved(position)),
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::MouseReleased),
        iced::Event::Window(window::Event::Rescaled(scale)) => Some(Message::WindowScale(scale)),
        _ => None,
    }
}

// ---------- Logique ----------

fn new_tab_model(view: Option<ViewId>, url: &str, now: Instant) -> Tab {
    Tab {
        pending_frame: None,
        prev_frame: None,
        private: false,
        icon: None,
        split: None,
        view,
        url: url.to_owned(),
        title: String::new(),
        loading: view.is_some(),
        frame: None,
        stats: Stats::default(),
        shown: Animation::new(false).quick().go(true, now),
        last_used: now,
        asleep: false,
    }
}

impl App {
    pub fn boot(settings: Settings, settings_path: PathBuf, engine: Arc<dyn Engine>) -> (Self, Task<Message>) {
        let session = settings.general.restore_session.then(Session::load).flatten();
        let settings_bridges = settings.tor.bridges.clone();
        let mut app = App {
            pins: settings.tabs.pins.iter().map(|_| None).collect(),
            spaces: Vec::new(),
            space: 0,
            settings,
            settings_path,
            engine,
            engine_ready: false,
            active_pin: None,
            overlay: Overlay::None,
            zen: false,
            address: None,
            palette_query: String::new(),
            palette_selected: 0,
            section: Section::Appearance,
            settings_query: String::new(),
            zapper_input: String::new(),
            recording: None,
            restart_needed: false,
            update_state: UpdateState::Idle,
            lists_state: ListsState::Idle,
            classifier: None,
            session_stats: Stats::default(),
            site_stats: HashMap::new(),
            window_scale: 1.0,
            system_dark: false,
            page_size: Size::new(1024.0, 700.0),
            pane: 0,
            pass_error: None,
            pass_message: None,
            vault_path: String::new(),
            notice: None,
            pass_cache: Default::default(),
            snowflake: Default::default(),
            snowflake_running: false,
            snowflake_summary: None,
            snowflake_error: None,
            snowflake_stats: Default::default(),
            snowflake_uptime: None,
            history: crate::history::load(),
            history_query: String::new(),
            tor_status: None,
            tor_circuits: 0,
            tor_error: None,
            bridges_content: iced::widget::text_editor::Content::with_text(&settings_bridges),
            downloads: Default::default(),
            shift: false,
            split_size: Size::new(512.0, 700.0),
            cursor: Point::ORIGIN,
            buttons: 0,
            dragging_sidebar: None,
            switches: HashMap::new(),
            space_slide: Animation::new(true),
        };
        // Les onglets sont créés quand le moteur est prêt ; on garde la session pour ce moment.
        app.spaces = app.settings.tabs.spaces.iter().map(|_| SpaceState { tabs: Vec::new(), active: 0, closed: Vec::new() }).collect();
        PENDING_SESSION.get_or_init(|| Mutex::new(None)).lock().expect("session").replace(session.unwrap_or_default());
        if app.spaces.is_empty() {
            app.settings.tabs.spaces.push(Space { name: "Perso".into(), color: brawzer_settings::Rgb(0xe2, 0x79, 0x9e), keep_session_cookies: true });
            app.spaces.push(SpaceState { tabs: Vec::new(), active: 0, closed: Vec::new() });
        }

        app.apply_theme();
        let mut tasks = vec![
            window::latest().and_then(window::scale_factor).map(Message::WindowScale),
            iced::system::theme().map(Message::SystemTheme),
            Task::perform(async { tokio::task::spawn_blocking(blocker::classifier).await.expect("classifier") }, Message::ClassifierReady),
        ];
        if app.settings.shield.enabled && app.settings.shield.auto_update_lists {
            let settings = app.settings.clone();
            app.lists_state = ListsState::Updating;
            tasks.push(Task::perform(
                async move { tokio::task::spawn_blocking(move || blocker::update_lists(&settings, false)).await.unwrap_or_default() },
                |(n, e)| Message::ListsUpdated(n, e),
            ));
        }
        if app.settings.updates.auto_check {
            tasks.push(Task::done(Message::CheckUpdates));
        }
        if app.settings.snowflake.enabled {
            let on = app.set_snowflake(true);
            app.snowflake_running = on;
        }
        (app, Task::batch(tasks))
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs =
            vec![Subscription::run(engine_events), iced::event::listen_with(ui_events), iced::system::theme_changes().map(Message::SystemTheme)];
        if self.downloads.active() {
            subs.push(iced::time::every(std::time::Duration::from_millis(400)).map(|_| Message::Tick));
        }
        if self.engine.renders_pages() {
            subs.push(iced::time::every(std::time::Duration::from_millis(16)).map(|_| Message::FlushFrames));
        }
        if crate::tor::get().is_some() {
            subs.push(iced::time::every(std::time::Duration::from_secs(2)).map(|_| Message::TorTick));
        }
        if self.settings.snowflake.enabled {
            subs.push(iced::time::every(std::time::Duration::from_secs(3)).map(|_| Message::SnowflakeTick));
        }
        subs.push(iced::time::every(std::time::Duration::from_secs(60)).map(|_| Message::SleepCheck));
        if self.is_animating() {
            subs.push(window::frames().map(|_| Message::Tick));
        }
        Subscription::batch(subs)
    }

    fn is_animating(&self) -> bool {
        if self.settings.appearance.animations == Animations::None {
            return false;
        }
        let now = Instant::now();
        self.space_slide.is_animating(now)
            || self.switches.values().any(|a| a.is_animating(now))
            || self.spaces.iter().flat_map(|s| &s.tabs).any(|t| t.shown.is_animating(now))
    }

    // ----- Thème -----

    /// Applique le thème choisi (ou celui du système) à l'interface.
    pub fn apply_theme(&self) {
        let dark = match self.settings.appearance.theme {
            ThemeSetting::System => self.system_dark,
            ThemeSetting::Light => false,
            ThemeSetting::Dark => true,
        };
        crate::ui::theme::set_dark(dark);
    }

    // ----- Accès -----

    pub fn space(&self) -> &SpaceState {
        &self.spaces[self.space]
    }

    pub fn current(&self) -> Option<&Tab> {
        match self.active_pin {
            Some(i) => self.pins.get(i)?.as_ref(),
            None => self.space().tabs.get(self.space().active),
        }
    }

    fn current_mut(&mut self) -> Option<&mut Tab> {
        match self.active_pin {
            Some(i) => self.pins.get_mut(i)?.as_mut(),
            None => {
                let space = &mut self.spaces[self.space];
                space.tabs.get_mut(space.active)
            }
        }
    }

    fn current_view(&self) -> Option<ViewId> {
        self.current().and_then(|t| t.view)
    }

    /// La vue qui reçoit la souris et le clavier.
    fn pane_view(&self) -> Option<ViewId> {
        if self.pane == 1
            && let Some(sp) = self.current().and_then(|t| t.split.as_ref())
        {
            return Some(sp.view);
        }
        self.current_view()
    }

    fn split_mut(&mut self, view: ViewId) -> Option<&mut Split> {
        self.spaces.iter_mut().flat_map(|s| s.tabs.iter_mut()).chain(self.pins.iter_mut().flatten()).find_map(|t| t.split.as_mut().filter(|s| s.view == view))
    }

    fn physical_split_size(&self) -> (u32, u32) {
        let f = self.page_scale();
        ((self.split_size.width * f).round().max(1.0) as u32, (self.split_size.height * f).round().max(1.0) as u32)
    }

    /// Ouvre ou remplace le second panneau de l'onglet courant.
    fn open_split(&mut self, url: &str) {
        let (w, h) = self.physical_split_size();
        let private = self.private_space(self.space);
        let scale = self.window_scale as f64;
        let engine = self.engine.clone();
        let Some(tab) = self.current_mut() else { return };
        if tab.view.is_none() {
            return;
        }
        if let Some(sp) = &tab.split {
            engine.load(sp.view, url);
        } else {
            let view = engine.create_view(w, h, private || tab.private);
            engine.resize(view, w, h, scale);
            engine.load(view, url);
            tab.split = Some(Split { view, url: url.to_owned(), frame: None });
        }
        self.pane = 1;
    }

    fn close_split(&mut self) {
        let engine = self.engine.clone();
        if let Some(tab) = self.current_mut()
            && let Some(sp) = tab.split.take()
        {
            engine.close_view(sp.view);
        }
        self.pane = 0;
    }

    fn tab_mut(&mut self, view: ViewId) -> Option<&mut Tab> {
        self.spaces.iter_mut().flat_map(|s| s.tabs.iter_mut()).chain(self.pins.iter_mut().flatten()).find(|t| t.view == Some(view))
    }

    /// Position animée d'un interrupteur (0 éteint, 1 allumé).
    pub fn switch_t(&self, key: &str, on: bool) -> f32 {
        match self.switches.get(key) {
            // L'heure réelle, pas celle du dernier rafraîchissement : l'animation finit toujours à sa place.
            Some(a) if self.settings.appearance.animations != Animations::None => a.interpolate(0.0, 1.0, Instant::now()),
            _ => on as u8 as f32,
        }
    }

    fn physical_page_size(&self) -> (u32, u32) {
        let factor = self.window_scale * self.settings.appearance.ui_scale as f32 / 100.0;
        ((self.page_size.width * factor).round().max(1.0) as u32, (self.page_size.height * factor).round().max(1.0) as u32)
    }

    fn page_scale(&self) -> f32 {
        self.window_scale * self.settings.appearance.ui_scale as f32 / 100.0
    }

    // ----- Onglets -----

    fn private_space(&self, space: usize) -> bool {
        is_private_window() || !self.settings.tabs.spaces.get(space).is_some_and(|s| s.keep_session_cookies)
    }

    fn create_tab(&mut self, space: usize, url: &str) -> Tab {
        self.create_tab_with(space, url, false)
    }

    fn create_tab_with(&mut self, space: usize, url: &str, private: bool) -> Tab {
        if url.starts_with(SETTINGS_URL) {
            return new_tab_model(None, url, Instant::now());
        }
        let (w, h) = self.physical_page_size();
        let view = self.engine.create_view(w, h, private || self.private_space(space));
        self.engine.resize(view, w, h, self.window_scale as f64);
        self.engine.load(view, url);
        let mut tab = new_tab_model(Some(view), url, Instant::now());
        tab.private = private;
        tab
    }

    /// Nouvelle fenêtre de navigation privée : un autre Brawzer, avec un profil temporaire.
    fn open_private_tab(&mut self) -> Task<Message> {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).arg("--private").spawn();
        }
        Task::none()
    }

    fn open_in_new_tab(&mut self, url: &str) {
        let space = self.space;
        let tab = self.create_tab(space, url);
        let s = &mut self.spaces[space];
        s.tabs.push(tab);
        s.active = s.tabs.len() - 1;
        self.active_pin = None;
        self.after_tab_change();
    }

    fn download_dir(&self) -> PathBuf {
        self.settings.general.download_dir.clone().unwrap_or_else(|| {
            let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
            let d = home.join("Downloads");
            if d.is_dir() { d } else { home }
        })
    }

    fn open_target(&mut self, target: Target, new_tab: bool) {
        let url = target.as_str().to_owned();
        if url.ends_with("#history") {
            self.section = Section::History;
        }
        if url.ends_with("#tor") {
            self.section = Section::Tor;
        }
        if url.ends_with("#snowflakes") {
            self.section = Section::Snowflakes;
        }
        if let Some(link) = url.strip_prefix(crate::omnibox::DOWNLOAD_PREFIX) {
            let dir = self.download_dir();
            let _ = std::fs::create_dir_all(&dir);
            self.downloads.start(link, &dir);
            self.overlay = Overlay::Downloads;
            return;
        }
        if new_tab || self.current().is_none() {
            // about:settings n'est ouvert qu'une fois par espace.
            if let Target::Internal(_) = target
                && let Some(i) = self.space().tabs.iter().position(Tab::is_settings)
            {
                self.spaces[self.space].active = i;
                self.active_pin = None;
                self.after_tab_change();
                return;
            }
            self.open_in_new_tab(&url);
            return;
        }
        let is_internal = matches!(target, Target::Internal(_));
        let space = self.space;
        let tab_view = self.current().and_then(|t| t.view);
        match (tab_view, is_internal) {
            (Some(view), false) => {
                self.engine.load(view, &url);
                if let Some(tab) = self.current_mut() {
                    tab.url = url;
                    tab.loading = true;
                }
            }
            _ => {
                // Passage d'une page interne à une page web (ou l'inverse) : on remplace l'onglet.
                if let Some(view) = tab_view {
                    self.engine.close_view(view);
                }
                let tab = self.create_tab(space, &url);
                if let Some(slot) = self.current_mut() {
                    *slot = tab;
                }
            }
        }
        self.after_tab_change();
    }

    fn close_tab(&mut self, index: usize) {
        let space = &mut self.spaces[self.space];
        if index >= space.tabs.len() {
            return;
        }
        let tab = space.tabs.remove(index);
        if let Some(view) = tab.view {
            self.engine.close_view(view);
        }
        if let Some(sp) = &tab.split {
            self.engine.close_view(sp.view);
        }
        space.closed.push(tab.url);
        if space.active >= space.tabs.len() {
            space.active = space.tabs.len().saturating_sub(1);
        } else if index < space.active {
            space.active -= 1;
        }
        self.after_tab_change();
    }

    /// Visibilité des vues, taille de la page active, session sauvegardée.
    fn after_tab_change(&mut self) {
        self.address = None;
        self.notice = None;
        self.wake_current();
        let current = self.current_view();
        let (w, h) = self.physical_page_size();
        let all: Vec<ViewId> = self.spaces.iter().flat_map(|s| &s.tabs).chain(self.pins.iter().flatten()).filter_map(|t| t.view).collect();
        for view in all {
            let visible = Some(view) == current;
            self.engine.set_visible(view, visible);
            if visible {
                self.engine.resize(view, w, h, self.window_scale as f64);
            }
        }
        let current_tab_view = current;
        for tab in self.spaces.iter().flat_map(|s| &s.tabs).chain(self.pins.iter().flatten()) {
            if let Some(sp) = &tab.split {
                let visible = tab.view.is_some() && tab.view == current_tab_view;
                self.engine.set_visible(sp.view, visible);
            }
        }
        self.pane = 0;
        self.save_session();
    }

    /// Rouvre la vue de l'onglet courant s'il dormait.
    fn wake_current(&mut self) {
        let (w, h) = self.physical_page_size();
        let space = self.space;
        let private = self.private_space(space);
        let scale = self.window_scale as f64;
        let engine = self.engine.clone();
        let Some(tab) = self.current_mut() else { return };
        tab.last_used = Instant::now();
        if tab.asleep {
            let view = engine.create_view(w, h, private || tab.private);
            engine.resize(view, w, h, scale);
            engine.load(view, &tab.url);
            tab.view = Some(view);
            tab.asleep = false;
            tab.loading = true;
        }
    }

    /// Ferme les vues des onglets inactifs depuis plus de `sleep_after_minutes` (0 : jamais).
    fn sleep_idle_tabs(&mut self) {
        let minutes = self.settings.tabs.sleep_after_minutes;
        if minutes == 0 {
            return;
        }
        let limit = std::time::Duration::from_secs(minutes as u64 * 60);
        let now = Instant::now();
        let current = self.current_view();
        for tab in self.spaces.iter_mut().flat_map(|s| s.tabs.iter_mut()) {
            if let Some(view) = tab.view
                && Some(view) != current
                && !tab.is_settings()
                && tab.split.is_none()
                && !tab.url.is_empty()
                && now.duration_since(tab.last_used) > limit
            {
                self.engine.close_view(view);
                tab.view = None;
                tab.asleep = true;
            }
        }
    }

    fn save_session(&self) {
        if !self.settings.general.restore_session {
            return;
        }
        Session {
            spaces: self
                .spaces
                .iter()
                .enumerate()
                // Les espaces éphémères ne sont pas restaurés.
                .map(|(i, s)| SpaceSession {
                    urls: if self.private_space(i) { Vec::new() } else { s.tabs.iter().filter(|t| !t.private).map(|t| t.url.clone()).collect() },
                    active: s.active,
                })
                .collect(),
            active_space: self.space,
        }
        .save();
    }

    fn restore_session(&mut self) {
        let session = PENDING_SESSION.get().and_then(|m| m.lock().ok()?.take()).unwrap_or_default();
        for (i, saved) in session.spaces.iter().enumerate().take(self.spaces.len()) {
            for url in &saved.urls {
                let tab = self.create_tab(i, url);
                self.spaces[i].tabs.push(tab);
            }
            self.spaces[i].active = saved.active.min(self.spaces[i].tabs.len().saturating_sub(1));
        }
        self.space = session.active_space.min(self.spaces.len() - 1);
        if self.spaces[self.space].tabs.is_empty() {
            let start = if self.engine.renders_pages() { "https://duckduckgo.com/" } else { SETTINGS_URL };
            self.open_in_new_tab(start);
        }
        self.after_tab_change();
    }

    // ----- Réglages -----

    fn save_settings(&self) {
        if let Err(e) = self.settings.save(&self.settings_path) {
            log::error!("{e}");
        }
    }

    fn apply_edit(&mut self, edit: Edit) -> Task<Message> {
        if let Some((key, on)) = edit.switch_key() {
            let now = Instant::now();
            let anim = self
                .switches
                .entry(key)
                .or_insert_with(|| Animation::new(!on).duration(std::time::Duration::from_millis(380)).easing(iced::animation::Easing::EaseOutBack));
            anim.go_mut(on, now);
        }
        let s = &mut self.settings;
        let mut needs_restart = false;
        match edit {
            Edit::Layout(l) => s.appearance.layout = l,
            Edit::SidebarWidth(w) => s.appearance.sidebar_width = w,
            Edit::UiScale(v) => s.appearance.ui_scale = v,
            Edit::TintLine(v) => s.appearance.site_tint_line = v,
            Edit::SnowflakeEnabled(v) => s.snowflake.enabled = v,
            Edit::TorEnabled(v) => s.tor.enabled = v,
            Edit::TorBridges(v) => s.tor.use_bridges = v,
            Edit::WindowButtons(v) => s.appearance.custom_window_buttons = v,
            Edit::Theme(t) => s.appearance.theme = t,
            Edit::Animations(v) => s.appearance.animations = v,
            Edit::ForceDark(v) => {
                s.appearance.force_dark = v;
                self.engine.set_force_dark_default(v != ForceDark::Never);
            }
            Edit::SpaceCookies(i, v) => {
                if let Some(space) = s.tabs.spaces.get_mut(i) {
                    space.keep_session_cookies = v;
                }
            }
            Edit::RestoreSession(v) => s.general.restore_session = v,
            Edit::SearchEngine(e) => s.general.search_engine = e,
            Edit::ShieldEnabled(v) => {
                s.shield.enabled = v;
                needs_restart = true;
            }
            Edit::List(id, v) => {
                s.shield.lists.insert(id.to_owned(), v);
                needs_restart = true;
            }
            Edit::AutoUpdateLists(v) => s.shield.auto_update_lists = v,
            Edit::HttpsOnly(v) => s.privacy.https_only = v,
            Edit::CleanUrls(v) => s.privacy.clean_urls = v,
            Edit::AntiFingerprinting(v) => {
                s.privacy.anti_fingerprinting = v;
                needs_restart = true;
            }
            Edit::DnsEncrypted(v) => {
                s.dns.encrypted = v;
                needs_restart = true;
            }
            Edit::DnsProvider(p) => {
                needs_restart |= s.dns.provider != p;
                s.dns.provider = p;
            }
            Edit::PassAutofill(v) => s.proton_pass.autofill = v,
            Edit::AutoCheckUpdates(v) => s.updates.auto_check = v,
            Edit::Channel(c) => s.updates.channel = c,
            Edit::SiteShield(host, enabled) => {
                if enabled {
                    s.shield.disabled_sites.remove(&host);
                } else {
                    s.shield.disabled_sites.insert(host.clone());
                }
                self.engine.set_shield_for_site(&host, enabled);
                if let Some(view) = self.current_view() {
                    self.engine.reload(view);
                }
            }
            Edit::SiteDark(host, enabled) => {
                s.sites.entry(host).or_default().force_dark = Some(enabled);
                if let Some(view) = self.current_view() {
                    self.engine.set_force_dark(view, enabled);
                }
            }
        }
        self.restart_needed |= needs_restart;
        self.apply_theme();
        self.settings.appearance.clamp();
        self.save_settings();
        Task::none()
    }

    // ----- Recherche Ctrl+T -----

    pub fn suggestions(&self) -> Vec<Suggestion> {
        let q = self.palette_query.trim();
        let mut out = Vec::new();
        let engine = &self.settings.general.search_engine;
        let mapped = omnibox::map_about(q, &self.settings.about_names);
        if let Some(target) = omnibox::resolve(&mapped, engine, self.settings.privacy.https_only, self.settings.privacy.clean_urls) {
            let url = target.as_str().to_owned();
            let (label, detail) = if url == omnibox::search_url(engine, q) {
                (format!("Rechercher « {q} » sur {}", engine.name()), "Entrée")
            } else if q.split_whitespace().any(|w| w.starts_with('!')) {
                (format!("Raccourci : {url}"), "Entrée")
            } else {
                (url.clone(), "adresse")
            };
            out.push(Suggestion { label, detail, action: SuggestionAction::Open(url) });
        }
        let ql = q.to_lowercase();
        for (si, space) in self.spaces.iter().enumerate() {
            for (ti, tab) in space.tabs.iter().enumerate() {
                if !ql.is_empty() && (tab.label().to_lowercase().contains(&ql) || tab.url.to_lowercase().contains(&ql)) {
                    out.push(Suggestion {
                        label: tab.label().to_owned(),
                        detail: "onglet ouvert",
                        action: SuggestionAction::SwitchTo { space: si, tab: ti },
                    });
                }
            }
        }
        let settings_open = self.spaces.iter().flat_map(|s| &s.tabs).any(Tab::is_settings);
        if !settings_open && (ql.is_empty() || "réglages settings".contains(&ql)) {
            out.push(Suggestion { label: "Réglages".into(), detail: SETTINGS_URL, action: SuggestionAction::Open(SETTINGS_URL.into()) });
        }
        out.truncate(8);
        out
    }

    fn run_suggestion(&mut self, s: Suggestion) {
        self.overlay = Overlay::None;
        match s.action {
            SuggestionAction::Open(url) => {
                let target = if url.starts_with(SETTINGS_URL) { Target::Internal(url) } else { Target::Url(url) };
                self.open_target(target, true);
            }
            SuggestionAction::SwitchTo { space, tab } => {
                self.space = space;
                self.spaces[space].active = tab;
                self.active_pin = None;
                self.after_tab_change();
            }
        }
    }

    fn open_new_tab_ui(&mut self) -> Task<Message> {
        self.palette_query.clear();
        self.palette_selected = 0;
        self.overlay = Overlay::Palette;
        operation::focus(PALETTE_ID)
    }

    // ----- Événements du moteur -----

    /// Message envoyé par un script de la page (voir `pagejs`). N'a d'effet que pour l'onglet affiché.
    fn on_page_message(&mut self, view: ViewId, tag: &str, data: &str) -> Task<Message> {
        if self.current_view() != Some(view) {
            return Task::none();
        }
        let host = self.current().map(Tab::host).unwrap_or_default();
        match tag {
            "PEEK" => self.open_split(data),
            "FORM" if self.settings.proton_pass.autofill && !host.is_empty() => {
                if let Some((at, list)) = self.pass_cache.get(&host)
                    && at.elapsed() < std::time::Duration::from_secs(60)
                {
                    if !list.is_empty() {
                        self.notice = Some(Notice::Fill { host, creds: list.clone() });
                    }
                    return Task::none();
                }
                return Task::perform(
                    async move {
                        let h = host.clone();
                        (host, tokio::task::spawn_blocking(move || crate::pass::lookup_all(&h)).await.unwrap_or_else(|e| Err(e.to_string())))
                    },
                    |(h, r)| Message::PassList(h, r),
                );
            }
            "SAVE" if self.settings.proton_pass.autofill && !host.is_empty() => {
                let Ok(v) = serde_json::from_str::<serde_json::Value>(data) else { return Task::none() };
                let creds = crate::pass::Credentials {
                    username: v["u"].as_str().unwrap_or_default().to_owned(),
                    password: v["p"].as_str().unwrap_or_default().to_owned(),
                };
                if creds.password.is_empty() {
                    return Task::none();
                }
                return Task::perform(
                    async move {
                        let h = host.clone();
                        let r = tokio::task::spawn_blocking(move || crate::pass::lookup_all(&h)).await.unwrap_or_else(|e| Err(e.to_string()));
                        (host, creds, r)
                    },
                    |(h, c, r)| Message::PassSavePrompt(h, c, r),
                );
            }
            _ => {}
        }
        Task::none()
    }

    fn set_snowflake(&mut self, on: bool) -> bool {
        if on {
            match self.snowflake.start() {
                Ok(()) => self.snowflake_error = None,
                Err(e) => {
                    self.snowflake_error = Some(e);
                    return false;
                }
            }
        } else {
            self.snowflake.stop();
            self.snowflake_error = None;
        }
        self.snowflake_running = on;
        true
    }

    fn on_engine(&mut self, event: Event) -> Task<Message> {
        let view = match &event {
            Event::Frame { view, .. } | Event::Title { view, .. } | Event::Url { view, .. } | Event::LoadFinish { view, .. } => Some(*view),
            _ => None,
        };
        if let Some(v) = view
            && let Some(sp) = self.split_mut(v)
        {
            match event {
                Event::Frame { frame, .. } => {
                    let pixels = Arc::try_unwrap(frame.rgba).unwrap_or_else(|a| (*a).clone());
                    sp.frame = Some(image::Handle::from_rgba(frame.width, frame.height, pixels));
                }
                Event::Url { url, .. } | Event::LoadFinish { url, .. } => sp.url = url,
                _ => {}
            }
            return Task::none();
        }
        if let Event::Title { view, title } = &event
            && let Some(rest) = title.strip_prefix(crate::pagejs::MSG_PREFIX)
        {
            let (tag, data) = rest.split_once(':').unwrap_or((rest, ""));
            let (view, tag, data) = (*view, tag.to_owned(), data.to_owned());
            return self.on_page_message(view, &tag, &data);
        }
        match event {
            Event::Ready => {
                self.engine_ready = true;
                self.engine.set_force_dark_default(self.settings.appearance.force_dark != ForceDark::Never);
                for host in self.settings.shield.disabled_sites.clone() {
                    self.engine.set_shield_for_site(&host, false);
                }
                self.restore_session();
            }
            Event::Frame { view, frame } => {
                if let Some(tab) = self.tab_mut(view) {
                    tab.pending_frame = Some(frame);
                }
            }
            Event::Favicon { view, frame } => {
                if let Some(tab) = self.tab_mut(view) {
                    tab.icon = frame.map(|f| {
                        let pixels = Arc::try_unwrap(f.rgba).unwrap_or_else(|a| (*a).clone());
                        image::Handle::from_rgba(f.width, f.height, pixels)
                    });
                }
            }
            Event::Title { view, title } => {
                if let Some(tab) = self.tab_mut(view) {
                    tab.title = title;
                }
            }
            Event::Url { view, url } => {
                let youtube = brawzer_shield::youtube::script_for(&url).is_some() && self.shield_on_for(&url);
                if let Some(tab) = self.tab_mut(view) {
                    tab.url = url.clone();
                }
                if youtube {
                    self.engine.run_javascript(view, brawzer_shield::youtube::SCRIPT);
                }
                self.apply_site_dark(view, &url);
                self.save_session();
            }
            Event::LoadStart { view } => {
                if let Some(tab) = self.tab_mut(view) {
                    tab.loading = true;
                    tab.stats = Stats::default();
                }
            }
            Event::LoadFinish { view, url } => {
                if let Some(tab) = self.tab_mut(view) {
                    tab.loading = false;
                    tab.url = url.clone();
                }
                if url.starts_with("http") && self.tab_mut(view).is_some_and(|t| !t.private) && self.history.last().is_none_or(|e| e.url != url) {
                    let title = self.tab_mut(view).map(|t| t.title.clone()).unwrap_or_default();
                    let entry = crate::history::Entry { url: url.clone(), title, time: crate::history::now() };
                    crate::history::append(&entry);
                    self.history.push(entry);
                    if self.history.len() > 10_000 {
                        self.history.remove(0);
                    }
                }
                self.engine.run_javascript(view, crate::pagejs::APPLY_ZAPS);
                if self.settings.proton_pass.autofill {
                    self.engine.run_javascript(view, crate::pagejs::FORMS);
                }
                if self.settings.privacy.anti_fingerprinting {
                    self.engine.run_javascript(view, crate::pagejs::ANTI_FP);
                }
                if brawzer_shield::youtube::script_for(&url).is_some() && self.shield_on_for(&url) {
                    self.engine.run_javascript(view, brawzer_shield::youtube::SCRIPT);
                }
            }
            Event::NewView { opener, view } => {
                let (si, ti) = self
                    .spaces
                    .iter()
                    .enumerate()
                    .find_map(|(si, s)| s.tabs.iter().position(|t| t.view == Some(opener)).map(|ti| (si, ti)))
                    .unwrap_or((self.space, self.spaces[self.space].tabs.len().saturating_sub(1)));
                let space = &mut self.spaces[si];
                let at = (ti + 1).min(space.tabs.len());
                space.tabs.insert(at, new_tab_model(Some(view), "", Instant::now()));
                space.active = at;
                self.space = si;
                self.active_pin = None;
                self.after_tab_change();
            }
            Event::Blocked { view, host, kind } => {
                let page = self.spaces.iter().flat_map(|s| &s.tabs).find(|t| t.view == Some(view)).map(|t| t.url.clone()).unwrap_or_default();
                let class = self.classifier.as_ref().map_or(BlockedKind::Ad, |c| c.classify(&host, &kind, &page));
                self.session_stats.record(class);
                let site = url::Url::parse(&page).ok().and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default();
                self.site_stats.entry(site).or_default().record(class);
                if let Some(tab) = self.tab_mut(view) {
                    tab.stats.record(class);
                }
            }
            Event::Cursor { .. } => {}
            Event::Crashed { view } => {
                if let Some(tab) = self.tab_mut(view) {
                    tab.loading = false;
                    tab.title = "La page s'est arrêtée — recharge pour réessayer".into();
                }
            }
            Event::Exited { code } => {
                log::info!("moteur arrêté ({code})");
                return iced::exit();
            }
        }
        Task::none()
    }

    fn shield_on_for(&self, url: &str) -> bool {
        let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_owned())).unwrap_or_default();
        self.settings.shield.enabled_for(&host)
    }

    fn apply_site_dark(&self, view: ViewId, url: &str) {
        let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_owned())).unwrap_or_default();
        if let Some(choice) = self.settings.sites.get(&host).and_then(|s| s.force_dark) {
            self.engine.set_force_dark(view, choice);
        }
    }

    // ----- Clavier -----

    fn on_keyboard(&mut self, event: keyboard::Event) -> Task<Message> {
        match event {
            keyboard::Event::KeyPressed { key, modifiers, text, repeat, .. } => {
                if let Some(a) = self.recording {
                    if matches!(key.as_ref(), keyboard::Key::Named(Named::Escape)) {
                        self.recording = None;
                    } else if let Some(c) = chord::chord(&key, modifiers) {
                        // Un raccourci déjà pris est libéré chez son ancien propriétaire.
                        if let Some(other) = self.settings.shortcuts.action_for(&c).filter(|o| *o != a) {
                            self.settings.shortcuts.0.insert(other, String::new());
                        }
                        self.settings.shortcuts.0.insert(a, c);
                        self.recording = None;
                        self.save_settings();
                    }
                    return Task::none();
                }
                if let Some(c) = chord::chord(&key, modifiers)
                    && let Some(action) = self.settings.shortcuts.action_for(&c)
                {
                    return self.run_action(action);
                }
                if matches!(key.as_ref(), keyboard::Key::Named(Named::Escape)) && (self.overlay != Overlay::None || self.address.is_some()) {
                    self.overlay = Overlay::None;
                    self.address = None;
                    return Task::none();
                }
                if self.overlay == Overlay::Palette {
                    match key.as_ref() {
                        keyboard::Key::Named(Named::ArrowDown) => {
                            self.palette_selected = (self.palette_selected + 1) % self.suggestions().len().max(1)
                        }
                        keyboard::Key::Named(Named::ArrowUp) => {
                            let n = self.suggestions().len().max(1);
                            self.palette_selected = (self.palette_selected + n - 1) % n;
                        }
                        _ => {}
                    }
                    return Task::none();
                }
                if self.overlay == Overlay::None && self.address.is_none() {
                    self.forward_key(&key, modifiers, text.as_deref(), repeat, true);
                }
            }
            keyboard::Event::KeyReleased { key, modifiers, .. } => {
                if self.overlay == Overlay::None && self.address.is_none() {
                    self.forward_key(&key, modifiers, None, false, false);
                }
            }
            keyboard::Event::ModifiersChanged(m) => self.shift = m.shift(),
        }
        Task::none()
    }

    fn forward_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers, text: Option<&str>, repeat: bool, pressed: bool) {
        let Some(view) = self.pane_view() else { return };
        let code = match key.as_ref() {
            keyboard::Key::Character(c) => c.chars().next().and_then(brawzer_engine::keycodes::from_char),
            keyboard::Key::Named(named) => {
                let name = match named {
                    Named::Enter => "Return",
                    Named::Backspace => "Backspace",
                    Named::Tab => "Tab",
                    Named::Escape => "Escape",
                    Named::Space => "Space",
                    Named::ArrowLeft => "Left",
                    Named::ArrowRight => "Right",
                    Named::ArrowUp => "Up",
                    Named::ArrowDown => "Down",
                    Named::Delete => "Delete",
                    Named::Insert => "Insert",
                    Named::Home => "Home",
                    Named::End => "End",
                    Named::PageUp => "PageUp",
                    Named::PageDown => "PageDown",
                    Named::Shift => "LeftShift",
                    Named::Control => "LeftControl",
                    Named::Alt => "LeftAlt",
                    Named::Super => "LeftSuper",
                    Named::CapsLock => "CapsLock",
                    Named::F1 => "F1",
                    Named::F2 => "F2",
                    Named::F3 => "F3",
                    Named::F4 => "F4",
                    Named::F5 => "F5",
                    Named::F6 => "F6",
                    Named::F7 => "F7",
                    Named::F8 => "F8",
                    Named::F9 => "F9",
                    Named::F10 => "F10",
                    Named::F11 => "F11",
                    Named::F12 => "F12",
                    _ => "",
                };
                brawzer_engine::keycodes::from_name(name)
            }
            keyboard::Key::Unidentified => None,
        };
        let code_point = text.and_then(|t| t.chars().next()).filter(|c| !c.is_control()).map_or(0, |c| c as u32);
        let Some(code) = code.or((code_point != 0).then_some(0)) else { return };
        self.engine.key(view, KeyEvent { pressed, code, code_point, modifiers: engine_mods(modifiers), repeat });
    }

    fn run_action(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::NewTab => return self.open_new_tab_ui(),
            Action::CloseTab => {
                if let Some(i) = self.active_pin.take() {
                    // Un onglet épinglé se ferme aussi : il se rouvre au prochain clic sur son raccourci.
                    if let Some(tab) = self.pins.get_mut(i).and_then(Option::take)
                        && let Some(view) = tab.view
                    {
                        self.engine.close_view(view);
                        if let Some(sp) = &tab.split {
                            self.engine.close_view(sp.view);
                        }
                    }
                    self.after_tab_change();
                } else {
                    let i = self.space().active;
                    self.close_tab(i);
                }
            }
            Action::ReopenClosedTab => {
                if let Some(url) = self.spaces[self.space].closed.pop() {
                    self.open_in_new_tab(&url);
                }
            }
            Action::FocusAddress => {
                self.address = Some(self.current().map(|t| t.url.clone()).unwrap_or_default());
                return operation::focus(ADDRESS_ID).chain(operation::select_all(ADDRESS_ID));
            }
            Action::Reload => return Task::done(Message::Reload),
            Action::Back => return Task::done(Message::Back),
            Action::Forward => return Task::done(Message::Forward),
            Action::ZenMode => self.zen = !self.zen,
            Action::ToggleLayout => {
                let next = if self.settings.appearance.layout == Layout::Top { Layout::Sidebar } else { Layout::Top };
                return self.apply_edit(Edit::Layout(next));
            }
            Action::NextSpace | Action::PreviousSpace => {
                let n = self.spaces.len();
                let next = if action == Action::NextSpace { (self.space + 1) % n } else { (self.space + n - 1) % n };
                return Task::done(Message::SelectSpace(next));
            }
            Action::NextTab | Action::PreviousTab => {
                let space = &mut self.spaces[self.space];
                let n = space.tabs.len().max(1);
                space.active = if action == Action::NextTab { (space.active + 1) % n } else { (space.active + n - 1) % n };
                self.active_pin = None;
                self.after_tab_change();
            }
            Action::ElementZapper => {
                if let Some(v) = self.current_view() {
                    self.engine.run_javascript(v, crate::pagejs::ZAPPER);
                } else {
                    self.overlay = Overlay::Shield;
                }
            }
            Action::OpenSettings => self.open_target(Target::Internal(SETTINGS_URL.into()), true),
            Action::Downloads => self.overlay = if self.overlay == Overlay::Downloads { Overlay::None } else { Overlay::Downloads },
            Action::FillPassword => {
                if let Some(view) = self.current_view() {
                    let host = self.current().map(|t| t.host()).unwrap_or_default();
                                self.pass_error = None;
                    return Task::perform(
                        async move { tokio::task::spawn_blocking(move || crate::pass::lookup(&host)).await.unwrap_or_else(|e| Err(e.to_string())) },
                        move |r| Message::PassResult(view, r),
                    );
                }
            }
            Action::PrivateTab => return self.open_private_tab(),
            Action::SplitView => {
                if self.current().is_some_and(|t| t.split.is_some()) {
                    self.close_split();
                } else {
                    self.open_split("https://duckduckgo.com/");
                }
            }
            Action::ReaderMode | Action::PictureInPicture => {
                if let Some(v) = self.current_view() {
                    let js = if action == Action::ReaderMode { crate::pagejs::READER } else { crate::pagejs::PIP };
                    self.engine.run_javascript(v, js);
                }
            }
        }
        Task::none()
    }

    // ----- Souris sur la page -----

    fn send_mouse(&self, kind: MouseKind, button: MouseButton, wheel: (f64, f64)) {
        let Some(view) = self.pane_view() else { return };
        let scale = self.page_scale();
        self.engine.mouse(
            view,
            MouseEvent {
                kind,
                x: (self.cursor.x * scale) as i32,
                y: (self.cursor.y * scale) as i32,
                button,
                buttons: self.buttons,
                modifiers: EngineModifiers::default(),
                wheel_x: wheel.0,
                wheel_y: wheel.1,
                click_count: if matches!(kind, MouseKind::Down | MouseKind::Up) { 1 } else { 0 },
            },
        );
    }

    // ----- Mise à jour -----

    pub fn update(&mut self, message: Message) -> Task<Message> {
        if !matches!(message, Message::MouseMoved(_) | Message::Tick | Message::FlushFrames | Message::SleepCheck | Message::Engine(Event::Frame { .. })) {
            log::debug!("{message:?}");
        }
        match message {
            Message::Engine(event) => return self.on_engine(event),
            Message::NewTab => return self.open_new_tab_ui(),
            Message::OpenUrl(url) => {
                if let Some(fragment) = url.strip_prefix(SETTINGS_URL) {
                    if fragment == "#bouclier" {
                        self.section = Section::Shield;
                    }
                    self.overlay = Overlay::None;
                    self.open_target(Target::Internal(SETTINGS_URL.into()), true);
                } else {
                    self.open_target(Target::Url(url), true);
                }
            }
            Message::AddressFocus => {
                self.address = Some(self.current().map(|t| t.url.clone()).unwrap_or_default());
                return operation::focus(ADDRESS_ID).chain(operation::select_all(ADDRESS_ID));
            }
            Message::AddressInput(text) => self.address = Some(text),
            Message::AddressSubmit => {
                if let Some(text) = self.address.take()
                    && let Some(target) = omnibox::resolve(
                        &omnibox::map_about(&text, &self.settings.about_names),
                        &self.settings.general.search_engine,
                        self.settings.privacy.https_only,
                        self.settings.privacy.clean_urls,
                    )
                {
                    self.open_target(target, false);
                }
            }
            Message::SelectTab(i) => {
                self.spaces[self.space].active = i;
                self.active_pin = None;
                self.after_tab_change();
            }
            Message::CloseTab(i) => self.close_tab(i),
            Message::SelectPin(i) => {
                if self.pins.get(i).is_some_and(Option::is_none)
                    && let Some(url) = self.settings.tabs.pins.get(i).cloned()
                {
                    let (w, h) = self.physical_page_size();
                    let view = self.engine.create_view(w, h, false);
                    self.engine.load(view, &url);
                    self.pins[i] = Some(new_tab_model(Some(view), &url, Instant::now()));
                }
                self.active_pin = Some(i);
                self.after_tab_change();
            }
            Message::PinActiveTab => {
                if let Some(tab) = self.current().filter(|t| !t.is_settings() && self.active_pin.is_none()) {
                    let url = tab.url.clone();
                    if !self.settings.tabs.pins.contains(&url) {
                        self.settings.tabs.pins.push(url);
                        self.pins.push(None);
                        self.save_settings();
                    }
                }
            }
            Message::SelectSpace(i) if i < self.spaces.len() => {
                if i != self.space {
                    let now = Instant::now();
                    self.space_slide = Animation::new(false)
                        .duration(std::time::Duration::from_millis(420))
                        .easing(iced::animation::Easing::EaseOutBack)
                        .go(true, now);
                    SLIDE_FROM_RIGHT.store(i > self.space, std::sync::atomic::Ordering::Relaxed);
                }
                self.space = i;
                self.active_pin = None;
                if self.spaces[i].tabs.is_empty() {
                    self.open_in_new_tab(if self.engine.renders_pages() { "https://duckduckgo.com/" } else { SETTINGS_URL });
                }
                self.after_tab_change();
            }
            Message::SelectSpace(_) => {}
            Message::NewSpace => {
                let colors = [(0xe0, 0xb5, 0x4a), (0x5c, 0xc1, 0x84), (0x9d, 0x8c, 0xf2), (0xf0, 0x8a, 0x3c)];
                let (r, g, b) = colors[self.spaces.len() % colors.len()];
                self.settings.tabs.spaces.push(Space {
                    name: format!("Espace {}", self.spaces.len() + 1),
                    color: brawzer_settings::Rgb(r, g, b),
                    keep_session_cookies: true,
                });
                self.spaces.push(SpaceState { tabs: Vec::new(), active: 0, closed: Vec::new() });
                self.save_settings();
                return Task::done(Message::SelectSpace(self.spaces.len() - 1));
            }
            Message::Back => {
                if let Some(v) = self.current_view() {
                    self.engine.traverse_history(v, -1);
                }
            }
            Message::Forward => {
                if let Some(v) = self.current_view() {
                    self.engine.traverse_history(v, 1);
                }
            }
            Message::Reload => {
                if let Some(v) = self.current_view() {
                    self.engine.reload(v);
                }
            }
            Message::Stop => {
                if let Some(v) = self.current_view() {
                    self.engine.stop(v);
                }
            }
            Message::PaletteInput(q) => {
                self.palette_query = q;
                self.palette_selected = 0;
            }
            Message::PaletteSubmit => {
                if let Some(s) = self.suggestions().into_iter().nth(self.palette_selected) {
                    self.run_suggestion(s);
                }
            }
            Message::PalettePick(i) => {
                if let Some(s) = self.suggestions().into_iter().nth(i) {
                    self.run_suggestion(s);
                }
            }
            Message::CloseOverlay => self.overlay = Overlay::None,
            Message::ToggleShield => self.overlay = if self.overlay == Overlay::Shield { Overlay::None } else { Overlay::Shield },
            Message::SidebarGrab => self.dragging_sidebar = Some((self.cursor_window_x(), self.settings.appearance.sidebar_width)),
            Message::MouseMoved(p) => {
                LAST_WINDOW_CURSOR.lock().map(|mut c| *c = p).ok();
                if let Some((x0, w0)) = self.dragging_sidebar {
                    let w = (w0 as f32 + p.x - x0).round().max(0.0) as u32;
                    self.settings.appearance.sidebar_width =
                        w.clamp(brawzer_settings::Appearance::SIDEBAR_MIN, brawzer_settings::Appearance::SIDEBAR_MAX);
                }
            }
            Message::MouseReleased => {
                if self.dragging_sidebar.take().is_some() {
                    self.save_settings();
                }
            }
            Message::PageResized(size) => {
                self.page_size = size;
                if let Some(view) = self.current_view() {
                    let (w, h) = self.physical_page_size();
                    self.engine.resize(view, w, h, self.window_scale as f64);
                }
            }
            Message::SplitResized(size) => {
                self.split_size = size;
                if let Some(sp) = self.current().and_then(|t| t.split.as_ref()) {
                    let (w, h) = self.physical_split_size();
                    self.engine.resize(sp.view, w, h, self.window_scale as f64);
                }
            }
            Message::SplitMoved(p) => {
                self.pane = 1;
                self.cursor = p;
                self.send_mouse(MouseKind::Move, MouseButton::None, (0.0, 0.0));
            }
            Message::CloseSplit => self.close_split(),
            Message::SnowflakeTick => {
                self.snowflake_running = self.snowflake.running();
                self.snowflake_summary = self.snowflake.summary();
                self.snowflake_stats = self.snowflake.stats();
                self.snowflake_uptime = self.snowflake.uptime();
                if !self.snowflake_running && self.snowflake_error.is_none() {
                    self.snowflake_error = self.snowflake.last_line();
                }
            }
            Message::HistoryQuery(q) => self.history_query = q,
            Message::ClearHistory => {
                self.history.clear();
                crate::history::clear();
            }
            Message::TorTick => {
                if let Some(t) = crate::tor::get() {
                    self.tor_status = Some(t.status());
                    self.tor_circuits = t.circuits();
                }
            }
            Message::ApplyBridges => {
                if let Some(t) = crate::tor::get() {
                    let lines = if self.settings.tor.use_bridges { crate::tor::bridge_lines(&self.settings.tor.bridges) } else { Vec::new() };
                    self.tor_error = t.apply_bridges(lines).err();
                }
            }
            Message::TorNewCircuit => {
                if let Some(t) = crate::tor::get() {
                    t.new_circuit();
                    self.tor_circuits = t.circuits();
                    return Task::done(Message::Reload);
                }
            }
            Message::BridgesAction(action) => {
                let edit = action.is_edit();
                self.bridges_content.perform(action);
                if edit {
                    self.settings.tor.bridges = self.bridges_content.text();
                    self.save_settings();
                }
            }
            Message::AboutName(id, name) => {
                let name = name.trim().trim_start_matches("about:").to_ascii_lowercase();
                if name.is_empty() {
                    self.settings.about_names.remove(&id);
                } else {
                    self.settings.about_names.insert(id, name);
                }
                self.save_settings();
            }
            Message::NoticeDismiss => self.notice = None,
            Message::NoticeFill(i) => {
                if let Some(Notice::Fill { creds, .. }) = self.notice.take()
                    && let (Some(c), Some(view)) = (creds.get(i), self.current_view())
                {
                    self.engine.run_javascript(view, &crate::pass::fill_script(c));
                }
            }
            Message::NoticeSave => {
                if let Some(Notice::Save { host, creds }) = self.notice.take() {
                    self.notice = Some(Notice::Info("Enregistrement dans Proton Pass…".into()));
                    return Task::perform(
                        async move { tokio::task::spawn_blocking(move || crate::pass::save(&host, &creds)).await.unwrap_or_else(|e| Err(e.to_string())) },
                        Message::PassSaved,
                    );
                }
            }
            Message::PassList(host, result) => match result {
                Ok(list) => {
                    self.pass_cache.insert(host.clone(), (Instant::now(), list.clone()));
                    if !list.is_empty() && self.current().is_some_and(|t| t.host() == host) {
                        self.notice = Some(Notice::Fill { host, creds: list });
                    }
                }
                Err(e) => self.pass_error = Some(e),
            },
            Message::PassSavePrompt(host, creds, result) => match result {
                Ok(list) if !list.contains(&creds) && self.current().is_some_and(|t| t.host() == host) => {
                    self.notice = Some(Notice::Save { host, creds });
                }
                Err(e) => self.pass_error = Some(e),
                _ => {}
            },
            Message::PassSaved(result) => {
                self.pass_cache.clear();
                self.notice = Some(Notice::Info(match result {
                    Ok(()) => "Identifiant enregistré dans Proton Pass".into(),
                    Err(e) => format!("Échec de l'enregistrement : {e}"),
                }));
            }
            Message::CancelDownload(i) => self.downloads.cancel(i),
            Message::PassResult(view, result) => match result {
                Ok(c) => self.engine.run_javascript(view, &crate::pass::fill_script(&c)),
                Err(e) => self.pass_error = Some(e),
            },
            Message::OpenFolder => {
                let _ = std::process::Command::new("xdg-open").arg(self.download_dir()).spawn();
            }
            Message::WindowDrag => return window::latest().and_then(window::drag),
            Message::WindowMinimize => return window::latest().and_then(|id| window::minimize(id, true)),
            Message::WindowMaximize => return window::latest().and_then(window::toggle_maximize),
            Message::WindowClose => return window::latest().and_then(window::close),
            Message::PageMoved(p) => {
                self.pane = 0;
                self.cursor = p;
                self.send_mouse(MouseKind::Move, MouseButton::None, (0.0, 0.0));
            }
            Message::PagePress(b) => {
                if self.address.is_some() {
                    self.address = None;
                }
                if self.shift && self.pane == 0 && matches!(b, mouse::Button::Left) {
                    // Aperçu : la page nous renvoie l'adresse du lien par son titre (voir Event::Title).
                    if let Some(view) = self.current_view() {
                        let k = self.settings.appearance.ui_scale as f32 / 100.0;
                        let js = format!("{}({},{});", crate::pagejs::PEEK, self.cursor.x * k, self.cursor.y * k);
                        self.engine.run_javascript(view, &js);
                    }
                    return Task::none();
                }
                let button = mouse_button(b);
                self.buttons |= button as i32;
                self.send_mouse(MouseKind::Down, button, (0.0, 0.0));
            }
            Message::PageRelease(b) => {
                let button = mouse_button(b);
                self.buttons &= !(button as i32);
                self.send_mouse(MouseKind::Up, button, (0.0, 0.0));
            }
            Message::PageScroll(delta) => {
                let (x, y) = match delta {
                    mouse::ScrollDelta::Lines { x, y } => (x * 40.0 * 3.0, y * 40.0 * 3.0),
                    mouse::ScrollDelta::Pixels { x, y } => (x, y),
                };
                // iced compte positivement vers le haut, Ladybird vers le bas.
                self.send_mouse(MouseKind::Wheel, MouseButton::None, (-x as f64, -y as f64));
            }
            Message::PageExit => self.send_mouse(MouseKind::Leave, MouseButton::None, (0.0, 0.0)),
            Message::Keyboard(e) => return self.on_keyboard(e),
            Message::SystemTheme(mode) => {
                self.system_dark = mode == iced::theme::Mode::Dark;
                self.apply_theme();
            }
            Message::WindowScale(s) => {
                self.window_scale = s;
                return Task::done(Message::PageResized(self.page_size));
            }
            // Rien à faire : le message sert à redessiner pendant une animation.
            Message::FlushFrames => {
                // Une seule conversion par onglet et par rafraîchissement, quel que soit le nombre d'images reçues.
                for tab in self.spaces.iter_mut().flat_map(|s| s.tabs.iter_mut()).chain(self.pins.iter_mut().flatten()) {
                    if let Some(frame) = tab.pending_frame.take() {
                        let pixels = Arc::try_unwrap(frame.rgba).unwrap_or_else(|a| (*a).clone());
                        tab.prev_frame = tab.frame.take();
                        tab.frame = Some(image::Handle::from_rgba(frame.width, frame.height, pixels));
                    }
                }
            }
            Message::Tick => {}
            Message::SleepCheck => self.sleep_idle_tabs(),
            Message::Edit(Edit::TorEnabled(v)) => {
                let Some(t) = crate::tor::get() else {
                    self.tor_error = Some("le routeur local n'a pas pu démarrer".into());
                    return Task::none();
                };
                let lines = if self.settings.tor.use_bridges { crate::tor::bridge_lines(&self.settings.tor.bridges) } else { Vec::new() };
                match t.set_enabled(v, lines) {
                    Ok(()) => {
                        self.tor_error = None;
                        self.tor_status = Some(t.status());
                        return Task::batch([self.apply_edit(Edit::TorEnabled(v)), Task::done(Message::Reload)]);
                    }
                    Err(e) => self.tor_error = Some(e),
                }
            }
            Message::ImportVault => {
                self.pass_message = Some(match crate::pass::import(&self.vault_path) {
                    Ok(n) => format!("{n} identifiant(s) importé(s)"),
                    Err(e) => format!("Échec : {e}"),
                });
                self.pass_cache.clear();
            }
            Message::VaultPath(p) => self.vault_path = p,
            Message::Edit(Edit::SnowflakeEnabled(v)) => {
                if self.set_snowflake(v) {
                    return self.apply_edit(Edit::SnowflakeEnabled(v));
                }
            }
            Message::Edit(edit) => return self.apply_edit(edit),
            Message::Section(s) => self.section = s,
            Message::SettingsSearch(q) => {
                if let Some(s) = Section::matching(&q) {
                    self.section = s;
                }
                self.settings_query = q;
            }
            Message::RecordShortcut(a) => self.recording = if self.recording == Some(a) { None } else { Some(a) },
            Message::ResetShortcut(a) => {
                self.recording = None;
                self.settings.shortcuts.0.remove(&a);
                self.save_settings();
            }
            Message::ZapperInput(t) => self.zapper_input = t,
            Message::ZapperAdd => {
                let host = self.current().map(Tab::host).unwrap_or_default();
                if let Some(rule) = brawzer_shield::zapper_rule(&host, &self.zapper_input) {
                    self.settings.shield.custom_rules.push(rule);
                    self.zapper_input.clear();
                    self.restart_needed = true;
                    self.save_settings();
                }
            }
            Message::RemoveRule(i) => {
                if i < self.settings.shield.custom_rules.len() {
                    self.settings.shield.custom_rules.remove(i);
                    self.restart_needed = true;
                    self.save_settings();
                }
            }
            Message::UpdateLists => {
                let settings = self.settings.clone();
                self.lists_state = ListsState::Updating;
                return Task::perform(
                    async move { tokio::task::spawn_blocking(move || blocker::update_lists(&settings, true)).await.unwrap_or_default() },
                    |(n, e)| Message::ListsUpdated(n, e),
                );
            }
            Message::ListsUpdated(downloaded, errors) => {
                if downloaded > 0 {
                    self.restart_needed = true;
                }
                self.lists_state = ListsState::Done { downloaded, errors };
                return Task::perform(
                    async { tokio::task::spawn_blocking(blocker::classifier).await.expect("classifier") },
                    Message::ClassifierReady,
                );
            }
            Message::ClassifierReady(c) => self.classifier = Some(c),
            Message::CheckUpdates => {
                self.update_state = UpdateState::Checking;
                let channel = self.settings.updates.channel;
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let release = brawzer_updater::check(channel).map_err(|e| e.to_string())?;
                            Ok(release.map(|r| {
                                let info = brawzer_updater::fetch_info(&r).ok().flatten();
                                (r.version.to_string(), info.map(|i| i.ladybird_commit), r.published_at.chars().take(10).collect())
                            }))
                        })
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    Message::UpdateChecked,
                );
            }
            Message::UpdateChecked(result) => {
                self.update_state = match result {
                    Ok(None) => UpdateState::UpToDate,
                    Ok(Some((version, ladybird, date))) => UpdateState::Available { version, ladybird, date },
                    Err(e) => UpdateState::Failed(e),
                };
            }
            Message::InstallUpdate => {
                self.update_state = UpdateState::Installing;
                let channel = self.settings.updates.channel;
                return Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            let release = brawzer_updater::check(channel).map_err(|e| e.to_string())?.ok_or("déjà à jour")?;
                            let layout = brawzer_updater::Layout::default_root().ok_or("aucun dossier de données")?;
                            brawzer_updater::install(&release, &layout, &mut |_, _| {}).map_err(|e| e.to_string())?;
                            Ok::<_, String>(release.version.to_string())
                        })
                        .await
                        .unwrap_or_else(|e| Err(e.to_string()))
                    },
                    Message::UpdateInstalled,
                );
            }
            Message::UpdateInstalled(result) => {
                self.update_state = match result {
                    Ok(version) => UpdateState::Installed { version },
                    Err(e) => UpdateState::Failed(e),
                };
            }
            Message::Restart => {
                self.save_session();
                self.engine.quit();
                let installed = brawzer_updater::Layout::default_root().filter(|l| l.current_binary().exists());
                let error = match installed {
                    Some(layout) if matches!(self.update_state, UpdateState::Installed { .. }) => brawzer_updater::restart(&layout),
                    _ => {
                        use std::os::unix::process::CommandExt;
                        match std::env::current_exe() {
                            Ok(exe) => std::process::Command::new(exe).args(std::env::args_os().skip(1)).exec(),
                            Err(e) => e,
                        }
                    }
                };
                log::error!("redémarrage impossible : {error}");
            }
        }
        Task::none()
    }

    fn cursor_window_x(&self) -> f32 {
        LAST_WINDOW_CURSOR.lock().map(|c| c.x).unwrap_or(0.0)
    }
}

static PENDING_SESSION: OnceLock<Mutex<Option<Session>>> = OnceLock::new();
static LAST_WINDOW_CURSOR: Mutex<Point> = Mutex::new(Point::ORIGIN);
/// Sens du glissement lors d'un changement d'espace.
pub static SLIDE_FROM_RIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

fn mouse_button(b: mouse::Button) -> MouseButton {
    match b {
        mouse::Button::Left => MouseButton::Primary,
        mouse::Button::Right => MouseButton::Secondary,
        mouse::Button::Middle => MouseButton::Middle,
        mouse::Button::Back => MouseButton::Back,
        mouse::Button::Forward => MouseButton::Forward,
        mouse::Button::Other(_) => MouseButton::None,
    }
}

fn engine_mods(m: keyboard::Modifiers) -> EngineModifiers {
    EngineModifiers { alt: m.alt(), ctrl: m.control(), shift: m.shift(), logo: m.logo() }
}

/// Couleur d'un site pour le liseré de l'onglet actif : connue pour quelques sites, sinon
/// tirée du nom d'hôte (toujours la même pour un site donné).
pub fn site_tint(host: &str) -> iced::Color {
    const KNOWN: &[(&str, u32)] = &[
        ("youtube.com", 0xe5484d),
        ("wikipedia.org", 0xcfcac0),
        ("github.com", 0x9d8cf2),
        ("ycombinator.com", 0xf08a3c),
        ("proton.me", 0x8f7bf0),
        ("duckduckgo.com", 0xde5833),
        ("reddit.com", 0xff5700),
    ];
    if host.is_empty() {
        return crate::ui::theme::pal().accent;
    }
    if let Some((_, c)) = KNOWN.iter().find(|(h, _)| host == *h || host.ends_with(&format!(".{h}"))) {
        return iced::Color::from_rgb8((c >> 16) as u8, (c >> 8) as u8, *c as u8);
    }
    let hash = host.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    let hue = (hash % 360) as f32;
    hsl(hue, 0.55, 0.62)
}

fn hsl(h: f32, s: f32, l: f32) -> iced::Color {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    iced::Color::from_rgb(r + m, g + m, b + m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_search() {
        assert_eq!(Section::matching("dns"), Some(Section::Dns));
        assert_eq!(Section::matching("cookies"), Some(Section::Tabs));
        assert_eq!(Section::matching("sombre"), Some(Section::Appearance));
        assert_eq!(Section::matching("ladybird"), Some(Section::Updates));
        assert_eq!(Section::matching("x"), None);
    }

    #[test]
    fn tints_are_stable() {
        assert_eq!(site_tint("a.example"), site_tint("a.example"));
        assert_eq!(site_tint("www.youtube.com"), iced::Color::from_rgb8(0xe5, 0x48, 0x4d));
    }
}
