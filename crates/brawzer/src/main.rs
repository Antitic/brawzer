//! Brawzer : un navigateur en Rust basé sur le moteur Ladybird.

mod app;
mod blocker;
mod chord;
mod downloads;
mod omnibox;
mod pass;
mod pagejs;
mod session;
mod snowflake;
mod ui;
mod view;

use brawzer_settings::Settings;

fn main() -> iced::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let settings_path = Settings::default_path().unwrap_or_else(|_| "settings.toml".into());
    let settings = Settings::load(&settings_path).unwrap_or_else(|e| {
        log::error!("{e} — réglages par défaut utilisés");
        Settings::default()
    });

    // Premier lancement : on télécharge les listes avant de démarrer le moteur, pour que le
    // bouclier soit actif dès la première page.
    if settings.shield.enabled && blocker::nothing_cached(&settings) {
        log::info!("premier lancement : téléchargement des listes de filtres…");
        let (n, errors) = blocker::update_lists(&settings, true);
        log::info!("{n} liste(s) téléchargée(s), {} erreur(s)", errors.len());
    }

    let engine = app::start_engine(&settings);
    let custom_buttons = settings.appearance.custom_window_buttons;

    let mut application =
        iced::application(move || app::App::boot(settings.clone(), settings_path.clone(), engine.clone()), app::App::update, view::view)
            .title(|app: &app::App| match app.current() {
                Some(tab) if !tab.title.is_empty() => format!("{} — Brawzer", tab.title),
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
    application.run()
}
