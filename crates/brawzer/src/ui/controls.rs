//! Commandes : interrupteur, sélecteur segmenté, curseur, boutons en pilule.

use iced::alignment::Vertical;
use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::{Button, button, canvas as canvas_widget, container, row, slider, text};
use iced::{Border, Color, Element, Length, Point, Rectangle, Renderer, Shadow, Size, Theme, Vector};

use super::theme::{self, MONO, mix, pal};

// ---------- Interrupteur ----------

struct SwitchArt {
    /// 0 : éteint, 1 : allumé (valeur animée).
    t: f32,
}

impl<Message> canvas::Program<Message> for SwitchArt {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let p = pal();
        let (w, h) = (44.0, 26.0);
        let t = self.t.clamp(0.0, 1.0);

        // Rail : gris quand l'interrupteur est éteint, vert quand il est allumé.
        let off = mix(Color::TRANSPARENT, p.fill2, 1.0);
        let track = Path::rounded_rectangle(Point::ORIGIN, Size::new(w, h), (h / 2.0).into());
        frame.fill(&track, mix(off, p.green, t));

        // Bouton blanc, avec une ombre douce.
        let x = 13.0 + 18.0 * t;
        frame.fill(&Path::circle(Point::new(x, h / 2.0 + 1.5), 11.0), Color::from_rgba8(0, 0, 0, 0.18));
        let knob = Path::circle(Point::new(x, h / 2.0), 11.0);
        frame.fill(&knob, Color::WHITE);
        frame.stroke(&knob, Stroke::default().with_color(Color::from_rgba8(0, 0, 0, 0.06)).with_width(0.5));
        vec![frame.into_geometry()]
    }
}

/// Interrupteur. `t` : position animée entre 0 (éteint) et 1 (allumé).
pub fn switch<'a, Message: Clone + 'a>(t: f32, on_toggle: Message) -> Element<'a, Message> {
    button(canvas_widget(SwitchArt { t }).width(44).height(26)).padding(0).style(|_, _| button::Style::default()).on_press(on_toggle).into()
}

// ---------- Sélecteur segmenté ----------

/// Rangée de segments dont un seul est choisi, posé sur un rail arrondi.
pub fn segmented<'a, T, Message>(options: &[(T, &'a str)], selected: &T, on_select: impl Fn(T) -> Message) -> Element<'a, Message>
where
    T: PartialEq + Clone + 'a,
    Message: Clone + 'a,
{
    let keys = options.iter().map(|(value, label)| {
        let is_selected = value == selected;
        let weight = if is_selected { theme::SANS_MEDIUM } else { theme::SANS };
        button(container(text(*label).size(12).font(weight)).height(Length::Fill).align_y(Vertical::Center))
            .padding([0, 12])
            .height(24)
            .style(theme::segment(is_selected))
            .on_press(on_select(value.clone()))
            .into()
    });
    container(row(keys).spacing(2).align_y(Vertical::Center))
        .padding(2)
        .style(|_| container::Style {
            background: Some(pal().fill.into()),
            border: Border { radius: 9.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// Petit point de couleur.
pub fn dot<'a, Message: 'a>(c: Color, size: f32) -> Element<'a, Message> {
    container(text(""))
        .width(size)
        .height(size)
        .style(move |_| container::Style {
            background: Some(c.into()),
            border: Border { radius: (size / 2.0).into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

// ---------- Curseur ----------

/// Curseur fin : rail d'accent, bouton rond blanc, valeur à droite.
pub fn slider_control<'a, Message: Clone + 'a>(
    range: std::ops::RangeInclusive<u32>,
    value: u32,
    unit: &'a str,
    on_change: impl Fn(u32) -> Message + 'a,
) -> Element<'a, Message> {
    let s = slider(range, value, on_change).width(Length::Fixed(190.0)).height(26).style(|_, _| {
        let p = pal();
        slider::Style {
            rail: slider::Rail {
                backgrounds: (p.accent.into(), p.fill2.into()),
                width: 4.0,
                border: Border { radius: 2.0.into(), ..Default::default() },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 11.0 },
                background: Color::WHITE.into(),
                border_width: 0.5,
                border_color: Color::from_rgba8(0, 0, 0, 0.2),
            },
        }
    });
    let readout = container(text(format!("{value}{unit}")).size(13).color(pal().fg2)).width(58).align_x(iced::alignment::Horizontal::Right);
    row![s, readout].spacing(10).align_y(Vertical::Center).into()
}

// ---------- Boutons ----------

pub fn pill_button<'a, Message: Clone + 'a>(content: impl Into<Element<'a, Message>>) -> Button<'a, Message> {
    button(container(content).height(Length::Fill).align_y(Vertical::Center)).padding([0, 14]).height(28).style(theme::pill)
}

pub fn accent_button<'a, Message: Clone + 'a>(content: impl Into<Element<'a, Message>>) -> Button<'a, Message> {
    button(container(content).height(Length::Fill).align_y(Vertical::Center)).padding([0, 14]).height(28).style(theme::pill_accent)
}

/// Touche de clavier affichée dans les raccourcis.
pub fn keycap<'a, Message: 'a>(label: impl Into<String>) -> Element<'a, Message> {
    container(text(label.into()).size(12).font(MONO)).padding([2, 7]).style(theme::chip).into()
}

/// Ombre portée légère pour une carte posée sur la fenêtre.
#[allow(dead_code)]
pub fn soft_shadow() -> Shadow {
    Shadow { color: Color::from_rgba8(0, 0, 0, 0.16), offset: Vector::new(0.0, 6.0), blur_radius: 24.0 }
}
