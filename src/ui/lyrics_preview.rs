use crate::app::Message;
use cosmic::iced::advanced::text::Alignment as TextAlignment;
use cosmic::iced::widget::canvas;
use cosmic::iced::{
    mouse, Color, Font, Length, Pixels, Point, Rectangle, Size,
};
use cosmic::Element;

const PREVIEW_RADIUS: f32 = 14.0;
const PREVIEW_MARGIN: f32 = 6.0;
const POSITION_MIN: f32 = 0.1;
const POSITION_MAX: f32 = 0.9;
const SELECTION_PAD: f32 = 6.0;
const HIT_PAD: f32 = 14.0;
const ORANGE: Color = Color::from_rgb(0.94, 0.64, 0.37);

const SAMPLE_PREV: &str = "So give me Novacaine";
const SAMPLE_ACTIVE_SUNG: &str = "Out of";
const SAMPLE_ACTIVE_UPCOMING: &str = " mind";
const SAMPLE_NEXT: &str = "Kiss the demons out";

#[derive(Debug, Clone, Copy)]
pub(crate) struct LyricsPreview {
    position_x: f32,
    position: f32,
    width_pct: u32,
    size: f32,
}

impl LyricsPreview {
    pub(crate) fn new(position_x: f32, position: f32, width_pct: u32, size: f32) -> Self {
        Self {
            position_x,
            position,
            width_pct,
            size,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PreviewLayout {
    rect: Rectangle,
    panel_px: f32,
    cur_px: f32,
    side_px: f32,
    max_w: f32,
    block_w: f32,
    block_h: f32,
    margin_px: f32,
    cx: f32,
    cy: f32,
}

impl PreviewLayout {
    fn block_hit(&self) -> Rectangle {
        Rectangle::new(
            Point::new(
                self.cx - self.block_w / 2.0 - HIT_PAD,
                self.cy - self.block_h / 2.0 - HIT_PAD,
            ),
            Size::new(self.block_w + HIT_PAD * 2.0, self.block_h + HIT_PAD * 2.0),
        )
    }
}

/// Largest 16:9 rectangle that fits inside `area`, centered.
fn preview_rect(area: Size) -> Rectangle {
    let max_width = (area.width - PREVIEW_MARGIN * 2.0).max(120.0);
    let max_height = (area.height - PREVIEW_MARGIN * 2.0).max(80.0);
    let width = max_width.min(max_height * 16.0 / 9.0);
    let height = width * 9.0 / 16.0;
    Rectangle::new(
        Point::new((area.width - width) / 2.0, (area.height - height) / 2.0),
        Size::new(width, height),
    )
}

fn estimate_text_width(text: &str, px: f32, semibold: bool) -> f32 {
    let factor = if semibold { 0.55 } else { 0.50 };
    text.chars().count() as f32 * px * factor
}

fn clamp_center_x(px: f32, rect: Rectangle, block_w: f32, margin_px: f32) -> f32 {
    let half = block_w / 2.0;
    let lo = rect.x + margin_px + half;
    let hi = rect.x + rect.width - margin_px - half;
    if lo <= hi {
        px.clamp(lo, hi)
    } else {
        rect.x + rect.width / 2.0
    }
}

fn clamp_center_y(py: f32, layout: &PreviewLayout, block_h: f32) -> f32 {
    let k = layout.rect.height / 1080.0;
    let top_reserved = layout.panel_px + (8.0 * k).max(4.0);
    let half = block_h / 2.0;
    let lo = layout.rect.y + top_reserved + half;
    let hi = layout.rect.y + layout.rect.height - layout.margin_px - half;
    if lo <= hi {
        py.clamp(lo, hi)
    } else {
        layout.rect.y + layout.rect.height / 2.0
    }
}

fn preview_layout(
    area: Size,
    position_x: f32,
    position: f32,
    width_pct: u32,
    size: f32,
) -> PreviewLayout {
    let rect = preview_rect(area);
    let panel_px = rect.height * 0.045;
    let size = size.clamp(0.6, 1.8);
    let cur_px = ((rect.height * 0.056).min(96.0) * size).max(rect.height * 0.042);
    let side_px = (cur_px * 0.42).max(rect.height * 0.025);
    let max_w = (rect.width * (width_pct.clamp(40, 100) as f32) / 100.0 * 0.98)
        .clamp(60.0, rect.width * 0.96);
    let side_w = max_w * 0.86;
    let prev_w = estimate_text_width(SAMPLE_PREV, side_px, false).min(side_w);
    let active_w = estimate_text_width(
        &format!("{SAMPLE_ACTIVE_SUNG}{SAMPLE_ACTIVE_UPCOMING}"),
        cur_px,
        true,
    )
    .min(max_w);
    let next_w = estimate_text_width(SAMPLE_NEXT, side_px, false).min(side_w);
    let block_w = prev_w.max(active_w).max(next_w).max(1.0);
    let side_h = side_px * 1.35;
    let cur_h = cur_px * 1.35;
    let gap = (side_px * 0.3).round();
    let block_h = side_h * 2.0 + cur_h + gap * 2.0;
    let k = rect.height / 1080.0;
    let margin_px = (16.0 * k).max(8.0);
    let pos_x = position_x.clamp(POSITION_MIN, POSITION_MAX);
    let pos_y = position.clamp(POSITION_MIN, POSITION_MAX);
    let cx = clamp_center_x(rect.x + rect.width * pos_x, rect, block_w, margin_px);

    let mut layout = PreviewLayout {
        rect,
        panel_px,
        cur_px,
        side_px,
        max_w,
        block_w,
        block_h,
        margin_px,
        cx,
        cy: 0.0,
    };
    layout.cy = clamp_center_y(rect.y + rect.height * pos_y, &layout, block_h);
    layout
}

/// Convert a proposed block centre into stored `(position_x, position)` fractions,
/// clamping to the same margins used by the renderer.
fn fractions_from_center(px: f32, py: f32, layout: &PreviewLayout) -> (f32, f32) {
    let cx = clamp_center_x(px, layout.rect, layout.block_w, layout.margin_px);
    let cy = clamp_center_y(py, layout, layout.block_h);
    let x = ((cx - layout.rect.x) / layout.rect.width).clamp(POSITION_MIN, POSITION_MAX);
    let y = ((cy - layout.rect.y) / layout.rect.height).clamp(POSITION_MIN, POSITION_MAX);
    (x, y)
}

#[derive(Default)]
pub struct PreviewState {
    dragging: bool,
    hovered: bool,
    grab_dx: f32,
    grab_dy: f32,
}

impl canvas::Program<Message, cosmic::Theme, cosmic::Renderer> for LyricsPreview {
    type State = PreviewState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let layout = preview_layout(
            bounds.size(),
            self.position_x,
            self.position,
            self.width_pct,
            self.size,
        );
        let cursor_rect_coords = cursor.position_from(bounds.position());
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let point = cursor_rect_coords?;
                if !layout.rect.contains(point) {
                    return None;
                }
                state.dragging = true;
                let inside_block = layout.block_hit().contains(point);
                if inside_block {
                    state.grab_dx = layout.cx - point.x;
                    state.grab_dy = layout.cy - point.y;
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                state.grab_dx = 0.0;
                state.grab_dy = 0.0;
                let (x, y) = fractions_from_center(point.x, point.y, &layout);
                return Some(
                    canvas::Action::publish(Message::SetLyricsPosition { x, y }).and_capture(),
                );
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.dragging =>
            {
                state.dragging = false;
                return Some(canvas::Action::request_redraw().and_capture());
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let point = cursor_rect_coords?;
                if state.dragging {
                    let (x, y) = fractions_from_center(
                        point.x + state.grab_dx,
                        point.y + state.grab_dy,
                        &layout,
                    );
                    return Some(
                        canvas::Action::publish(Message::SetLyricsPosition { x, y }).and_capture(),
                    );
                }
                let hovered = layout.block_hit().contains(point);
                if hovered != state.hovered {
                    state.hovered = hovered;
                    return Some(canvas::Action::request_redraw());
                }
            }
            canvas::Event::Mouse(mouse::Event::CursorLeft) => {
                if state.hovered {
                    state.hovered = false;
                    return Some(canvas::Action::request_redraw());
                }
            }
            _ => {}
        }
        None
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &cosmic::Renderer,
        _theme: &cosmic::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry<cosmic::Renderer>> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let layout = preview_layout(
            bounds.size(),
            self.position_x,
            self.position,
            self.width_pct,
            self.size,
        );
        let rect = layout.rect;

        // Clipped miniature wallpaper: deep ink with soft colour glows, a top bar
        // with a clock and a left dock, like Maura's lyrics preview.
        let screen = canvas::Path::rounded_rectangle(
            rect.position(),
            rect.size(),
            cosmic::iced::border::Radius::from(PREVIEW_RADIUS),
        );
        frame.fill(&screen, Color::from_rgb(0.055, 0.07, 0.11));
        for (gx, gy, gr, col) in [
            (0.18, 0.26, 0.17, [0.94, 0.64, 0.37, 0.16]),
            (0.82, 0.70, 0.22, [0.49, 0.36, 1.0, 0.18]),
            (0.52, 0.22, 0.14, [0.90, 0.30, 0.45, 0.08]),
        ] {
            let gx = rect.x + rect.width * gx;
            let gy = rect.y + rect.height * gy;
            let radius = rect.height * gr;
            for i in (1..=6).rev() {
                let t = i as f32 / 6.0;
                frame.fill(
                    &canvas::Path::circle(Point::new(gx, gy), radius * t),
                    Color::from_rgba(col[0], col[1], col[2], col[3] * 0.22 * (1.0 - (i - 1) as f32 / 6.0)),
                );
            }
        }

        // Top bar strip with clock (rounded top corners to match the screen).
        let top_bar = canvas::Path::rounded_rectangle(
            rect.position(),
            Size::new(rect.width, layout.panel_px),
            cosmic::iced::border::Radius {
                top_left: PREVIEW_RADIUS,
                top_right: PREVIEW_RADIUS,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
        );
        frame.fill(&top_bar, Color::from_rgba(0.03, 0.035, 0.055, 0.86));
        let clock_font = Font {
            weight: cosmic::iced::font::Weight::Medium,
            ..cosmic::font::default()
        };
        let clock_px = (layout.panel_px * 0.52).max(8.0);
        frame.fill_text(canvas::Text {
            content: "18:37".to_string(),
            position: Point::new(rect.x + rect.width / 2.0, rect.y + layout.panel_px / 2.0),
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.85),
            size: Pixels(clock_px),
            font: clock_font,
            align_x: TextAlignment::Center,
            align_y: cosmic::iced::alignment::Vertical::Center,
            ..Default::default()
        });

        // Left dock strip.
        let dock_w = rect.width * 0.032;
        let dock_gap = dock_w * 0.35;
        let dock_total = 6.0 * dock_w + 5.0 * dock_gap;
        let dock_x = rect.x + rect.width * 0.012;
        let dock_y = rect.y + (rect.height - dock_total) / 2.0;
        let dock_bg = canvas::Path::rounded_rectangle(
            Point::new(dock_x, dock_y - dock_gap),
            Size::new(dock_w + 2.0 * dock_gap, dock_total + 2.0 * dock_gap),
            cosmic::iced::border::Radius::from(dock_w * 0.45),
        );
        frame.fill(&dock_bg, Color::from_rgba(0.03, 0.035, 0.055, 0.78));
        for i in 0..6 {
            let y = dock_y + i as f32 * (dock_w + dock_gap);
            let tile = canvas::Path::rounded_rectangle(
                Point::new(dock_x + dock_gap, y),
                Size::new(dock_w, dock_w),
                cosmic::iced::border::Radius::from(dock_w * 0.3),
            );
            let alpha = if i == 2 { 0.95 } else { 0.35 };
            frame.fill(&tile, Color::from_rgba(0.93, 0.64, 0.37, alpha));
        }

        // Sample lyrics block.
        let cx = layout.cx;
        let cy = layout.cy;
        let side_h = layout.side_px * 1.35;
        let prev_y = cy - layout.block_h / 2.0 + side_h / 2.0;
        let next_y = cy + layout.block_h / 2.0 - side_h / 2.0;
        let side_font = cosmic::font::default();
        let active_font = Font {
            weight: cosmic::iced::font::Weight::Semibold,
            ..cosmic::font::default()
        };
        let active_total_w = estimate_text_width(
            &format!("{SAMPLE_ACTIVE_SUNG}{SAMPLE_ACTIVE_UPCOMING}"),
            layout.cur_px,
            true,
        )
        .min(layout.max_w);
        let active_start_x = cx - active_total_w / 2.0;
        let sung_w = estimate_text_width(SAMPLE_ACTIVE_SUNG, layout.cur_px, true);

        for (text, y, px, alpha, font, align, x) in [
            (
                SAMPLE_PREV,
                prev_y,
                layout.side_px,
                0.62,
                side_font,
                TextAlignment::Center,
                cx,
            ),
            (
                SAMPLE_NEXT,
                next_y,
                layout.side_px,
                0.46,
                side_font,
                TextAlignment::Center,
                cx,
            ),
        ] {
            frame.fill_text(canvas::Text {
                content: text.to_string(),
                position: Point::new(x, y),
                max_width: layout.max_w,
                color: Color::from_rgba(1.0, 1.0, 1.0, alpha),
                size: Pixels(px),
                font,
                align_x: align,
                align_y: cosmic::iced::alignment::Vertical::Center,
                ..Default::default()
            });
        }
        frame.fill_text(canvas::Text {
            content: SAMPLE_ACTIVE_SUNG.to_string(),
            position: Point::new(active_start_x, cy),
            max_width: layout.max_w,
            color: Color::WHITE,
            size: Pixels(layout.cur_px),
            font: active_font,
            align_x: TextAlignment::Left,
            align_y: cosmic::iced::alignment::Vertical::Center,
            ..Default::default()
        });
        frame.fill_text(canvas::Text {
            content: SAMPLE_ACTIVE_UPCOMING.to_string(),
            position: Point::new(active_start_x + sung_w, cy),
            max_width: layout.max_w,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.42),
            size: Pixels(layout.cur_px),
            font: active_font,
            align_x: TextAlignment::Left,
            align_y: cosmic::iced::alignment::Vertical::Center,
            ..Default::default()
        });

        // Screen border.
        frame.stroke(
            &canvas::Path::rounded_rectangle(
                Point::new(rect.x + 0.5, rect.y + 0.5),
                Size::new((rect.width - 1.0).max(1.0), (rect.height - 1.0).max(1.0)),
                cosmic::iced::border::Radius::from(PREVIEW_RADIUS),
            ),
            canvas::Stroke::default()
                .with_width(1.0)
                .with_color(Color::from_rgba(0.93, 0.94, 0.96, 0.16)),
        );

        // Selection outline and corner handles around the lyrics block.
        let hot = state.hovered || state.dragging;
        let selection = canvas::Path::rounded_rectangle(
            Point::new(
                cx - layout.block_w / 2.0 - SELECTION_PAD,
                cy - layout.block_h / 2.0 - SELECTION_PAD,
            ),
            Size::new(
                layout.block_w + SELECTION_PAD * 2.0,
                layout.block_h + SELECTION_PAD * 2.0,
            ),
            cosmic::iced::border::Radius::from(8.0),
        );
        let dash = [4.0f32, 3.0];
        frame.stroke(
            &selection,
            canvas::Stroke {
                style: canvas::Style::Solid(Color::from_rgba(
                    ORANGE.r,
                    ORANGE.g,
                    ORANGE.b,
                    if hot { 0.95 } else { 0.55 },
                )),
                width: if hot { 1.5 } else { 1.0 },
                line_dash: canvas::LineDash {
                    segments: &dash,
                    offset: 0,
                },
                ..Default::default()
            },
        );
        for (hx, hy) in [
            (
                cx - layout.block_w / 2.0 - SELECTION_PAD,
                cy - layout.block_h / 2.0 - SELECTION_PAD,
            ),
            (
                cx + layout.block_w / 2.0 + SELECTION_PAD,
                cy - layout.block_h / 2.0 - SELECTION_PAD,
            ),
            (
                cx - layout.block_w / 2.0 - SELECTION_PAD,
                cy + layout.block_h / 2.0 + SELECTION_PAD,
            ),
            (
                cx + layout.block_w / 2.0 + SELECTION_PAD,
                cy + layout.block_h / 2.0 + SELECTION_PAD,
            ),
        ] {
            frame.fill(
                &canvas::Path::circle(Point::new(hx, hy), 2.6),
                Color::from_rgba(ORANGE.r, ORANGE.g, ORANGE.b, if hot { 1.0 } else { 0.8 }),
            );
        }

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        let Some(point) = cursor.position_in(bounds) else {
            return mouse::Interaction::None;
        };
        let layout = preview_layout(
            bounds.size(),
            self.position_x,
            self.position,
            self.width_pct,
            self.size,
        );
        if !layout.rect.contains(point) {
            mouse::Interaction::None
        } else if state.dragging {
            mouse::Interaction::Grabbing
        } else if layout.block_hit().contains(point) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::None
        }
    }
}

