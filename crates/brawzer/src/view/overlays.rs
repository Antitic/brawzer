//! Recherche Ctrl+T (façon Zen) et popover du bouclier.

use brawzer_settings::Layout;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Space, button, column, container, mouse_area, opaque, row, rule, stack, text, text_input};
use iced::{Element, Length, Padding};

use crate::app::{App, Edit, Message, PALETTE_ID, SuggestionAction, Tab};
use crate::ui::controls::{dot, key, switch};
use crate::ui::icons::{Icon, icon};
use crate::ui::theme::{self, BRASS, FAINT, FG, LED, MONO, MONO_MEDIUM, MUTED, WARN};

fn kbd<'a>(label: &'a str) -> Element<'a, Message> {
    container(text(label).font(MONO_MEDIUM).size(11).color(FG)).padding([1, 5]).style(theme::readout).into()
}

pub fn palette(app: &App) -> Element<'_, Message> {
    let suggestions = app.suggestions();
    let mut list = column![];
    for (i, s) in suggestions.iter().enumerate() {
        let selected = i == app.palette_selected;
        let glyph = match &s.action {
            SuggestionAction::SwitchTo { .. } => Icon::Tabs,
            SuggestionAction::Open(u) if u.starts_with(crate::app::SETTINGS_URL) => Icon::Gear,
            SuggestionAction::Open(_) if s.detail == "adresse" => Icon::Globe,
            SuggestionAction::Open(_) => Icon::Search,
        };
        let line = row![
            if selected {
                container(Space::new()).width(2).height(Length::Fill).style(theme::fill(BRASS)).into()
            } else {
                Element::from(Space::new().width(2))
            },
            container(
                row![
                    icon(glyph, 15.0, if selected { FG } else { MUTED }),
                    text(s.label.clone()).size(14).color(if selected { FG } else { MUTED }).width(Length::Fill),
                    text(s.detail).font(MONO).size(11).color(FAINT),
                ]
                .spacing(12)
                .align_y(Vertical::Center)
            )
            .padding([0, 14])
            .height(Length::Fill)
            .align_y(Vertical::Center),
        ];
        list = list.push(button(line).padding(0).height(38).width(Length::Fill).style(theme::item(false)).on_press(Message::PalettePick(i)).style(
            move |t, s| {
                let mut style = theme::item(false)(t, s);
                if selected {
                    style.background = Some(theme::CHROME_2.into());
                }
                style
            },
        ));
    }

    let input = row![
        icon(Icon::Search, 16.0, MUTED),
        text_input("Rechercher ou saisir une adresse", &app.palette_query)
            .id(PALETTE_ID)
            .size(16)
            .padding([14, 0])
            .style(theme::input)
            .on_input(Message::PaletteInput)
            .on_submit(Message::PaletteSubmit),
    ]
    .spacing(10)
    .align_y(Vertical::Center)
    .padding([0, 14]);

    let foot = row![
        row![kbd("↑"), kbd("↓"), text("naviguer").size(11).color(FAINT)].spacing(4).align_y(Vertical::Center),
        row![kbd("Entrée"), text("ouvrir").size(11).color(FAINT)].spacing(4).align_y(Vertical::Center),
        row![kbd("!yt"), kbd("!w"), text("raccourcis").size(11).color(FAINT)].spacing(4).align_y(Vertical::Center),
        row![kbd("Échap"), text("fermer").size(11).color(FAINT)].spacing(4).align_y(Vertical::Center),
    ]
    .spacing(16)
    .padding([8, 14]);

    let card = container(column![input, rule::horizontal(1).style(theme::line), list, rule::horizontal(1).style(theme::line), foot])
        .width(Length::Fixed(620.0))
        .style(theme::popover);

    stack![
        mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill).style(theme::scrim)).on_press(Message::CloseOverlay),
        container(opaque(card)).width(Length::Fill).align_x(Horizontal::Center).padding(Padding { top: 110.0, ..Padding::ZERO }),
    ]
    .into()
}

