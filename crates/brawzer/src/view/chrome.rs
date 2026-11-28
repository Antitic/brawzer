//! Barre du haut (deux lignes fines) et sidebar, sur un voile translucide.

use std::time::Instant;

use iced::alignment::Vertical;
use iced::widget::{Space, button, column, container, mouse_area, row, scrollable, space, text, text_input};
use iced::{Color, Element, Length, Padding, mouse};

use crate::app::{ADDRESS_ID, App, Message, SLIDE_FROM_RIGHT, Tab, site_tint};
use crate::ui::controls::dot;
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{self, SANS_MEDIUM, SANS_SEMIBOLD, alpha, pal};

fn rgb(c: brawzer_settings::Rgb) -> Color {
    Color::from_rgb8(c.0, c.1, c.2)
}

fn icon_button<'a>(i: Icon, message: Message) -> Element<'a, Message> {
    button(container(icon(i, 17.0, pal().fg2)).center(30)).padding(0).style(theme::flat).on_press(message).into()
}

/// Lettre ou icône de remplacement du favicon : un carré arrondi à la couleur du site.
pub fn favicon<'a>(tab: &Tab, size: f32) -> Element<'a, Message> {
    if tab.private {
        return container(icon(Icon::EyeOff, size * 0.62, Color::WHITE)).center(size).style(theme::round_fill(Color::from_rgb8(0x5e, 0x5c, 0xe6), size * 0.3)).into();
    }
    if let Some(handle) = &tab.icon {
        return container(iced::widget::image(handle.clone()).width(size).height(size).content_fit(iced::ContentFit::Contain).border_radius(size * 0.2))
            .center(size)
            .into();
    }
    let host = tab.host();
    let (bg, glyph): (Color, Element<'a, Message>) = if tab.is_settings() {
        (Color::from_rgb8(0x8e, 0x8e, 0x93), icon(Icon::Gear, size * 0.62, Color::WHITE).into())
    } else {
        let tint = site_tint(&host);
        let light = 0.299 * tint.r + 0.587 * tint.g + 0.114 * tint.b > 0.72;
        let ink = if light { Color::from_rgb8(0x1d, 0x1d, 0x1f) } else { Color::WHITE };
        let letter = host.chars().next().map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_else(|| "·".into());
        (tint, text(letter).size(size * 0.5).font(theme::SANS_BOLD).color(ink).into())
    };
    container(glyph).center(size).style(theme::round_fill(bg, size * 0.3)).into()
}

/// Bouton « nouveau circuit », visible seulement quand le navigateur est connecté par Tor.
fn tor_button(app: &App) -> Element<'_, Message> {
    if !matches!(app.tor_status, Some(crate::tor::Status::Connected)) {
        return Space::new().into();
    }
    iced::widget::tooltip(
        button(icon(Icon::Circuit, 17.0, Color::from_rgb8(0x9b, 0x6b, 0xc4))).padding([6, 6]).style(theme::flat).on_press(Message::TorNewCircuit),
        text("Nouveau circuit Tor").size(12),
        iced::widget::tooltip::Position::Bottom,
    )
    .into()
}

fn shield_button(app: &App) -> Element<'_, Message> {
    let count = app.current().map_or(0, |t| t.stats.total());
    let badge: Element<'_, Message> = if count > 0 {
        container(text(count.to_string()).size(9).font(SANS_SEMIBOLD).color(Color::WHITE))
            .padding([1, 5])
            .style(theme::round_fill(pal().accent, 8.0))
            .into()
    } else {
        Space::new().into()
    };
    button(row![icon(Icon::Shield, 17.0, pal().fg2), badge].spacing(2).align_y(Vertical::Center))
        .padding([6, 6])
        .style(theme::flat)
        .on_press(Message::ToggleShield)
        .into()
}

fn nav_buttons(app: &App) -> Element<'_, Message> {
    let loading = app.current().is_some_and(|t| t.loading);
    row![
        icon_button(Icon::Back, Message::Back),
        icon_button(Icon::Forward, Message::Forward),
        if loading { icon_button(Icon::Stop, Message::Stop) } else { icon_button(Icon::Reload, Message::Reload) },
    ]
    .into()
}

