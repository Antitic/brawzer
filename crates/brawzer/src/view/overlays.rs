//! Recherche Ctrl+T (façon Spotlight) et popover du bouclier.

use brawzer_settings::Layout;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Space, button, column, container, mouse_area, opaque, row, rule, stack, text, text_input};
use iced::{Border, Color, Element, Length, Padding};

use crate::app::{App, Edit, Message, PALETTE_ID, SuggestionAction, Tab};
use crate::ui::controls::{dot, pill_button, switch};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{self, SANS_BOLD, SANS_MEDIUM, SANS_SEMIBOLD, pal};

pub fn palette(app: &App) -> Element<'_, Message> {
    let p = pal();
    let suggestions = app.suggestions();
    let mut list = column![].spacing(2).padding(Padding { top: 6.0, right: 10.0, bottom: 10.0, left: 10.0 });
    for (i, s) in suggestions.iter().enumerate() {
        let selected = i == app.palette_selected;
        let glyph = match &s.action {
            SuggestionAction::SwitchTo { .. } => Icon::Tabs,
            SuggestionAction::Open(u) if u.starts_with(crate::app::SETTINGS_URL) => Icon::Gear,
            SuggestionAction::Open(_) if s.detail == "adresse" => Icon::Globe,
            SuggestionAction::Open(_) => Icon::Search,
        };
        let (fg, fg2) = if selected { (Color::WHITE, Color { a: 0.8, ..Color::WHITE }) } else { (p.fg, p.fg2) };
        let tile_bg = if selected { Color { a: 0.22, ..Color::WHITE } } else { p.fill };
        let line = row![
            container(icon(glyph, 15.0, fg2)).center(28).style(theme::round_fill(tile_bg, 8.0)),
            text(s.label.clone()).size(14).color(fg).width(Length::Fill),
            text(s.detail).size(12).color(fg2),
        ]
        .spacing(12)
        .align_y(Vertical::Center);
        list = list.push(
            button(container(line).padding([0, 10]).height(Length::Fill).align_y(Vertical::Center))
                .padding(0)
                .height(44)
                .width(Length::Fill)
                .on_press(Message::PalettePick(i))
                .style(move |t, st| {
                    if selected {
                        button::Style {
                            background: Some(p.accent.into()),
                            text_color: Color::WHITE,
                            border: Border { radius: 10.0.into(), ..Default::default() },
                            ..Default::default()
                        }
                    } else {
                        theme::item(false, 10.0)(t, st)
                    }
                }),
        );
    }

    let input = row![
        icon(Icon::Search, 22.0, p.fg2),
        text_input("Rechercher ou saisir une adresse", &app.palette_query)
            .id(PALETTE_ID)
            .size(21)
            .padding([0, 0])
            .style(theme::input)
            .on_input(Message::PaletteInput)
            .on_submit(Message::PaletteSubmit),
    ]
    .spacing(12)
    .align_y(Vertical::Center)
    .height(62)
    .padding([0, 20]);

    let mut card = column![input];
    if !suggestions.is_empty() {
        card = card.push(rule::horizontal(1).style(theme::line)).push(list);
    }
    let card = container(card).width(Length::Fixed(660.0)).style(theme::popover(20.0));

    stack![
        mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill).style(theme::scrim)).on_press(Message::CloseOverlay),
        container(opaque(card)).width(Length::Fill).align_x(Horizontal::Center).padding(Padding { top: 110.0, ..Padding::ZERO }),
    ]
    .into()
}

fn counter<'a>(value: String, label: &'a str) -> Element<'a, Message> {
    let p = pal();
    column![text(value).size(28).font(SANS_BOLD), text(label).size(12).color(p.fg2)].spacing(0).width(Length::Fill).into()
}

