// SPDX-License-Identifier: GPL-3.0-or-later
//
// Synced-lyrics overlay for the Aura GNOME wallpaper renderer.
//
// One self-contained GJS module (GTK 4, libsoup 3): it polls MPRIS players on the
// session bus, fetches synced lyrics from LRCLIB (with a disk cache), parses LRC and
// draws three labels (previous / active word-by-word / next line) in a non-interactive
// Gtk.Box that the renderer adds to a Gtk.Overlay above the wallpaper picture.
//
// Nothing is ever written to stdout (renderer stdout is a JSON telemetry protocol);
// diagnostics go through console.warn, at most once per category.
//
// Usage:
//   const lyrics = new LyricsOverlay({width: monitorW, height: monitorH});
//   gtkOverlay.add_overlay(lyrics.widget);
//   lyrics.configure({enabled, size, width_pct, position, position_x, offset_ms, style});
//   lyrics.destroy(); // on shutdown

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk?version=4.0';
import Gdk from 'gi://Gdk?version=4.0';
import Pango from 'gi://Pango';
import Soup from 'gi://Soup?version=3.0';

const POLL_MS = 700;
const TICK_MS = 80;
const DBUS_TIMEOUT_MS = 800;
const RETRY_MS = 6000;
const MAX_EXTRAPOLATE_MS = 5000;
const LAYOUT_MARGIN = 16;
const LAYOUT_TOP_MARGIN = 40;
const LAYOUT_LEFT_MARGIN = 80;
const MAX_RESPONSE_BYTES = 2 * 1024 * 1024;
const MAX_LRC_LINES = 1000;
const MAX_LINE_WORDS = 200;
const MAX_LINE_CHARS = 2000;
const MAX_LRC_OFFSET_MS = 60000;
const LAYOUT_RECHECK_TICKS = 3;
export const MAX_MESSAGES = 4;
const MESSAGE_GAP = 6;

const MPRIS_PREFIX = 'org.mpris.MediaPlayer2.';
const PLAYER_PATH = '/org/mpris/MediaPlayer2';
const PLAYER_IFACE = 'org.mpris.MediaPlayer2.Player';
const MPRIS_IGNORED = new Set(['org.mpris.MediaPlayer2.playerctld']);

const LRCLIB_API = 'https://lrclib.net/api';
const LRCLIB_UA = 'Aura (GNOME wallpaper lyrics overlay; https://github.com/antwny/aura)';
const CACHE_VERSION = 1;

const WORD_COLOR = '#fff7ec';
const UPCOMING_ALPHA = 42; // percent, for words not sung yet

// ---------------------------------------------------------------------------
// Configuration and layout math (pure)
// ---------------------------------------------------------------------------

export const DEFAULT_CONFIG = Object.freeze({
    enabled: false,
    size: 1.0,
    width_pct: 78,
    position: 0.78,
    position_x: 0.5,
    offset_ms: 0,
    style: 'classic',
});

function clamp(v, lo, hi) {
    return Math.max(lo, Math.min(hi, v));
}

function numOr(value, fallback) {
    if (typeof value === 'number')
        return Number.isFinite(value) ? value : fallback;
    if (typeof value === 'string' && value.trim() !== '') {
        const n = Number(value);
        return Number.isFinite(n) ? n : fallback;
    }
    return fallback;
}

function boolOr(value, fallback = false) {
    if (typeof value === 'boolean') return value;
    if (typeof value === 'number') return value !== 0;
    if (typeof value === 'string') {
        const s = value.trim().toLowerCase();
        if (s === 'true' || s === '1') return true;
        if (s === 'false' || s === '0' || s === '') return false;
    }
    return fallback;
}

/** Clamp/complete a lyrics config object from GSettings JSON; never throws. */
export function clampConfig(cfg) {
    const c = cfg && typeof cfg === 'object' ? cfg : {};
    return {
        enabled: boolOr(c.enabled, false),
        size: clamp(numOr(c.size, DEFAULT_CONFIG.size), 0.3, 1.8),
        width_pct: Math.round(clamp(numOr(c.width_pct, DEFAULT_CONFIG.width_pct), 20, 100)),
        position: clamp(numOr(c.position, DEFAULT_CONFIG.position), 0.1, 0.9),
        position_x: clamp(numOr(c.position_x, DEFAULT_CONFIG.position_x), 0.1, 0.9),
        offset_ms: Math.round(clamp(numOr(c.offset_ms, DEFAULT_CONFIG.offset_ms), -2000, 2000)),
        style: c.style === 'messages' ? 'messages' : 'classic',
    };
}

/** Font size used by chat-message bubbles, scaled from the active lyric size. */
export function messagePx(curPx) {
    return Math.max(8, Math.round(numOr(curPx, 56) * 0.6));
}

/** Padding/radius/gap for chat-message bubbles at the current font size. */
export function messageStyle(curPx) {
    const px = messagePx(curPx);
    return {
        px,
        padX: Math.max(6, Math.round(px * 0.35)),
        padY: Math.max(3, Math.round(px * 0.21)),
        radius: Math.max(8, Math.round(px * 0.5)),
        tail: Math.max(2, Math.round(px * 0.15)),
        gap: Math.max(3, Math.round(px * 0.18)),
    };
}

/**
 * Pixel metrics for a monitor logical size: `{curPx, sidePx, maxW, gap}`.
 *   curPx  = round(clamp(height * 0.052, 26, 96) * size)
 *   sidePx = round(max(13, curPx * 0.42))
 *   maxW   = min(round(width * width_pct / 100), width - 80 - 16)
 *   gap    = round(sidePx * 0.3)   (padding top/bottom of the active label)
 */
export function computeMetrics({ width, height, size = 1.0, width_pct = 78 } = {}) {
    const w = Math.max(1, numOr(width, 1920));
    const h = Math.max(1, numOr(height, 1080));
    const s = clamp(numOr(size, 1.0), 0.3, 1.8);
    const pct = clamp(numOr(width_pct, 78), 20, 100);
    const curPx = Math.round(clamp(h * 0.052, 26, 96) * s);
    const sidePx = Math.round(Math.max(13, curPx * 0.42));
    const availableW = Math.max(1, w - LAYOUT_LEFT_MARGIN - LAYOUT_MARGIN);
    const maxW = Math.max(1, Math.min(Math.round(w * pct / 100), availableW));
    const gap = Math.round(sidePx * 0.3);
    return { curPx, sidePx, maxW, gap };
}

/**
 * Top margin that puts the vertical centre of a block of height `blockH` at
 * `position * height`, keeping 40 px clear of the top panel and 16 px clear of
 * the bottom edge (the block pins to 40 px if it is taller than the screen).
 */
export function computeMarginTop(blockH, height, position) {
    const h = Math.max(1, numOr(height, 1080));
    const bh = Math.max(0, numOr(blockH, 0));
    const pos = clamp(numOr(position, DEFAULT_CONFIG.position), 0.1, 0.9);
    const top = LAYOUT_TOP_MARGIN;
    return clamp(Math.round(h * pos - bh / 2), top,
        Math.max(top, h - bh - LAYOUT_MARGIN));
}

/**
 * Left margin that puts the horizontal centre of a block of width `blockW` at
 * `positionX * width`, keeping 80 px clear of the left dock and 16 px clear of
 * the right edge (narrow screens fall back to symmetric 16 px margins).
 */
export function computeMarginStart(blockW, width, positionX) {
    const w = Math.max(1, numOr(width, 1920));
    const bw = Math.min(Math.max(0, numOr(blockW, 0)), Math.max(1, w - LAYOUT_MARGIN * 2));
    const pos = clamp(numOr(positionX, DEFAULT_CONFIG.position_x), 0.1, 0.9);
    // Keep a left safe area for the desktop dock when the block fits; wide blocks
    // fall back to symmetric 16 px margins so text is never pushed off-screen.
    let left = LAYOUT_LEFT_MARGIN;
    let right = LAYOUT_MARGIN;
    if (bw > w - left - right) {
        left = LAYOUT_MARGIN;
        right = LAYOUT_MARGIN;
    }
    const lo = left + bw / 2;
    const hi = w - right - bw / 2;
    if (lo > hi) return Math.round((w - bw) / 2);
    return Math.round(clamp(w * pos, lo, hi) - bw / 2);
}

/** Stylesheet for the three lyrics labels at the given metrics. */
export function buildLyricsCss({ curPx, sidePx, gap } = {}) {
    const family = '"Cantarell", "Inter", "Outfit", "DejaVu Sans", sans-serif';
    const shadow = '0 3px 24px rgba(0, 0, 0, 0.62), 0 1px 4px rgba(0, 0, 0, 0.75)';
    const cp = Math.max(1, Math.round(numOr(curPx, 56)));
    const sp = Math.max(1, Math.round(numOr(sidePx, 24)));
    const gp = Math.max(0, Math.round(numOr(gap, 7)));
    const ms = messageStyle(cp);
    return [
        '.aura-lyrics-prev { ' +
            `font-family: ${family}; font-weight: 500; font-size: ${sp}px; ` +
            'color: rgba(255, 247, 236, 0.62); ' +
            `text-shadow: ${shadow}; }`,
        '.aura-lyrics-cur { ' +
            `font-family: ${family}; font-weight: 700; font-size: ${cp}px; ` +
            `color: ${WORD_COLOR}; text-shadow: ${shadow}; ` +
            `padding-top: ${gp}px; padding-bottom: ${gp}px; }`,
        '.aura-lyrics-next { ' +
            `font-family: ${family}; font-weight: 500; font-size: ${sp}px; ` +
            'color: rgba(255, 247, 236, 0.46); ' +
            `text-shadow: ${shadow}; }`,
        '.aura-msg { ' +
            `font-family: ${family}; font-weight: 600; font-size: ${ms.px}px; ` +
            `padding: ${ms.padY}px ${ms.padX}px; border-radius: ${ms.radius}px; ` +
            'border: 1px solid transparent; ' +
            'text-shadow: 0 1px 3px rgba(0, 0, 0, 0.70), 0 0 10px rgba(0, 0, 0, 0.40); }',
        '.aura-msg-left { background-color: rgba(22, 25, 32, 0.62); ' +
            'color: rgba(255, 247, 236, 0.92); border-color: rgba(255, 255, 255, 0.18); ' +
            `border-bottom-left-radius: ${ms.tail}px; }`,
        '.aura-msg-right { background-color: rgba(20, 82, 180, 0.72); ' +
            'color: rgba(255, 247, 236, 0.92); border-color: rgba(255, 255, 255, 0.18); ' +
            `border-bottom-right-radius: ${ms.tail}px; }`,
        '.aura-msg-left.aura-msg-active { background-color: rgba(22, 25, 32, 0.74); ' +
            'color: #fff7ec; border-color: rgba(255, 255, 255, 0.26); }',
        '.aura-msg-right.aura-msg-active { background-color: rgba(20, 82, 180, 0.86); ' +
            'color: #fff7ec; border-color: rgba(255, 255, 255, 0.28); }',
        '.aura-msg-upcoming { background-color: rgba(22, 25, 32, 0.42); }',
    ].join('\n');
}

