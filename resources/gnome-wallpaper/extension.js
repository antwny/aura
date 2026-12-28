// SPDX-License-Identifier: GPL-3.0-or-later
// Per-workspace background injection and renderer filtering follow the GNOME
// Shell approach used by Hanabi (Jeff Shee and contributors, GPL-3.0-or-later).
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import St from 'gi://St';
import {Extension, InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as Background from 'resource:///org/gnome/shell/ui/background.js';
import * as Workspace from 'resource:///org/gnome/shell/ui/workspace.js';
import * as WorkspaceThumbnail from 'resource:///org/gnome/shell/ui/workspaceThumbnail.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {Spectrum} from './spectrum.js';
import {PROTOCOL, pauseReasons, effectiveReasons} from './policy.js';

export default class AuraWallpaper extends Extension {
    enable() {
        this.active = true;
        this.signals = [];
        this.overrides = new Map();
        this.resumeSerials = new Map();
        this.reasons = {};
        this.scene = '';
        this.settings = this.getSettings('io.github.antwny.aura.wallpaper');
        this.renderers = new Map();
        this.restartTimers = new Map();
        this.restartAttempts = new Map();
        this.pendingMaps = new Map();
        this.windowSignals = new Map();
        this.backgroundLayers = new Map();
        this.backgroundActors = new Set();
        this.backgroundActorSignals = new Map();
        this.pendingBackgrounds = new Map();
        this.backgroundRefreshId = 0;
        this.injectionManager = new InjectionManager();
        this.getAllWindowActors = () => global.get_window_actors();
        this.spectrum = new Spectrum();
        this.indicator = new PanelMenu.Button(0.0, 'Aura');
        this.indicator.add_child(new St.Icon({
            gicon: new Gio.FileIcon({file: Gio.File.new_for_path(`${this.path}/aura.svg`)}),
            style_class: 'system-status-icon'}));
        this.statusItem = new PopupMenu.PopupMenuItem('Aura');
        this.statusItem.setSensitive(false);
        this.indicator.menu.addMenuItem(this.statusItem);
        this.openItem = this.addMenuAction('Abrir Aura', []);
        this.chooseItem = this.addMenuAction('Cambiar fondo', ['switcher']);
        this.indicator.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this.nextItem = this.addMenuAction('Siguiente fondo', ['next']);
        this.pauseItem = this.addMenuAction('Pausar', () =>
            [Object.values(this.reasons).some(r => r.length) ? 'playback-resume' : 'playback-pause']);
        this.muteItem = this.addMenuAction('Silenciar', ['toggle-mute']);
        this.stopItem = this.addMenuAction('Detener fondo', ['stop']);
        this.indicator.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this.quitItem = this.addMenuAction('Salir de Aura', ['quit']);
        Main.panel.addToStatusArea(this.uuid, this.indicator, 0, 'right');
        this.updateIndicatorVisibility();
        this.installShellOverrides();
        this.refreshShellBackgrounds(true);
        this.mapId = global.window_manager.connect_after('map', (_manager, actor) => this.onMap(actor));
        this.workspaceId = global.window_manager.connect('switch-workspace', () => {
            // Each workspace owns its background actor; re-raise its CAVA layer
            // and recompute fullscreen pausing for the newly active workspace.
            this.spectrum?.raise();
            this.restackBackgroundLayers();
            this.updatePause();
        });
        this.monitorsId = Main.layoutManager.connect('monitors-changed', () => this.sync());
        this.settingsId = this.settings.connect('changed::state', () => this.sync());
        this.effectsId = this.settings.connect('changed::effects', () => this.sync());
        this.autoPauseId = this.settings.connect('changed::auto-pause', () => this.updatePause());
        this.lyricsId = this.settings.connect('changed::lyrics', () => this.syncAllLyricsVisibility());
        this.effectPausedId = this.settings.connect('changed::effect-paused',
            () => this.syncAllLyricsVisibility());
        this.fullscreenId = global.display.connect('in-fullscreen-changed', () => this.updatePause());
        this.sessionId = Main.sessionMode.connect('updated', () => this.updatePause());
        this.connectSignal(this.settings, 'changed::policy', () => {
            this.overrides.clear(); this.updateIndicatorVisibility(); this.sync();
        });
        this.connectSignal(this.settings, 'changed::game-pids', () => this.updatePause());
        this.connectSignal(this.settings, 'changed::on-battery', () => this.updatePause());
        this.connectSignal(global.display, 'window-created', (_display, window) => this.trackWindow(window));
        this.connectSignal(Main.overview, 'showing', () => this.updatePause());
        this.connectSignal(Main.overview, 'hidden', () => this.updatePause());
        for (const actor of this.getAllWindowActors()) this.trackWindow(actor.meta_window);
        for (const [name, output] of Object.entries(this.state().outputs ?? {}))
            this.resumeSerials.set(name, output.resume_serial ?? 0);
        this.heartbeat = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 1, () => {
            if (!this.active) return GLib.SOURCE_REMOVE;
            this.updatePause(); this.publishRuntime(); this.updateIndicatorVisibility();
            return GLib.SOURCE_CONTINUE;
        });
        this.pointerTimer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 50, () => {
            if (!this.active) return GLib.SOURCE_REMOVE;
            this.updateDepth();
            return GLib.SOURCE_CONTINUE;
        });
        this.sync();
        this.updatePause();
    }

    disable() {
        this.active = false;
        for (const [object, id] of this.signals) {
            try { object.disconnect(id); } catch { /* Actor or object already destroyed. */ }
        }
        this.signals = [];
        for (const key of ['heartbeat', 'pointerTimer', 'backgroundRefreshId']) {
            if (this[key]) GLib.Source.remove(this[key]);
            this[key] = 0;
        }
        this.settings.disconnect(this.settingsId);
        this.settings.disconnect(this.effectsId);
        this.settings.disconnect(this.autoPauseId);
        this.settings.disconnect(this.lyricsId);
        this.settings.disconnect(this.effectPausedId);
        global.display.disconnect(this.fullscreenId);
        Main.sessionMode.disconnect(this.sessionId);
        Main.layoutManager.disconnect(this.monitorsId);
        global.window_manager.disconnect(this.mapId);
        global.window_manager.disconnect(this.workspaceId);
        for (const entry of this.renderers.values())
            this.stop(entry);
        this.renderers.clear();
        for (const [window, signals] of this.windowSignals) {
            for (const id of signals) {
                try { window.disconnect(id); } catch { /* Window already unmanaged. */ }
            }
        }
        this.windowSignals.clear();
        for (const actor of [...this.pendingBackgrounds.keys()])
            this.cancelBackgroundAttachment(actor);
        for (const [actor, id] of this.backgroundActorSignals) {
            try { actor.disconnect(id); } catch { /* Actor already destroyed. */ }
        }
        this.backgroundActorSignals.clear();
        this.backgroundActors.clear();
        for (const id of this.pendingMaps.values()) GLib.Source.remove(id);
        this.pendingMaps.clear();
        for (const timer of this.restartTimers.values()) GLib.Source.remove(timer);
        this.restartTimers.clear();
        this.spectrum.destroy();
        this.injectionManager.clear();
        for (const [actor, layer] of [...this.backgroundLayers])
            this.releaseBackgroundLayer(actor, layer);
        this.backgroundLayers.clear();
        this.spectrum = null;
        this.settings.set_string('effect-paused', JSON.stringify({paused: [], forced: []}));
        this.settings.set_string('runtime', JSON.stringify({protocol: PROTOCOL, active: false}));
        this.indicator.destroy();
        this.indicator = null;
        this.settings = null;
    }

    addMenuAction(label, args) {
        const item = new PopupMenu.PopupMenuItem(label);
        item.connect('activate', () => {
            try {
                const configured = this.read('policy').launcher;
                const binary = typeof configured === 'string' &&
                    GLib.file_test(configured, GLib.FileTest.IS_REGULAR) ? configured :
                    GLib.find_program_in_path('aura') ??
                    GLib.build_filenamev([GLib.get_home_dir(), '.local/bin/aura-appimage']);
                const command = typeof args === 'function' ? args() : args;
                const process = Gio.Subprocess.new([binary, ...command], Gio.SubprocessFlags.NONE);
                process.wait_check_async(null, (child, result) => {
                    try { child.wait_check_finish(result); }
                    catch (error) { Main.notifyError('Aura', String(error)); }
                });
            } catch (error) {
                logError(error, `Aura menu action failed: ${label}`);
                Main.notifyError('Aura', String(error));
            }
        });
        this.indicator.menu.addMenuItem(item);
        return item;
    }

    updateIndicatorVisibility() {
        const pid = this.read('policy').aura_pid;
        this.indicator.visible = Number.isInteger(pid) && pid > 0 &&
            GLib.file_test(`/proc/${pid}`, GLib.FileTest.IS_DIR);
    }

    state() {
        try { return JSON.parse(this.settings.get_string('state')); }
        catch { return {}; }
    }

    isRendererWindow(window) {
        if (!window) return false;
        // Some Shell workspace hooks pass a MetaWindowActor rather than its
        // MetaWindow. In particular this is MetaWindowActorWayland on Wayland.
        // Normalize it here so every override can use the same safe predicate.
        if (typeof window.get_meta_window === 'function') {
            try { window = window.get_meta_window(); } catch { return false; }
        }
        if (!window || typeof window.get_wm_class !== 'function') return false;
        for (const entry of this.renderers.values()) {
            if (entry.client?.owns_window(window) || entry.previous?.client?.owns_window(window)) return true;
        }
        return window.get_wm_class?.() === 'io.github.antwny.aura.wallpaper.renderer';
    }

    installShellOverrides() {
        const extension = this;
        this.injectionManager.overrideMethod(
            Background.BackgroundManager.prototype,
            '_createBackgroundActor',
            original => function (...args) {
                const actor = original.apply(this, args);
                extension.trackWorkspaceBackground(actor);
                return actor;
            }
        );
        this.injectionManager.overrideMethod(Shell.Global.prototype, 'get_window_actors', original => {
            extension.getAllWindowActors = () => original.call(global);
            return function (...args) {
                return original.apply(this, args).filter(actor =>
                    !extension.isRendererWindow(actor.get_meta_window?.()));
            };
        });
        this.injectionManager.overrideMethod(Workspace.Workspace.prototype, '_isOverviewWindow', original =>
            function (window, ...args) {
                return extension.isRendererWindow(window) ? false : original.call(this, window, ...args);
            }
        );
        this.injectionManager.overrideMethod(WorkspaceThumbnail.WorkspaceThumbnail.prototype,
            '_isOverviewWindow', original => function (window, ...args) {
                return extension.isRendererWindow(window) ? false : original.call(this, window, ...args);
            }
        );
        this.injectionManager.overrideMethod(Meta.Display.prototype, 'get_tab_list', original =>
            function (...args) {
                return original.apply(this, args).filter(window => !extension.isRendererWindow(window));
            }
        );
        this.injectionManager.overrideMethod(Shell.WindowTracker.prototype, 'get_window_app', original =>
            function (window, ...args) {
                return extension.isRendererWindow(window) ? null : original.call(this, window, ...args);
            }
        );
        this.injectionManager.overrideMethod(Shell.App.prototype, 'get_windows', original =>
            function (...args) {
                return original.apply(this, args).filter(window => !extension.isRendererWindow(window));
            }
        );
        this.injectionManager.overrideMethod(Shell.App.prototype, 'get_n_windows', () =>
            function () { return this.get_windows().length; }
        );
        this.injectionManager.overrideMethod(Shell.AppSystem.prototype, 'get_running', original =>
            function (...args) {
                return original.apply(this, args).filter(app => app.get_n_windows() > 0);
            }
        );
    }

    attachWorkspaceBackground(backgroundActor) {
        const existing = this.backgroundLayers.get(backgroundActor);
        if (!backgroundActor.get_stage?.() || !backgroundActor.has_allocation?.() ||
            backgroundActor.width <= 0 || backgroundActor.height <= 0) {
            this.deferBackgroundAttachment(backgroundActor);
            return;
        }
        const monitorIndex = backgroundActor.monitor;
        const manager = global.backend.get_monitor_manager();
        // Background actors use the logical monitor index. Mutter's physical
        // monitor array can have a different order, so resolve by connector.
        const physical = manager.get_monitors().find(item =>
            manager.get_monitor_for_connector(item.get_connector()) === monitorIndex);
        const monitor = Main.layoutManager.monitors[monitorIndex];
        const name = physical?.get_connector();
        const output = this.state().outputs?.[name] ?? this.state().outputs?.['*'];
        const candidate = this.renderers.get(name);
        const entry = candidate?.actor ? candidate : candidate?.previous;
        if (!name || !output?.path || !monitor || !entry?.actor) {
            if (existing) this.releaseBackgroundLayer(backgroundActor, existing);
            return;
        }
        if (existing?.entry === entry) {
            this.resizeBackgroundLayer(backgroundActor, existing);
            this.syncLyricsClone(backgroundActor, existing);
            return;
        }
        if (existing) this.releaseBackgroundLayer(backgroundActor, existing);

        const width = Math.round(backgroundActor.width);
        const height = Math.round(backgroundActor.height);
        const container = new St.Widget({
            layout_manager: new Clutter.BinLayout(),
            reactive: false,
            width,
            height,
        });
        container.set_position(0, 0);
        const clone = new Clutter.Clone({source: entry.actor, width, height, reactive: false});
        container.add_child(clone);
        backgroundActor.add_child(container);
        backgroundActor.set_child_above_sibling(container, null);
        // Follow the Shell actor's allocation. Do not replace its layout
        // manager: other extensions and Mutter own WorkspaceBackground layout.
        const layer = {entry, container, clone, lyricsClone: null, name, sizeIds: [],
            width, height};
        const sizeIds = [
            backgroundActor.connect('notify::width', () => this.resizeBackgroundLayer(backgroundActor, layer)),
            backgroundActor.connect('notify::height', () => this.resizeBackgroundLayer(backgroundActor, layer)),
        ];
        layer.sizeIds = sizeIds;
        this.backgroundLayers.set(backgroundActor, layer);
        this.resizeBackgroundLayer(backgroundActor, layer);
        this.spectrum.attachBackground(name, monitor, container);
        this.syncLyricsClone(backgroundActor, layer);
    }

    isDesktopBackground(backgroundActor) {
        const bgGroup = Main.layoutManager._backgroundGroup;
        if (!bgGroup) return true;
        for (let actor = backgroundActor; actor; actor = actor.get_parent?.()) {
            if (actor === bgGroup) return true;
        }
        return false;
    }

    trackWorkspaceBackground(backgroundActor) {
        // Only the desktop background group: attaching the renderer clone to the
        // overview WorkspaceBackground actors breaks the GNOME 51 overview allocation.
        if (!this.isDesktopBackground(backgroundActor)) return;
        if (this.backgroundActors.has(backgroundActor)) return;
        this.backgroundActors.add(backgroundActor);
        const destroyId = backgroundActor.connect('destroy', () => {
            this.cancelBackgroundAttachment(backgroundActor);
            this.backgroundActors.delete(backgroundActor);
            this.backgroundActorSignals.delete(backgroundActor);
            const layer = this.backgroundLayers.get(backgroundActor);
            if (layer) this.releaseBackgroundLayer(backgroundActor, layer, false);
        });
        this.backgroundActorSignals.set(backgroundActor, destroyId);
        this.deferBackgroundAttachment(backgroundActor);
    }

    deferBackgroundAttachment(backgroundActor) {
        if (!this.active || this.pendingBackgrounds.has(backgroundActor)) return;
        const pending = {signals: []};
        const tryAttach = () => {
            if (!this.active || !this.backgroundActors.has(backgroundActor)) {
                this.cancelBackgroundAttachment(backgroundActor);
                return;
            }
            if (backgroundActor.get_stage?.() && backgroundActor.has_allocation?.() &&
                backgroundActor.width > 0 && backgroundActor.height > 0) {
                this.cancelBackgroundAttachment(backgroundActor);
                this.attachWorkspaceBackground(backgroundActor);
            }
        };
        this.pendingBackgrounds.set(backgroundActor, pending);
        // GNOME may create the actor before it receives a stage allocation.
        // Retry on allocation and mapping changes instead of polling for a
        // fixed interval and permanently missing slow multi-monitor startup.
        for (const signal of ['notify::allocation', 'notify::width', 'notify::height', 'notify::mapped']) {
            try { pending.signals.push(backgroundActor.connect(signal, tryAttach)); }
            catch { /* Older Shell actors may not expose every notification. */ }
        }
        tryAttach();
    }

    cancelBackgroundAttachment(backgroundActor) {
        const pending = this.pendingBackgrounds.get(backgroundActor);
        if (!pending) return;
        this.pendingBackgrounds.delete(backgroundActor);
        for (const id of pending.signals) {
            try { backgroundActor.disconnect(id); } catch { /* Actor already destroyed. */ }
        }
    }

    releaseBackgroundLayer(backgroundActor, layer, destroyContainer = true) {
        if (!layer) return;
        for (const id of layer.sizeIds ?? []) {
            try { backgroundActor.disconnect(id); } catch { /* Actor already destroyed. */ }
        }
        layer.sizeIds = [];
        this.spectrum?.detachBackground(layer.container);
        if (destroyContainer && layer.lyricsClone) layer.lyricsClone.destroy();
        layer.lyricsClone = null;
        if (destroyContainer) layer.container?.destroy();
        if (this.backgroundLayers.get(backgroundActor) === layer)
            this.backgroundLayers.delete(backgroundActor);
    }

    resizeBackgroundLayer(backgroundActor, layer) {
        if (!layer?.container || !layer?.clone)
            return;
        const width = Math.round(backgroundActor.width);
        const height = Math.round(backgroundActor.height);
        if (width <= 0 || height <= 0)
            return;
        layer.width = width;
        layer.height = height;
        layer.container.set_size(width, height);
        layer.clone.set_size(width, height);
        layer.lyricsClone?.set_size(width, height);
    }

    lyricsAllowed(entry) {
        if (!entry) return false;
        const cfg = this.read('lyrics', {});
        if (!cfg || typeof cfg !== 'object' || !cfg.enabled) return false;
        const state = this.read('effect-paused', {});
        const forced = Array.isArray(state?.forced) ? state.forced : [];
        const paused = Array.isArray(state?.paused) ? state.paused : [];
        if (forced.includes(entry.name)) return false;
        if (cfg.auto_pause !== false && paused.includes(entry.name)) return false;
        // The renderer reports whether there is a lyric frame on screen. A
        // minimized transparent toplevel may keep its last buffer in the
        // compositor, so the background clone must be hidden explicitly when
        // lyrics pause or disappear instead of relying on the source repaint.
        if (entry.status?.lyricsVisible === false) return false;
        return true;
    }

    syncLyricsVisibility(entry) {
        for (const layer of this.backgroundLayers.values()) {
            if (layer.entry !== entry || !layer.lyricsClone) continue;
            layer.lyricsClone.visible = this.lyricsAllowed(entry);
        }
    }

    syncAllLyricsVisibility() {
        for (const layer of this.backgroundLayers.values()) {
            if (layer.lyricsClone) layer.lyricsClone.visible = this.lyricsAllowed(layer.entry);
        }
    }

    syncLyricsClone(backgroundActor, layer) {
        if (!layer?.container) return;
        const actor = layer.entry?.lyricsActor;
        if (actor) {
            const width = layer.width ?? Math.round(backgroundActor.width);
            const height = layer.height ?? Math.round(backgroundActor.height);
            if (!layer.lyricsClone) {
                layer.lyricsClone = new Clutter.Clone({source: actor, width, height, reactive: false});
                layer.container.add_child(layer.lyricsClone);
            } else {
                layer.lyricsClone.set_source(actor);
                layer.lyricsClone.set_size(width, height);
            }
            layer.lyricsClone.visible = this.lyricsAllowed(layer.entry);
        } else if (layer.lyricsClone) {
            layer.lyricsClone.destroy();
            layer.lyricsClone = null;
        }
        this.stackBackgroundLayer(layer);
    }

    stackBackgroundLayer(layer) {
        if (layer?.lyricsClone && layer.lyricsClone.get_parent?.() === layer.container)
            layer.container.set_child_above_sibling(layer.lyricsClone, null);
    }

    restackBackgroundLayers() {
        for (const layer of this.backgroundLayers.values())
            this.stackBackgroundLayer(layer);
    }

    syncEntryLayers(entry) {
        for (const [backgroundActor, layer] of this.backgroundLayers) {
            if (layer.entry !== entry) continue;
            if (entry.actor) layer.clone.set_source(entry.actor);
            this.resizeBackgroundLayer(backgroundActor, layer);
            this.syncLyricsClone(backgroundActor, layer);
        }
    }

    refreshShellBackgrounds(initial = false) {
        if (!this.active || this.backgroundRefreshId)
            return;
        this.backgroundRefreshId = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
            this.backgroundRefreshId = 0;
            if (!this.active) return GLib.SOURCE_REMOVE;
            if (initial) {
                // Shell creates its desktop BackgroundManagers before enabling
                // extensions. Track their existing actors directly; rebuilding
                // them here races Shell startup and repeatedly invalidates
                // stage allocations (GNOME 51 issue #35).
                for (const manager of Main.layoutManager._bgManagers ?? []) {
                    if (manager.backgroundActor)
                        this.trackWorkspaceBackground(manager.backgroundActor);
                }
            }
            for (const actor of this.backgroundActors)
                this.deferBackgroundAttachment(actor);
            return GLib.SOURCE_REMOVE;
        });
    }

    read(key, fallback = {}) {
        try { return JSON.parse(this.settings.get_string(key)); } catch { return fallback; }
    }

    connectSignal(object, signal, callback) {
        this.signals.push([object, object.connect(signal, callback)]);
    }

    trackWindow(window) {
        if (!window || this.windowSignals.has(window)) return;
        const ids = [];
        const update = () => this.updatePause();
        for (const signal of ['position-changed', 'size-changed', 'workspace-changed',
            'notify::minimized', 'notify::fullscreen', 'notify::title'])
            ids.push(window.connect(signal, update));
        ids.push(window.connect('unmanaged', () => {
            for (const id of ids) { try { window.disconnect(id); } catch { /* unmanaged */ } }
            this.windowSignals.delete(window);
            this.updatePause();
        }));
        this.windowSignals.set(window, ids);
    }

    updatePause() {
        if (!this.active) return;
        const policy = this.read('policy');
        const state = this.state().outputs ?? {};
        const workspace = global.workspace_manager.get_active_workspace();
        const windows = workspace.list_windows().map(window => ({
            pid: window.get_pid(), monitor: window.get_monitor(),
            own: this.isRendererWindow(window) || (window.get_wm_class() === 'io.github.antwny.aura' && window.is_fullscreen()),
            minimized: window.minimized, visible: window.showing_on_its_workspace() && !window.skip_taskbar,
            fullscreen: window.is_fullscreen(),
            maximized: window.get_maximize_flags() === Meta.MaximizeFlags.BOTH,
            rect: window.get_frame_rect(),
        }));
        const scene = JSON.stringify([workspace.index(), Main.overview.visible,
            windows.filter(window => !window.own)]);
        if (scene !== this.scene) { this.scene = scene; this.overrides.clear(); }
        const manager = global.backend.get_monitor_manager();
        const reasons = {}, effectPaused = new Set(), forced = new Set();
        for (const physical of manager.get_monitors()) {
            const name = physical.get_connector();
            const index = manager.get_monitor_for_connector(name);
            const monitor = Main.layoutManager.monitors[index];
            if (!monitor) continue;
            const output = state[name] ?? state['*'];
            if (!output) continue;
            const serial = output.resume_serial ?? 0;
            const previous = this.resumeSerials.get(name) ?? this.resumeSerials.get('*') ?? serial;
            if (serial !== previous) this.overrides.set(name, true);
            this.resumeSerials.set(name, serial);
            const context = {locked: Main.sessionMode.isLocked || Main.sessionMode.currentMode === 'unlock-dialog',
                overview: Main.overview.visible, gamePids: this.read('game-pids', []),
                onBattery: this.settings.get_boolean('on-battery')};
            const automatic = pauseReasons(policy, {...monitor, index}, windows, context);
            reasons[name] = effectiveReasons(automatic, Boolean(output.paused), this.overrides.has(name));
            const effects = pauseReasons({...policy, auto_pause: true}, {...monitor, index}, windows, context);
            if (effects.length) effectPaused.add(name);
            if (context.locked || (policy.pause_on_battery && context.onBattery)) forced.add(name);
        }
        const encoded = JSON.stringify(reasons);
        if (this.settings.get_string('pause-reasons') !== encoded) {
            console.log(`Aura playback reasons: ${encoded}`);
            this.settings.set_string('pause-reasons', encoded);
        }
        this.reasons = reasons;
        this.effectPaused = effectPaused;
        this.forcedPaused = forced;
        const paused = JSON.stringify(Object.keys(reasons).filter(name => reasons[name].length));
        if (this.settings.get_string('paused-monitors') !== paused)
            this.settings.set_string('paused-monitors', paused);
        const effectState = JSON.stringify({
            paused: [...effectPaused].sort(),
            forced: [...forced].sort(),
        });
        if (this.settings.get_string('effect-paused') !== effectState)
            this.settings.set_string('effect-paused', effectState);
        this.spectrum?.setShellPaused(effectPaused, forced);
        this.updateMenu();
    }

    updateMenu() {
        const lang = this.read('policy').language ?? 'en';
        const es = lang === 'es', fr = lang === 'fr';
        const labels = es ? ['Abrir Aura', 'Cambiar fondo', 'Siguiente fondo', 'Detener fondo'] :
            fr ? ['Ouvrir Aura', 'Choisir un fond', 'Fond suivant', 'Arrêter le fond'] :
                ['Open Aura', 'Choose wallpaper', 'Next wallpaper', 'Stop wallpaper'];
        [this.openItem, this.chooseItem, this.nextItem, this.stopItem].forEach((item, i) => item.label.text = labels[i]);
        const outputs = Object.values(this.state().outputs ?? {});
        const paused = Object.values(this.reasons).some(value => value.length);
        this.pauseItem.label.text = paused ? (es ? 'Reanudar' : fr ? 'Reprendre' : 'Resume') :
            (es ? 'Pausar' : fr ? 'Mettre en pause' : 'Pause');
        const muted = outputs.every(output => output.mute);
        this.muteItem.label.text = muted ? (es ? 'Activar sonido' : fr ? 'Activer le son' : 'Unmute') :
            (es ? 'Silenciar' : fr ? 'Couper le son' : 'Mute');
        this.pauseItem.setSensitive(outputs.some(output => output.video));
        this.muteItem.setSensitive(outputs.some(output => output.video));
        this.stopItem.setSensitive(outputs.length > 0);
        this.nextItem.setSensitive(outputs.length > 0);
        this.quitItem.label.text = es ? 'Salir de Aura' : fr ? 'Quitter Aura' : 'Quit Aura';
        const names = {manual: es ? 'manual' : 'manual', locked: es ? 'sesión bloqueada' : 'locked session',
            battery: es ? 'batería' : 'battery', game: es ? 'juego visible' : 'visible game',
            occluded: es ? 'ventana superpuesta' : 'covering window'};
        const why = [...new Set(Object.values(this.reasons).flat())].map(r => names[r] ?? r).join(', ');
        const error = [...this.renderers.values()].find(entry => entry.status?.error)?.status.error;
        this.statusItem.label.text = error ? `Aura: ${error}` : paused ? `${es ? 'Pausado' : 'Paused'}: ${why}` :
            outputs.length ? (es ? 'Reproduciendo' : 'Playing') : (es ? 'Sin fondo activo' : 'No active wallpaper');
    }

    publishRuntime() {
        if (!this.active) return;
        const outputs = {};
        for (const [name, entry] of this.renderers)
            outputs[name] = {...entry.status, ready: Boolean(entry.actor) && Boolean(entry.status?.ready),
                reasons: this.reasons[name] ?? [], received: entry.received ?? 0, kind: entry.kind};
        this.settings.set_string('runtime', JSON.stringify({protocol: PROTOCOL, active: true,
            version: this.metadata.version, outputs, cava: this.spectrum?.status ?? 'disabled'}));
    }

    updateDepth() {
        const [x, y] = global.get_pointer();
        for (const entry of this.renderers.values()) {
            if (entry.kind !== 'depth' || !entry.input || entry.writing) continue;
            const config = this.read('effects').outputs?.find(output => output.name === entry.name)?.parallax;
            if (!config) continue;
            const m = entry.monitor;
            const cursor = x >= m.x && x < m.x + m.width && y >= m.y && y < m.y + m.height
                ? [2 * (x - m.x) / m.width - 1, 2 * (y - m.y) / m.height - 1] : [0, 0];
            const paused = this.forcedPaused?.has(entry.name) ||
                (config.auto_pause && this.effectPaused?.has(entry.name));
            const control = JSON.stringify({paused_outputs: paused ? [entry.name] : [], cursor,
                strength: config.strength}) + '\n';
            if (control === entry.lastControl) continue;
            entry.writing = true;
            entry.input.write_all_async(new TextEncoder().encode(control), GLib.PRIORITY_DEFAULT,
                entry.cancel, (stream, result) => {
                    entry.writing = false;
                    try { stream.write_all_finish(result); entry.lastControl = control; }
                    catch (error) { if (!entry.stopping) console.warn(`Aura depth control: ${error}`); }
                });
        }
    }

    sync() {
        if (!this.active) return;
        const outputs = this.state().outputs ?? {};
        const effects = this.read('effects').outputs ?? [];
        const wanted = new Set(), monitors = new Map();
        const manager = global.backend.get_monitor_manager();
        const policy = this.read('policy');
        for (const physical of manager.get_monitors()) {
            const name = physical.get_connector();
            const index = manager.get_monitor_for_connector(name);
            const monitor = Main.layoutManager.monitors[index];
            if (!monitor) continue;
            monitors.set(name, monitor);
            const choice = outputs[name] ?? outputs['*'];
            if (!choice?.path) continue;
            wanted.add(name);
            const parallax = effects.find(output => output.name === name)?.parallax;
            const depth = !choice.video && parallax?.image === choice.path ? parallax : null;
            const signature = JSON.stringify([monitor.x, monitor.y, monitor.width, monitor.height,
                physical.get_scale?.() ?? 1, depth?.image, depth?.depth, policy.hwdec, policy.gpu_preference]);
            const old = this.renderers.get(name);
            if (old?.signature === signature) continue;
            if (this.restartTimers.has(name)) continue;
            try {
                const entry = this.start(name, monitor, depth, signature);
                entry.previous = old?.actor ? old : old?.previous;
                if (old && old !== entry.previous) this.stop(old);
                this.renderers.set(name, entry);
            } catch (error) {
                console.error(`Aura could not start ${name}: ${error}`);
                this.retry(name);
            }
        }
        for (const [name, entry] of this.renderers) {
            if (!wanted.has(name)) {
                this.renderers.delete(name);
                this.stop(entry);
            }
        }
        for (const [name, timer] of this.restartTimers) {
            if (!wanted.has(name)) { GLib.Source.remove(timer); this.restartTimers.delete(name); }
        }
        this.spectrum.sync(this.read('effects'), monitors);
        this.restackBackgroundLayers();
        this.updatePause();
    }

    retry(name) {
        if (!this.active || this.restartTimers.has(name)) return;
        const attempts = (this.restartAttempts.get(name) ?? 0) + 1;
        this.restartAttempts.set(name, attempts);
        const delay = Math.min(30000, 1000 * 2 ** Math.min(attempts - 1, 5));
        this.restartTimers.set(name, GLib.timeout_add(GLib.PRIORITY_DEFAULT, delay, () => {
            this.restartTimers.delete(name);
            if (this.active) this.sync();
            return GLib.SOURCE_REMOVE;
        }));
    }

    start(name, monitor, depth, signature) {
        const policy = this.read('policy');
        const launcher = new Gio.SubprocessLauncher({flags: Gio.SubprocessFlags.STDOUT_PIPE |
            (depth ? Gio.SubprocessFlags.STDIN_PIPE : Gio.SubprocessFlags.NONE)});
        if (policy.gpu_preference === 'discrete') launcher.setenv('DRI_PRIME', '1', true);
        else if (policy.gpu_preference === 'integrated') launcher.setenv('DRI_PRIME', '0', true);
        const va = ['vah264dec', 'vahevcdec', 'vavp9dec', 'vaav1dec', 'vaapih264dec', 'vaapih265dec'];
        const nv = ['nvh264dec', 'nvh265dec', 'nvvp9dec', 'nvav1dec'];
        if (policy.hwdec === 'no') launcher.setenv('GST_PLUGIN_FEATURE_RANK',
            [...va, ...nv].map(n => `${n}:0`).join(','), true);
        else if (policy.hwdec === 'vaapi' || policy.hwdec === 'nvdec') launcher.setenv('GST_PLUGIN_FEATURE_RANK',
            (policy.hwdec === 'vaapi' ? va : nv).map(n => `${n}:300`).join(','), true);
        let configPath = null;
        let args = ['gjs', '-m', `${this.path}/renderer.js`, name, `${this.path}/schemas`, 'split-lyrics'];
        if (depth) {
            configPath = `${GLib.get_user_runtime_dir()}/aura-depth-gnome-${GLib.uuid_string_random()}.json`;
            GLib.file_set_contents(configPath, JSON.stringify({outputs: [{name, parallax: depth}]}));
            const binary = policy.effects_binary ?? GLib.find_program_in_path('aura-effects') ??
                `${GLib.get_home_dir()}/.local/bin/aura-effects`;
            args = policy.effects_appimage
                ? [binary, '--appimage-helper', 'aura-effects', '--gnome', '--config', configPath, '--control-stdin']
                : [binary, '--gnome', '--config', configPath, '--control-stdin'];
        }
        let client;
        try { client = Meta.WaylandClient.new_subprocess(global.context, launcher, args); }
        catch (error) { if (configPath) GLib.unlink(configPath); throw error; }
        const process = client.get_subprocess();
        const entry = {name, monitor, signature, kind: depth ? 'depth' : 'media', client, process,
            actor: null, window: null, lyricsActor: null, lyricsWindow: null,
            windows: new Map(), titleSignals: new Map(),
            configPath, cancel: new Gio.Cancellable(),
            input: depth ? process.get_stdin_pipe() : null, born: GLib.get_monotonic_time(), status: {ready: false}};
        entry.stream = new Gio.DataInputStream({base_stream: process.get_stdout_pipe()});
        this.readStatus(entry);
        process.wait_async(null, (object, result) => {
            try { object.wait_finish(result); } catch (error) { if (!entry.stopping) console.warn(String(error)); }
            if (entry.configPath) { GLib.unlink(entry.configPath); entry.configPath = null; }
            if (!this.active || entry.stopping || this.renderers.get(name) !== entry) return;
            entry.cancel.cancel();
            if (entry.previous?.actor) this.renderers.set(name, entry.previous);
            else this.renderers.delete(name);
            if (GLib.get_monotonic_time() - entry.born > 30000000) this.restartAttempts.delete(name);
            this.refreshShellBackgrounds();
            this.retry(name);
        });
        return entry;
    }

    readStatus(entry) {
        entry.stream.read_line_async(GLib.PRIORITY_DEFAULT, entry.cancel, (stream, result) => {
            if (!this.active || entry.stopping) return;
            try {
                const [line] = stream.read_line_finish_utf8(result);
                if (line === null) return;
                try {
                    const status = JSON.parse(line);
                    if (status.protocol === PROTOCOL) {
                        entry.status = status;
                        entry.received = GLib.get_monotonic_time() / 1000000;
                        this.syncLyricsVisibility(entry);
                    }
                } catch { /* Renderer diagnostics belong on stderr. */ }
                this.readStatus(entry);
            } catch (error) { if (!entry.cancel.is_cancelled()) console.warn(String(error)); }
        });
    }

    stop(entry) {
        if (!entry || entry.stopping) return;
        entry.stopping = true;
        entry.cancel?.cancel();
        if (entry.previous) { this.stop(entry.previous); entry.previous = null; }
        const pending = this.pendingMaps.get(entry);
        if (pending) { GLib.Source.remove(pending); this.pendingMaps.delete(entry); }
        for (const [window, id] of entry.titleSignals ?? []) {
            try { window.disconnect(id); } catch { /* Window already unmanaged. */ }
        }
        entry.titleSignals?.clear();
        entry.windows?.clear();
        entry.actor = null;
        entry.window = null;
        entry.lyricsActor = null;
        entry.lyricsWindow = null;
        entry.process?.force_exit();
        if (entry.configPath) { GLib.unlink(entry.configPath); entry.configPath = null; }
        if (this.active) this.refreshShellBackgrounds();
    }

    rendererWindowRole(window) {
        const title = String(window.get_title?.() ?? '');
        if (title.startsWith('aura-lyrics:')) return 'lyrics';
        if (title.startsWith('aura-wallpaper:')) return 'media';
        return null;
    }

    reconcileEntryWindows(entry) {
        if (!entry?.windows) return false;
        let mediaWindow = null, mediaActor = null;
        let lyricsWindow = null, lyricsActor = null;
        for (const [window, actor] of entry.windows) {
            // Wayland may emit map before the title has reached mutter. Do not
            // classify an untitled window as the media window: doing so would
            // leave the real lyrics toplevel unminimized on its original
            // workspace and without a clone on the others.
            let role = this.rendererWindowRole(window);
            if (!role) {
                if (entry.window === window) role = 'media';
                else if (entry.lyricsWindow === window) role = 'lyrics';
            }
            if (role === 'media') {
                mediaWindow = window;
                mediaActor = actor;
            } else if (role === 'lyrics') {
                lyricsWindow = window;
                lyricsActor = actor;
            }
        }
        let changed = false;
        if (entry.window !== mediaWindow || entry.actor !== mediaActor) {
            entry.window = mediaWindow;
            entry.actor = mediaActor;
            changed = true;
        }
        if (entry.lyricsWindow !== lyricsWindow || entry.lyricsActor !== lyricsActor) {
            entry.lyricsWindow = lyricsWindow;
            entry.lyricsActor = lyricsActor;
            changed = true;
        }
        return changed;
    }

    onMap(actor) {
        if (!this.active) return;
        const window = actor.get_meta_window();
        if (!window) return;
        for (const entry of this.renderers.values()) {
            if (!entry.client.owns_window(window)) continue;
            entry.windows.set(window, actor);
            if (!entry.titleSignals.has(window)) {
                const id = window.connect('notify::title', () => {
                    if (!this.active || entry.stopping) return;
                    if (this.reconcileEntryWindows(entry)) {
                        this.syncEntryLayers(entry);
                        this.refreshShellBackgrounds();
                    }
                });
                entry.titleSignals.set(window, id);
            }
            window.move_frame(true, entry.monitor.x, entry.monitor.y);
            this.reconcileEntryWindows(entry);
            this.syncEntryLayers(entry);
            if (!this.pendingMaps.has(entry)) {
                const source = GLib.idle_add(GLib.PRIORITY_DEFAULT_IDLE, () => {
                    this.pendingMaps.delete(entry);
                    if (!this.active || entry.stopping || this.renderers.get(entry.name) !== entry) return GLib.SOURCE_REMOVE;
                    const changed = this.reconcileEntryWindows(entry);
                    // Both toplevels are implementation details: minimize every
                    // owned window so a still-unclassified transparent lyrics
                    // window can never leak onto a single workspace.
                    for (const owned of [...entry.windows.keys()]) owned.minimize();
                    if (changed) this.syncEntryLayers(entry);
                    if (entry.actor && entry.previous) {
                        const previous = entry.previous;
                        entry.previous = null;
                        this.stop(previous);
                    }
                    this.refreshShellBackgrounds();
                    return GLib.SOURCE_REMOVE;
                });
                this.pendingMaps.set(entry, source);
            }
            this.trackWindow(window);
            this.updatePause();
            return;
        }
    }
}
