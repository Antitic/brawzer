//! Barre du haut (deux lignes fines) et sidebar à la Arc/Zen.

use std::time::Instant;

use iced::alignment::Vertical;
use iced::widget::{Space, button, column, container, mouse_area, row, rule, scrollable, space, text, text_input};
use iced::{Color, Element, Length, Padding, mouse};

use crate::app::{ADDRESS_ID, App, Message, SLIDE_FROM_RIGHT, Tab, site_tint};
use crate::ui::controls::dot;
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{self, FAINT, FG, LED, MONO, MONO_MEDIUM, MUTED};

fn rgb(c: brawzer_settings::Rgb) -> Color {
    Color::from_rgb8(c.0, c.1, c.2)
}

fn icon_button<'a>(i: Icon, message: Message, tooltip_text: &'a str) -> Element<'a, Message> {
    let _ = tooltip_text;
    button(container(icon(i, 16.0, MUTED)).center(26)).padding(0).style(theme::flat).on_press(message).into()
}

/// Favicon de remplacement : initiale du site sur un carré de sa couleur.
pub fn favicon<'a>(tab: &Tab) -> Element<'a, Message> {
    let host = tab.host();
    if tab.is_settings() {
        return container(icon(Icon::Gear, 11.0, Color::from_rgb8(0x15, 0x13, 0x0f))).center(16).style(theme::fill(theme::BRASS)).into();
    }
    let letter = host.chars().next().map(|c| c.to_ascii_uppercase().to_string()).unwrap_or_else(|| "·".into());
    container(text(letter).size(9).font(theme::SANS_SEMIBOLD).color(Color::from_rgb8(0x15, 0x13, 0x0f)))
        .center(16)
        .style(theme::fill(site_tint(&host)))
        .into()
}

fn shield_button(app: &App) -> Element<'_, Message> {
    let count = app.current().map_or(0, |t| t.stats.total());
    let badge: Element<'_, Message> = if count > 0 {
        container(text(count.to_string()).font(MONO_MEDIUM).size(9).color(Color::from_rgb8(0x1d, 0x16, 0x08)))
            .padding([0, 3])
            .style(theme::fill(theme::BRASS))
            .into()
    } else {
        Space::new().into()
    };
    button(row![icon(Icon::Shield, 16.0, MUTED), badge].spacing(2).align_y(Vertical::Center))
        .padding([5, 5])
        .style(theme::flat)
        .on_press(Message::ToggleShield)
        .into()
}

fn nav_buttons(app: &App) -> Element<'_, Message> {
    let loading = app.current().is_some_and(|t| t.loading);
    row![
        icon_button(Icon::Back, Message::Back, "Précédent"),
        icon_button(Icon::Forward, Message::Forward, "Suivant"),
        if loading { icon_button(Icon::Stop, Message::Stop, "Arrêter") } else { icon_button(Icon::Reload, Message::Reload, "Recharger") },
    ]
    .spacing(2)
    .into()
}

/// Barre d'adresse : l'adresse en monospace, modifiable au clic ou avec Ctrl+L.
fn address_field(app: &App, height: f32) -> Element<'_, Message> {
    let current = app.current();
    let url = current.map(|t| t.url.as_str()).unwrap_or("");
    let https = url.starts_with("https://");
    let lead: Element<'_, Message> = if current.is_some_and(Tab::is_settings) {
        icon(Icon::Gear, 13.0, MUTED).into()
    } else if https {
        icon(Icon::Lock, 13.0, LED).into()
    } else {
        icon(Icon::Globe, 13.0, FAINT).into()
    };
    let field: Element<'_, Message> = match &app.address {
        Some(editing) => text_input("Rechercher ou saisir une adresse", editing)
            .id(ADDRESS_ID)
            .font(MONO)
            .size(12)
            .padding([0, 0])
            .style(theme::input)
            .on_input(Message::AddressInput)
            .on_submit(Message::AddressSubmit)
            .into(),
        None => {
            let (host, rest) = split_url(url);
            mouse_area(
                row![text(host).font(MONO_MEDIUM).size(12).color(FG), text(rest).font(MONO).size(12).color(MUTED)].width(Length::Fill).clip(true),
            )
            .on_press(Message::AddressFocus)
            .interaction(mouse::Interaction::Text)
            .into()
        }
    };
    container(row![lead, field].spacing(7).align_y(Vertical::Center))
        .padding([0, 8])
        .height(height)
        .width(Length::Fill)
        .align_y(Vertical::Center)
        .style(theme::address)
        .into()
}

