//! Couleurs, polices et styles de l'interface.
//!
//! Direction : minimal, arrondi et translucide, dans l'esprit des interfaces d'Apple. La fenêtre
//! prend la teinte du site ouvert ; la sidebar et la barre du haut sont des voiles translucides posés
//! par-dessus (un flou simulé, sans flou réel) ; la page est une carte arrondie qui flotte.

use std::sync::atomic::{AtomicBool, Ordering};

use iced::border::Radius;
use iced::gradient::Linear;
use iced::widget::{button, container, rule, scrollable, text_input};
use iced::{Background, Border, Color, Font, Gradient, Radians, Shadow, Theme, Vector, font};

static DARK: AtomicBool = AtomicBool::new(false);

/// Bascule entre le thème clair et le thème sombre.
pub fn set_dark(dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
}

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}

/// Les couleurs du thème courant.
#[derive(Clone, Copy)]
pub struct Pal {
    pub fg: Color,
    pub fg2: Color,
    pub fg3: Color,
    /// Fond des champs et des boutons discrets.
    pub fill: Color,
    pub fill2: Color,
    pub sep: Color,
    /// Fond d'un groupe de réglages.
    pub card: Color,
    /// Fond de la page et de la fenêtre des réglages.
    pub page: Color,
    pub grouped: Color,
    /// Voile translucide de la sidebar et de la barre du haut.
    pub glass: Color,
    /// Fond de l'élément sélectionné.
    pub sel: Color,
    pub accent: Color,
    pub green: Color,
    pub red: Color,
    pub base: Color,
}

pub fn pal() -> Pal {
    if is_dark() {
        Pal {
            fg: rgba(245, 245, 247, 1.0),
            fg2: rgba(235, 235, 245, 0.62),
            fg3: rgba(235, 235, 245, 0.30),
            fill: rgba(120, 120, 128, 0.24),
            fill2: rgba(120, 120, 128, 0.36),
            sep: rgba(255, 255, 255, 0.10),
            card: rgba(44, 44, 46, 1.0),
            page: rgba(28, 28, 30, 1.0),
            grouped: rgba(36, 36, 38, 1.0),
            glass: rgba(34, 34, 38, 0.58),
            sel: rgba(255, 255, 255, 0.14),
            accent: rgba(10, 132, 255, 1.0),
            green: rgba(48, 209, 88, 1.0),
            red: rgba(255, 69, 58, 1.0),
            base: rgba(12, 12, 15, 1.0),
        }
    } else {
        Pal {
            fg: rgba(29, 29, 31, 1.0),
            fg2: rgba(60, 60, 67, 0.62),
            fg3: rgba(60, 60, 67, 0.32),
            fill: rgba(120, 120, 128, 0.12),
            fill2: rgba(120, 120, 128, 0.20),
            sep: rgba(60, 60, 67, 0.13),
            card: rgba(255, 255, 255, 1.0),
            page: rgba(255, 255, 255, 1.0),
            grouped: rgba(242, 242, 245, 1.0),
            glass: rgba(255, 255, 255, 0.58),
            sel: rgba(255, 255, 255, 1.0),
            accent: rgba(0, 113, 227, 1.0),
            green: rgba(52, 199, 89, 1.0),
            red: rgba(255, 59, 48, 1.0),
            base: rgba(232, 233, 239, 1.0),
        }
    }
}

pub const SANS: Font = Font::with_name("Inter");
pub const SANS_MEDIUM: Font = Font { weight: font::Weight::Medium, ..SANS };
pub const SANS_SEMIBOLD: Font = Font { weight: font::Weight::Semibold, ..SANS };
pub const SANS_BOLD: Font = Font { weight: font::Weight::Bold, ..SANS };
pub const MONO: Font = Font::MONOSPACE;

pub const FONTS: [&[u8]; 4] = [
    include_bytes!("../../../../assets/fonts/Inter-Regular.otf"),
    include_bytes!("../../../../assets/fonts/Inter-Medium.otf"),
    include_bytes!("../../../../assets/fonts/Inter-SemiBold.otf"),
    include_bytes!("../../../../assets/fonts/Inter-Bold.otf"),
];

pub fn theme() -> Theme {
    let p = pal();
    Theme::custom(
        "Brawzer".to_owned(),
        iced::theme::Palette { background: p.page, text: p.fg, primary: p.accent, success: p.green, warning: rgba(255, 159, 10, 1.0), danger: p.red },
    )
}

