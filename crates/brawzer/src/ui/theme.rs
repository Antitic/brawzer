//! Couleurs, polices et styles de l'interface.
//!
//! Direction : interface plate (aplats graphite, filets de 1 px, coins presque droits) et
//! commandes skeuomorphes (interrupteurs, curseurs et touches qui imitent du matériel).

use iced::border::Radius;
use iced::gradient::Linear;
use iced::widget::{button, container, rule, scrollable, text_input};
use iced::{Background, Border, Color, Font, Gradient, Radians, Shadow, Theme, Vector, color, font};

pub const CHROME: Color = color!(0x24221f);
pub const CHROME_2: Color = color!(0x2c2a26);
pub const LINE: Color = color!(0x3a3732);
pub const PAGE: Color = color!(0x181715);
pub const WELL: Color = color!(0x11100e);
pub const FG: Color = color!(0xebe5d8);
pub const MUTED: Color = color!(0xa39d90);
pub const FAINT: Color = color!(0x6f6a60);
pub const BRASS: Color = color!(0xd9a441);
pub const LED: Color = color!(0x7fdc6a);
pub const LED_OFF: Color = color!(0x3d3a34);
pub const WARN: Color = color!(0xe8b04a);

pub const SANS: Font = Font::with_name("IBM Plex Sans");
pub const SANS_SEMIBOLD: Font = Font { weight: font::Weight::Semibold, ..SANS };
pub const MONO: Font = Font::with_name("IBM Plex Mono");
pub const MONO_MEDIUM: Font = Font { weight: font::Weight::Medium, ..MONO };

pub const FONTS: [&[u8]; 5] = [
    include_bytes!("../../../../assets/fonts/IBMPlexSans-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/IBMPlexSans-Medium.ttf"),
    include_bytes!("../../../../assets/fonts/IBMPlexSans-SemiBold.ttf"),
    include_bytes!("../../../../assets/fonts/IBMPlexMono-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/IBMPlexMono-Medium.ttf"),
];

pub fn theme() -> Theme {
    Theme::custom(
        "Brawzer".to_owned(),
        iced::theme::Palette { background: CHROME, text: FG, primary: BRASS, success: LED, warning: WARN, danger: color!(0xe5484d) },
    )
}

fn radius(r: f32) -> Radius {
    Radius::from(r)
}

fn vertical(top: Color, bottom: Color) -> Background {
    Background::Gradient(Gradient::Linear(Linear::new(Radians(std::f32::consts::PI)).add_stop(0.0, top).add_stop(1.0, bottom)))
}

// ---------- Conteneurs ----------

pub fn chrome(_: &Theme) -> container::Style {
    container::Style { background: Some(CHROME.into()), text_color: Some(FG), ..Default::default() }
}

pub fn page(_: &Theme) -> container::Style {
    container::Style { background: Some(PAGE.into()), text_color: Some(FG), ..Default::default() }
}

/// Fond plein d'une couleur (liserés, pastilles).
pub fn fill(c: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style { background: Some(c.into()), ..Default::default() }
}

/// Bloc encadré d'un filet (listes du tableau de bord, cartes DNS).
pub fn outlined(_: &Theme) -> container::Style {
    container::Style { border: Border { color: LINE, width: 1.0, radius: radius(0.0) }, ..Default::default() }
}

pub fn popover(_: &Theme) -> container::Style {
    container::Style {
        background: Some(CHROME.into()),
        text_color: Some(FG),
        border: Border { color: LINE, width: 1.0, radius: radius(4.0) },
        shadow: Shadow { color: Color::from_rgba8(0, 0, 0, 0.6), offset: Vector::new(0.0, 10.0), blur_radius: 30.0 },
        ..Default::default()
    }
}

pub fn scrim(_: &Theme) -> container::Style {
    container::Style { background: Some(Color::from_rgba8(11, 10, 9, 0.7).into()), ..Default::default() }
}

/// Afficheur creusé (valeur d'un curseur, compteurs).
pub fn readout(_: &Theme) -> container::Style {
    container::Style {
        background: Some(WELL.into()),
        text_color: Some(BRASS),
        border: Border { color: Color::from_rgba8(0, 0, 0, 0.6), width: 1.0, radius: radius(3.0) },
        ..Default::default()
    }
}