fn split_url(url: &str) -> (String, String) {
    match url::Url::parse(url) {
        Ok(u) if u.host_str().is_some() => {
            let host = u.host_str().unwrap_or_default().to_owned();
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

/// Liseré à la couleur du site, sur l'onglet actif.
fn tint_bar<'a>(app: &App, tab: &Tab, horizontal: bool) -> Element<'a, Message> {
    let c = if app.settings.appearance.site_tint_line { site_tint(&tab.host()) } else { theme::BRASS };
    let bar = container(Space::new()).style(theme::fill(c));
    if horizontal { bar.width(Length::Fill).height(2).into() } else { bar.width(2).height(Length::Fill).into() }
}

// ---------- En haut ----------

pub fn top(app: &App) -> Element<'_, Message> {
    let space = app.space();
    let space_settings = &app.settings.tabs.spaces[app.space];
    let now = Instant::now();

    let space_tag = container(
        row![dot(rgb(space_settings.color), 7.0), text(space_settings.name.to_uppercase()).font(MONO_MEDIUM).size(11).color(MUTED)]
            .spacing(6)
            .align_y(Vertical::Center),
    )
    .padding([0, 10])
    .height(Length::Fill)
    .align_y(Vertical::Center);

    let mut tabs = row![space_tag, rule::vertical(1).style(theme::line)].height(28);
    for (i, tab) in space.tabs.iter().enumerate() {
        let active = i == space.active && app.active_pin.is_none();
        let grow = tab.shown.interpolate(0.4, 1.0, now);
        let content = row![
            favicon(tab),
            text(tab.label().to_owned()).size(12).wrapping(iced::widget::text::Wrapping::None).width(Length::Fill),
            button(icon(Icon::Close, 12.0, if active { MUTED } else { FAINT })).padding(2).style(theme::flat).on_press(Message::CloseTab(i)),
        ]
        .spacing(8)
        .align_y(Vertical::Center);
        let body = column![
            if active { tint_bar(app, tab, true) } else { Space::new().height(2).into() },
            container(content).padding([0, 10]).height(Length::Fill).align_y(Vertical::Center),
        ];
        tabs = tabs.push(
            button(body)
                .padding(0)
                .width(Length::Fixed(190.0 * grow))
                .height(Length::Fill)
                .style(theme::item(active))
                .on_press(Message::SelectTab(i)),
        );
        tabs = tabs.push(rule::vertical(1).style(theme::line));
    }
    tabs = tabs.push(button(container(icon(Icon::Plus, 15.0, MUTED)).center(28)).padding(0).style(theme::flat).on_press(Message::NewTab));

    let address_row = row![
        nav_buttons(app),
        address_field(app, 24.0),
        shield_button(app),
        icon_button(Icon::More, Message::OpenUrl(crate::app::SETTINGS_URL.into()), "Réglages")
    ]
    .spacing(4)
    .padding([3, 6])
    .align_y(Vertical::Center);

    column![
        scrollable(tabs).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0))).height(28),
        rule::horizontal(1).style(theme::line),
        address_row,
        rule::horizontal(1).style(theme::line),
    ]
    .into()
}

// ---------- Sidebar ----------

