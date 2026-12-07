// SPDX-License-Identifier: GPL-3.0-or-later
// Draw one CAVA layer inside every GNOME workspace background actor.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';

export class Spectrum {
    constructor() {
        this.configs = new Map();
        this.layers = new Map();
        this.levels = [];
        this.process = null;
        this.stream = null;
        this.cancellable = null;
        this.configPath = null;
        this.shellPaused = new Set();
        this.forcedPaused = new Set();
        this.suspended = false;
        this.status = 'disabled';
        this.destroyed = false;
        this.retryTimer = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 5, () => {
            if (this.destroyed) return GLib.SOURCE_REMOVE;
            if (this.configs.size && !this.process) this.startCava();
            this.updateVisibility();
            return GLib.SOURCE_CONTINUE;
        });
    }

    sync(effects, monitors) {
        const configs = new Map();
        for (const output of effects.outputs ?? []) {
            const monitor = monitors.get(output.name);
            const spectrum = output.spectrum;
            if (!monitor || !spectrum) continue;
            configs.set(output.name, {...spectrum, paused: Boolean(output.paused)});
        }
        this.configs = configs;
        for (const [parent, entry] of [...this.layers]) {
            const config = configs.get(entry.name);
            const monitor = monitors.get(entry.name);
            if (!config || !monitor) {
                this.detachBackground(parent);
                continue;
            }
            if (entry.width === monitor.width && entry.height === monitor.height &&
                JSON.stringify(entry.config) === JSON.stringify(config)) continue;
            this.detachBackground(parent);
            this.attachBackground(entry.name, monitor, parent);
        }
        if (this.configs.size && !this.process) this.startCava();
        if (!this.configs.size && this.process) this.stopCava();
        this.updateVisibility();
        this.raise();
    }

    attachBackground(name, monitor, parent) {
        const config = this.configs.get(name);
        if (!config) return;
        const previous = this.layers.get(parent);
        if (previous && previous.name === name && previous.width === monitor.width &&
            previous.height === monitor.height && JSON.stringify(previous.config) === JSON.stringify(config))
            return;
        if (previous) this.detachBackground(parent);
        const area = this.makeActor(monitor, config);
        parent.add_child(area);
        this.layers.set(parent, {name, monitor, parent, area, config,
            width: monitor.width, height: monitor.height});
        this.updateVisibility();
        this.raise();
    }

    detachBackground(parent) {
        const entry = this.layers.get(parent);
        if (!entry) return;
        this.layers.delete(parent);
        entry.area.destroy();
    }

    setShellPaused(paused, forced = new Set()) {
        this.shellPaused = paused;
        this.forcedPaused = forced;
        this.updateVisibility();
    }

    updateVisibility() {
        for (const entry of this.layers.values())
            entry.area.visible = !this.forcedPaused.has(entry.name) && !entry.config.paused &&
                !(entry.config.auto_pause && this.shellPaused.has(entry.name));
        const visible = [...this.layers.values()].some(entry => entry.area.visible && entry.parent.mapped);
        if (this.process && this.suspended === visible) {
            this.process.send_signal(visible ? 18 : 19);
            this.suspended = !visible;
            this.levels = [];
        }
        if (this.process) this.status = visible ? 'running' : 'paused';
    }

    makeActor(monitor, config) {
        const height = Math.max(1, Math.round(monitor.height * (config.height_pct ?? 20) / 100));
        const y = config.position === 'top' ? 0 : monitor.height - height;
        const area = new St.DrawingArea({x: 0, y, width: monitor.width,
            height, reactive: false});
        area.connect('repaint', drawingArea => {
            const cr = drawingArea.get_context();
            const width = monitor.width;
            const h = height;
            try {
            const bars = Math.max(8, Math.min(64, config.bars ?? 32));
            const slot = width / bars;
            const alpha = Math.max(0, Math.min(1, config.alpha ?? 0.8));
            const first = config.color1 ?? [120, 190, 255];
            const second = config.color2 ?? [196, 120, 255];
            const quiet = this.levels.length === 0 || this.levels.every(level => level < 0.015);
            const levelAt = i => quiet && config.idle_animation
                ? 0.06 + 0.035 * Math.sin(Date.now() / 450 + i * 0.35)
                : (this.levels[Math.floor(i * this.levels.length / bars)] ?? 0);
            if (config.style === 'wave') {
                cr.setSourceRGBA(first[0] / 255, first[1] / 255, first[2] / 255, alpha);
                for (let i = 0; i < bars; i++) {
                    const x = i * slot + slot / 2;
                    const y = h - Math.min(h, levelAt(i) * h);
                    if (i === 0) cr.moveTo(x, y);
                    else cr.lineTo(x, y);
                }
                cr.setLineWidth(Math.max(2, slot * (config.bar_width_pct ?? 76) / 100));
                cr.stroke();
                return;
            }
            for (let i = 0; i < bars; i++) {
                const level = levelAt(i);
                const barHeight = Math.max(0, Math.min(h, level * h));
                if (barHeight < 1) continue;
                const blend = i / Math.max(1, bars - 1);
                const color = first.map((value, channel) =>
                    (value * (1 - blend) + second[channel] * blend) / 255);
                cr.setSourceRGBA(color[0], color[1], color[2], alpha);
                const barWidth = Math.max(1, slot * (config.bar_width_pct ?? 76) / 100);
                const x = i * slot + (slot - barWidth) / 2;
                if (config.glow) {
                    const halo = config.halo ?? first;
                    cr.setSourceRGBA(halo[0] / 255, halo[1] / 255, halo[2] / 255, alpha * 0.2);
                    cr.rectangle(x - 3, h - barHeight - 3, barWidth + 6, barHeight + 6);
                    cr.fill();
                    cr.setSourceRGBA(color[0], color[1], color[2], alpha);
                }
                if (config.style === 'mirror') {
                    cr.rectangle(x, h / 2 - barHeight / 2, barWidth, barHeight);
                } else if (config.style === 'dots') {
                    cr.arc(x + barWidth / 2, h - barHeight, Math.max(1, barWidth / 2), 0, Math.PI * 2);
                } else {
                    cr.rectangle(x, h - barHeight, barWidth, barHeight);
                }
                cr.fill();
            }
            } finally {
                cr.$dispose();
            }
        });
        return area;
    }

    raise() {
        for (const entry of this.layers.values())
            entry.parent.set_child_above_sibling(entry.area, null);
    }

    startCava() {
        this.configPath = `${GLib.get_user_runtime_dir()}/aura-cava-gnome-${GLib.uuid_string_random()}.conf`;
        const config = '[general]\nbars = 64\nframerate = 30\n\n[input]\nmethod = pulse\nsource = auto\n\n[output]\nmethod = raw\nraw_target = /dev/stdout\ndata_format = ascii\nascii_max_range = 1000\nbar_delimiter = 59\nframe_delimiter = 10\n';
        try {
            GLib.file_set_contents(this.configPath, config);
            this.process = Gio.Subprocess.new(['cava', '-p', this.configPath],
                Gio.SubprocessFlags.STDOUT_PIPE);
            this.stream = new Gio.DataInputStream({base_stream: this.process.get_stdout_pipe()});
            this.cancellable = new Gio.Cancellable();
            this.suspended = false;
            this.status = 'running';
            this.readFrame();
        } catch (error) {
            logError(error);
            this.stopCava();
            this.status = String(error);
        }
    }

    readFrame() {
        const stream = this.stream;
        const cancellable = this.cancellable;
        if (!stream) return;
        stream.read_line_async(GLib.PRIORITY_DEFAULT, cancellable, (_source, result) => {
            if (stream !== this.stream) return;
            try {
                const [line] = stream.read_line_finish_utf8(result);
                if (line === null) { this.stopCava(); return; }
                this.levels = line.split(';').filter(value => value.trim() !== '').map(value => Number(value) / 1000).filter(Number.isFinite).map(value => Math.max(0, Math.min(1, value)));
                for (const entry of this.layers.values())
                    if (entry.area.visible && entry.parent.mapped) entry.area.queue_repaint();
                this.readFrame();
            } catch (error) {
                if (!cancellable.is_cancelled()) logError(error);
                this.stopCava();
            }
        });
    }

    stopCava() {
        this.cancellable?.cancel();
        this.cancellable = null;
        this.stream = null;
        this.process?.force_exit();
        this.process = null;
        this.suspended = false;
        this.status = this.configs.size ? 'retrying' : 'disabled';
        if (this.configPath) GLib.unlink(this.configPath);
        this.configPath = null;
    }

    destroy() {
        this.destroyed = true;
        if (this.retryTimer) GLib.Source.remove(this.retryTimer);
        this.stopCava();
        for (const parent of [...this.layers.keys()]) this.detachBackground(parent);
        this.configs.clear();
    }
}
