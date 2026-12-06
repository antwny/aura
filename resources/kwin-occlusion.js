// Report visible coverage per output and the actual maximized/fullscreen state.
// KWin's scripting API is the authority for Plasma Wayland window geometry.
let previous = "";
function unionArea(rectangles) {
    const xs = [];
    for (const r of rectangles) {
        if (!xs.includes(r.x)) xs.push(r.x);
        if (!xs.includes(r.x + r.width)) xs.push(r.x + r.width);
    }
    xs.sort((a, b) => a - b);
    let area = 0;
    for (let i = 1; i < xs.length; ++i) {
        const left = xs[i - 1], right = xs[i];
        const spans = rectangles.filter(r => r.x < right && r.x + r.width > left)
            .map(r => [r.y, r.y + r.height]).sort((a, b) => a[0] - b[0]);
        let covered = 0, end = -Infinity;
        for (const [top, bottom] of spans) {
            covered += Math.max(0, bottom - Math.max(top, end));
            end = Math.max(end, bottom);
        }
        area += (right - left) * covered;
    }
    return area;
}
function publish() {
    const maximized = [];
    const coverage = {};
    const rectangles = {};
    for (const output of workspace.screens) rectangles[output.name] = [];
    for (const window of workspace.stackingOrder) {
        if (!window.normalWindow || window.minimized ||
            window.hidden || !window.output) continue;
        // Aura's own library and switcher should not pause the wallpaper
        // while the user is choosing or applying a new video.
        if (window.desktopFileName === "io.github.antwny.aura" ||
            window.resourceClass === "aura-effects") continue;
        if (window.activities.length && !window.activities.includes(workspace.currentActivity)) continue;
        const frame = window.frameGeometry;
        for (const output of workspace.screens) {
            const desktop = workspace.currentDesktopForScreen(output);
            if (window.desktops.length && !window.desktops.includes(desktop)) continue;
            const screen = output.geometry;
            const x = Math.max(frame.x, screen.x), y = Math.max(frame.y, screen.y);
            const right = Math.min(frame.x + frame.width, screen.x + screen.width);
            const bottom = Math.min(frame.y + frame.height, screen.y + screen.height);
            if (right > x && bottom > y) rectangles[output.name].push({x, y, width: right - x, height: bottom - y});
            if (window.output !== output) continue;
            const area = workspace.clientArea(KWin.MaximizeArea, window);
            const fillsArea = Math.abs(frame.x - area.x) <= 2 &&
                              Math.abs(frame.y - area.y) <= 2 &&
                              Math.abs(frame.width - area.width) <= 2 &&
                              Math.abs(frame.height - area.height) <= 2;
            if ((window.fullScreen || fillsArea) && !maximized.includes(output.name)) maximized.push(output.name);
        }
    }
    for (const output of workspace.screens) {
        const area = output.geometry.width * output.geometry.height;
        coverage[output.name] = area > 0 ? Math.round(100 * unionArea(rectangles[output.name]) / area) / 100 : 0;
    }
    const value = JSON.stringify({maximized: maximized.sort(), coverage});
    if (value === previous) return;
    previous = value;
    callDBus("io.github.antwny.aura.Occlusion", "/Occlusion",
             "io.github.antwny.aura.Occlusion", "Publish", value);
}
function watch(window) {
    window.fullScreenChanged.connect(publish);
    window.maximizedChanged.connect(publish);
    window.minimizedChanged.connect(publish);
    window.desktopsChanged.connect(publish);
    window.activitiesChanged.connect(publish);
    window.outputChanged.connect(publish);
    window.frameGeometryChanged.connect(publish);
    if (window.hiddenChanged) window.hiddenChanged.connect(publish);
}
for (const window of workspace.stackingOrder) watch(window);
workspace.windowAdded.connect(window => { watch(window); publish(); });
workspace.windowRemoved.connect(publish);
workspace.currentDesktopChanged.connect(publish);
workspace.currentActivityChanged.connect(publish);
workspace.screensChanged.connect(publish);
// Some KWin removal/visibility signals run before stackingOrder settles.
// A low-frequency reconciliation also recovers from missed compositor events.
const reconcileTimer = new QTimer();
reconcileTimer.interval = 500;
reconcileTimer.timeout.connect(publish);
reconcileTimer.start();
publish();