fn counter<'a>(value: String, label: &'a str) -> Element<'a, Message> {
    container(column![text(value).font(MONO_MEDIUM).size(20).color(BRASS), text(label).size(11).color(MUTED)].spacing(2))
        .padding([10, 12])
        .width(Length::Fill)
        .into()
}

pub fn shield(app: &App) -> Element<'_, Message> {
    let tab = app.current();
    let host = tab.map(Tab::host).unwrap_or_default();
    let enabled = app.settings.shield.enabled_for(&host);
    let stats = tab.map(|t| t.stats).unwrap_or_default();
    let dark = app.settings.sites.get(&host).and_then(|s| s.force_dark).unwrap_or(app.settings.force_dark_for(&host, false));
    let mb = stats.estimated_bytes_saved() as f64 / 1_000_000.0;

    let header = row![
        text(if host.is_empty() { "—".to_owned() } else { host.clone() }).font(MONO).size(12).width(Length::Fill),
        dot(if enabled { LED } else { WARN }, 7.0),
        text(if enabled { "actif" } else { "désactivé" }).size(11).color(MUTED),
    ]
    .spacing(6)
    .align_y(Vertical::Center)
    .padding([10, 12]);

    let counters = row![
        counter(stats.ads.to_string(), "pubs"),
        rule::vertical(1).style(theme::line),
        counter(stats.trackers.to_string(), "trackers"),
        rule::vertical(1).style(theme::line),
        counter(format!("{mb:.1}").replace('.', ","), "Mo gagnés"),
    ]
    .height(64);

    let site_row = |label: &'static str, sub: Option<&'static str>, key_name: &'static str, on: bool, edit: Edit| -> Element<'_, Message> {
        let mut text_col = column![text(label).size(13)];
        if let Some(sub) = sub {
            text_col = text_col.push(text(sub).size(11).color(MUTED));
        }
        row![text_col.width(Length::Fill), switch(app.switch_t(key_name, on), Message::Edit(edit))].align_y(Vertical::Center).padding([10, 12]).into()
    };

    let zapper = row![
        text_input("Sélecteur CSS à masquer, ex. div.pub", &app.zapper_input)
            .font(MONO)
            .size(12)
            .padding([5, 8])
            .on_input(Message::ZapperInput)
            .on_submit(Message::ZapperAdd),
        key(row![icon(Icon::Zap, 14.0, FG), text("Masquer").size(12)].spacing(6).align_y(Vertical::Center)).on_press(Message::ZapperAdd),
    ]
    .spacing(8)
    .align_y(Vertical::Center)
    .padding([10, 12]);

    let card = container(column![
        header,
        rule::horizontal(1).style(theme::line),
        counters,
        rule::horizontal(1).style(theme::line),
        site_row("Protection sur ce site", None, "site-shield", enabled, Edit::SiteShield(host.clone(), !enabled)),
        rule::horizontal(1).style(theme::line),
        site_row("Mode sombre forcé ici", Some("Recalcul des couleurs par Ladybird"), "site-dark", dark, Edit::SiteDark(host.clone(), !dark)),
        rule::horizontal(1).style(theme::line),
        zapper,
        container(
            key(row![icon(Icon::Chart, 14.0, FG), text("Tableau de bord").size(12)].spacing(6).align_y(Vertical::Center))
                .width(Length::Fill)
                .on_press(Message::OpenUrl(format!("{}#bouclier", crate::app::SETTINGS_URL)))
        )
        .padding(Padding { top: 0.0, right: 12.0, bottom: 12.0, left: 12.0 }),
    ])
    .width(Length::Fixed(320.0))
    .style(theme::popover);

    let (align, padding) = match app.settings.appearance.layout {
        Layout::Sidebar if !app.zen => {
            (Horizontal::Left, Padding { top: 36.0, left: (app.settings.appearance.sidebar_width as f32 - 44.0).max(8.0), ..Padding::ZERO })
        }
        _ => (Horizontal::Right, Padding { top: 62.0, right: 8.0, ..Padding::ZERO }),
    };
    stack![
        mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill)).on_press(Message::CloseOverlay),
        container(opaque(card)).width(Length::Fill).align_x(align).padding(padding),
    ]
    .into()
}