pub fn shield(app: &App) -> Element<'_, Message> {
    let p = pal();
    let tab = app.current();
    let host = tab.map(Tab::host).unwrap_or_default();
    let enabled = app.settings.shield.enabled_for(&host);
    let stats = tab.map(|t| t.stats).unwrap_or_default();
    let dark = app.settings.sites.get(&host).and_then(|s| s.force_dark).unwrap_or(app.settings.force_dark_for(&host, false));
    let mb = stats.estimated_bytes_saved() as f64 / 1_000_000.0;

    let header = row![
        container(icon(Icon::Shield, 20.0, Color::WHITE)).center(36).style(theme::round_fill(if enabled { p.green } else { p.fg3 }, 10.0)),
        column![
            text(if host.is_empty() { "—".to_owned() } else { host.clone() }).size(14).font(SANS_SEMIBOLD),
            text(if enabled { "Protégé" } else { "Bouclier désactivé sur ce site" }).size(12).color(p.fg2)
        ],
    ]
    .spacing(10)
    .align_y(Vertical::Center)
    .padding(Padding { top: 16.0, right: 16.0, bottom: 4.0, left: 16.0 });

    let counters = row![
        counter(stats.ads.to_string(), "pubs"),
        counter(stats.trackers.to_string(), "trackers"),
        counter(format!("{mb:.1}").replace('.', ","), "Mo gagnés")
    ]
    .spacing(6)
    .padding(Padding { top: 10.0, right: 16.0, bottom: 14.0, left: 16.0 });

    let site_row = |label: &'static str, sub: Option<&'static str>, key_name: &'static str, on: bool, edit: Edit| -> Element<'_, Message> {
        let mut left = column![text(label).size(13.5)];
        if let Some(sub) = sub {
            left = left.push(text(sub).size(12).color(p.fg2));
        }
        row![left.width(Length::Fill), switch(app.switch_t(key_name, on), Message::Edit(edit))].align_y(Vertical::Center).padding([10, 16]).into()
    };

    let zapper = row![
        container(
            text_input("Sélecteur CSS à masquer", &app.zapper_input)
                .size(12)
                .padding(0)
                .style(theme::input)
                .on_input(Message::ZapperInput)
                .on_submit(Message::ZapperAdd)
        )
        .padding([0, 10])
        .height(30)
        .align_y(Vertical::Center)
        .width(Length::Fill)
        .style(theme::field(9.0)),
        pill_button(row![icon(Icon::Zap, 14.0, p.fg), text("Masquer").size(12.5).font(SANS_MEDIUM)].spacing(6).align_y(Vertical::Center))
            .on_press(Message::ZapperAdd),
    ]
    .spacing(8)
    .align_y(Vertical::Center)
    .padding(Padding { top: 10.0, right: 16.0, bottom: 8.0, left: 16.0 });

    let dashboard = container(
        pill_button(row![icon(Icon::Chart, 14.0, p.fg), text("Tableau de bord").size(12.5).font(SANS_MEDIUM)].spacing(6).align_y(Vertical::Center))
            .width(Length::Fill)
            .on_press(Message::OpenUrl(format!("{}#bouclier", crate::app::SETTINGS_URL))),
    )
    .padding(Padding { top: 0.0, right: 16.0, bottom: 16.0, left: 16.0 });

    let card = container(column![
        header,
        counters,
        rule::horizontal(1).style(theme::line),
        site_row("Protection sur ce site", None, "site-shield", enabled, Edit::SiteShield(host.clone(), !enabled)),
        rule::horizontal(1).style(theme::line),
        site_row("Mode sombre forcé", Some("Ladybird recalcule les couleurs"), "site-dark", dark, Edit::SiteDark(host.clone(), !dark)),
        rule::horizontal(1).style(theme::line),
        zapper,
        dashboard,
    ])
    .width(Length::Fixed(330.0))
    .style(theme::popover(18.0));
    let _ = dot::<Message>;

    let (align, padding) = match app.settings.appearance.layout {
        Layout::Sidebar if !app.zen => {
            (Horizontal::Left, Padding { top: 56.0, left: (app.settings.appearance.sidebar_width as f32 - 60.0).max(8.0), ..Padding::ZERO })
        }
        _ => (Horizontal::Right, Padding { top: 92.0, right: 14.0, ..Padding::ZERO }),
    };
    stack![
        mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill)).on_press(Message::CloseOverlay),
        container(opaque(card)).width(Length::Fill).align_x(align).padding(padding),
    ]
    .into()
}

fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1_000_000.0;
    if mb >= 1000.0 { format!("{:.2} Go", mb / 1000.0) } else { format!("{mb:.1} Mo") }.replace('.', ",")
}

