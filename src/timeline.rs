use iced::alignment::{Horizontal, Vertical};
use iced::mouse;
use iced::widget::canvas::{self, event, fill, Canvas, Frame, Geometry, Path, Stroke, Text};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::bitrate::format_timecode_short;
use crate::theme::{BORDER_HAIRLINE, CTA_BG, CTA_TEXT, INPUT_BG, SILVER, TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY};

const TRACK_PAD_X: f32 = 14.0;
const TRACK_Y: f32 = 34.0;
const TRACK_H: f32 = 38.0;
const HANDLE_HIT_RADIUS: f32 = 14.0;
const MIN_GAP_SECS: f64 = 0.2;

#[derive(Debug, Clone, Copy)]
pub enum TimelineEvent {
    StartChanged(f64),
    EndChanged(f64),
    RangeMoved(f64, f64),
}

#[derive(Debug, Clone, Copy, Default)]
pub enum DragMode {
    #[default]
    None,
    Start,
    End,
    Window {
        grab_offset_secs: f64,
        span_secs: f64,
    },
}

pub struct Timeline<'a, Message> {
    duration_secs: f64,
    start_secs: f64,
    end_secs: f64,
    on_change: Box<dyn Fn(TimelineEvent) -> Message + 'a>,
}

impl<'a, Message> Timeline<'a, Message> {
    pub fn new(
        duration_secs: f64,
        start_secs: f64,
        end_secs: f64,
        on_change: impl Fn(TimelineEvent) -> Message + 'a,
    ) -> Self {
        let dur = duration_secs.max(0.0);
        let s = if dur > 0.0 {
            start_secs.clamp(0.0, dur)
        } else {
            0.0
        };
        let e = if dur > 0.0 {
            end_secs.clamp(s, dur)
        } else {
            0.0
        };
        Self {
            duration_secs: dur,
            start_secs: s,
            end_secs: e,
            on_change: Box::new(on_change),
        }
    }

    pub fn view(self) -> Element<'a, Message>
    where
        Message: 'a,
    {
        Canvas::new(self)
            .width(Length::Fill)
            .height(Length::Fixed(96.0))
            .into()
    }

    fn track_rect(&self, bounds: Rectangle) -> Rectangle {
        let w = (bounds.width - TRACK_PAD_X * 2.0).max(20.0);
        Rectangle {
            x: TRACK_PAD_X,
            y: TRACK_Y,
            width: w,
            height: TRACK_H,
        }
    }

    fn x_to_secs(&self, x: f32, track: Rectangle) -> f64 {
        if self.duration_secs <= 0.0 || track.width <= 0.0 {
            return 0.0;
        }
        let ratio = ((x - track.x) / track.width).clamp(0.0, 1.0) as f64;
        ratio * self.duration_secs
    }

    fn secs_to_x(&self, secs: f64, track: Rectangle) -> f32 {
        if self.duration_secs <= 0.0 {
            return track.x;
        }
        let ratio = (secs / self.duration_secs).clamp(0.0, 1.0) as f32;
        track.x + ratio * track.width
    }
}