// ---------------------------------------------------------------------------
// LRC parsing (pure, ported from the Aura GNOME Shell lyrics widget)
// ---------------------------------------------------------------------------

const STAMP_RE = /^(\d+):(\d{1,2})(?:[.:](\d{1,3}))?$/;
const TAG_RE = /^[a-zA-Z#][\w-]*:/;

/** Parse a timestamp such as `01:23.45` into milliseconds (or null). */
export function stampToMs(text) {
    const m = STAMP_RE.exec(String(text).trim());
    if (!m) return null;
    const min = parseInt(m[1], 10);
    const sec = parseInt(m[2], 10);
    let ms = 0;
    if (m[3] !== undefined) {
        const frac = m[3];
        ms = frac.length === 1 ? parseInt(frac, 10) * 100
            : frac.length === 2 ? parseInt(frac, 10) * 10
                : parseInt(frac, 10);
    }
    return (min * 60 + sec) * 1000 + ms;
}

function parseWordTags(text) {
    const segs = [];
    let i = 0;
    let cur = '';
    let curStart = null;
    let hasTag = false;
    while (i < text.length) {
        const ch = text[i];
        if (ch === '<') {
            const close = text.indexOf('>', i + 1);
            if (close > i + 1) {
                const t = stampToMs(text.slice(i + 1, close));
                if (t !== null) {
                    hasTag = true;
                    if (cur.trim()) segs.push({ text: cur, start: curStart });
                    cur = '';
                    curStart = t;
                    i = close + 1;
                    continue;
                }
            }
        }
        cur += ch;
        i++;
    }
    if (cur.trim()) segs.push({ text: cur, start: curStart });
    if (!hasTag) return { text: text.replace(/\s+/g, ' ').trim(), segs: null };
    return {
        text: segs.map(s => s.text.trim()).filter(Boolean).join(' '),
        segs,
    };
}

/** Spread `text` over [startMs, endMs] proportionally to word length. */
export function splitWordsProportional(text, startMs, endMs) {
    const tokens = String(text).split(/\s+/).filter(Boolean);
    if (!tokens.length) return [];
    const span = Math.max(1, endMs - startMs);
    const weights = tokens.map(t => 0.55 + t.length);
    const total = weights.reduce((a, b) => a + b, 0);
    const words = [];
    let acc = 0;
    for (let i = 0; i < tokens.length; i++) {
        const wStart = i === 0 ? startMs : startMs + Math.round(span * (acc / total));
        acc += weights[i];
        const wEnd = startMs + Math.round(span * (acc / total));
        words.push({ text: tokens[i], start: wStart, end: Math.max(wStart + 1, wEnd) });
    }
    return words;
}

function buildWords(text, segsRel, lineStart, lineEnd) {
    if (!text) return [];
    let words = [];
    if (segsRel && segsRel.length) {
        for (let s = 0; s < segsRel.length; s++) {
            const segStart = lineStart + (segsRel[s].rel || 0);
            let segEnd;
            if (s + 1 < segsRel.length) {
                segEnd = lineStart + (segsRel[s + 1].rel || 0);
            } else {
                segEnd = lineEnd;
            }
            if (segEnd <= segStart)
                segEnd = segStart + Math.max(150, Math.min(600, (lineEnd - segStart) || 300));
            words.push(...splitWordsProportional(segsRel[s].text, segStart, segEnd));
        }
    } else {
        words = splitWordsProportional(text, lineStart, lineEnd);
    }
    if (words.length > MAX_LINE_WORDS) words.length = MAX_LINE_WORDS;
    const n = words.length;
    for (let i = 0; i < n; i++) {
        let st = Math.max(lineStart, Math.min(words[i].start, Math.max(lineStart, lineEnd - 1)));
        if (i > 0 && st < words[i - 1].start) st = words[i - 1].start;
        words[i].start = st;
    }
    for (let i = 0; i < n; i++) {
        let en = i + 1 < n ? words[i + 1].start : lineEnd;
        if (en <= words[i].start) en = words[i].start + 200;
        words[i].end = en;
    }
    return words;
}

/**
 * Parse an LRC document into `{ synced, lines }`.
 * Each line: `{ start, end, text, words: [{ text, start, end }] }` (ms).
 * If the document has no timestamps at all, returns `{ synced: false, lines: [plain lines] }`.
 */
export function parseLrc(raw, durationMs = 0) {
    if (typeof raw !== 'string' || !raw.trim()) return { synced: false, lines: [] };
    const text = raw.replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n')
        .replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F]/g, '');

    let offset = 0;
    let offsetSeen = false;
    const entries = [];
    for (const rawLine of text.split('\n')) {
        let line = rawLine.trim();
        if (!line) continue;
        const headerLine = line;
        const stamps = [];
        while (line.startsWith('[')) {
            const close = line.indexOf(']');
            if (close < 0) break;
            const inner = line.slice(1, close);
            const t = stampToMs(inner);
            if (t !== null) {
                stamps.push(t);
                line = line.slice(close + 1).trimStart();
                continue;
            }
            if (TAG_RE.test(inner)) {
                line = line.slice(close + 1).trimStart();
                continue;
            }
            break;
        }
        if (!stamps.length) {
            if (entries.length === 0) {
                const m = /^\[offset:\s*([+-]?\d+)\s*\]$/i.exec(headerLine);
                if (m && !offsetSeen) {
                    offsetSeen = true;
                    offset = clamp(parseInt(m[1], 10) || 0, -MAX_LRC_OFFSET_MS, MAX_LRC_OFFSET_MS);
                }
            }
            continue;
        }
        const bounded = line.length > MAX_LINE_CHARS ? line.slice(0, MAX_LINE_CHARS) : line;
        const parsed = parseWordTags(bounded);
        const segsRel = parsed.segs
            ? parsed.segs.map(s => ({ text: s.text, rel: s.start === null ? 0 : Math.max(0, s.start - stamps[0]) }))
            : null;
        for (const st of stamps) {
            if (entries.length >= MAX_LRC_LINES) break;
            entries.push({ start: Math.max(0, st - offset), text: parsed.text, segsRel });
        }
    }

    if (!entries.length) {
        const lines = text.split('\n').map(s => s.trim())
            .filter(s => s && !/^\[[a-zA-Z#][\w-]*:[^\]]*\]$/.test(s))
            .map(s => ({ start: 0, end: 0, text: s, words: [] }));
        return { synced: false, lines };
    }

    entries.sort((a, b) => a.start - b.start);
    const lines = [];
    for (let i = 0; i < entries.length; i++) {
        const e = entries[i];
        let end = i + 1 < entries.length ? entries[i + 1].start : 0;
        if (end <= e.start) end = e.start + 300;
        if (i === entries.length - 1) {
            end = durationMs > e.start + 500 ? durationMs : e.start + 8000;
        }
        if (!e.text) continue; // instrumental / empty marker
        const words = buildWords(e.text, e.segsRel, e.start, end);
        lines.push({
            start: e.start,
            end,
            text: words.length ? words.map(w => w.text).join(' ') : e.text,
            words,
        });
    }
    return { synced: true, lines };
}

/** Index of the last line whose start <= posMs (-1 before the first line). */
export function findActiveLine(lines, posMs) {
    let lo = 0;
    let hi = lines.length - 1;
    let ans = -1;
    while (lo <= hi) {
        const mid = (lo + hi) >> 1;
        if (lines[mid].start <= posMs) {
            ans = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }
    return ans;
}

/** Number of words that have started at posMs (at least 1 while the line is active). */
export function spokenWordCount(line, posMs) {
    let n = 0;
    for (const w of line.words) {
        if (w.start <= posMs) n++;
        else break;
    }
    return n;
}

// ---------------------------------------------------------------------------
// Lyric frames and Pango markup (pure, ported from the Aura lyrics widget)
// ---------------------------------------------------------------------------

/** Escape text for Pango markup. */
export function escapeMarkup(text) {
    return String(text)
        .replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F]/g, '')
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;');
}

/**
 * Pango markup for the active line: words already sung are warm white, upcoming words
 * are the same colour at reduced alpha so they adapt to any wallpaper.
 */
export function buildLineMarkup(line, spoken) {
    const words = line && Array.isArray(line.words) ? line.words : [];
    const parts = [];
    for (let i = 0; i < words.length; i++) {
        const text = escapeMarkup(words[i].text);
        if (i < spoken) parts.push(`<span foreground="${WORD_COLOR}">${text}</span>`);
        else parts.push(`<span foreground="${WORD_COLOR}" alpha="${UPCOMING_ALPHA}%">${text}</span>`);
    }
    return parts.join(' ');
}

/**
 * Compute what the overlay shows at `posMs`:
 * `{ key, prev, curMarkup, next }` where `key` changes only when a word lights up
 * (or the active line changes). Returns null for an empty document.
 */
export function lyricFrame(doc, posMs) {
    if (!doc || doc.synced === false || !Array.isArray(doc.lines) || !doc.lines.length) return null;
    const lines = doc.lines;
    const idx = findActiveLine(lines, posMs);
    if (idx < 0) return { key: 'pre#0', prev: '', curMarkup: '', next: lines[0].text };
    const cur = lines[idx];
    const words = Array.isArray(cur.words) ? cur.words : [];
    let spoken = spokenWordCount({ words }, posMs);
    spoken = Math.min(spoken, words.length);
    return {
        key: `${idx}#${spoken}`,
        prev: idx > 0 ? lines[idx - 1].text : '',
        curMarkup: buildLineMarkup(cur, spoken),
        next: idx + 1 < lines.length ? lines[idx + 1].text : '',
    };
}

/**
 * Chat-message frame: up to `max` most recent lines as alternating translucent
 * bubbles (newest/active last, word-highlighted). Returns null for an empty doc.
 */
export function messageFrame(doc, posMs, max = MAX_MESSAGES) {
    if (!doc || doc.synced === false || !Array.isArray(doc.lines) || !doc.lines.length) return null;
    const lines = doc.lines;
    const limit = Math.max(1, Math.min(MAX_MESSAGES, Math.round(numOr(max, MAX_MESSAGES))));
    const idx = findActiveLine(lines, posMs);
    if (idx < 0) {
        const line = lines[0];
        return {
            key: 'pre#0',
            messages: [{
                index: 0,
                side: 'left',
                active: false,
                upcoming: true,
                text: line.text,
                markup: buildLineMarkup(line, 0) || escapeMarkup(line.text),
            }],
        };
    }
    const cur = lines[idx];
    const words = Array.isArray(cur.words) ? cur.words : [];
    const spoken = Math.min(spokenWordCount({ words }, posMs), words.length);
    const start = Math.max(0, idx - limit + 1);
    const messages = [];
    for (let i = start; i <= idx; i++) {
        const line = lines[i];
        const active = i === idx;
        messages.push({
            index: i,
            side: i % 2 === 0 ? 'left' : 'right',
            active,
            upcoming: false,
            text: line.text,
            markup: active
                ? (buildLineMarkup(line, spoken) || escapeMarkup(line.text))
                : escapeMarkup(line.text),
        });
    }
    return { key: `${start}#${idx}#${spoken}`, messages };
}

// ---------------------------------------------------------------------------
// LRCLIB candidate scoring (pure, ported from the Aura lyrics widget)
// ---------------------------------------------------------------------------

function fold(s) {
    return String(s || '')
        .normalize('NFD')
        .replace(/[\u0300-\u036f]/g, '')
        .toLowerCase()
        .replace(/[’'`]/g, '')
        .replace(/\s+/g, ' ')
        .trim();
}

export function cleanTitle(title) {
    return String(title || '')
        .replace(/\s*[([][^)\]]*\b(remaster(?:ed)?|live|version|edit(?:ed)?|mono|stereo|deluxe|explicit|single|radio)\b[^)\]]*[)\]]\s*/gi, ' ')
        .replace(/\s+-\s+(remaster(ed)?|live|radio edit|single version|album version|mono|stereo).*$/i, '')
        .replace(/\s+/g, ' ')
        .trim();
}

