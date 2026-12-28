// SPDX-License-Identifier: GPL-3.0-or-later
//!
//! Shared synced-lyrics core for Aura's effects renderer.
//!
//! The GNOME Shell component implements the same behaviour in
//! `resources/gnome-wallpaper/lyrics.js`. This module ports the pure parsing,
//! scoring and layout math to Rust and provides a small background worker that
//! polls MPRIS, talks to LRCLIB and uses the same on-disk cache format.

#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const POLL_MS: u64 = 700;
pub const TICK_MS: u64 = 80;
pub const DBUS_TIMEOUT_MS: u64 = 800;
pub const RETRY_MS: u64 = 6000;
pub const MAX_EXTRAPOLATE_MS: f64 = 5000.0;
/// Maximum apparent backward jump accepted as MPRIS sampling jitter instead of a seek.
pub const MAX_POSITION_REWIND_MS: f64 = 500.0;
pub const LAYOUT_MARGIN: i32 = 16;
pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_LRC_LINES: usize = 5000;
pub const MAX_LINE_WORDS: usize = 500;
pub const MAX_LRC_OFFSET_MS: i32 = 60_000;
const LAYOUT_RECHECK_TICKS: u32 = 3;

const MPRIS_PREFIX: &str = "org.mpris.MediaPlayer2.";
const PLAYER_PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";
const MPRIS_IGNORED: &[&str] = &["org.mpris.MediaPlayer2.playerctld"];

const LRCLIB_API: &str = "https://lrclib.net/api";
const LRCLIB_UA: &str = "Aura (GNOME wallpaper lyrics overlay; https://github.com/antwny/aura)";
const CACHE_VERSION: i64 = 1;

pub const WORD_COLOR: [u8; 3] = [255, 247, 236];
pub const UPCOMING_ALPHA: f64 = 0.42;
pub const PREV_ALPHA: f64 = 0.62;
pub const NEXT_ALPHA: f64 = 0.46;

// ---------------------------------------------------------------------------
// Configuration and layout math
// ---------------------------------------------------------------------------

fn default_size() -> f32 {
    1.0
}
fn default_width_pct() -> u32 {
    78
}
fn default_position() -> f32 {
    0.78
}
fn default_position_x() -> f32 {
    0.5
}
fn default_auto_pause() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LyricsConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_auto_pause")]
    pub auto_pause: bool,
    #[serde(default)]
    pub paused: bool,
    #[serde(default = "default_size")]
    pub size: f32,
    #[serde(default = "default_width_pct")]
    pub width_pct: u32,
    #[serde(default = "default_position")]
    pub position: f32,
    #[serde(default = "default_position_x")]
    pub position_x: f32,
    #[serde(default)]
    pub offset_ms: i32,
}

impl Default for LyricsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_pause: true,
            paused: false,
            size: 1.0,
            width_pct: 78,
            position: 0.78,
            position_x: 0.5,
            offset_ms: 0,
        }
    }
}

fn clamp_finite(value: f32, lo: f32, hi: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(lo, hi)
    } else {
        fallback
    }
}

impl LyricsConfig {
    pub fn clamped(mut self) -> Self {
        self.size = clamp_finite(self.size, 0.6, 1.8, 1.0);
        self.width_pct = self.width_pct.clamp(40, 100);
        self.position = clamp_finite(self.position, 0.1, 0.9, 0.78);
        self.position_x = clamp_finite(self.position_x, 0.1, 0.9, 0.5);
        self.offset_ms = self.offset_ms.clamp(-2000, 2000);
        self
    }
}

/// Pixel metrics for a monitor logical size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutMetrics {
    pub cur_px: u32,
    pub side_px: u32,
    pub max_w: u32,
    pub gap: u32,
}

pub fn compute_metrics(
    width: f32,
    height: f32,
    size: f32,
    width_pct: u32,
) -> LayoutMetrics {
    let w = if width.is_finite() { width.max(1.0) } else { 1920.0 };
    let h = if height.is_finite() { height.max(1.0) } else { 1080.0 };
    let s = clamp_finite(size, 0.6, 1.8, 1.0);
    let pct = width_pct.clamp(40, 100);
    let cur_px = ((h * 0.052).clamp(26.0, 96.0) * s).round().max(1.0) as u32;
    let side_px = ((cur_px as f32 * 0.42).max(13.0)).round() as u32;
    let max_w = (w * pct as f32 / 100.0).round().max(1.0) as u32;
    let gap = (side_px as f32 * 0.3).round() as u32;
    LayoutMetrics {
        cur_px,
        side_px,
        max_w,
        gap,
    }
}

pub fn compute_margin_top(block_h: f32, height: f32, position: f32) -> f32 {
    let h = if height.is_finite() { height.max(1.0) } else { 1080.0 };
    let bh = if block_h.is_finite() { block_h.max(0.0) } else { 0.0 };
    let pos = clamp_finite(position, 0.1, 0.9, 0.78);
    let raw = (h * pos - bh / 2.0).round();
    raw.clamp(
        LAYOUT_MARGIN as f32,
        (h - bh - LAYOUT_MARGIN as f32).max(LAYOUT_MARGIN as f32),
    )
}

pub fn compute_margin_start(block_w: f32, width: f32, position_x: f32) -> f32 {
    let w = if width.is_finite() { width.max(1.0) } else { 1920.0 };
    let bw = if block_w.is_finite() {
        block_w
            .max(0.0)
            .min((w - LAYOUT_MARGIN as f32 * 2.0).max(1.0))
    } else {
        0.0
    };
    let pos = clamp_finite(position_x, 0.1, 0.9, 0.5);
    let lo = LAYOUT_MARGIN as f32 + bw / 2.0;
    let hi = w - LAYOUT_MARGIN as f32 - bw / 2.0;
    if lo > hi {
        return ((w - bw) / 2.0).round();
    }
    (w * pos).clamp(lo, hi).round() - (bw / 2.0).round()
}

// ---------------------------------------------------------------------------
// LRC parsing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricLine {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub words: Vec<LyricWord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricsDoc {
    #[serde(default)]
    pub synced: bool,
    pub lines: Vec<LyricLine>,
}

impl LyricsDoc {
    pub fn synced_lines(lines: Vec<LyricLine>) -> Self {
        Self {
            synced: true,
            lines,
        }
    }
}

pub fn stamp_to_ms(text: &str) -> Option<i64> {
    let text = text.trim();
    let (minutes, rest) = text.split_once(':')?;
    if minutes.is_empty() || !minutes.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let min: i64 = minutes.parse().ok()?;
    let (seconds_text, fraction) = match rest.split_once(['.', ':']) {
        Some((sec, frac)) => (sec, Some(frac)),
        None => (rest, None),
    };
    if seconds_text.is_empty()
        || seconds_text.len() > 2
        || !seconds_text.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let sec: i64 = seconds_text.parse().ok()?;
    let ms = match fraction {
        None => 0,
        Some(frac) => {
            if frac.is_empty() || frac.len() > 3 || !frac.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let value: i64 = frac.parse().ok()?;
            match frac.len() {
                1 => value * 100,
                2 => value * 10,
                _ => value,
            }
        }
    };
    Some((min * 60 + sec) * 1000 + ms)
}

fn is_tag_inner(inner: &str) -> bool {
    let mut chars = inner.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '#') {
        return false;
    }
    let mut seen_colon = false;
    for ch in chars {
        if ch == ':' {
            seen_colon = true;
            break;
        }
        if !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-') {
            return false;
        }
    }
    seen_colon
}

fn is_metadata_line(line: &str) -> bool {
    if !line.starts_with('[') || !line.ends_with(']') {
        return false;
    }
    let inner = &line[1..line.len() - 1];
    is_tag_inner(inner)
}

struct WordSegment {
    text: String,
    start: Option<i64>,
}

fn parse_word_tags(text: &str) -> (String, Option<Vec<WordSegment>>) {
    let mut segments: Vec<WordSegment> = Vec::new();
    let mut current = String::new();
    let mut current_start = None;
    let mut has_tag = false;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '<' {
            if let Some(offset) = chars[i + 1..].iter().position(|&c| c == '>') {
                let close = i + 1 + offset;
                if close > i + 1 {
                    let inner: String = chars[i + 1..close].iter().collect();
                    if let Some(stamp) = stamp_to_ms(&inner) {
                        has_tag = true;
                        if !current.trim().is_empty() {
                            segments.push(WordSegment {
                                text: std::mem::take(&mut current),
                                start: current_start,
                            });
                        } else {
                            current.clear();
                        }
                        current_start = Some(stamp);
                        i = close + 1;
                        continue;
                    }
                }
            }
        }
        current.push(ch);
        i += 1;
    }
    if !current.trim().is_empty() {
        segments.push(WordSegment {
            text: current,
            start: current_start,
        });
    }
    if !has_tag {
        return (text.split_whitespace().collect::<Vec<_>>().join(" "), None);
    }
    let joined = segments
        .iter()
        .map(|s| s.text.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (joined, Some(segments))
}