impl<Message> canvas::Program<Message> for Timeline<'_, Message> {
    type State = DragMode;

    fn update(
        &self,
        state: &mut Self::State,
        ev: canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> (event::Status, Option<Message>) {
        if self.duration_secs <= 0.2 {
            *state = DragMode::None;
            return (event::Status::Ignored, None);
        }

        let track = self.track_rect(bounds);
        let start_x = self.secs_to_x(self.start_secs, track);
        let end_x = self.secs_to_x(self.end_secs, track);

        match ev {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(pos) = cursor.position_in(bounds) else {
                    return (event::Status::Ignored, None);
                };
                if pos.y < TRACK_Y - 18.0 || pos.y > TRACK_Y + TRACK_H + 14.0 {
                    return (event::Status::Ignored, None);
                }

                let d_start = (pos.x - start_x).abs();
                let d_end = (pos.x - end_x).abs();

                if d_start <= HANDLE_HIT_RADIUS && d_start <= d_end {
                    *state = DragMode::Start;
                    return (event::Status::Captured, None);
                }
                if d_end <= HANDLE_HIT_RADIUS {
                    *state = DragMode::End;
                    return (event::Status::Captured, None);
                }
                if pos.x > start_x && pos.x < end_x && pos.y >= TRACK_Y && pos.y <= TRACK_Y + TRACK_H
                {
                    let grab_secs = self.x_to_secs(pos.x, track);
                    *state = DragMode::Window {
                        grab_offset_secs: grab_secs - self.start_secs,
                        span_secs: self.end_secs - self.start_secs,
                    };
                    return (event::Status::Captured, None);
                }

                let clicked_secs = self.x_to_secs(pos.x, track);
                if d_start <= d_end {
                    let max_s = (self.end_secs - MIN_GAP_SECS).max(0.0);
                    *state = DragMode::Start;
                    return (
                        event::Status::Captured,
                        Some((self.on_change)(TimelineEvent::StartChanged(
                            clicked_secs.clamp(0.0, max_s),
                        ))),
                    );
                } else {
                    let min_e = (self.start_secs + MIN_GAP_SECS).min(self.duration_secs);
                    *state = DragMode::End;
                    return (
                        event::Status::Captured,
                        Some((self.on_change)(TimelineEvent::EndChanged(
                            clicked_secs.clamp(min_e, self.duration_secs),
                        ))),
                    );
                }
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if matches!(state, DragMode::None) {
                    return (event::Status::Ignored, None);
                }
                let Some(pos) = cursor.position_from(bounds.position()) else {
                    return (event::Status::Ignored, None);
                };
                let secs = self.x_to_secs(pos.x, track);
                match *state {
                    DragMode::Start => {
                        let max_s = (self.end_secs - MIN_GAP_SECS).max(0.0);
                        let new_s = secs.clamp(0.0, max_s);
                        return (
                            event::Status::Captured,
                            Some((self.on_change)(TimelineEvent::StartChanged(new_s))),
                        );
                    }
                    DragMode::End => {
                        let min_e = (self.start_secs + MIN_GAP_SECS).min(self.duration_secs);
                        let new_e = secs.clamp(min_e, self.duration_secs);
                        return (
                            event::Status::Captured,
                            Some((self.on_change)(TimelineEvent::EndChanged(new_e))),
                        );
                    }
                    DragMode::Window {
                        grab_offset_secs,
                        span_secs,
                    } => {
                        let max_start = (self.duration_secs - span_secs).max(0.0);
                        let new_s = (secs - grab_offset_secs).clamp(0.0, max_start);
                        let new_e = (new_s + span_secs).min(self.duration_secs);
                        return (
                            event::Status::Captured,
                            Some((self.on_change)(TimelineEvent::RangeMoved(new_s, new_e))),
                        );
                    }
                    DragMode::None => {}
                }
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if !matches!(state, DragMode::None) {
                    *state = DragMode::None;
                    return (event::Status::Captured, None);
                }
            }
            _ => {}
        }

        (event::Status::Ignored, None)
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.duration_secs <= 0.2 {
            return mouse::Interaction::default();
        }
        match state {
            DragMode::Start | DragMode::End => return mouse::Interaction::ResizingHorizontally,
            DragMode::Window { .. } => return mouse::Interaction::Grabbing,
            DragMode::None => {}
        }
        if let Some(pos) = cursor.position_in(bounds) {
            let track = self.track_rect(bounds);
            if pos.y >= TRACK_Y - 12.0 && pos.y <= TRACK_Y + TRACK_H + 10.0 {
                let start_x = self.secs_to_x(self.start_secs, track);
                let end_x = self.secs_to_x(self.end_secs, track);
                if (pos.x - start_x).abs() <= HANDLE_HIT_RADIUS
                    || (pos.x - end_x).abs() <= HANDLE_HIT_RADIUS
                {
                    return mouse::Interaction::ResizingHorizontally;
                }
                if pos.x > start_x && pos.x < end_x && pos.y >= TRACK_Y && pos.y <= TRACK_Y + TRACK_H
                {
                    return mouse::Interaction::Grab;
                }
                return mouse::Interaction::Pointer;
            }
        }
        mouse::Interaction::default()
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let track = self.track_rect(bounds);

        // Base de la pista
        let base_path = Path::rounded_rectangle(
            Point::new(track.x, track.y),
            Size::new(track.width, track.height),
            6.0.into(),
        );
        frame.fill(&base_path, INPUT_BG);
        frame.stroke(
            &base_path,
            Stroke::default().with_width(1.0).with_color(BORDER_HAIRLINE),
        );

        if self.duration_secs <= 0.1 {
            let bar_count = 40usize;
            for i in 1..bar_count {
                let x = track.x + (i as f32 / bar_count as f32) * track.width;
                let h = if i % 5 == 0 { 16.0 } else { 9.0 };
                let tick = Path::line(
                    Point::new(x, track.y + (track.height - h) * 0.5),
                    Point::new(x, track.y + (track.height + h) * 0.5),
                );
                frame.stroke(
                    &tick,
                    Stroke::default().with_width(1.0).with_color(Color {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 0.08,
                    }),
                );
            }
            frame.fill_text(Text {
                content: "Carga un video para activar la línea de tiempo".to_string(),
                position: Point::new(track.x + track.width * 0.5, track.y + track.height * 0.5),
                color: TEXT_DIM,
                size: 11.5.into(),
                horizontal_alignment: Horizontal::Center,
                vertical_alignment: Vertical::Center,
                ..Text::default()
            });
            return vec![frame.into_geometry()];
        }

        // Onda monocromática de fondo
        let tick_count = ((track.width / 8.0) as usize).clamp(28, 96);
        for i in 1..tick_count {
            let t = i as f32 / tick_count as f32;
            let x = track.x + t * track.width;
            let wave = ((t * 19.0).sin().abs() * 0.55 + (t * 43.0).cos().abs() * 0.45) * 20.0 + 4.0;
            let line = Path::line(
                Point::new(x, track.y + (track.height - wave) * 0.5),
                Point::new(x, track.y + (track.height + wave) * 0.5),
            );
            frame.stroke(
                &line,
                Stroke::default().with_width(1.3).with_color(Color {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.12,
                }),
            );
        }

        let start_x = self.secs_to_x(self.start_secs, track);
        let end_x = self.secs_to_x(self.end_secs, track);
        let active_w = (end_x - start_x).max(4.0);

        // Zonas descartadas oscuras
        let dim_color = Color {
            r: 0.02,
            g: 0.02,
            b: 0.025,
            a: 0.78,
        };
        if start_x > track.x + 1.0 {
            let left_dim = Path::rounded_rectangle(
                Point::new(track.x, track.y),
                Size::new((start_x - track.x).max(0.0), track.height),
                iced::border::Radius {
                    top_left: 6.0,
                    top_right: 0.0,
                    bottom_right: 0.0,
                    bottom_left: 6.0,
                },
            );
            frame.fill(&left_dim, dim_color);
        }
        if end_x < track.x + track.width - 1.0 {
            let right_dim = Path::rounded_rectangle(
                Point::new(end_x, track.y),
                Size::new((track.x + track.width - end_x).max(0.0), track.height),
                iced::border::Radius {
                    top_left: 0.0,
                    top_right: 6.0,
                    bottom_right: 6.0,
                    bottom_left: 0.0,
                },
            );
            frame.fill(&right_dim, dim_color);
        }

        // Región activa en gradiente blanco / gris luminoso
        let active_rect = Path::rounded_rectangle(
            Point::new(start_x, track.y),
            Size::new(active_w, track.height),
            4.0.into(),
        );
        let active_grad = canvas::gradient::Linear::new(
            Point::new(start_x, track.y),
            Point::new(end_x, track.y),
        )
        .add_stop(0.0, Color { r: 0.90, g: 0.90, b: 0.92, a: 0.30 })
        .add_stop(0.5, Color { r: 0.98, g: 0.98, b: 0.99, a: 0.22 })
        .add_stop(1.0, Color { r: 0.85, g: 0.85, b: 0.88, a: 0.30 });
        frame.fill(&active_rect, fill::Fill::from(active_grad));

        // Borde nítido blanco/plata
        frame.stroke(
            &active_rect,
            Stroke::default().with_width(1.6).with_color(SILVER),
        );

        // Onda iluminada dentro del tramo activo
        let inner_step = 9.0;
        let mut wx = start_x + 7.0;
        while wx < end_x - 7.0 {
            let t = (wx - track.x) / track.width;
            let amp = ((t * 23.0).sin().abs() * 0.6 + (t * 47.0).cos().abs() * 0.4) * 20.0 + 4.0;
            let line = Path::line(
                Point::new(wx, track.y + (track.height - amp) * 0.5),
                Point::new(wx, track.y + (track.height + amp) * 0.5),
            );
            frame.stroke(
                &line,
                Stroke::default().with_width(1.5).with_color(Color {
                    r: 0.98,
                    g: 0.98,
                    b: 0.98,
                    a: 0.45,
                }),
            );
            wx += inner_step;
        }

        // Handles monocromáticos blanco y plata
        let start_dragging = matches!(state, DragMode::Start);
        let end_dragging = matches!(state, DragMode::End);

        for (x, dragging) in [(start_x, start_dragging), (end_x, end_dragging)] {
            let bar_w = if dragging { 8.0 } else { 6.0 };
            let bar = Path::rounded_rectangle(
                Point::new(x - bar_w * 0.5, track.y - 4.0),
                Size::new(bar_w, track.height + 8.0),
                3.0.into(),
            );
            frame.fill(&bar, if dragging { Color::WHITE } else { CTA_BG });
            frame.stroke(
                &bar,
                Stroke::default().with_width(1.0).with_color(Color {
                    r: 0.04,
                    g: 0.04,
                    b: 0.05,
                    a: 0.9,
                }),
            );

            // Línea de agarre interior
            let grip = Path::line(
                Point::new(x, track.y + track.height * 0.30),
                Point::new(x, track.y + track.height * 0.70),
            );
            frame.stroke(
                &grip,
                Stroke::default().with_width(1.4).with_color(CTA_TEXT),
            );
        }

        // Pill superior con duración seleccionada
        let clip_dur = (self.end_secs - self.start_secs).max(0.0);
        let pill_label = format!("Recorte {}", format_timecode_short(clip_dur));
        let pill_w = (pill_label.len() as f32 * 6.8 + 20.0).max(94.0);
        let pill_h = 20.0;
        let mid_x = (start_x + end_x) * 0.5;
        let pill_x =
            (mid_x - pill_w * 0.5).clamp(track.x, (track.x + track.width - pill_w).max(track.x));
        let pill_y = 6.0;

        let pill_path = Path::rounded_rectangle(
            Point::new(pill_x, pill_y),
            Size::new(pill_w, pill_h),
            6.0.into(),
        );
        frame.fill(&pill_path, CTA_BG);
        frame.fill_text(Text {
            content: pill_label,
            position: Point::new(pill_x + pill_w * 0.5, pill_y + pill_h * 0.5 + 0.5),
            color: CTA_TEXT,
            size: 10.5.into(),
            horizontal_alignment: Horizontal::Center,
            vertical_alignment: Vertical::Center,
            ..Text::default()
        });

        // Regla de tiempo inferior
        let major_steps = if track.width > 520.0 { 6usize } else { 4usize };
        let ruler_y = track.y + track.height + 9.0;
        for i in 0..=major_steps {
            let ratio = i as f32 / major_steps as f32;
            let x = track.x + ratio * track.width;
            let tick = Path::line(Point::new(x, ruler_y - 3.0), Point::new(x, ruler_y + 2.0));
            frame.stroke(
                &tick,
                Stroke::default().with_width(1.0).with_color(Color {
                    r: 0.63,
                    g: 0.63,
                    b: 0.67,
                    a: 0.45,
                }),
            );
            let t_secs = self.duration_secs * ratio as f64;
            let h_align = if i == 0 {
                Horizontal::Left
            } else if i == major_steps {
                Horizontal::Right
            } else {
                Horizontal::Center
            };
            let is_near_active = t_secs >= self.start_secs && t_secs <= self.end_secs;
            frame.fill_text(Text {
                content: format_timecode_short(t_secs),
                position: Point::new(x, ruler_y + 10.0),
                color: if is_near_active {
                    TEXT_PRIMARY
                } else {
                    TEXT_MUTED
                },
                size: 10.0.into(),
                horizontal_alignment: h_align,
                vertical_alignment: Vertical::Center,
                ..Text::default()
            });
        }

        if matches!(state, DragMode::Window { .. }) {
            let outline = Path::rounded_rectangle(
                Point::new(start_x, track.y),
                Size::new(active_w, track.height),
                4.0.into(),
            );
            frame.stroke(
                &outline,
                Stroke::default().with_width(1.5).with_color(Color::WHITE),
            );
        }

        vec![frame.into_geometry()]
    }
}