fn split_url(url: &str) -> (String, String) {
    match url::Url::parse(url) {
        Ok(u) if u.host_str().is_some() => {
            let host = u.host_str().unwrap_or_default().trim_start_matches("www.").to_owned();
            let mut rest = u.path().to_owned();
            if let Some(q) = u.query() {
                rest.push('?');
                rest.push_str(q);
            }
            (host, if rest == "/" { String::new() } else { rest })
        }
        _ => (url.to_owned(), String::new()),
    }
}

/// Barre d'adresse : une pilule discrète ; l'adresse se modifie au clic ou avec Ctrl+L.
fn address_field(app: &App, height: f32) -> Element<'_, Message> {
    let p = pal();
    let current = app.current();
    let url = current.map(|t| t.url.as_str()).unwrap_or("");
    let lead: Element<'_, Message> = if current.is_some_and(Tab::is_settings) {
        icon(Icon::Gear, 13.0, p.fg2).into()
    } else if url.starts_with("https://") {
        icon(Icon::Lock, 13.0, p.fg2).into()
    } else {
        icon(Icon::Globe, 13.0, p.fg2).into()
    };
    let inner: Element<'_, Message> = match &app.address {
        Some(editing) => row![
            lead,
            text_input("Rechercher ou saisir une adresse", editing)
                .id(ADDRESS_ID)
                .size(13)
                .padding(0)
                .style(theme::input)
                .on_input(Message::AddressInput)
                .on_submit(Message::AddressSubmit),
        ]
        .spacing(7)
        .align_y(Vertical::Center)
        .into(),
        None => {
            let (host, rest) = if current.is_some_and(Tab::is_settings) { ("about:settings".to_owned(), String::new()) } else { split_url(url) };
            mouse_area(
                container(
                    row![lead, text(host).size(13).font(SANS_MEDIUM).color(p.fg), text(rest).size(13).color(p.fg2)]
                        .spacing(6)
                        .align_y(Vertical::Center)
                        .clip(true),
                )
                .center_x(Length::Fill),
            )
            .on_press(Message::AddressFocus)
            .interaction(mouse::Interaction::Text)
            .into()
        }
    };
    container(inner).padding([0, 12]).height(height).width(Length::Fill).align_y(Vertical::Center).style(theme::field(10.0)).into()
}

// ---------- En haut ----------

pub fn top(app: &App) -> Element<'_, Message> {
    let p = pal();
    let space = app.space();
    let now = Instant::now();

    let mut tabs = row![].spacing(4).align_y(Vertical::Center);
    for (i, tab) in space.tabs.iter().enumerate() {
        let active = i == space.active && app.active_pin.is_none();
        let grow = tab.shown.interpolate(0.4, 1.0, now);
        let content = row![
            favicon(tab, 16.0),
            text(tab.label().to_owned())
                .size(12)
                .font(if active { SANS_MEDIUM } else { theme::SANS })
                .color(if active { p.fg } else { p.fg2 })
                .wrapping(iced::widget::text::Wrapping::None)
                .width(Length::Fill),
            button(icon(Icon::Close, 12.0, p.fg2)).padding(2).style(theme::flat).on_press(Message::CloseTab(i)),
        ]
        .spacing(8)
        .align_y(Vertical::Center);
        tabs = tabs.push(
            button(container(content).height(Length::Fill).align_y(Vertical::Center))
                .padding([0, 10])
                .width(Length::Fixed(190.0 * grow))
                .height(28)
                .style(theme::item(active, 8.0))
                .on_press(Message::SelectTab(i)),
        );
    }
    tabs = tabs.push(button(container(icon(Icon::Plus, 15.0, p.fg2)).center(28)).padding(0).style(theme::flat).on_press(Message::NewTab));
    tabs = tabs.push(button(container(icon(Icon::EyeOff, 14.0, p.fg2)).center(28)).padding(0).style(theme::flat).on_press(Message::NewPrivateTab));

    let space_settings = &app.settings.tabs.spaces[app.space];
    let strip = row![
        container(
            row![dot(rgb(space_settings.color), 7.0), text(space_settings.name.clone()).size(11).font(SANS_SEMIBOLD).color(p.fg2)]
                .spacing(6)
                .align_y(Vertical::Center)
        )
        .padding([0, 10]),
        scrollable(tabs).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0))).width(Length::Fill),
    ]
    .align_y(Vertical::Center)
    .padding([8, 12])
    .height(46);

    let toolbar = row![
        nav_buttons(app),
        container(container(address_field(app, 32.0)).max_width(560)).width(Length::Fill).center_x(Length::Fill),
        tor_button(app),
        shield_button(app),
        icon_button(Icon::More, Message::OpenUrl(crate::app::SETTINGS_URL.into())),
    ]
    .spacing(4)
    .align_y(Vertical::Center)
    .padding(Padding { top: 0.0, right: 12.0, bottom: 8.0, left: 12.0 });

    container(column![strip, toolbar]).style(theme::glass).width(Length::Fill).into()
}