/// Mélange deux couleurs : `t` = 0 donne `a`, `t` = 1 donne `b`.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    Color { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
}

pub fn alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

fn r(v: f32) -> Radius {
    Radius::from(v)
}

fn linear(angle: f32, stops: &[(f32, Color)]) -> Background {
    let mut g = Linear::new(Radians(angle));
    for (offset, color) in stops {
        g = g.add_stop(*offset, *color);
    }
    Background::Gradient(Gradient::Linear(g))
}

// ---------- Surfaces ----------

/// Fond de la fenêtre : la teinte du site se fond dans la couleur de base, en diagonale.
pub fn window(tint: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let p = pal();
        let strength = if is_dark() { 0.55 } else { 0.5 };
        container::Style {
            background: Some(linear(
                2.2,
                &[
                    (0.0, mix(p.base, tint, strength)),
                    (0.45, mix(p.base, tint, strength * 0.35)),
                    (1.0, mix(p.base, mix(tint, Color::from_rgb8(0x5e, 0x5c, 0xe6), 0.5), strength * 0.7)),
                ],
            )),
            text_color: Some(p.fg),
            ..Default::default()
        }
    }
}

/// Voile translucide de la sidebar et de la barre du haut.
pub fn glass(_: &Theme) -> container::Style {
    let p = pal();
    container::Style { background: Some(p.glass.into()), text_color: Some(p.fg), ..Default::default() }
}

/// La page : une carte arrondie qui flotte au-dessus de la fenêtre.
pub fn page_card(radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let p = pal();
        container::Style {
            background: Some(p.page.into()),
            text_color: Some(p.fg),
            border: Border { radius: r(radius), ..Default::default() },
            shadow: if radius > 0.0 {
                Shadow { color: Color::from_rgba8(0, 0, 0, if is_dark() { 0.5 } else { 0.16 }), offset: Vector::new(0.0, 8.0), blur_radius: 30.0 }
            } else {
                Shadow::default()
            },
            ..Default::default()
        }
    }
}

/// Fond uni avec des coins arrondis (par coin : haut-gauche, haut-droite, bas-droite, bas-gauche).
pub fn solid(color: Color, radius: [f32; 4]) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(color.into()),
        border: Border {
            radius: Radius { top_left: radius[0], top_right: radius[1], bottom_right: radius[2], bottom_left: radius[3] },
            ..Default::default()
        },
        ..Default::default()
    }
}

pub fn round_fill(c: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    solid(c, [radius; 4])
}

/// Champ discret (barre d'adresse, recherche).
pub fn field(radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let p = pal();
        container::Style {
            background: Some(p.fill.into()),
            text_color: Some(p.fg2),
            border: Border { radius: r(radius), ..Default::default() },
            ..Default::default()
        }
    }
}

/// Groupe de réglages : un bloc blanc (ou gris foncé) arrondi.
pub fn group(_: &Theme) -> container::Style {
    let p = pal();
    container::Style {
        background: Some(p.card.into()),
        text_color: Some(p.fg),
        border: Border { color: p.sep, width: 0.5, radius: r(12.0) },
        ..Default::default()
    }
}

pub fn banner(_: &Theme) -> container::Style {
    let p = pal();
    container::Style {
        background: Some(mix(p.card, p.accent, 0.12).into()),
        text_color: Some(p.fg),
        border: Border { radius: r(12.0), ..Default::default() },
        ..Default::default()
    }
}

pub fn popover(radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let p = pal();
        container::Style {
            background: Some(mix(p.card, p.page, 0.3).into()),
            text_color: Some(p.fg),
            border: Border { color: p.sep, width: 0.5, radius: r(radius) },
            shadow: Shadow {
                color: Color::from_rgba8(0, 0, 0, if is_dark() { 0.6 } else { 0.22 }),
                offset: Vector::new(0.0, 14.0),
                blur_radius: 40.0,
            },
            ..Default::default()
        }
    }
}

pub fn scrim(_: &Theme) -> container::Style {
    container::Style { background: Some(Color::from_rgba8(0, 0, 0, if is_dark() { 0.42 } else { 0.2 }).into()), ..Default::default() }
}

/// Petit afficheur de valeur (compteur, raccourci clavier).
pub fn chip(_: &Theme) -> container::Style {
    let p = pal();
    container::Style {
        background: Some(p.fill.into()),
        text_color: Some(p.fg),
        border: Border { radius: r(6.0), ..Default::default() },
        ..Default::default()
    }
}

