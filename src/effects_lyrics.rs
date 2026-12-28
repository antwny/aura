//! CPU text rasterizer for the Wayland synced-lyrics overlay.
//!
//! `aura-effects` draws into a wgpu surface that has no text-layer library, so
//! this module shapes and rasterizes the three lyric lines with `cosmic-text`
//! and `SwashCache` into a small straight-alpha RGBA texture. The renderer then
//! composites that texture at the same logical position used by the GNOME
//! overlay.

use cosmic_text::{Attrs, Buffer, Color, Ellipsize, EllipsizeHeightLimit, Family, Metrics, Shaping, SwashCache, Weight, Wrap};

use crate::lyrics::{compute_margin_start, compute_margin_top, compute_metrics, LyricFrame, LyricsConfig};

const WORD_R: u8 = 255;
const WORD_G: u8 = 247;
const WORD_B: u8 = 236;
const PREV_ALPHA: f32 = 0.62;
const NEXT_ALPHA: f32 = 0.46;
const UPCOMING_ALPHA: f32 = 0.42;
const LINE_HEIGHT: f32 = 1.24;
const SHADOW_PAD: f32 = 28.0;

/// A rasterized lyrics block ready to upload as a texture.
pub struct RenderedLyrics {
    /// Position and size in physical pixels relative to the output surface.
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// Straight-alpha sRGB RGBA8 pixels.
    pub pixels: Vec<u8>,
}

struct GlyphOp {
    cache_key: cosmic_text::CacheKey,
    x: i32,
    y: i32,
    color: [u8; 4],
}

struct LabelLayout {
    glyphs: Vec<GlyphOp>,
    width: f32,
    height: f32,
}

pub struct LyricsTextRenderer {
    font_system: cosmic_text::FontSystem,
    swash: SwashCache,
    family: String,
}

impl LyricsTextRenderer {
    pub fn new() -> Self {
        let mut font_system = cosmic_text::FontSystem::new();
        let preferred = ["Cantarell", "Inter", "Outfit", "DejaVu Sans"];
        let family = {
            let db = font_system.db_mut();
            let available: Vec<String> = db
                .faces()
                .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
                .collect();
            preferred
                .iter()
                .find(|name| {
                    available
                        .iter()
                        .any(|candidate| candidate.eq_ignore_ascii_case(name))
                })
                .copied()
                .unwrap_or("DejaVu Sans")
                .to_string()
        };
        Self {
            font_system,
            swash: SwashCache::new(),
            family,
        }
    }

    /// Rasterizes `frame` for a monitor with `logical_size` logical pixels.
    /// Returns `None` when there is nothing visible.
    pub fn render(
        &mut self,
        frame: &LyricFrame,
        logical_size: (u32, u32),
        config: &LyricsConfig,
        scale: u32,
    ) -> Option<RenderedLyrics> {
        if frame.is_empty() {
            return None;
        }
        let scale = scale.max(1);
        let (width, height) = (logical_size.0.max(1), logical_size.1.max(1));
        let metrics = compute_metrics(
            width as f32,
            height as f32,
            config.size,
            config.width_pct,
        );
        let max_w = metrics.max_w.max(1) as f32;
        let gap = metrics.gap as f32;
        let family = self.family.clone();
        let mut labels: Vec<(LabelLayout, bool)> = Vec::new();

        if !frame.prev.is_empty() {
            let label = self.layout_side(&frame.prev, metrics.side_px as f32 * scale as f32, max_w * scale as f32, scale, &family, PREV_ALPHA, Weight::MEDIUM);
            labels.push((label, false));
        }
        if !frame.words.is_empty() {
            let label = self.layout_active(&frame.words, metrics.cur_px as f32 * scale as f32, max_w * scale as f32, scale, &family);
            labels.push((label, true));
        }
        if !frame.next.is_empty() {
            let label = self.layout_side(&frame.next, metrics.side_px as f32 * scale as f32, max_w * scale as f32, scale, &family, NEXT_ALPHA, Weight::MEDIUM);
            labels.push((label, false));
        }
        if labels.is_empty() {
            return None;
        }

        let mut block_w = 0.0f32;
        let mut block_h = 0.0f32;
        for (label, active) in &labels {
            let logical_w = (label.width / scale as f32).round().clamp(1.0, max_w);
            block_w = block_w.max(logical_w);
            let mut logical_h = (label.height / scale as f32).round().max(1.0);
            if *active {
                logical_h += gap * 2.0;
            }
            block_h += logical_h;
        }
        block_w = block_w.clamp(1.0, max_w).round();
        block_h = block_h.max(1.0).round();
        let margin_top = compute_margin_top(block_h, height as f32, config.position);
        let margin_start = compute_margin_start(block_w, width as f32, config.position_x);

        // Include room for the soft text shadow, then clip to the monitor.
        let rect_x = (margin_start - SHADOW_PAD).max(0.0);
        let rect_y = (margin_top - SHADOW_PAD).max(0.0);
        let rect_right = (margin_start + block_w + SHADOW_PAD).min(width as f32);
        let rect_bottom = (margin_top + block_h + SHADOW_PAD).min(height as f32);
        if rect_right <= rect_x || rect_bottom <= rect_y {
            return None;
        }
        let tex_w = ((rect_right - rect_x).ceil() as u32).saturating_mul(scale).max(1);
        let tex_h = ((rect_bottom - rect_y).ceil() as u32).saturating_mul(scale).max(1);
        if tex_w > 16384 || tex_h > 16384 {
            return None;
        }
        let pixel_count = (tex_w as usize).saturating_mul(tex_h as usize);
        let mut text_buf = vec![[0.0f32; 4]; pixel_count];
        let mut shadow_mask = vec![0.0f32; pixel_count];

        let mut cursor_y = margin_top;
        for (label, active) in &labels {
            let pad = if *active { gap } else { 0.0 };
            let label_top = cursor_y + pad;
            let origin_x = margin_start - rect_x;
            let origin_y = label_top - rect_y;
            self.draw_label(
                label,
                origin_x * scale as f32,
                origin_y * scale as f32,
                rect_x,
                rect_y,
                scale,
                tex_w as usize,
                tex_h as usize,
                &mut text_buf,
                &mut shadow_mask,
            );
            cursor_y += (label.height / scale as f32).round().max(1.0) + pad * 2.0;
        }

        let pixels = composite_shadows_and_text(&text_buf, &shadow_mask, tex_w as usize, tex_h as usize, scale as usize);
        Some(RenderedLyrics {
            x: (rect_x * scale as f32).round().max(0.0) as u32,
            y: (rect_y * scale as f32).round().max(0.0) as u32,
            width: tex_w,
            height: tex_h,
            pixels,
        })
    }