/// Liste des téléchargements (Ctrl+Maj+J, ou `dl https://…` dans la barre d'adresse).
pub fn downloads(app: &App) -> Element<'_, Message> {
    use crate::downloads::State;
    let p = pal();
    let list = app.downloads.list();
    let mut col = column![].spacing(2).padding(Padding { top: 6.0, right: 8.0, bottom: 8.0, left: 8.0 });
    if list.is_empty() {
        col = col.push(container(text("Aucun téléchargement. Tape « dl https://… » dans la barre d'adresse.").size(13).color(p.fg2)).padding(14));
    }
    for (i, d) in list.iter().enumerate().rev() {
        let name = d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (status, bar) = match &d.state {
            State::Running => {
                let frac = d.total.filter(|t| *t > 0).map_or(0.0, |t| d.received as f32 / t as f32);
                (format!("{} / {}", size(d.received), d.total.map_or("?".into(), size)), Some(frac))
            }
            State::Done => (format!("Terminé · {}", size(d.received)), None),
            State::Failed(e) => (format!("Échec : {e}"), None),
            State::Cancelled => ("Annulé".to_owned(), None),
        };
        let mut info = column![text(name).size(13.5), text(status).size(12).color(p.fg2)].spacing(2).width(Length::Fill);
        if let Some(f) = bar {
            info = info.push(iced::widget::progress_bar(0.0..=1.0, f).girth(4));
        }
        let mut line = row![info].spacing(10).align_y(Vertical::Center).padding([8, 10]);
        if d.state == State::Running {
            line = line.push(pill_button(text("Annuler").size(12)).on_press(Message::CancelDownload(i)));
        }
        col = col.push(line);
    }
    let card = container(column![
        row![text("Téléchargements").size(14).font(SANS_SEMIBOLD).width(Length::Fill), pill_button(text("Ouvrir le dossier").size(12)).on_press(Message::OpenFolder)]
            .align_y(Vertical::Center)
            .padding([12, 16]),
        rule::horizontal(1).style(theme::line),
        col,
    ])
    .width(Length::Fixed(380.0))
    .style(theme::popover(18.0));
    stack![
        mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill)).on_press(Message::CloseOverlay),
        container(opaque(card)).width(Length::Fill).align_x(Horizontal::Right).padding(Padding { top: 56.0, right: 14.0, ..Padding::ZERO }),
    ]
    .into()
}

/// Notification façon Apple, en haut à gauche : identifiants Proton Pass à remplir ou à enregistrer.
pub fn notice(app: &App) -> Option<Element<'_, Message>> {
    use crate::app::Notice;
    use crate::ui::controls::accent_button;
    let n = app.notice.as_ref()?;
    let p = pal();
    let (title, sub, body): (String, String, Option<Element<'_, Message>>) = match n {
        Notice::Fill { host, creds } => {
            let mut list = column![].spacing(4);
            for (i, c) in creds.iter().enumerate() {
                let label = if c.username.is_empty() { "(sans identifiant)".to_owned() } else { c.username.clone() };
                list = list.push(
                    pill_button(row![icon(Icon::Key, 13.0, p.fg2), text(label).size(13)].spacing(8).align_y(Vertical::Center))
                        .width(Length::Fill)
                        .on_press(Message::NoticeFill(i)),
                );
            }
            ("Proton Pass".into(), format!("Identifiants pour {host}"), Some(list.into()))
        }
        Notice::Save { host, creds } => (
            "Enregistrer dans Proton Pass ?".into(),
            format!("{} sur {host}", if creds.username.is_empty() { "Nouveau mot de passe" } else { creds.username.as_str() }),
            Some(
                row![
                    accent_button(text("Enregistrer").size(13)).on_press(Message::NoticeSave),
                    pill_button(text("Plus tard").size(13)).on_press(Message::NoticeDismiss)
                ]
                .spacing(8)
                .into(),
            ),
        ),
        Notice::Info(t) => ("Proton Pass".into(), t.clone(), None),
    };
    let head = row![
        container(icon(Icon::Key, 16.0, Color::WHITE)).center(34).style(theme::round_fill(Color::from_rgb8(0x6d, 0x4a, 0xff), 10.0)),
        column![text(title).size(13.5).font(SANS_SEMIBOLD), text(sub).size(12).color(p.fg2)].spacing(1).width(Length::Fill),
        button(icon(Icon::Close, 12.0, p.fg2)).padding(4).style(theme::flat).on_press(Message::NoticeDismiss),
    ]
    .spacing(10)
    .align_y(Vertical::Center);
    let mut content = column![head].spacing(10);
    if let Some(b) = body {
        content = content.push(b);
    }
    let card = container(content).padding(14).width(Length::Fixed(320.0)).style(theme::popover(18.0));
    Some(container(opaque(card)).padding(Padding { top: 14.0, left: 14.0, ..Padding::ZERO }).into())
}
