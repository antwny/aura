use crate::app::Message;
use crate::config::LyricsStyle;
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
const HANDLE_HIT_RADIUS: f32 = 14.0;
const ORANGE: Color = Color::from_rgb(0.94, 0.64, 0.37);

const SAMPLE_PREV: &str = "So give me Novacaine";
const SAMPLE_ACTIVE_SUNG: &str = "Out of";
const SAMPLE_ACTIVE_UPCOMING: &str = " mind";
const SAMPLE_NEXT: &str = "Kiss the demons out";
const SAMPLE_MESSAGES: [&str; 4] = [
    "So give me Novacaine",
    "Out of body",
    "Kiss the demons out",
    "Out of mind",
];

#[derive(Debug, Clone, Copy)]
pub(crate) struct LyricsPreview {
    position_x: f32,
    position: f32,
    width_pct: u32,
    size: f32,
    style: LyricsStyle,
}

impl LyricsPreview {
    pub(crate) fn new(
        position_x: f32,
        position: f32,
        width_pct: u32,
        size: f32,
        style: LyricsStyle,
    ) -> Self {
        Self {
            position_x,
            position,
            width_pct,
            size,
            style,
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
    cx: f32,
    cy: f32,
    messages: bool,
    msg_px: f32,
    bubble_pad_x: f32,
    bubble_gap: f32,
    bubble_widths: [f32; 4],
    bubble_heights: [f32; 4],
    size: f32,
    width_pct: u32,
    left_inset: f32,
    right_inset: f32,
    top_inset: f32,
    bottom_inset: f32,
    message_start: usize,
    classic_prev: bool,
    classic_next: bool,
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

fn clamp_center_x(
    px: f32,
    rect: Rectangle,
    block_w: f32,
    left_inset: f32,
    right_inset: f32,
) -> f32 {
    let half = block_w / 2.0;
    let lo = rect.x + left_inset + half;
    let hi = rect.x + rect.width - right_inset - half;
    if lo <= hi {
        px.clamp(lo, hi)
    } else {
        // The block exactly fills the usable width; pin its left edge inside the
        // left safe inset instead of centring (which would ignore the dock margin).
        rect.x + left_inset + half
    }
}

fn clamp_center_y(
    py: f32,
    rect: Rectangle,
    block_h: f32,
    top_inset: f32,
    bottom_inset: f32,
) -> f32 {
    let half = block_h / 2.0;
    let lo = rect.y + top_inset + half;
    let hi = rect.y + rect.height - bottom_inset - half;
    if lo <= hi {
        py.clamp(lo, hi)
    } else {
        rect.y + top_inset + half
    }
}

fn message_bubble_metrics(
    max_w: f32,
    msg_px: f32,
    pad_x: f32,
    pad_y: f32,
    gap: f32,
    k: f32,
) -> ([f32; 4], [f32; 4], f32) {
    let mut widths = [0.0f32; 4];
    let mut heights = [0.0f32; 4];
    // The renderer wraps inside bubble width minus horizontal padding/chrome.
    let chrome = pad_x * 2.0 + 2.0 * k;
    let avail = (max_w - chrome).max(1.0);
    let mut total = 0.0;
    for (i, text) in SAMPLE_MESSAGES.iter().enumerate() {
        let text_w = estimate_text_width(text, msg_px, true);
        widths[i] = (text_w + chrome).min(max_w).max(1.0);
        let lines = (text_w / avail).ceil().clamp(1.0, 6.0);
        heights[i] = lines * msg_px * 1.35 + pad_y * 2.0;
        total += heights[i];
        if i + 1 < SAMPLE_MESSAGES.len() {
            total += gap;
        }
    }
    (widths, heights, total)
}

fn preview_layout(
    area: Size,
    position_x: f32,
    position: f32,
    width_pct: u32,
    size: f32,
    style: LyricsStyle,
) -> PreviewLayout {
    let rect = preview_rect(area);
    let k = rect.height / 1080.0;
    let panel_px = 32.0 * k;
    let margin_px = (16.0 * k).max(8.0);
    let chrome_pad = SELECTION_PAD + 2.6 + 1.3;
    let top_inset = (40.0 * k).max(32.0 * k + chrome_pad);
    let bottom_inset = margin_px.max(chrome_pad);
    let mut left_inset = (80.0 * rect.width / 1920.0).max(rect.width * 0.0358 + chrome_pad);
    let mut right_inset = margin_px.max(chrome_pad);
    let size = size.clamp(0.3, 1.8);
    // Mirror `computeMetrics()`/`messageStyle()` in lyrics.js for a 1920x1080
    // desktop and scale the result into the miniature canvas.
    let monitor_cur = ((1080.0_f32 * 0.052).clamp(26.0, 96.0) * size).round();
    let monitor_side = (monitor_cur * 0.42).max(13.0).round();
    let cur_px = (monitor_cur * k).max(1.0);
    let side_px = (monitor_side * k).max(1.0);
    let pct = width_pct.clamp(20, 100) as f32;
    let avail_w = rect.width - left_inset - right_inset;
    if avail_w < 8.0 {
        left_inset = margin_px.max(chrome_pad);
        right_inset = margin_px.max(chrome_pad);
    }
    let usable_w = (rect.width - left_inset - right_inset).max(1.0);
    let monitor_max_w = (1920.0 * pct / 100.0)
        .round()
        .min(1920.0 - 80.0 - 16.0);
    let max_w = (monitor_max_w * k).min(usable_w).max(1.0);
    let messages = style == LyricsStyle::Messages;
    let monitor_msg = (monitor_cur * 0.6).round().max(8.0);
    let msg_px = (monitor_msg * k).max(1.0);
    let bubble_pad_x = (monitor_msg * 0.35).round().max(6.0) * k;
    let bubble_pad_y = (monitor_msg * 0.21).round().max(3.0) * k;
    let bubble_gap = (monitor_msg * 0.18).round().max(3.0) * k;
    let avail_h = (rect.height - top_inset - bottom_inset).max(1.0);
    let (mut bubble_widths, mut bubble_heights) = ([0.0f32; 4], [0.0f32; 4]);
    let mut message_start = 0usize;
    let mut classic_prev = true;
    let mut classic_next = true;
    let block_h;
    let block_w;
    if messages {
        let (widths, heights, mut total_h) =
            message_bubble_metrics(max_w, msg_px, bubble_pad_x, bubble_pad_y, bubble_gap, k);
        bubble_widths = widths;
        bubble_heights = heights;
        while message_start < SAMPLE_MESSAGES.len() - 1 && total_h > avail_h {
            total_h -= bubble_heights[message_start] + bubble_gap;
            message_start += 1;
        }
        block_w = max_w;
        block_h = total_h.max(1.0);
    } else {
        let prev_w = estimate_text_width(SAMPLE_PREV, side_px, false).min(max_w);
        let active_w = estimate_text_width(
            &format!("{SAMPLE_ACTIVE_SUNG}{SAMPLE_ACTIVE_UPCOMING}"),
            cur_px,
            true,
        )
        .min(max_w);
        let next_w = estimate_text_width(SAMPLE_NEXT, side_px, false).min(max_w);
        block_w = prev_w.max(active_w).max(next_w).max(1.0);
        let side_h = side_px * 1.35;
        let cur_h = cur_px * 1.35;
        let gap = (monitor_side * 0.3).round() * k;
        let mut total_h = side_h * 2.0 + cur_h + gap * 2.0;
        if total_h > avail_h {
            total_h -= side_h;
            classic_prev = false;
        }
        if total_h > avail_h {
            total_h -= side_h;
            classic_next = false;
        }
        let _ = gap;
        block_h = total_h.max(1.0);
    }
    let pos_x = position_x.clamp(POSITION_MIN, POSITION_MAX);
    let pos_y = position.clamp(POSITION_MIN, POSITION_MAX);
    let cx = clamp_center_x(
        rect.x + rect.width * pos_x,
        rect,
        block_w,
        left_inset,
        right_inset,
    );

    let mut layout = PreviewLayout {
        rect,
        panel_px,
        cur_px,
        side_px,
        max_w,
        block_w,
        block_h,
        cx,
        cy: 0.0,
        messages,
        msg_px,
        bubble_pad_x,
        bubble_gap,
        bubble_widths,
        bubble_heights,
        size,
        width_pct: width_pct.clamp(20, 100),
        left_inset,
        right_inset,
        top_inset,
        bottom_inset,
        message_start,
        classic_prev,
        classic_next,
    };
    layout.cy = clamp_center_y(
        rect.y + rect.height * pos_y,
        rect,
        block_h,
        top_inset,
        bottom_inset,
    );
    layout
}

/// Convert a proposed block centre into stored `(position_x, position)` fractions,
/// clamping to the same safe margins used by the renderer.
fn fractions_from_center(px: f32, py: f32, layout: &PreviewLayout) -> (f32, f32) {
    let cx = clamp_center_x(
        px,
        layout.rect,
        layout.block_w,
        layout.left_inset,
        layout.right_inset,
    );
    let cy = clamp_center_y(
        py,
        layout.rect,
        layout.block_h,
        layout.top_inset,
        layout.bottom_inset,
    );
    let x = ((cx - layout.rect.x) / layout.rect.width).clamp(POSITION_MIN, POSITION_MAX);
    let y = ((cy - layout.rect.y) / layout.rect.height).clamp(POSITION_MIN, POSITION_MAX);
    (x, y)
}

fn selection_corner_points(layout: &PreviewLayout) -> [Point; 4] {
    let x0 = layout.cx - layout.block_w / 2.0 - SELECTION_PAD;
    let x1 = layout.cx + layout.block_w / 2.0 + SELECTION_PAD;
    let y0 = layout.cy - layout.block_h / 2.0 - SELECTION_PAD;
    let y1 = layout.cy + layout.block_h / 2.0 + SELECTION_PAD;
    [
        Point::new(x0, y0),
        Point::new(x1, y0),
        Point::new(x0, y1),
        Point::new(x1, y1),
    ]
}

/// Hit-test the eight resize handles: four corners (0..=3) followed by the
/// left, right, top and bottom edge handles (4..=7).
fn hit_handle(point: Point, layout: &PreviewLayout) -> Option<u8> {
    let x0 = layout.cx - layout.block_w / 2.0 - SELECTION_PAD;
    let x1 = layout.cx + layout.block_w / 2.0 + SELECTION_PAD;
    let y0 = layout.cy - layout.block_h / 2.0 - SELECTION_PAD;
    let y1 = layout.cy + layout.block_h / 2.0 + SELECTION_PAD;
    let corner_radius = HANDLE_HIT_RADIUS;
    let edge_radius = HANDLE_HIT_RADIUS * 0.85;
    let corners = selection_corner_points(layout);
    let handles: [(Point, f32); 8] = [
        (corners[0], corner_radius),
        (corners[1], corner_radius),
        (corners[2], corner_radius),
        (corners[3], corner_radius),
        (Point::new(x0, layout.cy), edge_radius),
        (Point::new(x1, layout.cy), edge_radius),
        (Point::new(layout.cx, y0), edge_radius),
        (Point::new(layout.cx, y1), edge_radius),
    ];
    let mut best: Option<(u8, f32)> = None;
    for (i, (handle, radius)) in handles.iter().enumerate() {
        let dx = point.x - handle.x;
        let dy = point.y - handle.y;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist <= *radius && best.is_none_or(|(_, best_dist)| dist < best_dist) {
            best = Some((i as u8, dist));
        }
    }
    best.map(|(i, _)| i)
}

/// Convert a dragged corner/edge handle position into `(size, width_pct)`
/// relative to the layout captured when the resize started. Corners resize both
/// dimensions; edge handles resize only width (left/right) or height (top/bottom).
fn resize_from_handle(point: Point, base: &PreviewLayout, handle: u8) -> (f32, u32) {
    let corners = handle <= 3;
    let horizontal = corners || handle == 4 || handle == 5;
    let vertical = corners || handle == 6 || handle == 7;
    // Signed distance from the centre in the handle's own outward direction, so
    // dragging past the centre clamps at the minimum instead of growing again.
    let left = matches!(handle, 0 | 2 | 4);
    let right = matches!(handle, 1 | 3 | 5);
    let top = matches!(handle, 0 | 1 | 6);
    let bottom = matches!(handle, 2 | 3 | 7);
    let width_pct = if horizontal {
        let dx = if left {
            (base.cx - point.x).max(0.0)
        } else if right {
            (point.x - base.cx).max(0.0)
        } else {
            0.0
        };
        let desired_w = (2.0 * dx - SELECTION_PAD * 2.0).max(1.0);
        ((desired_w / base.rect.width) * 100.0)
            .round()
            .clamp(20.0, 100.0) as u32
    } else {
        base.width_pct
    };
    let size = if vertical {
        let dy = if top {
            (base.cy - point.y).max(0.0)
        } else if bottom {
            (point.y - base.cy).max(0.0)
        } else {
            0.0
        };
        let desired_h = (2.0 * dy - SELECTION_PAD * 2.0).max(1.0);
        (base.size * desired_h / base.block_h.max(1.0)).clamp(0.3, 1.8)
    } else {
        base.size
    };
    (size, width_pct)
}

fn resize_cursor(handle: Option<u8>) -> mouse::Interaction {
    match handle {
        Some(0 | 1) => mouse::Interaction::ResizingDiagonallyUp,
        Some(2 | 3) => mouse::Interaction::ResizingDiagonallyDown,
        Some(4 | 5) => mouse::Interaction::ResizingHorizontally,
        Some(6 | 7) => mouse::Interaction::ResizingVertically,
        _ => mouse::Interaction::None,
    }
}

#[derive(Default)]
pub struct PreviewState {
    dragging: bool,
    hovered: bool,
    grab_dx: f32,
    grab_dy: f32,
    resizing: bool,
    hovered_handle: Option<u8>,
    resize_handle: Option<u8>,
    resize_base: Option<PreviewLayout>,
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
            self.style,
        );
        let cursor_rect_coords = cursor.position_from(bounds.position());
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let point = cursor_rect_coords?;
                if !layout.rect.contains(point) {
                    return None;
                }
                if let Some(handle) = hit_handle(point, &layout) {
                    state.resizing = true;
                    state.dragging = false;
                    state.hovered = false;
                    state.hovered_handle = Some(handle);
                    state.resize_handle = Some(handle);
                    state.resize_base = Some(layout);
                    return Some(canvas::Action::request_redraw().and_capture());
                }
                state.dragging = true;
                state.resizing = false;
                state.resize_base = None;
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
                if state.dragging || state.resizing =>
            {
                state.dragging = false;
                state.resizing = false;
                state.resize_handle = None;
                state.resize_base = None;
                return Some(canvas::Action::request_redraw().and_capture());
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let point = cursor_rect_coords?;
                if state.resizing {
                    if let (Some(base), Some(handle)) = (state.resize_base, state.resize_handle) {
                        let (size, width_pct) = resize_from_handle(point, &base, handle);
                        return Some(
                            canvas::Action::publish(Message::SetLyricsSizeWidth { size, width_pct })
                                .and_capture(),
                        );
                    }
                } else if state.dragging {
                    let (x, y) = fractions_from_center(
                        point.x + state.grab_dx,
                        point.y + state.grab_dy,
                        &layout,
                    );
                    return Some(
                        canvas::Action::publish(Message::SetLyricsPosition { x, y }).and_capture(),
                    );
                }
                let inside = layout.rect.contains(point);
                let hovered_handle = if inside { hit_handle(point, &layout) } else { None };
                let hovered = inside && hovered_handle.is_none() && layout.block_hit().contains(point);
                if hovered != state.hovered || hovered_handle != state.hovered_handle {
                    state.hovered = hovered;
                    state.hovered_handle = hovered_handle;
                    return Some(canvas::Action::request_redraw());
                }
            }
            canvas::Event::Mouse(mouse::Event::CursorLeft)
                if state.hovered || state.hovered_handle.is_some() =>
            {
                state.hovered = false;
                state.hovered_handle = None;
                return Some(canvas::Action::request_redraw());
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
            self.style,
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

        // Left dock strip (kept inside the left safe inset).
        let dock_w = rect.width * 0.020;
        let dock_gap = dock_w * 0.22;
        let dock_total = 6.0 * dock_w + 5.0 * dock_gap;
        let dock_x = rect.x + rect.width * 0.007;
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
        let side_font = cosmic::font::default();
        let active_font = Font {
            weight: cosmic::iced::font::Weight::Semibold,
            ..cosmic::font::default()
        };
        if layout.messages {
            let left_x = cx - layout.max_w / 2.0;
            let mut y = cy - layout.block_h / 2.0;
            for (i, text) in SAMPLE_MESSAGES.iter().enumerate() {
                if i < layout.message_start {
                    continue;
                }
                let active = i + 1 == SAMPLE_MESSAGES.len();
                let right = i % 2 == 1;
                let width = layout.bubble_widths[i];
                let bubble_h = layout.bubble_heights[i];
                let x = if right {
                    cx + layout.max_w / 2.0 - width
                } else {
                    left_x
                };
                let bubble = canvas::Path::rounded_rectangle(
                    Point::new(x, y),
                    Size::new(width, bubble_h),
                    cosmic::iced::border::Radius::from((bubble_h * 0.42).clamp(3.0, 17.0)),
                );
                let background = if right {
                    Color::from_rgba(0.08, 0.32, 0.70, if active { 0.86 } else { 0.72 })
                } else {
                    Color::from_rgba(0.09, 0.10, 0.13, if active { 0.74 } else { 0.62 })
                };
                frame.fill(&bubble, background);
                frame.stroke(
                    &bubble,
                    canvas::Stroke::default()
                        .with_width(1.0)
                        .with_color(Color::from_rgba(1.0, 1.0, 1.0, 0.20)),
                );
                let text_x = x + layout.bubble_pad_x;
                let text_w = (width - layout.bubble_pad_x * 2.0).max(1.0);
                let text_y = y + bubble_h / 2.0;
                if active {
                    let sung_w = estimate_text_width(SAMPLE_ACTIVE_SUNG, layout.msg_px, true);
                    frame.fill_text(canvas::Text {
                        content: SAMPLE_ACTIVE_SUNG.to_string(),
                        position: Point::new(text_x, text_y),
                        max_width: text_w,
                        color: Color::from_rgba(1.0, 0.969, 0.925, 1.0),
                        size: Pixels(layout.msg_px),
                        font: active_font,
                        align_x: TextAlignment::Left,
                        align_y: cosmic::iced::alignment::Vertical::Center,
                        ..Default::default()
                    });
                    frame.fill_text(canvas::Text {
                        content: SAMPLE_ACTIVE_UPCOMING.to_string(),
                        position: Point::new(text_x + sung_w, text_y),
                        max_width: (text_w - sung_w).max(1.0),
                        color: Color::from_rgba(1.0, 0.969, 0.925, 0.42),
                        size: Pixels(layout.msg_px),
                        font: active_font,
                        align_x: TextAlignment::Left,
                        align_y: cosmic::iced::alignment::Vertical::Center,
                        ..Default::default()
                    });
                } else {
                    frame.fill_text(canvas::Text {
                        content: text.to_string(),
                        position: Point::new(text_x, text_y),
                        max_width: text_w,
                        color: Color::from_rgba(1.0, 0.969, 0.925, 0.92),
                        size: Pixels(layout.msg_px),
                        font: active_font,
                        align_x: TextAlignment::Left,
                        align_y: cosmic::iced::alignment::Vertical::Center,
                        ..Default::default()
                    });
                }
                y += bubble_h + layout.bubble_gap;
            }
        } else {
            let side_h = layout.side_px * 1.35;
            let prev_y = cy - layout.block_h / 2.0 + side_h / 2.0;
            let next_y = cy + layout.block_h / 2.0 - side_h / 2.0;
            let active_total_w = estimate_text_width(
                &format!("{SAMPLE_ACTIVE_SUNG}{SAMPLE_ACTIVE_UPCOMING}"),
                layout.cur_px,
                true,
            )
            .min(layout.max_w);
            let active_start_x = cx - active_total_w / 2.0;
            let sung_w = estimate_text_width(SAMPLE_ACTIVE_SUNG, layout.cur_px, true)
                .min(active_total_w);
            let upcoming_w = (active_total_w - sung_w).max(0.0);

            let mut draw_side = |text: &str, y: f32, alpha: f32| {
                frame.fill_text(canvas::Text {
                    content: text.to_string(),
                    position: Point::new(cx, y),
                    max_width: layout.max_w,
                    color: Color::from_rgba(1.0, 1.0, 1.0, alpha),
                    size: Pixels(layout.side_px),
                    font: side_font,
                    align_x: TextAlignment::Center,
                    align_y: cosmic::iced::alignment::Vertical::Center,
                    ..Default::default()
                });
            };
            if layout.classic_prev {
                draw_side(SAMPLE_PREV, prev_y, 0.62);
            }
            if layout.classic_next {
                draw_side(SAMPLE_NEXT, next_y, 0.46);
            }
            frame.fill_text(canvas::Text {
                content: SAMPLE_ACTIVE_SUNG.to_string(),
                position: Point::new(active_start_x, cy),
                max_width: active_total_w.max(1.0),
                color: Color::WHITE,
                size: Pixels(layout.cur_px),
                font: active_font,
                align_x: TextAlignment::Left,
                align_y: cosmic::iced::alignment::Vertical::Center,
                ..Default::default()
            });
            if upcoming_w > 0.5 {
                frame.fill_text(canvas::Text {
                    content: SAMPLE_ACTIVE_UPCOMING.to_string(),
                    position: Point::new(active_start_x + sung_w, cy),
                    max_width: upcoming_w,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.42),
                    size: Pixels(layout.cur_px),
                    font: active_font,
                    align_x: TextAlignment::Left,
                    align_y: cosmic::iced::alignment::Vertical::Center,
                    ..Default::default()
                });
            }
        }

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
        let hot = state.hovered || state.dragging || state.resizing || state.hovered_handle.is_some();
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
        let x0 = cx - layout.block_w / 2.0 - SELECTION_PAD;
        let x1 = cx + layout.block_w / 2.0 + SELECTION_PAD;
        let y0 = cy - layout.block_h / 2.0 - SELECTION_PAD;
        let y1 = cy + layout.block_h / 2.0 + SELECTION_PAD;
        let handles: [(Point, f32); 8] = [
            (Point::new(x0, y0), 2.6),
            (Point::new(x1, y0), 2.6),
            (Point::new(x0, y1), 2.6),
            (Point::new(x1, y1), 2.6),
            (Point::new(x0, cy), 2.1),
            (Point::new(x1, cy), 2.1),
            (Point::new(cx, y0), 2.1),
            (Point::new(cx, y1), 2.1),
        ];
        for (index, (handle_point, base_radius)) in handles.iter().enumerate() {
            let radius = if state.hovered_handle == Some(index as u8) || state.resize_handle == Some(index as u8) {
                base_radius + 1.3
            } else {
                *base_radius
            };
            frame.fill(
                &canvas::Path::circle(*handle_point, radius),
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
            return if state.resizing {
                resize_cursor(state.resize_handle)
            } else {
                mouse::Interaction::None
            };
        };
        let layout = preview_layout(
            bounds.size(),
            self.position_x,
            self.position,
            self.width_pct,
            self.size,
            self.style,
        );
        if !layout.rect.contains(point) {
            mouse::Interaction::None
        } else if state.resizing {
            resize_cursor(state.resize_handle)
        } else if let Some(handle) = hit_handle(point, &layout) {
            resize_cursor(Some(handle))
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
    style: LyricsStyle,
    compact: bool,
) -> Element<'static, Message> {
    let canvas: canvas::Canvas<LyricsPreview, Message, cosmic::Theme, cosmic::Renderer> =
        canvas::Canvas::new(LyricsPreview::new(position_x, position, width_pct, size, style));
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
        let center = preview_layout(area, 0.5, 0.5, 78, 1.0, LyricsStyle::Classic);
        let top_left = preview_layout(area, 0.1, 0.1, 40, 1.0, LyricsStyle::Classic);
        let bottom_right = preview_layout(area, 0.9, 0.9, 40, 1.0, LyricsStyle::Classic);
        assert!((center.cx - (center.rect.x + center.rect.width / 2.0)).abs() < 0.001);
        assert!(top_left.cx < center.cx && top_left.cy < center.cy);
        assert!(bottom_right.cx > center.cx && bottom_right.cy > center.cy);
        assert!(top_left.cy - top_left.block_h / 2.0 >= top_left.rect.y + top_left.panel_px);
        assert!(bottom_right.cy + bottom_right.block_h / 2.0 <= bottom_right.rect.y + bottom_right.rect.height);
    }

    #[test]
    fn fractions_from_center_roundtrip_and_clamp() {
        let area = Size::new(520.0, 300.0);
        let layout = preview_layout(area, 0.5, 0.5, 60, 1.0, LyricsStyle::Classic);
        let (x, y) = fractions_from_center(layout.cx, layout.cy, &layout);
        assert!((x - 0.5).abs() < 0.01);
        assert!((y - 0.5).abs() < 0.01);
        let (left, top) = fractions_from_center(
            layout.rect.x - 500.0,
            layout.rect.y - 500.0,
            &layout,
        );
        assert!((POSITION_MIN..0.5).contains(&left));
        assert!((POSITION_MIN..0.5).contains(&top));
        let (right, bottom) = fractions_from_center(
            layout.rect.x + layout.rect.width + 500.0,
            layout.rect.y + layout.rect.height + 500.0,
            &layout,
        );
        assert!((0.5..=POSITION_MAX).contains(&right));
        assert!((0.5..=POSITION_MAX).contains(&bottom));
        let lo_x = ((layout.left_inset + layout.block_w / 2.0) / layout.rect.width)
            .max(POSITION_MIN);
        assert!((left - lo_x).abs() < 0.001);
    }

    #[test]
    fn messages_layout_uses_column_width_and_four_bubbles() {
        let area = Size::new(520.0, 300.0);
        let classic = preview_layout(area, 0.5, 0.5, 68, 1.0, LyricsStyle::Classic);
        let messages = preview_layout(area, 0.5, 0.5, 68, 1.0, LyricsStyle::Messages);
        assert!(messages.messages);
        assert!((messages.block_w - messages.max_w).abs() < 0.001);
        assert!(messages.block_h > messages.msg_px * 4.0);
        assert!(messages.bubble_heights.iter().all(|h| *h > 0.0));
        assert!(messages.bubble_widths.iter().all(|w| *w > 0.0 && *w <= messages.max_w));
        assert!(classic.block_w < classic.max_w);
    }

    #[test]
    fn resize_handles_scale_axes_independently_with_clamps() {
        let area = Size::new(520.0, 300.0);
        let base = preview_layout(area, 0.5, 0.5, 60, 1.0, LyricsStyle::Messages);
        // Corner resizes both axes.
        let (big_size, big_width) = resize_from_handle(
            Point::new(base.cx + base.rect.width * 0.45, base.cy + base.block_h * 0.75),
            &base,
            3,
        );
        assert!(big_size > 1.0 && big_size <= 1.8);
        assert!(big_width > 60 && big_width <= 100);
        // Left/right edge resizes width only and keeps size.
        let (edge_size, edge_width) = resize_from_handle(
            Point::new(base.cx + base.rect.width * 0.4, base.cy + base.block_h * 2.0),
            &base,
            5,
        );
        assert!((edge_size - 1.0).abs() < 1e-6);
        assert!(edge_width > 60);
        // Top/bottom edge resizes size only and keeps width.
        let (v_size, v_width) = resize_from_handle(
            Point::new(base.cx + base.rect.width * 2.0, base.cy + base.block_h * 0.75),
            &base,
            7,
        );
        assert!(v_size > 1.0);
        assert_eq!(v_width, 60);
        // Clamps.
        let (capped_size, capped_width) = resize_from_handle(
            Point::new(base.cx + base.rect.width * 2.0, base.cy + base.block_h * 4.0),
            &base,
            3,
        );
        assert!((capped_size - 1.8).abs() < 1e-6);
        assert_eq!(capped_width, 100);
        let (small_size, small_width) = resize_from_handle(
            Point::new(base.cx + base.rect.width * 0.05, base.cy + base.block_h * 0.25),
            &base,
            3,
        );
        assert!((0.3..1.0).contains(&small_size));
        assert_eq!(small_width, 20);
    }

    #[test]
    fn hit_handle_finds_corners_and_edge_midpoints() {
        let area = Size::new(520.0, 300.0);
        let layout = preview_layout(area, 0.5, 0.5, 70, 1.0, LyricsStyle::Classic);
        let corners = selection_corner_points(&layout);
        for (i, corner) in corners.iter().enumerate() {
            assert_eq!(hit_handle(*corner, &layout), Some(i as u8));
        }
        let left = Point::new(layout.cx - layout.block_w / 2.0 - SELECTION_PAD, layout.cy);
        let right = Point::new(layout.cx + layout.block_w / 2.0 + SELECTION_PAD, layout.cy);
        let top = Point::new(layout.cx, layout.cy - layout.block_h / 2.0 - SELECTION_PAD);
        let bottom = Point::new(layout.cx, layout.cy + layout.block_h / 2.0 + SELECTION_PAD);
        assert_eq!(hit_handle(left, &layout), Some(4));
        assert_eq!(hit_handle(right, &layout), Some(5));
        assert_eq!(hit_handle(top, &layout), Some(6));
        assert_eq!(hit_handle(bottom, &layout), Some(7));
        assert_eq!(hit_handle(Point::new(layout.cx, layout.cy), &layout), None);
    }

    #[test]
    fn preview_metrics_track_size_and_width() {
        let area = Size::new(520.0, 300.0);
        let small = preview_layout(area, 0.5, 0.5, 40, 0.6, LyricsStyle::Classic);
        let normal = preview_layout(area, 0.5, 0.5, 78, 1.0, LyricsStyle::Classic);
        let large = preview_layout(area, 0.5, 0.5, 100, 1.8, LyricsStyle::Classic);
        assert!(small.cur_px < normal.cur_px && normal.cur_px < large.cur_px);
        assert!(small.max_w < normal.max_w && normal.max_w < large.max_w);
    }

    #[test]
    fn preview_clamps_block_inside_safe_margins_at_every_edge() {
        for area in [Size::new(520.0, 300.0), Size::new(320.0, 210.0)] {
            for style in [LyricsStyle::Classic, LyricsStyle::Messages] {
                for (pos_x, pos_y) in [(0.1, 0.1), (0.9, 0.1), (0.1, 0.9), (0.9, 0.9)] {
                    let layout = preview_layout(area, pos_x, pos_y, 100, 1.8, style);
                    let left = layout.cx - layout.block_w / 2.0;
                    let right = layout.cx + layout.block_w / 2.0;
                    let top = layout.cy - layout.block_h / 2.0;
                    let bottom = layout.cy + layout.block_h / 2.0;
                    assert!(left >= layout.rect.x + layout.left_inset - 0.01);
                    assert!(right <= layout.rect.x + layout.rect.width - layout.right_inset + 0.01);
                    assert!(top >= layout.rect.y + layout.top_inset - 0.01);
                    assert!(bottom <= layout.rect.y + layout.rect.height - layout.bottom_inset + 0.01);
                    // Selection outline/handles stay inside the miniature screen.
                    let halo = SELECTION_PAD + 2.6 + 1.3;
                    assert!(left - halo >= layout.rect.x - 0.01);
                    assert!(right + halo <= layout.rect.x + layout.rect.width + 0.01);
                }
            }
        }
    }

    #[test]
    fn preview_messages_drop_oldest_bubbles_when_too_tall() {
        let area = Size::new(320.0, 90.0);
        let layout = preview_layout(area, 0.5, 0.5, 20, 1.8, LyricsStyle::Messages);
        let avail_h = layout.rect.height - layout.top_inset - layout.bottom_inset;
        assert!(layout.message_start >= 1);
        assert!(layout.block_h <= avail_h + 0.01);
        assert!(layout.block_h > 0.0);
    }
}