pub fn split_words_proportional(text: &str, start_ms: i64, end_ms: i64) -> Vec<LyricWord> {
    let tokens: Vec<&str> = text.split_whitespace().filter(|s| !s.is_empty()).collect();
    if tokens.is_empty() {
        return Vec::new();
    }
    let span = (end_ms - start_ms).max(1) as f64;
    let weights: Vec<f64> = tokens
        .iter()
        .map(|token| 0.55 + token.encode_utf16().count() as f64)
        .collect();
    let total: f64 = weights.iter().sum();
    let mut words = Vec::with_capacity(tokens.len());
    let mut acc = 0.0;
    for (i, token) in tokens.iter().enumerate() {
        let w_start = if i == 0 {
            start_ms
        } else {
            start_ms + js_round(span * (acc / total))
        };
        acc += weights[i];
        let w_end = start_ms + js_round(span * (acc / total));
        words.push(LyricWord {
            text: (*token).to_string(),
            start: w_start as f64,
            end: w_start.max(w_end.max(w_start + 1)) as f64,
        });
    }
    words
}

fn js_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

fn build_words(
    text: &str,
    segments: Option<&[(String, i64)]>,
    line_start: i64,
    line_end: i64,
) -> Vec<LyricWord> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut words: Vec<LyricWord> = Vec::new();
    if let Some(segments) = segments.filter(|segments| !segments.is_empty()) {
        for (i, (seg_text, relative)) in segments.iter().enumerate() {
            let seg_start = line_start + relative;
            let mut seg_end = if i + 1 < segments.len() {
                line_start + segments[i + 1].1
            } else {
                line_end
            };
            if seg_end <= seg_start {
                let fallback = if line_end - seg_start != 0 {
                    (line_end - seg_start).clamp(150, 600)
                } else {
                    300
                };
                seg_end = seg_start + fallback;
            }
            words.extend(split_words_proportional(seg_text, seg_start, seg_end));
        }
    } else {
        words = split_words_proportional(text, line_start, line_end);
    }
    for i in 0..words.len() {
        let mut start = words[i].start.max(line_start as f64).min(
            (words[i].start)
                .min(line_end as f64)
                .max(line_start as f64),
        );
        if !start.is_finite() {
            start = line_start as f64;
        }
        start = start.clamp(
            line_start as f64,
            (line_end - 1).max(line_start) as f64,
        );
        if i > 0 && start < words[i - 1].start {
            start = words[i - 1].start;
        }
        words[i].start = start;
    }
    for i in 0..words.len() {
        let mut end = if i + 1 < words.len() {
            words[i + 1].start
        } else {
            line_end as f64
        };
        if end <= words[i].start {
            end = words[i].start + 200.0;
        }
        words[i].end = end;
    }
    words
}

pub fn parse_lrc(raw: &str, duration_ms: i64) -> LyricsDoc {
    if raw.trim().is_empty() {
        return LyricsDoc {
            synced: false,
            lines: Vec::new(),
        };
    }
    let mut text = raw.strip_prefix('\u{FEFF}').unwrap_or(raw).to_string();
    text = text.replace("\r\n", "\n").replace('\r', "\n");
    text.retain(|ch| !matches!(ch as u32, 0x00..=0x08 | 0x0B | 0x0C | 0x0E..=0x1F));

    struct Entry {
        start: f64,
        text: String,
        segments: Option<Vec<(String, i64)>>,
    }
    let mut offset = 0i64;
    let mut offset_seen = false;
    let mut entries: Vec<Entry> = Vec::new();

    for raw_line in text.split('\n') {
        let mut line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let header_line = line;
        let mut stamps: Vec<i64> = Vec::new();
        while line.starts_with('[') {
            let Some(close) = line.find(']') else { break };
            let inner = &line[1..close];
            if let Some(stamp) = stamp_to_ms(inner) {
                stamps.push(stamp);
                line = line[close + 1..].trim_start();
                continue;
            }
            if is_tag_inner(inner) {
                line = line[close + 1..].trim_start();
                continue;
            }
            break;
        }
        if stamps.is_empty() {
            if entries.is_empty() && !offset_seen {
                if let Some(value) = parse_offset_header(header_line) {
                    offset_seen = true;
                    offset = value.clamp(-MAX_LRC_OFFSET_MS as i64, MAX_LRC_OFFSET_MS as i64);
                }
            }
            continue;
        }
        let (parsed_text, word_segments) = parse_word_tags(line);
        let segs_rel = word_segments.map(|segs| {
            segs.into_iter()
                .map(|seg| {
                    let rel = seg
                        .start
                        .map(|start| (start - stamps[0]).max(0))
                        .unwrap_or(0);
                    (seg.text, rel)
                })
                .collect::<Vec<_>>()
        });
        for stamp in stamps {
            if entries.len() >= MAX_LRC_LINES {
                break;
            }
            entries.push(Entry {
                start: (stamp - offset).max(0) as f64,
                text: parsed_text.clone(),
                segments: segs_rel.clone(),
            });
        }
    }

    if entries.is_empty() {
        let lines = text
            .split('\n')
            .map(|line| line.trim())
            .filter(|line| !line.is_empty() && !is_metadata_line(line))
            .map(|line| LyricLine {
                start: 0.0,
                end: 0.0,
                text: line.to_string(),
                words: Vec::new(),
            })
            .collect();
        return LyricsDoc {
            synced: false,
            lines,
        };
    }

    entries.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    let mut lines = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let mut end = if i + 1 < entries.len() {
            entries[i + 1].start
        } else {
            0.0
        };
        if end <= entry.start {
            end = entry.start + 300.0;
        }
        if i + 1 == entries.len() {
            end = if duration_ms as f64 > entry.start + 500.0 {
                duration_ms as f64
            } else {
                entry.start + 8000.0
            };
        }
        if entry.text.is_empty() {
            continue;
        }
        let words = build_words(
            &entry.text,
            entry.segments.as_deref(),
            entry.start as i64,
            end as i64,
        );
        let text = if !words.is_empty() {
            words
                .iter()
                .map(|word| word.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            entry.text.clone()
        };
        lines.push(LyricLine {
            start: entry.start,
            end,
            text,
            words,
        });
    }
    LyricsDoc {
        synced: true,
        lines,
    }
}

fn parse_offset_header(line: &str) -> Option<i64> {
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let (key, value) = inner.split_once(':')?;
    if !key.trim().eq_ignore_ascii_case("offset") {
        return None;
    }
    let value = value.trim();
    let cleaned: String = value
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect();
    let digits = cleaned.strip_prefix('+').unwrap_or(&cleaned);
    if digits.is_empty() {
        return Some(0);
    }
    if digits.starts_with('-') {
        if digits.len() == 1 || !digits[1..].bytes().all(|b| b.is_ascii_digit()) {
            return Some(0);
        }
    } else if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Some(0);
    }
    Some(digits.parse().unwrap_or(0))
}