// ---------- Sidebar ----------

fn pin_tile<'a>(app: &App, i: usize, url: &str) -> Element<'a, Message> {
    let p = pal();
    let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_owned())).unwrap_or_default();
    let active = app.active_pin == Some(i);
    let tint = site_tint(&host);
    let letter = host.chars().next().map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_else(|| "·".into());
    let light = 0.299 * tint.r + 0.587 * tint.g + 0.114 * tint.b > 0.72;
    let fav = container(text(letter).size(13).font(theme::SANS_BOLD).color(if light { Color::from_rgb8(0x1d, 0x1d, 0x1f) } else { Color::WHITE }))
        .center(26)
        .style(theme::round_fill(tint, 8.0));
    button(container(fav).center(Length::Fill))
        .padding(0)
        .width(Length::FillPortion(1))
        .height(52)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let bg = if active {
                p.sel
            } else if hovered {
                p.fill2
            } else {
                p.fill
            };
            button::Style { background: Some(bg.into()), border: iced::Border { radius: 14.0.into(), ..Default::default() }, ..Default::default() }
        })
        .on_press(Message::SelectPin(i))
        .into()
}

pub fn sidebar(app: &App) -> Element<'_, Message> {
    let p = pal();
    let width = app.settings.appearance.sidebar_width as f32;
    let space = app.space();
    let space_settings = &app.settings.tabs.spaces[app.space];
    let now = Instant::now();

    let nav =
        row![nav_buttons(app), space::horizontal(), tor_button(app), shield_button(app), icon_button(Icon::More, Message::OpenUrl(crate::app::SETTINGS_URL.into()))]
            .align_y(Vertical::Center)
            .padding([0, 8]);

    // Panneaux épinglés : une grille de trois tuiles arrondies.
    let mut pins = column![].spacing(8).padding([0, 12]);
    for (n, chunk) in app.settings.tabs.pins.chunks(3).enumerate() {
        let mut line = row![].spacing(8);
        for (k, url) in chunk.iter().enumerate() {
            line = line.push(pin_tile(app, n * 3 + k, url));
        }
        for _ in chunk.len()..3 {
            line = line.push(Space::new().width(Length::FillPortion(1)));
        }
        pins = pins.push(line);
    }
    pins = pins.push(row![
        space::horizontal(),
        button(row![icon(Icon::Pin, 13.0, p.fg2), text("Épingler").size(11).color(p.fg2)].spacing(5).align_y(Vertical::Center))
            .padding([3, 8])
            .style(theme::flat)
            .on_press(Message::PinActiveTab)
    ]);

    // Onglets de l'espace, qui glissent quand on change d'espace.
    let slide = app.space_slide.interpolate(1.0, 0.0, now);
    let offset = if SLIDE_FROM_RIGHT.load(std::sync::atomic::Ordering::Relaxed) { slide * 30.0 } else { -slide * 30.0 };
    let mut list = column![
        container(
            row![
                dot(rgb(space_settings.color), 7.0),
                text(format!("{}{}", space_settings.name, if space_settings.keep_session_cookies { "" } else { " · éphémère" }))
                    .size(11)
                    .font(SANS_SEMIBOLD)
                    .color(p.fg2),
            ]
            .spacing(7)
            .align_y(Vertical::Center)
        )
        .padding(Padding { top: 6.0, right: 12.0, bottom: 4.0, left: 12.0 })
    ]
    .spacing(2);
    for (i, tab) in space.tabs.iter().enumerate() {
        let active = i == space.active && app.active_pin.is_none();
        let reveal = tab.shown.interpolate(0.0, 1.0, now);
        let content = row![
            favicon(tab, 20.0),
            text(tab.label().to_owned())
                .size(13)
                .font(if active { SANS_MEDIUM } else { theme::SANS })
                .wrapping(iced::widget::text::Wrapping::None)
                .width(Length::Fill),
            button(icon(Icon::Close, 13.0, p.fg2)).padding(2).style(theme::flat).on_press(Message::CloseTab(i)),
        ]
        .spacing(10)
        .align_y(Vertical::Center);
        list = list.push(
            button(container(content).height(Length::Fill).align_y(Vertical::Center).padding(Padding {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: (1.0 - reveal) * 16.0,
            }))
            .padding([0, 10])
            .width(Length::Fill)
            .height(36)
            .style(theme::item(active, 10.0))
            .on_press(Message::SelectTab(i)),
        );
    }
    list = list.push(
        button(
            container(row![icon(Icon::Plus, 15.0, p.fg2), text("Nouvel onglet").size(13).color(p.fg2)].spacing(10).align_y(Vertical::Center))
                .height(Length::Fill)
                .align_y(Vertical::Center),
        )
        .padding([0, 10])
        .width(Length::Fill)
        .height(36)
        .style(theme::flat)
        .on_press(Message::NewTab),
    );
    list = list.push(
        button(
            container(row![icon(Icon::EyeOff, 15.0, p.fg2), text("Nouvel onglet privé").size(13).color(p.fg2)].spacing(10).align_y(Vertical::Center))
                .height(Length::Fill)
                .align_y(Vertical::Center),
        )
        .padding([0, 10])
        .width(Length::Fill)
        .height(36)
        .style(theme::flat)
        .on_press(Message::NewPrivateTab),
    );
    let list = container(list).padding(Padding { left: 8.0 + offset.max(0.0), right: 8.0 + (-offset).max(0.0), ..Padding::ZERO });

    // Espaces : un sélecteur segmenté avec un point de couleur.
    let mut seg = row![].spacing(2).width(Length::Fill);
    for (i, s) in app.settings.tabs.spaces.iter().enumerate() {
        let active = i == app.space;
        seg = seg.push(
            button(
                container(
                    row![dot(rgb(s.color), 7.0), text(s.name.clone()).size(12).font(if active { SANS_MEDIUM } else { theme::SANS })]
                        .spacing(6)
                        .align_y(Vertical::Center),
                )
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            )
            .padding([0, 4])
            .width(Length::Fill)
            .height(26)
            .style(theme::segment(active))
            .on_press(Message::SelectSpace(i)),
        );
    }
    seg = seg.push(button(container(icon(Icon::Plus, 14.0, p.fg2)).center(26)).padding(0).style(theme::flat).on_press(Message::NewSpace));
    let spaces = container(container(seg).padding(2).style(theme::field(9.0))).padding([0, 12]);

    let side = container(
        column![
            Space::new().height(6),
            nav,
            container(address_field(app, 32.0)).padding([0, 12]),
            pins,
            scrollable(list).height(Length::Fill).style(theme::scroll),
            spaces,
        ]
        .spacing(10)
        .padding(Padding { top: 0.0, right: 0.0, bottom: 12.0, left: 0.0 }),
    )
    .width(width)
    .height(Length::Fill)
    .style(theme::glass);
    let _ = alpha;
    side.into()
}

/// Bord de la sidebar, à tirer pour régler sa largeur.
pub fn grip<'a>() -> Element<'a, Message> {
    mouse_area(container(Space::new()).width(6).height(Length::Fill))
        .on_press(Message::SidebarGrab)
        .interaction(mouse::Interaction::ResizingHorizontally)
        .into()
}