    fn family_attrs<'a>(&'a self, family: &'a str, weight: Weight, color: [u8; 4]) -> Attrs<'a> {
        let _ = &self.family;
        Attrs::new()
            .family(Family::Name(family))
            .weight(weight)
            .color(Color::rgba(color[0], color[1], color[2], color[3]))
    }

    fn layout_side(
        &mut self,
        text: &str,
        font_px: f32,
        max_w_px: f32,
        scale: u32,
        family: &str,
        opacity: f32,
        weight: Weight,
    ) -> LabelLayout {
        let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        let color = [WORD_R, WORD_G, WORD_B, alpha];
        let _ = scale;
        let metrics = Metrics::new(font_px.max(1.0), (font_px * LINE_HEIGHT).max(1.0));
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        let attrs = self.family_attrs(family, weight, color);
        buffer.set_wrap(Wrap::None);
        buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        buffer.set_size(Some(max_w_px.max(1.0)), Some(metrics.line_height));
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.font_system, false);
        self.collect_label(&buffer, color)
    }

    fn layout_active(
        &mut self,
        words: &[crate::lyrics::FrameWord],
        font_px: f32,
        max_w_px: f32,
        scale: u32,
        family: &str,
    ) -> LabelLayout {
        let _ = scale;
        let full = [WORD_R, WORD_G, WORD_B, 255];
        let upcoming = [
            WORD_R,
            WORD_G,
            WORD_B,
            (UPCOMING_ALPHA * 255.0).round() as u8,
        ];
        let metrics = Metrics::new(font_px.max(1.0), (font_px * LINE_HEIGHT).max(1.0));
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        let base_attrs = self.family_attrs(family, Weight::BOLD, full);
        buffer.set_wrap(Wrap::WordOrGlyph);
        buffer.set_size(Some(max_w_px.max(1.0)), None);

        let mut spans: Vec<(&str, Attrs<'_>)> = Vec::with_capacity(words.len() * 2);
        for (index, word) in words.iter().enumerate() {
            if index > 0 {
                spans.push((" ", self.family_attrs(family, Weight::BOLD, full)));
            }
            let color = if word.spoken { full } else { upcoming };
            spans.push((word.text.as_str(), self.family_attrs(family, Weight::BOLD, color)));
        }
        buffer.set_rich_text(spans, &base_attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.font_system, false);
        self.collect_label(&buffer, full)
    }

    fn collect_label(&mut self, buffer: &Buffer, base_color: [u8; 4]) -> LabelLayout {
        let mut glyphs = Vec::new();
        let mut width = 0.0f32;
        let mut height = 0.0f32;
        for run in buffer.layout_runs() {
            width = width.max(run.line_w);
            height = height.max(run.line_top + run.line_height);
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, run.line_y), 1.0);
                let color = glyph
                    .color_opt
                    .map(|color| color.as_rgba())
                    .unwrap_or(base_color);
                glyphs.push(GlyphOp {
                    cache_key: physical.cache_key,
                    x: physical.x,
                    y: physical.y,
                    color,
                });
            }
        }
        LabelLayout {
            glyphs,
            width: width.max(1.0),
            height: height.max(1.0),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_label(
        &mut self,
        label: &LabelLayout,
        offset_x: f32,
        offset_y: f32,
        rect_x: f32,
        rect_y: f32,
        scale: u32,
        tex_w: usize,
        tex_h: usize,
        text_buf: &mut [[f32; 4]],
        shadow_mask: &mut [f32],
    ) {
        let _ = (rect_x, rect_y, scale);
        let base_x = offset_x.round() as i32;
        let base_y = offset_y.round() as i32;
        for op in &label.glyphs {
            let image = match self
                .swash
                .get_image(&mut self.font_system, op.cache_key)
            {
                Some(image) => image,
                None => continue,
            };
            let placement = image.placement;
            if placement.width == 0 || placement.height == 0 {
                continue;
            }
            let gx = base_x + op.x + placement.left;
            let gy = base_y + op.y - placement.top;
            let width = placement.width as usize;
            let height = placement.height as usize;
            match image.content {
                cosmic_text::SwashContent::Mask => {
                    for row in 0..height {
                        let py = gy + row as i32;
                        if py < 0 || py >= tex_h as i32 {
                            continue;
                        }
                        for col in 0..width {
                            let px = gx + col as i32;
                            if px < 0 || px >= tex_w as i32 {
                                continue;
                            }
                            let mask = image.data[row * width + col] as f32 / 255.0;
                            if mask <= 0.0 {
                                continue;
                            }
                            let alpha = mask * (op.color[3] as f32 / 255.0);
                            if alpha <= 0.0 {
                                continue;
                            }
                            let idx = py as usize * tex_w + px as usize;
                            // Screen the shadow alpha so overlapping glyph pixels
                            // do not build a darker-than-glyph silhouette.
                            shadow_mask[idx] = 1.0 - (1.0 - shadow_mask[idx]) * (1.0 - alpha);
                            blend_premult(
                                &mut text_buf[idx],
                                op.color[0] as f32 / 255.0,
                                op.color[1] as f32 / 255.0,
                                op.color[2] as f32 / 255.0,
                                alpha,
                            );
                        }
                    }
                }
                cosmic_text::SwashContent::Color => {
                    for row in 0..height {
                        let py = gy + row as i32;
                        if py < 0 || py >= tex_h as i32 {
                            continue;
                        }
                        for col in 0..width {
                            let px = gx + col as i32;
                            if px < 0 || px >= tex_w as i32 {
                                continue;
                            }
                            let base = (row * width + col) * 4;
                            let a = image.data[base + 3] as f32 / 255.0;
                            if a <= 0.0 {
                                continue;
                            }
                            let alpha = a * (op.color[3] as f32 / 255.0);
                            let idx = py as usize * tex_w + px as usize;
                            shadow_mask[idx] = 1.0 - (1.0 - shadow_mask[idx]) * (1.0 - alpha);
                            blend_premult(
                                &mut text_buf[idx],
                                image.data[base] as f32 / 255.0,
                                image.data[base + 1] as f32 / 255.0,
                                image.data[base + 2] as f32 / 255.0,
                                alpha,
                            );
                        }
                    }
                }
                cosmic_text::SwashContent::SubpixelMask => {}
            }
        }
    }
}