pub fn find_active_line(lines: &[LyricLine], pos_ms: f64) -> isize {
    let mut lo = 0isize;
    let mut hi = lines.len() as isize - 1;
    let mut answer = -1isize;
    while lo <= hi {
        let mid = (lo + hi) / 2;
        if lines[mid as usize].start <= pos_ms {
            answer = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    answer
}

pub fn spoken_word_count(line: &LyricLine, pos_ms: f64) -> usize {
    let mut count = 0;
    for word in &line.words {
        if word.start <= pos_ms {
            count += 1;
        } else {
            break;
        }
    }
    count
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameWord {
    pub text: String,
    pub spoken: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LyricFrame {
    pub key: String,
    pub prev: String,
    pub words: Vec<FrameWord>,
    pub next: String,
}

impl LyricFrame {
    pub fn is_empty(&self) -> bool {
        self.prev.is_empty() && self.words.is_empty() && self.next.is_empty()
    }

    pub fn cur_text(&self) -> String {
        let mut text = String::new();
        for (i, word) in self.words.iter().enumerate() {
            if i > 0 {
                text.push(' ');
            }
            text.push_str(&word.text);
        }
        text
    }
}

pub fn lyric_frame(doc: &LyricsDoc, pos_ms: f64) -> Option<LyricFrame> {
    if !doc.synced || doc.lines.is_empty() {
        return None;
    }
    let lines = &doc.lines;
    let idx = find_active_line(lines, pos_ms);
    if idx < 0 {
        return Some(LyricFrame {
            key: "pre#0".to_string(),
            prev: String::new(),
            words: Vec::new(),
            next: lines[0].text.clone(),
        });
    }
    let idx = idx as usize;
    let current = &lines[idx];
    let spoken = spoken_word_count(current, pos_ms).min(current.words.len());
    let words = current
        .words
        .iter()
        .enumerate()
        .map(|(i, word)| FrameWord {
            text: word.text.clone(),
            spoken: i < spoken,
        })
        .collect::<Vec<_>>();
    Some(LyricFrame {
        key: format!("{idx}#{spoken}"),
        prev: if idx > 0 {
            lines[idx - 1].text.clone()
        } else {
            String::new()
        },
        words,
        next: if idx + 1 < lines.len() {
            lines[idx + 1].text.clone()
        } else {
            String::new()
        },
    })
}

// ---------------------------------------------------------------------------
// LRCLIB candidate scoring
// ---------------------------------------------------------------------------

fn fold_char(ch: char) -> Option<char> {
    let ch = ch.to_lowercase().next().unwrap_or(ch);
    if ('\u{0300}'..='\u{036f}').contains(&ch) {
        return None;
    }
    let base = match ch {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' | 'ħ' => 'h',
        'í' | 'ì' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' | 'ł' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ţ' | 'ť' | 'ŧ' => 't',
        'ú' | 'ù' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        'æ' => {
            // Keep it simple: two characters are represented by "ae" via the
            // word-level map below, so fold to 'a' here.
            'a'
        }
        'œ' => 'o',
        other => other,
    };
    Some(base)
}

/// Accent/case folding equivalent to `String.normalize('NFD')` + combining
/// mark removal for Latin text.
pub fn fold(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch == '\u{2019}' || ch == '\'' || ch == '`' {
            continue;
        }
        if let Some(folded) = fold_char(ch) {
            // Keep non-Latin scripts intact while still lowercasing them.
            if folded.is_ascii() {
                out.push(folded);
            } else {
                for lower in ch.to_lowercase() {
                    out.push(lower);
                }
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn clean_title(title: &str) -> String {
    let mut result = String::with_capacity(title.len());
    let chars: Vec<char> = title.chars().collect();
    let mut i = 0;
    let mut skip_until: Option<usize> = None;
    while i < chars.len() {
        if let Some(until) = skip_until {
            if i < until {
                i += 1;
                continue;
            }
            skip_until = None;
        }
        let ch = chars[i];
        if ch == '(' || ch == '[' {
            let close_char = if ch == '(' { ')' } else { ']' };
            if let Some(rel) = chars[i + 1..].iter().position(|&c| c == close_char || (ch == '(' && c == ']') || (ch == '[' && c == ')')) {
                let close = i + 1 + rel;
                let inner: String = chars[i + 1..close].iter().collect();
                if bracket_has_version_keyword(&inner) {
                    // Remove surrounding spaces before the bracket too.
                    while result.ends_with(' ') {
                        result.pop();
                    }
                    i = close + 1;
                    while i < chars.len() && chars[i].is_whitespace() {
                        i += 1;
                    }
                    continue;
                }
            }
        }
        result.push(ch);
        i += 1;
    }
    let mut collapsed = String::with_capacity(result.len());
    for word in result.split_whitespace() {
        if !collapsed.is_empty() {
            collapsed.push(' ');
        }
        collapsed.push_str(word);
    }
    // Strip trailing " - Live", " - Remastered 2011", etc.
    let lower = collapsed.to_ascii_lowercase();
    if let Some(position) = lower.find(" - ") {
        let suffix = &lower[position + 3..];
        let keywords = [
            "remaster",
            "live",
            "radio edit",
            "single version",
            "album version",
            "mono",
            "stereo",
        ];
        if keywords.iter().any(|keyword| suffix.starts_with(keyword)) {
            collapsed.truncate(position);
        }
    }
    collapsed.trim().to_string()
}

fn bracket_has_version_keyword(inner: &str) -> bool {
    let lower = inner.to_lowercase();
    let words: Vec<&str> = lower
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.iter().any(|word| {
        matches!(
            *word,
            "remaster"
                | "remastered"
                | "live"
                | "version"
                | "edit"
                | "edited"
                | "mono"
                | "stereo"
                | "deluxe"
                | "explicit"
                | "single"
                | "radio"
        )
    })
}

pub fn primary_artist(artist: &str) -> String {
    let lower = artist.to_lowercase();
    let chars: Vec<(usize, char)> = artist.char_indices().collect();
    let lower_chars: Vec<(usize, char)> = lower.char_indices().collect();
    let mut cut: Option<usize> = None;
    for (idx, &(byte_idx, ch)) in chars.iter().enumerate() {
        if matches!(ch, ',' | '&' | ';' | '/') {
            cut = Some(byte_idx);
            break;
        }
        if idx > 0 && chars[idx - 1].1.is_alphabetic() {
            continue;
        }
        let lower_ch = lower_chars.get(idx).map(|(_, c)| *c).unwrap_or(ch);
        if lower_ch.is_alphabetic() {
            // Extract the current word in lowercase.
            let start_byte = byte_idx;
            let mut end_idx = idx;
            while end_idx < chars.len() && chars[end_idx].1.is_alphabetic() {
                end_idx += 1;
            }
            let end_byte = chars
                .get(end_idx)
                .map(|(b, _)| *b)
                .unwrap_or(artist.len());
            let mut word = lower[start_byte..end_byte].to_string();
            if chars.get(end_idx).is_some_and(|(_, c)| *c == '.') {
                word.push('.');
            }
            let normalized = word.trim_end_matches('.');
            if matches!(
                normalized,
                "feat" | "featuring" | "ft" | "with" | "and"
            ) {
                cut = Some(start_byte);
                break;
            }
        }
    }
    let end = cut.unwrap_or(artist.len());
    artist[..end].trim().to_string()
}

fn similarity(a: &str, b: &str) -> f64 {
    let fa = fold(a);
    let fb = fold(b);
    if fa.is_empty() || fb.is_empty() {
        return 0.0;
    }
    if fa == fb {
        return 1.0;
    }
    if fa.replace(' ', "") == fb.replace(' ', "") {
        return 0.95;
    }
    if fa.contains(&fb) || fb.contains(&fa) {
        let min_len = fa.chars().count().min(fb.chars().count()) as f64;
        let max_len = fa.chars().count().max(fb.chars().count()) as f64;
        return 0.75 + 0.2 * min_len / max_len;
    }
    let ta: HashSet<String> = tokens(a).into_iter().collect();
    let tb: HashSet<String> = tokens(b).into_iter().collect();
    let inter = ta.intersection(&tb).count() as f64;
    let union = ta.len() + tb.len() - ta.intersection(&tb).count();
    if union == 0 {
        0.0
    } else {
        0.7 * (inter / union as f64)
    }
}

fn tokens(s: &str) -> Vec<String> {
    fold(s)
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn duration_score(candidate_sec: f64, want_sec: f64) -> f64 {
    if !want_sec.is_finite() || !candidate_sec.is_finite() || want_sec <= 0.0 || candidate_sec <= 0.0
    {
        return 0.5;
    }
    let delta = (candidate_sec - want_sec).abs();
    if delta <= 3.0 {
        1.0
    } else if delta <= 10.0 {
        1.0 - ((delta - 3.0) / 7.0) * 0.5
    } else {
        (0.5 - (delta - 10.0) * 0.03).max(-1.5)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CandidateQuery<'a> {
    pub artist: &'a str,
    pub title: &'a str,
    pub album: &'a str,
    pub duration_sec: f64,
}

pub fn pick_best_candidate<'a>(
    list: &'a [serde_json::Value],
    query: CandidateQuery<'_>,
) -> Option<&'a serde_json::Value> {
    let mut best = None;
    let mut best_score = f64::NEG_INFINITY;
    for candidate in list {
        if !candidate.is_object() {
            continue;
        }
        let Some(synced) = candidate.get("syncedLyrics").and_then(|v| v.as_str()) else {
            continue;
        };
        if synced.trim().is_empty() {
            continue;
        }
        if candidate
            .get("instrumental")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            continue;
        }
        let title_str = candidate
            .get("trackName")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let title_sim = similarity(title_str, query.title);
        if title_sim < 0.4 {
            continue;
        }
        let artist_str = candidate
            .get("artistName")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let artist_sim = if query.artist.is_empty() {
            0.0
        } else {
            similarity(artist_str, query.artist)
        };
        if !query.artist.is_empty() && artist_sim < 0.35 {
            continue;
        }
        let album_str = candidate
            .get("albumName")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let album_sim = if query.album.is_empty() {
            0.0
        } else {
            similarity(album_str, query.album)
        };
        let duration = candidate
            .get("duration")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let score = 2.0 * title_sim
            + 1.5 * artist_sim
            + 0.8 * album_sim
            + 1.5 * duration_score(duration, query.duration_sec);
        if score > best_score {
            best_score = score;
            best = Some(candidate);
        }
    }
    best
}

// ---------------------------------------------------------------------------
// Track identity and cache helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Track {
    pub artist: String,
    pub title: String,
    pub album: String,
    pub duration_sec: f64,
}

pub fn track_key(track: &Track) -> String {
    let duration = if track.duration_sec.is_finite() && track.duration_sec > 0.0 {
        // JS Math.round for positive values.
        (track.duration_sec + 0.5).floor() as i64
    } else {
        0
    };
    format!(
        "{}|{}|{}|{}",
        fold(&track.artist),
        fold(&track.title),
        fold(&track.album),
        duration.max(0)
    )
}

pub fn cache_file_name(key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    let digest = hasher.finalize();
    let mut result = String::with_capacity(digest.len() * 2 + 5);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut result, "{byte:02x}");
    }
    result.push_str(".json");
    result
}

pub fn validate_cached_doc(value: &serde_json::Value) -> Option<LyricsDoc> {
    if value.get("v").and_then(|v| v.as_i64()) != Some(CACHE_VERSION) {
        return None;
    }
    let raw_lines = value.get("lines")?.as_array()?;
    let mut lines: Vec<LyricLine> = Vec::new();
    for line in raw_lines {
        if lines.len() >= MAX_LRC_LINES {
            break;
        }
        let valid_line = (|| {
            let text = line.get("text")?.as_str()?;
            if text.trim().is_empty() {
                return None;
            }
            let start = line.get("start")?.as_f64()?;
            let end = line.get("end")?.as_f64()?;
            if !start.is_finite() || !end.is_finite() || start < 0.0 || end < start {
                return None;
            }
            let raw_words = line.get("words")?.as_array()?;
            if raw_words.is_empty() {
                return None;
            }
            let mut words = Vec::new();
            for word in raw_words {
                if words.len() >= MAX_LINE_WORDS {
                    return None;
                }
                let word_text = word.get("text")?.as_str()?;
                if word_text.trim().is_empty() {
                    return None;
                }
                let w_start = word.get("start")?.as_f64()?;
                let w_end = word.get("end")?.as_f64()?;
                if !w_start.is_finite()
                    || !w_end.is_finite()
                    || w_start < 0.0
                    || w_end < w_start
                {
                    return None;
                }
                words.push(LyricWord {
                    text: word_text.to_string(),
                    start: w_start,
                    end: w_end,
                });
            }
            Some(LyricLine {
                start,
                end,
                text: text.to_string(),
                words,
            })
        })();
        if let Some(line) = valid_line {
            lines.push(line);
        }
    }
    if lines.is_empty() {
        return None;
    }
    lines.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    Some(LyricsDoc::synced_lines(lines))
}

// ---------------------------------------------------------------------------
// MPRIS parsing and player selection
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct MprisState {
    pub player: String,
    pub status: String,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_id: String,
    pub duration_ms: f64,
    pub position_ms: f64,
    pub rate: f64,
}

pub fn parse_mpris_props(player: &str, props: &serde_json::Value) -> Option<MprisState> {
    let object = props.as_object()?;
    let status = object
        .get("PlaybackStatus")
        .and_then(|v| v.as_str())
        .unwrap_or("Stopped")
        .to_string();
    let metadata = object
        .get("Metadata")
        .and_then(|v| v.as_object());
    let title = metadata
        .and_then(|md| md.get("xesam:title"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let artist = match metadata.and_then(|md| md.get("xesam:artist")) {
        Some(serde_json::Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str())
            .map(|item| item.trim())
            .filter(|item| !item.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
        Some(serde_json::Value::String(value)) => value.clone(),
        _ => String::new(),
    }
    .trim()
    .to_string();
    let album = metadata
        .and_then(|md| md.get("xesam:album"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let len_us = number_value(object.get("Metadata").and_then(|m| m.get("mpris:length")));
    let pos_us = number_value(object.get("Position"));
    let rate_raw = number_value(object.get("Rate"));
    let track_id = metadata
        .and_then(|md| md.get("mpris:trackid"))
        .and_then(|v| match v {
            serde_json::Value::String(s) => Some(s.clone()),
            _ => None,
        })
        .or_else(|| {
            metadata
                .and_then(|md| md.get("xesam:url"))
                .and_then(|v| v.as_str())
                .map(ToOwned::to_owned)
        })
        .unwrap_or_default();
    let duration_ms = if len_us.is_finite() && len_us > 0.0 {
        len_us / 1000.0
    } else {
        0.0
    };
    let position_ms = if pos_us.is_finite() && pos_us > 0.0 {
        pos_us / 1000.0
    } else {
        0.0
    };
    let rate = if rate_raw.is_finite() && rate_raw > 0.0 {
        rate_raw
    } else {
        1.0
    };
    Some(MprisState {
        player: player.to_string(),
        playing: status == "Playing",
        status,
        title,
        artist,
        album,
        track_id,
        duration_ms,
        position_ms,
        rate,
    })
}

fn number_value(value: Option<&serde_json::Value>) -> f64 {
    value
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

fn choose_player_index(results: &[MprisState], last_player: Option<&str>) -> Option<usize> {
    if results.is_empty() {
        return None;
    }
    let is_last = |state: &MprisState| last_player.is_some_and(|last| state.player == last);
    if let Some(index) = results
        .iter()
        .position(|r| is_last(r) && r.playing && !r.title.is_empty())
    {
        return Some(index);
    }
    if let Some(index) = results
        .iter()
        .position(|r| r.playing && !r.title.is_empty())
    {
        return Some(index);
    }
    if let Some(index) = results
        .iter()
        .position(|r| is_last(r) && !r.title.is_empty() && r.status != "Stopped")
    {
        return Some(index);
    }
    if let Some(index) = results
        .iter()
        .position(|r| !r.title.is_empty() && r.status != "Stopped")
    {
        return Some(index);
    }
    results
        .iter()
        .position(|r| is_last(r) && !r.title.is_empty())
        .or_else(|| results.iter().position(|r| !r.title.is_empty()))
        .or_else(|| (!results.is_empty()).then_some(0))
}

pub fn choose_player(results: &[MprisState], last_player: Option<&str>) -> Option<MprisState> {
    choose_player_index(results, last_player).map(|index| results[index].clone())
}

// ---------------------------------------------------------------------------
// LRCLIB source
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookupError {
    Network,
    None,
}

fn default_cache_dir() -> Option<PathBuf> {
    let root = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache"))
        })?;
    Some(root.join("aura").join("lyrics"))
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~'
            | b'*' | b'\'' | b'(' | b')' => out.push(byte as char),
            _ => {
                out.push('%');
                out.push_str(&format!("{byte:02X}"));
            }
        }
    }
    out
}

fn encode_params(params: &[(&str, String)]) -> String {
    params
        .iter()
        .filter(|(_, value)| !value.is_empty())
        .map(|(key, value)| format!("{}={}", percent_encode(key), percent_encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

struct GetJsonResult {
    json: Option<serde_json::Value>,
    status: u16,
}

async fn get_json(client: &reqwest::Client, url: &str) -> GetJsonResult {
    let response = match client
        .get(url)
        .header("Accept", "application/json")
        .header("User-Agent", LRCLIB_UA)
        .timeout(Duration::from_secs(10))
        .send()
        .await
    {
        Ok(response) => response,
        Err(_) => {
            return GetJsonResult {
                json: None,
                status: 0,
            }
        }
    };
    let status = response.status().as_u16();
    if status != 200 {
        return GetJsonResult {
            json: None,
            status,
        };
    }
    if response
        .content_length()
        .is_some_and(|length| length as usize > MAX_RESPONSE_BYTES)
    {
        return GetJsonResult {
            json: None,
            status: 0,
        };
    }
    let bytes = match response.bytes().await {
        Ok(bytes) if bytes.len() <= MAX_RESPONSE_BYTES => bytes,
        _ => {
            return GetJsonResult {
                json: None,
                status: 0,
            }
        }
    };
    match serde_json::from_slice::<serde_json::Value>(&bytes) {
        Ok(json) => GetJsonResult {
            json: Some(json),
            status: 200,
        },
        Err(_) => GetJsonResult {
            json: None,
            status: 0,
        },
    }
}

async fn fetch_remote(
    client: &reqwest::Client,
    track: &Track,
) -> (Option<LyricsDoc>, Option<LookupError>) {
    let artist = track.artist.trim().to_string();
    let title = track.title.trim().to_string();
    let album = track.album.trim().to_string();
    let duration_sec = if track.duration_sec.is_finite() && track.duration_sec > 0.0 {
        (track.duration_sec + 0.5).floor() as i64
    } else {
        0
    };
    if title.is_empty() {
        return (None, Some(LookupError::None));
    }
    let p_artist = {
        let primary = primary_artist(&artist);
        if primary.is_empty() {
            artist.clone()
        } else {
            primary
        }
    };
    let c_title = {
        let cleaned = clean_title(&title);
        if cleaned.is_empty() {
            title.clone()
        } else {
            cleaned
        }
    };
    let duration_ms = duration_sec * 1000;
    let finish_search = async {
        let query = encode_params(&[
            ("track_name", c_title.clone()),
            ("artist_name", p_artist.clone()),
        ]);
        let result = get_json(client, &format!("{LRCLIB_API}/search?{query}")).await;
        let Some(serde_json::Value::Array(list)) = result.json else {
            return (None, Some(LookupError::Network));
        };
        let pick = pick_best_candidate(
            &list,
            CandidateQuery {
                artist: &artist,
                title: &title,
                album: &album,
                duration_sec: duration_sec as f64,
            },
        );
        let Some(pick) = pick else {
            return (None, Some(LookupError::None));
        };
        let Some(synced_lyrics) = pick.get("syncedLyrics").and_then(|v| v.as_str()) else {
            return (None, Some(LookupError::None));
        };
        let doc = parse_lrc(synced_lyrics, duration_ms);
        if !doc.synced || doc.lines.is_empty() {
            (None, Some(LookupError::None))
        } else {
            (Some(doc), None)
        }
    };

    let mut tries = 0;
    let mut current_artist = artist.clone();
    let mut current_title = title.clone();
    loop {
        let query = encode_params(&[
            ("artist_name", current_artist.clone()),
            ("track_name", current_title.clone()),
            ("album_name", album.clone()),
            (
                "duration",
                if duration_sec > 0 {
                    duration_sec.to_string()
                } else {
                    String::new()
                },
            ),
        ]);
        let result = get_json(client, &format!("{LRCLIB_API}/get?{query}")).await;
        tries += 1;
        if result.status == 200 {
            if let Some(json) = result.json.as_ref() {
                if json.get("instrumental").and_then(|v| v.as_bool()) == Some(true) {
                    return (None, Some(LookupError::None));
                }
                if let Some(synced) = json.get("syncedLyrics").and_then(|v| v.as_str()) {
                    if !synced.trim().is_empty() {
                        let doc = parse_lrc(synced, duration_ms);
                        if doc.synced && !doc.lines.is_empty() {
                            return (Some(doc), None);
                        }
                    }
                }
            }
        }
        if result.status == 0 || result.status == 429 || result.status >= 500 {
            return (None, Some(LookupError::Network));
        }
        let can_retry_clean = tries == 1
            && result.status == 404
            && (p_artist != artist || c_title != title);
        if can_retry_clean {
            current_artist = p_artist.clone();
            current_title = c_title.clone();
            continue;
        }
        return finish_search.await;
    }
}

fn cache_path(cache_dir: Option<&Path>, key: &str) -> Option<PathBuf> {
    cache_dir.map(|dir| dir.join(cache_file_name(key)))
}

fn load_cache_file(path: &Path) -> Option<LyricsDoc> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() > MAX_RESPONSE_BYTES * 4 {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    validate_cached_doc(&value)
}

fn save_cache_file(cache_dir: &Path, key: &str, doc: &LyricsDoc) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(cache_dir)
        .map_err(|error| error.to_string())?;
    let payload = serde_json::json!({
        "v": CACHE_VERSION,
        "lines": doc.lines,
    });
    let bytes = serde_json::to_vec(&payload).map_err(|error| error.to_string())?;
    let path = cache_dir.join(cache_file_name(key));
    let tmp = cache_dir.join(format!(
        ".{}.{}.tmp",
        cache_file_name(key),
        std::process::id()
    ));
    {
        let mut file = std::fs::File::create(&tmp).map_err(|error| error.to_string())?;
        file.write_all(&bytes).map_err(|error| error.to_string())?;
    }
    std::fs::rename(&tmp, &path).map_err(|error| {
        let _ = std::fs::remove_file(&tmp);
        error.to_string()
    })
}

pub struct LookupResult {
    pub doc: Option<LyricsDoc>,
    pub error: Option<LookupError>,
}

pub async fn lookup_track(
    client: &reqwest::Client,
    cache_dir: Option<&Path>,
    mem: &Arc<Mutex<HashMap<String, Option<LyricsDoc>>>>,
    track: &Track,
) -> LookupResult {
    let key = track_key(track);
    if let Ok(cache) = mem.lock() {
        if let Some(value) = cache.get(&key) {
            return LookupResult {
                doc: value.clone(),
                error: None,
            };
        }
    }
    if let Some(path) = cache_path(cache_dir, &key) {
        if let Some(doc) = load_cache_file(&path) {
            if let Ok(mut cache) = mem.lock() {
                cache.insert(key.clone(), Some(doc.clone()));
            }
            return LookupResult {
                doc: Some(doc),
                error: None,
            };
        }
    }
    let (doc, error) = fetch_remote(client, track).await;
    let good = doc.filter(|doc| doc.synced && !doc.lines.is_empty());
    if let Some(ref good_doc) = good {
        if let Ok(mut cache) = mem.lock() {
            cache.insert(key.clone(), Some(good_doc.clone()));
        }
        if let Some(dir) = cache_dir {
            if let Err(error) = save_cache_file(dir, &key, good_doc) {
                eprintln!("aura-effects: lyrics cache write failed: {error}");
            }
        }
    } else if error == Some(LookupError::None) {
        if let Ok(mut cache) = mem.lock() {
            cache.insert(key, None);
        }
    }
    let error = if good.is_some() { None } else { error };
    LookupResult { doc: good, error }
}

// ---------------------------------------------------------------------------
// Worker
// ---------------------------------------------------------------------------

pub enum WorkerCommand {
    SetPaused(bool),
}

pub struct LyricsWorker {
    pub updates: mpsc::Receiver<Option<LyricFrame>>,
    commands: tokio::sync::mpsc::UnboundedSender<WorkerCommand>,
}

impl LyricsWorker {
    pub fn set_paused(&self, paused: bool) {
        let _ = self.commands.send(WorkerCommand::SetPaused(paused));
    }
}

pub fn spawn_worker(config: LyricsConfig) -> LyricsWorker {
    let (update_tx, updates) = mpsc::channel();
    let (command_tx, command_rx) = tokio::sync::mpsc::unbounded_channel();
    let config = config.clamped();
    let _ = std::thread::Builder::new()
        .name("aura-lyrics".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    eprintln!("aura-effects: lyrics runtime failed: {error}");
                    return;
                }
            };
            runtime.block_on(run_worker(config, update_tx, command_rx));
        });
    LyricsWorker {
        updates,
        commands: command_tx,
    }
}

async fn run_worker(
    config: LyricsConfig,
    update_tx: mpsc::Sender<Option<LyricFrame>>,
    mut command_rx: tokio::sync::mpsc::UnboundedReceiver<WorkerCommand>,
) {
    let client = match reqwest::Client::builder().user_agent(LRCLIB_UA).build() {
        Ok(client) => client,
        Err(error) => {
            eprintln!("aura-effects: lyrics HTTP client failed: {error}");
            return;
        }
    };
    let cache_dir = default_cache_dir();
    let mem: Arc<Mutex<HashMap<String, Option<LyricsDoc>>>> =
        Arc::new(Mutex::new(HashMap::new()));

    struct PollMessage {
        sampled_at: Instant,
        state: Option<MprisState>,
    }

    let mut paused = config.paused;
    let mut state: Option<MprisState> = None;
    let mut anchor: Option<Instant> = None;
    let mut position_floor_ms = 0.0f64;
    let mut doc: Option<LyricsDoc> = None;
    let mut track_key_value = String::new();
    let mut track_identity = String::new();
    let mut retry_used = false;
    let mut retry_at: Option<Instant> = None;
    let mut last_player: Option<String> = None;
    let mut sent_key = String::new();
    let mut generation: u64 = 0;
    let mut lookup_task: Option<tokio::task::JoinHandle<()>> = None;
    let mut poll_in_flight = false;
    let mut next_poll = Instant::now();
    let mut next_tick = Instant::now();

    let (lookup_tx, mut lookup_rx) =
        tokio::sync::mpsc::unbounded_channel::<LookupMessage>();
    let (poll_tx, mut poll_rx) = tokio::sync::mpsc::unbounded_channel::<PollMessage>();

    let send_frame = |frame: Option<LyricFrame>, key: String, sent_key: &mut String| {
        if *sent_key == key {
            return;
        }
        *sent_key = key;
        let _ = update_tx.send(frame);
    };

    loop {
        if paused {
            if let Some(task) = lookup_task.take() {
                task.abort();
            }
            state = None;
            anchor = None;
            position_floor_ms = 0.0;
            doc = None;
            track_key_value.clear();
            track_identity.clear();
            retry_used = false;
            retry_at = None;
            generation += 1;
            send_frame(None, String::new(), &mut sent_key);
            match command_rx.recv().await {
                Some(WorkerCommand::SetPaused(false)) => {
                    paused = false;
                    next_poll = Instant::now();
                    next_tick = Instant::now();
                    last_player = None;
                }
                Some(WorkerCommand::SetPaused(true)) => continue,
                None => return,
            }
            continue;
        }

        // Spawn a non-blocking MPRIS poll when due.
        if !poll_in_flight && Instant::now() >= next_poll {
            poll_in_flight = true;
            next_poll = Instant::now() + Duration::from_millis(POLL_MS);
            let last = last_player.clone();
            let tx = poll_tx.clone();
            tokio::spawn(async move {
                let (sampled_at, state) = match tokio::time::timeout(
                    Duration::from_millis(DBUS_TIMEOUT_MS * 2),
                    poll_mpris(last),
                )
                .await
                {
                    Ok((sampled_at, state)) => (sampled_at, state),
                    Err(_) => (Instant::now(), None),
                };
                let _ = tx.send(PollMessage { sampled_at, state });
            });
        }

        // One deterministic pass of due work before sleeping.
        if Instant::now() >= next_tick {
            next_tick = Instant::now() + Duration::from_millis(TICK_MS);
            match compute_current_frame(
                &state,
                anchor,
                &doc,
                config.offset_ms,
                &mut position_floor_ms,
            ) {
                Some(frame) => {
                    let key = format!("{track_key_value}#{}", frame.key);
                    send_frame(Some(frame), key, &mut sent_key);
                }
                None => send_frame(None, String::new(), &mut sent_key),
            }
        }

        if retry_at.is_some_and(|deadline| Instant::now() >= deadline) {
            retry_at = None;
            if !track_key_value.is_empty() && doc.is_none() {
                if let Some(current) = state.as_ref() {
                    request_lookup(
                        &client,
                        cache_dir.as_deref(),
                        &mem,
                        &track_key_value,
                        state_track(current),
                        generation,
                        &lookup_tx,
                        &mut lookup_task,
                    );
                }
            }
        }

        let now = Instant::now();
        let poll_sleep = if poll_in_flight {
            Duration::from_secs(3600)
        } else {
            next_poll.saturating_duration_since(now)
        };
        let tick_sleep = next_tick.saturating_duration_since(now);
        let retry_sleep = retry_at
            .map(|deadline| deadline.saturating_duration_since(now))
            .unwrap_or(Duration::from_secs(3600));

        tokio::select! {
            command = command_rx.recv() => {
                match command {
                    Some(WorkerCommand::SetPaused(true)) => paused = true,
                    Some(WorkerCommand::SetPaused(false)) => {}
                    None => return,
                }
            }
            message = lookup_rx.recv() => {
                let Some(message) = message else { continue };
                if message.generation != generation || message.key != track_key_value {
                    continue;
                }
                if let Some(found) = message.result.doc {
                    doc = Some(found);
                    retry_at = None;
                    next_tick = Instant::now();
                } else if message.result.error == Some(LookupError::Network) && !retry_used {
                    retry_used = true;
                    retry_at = Some(Instant::now() + Duration::from_millis(RETRY_MS));
                }
            }
            message = poll_rx.recv() => {
                let Some(message) = message else { continue };
                poll_in_flight = false;
                match message.state {
                    Some(state_value) => {
                        let identity = track_key(&Track {
                            artist: state_value.artist.clone(),
                            title: state_value.title.clone(),
                            album: state_value.album.clone(),
                            duration_sec: 0.0,
                        });
                        last_player = Some(state_value.player.clone());
                        let same_track = !track_identity.is_empty()
                            && identity == track_identity
                            && !track_key_value.is_empty();
                        let mut floor = 0.0;
                        if same_track
                            && state_value.playing
                            && state_value.status != "Stopped"
                            && !state_value.title.is_empty()
                        {
                            if let (Some(previous), Some(previous_anchor)) = (state.as_ref(), anchor)
                            {
                                if previous.status != "Stopped" && !previous.title.is_empty() {
                                    let predicted = extrapolated_position_ms(
                                        previous,
                                        Some(previous_anchor),
                                        message.sampled_at,
                                    );
                                    if let Some(value) =
                                        rewind_floor_ms(predicted, state_value.position_ms)
                                    {
                                        floor = if state_value.duration_ms > 0.0 {
                                            value.min(state_value.duration_ms)
                                        } else {
                                            value
                                        };
                                    }
                                }
                            }
                        }
                        position_floor_ms = floor;
                        state = Some(state_value.clone());
                        anchor = Some(message.sampled_at);
                        if state_value.title.is_empty() {
                            position_floor_ms = 0.0;
                            if !track_key_value.is_empty() {
                                track_key_value.clear();
                                track_identity.clear();
                                doc = None;
                                retry_used = false;
                                retry_at = None;
                                generation += 1;
                                if let Some(task) = lookup_task.take() {
                                    task.abort();
                                }
                                send_frame(None, String::new(), &mut sent_key);
                            } else {
                                send_frame(None, String::new(), &mut sent_key);
                            }
                        } else if state_value.status == "Stopped" {
                            position_floor_ms = 0.0;
                            send_frame(None, String::new(), &mut sent_key);
                        } else if identity != track_identity || track_key_value.is_empty() {
                            let key = track_key(&Track {
                                artist: state_value.artist.clone(),
                                title: state_value.title.clone(),
                                album: state_value.album.clone(),
                                duration_sec: if state_value.duration_ms > 0.0 {
                                    state_value.duration_ms / 1000.0
                                } else {
                                    0.0
                                },
                            });
                            position_floor_ms = 0.0;
                            track_identity = identity;
                            track_key_value = key.clone();
                            doc = None;
                            retry_used = false;
                            retry_at = None;
                            generation += 1;
                            if let Some(task) = lookup_task.take() {
                                task.abort();
                            }
                            send_frame(None, String::new(), &mut sent_key);
                            if !key.is_empty() {
                                request_lookup(
                                    &client,
                                    cache_dir.as_deref(),
                                    &mem,
                                    &key,
                                    state_track(&state_value),
                                    generation,
                                    &lookup_tx,
                                    &mut lookup_task,
                                );
                            }
                        }
                    }
                    None => {
                        last_player = None;
                        state = None;
                        anchor = None;
                        position_floor_ms = 0.0;
                        if !track_key_value.is_empty() {
                            track_key_value.clear();
                            track_identity.clear();
                            doc = None;
                            retry_used = false;
                            retry_at = None;
                            generation += 1;
                            if let Some(task) = lookup_task.take() {
                                task.abort();
                            }
                        }
                        send_frame(None, String::new(), &mut sent_key);
                    }
                }
            }
            _ = tokio::time::sleep(poll_sleep), if !poll_in_flight => {
                next_poll = Instant::now();
            }
            _ = tokio::time::sleep(tick_sleep) => {
                next_tick = Instant::now();
            }
            _ = tokio::time::sleep(retry_sleep), if retry_at.is_some() => {
                // The due check above performs the retry on the next iteration.
            }
        }
    }
}

struct LookupMessage {
    generation: u64,
    key: String,
    result: LookupResult,
}

fn state_track(state: &MprisState) -> Track {
    Track {
        artist: state.artist.clone(),
        title: state.title.clone(),
        album: state.album.clone(),
        duration_sec: if state.duration_ms > 0.0 {
            state.duration_ms / 1000.0
        } else {
            0.0
        },
    }
}

fn request_lookup(
    client: &reqwest::Client,
    cache_dir: Option<&Path>,
    mem: &Arc<Mutex<HashMap<String, Option<LyricsDoc>>>>,
    key: &str,
    track: Track,
    generation: u64,
    lookup_tx: &tokio::sync::mpsc::UnboundedSender<LookupMessage>,
    slot: &mut Option<tokio::task::JoinHandle<()>>,
) {
    if let Some(task) = slot.take() {
        task.abort();
    }
    let client = client.clone();
    let cache_dir = cache_dir.map(Path::to_path_buf);
    let mem = mem.clone();
    let key_owned = key.to_string();
    let tx = lookup_tx.clone();
    let handle = tokio::spawn(async move {
        let result = lookup_track(&client, cache_dir.as_deref(), &mem, &track).await;
        let _ = tx.send(LookupMessage {
            generation,
            key: key_owned,
            result,
        });
    });
    *slot = Some(handle);
}

fn extrapolated_position_ms(
    state: &MprisState,
    anchor: Option<Instant>,
    now: Instant,
) -> f64 {
    let mut pos = state.position_ms;
    if state.playing {
        if let Some(anchor) = anchor {
            let elapsed = now.saturating_duration_since(anchor).as_secs_f64() * 1000.0;
            if elapsed > 0.0 {
                pos += elapsed.min(MAX_EXTRAPOLATE_MS) * state.rate.max(1.0);
            }
        }
    }
    if state.duration_ms > 0.0 {
        pos = pos.min(state.duration_ms);
    }
    pos.max(0.0)
}

/// When a fresh sample lands slightly behind our extrapolated clock, keep the
/// clock from moving backwards on screen while it catches up instead of flashing
/// the previous lyric line. Larger backward jumps are real seeks and pass through.
fn rewind_floor_ms(predicted_ms: f64, measured_ms: f64) -> Option<f64> {
    let rewind = predicted_ms - measured_ms;
    (rewind > 0.0 && rewind <= MAX_POSITION_REWIND_MS).then_some(predicted_ms)
}

fn apply_position_floor(raw_ms: f64, floor_ms: &mut f64) -> f64 {
    if *floor_ms > 0.0 {
        if raw_ms >= *floor_ms {
            *floor_ms = 0.0;
        } else {
            return *floor_ms;
        }
    }
    raw_ms
}

fn compute_current_frame(
    state: &Option<MprisState>,
    anchor: Option<Instant>,
    doc: &Option<LyricsDoc>,
    offset_ms: i32,
    position_floor_ms: &mut f64,
) -> Option<LyricFrame> {
    let state = state.as_ref()?;
    let doc = doc.as_ref()?;
    if state.title.is_empty() || state.status == "Stopped" {
        return None;
    }
    let raw = extrapolated_position_ms(state, anchor, Instant::now());
    let pos = apply_position_floor(raw, position_floor_ms);
    let frame = lyric_frame(doc, pos + offset_ms as f64)?;
    if frame.is_empty() {
        None
    } else {
        Some(frame)
    }
}

async fn poll_mpris(last_player: Option<String>) -> (Instant, Option<MprisState>) {
    let timeout = Duration::from_millis(DBUS_TIMEOUT_MS);
    let bus = match tokio::time::timeout(timeout, zbus::Connection::session()).await {
        Ok(Ok(bus)) => bus,
        _ => return (Instant::now(), None),
    };
    let names: Vec<String> = match tokio::time::timeout(timeout, async {
        let proxy = zbus::fdo::DBusProxy::new(&bus).await?;
        let names = proxy.list_names().await?;
        Ok::<_, zbus::Error>(
            names
                .into_iter()
                .map(|name| name.to_string())
                .filter(|name| {
                    name.starts_with(MPRIS_PREFIX) && !MPRIS_IGNORED.contains(&name.as_str())
                })
                .collect(),
        )
    })
    .await
    {
        Ok(Ok(names)) => names,
        _ => return (Instant::now(), None),
    };
    if names.is_empty() {
        return (Instant::now(), None);
    }
    let mut ordered = names;
    if let Some(last) = last_player.as_deref() {
        ordered.sort_by_key(|name| if name == last { 0 } else { 1 });
    }
    let futures = ordered.into_iter().map(|name| {
        let bus = bus.clone();
        async move {
            let query = async {
                let proxy = zbus::Proxy::new(
                    &bus,
                    name.as_str(),
                    PLAYER_PATH,
                    "org.freedesktop.DBus.Properties",
                )
                .await?;
                let response: HashMap<String, zbus::zvariant::OwnedValue> = proxy
                    .call("GetAll", &(PLAYER_IFACE,))
                    .await?;
                let mut map = serde_json::Map::new();
                for (key, value) in response {
                    map.insert(key, zvariant_to_json(&value));
                }
                Ok::<_, zbus::Error>(serde_json::Value::Object(map))
            };
            let value = match tokio::time::timeout(timeout, query).await {
                Ok(Ok(value)) => value,
                _ => return None,
            };
            let sampled_at = Instant::now();
            parse_mpris_props(&name, &value).map(|state| (sampled_at, state))
        }
    });
    let results: Vec<Option<(Instant, MprisState)>> = futures::future::join_all(futures).await;
    let samples: Vec<(Instant, MprisState)> = results.into_iter().flatten().collect();
    let states: Vec<MprisState> = samples.iter().map(|(_, state)| state.clone()).collect();
    match choose_player_index(&states, last_player.as_deref()) {
        Some(index) => (samples[index].0, Some(states[index].clone())),
        None => (Instant::now(), None),
    }
}

fn zvariant_to_json(value: &zbus::zvariant::OwnedValue) -> serde_json::Value {
    use zbus::zvariant::Value;
    let parsed = Value::try_from(value.clone()).ok();
    let value = parsed.as_ref().unwrap_or_else(|| {
        static EMPTY: std::sync::OnceLock<Value<'static>> = std::sync::OnceLock::new();
        EMPTY.get_or_init(|| Value::Bool(false))
    });
    zvariant_value_to_json(value)
}

fn zvariant_value_to_json(value: &zbus::zvariant::Value<'_>) -> serde_json::Value {
    use zbus::zvariant::Value;
    match value {
        Value::U8(v) => serde_json::json!(*v),
        Value::Bool(v) => serde_json::json!(*v),
        Value::I16(v) => serde_json::json!(*v),
        Value::U16(v) => serde_json::json!(*v),
        Value::I32(v) => serde_json::json!(*v),
        Value::U32(v) => serde_json::json!(*v),
        Value::I64(v) => serde_json::json!(*v),
        Value::U64(v) => serde_json::json!(*v),
        Value::F64(v) => serde_json::json!(*v),
        Value::Str(v) => serde_json::json!(v.as_str()),
        Value::Signature(v) => serde_json::json!(v.to_string()),
        Value::ObjectPath(v) => serde_json::json!(v.as_str()),
        Value::Value(inner) => zvariant_value_to_json(inner),
        Value::Array(array) => serde_json::Value::Array(
            array
                .iter()
                .map(zvariant_value_to_json)
                .collect::<Vec<_>>(),
        ),
        Value::Dict(dict) => {
            let mut map = serde_json::Map::new();
            for (key, value) in dict.iter() {
                let key = match key {
                    Value::Str(s) => s.to_string(),
                    other => format!("{other:?}"),
                };
                map.insert(key, zvariant_value_to_json(value));
            }
            serde_json::Value::Object(map)
        }
        Value::Structure(structure) => serde_json::Value::Array(
            structure
                .fields()
                .iter()
                .map(zvariant_value_to_json)
                .collect::<Vec<_>>(),
        ),
        _ => serde_json::Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_parsing_matches_reference_forms() {
        assert_eq!(stamp_to_ms("01:23.45"), Some(83_450));
        assert_eq!(stamp_to_ms("01:23.4"), Some(83_400));
        assert_eq!(stamp_to_ms("01:23.456"), Some(83_456));
        assert_eq!(stamp_to_ms("1:02"), Some(62_000));
        assert_eq!(stamp_to_ms("01:23:45"), Some(83_450));
        assert_eq!(stamp_to_ms("bad"), None);
        assert_eq!(stamp_to_ms("01:123"), None);
        assert_eq!(stamp_to_ms("01:23.1234"), None);
    }

    #[test]
    fn layout_metrics_match_gnome_overlay() {
        let metrics = compute_metrics(1920.0, 1080.0, 1.0, 78);
        assert_eq!(metrics.cur_px, 56);
        assert_eq!(metrics.side_px, 24);
        assert_eq!(metrics.max_w, 1498);
        assert_eq!(metrics.gap, 7);
        assert_eq!(compute_margin_top(200.0, 1080.0, 0.78), 742.0);
        assert_eq!(compute_margin_start(800.0, 1920.0, 0.5), 560.0);
        assert_eq!(compute_margin_top(200.0, 1080.0, 0.0), 16.0);
    }

    #[test]
    fn proportional_word_split_spans_the_line() {
        let words = split_words_proportional("hello beautiful world", 1000, 4000);
        assert_eq!(words.len(), 3);
        assert_eq!(words[0].start, 1000.0);
        assert!(words[0].start < words[1].start);
        assert!(words[1].start < words[2].start);
        assert!(words[2].end > words[2].start && words[2].end <= 4000.0);
        assert!(words[0].end >= words[1].start);
    }

    #[test]
    fn parses_synced_lrc_with_offset_and_word_tags() {
        let raw = "[offset:500]\n[00:01.50]Hello <00:02.00>beautiful <00:02.80>world\n[00:04.00]Next line\n";
        let doc = parse_lrc(raw, 10_000);
        assert!(doc.synced);
        assert_eq!(doc.lines.len(), 2);
        assert_eq!(doc.lines[0].start, 1000.0);
        assert_eq!(doc.lines[0].text, "Hello beautiful world");
        assert_eq!(doc.lines[0].words.len(), 3);
        assert_eq!(doc.lines[1].start, 3500.0);
        assert_eq!(doc.lines[1].end, 10_000.0);
    }

    #[test]
    fn plain_lyrics_are_not_synced_and_metadata_is_filtered() {
        let raw = "[ar:Artist]\n[00:00.00]First\nSecond\n";
        // A single zero timestamp makes the document synced; test plain separately.
        let doc = parse_lrc("First\n[ar:Artist]\nSecond\n", 0);
        assert!(!doc.synced);
        assert_eq!(doc.lines.len(), 2);
        assert!(parse_lrc(raw, 0).synced);
    }

    #[test]
    fn active_line_and_frame_track_spoken_words() {
        let doc = parse_lrc("[00:00.00]one two\n[00:05.00]three\n", 10_000);
        let frame = lyric_frame(&doc, 1000.0).unwrap();
        assert_eq!(frame.key, "0#1");
        assert_eq!(frame.next, "three");
        assert_eq!(frame.words[0].spoken, true);
        assert_eq!(frame.words[1].spoken, false);
        let before = lyric_frame(&doc, -100.0).unwrap();
        assert_eq!(before.key, "pre#0");
        assert!(before.prev.is_empty());
        assert_eq!(before.next, "one two");
    }

    #[test]
    fn title_cleanup_and_primary_artist_helpers() {
        assert_eq!(clean_title("Song (Remastered 2011)"), "Song");
        assert_eq!(clean_title("Song [Live]"), "Song");
        assert_eq!(clean_title("Song - Radio Edit"), "Song");
        assert_eq!(clean_title("Song (Original)"), "Song (Original)");
        assert_eq!(primary_artist("Artist feat. Other"), "Artist");
        assert_eq!(primary_artist("Artist & Other"), "Artist");
        assert_eq!(primary_artist("The Band"), "The Band");
        assert_eq!(primary_artist("A, B"), "A");
    }

    #[test]
    fn accent_folding_and_track_key_ignore_case_and_marks() {
        assert_eq!(fold("  Canción   de Amor "), "cancion de amor");
        let key = track_key(&Track {
            artist: "José".into(),
            title: "Canción".into(),
            album: "Álbum".into(),
            duration_sec: 200.4,
        });
        assert_eq!(key, "jose|cancion|album|200");
        assert_eq!(cache_file_name("test").len(), 69);
    }

    #[test]
    fn candidate_scoring_prefers_matching_title_artist_duration() {
        let list = vec![
            serde_json::json!({"trackName":"Other","artistName":"X","duration":200,"syncedLyrics":"[00:01.00]a"}),
            serde_json::json!({"trackName":"Song","artistName":"Artist","albumName":"Album","duration":202,"syncedLyrics":"[00:01.00]a"}),
            serde_json::json!({"trackName":"Song","artistName":"Artist","instrumental":true,"syncedLyrics":"[00:01.00]a"}),
        ];
        let best = pick_best_candidate(
            &list,
            CandidateQuery {
                artist: "Artist",
                title: "Song",
                album: "Album",
                duration_sec: 201.0,
            },
        )
        .unwrap();
        assert_eq!(best["duration"], 202);
    }

    #[test]
    fn cached_doc_validation_rejects_corrupt_entries() {
        let good = serde_json::json!({
            "v": 1,
            "lines": [{"start": 0, "end": 1000, "text": "Hello", "words": [{"text":"Hello","start":0,"end":1000}]}]
        });
        assert!(validate_cached_doc(&good).is_some());
        let bad_version = serde_json::json!({"v": 2, "lines": []});
        assert!(validate_cached_doc(&bad_version).is_none());
        let bad_line = serde_json::json!({
            "v": 1,
            "lines": [{"start": 100, "end": 50, "text": "x", "words": [{"text":"x","start":0,"end":1}]}]
        });
        assert!(validate_cached_doc(&bad_line).is_none());
    }

    #[test]
    fn mpris_parsing_and_player_choice_follow_reference() {
        let props = serde_json::json!({
            "PlaybackStatus": "Playing",
            "Metadata": {
                "xesam:title": " Song ",
                "xesam:artist": ["Artist", "Guest"],
                "xesam:album": "Album",
                "mpris:length": 200000000i64,
                "mpris:trackid": "/track/1"
            },
            "Position": 15000000i64,
            "Rate": 1.0
        });
        let state = parse_mpris_props("org.mpris.MediaPlayer2.spotify", &props).unwrap();
        assert!(state.playing);
        assert_eq!(state.title, "Song");
        assert_eq!(state.artist, "Artist, Guest");
        assert!((state.duration_ms - 200000.0).abs() < 0.01);
        assert!((state.position_ms - 15000.0).abs() < 0.01);
        let other = MprisState {
            player: "org.mpris.MediaPlayer2.vlc".into(),
            status: "Playing".into(),
            playing: true,
            title: "Other".into(),
            ..state.clone()
        };
        let chosen = choose_player(
            &[state.clone(), other.clone()],
            Some("org.mpris.MediaPlayer2.vlc"),
        )
        .unwrap();
        assert_eq!(chosen.player, "org.mpris.MediaPlayer2.vlc");
    }

    #[test]
    fn cache_file_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let doc = parse_lrc("[00:01.00]Hello world\n", 5000);
        save_cache_file(dir.path(), "key", &doc).unwrap();
        let loaded = load_cache_file(&dir.path().join(cache_file_name("key"))).unwrap();
        assert_eq!(loaded.lines, doc.lines);
    }

    #[test]
    fn position_jitter_holds_clock_without_blocking_seeks() {
        assert_eq!(rewind_floor_ms(1000.0, 950.0), Some(1000.0));
        assert_eq!(rewind_floor_ms(1000.0, 500.0), Some(1000.0));
        assert_eq!(rewind_floor_ms(1000.0, 499.0), None);
        assert_eq!(rewind_floor_ms(1000.0, 1005.0), None);

        let mut floor = 1000.0;
        assert_eq!(apply_position_floor(960.0, &mut floor), 1000.0);
        assert_eq!(floor, 1000.0);
        assert_eq!(apply_position_floor(1000.0, &mut floor), 1000.0);
        assert_eq!(floor, 0.0);
        assert_eq!(apply_position_floor(1040.0, &mut floor), 1040.0);
    }

    #[test]
    fn transient_mpris_rewind_does_not_revert_active_lyric_line() {
        let doc = parse_lrc("[00:00.00]First line\n[00:02.00]Second line\n", 6000);
        let old = MprisState {
            player: "org.mpris.MediaPlayer2.test".into(),
            status: "Playing".into(),
            playing: true,
            title: "Song".into(),
            artist: "Artist".into(),
            album: "Album".into(),
            track_id: "track".into(),
            duration_ms: 6000.0,
            position_ms: 1990.0,
            rate: 1.0,
        };
        let sampled_at = Instant::now();
        let predicted = extrapolated_position_ms(&old, Some(sampled_at), sampled_at + Duration::from_millis(20));
        assert!((predicted - 2010.0).abs() < 0.01);
        let floor = rewind_floor_ms(predicted, 1975.0).expect("jitter should be absorbed");
        let mut floor_state = floor;
        let raw = apply_position_floor(predicted, &mut floor_state);
        let frame = lyric_frame(&doc, raw).unwrap();
        assert_eq!(frame.cur_text(), "Second line");
    }
}
