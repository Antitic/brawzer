//! Zone de la page : l'image rendue par Ladybird, ou une page interne de Brawzer, sur une carte arrondie.

use brawzer_settings::Layout;
use iced::widget::{column, container, image, mouse_area, sensor, text};
use iced::{ContentFit, Element, Length, Padding, mouse};

use crate::app::{App, Message};
use crate::ui::theme::{self, MONO, pal};

const RADIUS: f32 = 14.0;

pub fn view(app: &App) -> Element<'_, Message> {
    let p = pal();
    let radius = if app.zen { 0.0 } else { RADIUS };
    let padding = if app.zen {
        Padding::ZERO
    } else {
        match app.settings.appearance.layout {
            Layout::Sidebar => Padding { top: 8.0, right: 8.0, bottom: 8.0, left: 2.0 },
            Layout::Top => Padding { top: 0.0, right: 8.0, bottom: 8.0, left: 8.0 },
        }
    };
    fn card<'a>(content: Element<'a, Message>, radius: f32, padding: Padding) -> Element<'a, Message> {
        container(container(content).width(Length::Fill).height(Length::Fill).style(theme::page_card(radius)))
            .padding(padding)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    let Some(tab) = app.current() else {
        return card(container(text("Aucun onglet").color(p.fg2)).center(Length::Fill).into(), radius, padding);
    };
    if tab.is_settings() {
        return card(super::settings::view(app, radius), radius, padding);
    }

    let content: Element<'_, Message> = match &tab.frame {
        Some(frame) => image(frame.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill).filter_method(image::FilterMethod::Linear).border_radius(radius).into(),
        None if !app.engine.renders_pages() => container(
            column![
                text(tab.url.clone()).font(MONO).size(13).color(p.fg2),
                text("Le moteur Ladybird n'est pas lié à cette version de Brawzer.").size(16).font(theme::SANS_SEMIBOLD),
                text("L'interface, les réglages et la navigation fonctionnent, mais les pages ne sont pas dessinées. Compile Brawzer avec `--features ladybird` (voir README).")
                    .size(13)
                    .color(p.fg2)
                    .width(460),
            ]
            .spacing(10),
        )
        .center(Length::Fill)
        .into(),
        None => container(text("Chargement…").color(p.fg2)).center(Length::Fill).into(),
    };

    let interactive = mouse_area(content)
        .on_move(Message::PageMoved)
        .on_press(Message::PagePress(mouse::Button::Left))
        .on_release(Message::PageRelease(mouse::Button::Left))
        .on_right_press(Message::PagePress(mouse::Button::Right))
        .on_middle_press(Message::PagePress(mouse::Button::Middle))
        .on_scroll(Message::PageScroll)
        .on_exit(Message::PageExit);

    // La taille se mesure sur la carte entière, marge comprise : on la retire pour le moteur.
    card(sensor(interactive).on_show(Message::PageResized).on_resize(Message::PageResized).into(), radius, padding)
}
