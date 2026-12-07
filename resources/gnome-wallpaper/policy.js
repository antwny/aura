// SPDX-License-Identifier: GPL-3.0-or-later
export const PROTOCOL = 2;

export function coveredFraction(monitor, windows) {
    const rects = windows.map(w => w.rect).filter(Boolean).map(r => ({
        x1: Math.max(monitor.x, r.x), y1: Math.max(monitor.y, r.y),
        x2: Math.min(monitor.x + monitor.width, r.x + r.width),
        y2: Math.min(monitor.y + monitor.height, r.y + r.height),
    })).filter(r => r.x2 > r.x1 && r.y2 > r.y1);
    const xs = [...new Set(rects.flatMap(r => [r.x1, r.x2]))].sort((a, b) => a - b);
    let area = 0;
    for (let i = 1; i < xs.length; i++) {
        const spans = rects.filter(r => r.x1 < xs[i] && r.x2 > xs[i - 1])
            .map(r => [r.y1, r.y2]).sort((a, b) => a[0] - b[0]);
        let end = -Infinity, height = 0;
        for (const [start, stop] of spans) {
            height += Math.max(0, stop - Math.max(start, end));
            end = Math.max(end, stop);
        }
        area += (xs[i] - xs[i - 1]) * height;
    }
    return area / Math.max(1, monitor.width * monitor.height);
}

export function pauseReasons(policy, monitor, windows, context = {}) {
    const reasons = [];
    if (context.locked) reasons.push('locked');
    if (policy.pause_on_battery && context.onBattery) reasons.push('battery');
    if (context.overview) return reasons;
    const covering = windows.filter(w => !w.own && !w.minimized && w.visible &&
        coveredFraction(monitor, [w]) > 0);
    const full = covering.some(w => w.fullscreen && w.monitor === monitor.index);
    if (policy.smart_pause && covering.some(w =>
        (context.gamePids ?? []).includes(w.pid) && (w.fullscreen || w.maximized)))
        reasons.push('game');
    if (policy.auto_pause) {
        const coverage = coveredFraction(monitor, covering);
        const matches = {full: full || coverage >= 0.995,
            maximized: covering.some(w => w.maximized && w.monitor === monitor.index),
            partial: coverage >= 0.25, any_window: covering.length > 0};
        if (matches[policy.auto_pause_mode ?? 'maximized']) reasons.push('occluded');
    }
    return reasons;
}

export function effectiveReasons(automatic, manual, override) {
    return [...(manual ? ['manual'] : []), ...automatic.filter(reason =>
        !override || reason === 'locked' || reason === 'battery')];
}
