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
        Some(tab) if app.settings.appearance.site_tint_line && !tab.is_settings() => site_tint(&tab.host()),
        _ => theme::pal().accent,
    };

    let mut layers: Vec<Element<'_, Message>> = vec![container(body).width(Length::Fill).height(Length::Fill).style(theme::window(tint)).into()];
    match app.overlay {
        Overlay::Palette => layers.push(overlays::palette(app)),
        Overlay::Shield => layers.push(overlays::shield(app)),
        Overlay::None => {}
    }
    stack(layers).width(Length::Fill).height(Length::Fill).into()
}
