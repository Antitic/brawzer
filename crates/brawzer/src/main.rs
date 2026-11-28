//! Brawzer : un navigateur en Rust basé sur le moteur Ladybird.

mod app;
mod blocker;
mod chord;
mod downloads;
mod history;
mod omnibox;
mod pass;
mod pagejs;
mod session;
mod snowflake;
mod tor;
mod ui;
mod view;

use brawzer_settings::Settings;

fn main() -> iced::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // Fenêtre privée (`brawzer --private`) : profil temporaire, effacé à la fermeture, rien d'enregistré.
    let private_dir = std::env::args().any(|a| a == "--private").then(|| {
        let tmp = std::env::temp_dir().join(format!("brawzer-prive-{}", std::process::id()));
        let real = brawzer_settings::Settings::default_path().ok();
        let cfg = tmp.join("config");
        if let Some(src) = real.filter(|p| p.is_file()) {
            let _ = std::fs::create_dir_all(cfg.join("brawzer"));
            let _ = std::fs::copy(src, cfg.join("brawzer/settings.toml"));
        }
        // SAFETY: au tout début de `main`, avant tout autre fil.
        unsafe {
            std::env::set_var("XDG_CONFIG_HOME", &cfg);
            std::env::set_var("XDG_DATA_HOME", tmp.join("data"));
            std::env::set_var("XDG_CACHE_HOME", tmp.join("cache"));
        }
        app::PRIVATE_WINDOW.store(true, std::sync::atomic::Ordering::Relaxed);
        tmp
    });

    let settings_path = Settings::default_path().unwrap_or_else(|_| "settings.toml".into());
    let mut settings = Settings::load(&settings_path).unwrap_or_else(|e| {
        log::error!("{e} — réglages par défaut utilisés");
        Settings::default()
    });
    if private_dir.is_some() {
        settings.general.restore_session = false;
    }

    // Le routeur local passe en premier : le moteur doit trouver son proxy dans l'environnement à son démarrage.
    {
        let bridges = if settings.tor.use_bridges { tor::bridge_lines(&settings.tor.bridges) } else { Vec::new() };
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
        let data = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
        let dot = brawzer_privacy::dns::server(&settings.dns);
        if let Err(e) = tor::start_global(&data.join("brawzer"), settings.tor.enabled, bridges, dot) {
            if settings.tor.enabled {
                // Jamais de repli sans Tor : on s'arrête plutôt que de naviguer à découvert.
                eprintln!("Brawzer : Tor est activé mais n'a pas pu démarrer : {e}\nDésactive-le avec tor.enabled = false dans settings.toml.");
                std::process::exit(1);
            }
            log::error!("routeur local indisponible ({e}) : connexions directes");
        }
    }

    // Premier lancement : on télécharge les listes avant de démarrer le moteur, pour que le
    // bouclier soit actif dès la première page.
    if settings.shield.enabled && !settings.tor.enabled && blocker::nothing_cached(&settings) {
        log::info!("premier lancement : téléchargement des listes de filtres…");
        let (n, errors) = blocker::update_lists(&settings, true);
        log::info!("{n} liste(s) téléchargée(s), {} erreur(s)", errors.len());
    }

    let engine = app::start_engine(&settings);
    let custom_buttons = settings.appearance.custom_window_buttons;

    let mut application =
        iced::application(move || app::App::boot(settings.clone(), settings_path.clone(), engine.clone()), app::App::update, view::view)
            .title(|app: &app::App| match app.current() {
                Some(tab) if !tab.title.is_empty() => format!("{} — {}", tab.title, if app::is_private_window() { "Brawzer (navigation privée)" } else { "Brawzer" }),
                _ if app::is_private_window() => "Brawzer (navigation privée)".to_owned(),
                _ => "Brawzer".to_owned(),
            })
            .subscription(app::App::subscription)
            .theme(|_: &app::App| ui::theme::theme())
            .scale_factor(|app: &app::App| app.settings.appearance.ui_scale as f32 / 100.0)
            .default_font(ui::theme::SANS)
            .window(iced::window::Settings { size: iced::Size::new(1280.0, 820.0), decorations: !custom_buttons, ..Default::default() })
            .antialiasing(true);
    for font in ui::theme::FONTS {
        application = application.font(font);
    }
    let result = application.run();
    if let Some(dir) = private_dir {
        let _ = std::fs::remove_dir_all(dir);
    }
    result
}