pub fn sidebar(app: &App) -> Element<'_, Message> {
    let width = app.settings.appearance.sidebar_width as f32;
    let space = app.space();
    let space_settings = &app.settings.tabs.spaces[app.space];
    let now = Instant::now();

    let nav = row![
        nav_buttons(app),
        space::horizontal(),
        shield_button(app),
        icon_button(Icon::More, Message::OpenUrl(crate::app::SETTINGS_URL.into()), "Réglages")
    ]
    .align_y(Vertical::Center)
    .padding(Padding { top: 6.0, right: 6.0, bottom: 0.0, left: 6.0 });

    // Panneaux épinglés en grille.
    let mut pins = row![].height(38);
    for (i, url) in app.settings.tabs.pins.iter().enumerate() {
        let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_owned())).unwrap_or_default();
        let active = app.active_pin == Some(i);
        let fav = container(
            text(host.chars().next().unwrap_or('·').to_ascii_uppercase().to_string())
                .size(9)
                .font(theme::SANS_SEMIBOLD)
                .color(Color::from_rgb8(0x15, 0x13, 0x0f)),
        )
        .center(16)
        .style(theme::fill(site_tint(&host)));
        let mut cell = column![container(fav).center_x(Length::Fill).center_y(Length::Fill)];
        if active {
            cell = cell.push(container(Space::new()).width(Length::Fill).height(2).style(theme::fill(site_tint(&host))));
        }
        pins = pins.push(
            button(cell).padding(0).width(Length::FillPortion(1)).height(Length::Fill).style(theme::item(active)).on_press(Message::SelectPin(i)),
        );
        pins = pins.push(rule::vertical(1).style(theme::line));
    }
    pins = pins.push(
        button(container(icon(Icon::Pin, 13.0, FAINT)).center_x(Length::Fill).center_y(Length::Fill))
            .width(40)
            .height(Length::Fill)
            .padding(0)
            .style(theme::flat)
            .on_press(Message::PinActiveTab),
    );

    // Liste des onglets de l'espace, qui glisse quand on change d'espace.
    let slide = app.space_slide.interpolate(1.0, 0.0, now);
    let offset = if SLIDE_FROM_RIGHT.load(std::sync::atomic::Ordering::Relaxed) { slide * 30.0 } else { -slide * 30.0 };
    let mut list = column![
        container(
            row![
                container(Space::new()).width(8).height(8).style(theme::fill(rgb(space_settings.color))),
                text(format!("{}{}", space_settings.name.to_uppercase(), if space_settings.keep_session_cookies { "" } else { " · ÉPHÉMÈRE" }))
                    .font(MONO_MEDIUM)
                    .size(10)
                    .color(FAINT),
            ]
            .spacing(8)
            .align_y(Vertical::Center)
        )
        .padding([10, 12])
    ];
    for (i, tab) in space.tabs.iter().enumerate() {
        let active = i == space.active && app.active_pin.is_none();
        let reveal = tab.shown.interpolate(0.0, 1.0, now);
        let content = row![
            favicon(tab),
            text(tab.label().to_owned()).size(13).wrapping(iced::widget::text::Wrapping::None).width(Length::Fill),
            button(icon(Icon::Close, 12.0, FAINT)).padding(2).style(theme::flat).on_press(Message::CloseTab(i)),
        ]
        .spacing(10)
        .align_y(Vertical::Center);
        let body = row![
            if active { tint_bar(app, tab, false) } else { Space::new().width(2).into() },
            container(content)
                .padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 10.0 + (1.0 - reveal) * 16.0 })
                .height(Length::Fill)
                .align_y(Vertical::Center),
        ];
        list = list.push(button(body).padding(0).width(Length::Fill).height(30).style(theme::item(active)).on_press(Message::SelectTab(i)));
    }
    list = list.push(
        button(row![icon(Icon::Plus, 14.0, FAINT), text("Nouvel onglet").size(13).color(FAINT)].spacing(10).align_y(Vertical::Center))
            .padding([7, 12])
            .width(Length::Fill)
            .style(theme::flat)
            .on_press(Message::NewTab),
    );
    let list = container(list).padding(Padding { left: offset.max(0.0), right: (-offset).max(0.0), ..Padding::ZERO });

    // Espaces en bas.
    let mut spaces = row![].height(34);
    for (i, s) in app.settings.tabs.spaces.iter().enumerate() {
        let active = i == app.space;
        let led = if active { rgb(s.color) } else { theme::LED_OFF };
        spaces = spaces.push(
            button(
                container(
                    row![dot(led, 7.0), text(s.name.to_uppercase()).font(MONO_MEDIUM).size(11).color(if active { FG } else { FAINT })]
                        .spacing(7)
                        .align_y(Vertical::Center),
                )
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            )
            .padding(0)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::item(false))
            .on_press(Message::SelectSpace(i)),
        );
        spaces = spaces.push(rule::vertical(1).style(theme::line));
    }
    spaces = spaces.push(button(container(icon(Icon::Plus, 14.0, FAINT)).center(34)).padding(0).style(theme::flat).on_press(Message::NewSpace));

    container(column![
        nav,
        container(address_field(app, 28.0)).padding([6, 8]),
        rule::horizontal(1).style(theme::line),
        pins,
        rule::horizontal(1).style(theme::line),
        scrollable(list).height(Length::Fill).style(theme::scroll),
        rule::horizontal(1).style(theme::line),
        spaces,
    ])
    .width(width)
    .height(Length::Fill)
    .into()
}

/// Bord de la sidebar, à tirer pour régler sa largeur.
pub fn grip<'a>() -> Element<'a, Message> {
    mouse_area(container(rule::vertical(1).style(theme::line)).width(5).height(Length::Fill).center_x(5))
        .on_press(Message::SidebarGrab)
        .interaction(mouse::Interaction::ResizingHorizontally)
        .into()
}