export function primaryArtist(artist) {
    return String(artist || '').split(/\s*(?:,|&|;|\/|\bfeat(?:uring)?\.?\b|\bft\.?\b|\bwith\b|\band\b)\s*/i)[0].trim();
}

function tokens(s) {
    return fold(s).split(/[^\p{L}\p{N}]+/u).filter(Boolean);
}

function similarity(a, b) {
    const fa = fold(a);
    const fb = fold(b);
    if (!fa || !fb) return 0;
    if (fa === fb) return 1;
    if (fa.replace(/\s+/g, '') === fb.replace(/\s+/g, '')) return 0.95;
    if (fa.includes(fb) || fb.includes(fa))
        return 0.75 + 0.2 * Math.min(fa.length, fb.length) / Math.max(fa.length, fb.length);
    const ta = new Set(tokens(a));
    const tb = new Set(tokens(b));
    let inter = 0;
    for (const t of ta) if (tb.has(t)) inter++;
    const union = ta.size + tb.size - inter;
    return union > 0 ? 0.7 * (inter / union) : 0;
}

function durationScore(candSec, wantSec) {
    if (!wantSec || !candSec) return 0.5;
    const d = Math.abs(candSec - wantSec);
    if (d <= 3) return 1.0;
    if (d <= 10) return 1.0 - ((d - 3) / 7) * 0.5;
    return Math.max(-1.5, 0.5 - (d - 10) * 0.03);
}

/** Pick the best synced candidate from an LRCLIB search result. */
export function pickBestCandidate(list, { artist, title, album, durationSec } = {}) {
    let best = null;
    let bestScore = -Infinity;
    for (const c of list || []) {
        if (!c || typeof c.syncedLyrics !== 'string' || !c.syncedLyrics.trim()) continue;
        if (c.instrumental) continue;
        const titleSim = similarity(c.trackName, title);
        if (titleSim < 0.4) continue;
        const artistSim = artist ? similarity(c.artistName, artist) : 0;
        if (artist && artistSim < 0.35) continue;
        const albumSim = album ? similarity(c.albumName, album) : 0;
        const score = 2.0 * titleSim + 1.5 * artistSim + 0.8 * albumSim +
            1.5 * durationScore(c.duration, durationSec);
        if (score > bestScore) {
            bestScore = score;
            best = c;
        }
    }
    return best;
}

// ---------------------------------------------------------------------------
// Track identity and on-disk cache format (pure helpers)
// ---------------------------------------------------------------------------

/** Normalised identity of a track; also the key for the lyrics cache. */
export function trackKey(track) {
    const t = track || {};
    return [fold(t.artist), fold(t.title), fold(t.album),
        Math.max(0, Math.round(numOr(t.durationSec, 0)))].join('|');
}

/** Cache file name for a track key: `<sha256(key)>.json`. */
export function cacheFileName(key) {
    const hash = GLib.compute_checksum_for_string(GLib.ChecksumType.SHA256, String(key), -1);
    return `${hash}.json`;
}

/** Validate a parsed cache payload `{v: 1, lines: [...]}`; returns a doc or null. */
export function validateCachedDoc(obj) {
    if (!obj || typeof obj !== 'object' || obj.v !== CACHE_VERSION || !Array.isArray(obj.lines))
        return null;
    const lines = [];
    for (const l of obj.lines) {
        if (lines.length >= MAX_LRC_LINES) break;
        if (!l || typeof l.text !== 'string' || !l.text.trim()) continue;
        if (!Number.isFinite(l.start) || !Number.isFinite(l.end) || l.start < 0 || l.end < l.start) continue;
        if (!Array.isArray(l.words) || !l.words.length) continue;
        const words = [];
        let ok = true;
        for (const w of l.words) {
            if (words.length >= MAX_LINE_WORDS) {
                ok = false;
                break;
            }
            if (!w || typeof w.text !== 'string' || !w.text.trim() ||
                !Number.isFinite(w.start) || !Number.isFinite(w.end) ||
                w.start < 0 || w.end < w.start) {
                ok = false;
                break;
            }
            words.push({ text: w.text, start: w.start, end: w.end });
        }
        if (!ok) continue;
        lines.push({ start: l.start, end: l.end, text: l.text, words });
    }
    if (!lines.length) return null;
    lines.sort((a, b) => a.start - b.start);
    return { synced: true, lines };
}

// ---------------------------------------------------------------------------
// MPRIS property parsing and player selection (pure)
// ---------------------------------------------------------------------------

function unpackValue(value) {
    if (value instanceof GLib.Variant) {
        try {
            return value.recursiveUnpack();
        } catch (e) {
            return null;
        }
    }
    return value;
}

/** Normalise the Properties.GetAll('org.mpris.MediaPlayer2.Player') reply. */
export function parseMprisProps(player, props) {
    if (!props || typeof props !== 'object') return null;
    const statusRaw = unpackValue(props.PlaybackStatus);
    const status = typeof statusRaw === 'string' ? statusRaw : 'Stopped';
    const rawMd = unpackValue(props.Metadata);
    const md = rawMd && typeof rawMd === 'object' ? rawMd : {};
    const rawTitle = unpackValue(md['xesam:title']);
    const title = typeof rawTitle === 'string' ? rawTitle.trim() : '';
    const artistRaw = unpackValue(md['xesam:artist']);
    let artist = '';
    if (Array.isArray(artistRaw)) artist = artistRaw.map(s => String(s).trim()).filter(Boolean).join(', ');
    else if (typeof artistRaw === 'string') artist = artistRaw;
    const albumRaw = unpackValue(md['xesam:album']);
    const album = typeof albumRaw === 'string' ? albumRaw.trim() : '';
    const lenUs = Number(unpackValue(md['mpris:length']) || 0);
    const posUs = Number(unpackValue(props.Position) || 0);
    const rateRaw = Number(unpackValue(props.Rate));
    const trackIdRaw = unpackValue(md['mpris:trackid']);
    const urlRaw = unpackValue(md['xesam:url']);
    const trackId = trackIdRaw !== undefined && trackIdRaw !== null
        ? String(trackIdRaw) : (urlRaw ? String(urlRaw) : '');
    return {
        player,
        status,
        playing: status === 'Playing',
        title,
        artist: artist.trim(),
        album,
        trackId,
        durationMs: Number.isFinite(lenUs) && lenUs > 0 ? lenUs / 1000 : 0,
        positionMs: Number.isFinite(posUs) && posUs > 0 ? posUs / 1000 : 0,
        rate: Number.isFinite(rateRaw) && rateRaw > 0 ? rateRaw : 1,
    };
}

