//! Les vues : la fenêtre teintée par le site, puis chaque zone dans son module.

mod chrome;
mod overlays;
mod page;
mod settings;

use brawzer_settings::Layout;
use iced::widget::{column, container, row, stack};
use iced::{Element, Length};

use crate::app::{App, Message, Overlay, site_tint};
use crate::ui::theme;

pub fn view(app: &App) -> Element<'_, Message> {
    let page = page::view(app);
    let body: Element<'_, Message> = if app.zen {
        page
    } else {
        match app.settings.appearance.layout {
            Layout::Top => column![chrome::top(app), page].into(),
            Layout::Sidebar => row![chrome::sidebar(app), chrome::grip(), page].into(),
        }
    };

    // La fenêtre prend la teinte du site ouvert (la page d'accueil des réglages garde la teinte d'accent).
    let tint = match app.current() {
        _ if crate::app::is_private_window() => iced::Color::from_rgb8(0x5e, 0x5c, 0xe6),
        Some(tab) if app.settings.appearance.site_tint_line && !tab.is_settings() => site_tint(&tab.host()),
        _ => theme::pal().accent,
    };

    let mut layers: Vec<Element<'_, Message>> = vec![container(body).width(Length::Fill).height(Length::Fill).style(theme::window(tint)).into()];
    match app.overlay {
        Overlay::Palette => layers.push(overlays::palette(app)),
        Overlay::Shield => layers.push(overlays::shield(app)),
        Overlay::Downloads => layers.push(overlays::downloads(app)),
        Overlay::None => {}
    }
    if let Some(n) = overlays::notice(app) {
        layers.push(n);
    }
    if app.settings.appearance.custom_window_buttons {
        layers.push(window_controls());
    }
    stack(layers).width(Length::Fill).height(Length::Fill).into()
}

/// Boutons de fenêtre en haut à droite et poignée de déplacement (fenêtre sans barre du système).
fn window_controls<'a>() -> Element<'a, Message> {
    use iced::widget::{button, mouse_area, text};
    let b = |label: &'a str, m: Message| button(text(label).size(12)).on_press(m).padding([3, 9]).style(button::text);
    let drag = mouse_area(container(text("")).width(Length::Fill).height(8)).on_press(Message::WindowDrag);
    column![
        drag,
        row![iced::widget::space::horizontal(), b("–", Message::WindowMinimize), b("▢", Message::WindowMaximize), b("✕", Message::WindowClose)]
            .padding([0, 8])
    ]
    .into()
}
