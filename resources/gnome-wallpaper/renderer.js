// SPDX-License-Identifier: GPL-3.0-or-later
// Video decoding is isolated from Shell. Stdout carries confirmed telemetry.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Gtk from 'gi://Gtk?version=4.0';
import Gdk from 'gi://Gdk?version=4.0';
import {PROTOCOL} from './policy.js';
import {LyricsOverlay} from './lyrics.js';

const connector = ARGV[0];
// The standalone lyrics toplevel is opt-in so a renderer started by an older
// already-loaded Shell extension keeps the legacy single-window behavior until
// the session reloads the updated extension.
const splitLyricsWindow = ARGV[2] === 'split-lyrics';
const source = Gio.SettingsSchemaSource.new_from_directory(
    ARGV[1], Gio.SettingsSchemaSource.get_default(), false);
const settings = new Gio.Settings({settings_schema: source.lookup('io.github.antwny.aura.wallpaper', true)});
const app = new Gtk.Application({application_id: 'io.github.antwny.aura.wallpaper.renderer',
    flags: Gio.ApplicationFlags.NON_UNIQUE});
let picture, media, pending, pendingTimer = 0, watch = 0, lyrics = null;
let currentPath = '', currentVideo = false, lastTimestamp = -1, lastProgress = 0;
let activePath = '', activeVideo = false;
let recoveries = 0, lastRecovery = 0, failure = '', sequence = 0;
let reportedLyricsVisible = null;

function read(key, fallback) {
    try { return JSON.parse(settings.get_string(key)); } catch { return fallback; }
}
function choice() {
    const outputs = read('state', {}).outputs ?? {};
    return outputs[connector] ?? outputs['*'];
}
function reasons() {
    return read('pause-reasons', {})[connector] ?? (choice()?.paused ? ['manual'] : []);
}
function lyricsPaused(cfg) {
    const state = read('effect-paused', {});
    const forced = Array.isArray(state?.forced) ? state.forced : [];
    const paused = Array.isArray(state?.paused) ? state.paused : [];
    return forced.includes(connector) ||
        (cfg?.auto_pause !== false && paused.includes(connector));
}
function applyLyrics() {
    if (!lyrics) return;
    const raw = read('lyrics', {});
    const cfg = raw && typeof raw === 'object' && !Array.isArray(raw) ? raw : {};
    lyrics.configure({...cfg, paused: lyricsPaused(cfg)});
}
function shouldPlay() { return Boolean(choice()?.path) && reasons().length === 0; }
function report() {
    const lyricsVisible = Boolean(lyrics?.showing);
    reportedLyricsVisible = lyricsVisible;
    print(JSON.stringify({protocol: PROTOCOL, path: activePath, video: activeVideo,
        playing: Boolean(media?.get_playing()) && shouldPlay() && !pending,
        timestamp: media?.get_timestamp() ?? 0, duration: media?.get_duration() ?? 0,
        ready: Boolean(picture?.get_paintable()) && !pending && activePath === currentPath,
        loading: Boolean(pending),
        error: failure, recoveries, lyricsVisible}));
}
function dispose(stream) {
    if (!stream) return;
    for (const id of stream._auraSignals ?? []) stream.disconnect(id);
    stream._auraSignals = [];
    stream.pause();
    stream.clear();
}
function cancelPending() {
    if (pendingTimer) GLib.Source.remove(pendingTimer);
    pendingTimer = 0;
    const old = pending;
    pending = null;
    dispose(old);
}
function playback(stream) {
    if (!stream) return;
    const state = choice();
    stream.set_volume(Math.max(0, Math.min(1, (state?.volume ?? 100) / 100)));
    stream.set_muted(Boolean(state?.mute));
    if (shouldPlay()) stream.play(); else stream.pause();
}
function rewind(stream) {
    if (!shouldPlay() || !stream?.is_seekable() || stream.is_seeking()) return;
    stream.pause();
    stream.seek(0);
    if (!stream.is_seeking()) playback(stream);
    lastProgress = GLib.get_monotonic_time();
    lastTimestamp = -1;
}
function prepareVideo(path) {
    cancelPending();
    const token = ++sequence;
    const next = Gtk.MediaFile.new_for_filename(path);
    pending = next;
    next.set_loop(false);
    next._auraSignals = [
        next.connect('notify::error', () => {
            if (next !== pending && next !== media) return;
            failure = next.get_error()?.message ?? '';
            if (failure) console.error(`Aura media error on ${connector}: ${failure}`);
            report();
        }),
        next.connect('notify::ended', () => {
            if (next === media && next.get_ended()) rewind(next);
        }),
        next.connect('notify::seeking', () => {
            if (next === media && !next.is_seeking()) playback(next);
        }),
        next.connect('notify::prepared', () => {
            if (pending !== next || !next.is_prepared()) return;
            next.set_muted(true);
            next.play();
        }),
    ];
    const started = GLib.get_monotonic_time();
    pendingTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 33, () => {
        if (token !== sequence || pending !== next) { pendingTimer = 0; return GLib.SOURCE_REMOVE; }
        if (next.get_timestamp() > 0 && next.is_prepared()) {
            const previous = media;
            picture.set_paintable(next);
            media = next;
            activePath = path;
            activeVideo = true;
            pending = null;
            pendingTimer = 0;
            dispose(previous);
            lastTimestamp = next.get_timestamp();
            lastProgress = GLib.get_monotonic_time();
            failure = '';
            playback(next);
            report();
            return GLib.SOURCE_REMOVE;
        }
        if (next.get_error() || GLib.get_monotonic_time() - started > 10000000) {
            pendingTimer = 0;
            pending = null;
            failure = next.get_error()?.message ?? 'Timed out waiting for the first video frame';
            dispose(next);
            report();
            return GLib.SOURCE_REMOVE;
        }
        return GLib.SOURCE_CONTINUE;
    });
}
function update() {
    if (!picture) return;
    const state = choice();
    if (!state?.path) { cancelPending(); media?.pause(); return; }
    if (currentPath !== state.path || currentVideo !== Boolean(state.video)) {
        currentPath = state.path;
        currentVideo = Boolean(state.video);
        recoveries = 0;
        failure = '';
        if (currentVideo) prepareVideo(currentPath);
        else {
            cancelPending();
            const previous = media;
            media = null;
            picture.set_file(Gio.File.new_for_path(currentPath));
            activePath = currentPath;
            activeVideo = false;
            dispose(previous);
        }
    }
    picture.set_content_fit(({fill: Gtk.ContentFit.COVER, fit: Gtk.ContentFit.CONTAIN,
        stretch: Gtk.ContentFit.FILL})[state.scaling] ?? Gtk.ContentFit.COVER);
    playback(media);
    lastProgress = GLib.get_monotonic_time();
    report();
}