/** Prefer a playing + titled player, then the last active one, then any titled one. */
export function choosePlayer(results, lastPlayer) {
    const list = Array.isArray(results) ? results.filter(Boolean) : [];
    if (!list.length) return null;
    // Keep the current player when it is still playing so two active players do not
    // alternate on every poll; otherwise prefer any playing source, then the last
    // non-stopped titled one, then any titled source, then the first result.
    const lastPlaying = list.find(r => r.player === lastPlayer && r.playing && r.title);
    if (lastPlaying) return lastPlaying;
    const playing = list.find(r => r.playing && r.title);
    if (playing) return playing;
    const lastActive = list.find(r => r.player === lastPlayer && r.title && r.status !== 'Stopped');
    if (lastActive) return lastActive;
    const activeTitled = list.find(r => r.title && r.status !== 'Stopped');
    if (activeTitled) return activeTitled;
    const lastTitled = list.find(r => r.player === lastPlayer && r.title);
    const anyTitled = list.find(r => r.title);
    return lastTitled || anyTitled || list[0] || null;
}

// ---------------------------------------------------------------------------
// LRCLIB source with disk cache (libsoup 3)
// ---------------------------------------------------------------------------

function defaultCacheDir() {
    try {
        return GLib.build_filenamev([GLib.get_user_cache_dir(), 'aura', 'lyrics']);
    } catch (e) {
        return null;
    }
}

function encodeParams(obj) {
    return Object.entries(obj)
        .filter(([, v]) => v !== '' && v !== undefined && v !== null)
        .map(([k, v]) => `${encodeURIComponent(k)}=${encodeURIComponent(String(v))}`)
        .join('&');
}

class LyricsSource {
    constructor({ cacheDir, session, cancellable, log, mem }) {
        this._cacheDir = cacheDir || null;
        this._session = session;
        this._cancellable = cancellable;
        this._log = log || (() => {});
        this._mem = mem || new Map(); // trackKey -> doc | null (null = known "no lyrics")
        this._pending = new Map(); // trackKey -> [callback]
        this._destroyed = false;
    }

    destroy() {
        this._destroyed = true;
        this._pending.clear();
        try {
            this._cancellable?.cancel();
        } catch (e) {
            /* already cancelled */
        }
    }

    /**
     * Look up lyrics for `track = {artist, title, album, durationSec}`.
     * Calls `cb(doc | null, 'none' | 'network' | null)` once (unless destroyed first).
     */
    lookup(track, cb) {
        const key = trackKey(track);
        if (this._mem.has(key)) {
            cb(this._mem.get(key), null);
            return key;
        }
        if (this._pending.has(key)) {
            this._pending.get(key).push(cb);
            return key;
        }
        this._pending.set(key, [cb]);

        const finish = (doc, err, persist = true) => {
            const cbs = this._pending.get(key) || [];
            this._pending.delete(key);
            if (this._destroyed) return;
            const good = doc && doc.synced !== false && Array.isArray(doc.lines) && doc.lines.length
                ? doc : null;
            if (good) {
                this._mem.set(key, good);
                if (persist) this._saveCache(key, good);
            } else if (err === 'none') {
                this._mem.set(key, null); // remember "no lyrics" for this session
            }
            for (const f of cbs) {
                try {
                    f(good, err || null);
                } catch (e) {
                    this._log('lookup callback failed: ' + e);
                }
            }
        };

        const cached = this._loadCache(key);
        if (cached) {
            finish(cached, null, false);
            return key;
        }
        this._fetchRemote(track, finish);
        return key;
    }

    _cachePath(key) {
        if (!this._cacheDir) return null;
        try {
            return GLib.build_filenamev([this._cacheDir, cacheFileName(key)]);
        } catch (e) {
            return null;
        }
    }

    _loadCache(key) {
        try {
            const path = this._cachePath(key);
            if (!path) return null;
            const [ok, bytes] = GLib.file_get_contents(path);
            if (!ok || !bytes) return null;
            const obj = JSON.parse(new TextDecoder('utf-8').decode(bytes));
            return validateCachedDoc(obj);
        } catch (e) {
            return null; // missing or corrupt cache entry
        }
    }

    _saveCache(key, doc) {
        try {
            const path = this._cachePath(key);
            if (!path || !this._cacheDir) return;
            GLib.mkdir_with_parents(this._cacheDir, 0o700);
            const payload = JSON.stringify({ v: CACHE_VERSION, lines: doc.lines });
            if (!GLib.file_set_contents(path, payload))
                this._log('cache write failed: ' + path);
        } catch (e) {
            this._log('cache write failed: ' + e);
        }
    }

    _getJson(url, cb) {
        let msg = null;
        try {
            msg = Soup.Message.new('GET', url);
        } catch (e) {
            msg = null;
        }
        if (!msg) {
            cb(null, 0);
            return;
        }
        try {
            msg.request_headers.append('Accept', 'application/json');
        } catch (e) {
            /* optional header */
        }
        let called = false;
        const once = (value, status) => {
            if (called) return;
            called = true;
            cb(value, status);
        };
        try {
            this._session.send_and_read_async(msg, GLib.PRIORITY_DEFAULT, this._cancellable,
                (sess, res) => {
                    let status = 0;
                    let parsed = null;
                    let ok = false;
                    try {
                        const bytes = sess.send_and_read_finish(res);
                        status = msg.get_status();
                        if (bytes && status === 200) {
                            const data = bytes.get_data();
                            if (data && data.length <= MAX_RESPONSE_BYTES) {
                                parsed = JSON.parse(new TextDecoder('utf-8').decode(data));
                                ok = true;
                            } else {
                                status = 0; // oversized response: treat as a failed fetch
                            }
                        }
                    } catch (e) {
                        /* network error, cancelled, oversized or bad JSON */
                    }
                    once(ok ? parsed : null, status);
                });
        } catch (e) {
            once(null, 0);
        }
    }

    _fetchRemote(track, done) {
        const artist = String(track.artist || '').trim();
        const title = String(track.title || '').trim();
        const album = String(track.album || '').trim();
        const durationSec = Math.max(0, Math.round(Number(track.durationSec) || 0));
        if (!title) {
            done(null, 'none');
            return;
        }
        const pArtist = primaryArtist(artist) || artist;
        const cTitle = cleanTitle(title) || title;
        let tries = 0;

        const finishSearch = () => {
            const query = encodeParams({ track_name: cTitle, artist_name: pArtist });
            this._getJson(`${LRCLIB_API}/search?${query}`, (json) => {
                if (!Array.isArray(json)) {
                    done(null, 'network');
                    return;
                }
                const pick = pickBestCandidate(json, { artist, title, album, durationSec });
                if (!pick) {
                    done(null, 'none');
                    return;
                }
                const doc = parseLrc(pick.syncedLyrics, durationSec * 1000);
                if (!doc.synced || !doc.lines.length) {
                    done(null, 'none');
                    return;
                }
                done(doc, null);
            });
        };

        const tryExact = (a, t) => {
            const query = encodeParams({
                artist_name: a,
                track_name: t,
                album_name: album,
                duration: durationSec > 0 ? durationSec : '',
            });
            this._getJson(`${LRCLIB_API}/get?${query}`, (json, status) => {
                tries++;
                if (status === 200 && json && json.instrumental) {
                    done(null, 'none');
                    return;
                }
                if (status === 200 && json && typeof json.syncedLyrics === 'string' &&
                    json.syncedLyrics.trim()) {
                    const doc = parseLrc(json.syncedLyrics, durationSec * 1000);
                    if (doc.synced && doc.lines.length) {
                        done(doc, null);
                        return;
                    }
                }
                if (status === 0 || status === 429 || status >= 500) {
                    done(null, 'network');
                    return;
                }
                const canRetryClean = tries === 1 && status === 404 &&
                    (pArtist !== artist || cTitle !== title);
                if (canRetryClean) {
                    tryExact(pArtist, cTitle);
                    return;
                }
                finishSearch();
            });
        };

        tryExact(artist, title);
    }
}

// ---------------------------------------------------------------------------
// Overlay widget
// ---------------------------------------------------------------------------

