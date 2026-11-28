//! Zone de la page : l'image rendue par Ladybird, ou une page interne de Brawzer.

use iced::widget::{column, container, image, mouse_area, sensor, text};
use iced::{ContentFit, Element, Length, mouse};

use crate::app::{App, Message};
use crate::ui::theme::{self, FAINT, MONO, MUTED};

pub fn view(app: &App) -> Element<'_, Message> {
    let Some(tab) = app.current() else {
        return container(text("Aucun onglet").color(FAINT)).center(Length::Fill).style(theme::page).into();
    };
    if tab.is_settings() {
        return container(super::settings::view(app)).width(Length::Fill).height(Length::Fill).style(theme::page).into();
    }

    let content: Element<'_, Message> = match &tab.frame {
        Some(frame) => image(frame.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill).filter_method(image::FilterMethod::Linear).into(),
        None if !app.engine.renders_pages() => container(
            column![
                text(tab.url.clone()).font(MONO).size(13).color(MUTED),
                text("Le moteur Ladybird n'est pas lié à cette version de Brawzer.").size(15),
                text("L'interface, les réglages et la navigation fonctionnent, mais les pages ne sont pas dessinées. Compile Brawzer avec `--features ladybird` (voir README).")
                    .size(13)
                    .color(FAINT)
                    .width(460),
            ]
            .spacing(10),
        )
        .center(Length::Fill)
        .into(),
        None => container(text("Chargement…").color(FAINT)).center(Length::Fill).into(),
    };

    let interactive = mouse_area(container(content).width(Length::Fill).height(Length::Fill).style(theme::page))
        .on_move(Message::PageMoved)
        .on_press(Message::PagePress(mouse::Button::Left))
        .on_release(Message::PageRelease(mouse::Button::Left))
        .on_right_press(Message::PagePress(mouse::Button::Right))
        .on_middle_press(Message::PagePress(mouse::Button::Middle))
        .on_scroll(Message::PageScroll)
        .on_exit(Message::PageExit);

    sensor(interactive).on_show(Message::PageResized).on_resize(Message::PageResized).into()
}