app.connect('activate', () => {
    const display = Gdk.Display.get_default();
    const monitors = display?.get_monitors();
    let monitor;
    for (let i = 0; i < (monitors?.get_n_items() ?? 0); i++) {
        const item = monitors.get_item(i);
        if (item.get_connector() === connector) { monitor = item; break; }
    }
    const geometry = monitor?.get_geometry();
    const width = geometry?.width ?? 1920;
    const height = geometry?.height ?? 1080;
    if (display) {
        try {
            const provider = new Gtk.CssProvider();
            provider.load_from_string(
                'window.aura-lyrics-window { background-color: transparent; background-image: none; box-shadow: none; }');
            Gtk.StyleContext.add_provider_for_display(display, provider,
                Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION);
        } catch (e) {
            console.warn(`[aura-wallpaper] could not install window CSS: ${e}`);
        }
    }
    picture = new Gtk.Picture({hexpand: true, vexpand: true, can_target: false});
    const window = new Gtk.ApplicationWindow({application: app,
        title: `aura-wallpaper:${connector}`, decorated: false, resizable: false,
        default_width: width, default_height: height});
    lyrics = new LyricsOverlay({width, height});
    let lyricsWindow = null;
    if (splitLyricsWindow) {
        window.set_child(picture);
        // Keep lyrics in their own transparent toplevel so the GNOME Shell
        // component can clone it above the CAVA visualizer layer.
        const lyricsOverlay = new Gtk.Overlay({hexpand: true, vexpand: true, can_target: false});
        lyricsOverlay.set_child(new Gtk.Box({hexpand: true, vexpand: true, can_target: false}));
        lyricsOverlay.add_overlay(lyrics.widget);
        lyricsWindow = new Gtk.ApplicationWindow({application: app,
            title: `aura-lyrics:${connector}`, decorated: false, resizable: false,
            default_width: width, default_height: height});
        lyricsWindow.add_css_class('aura-lyrics-window');
        lyricsWindow.set_child(lyricsOverlay);
    } else {
        const overlay = new Gtk.Overlay({hexpand: true, vexpand: true, can_target: false});
        overlay.set_child(picture);
        overlay.add_overlay(lyrics.widget);
        window.set_child(overlay);
    }
    applyLyrics();
    window.present();
    lyricsWindow?.present();
    settings.connect('changed::state', update);
    settings.connect('changed::pause-reasons', update);
    settings.connect('changed::lyrics', applyLyrics);
    settings.connect('changed::effect-paused', applyLyrics);
    update();
    let ticks = 0;
    watch = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 250, () => {
        const now = GLib.get_monotonic_time();
        if (media && shouldPlay() && !pending) {
            const timestamp = media.get_timestamp();
            if (timestamp !== lastTimestamp) {
                lastTimestamp = timestamp;
                lastProgress = now;
            }
            if (media.get_ended()) rewind(media);
            else if (!media.get_playing() && !media.get_error()) playback(media);
            if (now - lastProgress > 5000000 && now - lastRecovery > 5000000) {
                lastRecovery = now;
                recoveries++;
                console.warn(`Aura stalled stream on ${connector} at ${timestamp}; recovery ${recoveries}`);
                if (recoveries % 2 === 1 && !media.get_error()) rewind(media);
                else prepareVideo(currentPath);
            }
        } else if (currentVideo && failure && !pending && shouldPlay() &&
            now - lastRecovery > Math.min(60000000, 5000000 * 2 ** Math.min(recoveries, 4))) {
            lastRecovery = now;
            recoveries++;
            prepareVideo(currentPath);
        }
        if (++ticks % 4 === 0) report();
        else if (Boolean(lyrics?.showing) !== reportedLyricsVisible) report();
        return GLib.SOURCE_CONTINUE;
    });
});
app.connect('shutdown', () => {
    if (watch) GLib.Source.remove(watch);
    cancelPending();
    picture?.set_paintable(null);
    dispose(media);
    lyrics?.destroy();
    lyrics = null;
});
app.run([]);
