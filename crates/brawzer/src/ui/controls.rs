//! Commandes skeuomorphes : interrupteur à glissière avec voyant, sélecteur à touches,
//! curseur à bouton strié, touches.

use iced::alignment::Vertical;
use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, gradient};
use iced::widget::{Button, button, canvas as canvas_widget, container, row, slider, text};
use iced::{Background, Border, Color, Element, Gradient, Length, Point, Radians, Rectangle, Renderer, Size, Theme, color};

use super::theme::{self, BRASS, LED, MONO_MEDIUM};

// ---------- Interrupteur ----------

struct SwitchArt {
    /// 0 : éteint, 1 : allumé (valeur animée).
    t: f32,
}

impl<Message> canvas::Program<Message> for SwitchArt {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let (w, h) = (46.0, 24.0);

        // Rainure creusée.
        let track = Path::rounded_rectangle(Point::ORIGIN, Size::new(w, h), 12.0.into());
        frame.fill(
            &track,
            gradient::Linear::new(Point::new(0.0, 0.0), Point::new(0.0, h)).add_stop(0.0, color!(0x0e0d0b)).add_stop(1.0, color!(0x26241f)),
        );
        frame.stroke(&track, Stroke::default().with_color(Color::from_rgba8(255, 255, 255, 0.06)).with_width(1.0));

        // Voyant : visible quand le bouton a glissé à droite.
        let led = Path::circle(Point::new(12.0, h / 2.0), 3.2);
        let lit = self.t.clamp(0.0, 1.0);
        let off = theme::LED_OFF;
        let led_color = Color::from_rgb(off.r + (LED.r - off.r) * lit, off.g + (LED.g - off.g) * lit, off.b + (LED.b - off.b) * lit);
        if lit > 0.05 {
            frame.fill(&Path::circle(Point::new(12.0, h / 2.0), 6.0), Color { a: 0.18 * lit, ..LED });
        }
        frame.fill(&led, led_color);

        // Bouton métallique.
        let x = 12.0 + 22.0 * self.t;
        frame.fill(&Path::circle(Point::new(x, h / 2.0 + 1.5), 10.0), Color::from_rgba8(0, 0, 0, 0.55));
        let knob = Path::circle(Point::new(x, h / 2.0), 10.0);
        frame.fill(
            &knob,
            gradient::Linear::new(Point::new(x - 6.0, 3.0), Point::new(x + 6.0, h - 3.0))
                .add_stop(0.0, color!(0xf4f1ea))
                .add_stop(0.55, color!(0xb5b0a6))
                .add_stop(1.0, color!(0x77726a)),
        );
        frame.stroke(&knob, Stroke::default().with_color(Color::from_rgba8(0, 0, 0, 0.35)).with_width(1.0));
        vec![frame.into_geometry()]
    }
}

/// Interrupteur. `t` : position animée entre 0 (éteint) et 1 (allumé).
pub fn switch<'a, Message: Clone + 'a>(t: f32, on_toggle: Message) -> Element<'a, Message> {
    button(canvas_widget(SwitchArt { t }).width(46).height(24)).padding(0).style(|_, _| button::Style::default()).on_press(on_toggle).into()
}

// ---------- Sélecteur à touches ----------

/// Rangée de touches dont une seule est enfoncée, signalée par un témoin laiton.
pub fn rocker<'a, T, Message>(options: &[(T, &'a str)], selected: &T, on_select: impl Fn(T) -> Message) -> Element<'a, Message>
where
    T: PartialEq + Clone + 'a,
    Message: Clone + 'a,
{
    let keys = options.iter().map(|(value, label)| {
        let is_selected = value == selected;
        let content: Element<'a, Message> = if is_selected {
            row![dot(BRASS, 5.0), text(*label).size(12)].spacing(6).align_y(Vertical::Center).into()
        } else {
            text(*label).size(12).into()
        };
        button(content).padding([4, 11]).height(26).style(theme::rocker(is_selected)).on_press(on_select(value.clone())).into()
    });
    container(row(keys).spacing(2))
        .padding(2)
        .style(|_| container::Style {
            background: Some(theme::WELL.into()),
            border: Border { color: Color::from_rgba8(0, 0, 0, 0.6), width: 1.0, radius: 4.0.into() },
            ..Default::default()
        })
        .into()
}

/// Petit voyant rond.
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

fn metal() -> Background {
    Background::Gradient(Gradient::Linear(
        iced::gradient::Linear::new(Radians(std::f32::consts::PI)).add_stop(0.0, color!(0xf1eee7)).add_stop(1.0, color!(0xa19c92)),
    ))
}

/// Curseur : rainure creusée, partie remplie en laiton, bouton métallique strié, afficheur.
pub fn knob_slider<'a, Message: Clone + 'a>(
    range: std::ops::RangeInclusive<u32>,
    value: u32,
    unit: &'a str,
    on_change: impl Fn(u32) -> Message + 'a,
) -> Element<'a, Message> {
    let s = slider(range, value, on_change).width(Length::Fixed(220.0)).height(22).style(|_, _| slider::Style {
        rail: slider::Rail {
            backgrounds: (BRASS.into(), theme::WELL.into()),
            width: 6.0,
            border: Border { color: Color::from_rgba8(0, 0, 0, 0.7), width: 1.0, radius: 3.0.into() },
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Rectangle { width: 14, border_radius: 3.0.into() },
            background: metal(),
            border_width: 1.0,
            border_color: Color::from_rgba8(0, 0, 0, 0.45),
        },
    });
    let readout = container(text(format!("{value}{unit}")).font(MONO_MEDIUM).size(12)).padding([2, 6]).style(theme::readout);
    row![s, readout].spacing(12).align_y(Vertical::Center).into()
}

// ---------- Touches ----------

pub fn key<'a, Message: Clone + 'a>(content: impl Into<Element<'a, Message>>) -> Button<'a, Message> {
    button(content).padding([4, 12]).height(28).style(theme::key)
}

pub fn key_brass<'a, Message: Clone + 'a>(content: impl Into<Element<'a, Message>>) -> Button<'a, Message> {
    button(content).padding([4, 12]).height(28).style(theme::key_brass)
}