fn blend_premult(dst: &mut [f32; 4], r: f32, g: f32, b: f32, alpha: f32) {
    let inv = 1.0 - alpha;
    dst[0] = r * alpha + dst[0] * inv;
    dst[1] = g * alpha + dst[1] * inv;
    dst[2] = b * alpha + dst[2] * inv;
    dst[3] = alpha + dst[3] * inv;
}

fn box_blur(mask: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    if radius == 0 || width == 0 || height == 0 {
        return mask.to_vec();
    }
    let window = (radius * 2 + 1) as f32;
    let mut horizontal = vec![0.0f32; mask.len()];
    for y in 0..height {
        let row = &mask[y * width..(y + 1) * width];
        let mut sum = 0.0f32;
        for value in row.iter().take(radius + 1) {
            sum += *value;
        }
        for x in 0..width {
            horizontal[y * width + x] = sum / window;
            let add = x + radius + 1;
            if add < width {
                sum += row[add];
            }
            if x >= radius {
                sum -= row[x - radius];
            }
        }
    }
    let mut vertical = vec![0.0f32; mask.len()];
    for x in 0..width {
        let mut sum = 0.0f32;
        for y in 0..=radius.min(height - 1) {
            sum += horizontal[y * width + x];
        }
        for y in 0..height {
            vertical[y * width + x] = sum / window;
            let add = y + radius + 1;
            if add < height {
                sum += horizontal[add * width + x];
            }
            if y >= radius {
                sum -= horizontal[(y - radius) * width + x];
            }
        }
    }
    vertical
}