export class LyricsOverlay {
    constructor({ width, height } = {}) {
        this._width = Math.max(320, Math.round(numOr(width, 1920)));
        this._height = Math.max(240, Math.round(numOr(height, 1080)));
        this._cfg = clampConfig({ enabled: false });
        this._cacheDir = defaultCacheDir();
        this._destroyed = false;
        this._running = false;
        this._gen = 0;
        this._warned = new Set();

        this._provider = null;
        this._providerDisplay = null;

        this._pollId = 0;
        this._tickId = 0;
        this._retryId = 0;
        this._mprisBusy = false;
        this._lastPlayer = null;

        this._session = null;
        this._source = null;
        this._cancellable = null;

        this._state = null;
        this._anchorUs = 0;
        this._trackKey = '';
        this._trackIdentity = '';
        this._doc = null;
        this._retryUsed = false;
        this._mem = new Map();

        this._frameKey = '';
        this._lineKey = '';
        this._contentShown = false;
        this._fullRedraw = false;
        this._layoutSig = null;
        this._layoutDirty = false;
        this._layoutDirtyTicks = 0;
        this._marginTop = -1;
        this._marginStart = -1;
        this._blockH = 0;
        this._blockW = 0;

        this._prevLabel = this._newLabel('aura-lyrics-prev', false);
        this._curLabel = this._newLabel('aura-lyrics-cur', true);
        this._nextLabel = this._newLabel('aura-lyrics-next', false);
        this._msgLabels = [];
        this._msgGap = MESSAGE_GAP;
        // Gtk.Fixed gives each bubble its own (width, height) allocation, so a
        // narrow bubble wraps and measures at exactly its own width instead of the
        // full column width (which made Gtk.Box mis-measure/over-drop bubbles).
        this._messagesBox = new Gtk.Fixed();
        this._messagesBox.set_halign(Gtk.Align.FILL);
        this._messagesBox.set_valign(Gtk.Align.START);
        this._messagesBox.set_hexpand(true);
        this._messagesBox.set_can_target(false);
        for (let i = 0; i < MAX_MESSAGES; i++) {
            const label = this._newMessageLabel();
            this._msgLabels.push(label);
            this._messagesBox.put(label, 0, 0);
        }
        this._messagesBox.set_visible(false);

        // A plain vertical Gtk.Box added to the renderer's Gtk.Overlay. With
        // halign/valign START it is placed at `margin_start`/`margin_top`
        // pixels from the overlay origin (see `_relayout`).
        this._box = new Gtk.Box();
        this._box.set_orientation(Gtk.Orientation.VERTICAL);
        this._box.set_spacing(0);
        this._box.set_halign(Gtk.Align.START);
        this._box.set_valign(Gtk.Align.START);
        this._box.set_hexpand(false);
        this._box.set_vexpand(false);
        this._box.set_can_target(false);
        this._box.append(this._prevLabel);
        this._box.append(this._curLabel);
        this._box.append(this._nextLabel);
        this._box.append(this._messagesBox);
        this._box.set_visible(false);
    }

    /** The Gtk.Widget to hand to Gtk.Overlay.add_overlay(); never interactive. */
    get widget() {
        return this._box;
    }

    /**
     * Apply a lyrics config object `{enabled, size, width_pct, position, position_x, offset_ms, style}`.
     * Safe to call at startup and on every GSettings change; while disabled the
     * overlay holds no timers, no D-Bus polls and no network requests.
     */
    configure(cfg) {
        if (this._destroyed) return;
        const next = clampConfig(cfg);
        const prev = this._cfg;
        this._cfg = next;
        if (!next.enabled) {
            if (this._running) this._stop();
            return;
        }
        if (!this._running) {
            this._activate();
            return;
        }
        const metricChanged = prev.size !== next.size || prev.width_pct !== next.width_pct;
        const positionChanged = prev.position !== next.position ||
            prev.position_x !== next.position_x;
        const offsetChanged = prev.offset_ms !== next.offset_ms;
        const styleChanged = prev.style !== next.style;
        if (!metricChanged && !positionChanged && !offsetChanged && !styleChanged) return;
        if (metricChanged || styleChanged) {
            this._applyStyle();
            this._applyWidthConstraints();
            this._fullRedraw = true;
            // Re-check for a few ticks in case the CSS restyle is applied lazily.
            this._layoutDirty = true;
            this._layoutDirtyTicks = LAYOUT_RECHECK_TICKS;
        }
        if (styleChanged) {
            this._frameKey = '';
            this._layoutSig = null;
        }
        if (metricChanged || positionChanged || offsetChanged || styleChanged)
            this._rerender(true);
        if (metricChanged || positionChanged || styleChanged)
            this._relayout(true);
    }

    /** Stop every timer/request, remove the CSS provider and destroy the widget. */
    destroy() {
        if (this._destroyed) return;
        this._stop();
        this._destroyed = true;
        try {
            if (this._box.get_parent()) this._box.unparent();
        } catch (e) {
            /* already unparented */
        }
    }

    // ------------------------------------------------------------------ internals

    _warnOnce(tag, message) {
        if (this._warned.has(tag)) return;
        this._warned.add(tag);
        console.warn(`[aura-lyrics] ${message}`);
    }

    _newLabel(cssClass, wrap) {
        const label = new Gtk.Label();
        label.add_css_class(cssClass);
        label.set_can_target(false);
        label.set_justify(Gtk.Justification.CENTER);
        label.set_xalign(0.5);
        label.set_halign(Gtk.Align.FILL);
        label.set_valign(Gtk.Align.CENTER);
        if (wrap) {
            label.set_wrap(true);
            label.set_wrap_mode(Pango.WrapMode.WORD_CHAR);
            label.set_ellipsize(Pango.EllipsizeMode.NONE);
        } else {
            label.set_wrap(false);
            label.set_ellipsize(Pango.EllipsizeMode.END);
        }
        label.set_visible(false);
        return label;
    }

    _newMessageLabel() {
        const label = new Gtk.Label();
        label.add_css_class('aura-msg');
        label.set_can_target(false);
        label.set_justify(Gtk.Justification.LEFT);
        label.set_xalign(0);
        label.set_halign(Gtk.Align.START);
        label.set_valign(Gtk.Align.CENTER);
        label.set_wrap(true);
        label.set_wrap_mode(Pango.WrapMode.WORD_CHAR);
        label.set_ellipsize(Pango.EllipsizeMode.NONE);
        label.set_visible(false);
        return label;
    }

    _metrics() {
        return computeMetrics({
            width: this._width,
            height: this._height,
            size: this._cfg.size,
            width_pct: this._cfg.width_pct,
        });
    }

    // ---- lifecycle