pub(crate) fn view(
    position_x: f32,
    position: f32,
    width_pct: u32,
    size: f32,
    compact: bool,
) -> Element<'static, Message> {
    let canvas: canvas::Canvas<LyricsPreview, Message, cosmic::Theme, cosmic::Renderer> =
        canvas::Canvas::new(LyricsPreview::new(position_x, position, width_pct, size));
    canvas
        .width(Length::Fill)
        .height(Length::Fixed(if compact { 210.0 } else { 300.0 }))
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_rect_is_centered_16_9_and_fits() {
        let area = Size::new(800.0, 300.0);
        let rect = preview_rect(area);
        assert!((rect.width / rect.height - 16.0 / 9.0).abs() < 0.001);
        assert!(rect.x >= PREVIEW_MARGIN - 0.001);
        assert!(rect.y >= PREVIEW_MARGIN - 0.001);
        assert!(rect.x + rect.width <= area.width - PREVIEW_MARGIN + 0.001);
        assert!(rect.y + rect.height <= area.height - PREVIEW_MARGIN + 0.001);
        assert!((rect.x + rect.width / 2.0 - area.width / 2.0).abs() < 0.001);
        assert!((rect.y + rect.height / 2.0 - area.height / 2.0).abs() < 0.001);
    }

    #[test]
    fn preview_layout_moves_in_both_axes_and_stays_inside() {
        let area = Size::new(520.0, 300.0);
        let center = preview_layout(area, 0.5, 0.5, 78, 1.0);
        let top_left = preview_layout(area, 0.1, 0.1, 40, 1.0);
        let bottom_right = preview_layout(area, 0.9, 0.9, 40, 1.0);
        assert!((center.cx - (center.rect.x + center.rect.width / 2.0)).abs() < 0.001);
        assert!(top_left.cx < center.cx && top_left.cy < center.cy);
        assert!(bottom_right.cx > center.cx && bottom_right.cy > center.cy);
        assert!(top_left.cy - top_left.block_h / 2.0 >= top_left.rect.y + top_left.panel_px);
        assert!(bottom_right.cy + bottom_right.block_h / 2.0 <= bottom_right.rect.y + bottom_right.rect.height);
    }

    #[test]
    fn fractions_from_center_roundtrip_and_clamp() {
        let area = Size::new(520.0, 300.0);
        let layout = preview_layout(area, 0.5, 0.5, 60, 1.0);
        let (x, y) = fractions_from_center(layout.cx, layout.cy, &layout);
        assert!((x - 0.5).abs() < 0.01);
        assert!((y - 0.5).abs() < 0.01);
        let (left, top) = fractions_from_center(
            layout.rect.x - 500.0,
            layout.rect.y - 500.0,
            &layout,
        );
        assert!(left >= POSITION_MIN && left < 0.5);
        assert!(top >= POSITION_MIN && top < 0.5);
        let (right, bottom) = fractions_from_center(
            layout.rect.x + layout.rect.width + 500.0,
            layout.rect.y + layout.rect.height + 500.0,
            &layout,
        );
        assert!(right <= POSITION_MAX && right > 0.5);
        assert!(bottom <= POSITION_MAX && bottom > 0.5);
        let lo_x = ((layout.margin_px + layout.block_w / 2.0) / layout.rect.width)
            .max(POSITION_MIN);
        assert!((left - lo_x).abs() < 0.001);
    }

    #[test]
    fn preview_metrics_track_size_and_width() {
        let area = Size::new(520.0, 300.0);
        let small = preview_layout(area, 0.5, 0.5, 40, 0.6);
        let normal = preview_layout(area, 0.5, 0.5, 78, 1.0);
        let large = preview_layout(area, 0.5, 0.5, 100, 1.8);
        assert!(small.cur_px < normal.cur_px && normal.cur_px < large.cur_px);
        assert!(small.max_w < normal.max_w && normal.max_w < large.max_w);
    }
}