pub fn address(_: &Theme) -> container::Style {
    container::Style {
        background: Some(PAGE.into()),
        text_color: Some(MUTED),
        border: Border { color: LINE, width: 1.0, radius: radius(3.0) },
        ..Default::default()
    }
}

// ---------- Boutons ----------

/// Bouton plat (icônes de la barre, onglets inactifs).
pub fn flat(_: &Theme, status: button::Status) -> button::Style {
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: hovered.then(|| CHROME_2.into()),
        text_color: if hovered { FG } else { MUTED },
        border: Border { radius: radius(3.0), ..Default::default() },
        ..Default::default()
    }
}

/// Élément de liste (onglet, entrée de menu). `active` : fond de page.
pub fn item(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(
                if active {
                    PAGE
                } else if hovered {
                    CHROME_2
                } else {
                    Color::TRANSPARENT
                }
                .into(),
            ),
            text_color: if active || hovered { FG } else { MUTED },
            border: Border::default(),
            ..Default::default()
        }
    }
}

/// Touche physique : biseau clair en haut, ombre portée, s'enfonce à l'appui.
pub fn key(_: &Theme, status: button::Status) -> button::Style {
    let (top, bottom, shadow) = match status {
        button::Status::Pressed => (color!(0x2c2a26), color!(0x35322d), 0.0),
        button::Status::Hovered => (color!(0x4c4840), color!(0x3a3631), 3.0),
        button::Status::Disabled => (color!(0x34312c), color!(0x2c2a26), 0.0),
        button::Status::Active => (color!(0x45413a), color!(0x34312c), 3.0),
    };
    button::Style {
        background: Some(vertical(top, bottom)),
        text_color: if matches!(status, button::Status::Disabled) { FAINT } else { FG },
        border: Border { color: Color::from_rgba8(0, 0, 0, 0.55), width: 1.0, radius: radius(4.0) },
        shadow: Shadow { color: Color::from_rgba8(0, 0, 0, 0.5), offset: Vector::new(0.0, 1.5), blur_radius: shadow },
        snap: true,
    }
}

/// Touche laiton (action principale).
pub fn key_brass(_: &Theme, status: button::Status) -> button::Style {
    let (top, bottom) = match status {
        button::Status::Pressed => (color!(0xb8852a), color!(0xd6a446)),
        button::Status::Hovered => (color!(0xf5cd78), color!(0xcc9632)),
        _ => (color!(0xf0c56a), color!(0xc48f2c)),
    };
    button::Style {
        background: Some(vertical(top, bottom)),
        text_color: color!(0x2a1f0c),
        border: Border { color: Color::from_rgba8(60, 40, 0, 0.7), width: 1.0, radius: radius(4.0) },
        shadow: Shadow { color: Color::from_rgba8(0, 0, 0, 0.5), offset: Vector::new(0.0, 1.5), blur_radius: 3.0 },
        snap: true,
    }
}

/// Touche d'un sélecteur : relevée, ou enfoncée quand elle est choisie.
pub fn rocker(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        if selected {
            button::Style {
                background: Some(vertical(color!(0x1f1d1a), color!(0x2b2925))),
                text_color: FG,
                border: Border { color: Color::from_rgba8(0, 0, 0, 0.7), width: 1.0, radius: radius(3.0) },
                ..Default::default()
            }
        } else {
            let mut style = key(theme, status);
            style.text_color = MUTED;
            style.border.radius = radius(3.0);
            style
        }
    }
}

// ---------- Champs, filets, défilement ----------

pub fn input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let focused = matches!(status, text_input::Status::Focused { .. });
    text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: radius(0.0) },
        icon: MUTED,
        placeholder: FAINT,
        value: if focused { FG } else { MUTED },
        selection: Color { a: 0.35, ..BRASS },
    }
}

pub fn line(_: &Theme) -> rule::Style {
    rule::Style { color: LINE, radius: radius(0.0), fill_mode: rule::FillMode::Full, snap: true }
}

pub fn scroll(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
        rail.background = None;
        rail.border = Border::default();
        rail.scroller.background = Background::Color(Color { a: 0.5, ..LINE });
        rail.scroller.border = Border { radius: radius(2.0), ..Default::default() };
    }
    style
}