    _activate() {
        this._running = true;
        this._gen++;
        const gen = this._gen;
        this._box.set_visible(true);
        try {
            this._session = new Soup.Session({
                user_agent: LRCLIB_UA,
                timeout: 10,
                idle_timeout: 20,
            });
        } catch (e) {
            this._session = null;
            this._warnOnce('session', 'lyrics HTTP session failed: ' + e);
        }
        this._addProvider();
        this._applyStyle();
        this._applyWidthConstraints();
        this._layoutDirty = true;
        this._layoutDirtyTicks = LAYOUT_RECHECK_TICKS;
        this._resetPlayback();
        this._applyFrame(null);
        this._tickId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, TICK_MS, () => {
            if (this._destroyed || !this._running || gen !== this._gen)
                return GLib.SOURCE_REMOVE;
            this._tick();
            return GLib.SOURCE_CONTINUE;
        });
        this._pollId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, POLL_MS, () => {
            if (this._destroyed || !this._running || gen !== this._gen)
                return GLib.SOURCE_REMOVE;
            this._poll(gen);
            return GLib.SOURCE_CONTINUE;
        });
        this._poll(gen);
        this._tick();
    }

    _stop() {
        this._running = false;
        this._gen++;
        for (const id of [this._pollId, this._tickId, this._retryId]) {
            if (!id) continue;
            try {
                GLib.Source.remove(id);
            } catch (e) {
                /* already removed */
            }
        }
        this._pollId = this._tickId = this._retryId = 0;
        this._resetPlayback();
        if (this._session) {
            try {
                this._session.abort();
            } catch (e) {
                /* already aborted */
            }
            this._session = null;
        }
        this._mprisBusy = false;
        this._layoutDirty = false;
        this._layoutDirtyTicks = 0;
        try {
            this._applyFrame(null);
            this._box.set_visible(false);
        } catch (e) {
            /* widgets may already be finalized during application shutdown */
        }
        this._removeProvider();
    }

    _resetPlayback() {
        this._state = null;
        this._anchorUs = 0;
        this._trackKey = '';
        this._trackIdentity = '';
        this._doc = null;
        this._frameKey = '';
        this._lineKey = '';
        this._retryUsed = false;
        this._layoutSig = null;
        if (this._retryId) {
            try {
                GLib.Source.remove(this._retryId);
            } catch (e) {
                /* already removed */
            }
            this._retryId = 0;
        }
        this._destroySource();
    }

    _destroySource() {
        if (this._source) {
            this._source.destroy();
            this._source = null;
        }
        this._cancellable = null;
    }

    _newSource() {
        this._cancellable = new Gio.Cancellable();
        this._source = new LyricsSource({
            cacheDir: this._cacheDir,
            session: this._session,
            cancellable: this._cancellable,
            log: message => this._warnOnce('source', message),
            mem: this._mem,
        });
    }

    // ---- CSS

    _addProvider() {
        if (this._provider) return;
        try {
            const display = Gdk.Display.get_default();
            if (!display) {
                this._warnOnce('display', 'no Gdk display; lyrics CSS not applied');
                return;
            }
            const provider = new Gtk.CssProvider();
            provider.connect('parsing-error', (_provider, _section, error) => {
                this._warnOnce('css', 'lyrics CSS parse error: ' + (error?.message ?? String(error)));
            });
            Gtk.StyleContext.add_provider_for_display(display, provider,
                Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
            this._provider = provider;
            this._providerDisplay = display;
        } catch (e) {
            this._provider = null;
            this._providerDisplay = null;
            this._warnOnce('css-add', 'lyrics CSS setup failed: ' + e);
        }
    }

    _removeProvider() {
        const provider = this._provider;
        const display = this._providerDisplay;
        this._provider = null;
        this._providerDisplay = null;
        if (!provider || !display) return;
        try {
            Gtk.StyleContext.remove_provider_for_display(display, provider);
        } catch (e) {
            /* display or provider already gone */
        }
    }

    _applyStyle() {
        if (!this._provider) return;
        try {
            this._provider.load_from_string(buildLyricsCss(this._metrics()));
        } catch (e) {
            this._warnOnce('css-load', 'lyrics CSS load failed: ' + e);
        }
    }

    /** Fresh, unattached copy of `source` for measuring the current CSS immediately. */
    _cloneLabelForMeasure(source) {
        const clone = new Gtk.Label();
        clone.set_css_classes(source.get_css_classes());
        clone.set_can_target(false);
        clone.set_wrap(source.get_wrap());
        if (source.get_wrap()) clone.set_wrap_mode(source.get_wrap_mode());
        clone.set_ellipsize(source.get_ellipsize());
        clone.set_lines(source.get_lines());
        clone.set_max_width_chars(source.get_max_width_chars());
        clone.set_text(source.get_text());
        return clone;
    }

    // ---- width constraint and placement

    /**
     * Per-character width of the resolved CSS font for `cssClass`, measured with a
     * throwaway Gtk.Label that uses the same wrap/ellipsize mode as the real label.
     * GtkLabel caps its natural width to `max_width_chars * char_width`, so this is
     * exactly the unit of the `max_width_chars` limit we use to keep every label's
     * natural width <= maxW (wrapped and ellipsized labels use slightly different
     * character units, hence the mode flag).
     */
    _measureCharWidth(cssClass, fontPx, wrapped) {
        const N = 40;
        try {
            const probe = new Gtk.Label();
            probe.add_css_class(cssClass);
            if (wrapped) {
                probe.set_wrap(true);
                probe.set_wrap_mode(Pango.WrapMode.WORD_CHAR);
            } else {
                probe.set_wrap(false);
                probe.set_ellipsize(Pango.EllipsizeMode.END);
            }
            probe.set_text('0'.repeat(N * 2));
            probe.set_max_width_chars(N);
            const nat = probe.measure(Gtk.Orientation.HORIZONTAL, -1)[1];
            const charW = nat / N;
            // Approximate digit width is roughly 0.3..1.05 em; anything else means the
            // CSS font was not resolved (e.g. no display) and the probe is unusable.
            if (Number.isFinite(charW) && charW >= fontPx * 0.3 && charW <= fontPx * 1.05)
                return charW;
        } catch (e) {
            /* fall through to the conservative default */
        }
        return Math.max(1, fontPx * 0.8);
    }

    /**
     * Constrain wrapping to width_pct:
     *  - every label's natural width is capped with max_width_chars = floor(maxW / charW),
     *    so no label's natural width exceeds maxW;
     *  - `_relayout` measures the visible labels, sizes the box to the widest one and
     *    places that block at `position_x`/`position`.
     * The active label wraps at that width; side labels ellipsize at END inside it.
     */
    _applyWidthConstraints() {
        const m = this._metrics();
        const maxW = Math.max(1, m.maxW);
        const curCharW = this._measureCharWidth('aura-lyrics-cur', m.curPx, true);
        const sideCharW = this._measureCharWidth('aura-lyrics-prev', m.sidePx, false);
        const curChars = Math.max(1, Math.floor(maxW / curCharW));
        // Keep 2 px of rounding slack on the ellipsized side labels.
        const sideChars = Math.max(1, Math.floor(Math.max(1, maxW - 2) / sideCharW));
        this._curChars = curChars;
        this._sideChars = sideChars;
        this._curLabel.set_max_width_chars(curChars);
        this._prevLabel.set_max_width_chars(sideChars);
        this._nextLabel.set_max_width_chars(sideChars);
        const ms = messageStyle(m.curPx);
        this._msgGap = ms.gap;
        const msgCharW = this._measureCharWidth('aura-msg', ms.px, true);
        const chrome = ms.padX * 2 + 2;
        const msgChars = Math.max(1, Math.floor(Math.max(1, maxW - chrome) / msgCharW));
        for (const label of this._msgLabels) label.set_max_width_chars(msgChars);
    }

    _relayout(force = false) {
        if (!this._running || !this._contentShown) return;
        const m = this._metrics();
        const sig = `${this._trackKey}|${this._lineKey}|${m.maxW}|${m.curPx}|${m.sidePx}|` +
            `${this._cfg.position}|${this._cfg.position_x}|${this._height}|${this._cfg.style}`;
        if (!force && sig === this._layoutSig) return;
        this._layoutSig = sig;
        // Measure fresh copies of the visible labels so the layout always reflects
        // the current CSS (even if GTK has not restyled the existing widgets yet).
        // The block is then sized to the widest label and fitted vertically between
        // the safe margins. We deliberately do not measure the box itself: its own
        // CSS margins would feed back into the block height.
        let blockH = 0;
        let blockW = 0;
        const maxW = Math.max(1, m.maxW);
        const availableH = Math.max(1, this._height - LAYOUT_TOP_MARGIN - LAYOUT_MARGIN);
        if (this._cfg.style === 'messages') {
            for (const label of this._msgLabels) label.set_size_request(-1, -1);
            const items = [];
            for (const label of this._msgLabels) {
                if (!label.get_visible()) continue;
                try {
                    // Measure a fresh copy so layout matches the current CSS even if
                    // GTK has not restyled the existing labels yet (throttled frame).
                    const probe = this._cloneLabelForMeasure(label);
                    let natW = Math.max(0, Math.round(probe.measure(Gtk.Orientation.HORIZONTAL, -1)[1]));
                    if (natW > maxW) {
                        let chars = probe.get_max_width_chars();
                        let guard = 0;
                        while (natW > maxW && chars > 1 && guard++ < 4) {
                            chars = Math.max(1, Math.floor(chars * maxW / natW) - 1);
                            label.set_max_width_chars(chars);
                            probe.set_max_width_chars(chars);
                            natW = Math.max(0, Math.round(probe.measure(Gtk.Orientation.HORIZONTAL, -1)[1]));
                        }
                    }
                    const bubbleW = Math.max(1, natW);
                    label.set_size_request(bubbleW, -1);
                    probe.set_size_request(bubbleW, -1);
                    const h = Math.max(0, Math.ceil(probe.measure(Gtk.Orientation.VERTICAL, bubbleW)[1]));
                    items.push({ label, probe, h, w: bubbleW, right: label.has_css_class('aura-msg-right') });
                } catch (e) {
                    /* ignore a failing label measurement */
                }
            }
            // Drop the oldest bubbles if the stack would not fit between the safe
            // margins (active/newest bubble is kept last).
            const totalOf = arr => arr.reduce((sum, it) => sum + it.h, 0) +
                Math.max(0, arr.length - 1) * this._msgGap;
            while (items.length > 1 && totalOf(items) > availableH) {
                const dropped = items.shift();
                dropped.label.set_visible(false);
            }
            if (items.length === 1 && items[0].h > availableH) {
                // Last-resort fit for a single pathological line: cap its lines with
                // ellipsis so it stays inside the screen instead of being clipped.
                try {
                    const { label, probe } = items[0];
                    const layout = probe.get_layout();
                    const lc = Math.max(1, layout.get_line_count());
                    const lineH = Math.max(1, layout.get_pixel_size()[1] / lc);
                    const padY = messageStyle(m.curPx).padY;
                    let maxLines = Math.max(1, Math.floor((availableH - padY * 4 - 2) / lineH));
                    label.set_ellipsize(Pango.EllipsizeMode.END);
                    probe.set_ellipsize(Pango.EllipsizeMode.END);
                    // Re-measure after each line cap: Pango line counts/heights round
                    // differently from the CSS padding estimate, so trust the widget.
                    let h = items[0].h;
                    for (let guard = 0; guard < 12; guard++) {
                        label.set_lines(maxLines);
                        probe.set_lines(maxLines);
                        h = Math.max(0,
                            Math.ceil(probe.measure(Gtk.Orientation.VERTICAL, items[0].w)[1]));
                        if (h <= availableH || maxLines <= 1) break;
                        maxLines -= 1;
                    }
                    // Ellipsizing can change the natural width; keep the bubble wide
                    // enough for its text instead of clipping glyphs horizontally.
                    let natAfter = 0;
                    try {
                        natAfter = Math.max(0,
                            Math.round(probe.measure(Gtk.Orientation.HORIZONTAL, -1)[1]));
                    } catch (e) {
                        /* keep the previous width */
                    }
                    if (natAfter > items[0].w) {
                        items[0].w = natAfter;
                        label.set_size_request(natAfter, -1);
                        probe.set_size_request(natAfter, -1);
                        for (let guard = 0; guard < 12; guard++) {
                            h = Math.max(0,
                                Math.ceil(probe.measure(Gtk.Orientation.VERTICAL, natAfter)[1]));
                            if (h <= availableH || maxLines <= 1) break;
                            maxLines -= 1;
                            label.set_lines(maxLines);
                            probe.set_lines(maxLines);
                            h = Math.max(0,
                                Math.ceil(probe.measure(Gtk.Orientation.VERTICAL, natAfter)[1]));
                        }
                    }
                    items[0].h = h;
                } catch (e) {
                    /* keep measured height */
                }
            }
            blockH = totalOf(items);
            blockW = maxW;
            for (const it of items) {
                if (it.w > blockW) blockW = it.w;
            }
            let y = 0;
            for (const it of items) {
                it.label.set_size_request(it.w, it.h);
                this._messagesBox.move(it.label, it.right ? Math.max(0, blockW - it.w) : 0, y);
                y += it.h + this._msgGap;
            }
            this._messagesBox.set_size_request(Math.round(blockW), Math.round(blockH));
        } else {
            const labels = [this._prevLabel, this._curLabel, this._nextLabel];
            // Reset width caps to the metric-derived defaults, then shrink caps if a
            // label's natural width still exceeds maxW (GTK's char budget rounding can
            // allow a few pixels over) and compute the exact box width.
            if (this._curChars) this._curLabel.set_max_width_chars(this._curChars);
            if (this._sideChars) {
                this._prevLabel.set_max_width_chars(this._sideChars);
                this._nextLabel.set_max_width_chars(this._sideChars);
            }
            const visible = labels.filter(l => l.get_visible());
            const entries = visible.map(label => ({
                label,
                probe: this._cloneLabelForMeasure(label),
                natW: 0,
            }));
            const measureNature = entry => {
                try {
                    let natW = Math.max(0, entry.probe.measure(Gtk.Orientation.HORIZONTAL, -1)[1]);
                    if (natW > maxW) {
                        let chars = entry.probe.get_max_width_chars();
                        let guard = 0;
                        while (natW > maxW && chars > 1 && guard++ < 4) {
                            chars = Math.max(1, Math.floor(chars * maxW / natW) - 1);
                            entry.label.set_max_width_chars(chars);
                            entry.probe.set_max_width_chars(chars);
                            natW = Math.max(0,
                                entry.probe.measure(Gtk.Orientation.HORIZONTAL, -1)[1]);
                        }
                    }
                    entry.natW = natW;
                } catch (e) {
                    entry.natW = 0;
                }
                return entry.natW;
            };
            const measureHeightsAt = width => {
                const heights = new Map();
                let total = 0;
                for (const { label, probe } of entries) {
                    if (!label.get_visible()) continue;
                    let h = 0;
                    try {
                        h = Math.max(0,
                            Math.ceil(probe.measure(Gtk.Orientation.VERTICAL, width)[1]));
                    } catch (e) {
                        /* ignore a failing label measurement */
                    }
                    heights.set(label, h);
                    total += h;
                }
                return { heights, total };
            };
            for (const e of entries) measureNature(e);
            // Natural widths can slightly exceed maxW when a single glyph/cluster is
            // wider than the requested column; keep the block wide enough for it so
            // text is never clipped (safe margins still keep it on screen).
            blockW = Math.max(1, ...entries.map(e => e.natW));
            this._box.set_size_request(Math.round(blockW), -1);
            let { heights, total } = measureHeightsAt(blockW);
            if (total > availableH && this._prevLabel.get_visible()) {
                this._prevLabel.set_visible(false);
                total -= heights.get(this._prevLabel) || 0;
            }
            if (total > availableH && this._nextLabel.get_visible()) {
                this._nextLabel.set_visible(false);
                total -= heights.get(this._nextLabel) || 0;
            }
            // Dropping side lines can narrow the block; re-measure at the final width
            // so the active line's wrapped height is not underestimated.
            let widthNow = 0;
            for (const e of entries) {
                if (e.label.get_visible()) widthNow = Math.max(widthNow, measureNature(e));
            }
            widthNow = Math.max(1, widthNow);
            if (Math.abs(widthNow - blockW) > 0.01) {
                blockW = widthNow;
                this._box.set_size_request(Math.round(blockW), -1);
                ({ heights, total } = measureHeightsAt(blockW));
                if (total > availableH && this._prevLabel.get_visible()) {
                    this._prevLabel.set_visible(false);
                    total -= heights.get(this._prevLabel) || 0;
                }
                if (total > availableH && this._nextLabel.get_visible()) {
                    this._nextLabel.set_visible(false);
                    total -= heights.get(this._nextLabel) || 0;
                }
            }
            let capped = false;
            if (total > availableH && this._curLabel.get_visible()) {
                try {
                    const curEntry = entries.find(en => en.label === this._curLabel);
                    const curProbe = curEntry ? curEntry.probe : this._curLabel;
                    const layout = curProbe.get_layout();
                    const lc = Math.max(1, layout.get_line_count());
                    const lineH = Math.max(1, layout.get_pixel_size()[1] / lc);
                    let maxLines = Math.max(1, Math.floor((availableH - m.gap * 2) / lineH));
                    this._curLabel.set_ellipsize(Pango.EllipsizeMode.END);
                    curProbe.set_ellipsize(Pango.EllipsizeMode.END);
                    total -= heights.get(this._curLabel) || 0;
                    let curH = 0;
                    for (let guard = 0; guard < 12; guard++) {
                        this._curLabel.set_lines(maxLines);
                        curProbe.set_lines(maxLines);
                        curH = Math.max(0,
                            Math.ceil(curProbe.measure(Gtk.Orientation.VERTICAL, blockW)[1]));
                        if (curH <= availableH || maxLines <= 1) break;
                        maxLines -= 1;
                    }
                    total += curH;
                    capped = true;
                } catch (e) {
                    /* keep measured height */
                }
            }
            if (capped) {
                // An ellipsized label can report a wider natural width; grow the block
                // (within the screen) and re-measure heights so the box matches.
                let widthAfter = 0;
                for (const e of entries) {
                    if (e.label.get_visible()) widthAfter = Math.max(widthAfter, measureNature(e));
                }
                widthAfter = Math.max(1, widthAfter);
                if (Math.abs(widthAfter - blockW) > 0.01) {
                    blockW = widthAfter;
                    this._box.set_size_request(Math.round(blockW), -1);
                    ({ heights, total } = measureHeightsAt(blockW));
                }
            }
            blockH = total;
        }
        blockH = Math.max(1, blockH);
        blockW = Math.max(1, blockW);
        this._blockH = blockH;
        this._blockH = blockH;
        this._blockW = blockW;
        this._box.set_size_request(blockW, -1);
        const marginTop = computeMarginTop(blockH, this._height, this._cfg.position);
        if (marginTop !== this._marginTop) {
            this._marginTop = marginTop;
            this._box.set_margin_top(marginTop);
        }
        const marginStart = computeMarginStart(blockW, this._width, this._cfg.position_x);
        if (marginStart !== this._marginStart) {
            this._marginStart = marginStart;
            this._box.set_margin_start(marginStart);
        }
    }

    // ---- content

    _hideMessages() {
        if (this._messagesBox.get_visible()) this._messagesBox.set_visible(false);
        for (const label of this._msgLabels) {
            if (label.get_visible()) label.set_visible(false);
            if (label.get_text()) label.set_text('');
        }
    }

    _applyMessages(frame) {
        const hasFrame = frame && Array.isArray(frame.messages) && frame.messages.length;
        if (!hasFrame) {
            this._hideContent();
            return;
        }
        const newLineKey = String(frame.key ?? '').split('#').slice(0, 2).join('#');
        const full = this._fullRedraw;
        this._fullRedraw = false;
        if (!full && this._contentShown && newLineKey === this._lineKey) {
            // Same window/line (only word highlight changed): touch only the active bubble
            // so bubbles hidden by vertical fit stay hidden.
            const active = frame.messages[frame.messages.length - 1];
            const label = this._msgLabels[frame.messages.length - 1];
            if (label && active) {
                try {
                    label.set_markup(active.markup);
                } catch (e) {
                    label.set_text(active.text);
                    this._warnOnce('markup', 'lyrics markup failed: ' + e);
                }
            }
            return;
        }
        // Only the message bubbles are visible in this style.
        for (const label of [this._prevLabel, this._curLabel, this._nextLabel]) {
            if (label.get_visible()) label.set_visible(false);
            if (label.get_text()) label.set_text('');
        }
        this._messagesBox.set_visible(true);
        for (const label of this._msgLabels) {
            label.set_ellipsize(Pango.EllipsizeMode.NONE);
            label.set_lines(-1);
        }
        for (let i = 0; i < this._msgLabels.length; i++) {
            const label = this._msgLabels[i];
            const msg = frame.messages[i];
            label.remove_css_class('aura-msg-left');
            label.remove_css_class('aura-msg-right');
            label.remove_css_class('aura-msg-active');
            label.remove_css_class('aura-msg-upcoming');
            if (!msg) {
                if (label.get_visible()) label.set_visible(false);
                if (label.get_text()) label.set_text('');
                label.set_size_request(-1, -1);
                continue;
            }
            const right = msg.side === 'right';
            label.add_css_class(right ? 'aura-msg-right' : 'aura-msg-left');
            if (msg.active) label.add_css_class('aura-msg-active');
            if (msg.upcoming) label.add_css_class('aura-msg-upcoming');
            label.set_halign(right ? Gtk.Align.END : Gtk.Align.START);
            try {
                label.set_markup(msg.markup);
            } catch (e) {
                label.set_text(msg.text);
                this._warnOnce('markup', 'lyrics markup failed: ' + e);
            }
            label.set_visible(true);
        }
        // Layout depends on the visible window/line, not on which word is lit.
        this._lineKey = String(frame.key ?? '').split('#').slice(0, 2).join('#');
        this._contentShown = true;
        this._box.set_visible(true);
        this._relayout(false);
    }

    _applyFrame(frame) {
        const hasFrame = frame && (frame.prev || frame.curMarkup || frame.next);
        if (!hasFrame) {
            this._hideContent();
            return;
        }
        const newLineKey = String(frame.key ?? '').split('#')[0];
        const full = this._fullRedraw;
        this._fullRedraw = false;
        if (!full && this._contentShown && newLineKey === this._lineKey) {
            // Same line (only word highlight changed): update the active label only.
            let curOk = Boolean(frame.curMarkup);
            if (curOk) {
                try {
                    this._curLabel.set_markup(frame.curMarkup);
                } catch (e) {
                    curOk = false;
                    this._curLabel.set_text('');
                    this._warnOnce('markup', 'lyrics markup failed: ' + e);
                }
            } else {
                this._curLabel.set_text('');
            }
            this._curLabel.set_visible(curOk);
            return;
        }
        this._hideMessages();
        this._curLabel.set_ellipsize(Pango.EllipsizeMode.NONE);
        this._curLabel.set_lines(-1);
        if (frame.prev) {
            this._prevLabel.set_text(frame.prev);
            this._prevLabel.set_visible(true);
        } else {
            this._prevLabel.set_text('');
            this._prevLabel.set_visible(false);
        }
        let curOk = Boolean(frame.curMarkup);
        if (curOk) {
            try {
                this._curLabel.set_markup(frame.curMarkup);
            } catch (e) {
                curOk = false;
                this._curLabel.set_text('');
                this._warnOnce('markup', 'lyrics markup failed: ' + e);
            }
        } else {
            this._curLabel.set_text('');
        }
        this._curLabel.set_visible(curOk);
        if (frame.next) {
            this._nextLabel.set_text(frame.next);
            this._nextLabel.set_visible(true);
        } else {
            this._nextLabel.set_text('');
            this._nextLabel.set_visible(false);
        }
        this._lineKey = String(frame.key ?? '').split('#')[0];
        this._contentShown = true;
        this._box.set_visible(true);
        this._relayout(false);
    }

    _hideContent() {
        if (this._contentShown || this._prevLabel.get_visible() ||
            this._curLabel.get_visible() || this._nextLabel.get_visible() ||
            this._messagesBox.get_visible()) {
            this._prevLabel.set_visible(false);
            this._curLabel.set_visible(false);
            this._nextLabel.set_visible(false);
            this._prevLabel.set_text('');
            this._curLabel.set_text('');
            this._nextLabel.set_text('');
            this._hideMessages();
        }
        this._contentShown = false;
        this._lineKey = '';
        this._layoutSig = null;
        this._fullRedraw = false;
        if (this._box.get_visible()) this._box.set_visible(false);
    }

    // ---- MPRIS polling

    _poll(gen) {
        if (this._destroyed || !this._running || gen !== this._gen) return;
        if (this._mprisBusy) return; // non-overlapping polls
        this._mprisBusy = true;
        const pollStartUs = GLib.get_monotonic_time();
        this._pollMpris(state => {
            if (this._destroyed || !this._running || gen !== this._gen) return;
            this._mprisBusy = false;
            try {
                this._onState(state, pollStartUs);
            } catch (e) {
                this._warnOnce('state', 'lyrics state handling failed: ' + e);
            }
        });
    }

    _pollMpris(done) {
        let finished = false;
        const finish = state => {
            if (finished) return;
            finished = true;
            try {
                done(state);
            } catch (e) {
                this._warnOnce('mpris-cb', 'lyrics MPRIS callback failed: ' + e);
            }
        };
        let bus = null;
        try {
            bus = Gio.DBus.session;
        } catch (e) {
            bus = null;
        }
        if (!bus) {
            finish(null);
            return;
        }
        try {
            bus.call('org.freedesktop.DBus', '/org/freedesktop/DBus', 'org.freedesktop.DBus',
                'ListNames', null, null, Gio.DBusCallFlags.NONE, DBUS_TIMEOUT_MS, null,
                (conn, res) => {
                    let names = [];
                    try {
                        const reply = conn.call_finish(res);
                        const [all] = reply.recursiveUnpack();
                        names = (all || []).filter(n => typeof n === 'string' &&
                            n.startsWith(MPRIS_PREFIX) && !MPRIS_IGNORED.has(n));
                    } catch (e) {
                        finish(null);
                        return;
                    }
                    if (!names.length) {
                        this._lastPlayer = null;
                        finish(null);
                        return;
                    }
                    // Prefer the player that was active last time, then the others.
                    names.sort((a, b) => Number(b === this._lastPlayer) - Number(a === this._lastPlayer));
                    const results = new Array(names.length);
                    let left = names.length;
                    const oneDone = () => {
                        if (--left !== 0) return;
                        const chosen = choosePlayer(results.filter(Boolean), this._lastPlayer);
                        if (chosen) this._lastPlayer = chosen.player;
                        else this._lastPlayer = null;
                        finish(chosen || null);
                    };
                    for (let i = 0; i < names.length; i++) {
                        const name = names[i];
                        try {
                            bus.call(name, PLAYER_PATH, 'org.freedesktop.DBus.Properties', 'GetAll',
                                new GLib.Variant('(s)', [PLAYER_IFACE]), null,
                                Gio.DBusCallFlags.NONE, DBUS_TIMEOUT_MS, null,
                                (conn2, r) => {
                                    try {
                                        const reply = conn2.call_finish(r);
                                        const [props] = reply.recursiveUnpack();
                                        const st = parseMprisProps(name, props);
                                        if (st) results[i] = st;
                                    } catch (e) {
                                        /* player vanished or is not MPRIS-compliant */
                                    }
                                    oneDone();
                                });
                        } catch (e) {
                            oneDone();
                        }
                    }
                });
        } catch (e) {
            finish(null);
        }
    }

    _onState(state, anchorUs) {
        this._state = state;
        this._anchorUs = anchorUs ?? GLib.get_monotonic_time();
        if (!state || !state.title) {
            if (this._trackKey !== '') {
                this._setTrack('', null);
            } else {
                this._frameKey = '';
                this._applyFrame(null);
            }
            return;
        }
        if (state.status === 'Stopped') {
            if (this._frameKey !== '' || this._contentShown) {
                this._frameKey = '';
                this._applyFrame(null);
            }
            return;
        }
        const identity = trackKey({
            artist: state.artist,
            title: state.title,
            album: state.album,
            durationSec: 0,
        });
        // Ignore duration jitter for the same track: update the state but keep the
        // already loaded lyrics/in-flight request instead of restarting the lookup.
        if (identity === this._trackIdentity && this._trackKey !== '') return;
        const key = trackKey({
            artist: state.artist,
            title: state.title,
            album: state.album,
            durationSec: state.durationMs > 0 ? state.durationMs / 1000 : 0,
        });
        this._trackIdentity = identity;
        this._setTrack(key, state);
    }

    _setTrack(key, state) {
        this._trackKey = key;
        if (!key) this._trackIdentity = '';
        this._frameKey = '';
        this._doc = null;
        this._retryUsed = false;
        this._layoutSig = null;
        if (this._retryId) {
            try {
                GLib.Source.remove(this._retryId);
            } catch (e) {
                /* already removed */
            }
            this._retryId = 0;
        }
        this._destroySource(); // cancels in-flight lookups for the previous track
        this._applyFrame(null);
        if (!key || !state) return;
        this._newSource();
        this._requestLyrics(key, state);
    }

    _requestLyrics(key, state) {
        const source = this._source;
        if (!source || this._destroyed || !this._running || key !== this._trackKey || !state) return;
        const gen = this._gen;
        const track = {
            artist: state.artist || '',
            title: state.title || '',
            album: state.album || '',
            durationSec: state.durationMs > 0 ? state.durationMs / 1000 : 0,
        };
        source.lookup(track, (doc, err) => {
            if (this._destroyed || !this._running || gen !== this._gen || key !== this._trackKey)
                return; // track changed (or overlay disabled) meanwhile
            if (doc) {
                this._doc = doc;
                this._frameKey = '';
                this._layoutSig = null;
                this._rerender(false);
                return;
            }
            if (err === 'network' && !this._retryUsed) {
                this._retryUsed = true; // one retry after 6 s for the same track
                this._retryId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, RETRY_MS, () => {
                    this._retryId = 0;
                    if (this._destroyed || !this._running || gen !== this._gen)
                        return GLib.SOURCE_REMOVE;
                    if (this._trackKey === key && this._state)
                        this._requestLyrics(key, this._state);
                    return GLib.SOURCE_REMOVE;
                });
            }
        });
    }

    // ---- playback position and rendering

    _positionMs() {
        const st = this._state;
        if (!st) return 0;
        let pos = numOr(st.positionMs, 0);
        if (st.playing && this._anchorUs > 0) {
            const elapsedMs = (GLib.get_monotonic_time() - this._anchorUs) / 1000;
            if (elapsedMs > 0)
                pos += Math.min(elapsedMs, MAX_EXTRAPOLATE_MS) * (st.rate || 1);
        }
        if (st.durationMs > 0) pos = Math.min(pos, st.durationMs); // keep last line at end
        return Math.max(0, pos);
    }

    _tick() {
        if (this._destroyed || !this._running) return;
        try {
            if (this._layoutDirty) {
                // CSS changes may only be applied after the main loop spins once more;
                // re-measure the font metrics and correct the block placement for a few
                // ticks so a throttled/minimised frame clock cannot leave stale margins.
                this._applyWidthConstraints();
                this._fullRedraw = true;
                this._rerender(true);
                this._relayout(true);
                if (--this._layoutDirtyTicks <= 0) {
                    this._layoutDirty = false;
                    this._layoutDirtyTicks = 0;
                }
            }
            this._rerender(false);
        } catch (e) {
            this._warnOnce('tick', 'lyrics tick failed: ' + e);
        }
    }

    _rerender(force = false) {
        if (this._destroyed || !this._running) return;
        const st = this._state;
        const doc = this._doc;
        if (!st || !st.title || st.status === 'Stopped' || !doc) {
            if (this._frameKey !== '' || this._contentShown) {
                this._frameKey = '';
                this._applyFrame(null);
            }
            return;
        }
        const posMs = this._positionMs() + this._cfg.offset_ms;
        if (this._cfg.style === 'messages') {
            const frame = messageFrame(doc, posMs);
            if (!frame || !frame.messages.length) {
                if (this._frameKey !== '' || this._contentShown) {
                    this._frameKey = '';
                    this._applyFrame(null);
                }
                return;
            }
            const key = `${this._trackKey}#msg#${frame.key}`;
            if (!force && key === this._frameKey) return;
            this._frameKey = key;
            this._applyMessages(frame);
            return;
        }
        const frame = lyricFrame(doc, posMs);
        if (!frame || (!frame.prev && !frame.curMarkup && !frame.next)) {
            if (this._frameKey !== '' || this._contentShown) {
                this._frameKey = '';
                this._applyFrame(null);
            }
            return;
        }
        const key = `${this._trackKey}#${frame.key}`;
        if (!force && key === this._frameKey) return; // nothing changed this tick
        this._frameKey = key;
        this._applyFrame(frame);
    }
}