fn composite_shadows_and_text(
    text: &[[f32; 4]],
    shadow: &[f32],
    width: usize,
    height: usize,
    scale: usize,
) -> Vec<u8> {
    let wide_radius = 12 * scale.max(1);
    let small_radius = 2 * scale.max(1);
    let wide = box_blur(shadow, width, height, wide_radius);
    let small = box_blur(shadow, width, height, small_radius);
    let offset_wide = 3 * scale.max(1);
    let offset_small = scale.max(1);
    let mut output = vec![0u8; width * height * 4];
    for y in 0..height {
        for x in 0..width {
            let idx = y * width + x;
            let sample = |mask: &[f32], offset: usize| -> f32 {
                if y < offset {
                    0.0
                } else {
                    mask[(y - offset) * width + x]
                }
            };
            let wide_alpha = sample(&wide, offset_wide) * 0.62;
            let small_alpha = sample(&small, offset_small) * 0.75;
            // Composite the wide shadow, then the tight shadow, under the text.
            let mut rgb = [0.0f32; 3];
            let mut alpha = 0.0f32;
            for shadow_alpha in [wide_alpha, small_alpha] {
                let inv = 1.0 - shadow_alpha;
                for channel in &mut rgb {
                    *channel *= inv;
                }
                alpha = shadow_alpha + alpha * inv;
            }
            let text_px = text[idx];
            let inv = 1.0 - text_px[3];
            let out_r = text_px[0] + rgb[0] * inv;
            let out_g = text_px[1] + rgb[1] * inv;
            let out_b = text_px[2] + rgb[2] * inv;
            let out_a = text_px[3] + alpha * inv;
            let base = idx * 4;
            if out_a > 0.0001 {
                output[base] = ((out_r / out_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                output[base + 1] = ((out_g / out_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                output[base + 2] = ((out_b / out_a).clamp(0.0, 1.0) * 255.0).round() as u8;
                output[base + 3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_blur_spreads_center_and_preserves_zero_edge() {
        let mut mask = vec![0.0f32; 25];
        mask[12] = 1.0;
        let blurred = box_blur(&mask, 5, 5, 1);
        assert!(blurred[12] < 1.0 && blurred[12] > 0.0);
        assert!(blurred[7] > 0.0);
        assert_eq!(blurred[0], 0.0);
    }

    #[test]
    fn renders_nonempty_frame_inside_configured_region() {
        let mut renderer = LyricsTextRenderer::new();
        let frame = LyricFrame {
            key: "0#1".into(),
            prev: String::new(),
            words: vec![
                crate::lyrics::FrameWord { text: "Hello".into(), spoken: true },
                crate::lyrics::FrameWord { text: "world".into(), spoken: false },
            ],
            next: "Next line".into(),
        };
        let config = LyricsConfig { enabled: true, ..LyricsConfig::default() };
        let rendered = renderer
            .render(&frame, (1920, 1080), &config, 1)
            .expect("frame should rasterize");
        assert!(rendered.width > 10 && rendered.height > 10);
        assert!(rendered.x + rendered.width <= 1920);
        assert!(rendered.y + rendered.height <= 1080);
        assert!(rendered.pixels.iter().any(|value| *value != 0));
    }

    #[test]
    fn hidpi_frames_scale_geometry_to_physical_pixels() {
        let mut renderer = LyricsTextRenderer::new();
        let frame = LyricFrame {
            key: "0#1".into(),
            prev: "Previous line".into(),
            words: vec![
                crate::lyrics::FrameWord { text: "Scaled".into(), spoken: true },
                crate::lyrics::FrameWord { text: "lyrics".into(), spoken: false },
            ],
            next: "Next line".into(),
        };
        let config = LyricsConfig { enabled: true, ..LyricsConfig::default() };
        let base = renderer
            .render(&frame, (1920, 1080), &config, 1)
            .expect("scale 1 should rasterize");
        let scaled = renderer
            .render(&frame, (1920, 1080), &config, 2)
            .expect("scale 2 should rasterize");
        assert!(scaled.width > base.width);
        assert!(scaled.height > base.height);
        assert!(scaled.x + scaled.width <= 1920 * 2);
        assert!(scaled.y + scaled.height <= 1080 * 2);
        assert!(scaled.width <= 1920 * 2 && scaled.height <= 1080 * 2);
        assert!(scaled.pixels.iter().any(|value| *value != 0));
    }
}