// ---------- Boutons ----------

/// Bouton d'icône : un fond discret au survol.
pub fn flat(_: &Theme, status: button::Status) -> button::Style {
    let p = pal();
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: hovered.then(|| p.fill.into()),
        text_color: if hovered { p.fg } else { p.fg2 },
        border: Border { radius: r(8.0), ..Default::default() },
        ..Default::default()
    }
}

/// Élément de liste (onglet, ligne de menu). `active` : fond de sélection.
pub fn item(active: bool, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let p = pal();
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let bg = if active {
            Some(p.sel.into())
        } else if hovered {
            Some(p.fill.into())
        } else {
            None
        };
        button::Style {
            background: bg,
            text_color: p.fg,
            border: Border { radius: r(radius), ..Default::default() },
            shadow: if active && !is_dark() {
                Shadow { color: Color::from_rgba8(0, 0, 0, 0.12), offset: Vector::new(0.0, 1.0), blur_radius: 3.0 }
            } else {
                Shadow::default()
            },
            snap: true,
        }
    }
}

/// Élément choisi dans une liste de réglages : fond d'accent, texte blanc.
pub fn accent_item(_: &Theme, _: button::Status) -> button::Style {
    let p = pal();
    button::Style {
        background: Some(p.accent.into()),
        text_color: Color::WHITE,
        border: Border { radius: r(9.0), ..Default::default() },
        ..Default::default()
    }
}

/// Bouton en pilule (action secondaire).
pub fn pill(_: &Theme, status: button::Status) -> button::Style {
    let p = pal();
    let bg = match status {
        button::Status::Hovered => p.fill2,
        button::Status::Pressed => mix(p.fill2, p.fg, 0.08),
        _ => p.fill,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: if matches!(status, button::Status::Disabled) { p.fg3 } else { p.fg },
        border: Border { radius: r(999.0), ..Default::default() },
        ..Default::default()
    }
}

/// Bouton en pilule d'accent (action principale).
pub fn pill_accent(_: &Theme, status: button::Status) -> button::Style {
    let p = pal();
    let bg = match status {
        button::Status::Hovered => mix(p.accent, Color::WHITE, 0.1),
        button::Status::Pressed => mix(p.accent, Color::BLACK, 0.1),
        _ => p.accent,
    };
    button::Style {
        background: Some(bg.into()),
        text_color: Color::WHITE,
        border: Border { radius: r(999.0), ..Default::default() },
        ..Default::default()
    }
}

/// Segment d'un sélecteur : relevé quand il est choisi.
pub fn segment(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, _| {
        let p = pal();
        button::Style {
            background: selected.then(|| p.sel.into()),
            text_color: if selected { p.fg } else { p.fg2 },
            border: Border { radius: r(7.0), ..Default::default() },
            shadow: if selected && !is_dark() {
                Shadow { color: Color::from_rgba8(0, 0, 0, 0.14), offset: Vector::new(0.0, 1.0), blur_radius: 3.0 }
            } else {
                Shadow::default()
            },
            snap: true,
        }
    }
}

/// Ligne cliquable sans fond (choix dans une liste de réglages).
pub fn row_button(_: &Theme, status: button::Status) -> button::Style {
    let p = pal();
    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style { background: hovered.then(|| alpha(p.fg, 0.04).into()), text_color: p.fg, border: Border::default(), ..Default::default() }
}

// ---------- Champs, filets, défilement ----------

pub fn input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let p = pal();
    let _ = status;
    text_input::Style {
        background: Color::TRANSPARENT.into(),
        border: Border { color: Color::TRANSPARENT, width: 0.0, radius: r(0.0) },
        icon: p.fg2,
        placeholder: p.fg2,
        value: p.fg,
        selection: alpha(p.accent, 0.35),
    }
}

pub fn line(_: &Theme) -> rule::Style {
    rule::Style { color: pal().sep, radius: r(0.0), fill_mode: rule::FillMode::Full, snap: true }
}

pub fn scroll(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(theme, status);
    for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
        rail.background = None;
        rail.border = Border::default();
        rail.scroller.background = Background::Color(alpha(pal().fg, 0.22));
        rail.scroller.border = Border { radius: r(3.0), ..Default::default() };
    }
    style
}
