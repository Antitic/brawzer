//! Icônes fines (trait de 1,5 px sur une grille de 16), dessinées en SVG et teintées à l'affichage.

use std::collections::HashMap;
use std::sync::OnceLock;

use iced::widget::{Svg, svg};
use iced::{Color, Length};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Back,
    Forward,
    Reload,
    Circuit,
    Stop,
    Shield,
    More,
    Plus,
    Close,
    Lock,
    Search,
    Gear,
    Contrast,
    Tabs,
    EyeOff,
    Globe,
    Key,
    Keyboard,
    Download,
    Zap,
    Chart,
    Pin,
    Check,
}

fn path(icon: Icon) -> &'static str {
    match icon {
        Icon::Back => r#"<path d="M10 3 5 8l5 5"/>"#,
        Icon::Forward => r#"<path d="m6 3 5 5-5 5"/>"#,
        Icon::Reload => r#"<path d="M13 8a5 5 0 1 1-1.5-3.6"/><path d="M13 2.5V5h-2.5"/>"#,
        Icon::Circuit => r#"<circle cx="3" cy="8" r="1.6"/><circle cx="13" cy="3.5" r="1.6"/><circle cx="13" cy="12.5" r="1.6"/><path d="M4.4 7.3 11.6 4.2M4.4 8.7l7.2 3.1"/>"#,
        Icon::Stop => r#"<path d="m4 4 8 8M12 4l-8 8"/>"#,
        Icon::Shield => r#"<path d="M8 1.8 3 3.6v4c0 3 2.2 5.2 5 6.6 2.8-1.4 5-3.6 5-6.6v-4z"/>"#,
        Icon::More => r#"<circle cx="8" cy="3.5" r=".7"/><circle cx="8" cy="8" r=".7"/><circle cx="8" cy="12.5" r=".7"/>"#,
        Icon::Plus => r#"<path d="M8 3v10M3 8h10"/>"#,
        Icon::Close => r#"<path d="m4.5 4.5 7 7M11.5 4.5l-7 7"/>"#,
        Icon::Lock => r#"<rect x="3.5" y="7" width="9" height="6.5" rx="1"/><path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2"/>"#,
        Icon::Search => r#"<circle cx="7" cy="7" r="4.2"/><path d="m10.2 10.2 3.3 3.3"/>"#,
        Icon::Gear => {
            r#"<circle cx="8" cy="8" r="2.2"/><path d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M3.4 12.6l1.4-1.4M11.2 4.8l1.4-1.4"/>"#
        }
        Icon::Contrast => r##"<circle cx="8" cy="8" r="5.5"/><path d="M8 2.5v11a5.5 5.5 0 0 0 0-11z" fill="#fff"/>"##,
        Icon::Tabs => r#"<rect x="2" y="3" width="12" height="10" rx="1"/><path d="M2 6h12M6 3v3"/>"#,
        Icon::EyeOff => {
            r#"<path d="M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8z"/><circle cx="8" cy="8" r="2"/><path d="m2.5 13.5 11-11"/>"#
        }
        Icon::Globe => r#"<circle cx="8" cy="8" r="5.8"/><path d="M2.2 8h11.6M8 2.2c1.8 2 1.8 9.6 0 11.6M8 2.2c-1.8 2-1.8 9.6 0 11.6"/>"#,
        Icon::Key => r#"<circle cx="5" cy="10" r="2.8"/><path d="m7 8 6-6M11 4l1.5 1.5M9.5 5.5 11 7"/>"#,
        Icon::Keyboard => r#"<rect x="1.5" y="4" width="13" height="8" rx="1"/><path d="M4 7h.01M6.5 7h.01M9 7h.01M11.5 7h.01M5 9.5h6"/>"#,
        Icon::Download => r#"<path d="M8 2v8M4.5 6.5 8 10l3.5-3.5"/><path d="M2.5 11.5v2h11v-2"/>"#,
        Icon::Zap => r#"<rect x="3" y="3" width="10" height="10" rx="1" stroke-dasharray="2 2"/><path d="m6 6 4 4M10 6l-4 4"/>"#,
        Icon::Chart => r#"<path d="M2.5 13.5h11M4.5 11V8M8 11V4.5M11.5 11V6.5"/>"#,
        Icon::Check => r#"<path d="m3.5 8.5 3 3 6-7"/>"#,
        Icon::Pin => r#"<path d="M6 2h4l-.5 4 2.5 2.5H4L6.5 6zM8 8.5V14"/>"#,
    }
}

fn handle(icon: Icon) -> svg::Handle {
    static CACHE: OnceLock<std::sync::Mutex<HashMap<Icon, svg::Handle>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    cache
        .lock()
        .expect("cache d'icônes")
        .entry(icon)
        .or_insert_with(|| {
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="#fff" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{}</svg>"##,
                path(icon)
            );
            svg::Handle::from_memory(svg.into_bytes())
        })
        .clone()
}

/// L'icône, à la taille donnée, dans la couleur donnée.
pub fn icon<'a>(icon: Icon, size: f32, color: Color) -> Svg<'a> {
    svg(handle(icon)).width(Length::Fixed(size)).height(Length::Fixed(size)).style(move |_, _| svg::Style { color: Some(color) })
}
