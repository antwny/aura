# GNOME integration: staged development and validation

## Status and scope

This is a proposed engineering plan, not a verified rendering fix. Implement
the stages below as small, independently reviewable changes. Rebuild the GNOME
composition layer where necessary; keep the existing application, catalogs,
configuration and renderer isolation.

The motivating report is #35: on GNOME Shell 51.2 / Wayland, enabling Aura
coincided with distorted workspace proportions in overview and repeated
`WorkspaceBackground ... needs an allocation` messages. The reporter observed
normal proportions without Aura. Playback telemetry could report `ready: true`
and no decoder errors while overview remained broken.

These observations implicate Shell integration, but do not establish a specific
layout mechanism. Neither decoder tuning nor a lower warning count alone proves
that workspace geometry is correct.

## 1. Establish a reproducible baseline

- Record Aura commit, installed extension hash, Shell/GTK/GStreamer versions,
  session type, monitor geometry and scaling, and enabled extensions.
- Compare native static background, Aura static background and Aura video with
  identical monitor settings. Capture desktop, overview and workspace thumbnails.
- Repeat with optional visual extensions disabled, then enabled, recording each
  change and restoring the original state.
- Capture timestamped Shell and renderer logs over equal interaction windows.
  Exercise opening/closing overview and switching workspaces, not just idle time.
- Record allocation, viewport and transformed-extents warnings separately from
  media failures. Save before/after evidence for each subsequent stage.

**Gate:** a repeatable visual reproduction and a control run, without attributing
every Shell warning to Aura.

## 2. Make development installation explicit

Relevant entry point: `src/engine/gnome.rs::install_plugin()`.

- Provide a documented development installation/override path so launching Aura
  cannot silently replace the extension under test with embedded release bytes.
- Identify packaged, installed and actually loaded component versions separately.
  An updated file does not guarantee a running Shell loaded that JavaScript.
- Stage and validate all component files and compiled schemas before activation;
  retain a known-good backup and restore it on installation failure.
- Avoid unnecessary writes when bytes are unchanged. Define upgrade and rollback
  behavior, including any logout required on Wayland.

**Gate:** a contributor can prove which build is running and reproduce a rollback
without restarting or corrupting unrelated Shell extensions.

## 3. Separate control, composition and media

- Keep Rust responsible for validated desired state, installation and commands.
- Keep Shell responsible for monitor/workspace attachment, window filtering,
  session policy and lifecycle.
- Keep GTK/GStreamer decoding in external processes, never in Shell.
- Document the existing protocol and distinguish desired state from observed
  playback, loading, failure and geometry status.
- Preserve per-output settings and effects, with explicit protocol compatibility
  checks and useful errors for mismatched components.

**Gate:** decoder failure cannot crash Shell; stale telemetry cannot be mistaken
for a healthy composition layer.

## 4. Implement layout-safe composition

Relevant methods in `extension.js`: `attachWorkspaceBackground()`,
`resizeBackgroundLayer()` and `releaseBackgroundLayer()`.

- Instrument measurement/allocation before choosing a replacement design.
  Investigate whether copying parent dimensions into child size requests feeds
  back into workspace measurement or invalidates allocation during animation.
- Define the wallpaper layer's preferred-size contract explicitly: a video's
  native dimensions must not dictate workspace proportions.
- Allocate visual children during the normal Clutter allocation phase. Avoid
  dimension-notification handlers that repeatedly request new parent layout.
- Preserve Shell-owned layout managers, transforms and monitor/workarea geometry.
  Any unavoidable override must be narrowly scoped and reversibly restored.
- Define fit, cover and stretch independently from overview scaling; apply
  clipping and rounded corners to the composed layer, not just native content.
- Cover desktop, overview, thumbnails and workspace transitions deliberately.
  Do not silently disable live backgrounds in overview as the permanent fix.
- Remove signals, deferred work, clones and source references on disable,
  replacement and monitor removal.

**Gate:** correct visual proportions in all views, stable allocations and no
new recurring allocation warnings during equivalent interaction runs.

## 5. Give static and animated backgrounds explicit paths

- For ordinary static images without effects, evaluate native GNOME background
  settings instead of keeping a media renderer alive. Preserve and restore the
  user's light/dark background settings and fit preference.
- Define limitations of native per-monitor mapping before adopting that path.
  Images with parallax or other effects can retain a separate composition path.
- For video, keep the last valid frame or an intentional static fallback until
  replacement content is ready; do not report the old path as the new one.
- Check pause/resume, EOF looping, unsupported formats, missing files and recovery.
  Keep decoder/GStreamer optimization separate from layout correctness.

**Gate:** static changes need no unnecessary decoding process; live transitions
and failures do not expose renderer windows or leave stale actors.

## 6. Define the renderer contract and capabilities

- Enumerate available sinks and hardware decoder elements at runtime. Use actual
  GStreamer factory names; test absent plugins and software fallback explicitly.
- Document which hardware/GPU choices are supported by each rendering path and
  whether changes require restarting a renderer.
- Make telemetry identify the selected path where practical, rather than treating
  an accepted configuration value as evidence of hardware decoding.
- Validate audio, mute, volume, looping and content fit across supported paths.

**Gate:** unsupported choices produce an explanation or fallback, not a false
success indication.

## 7. Verify lifecycle and interoperability

Test enable/disable repeatedly, application exit/restart, renderer crash,
lock/unlock, suspend/resume, display hotplug and scale changes. Test one monitor,
multiple monitors and fractional scaling where hardware is available.

Test visual extensions independently and together. Never disable them silently.
Only advertise Shell versions verified against the integration matrix.

**Gate:** no leaked renderer processes, callbacks, sources or prototype overrides;
backgrounds and Shell behavior recover on rollback.

## 8. Add regression coverage and release gates

- Add automated tests for state validation, protocol compatibility, installer
  idempotency/rollback and policy behavior using isolated HOME/XDG directories.
- Test layout measurement/allocation invariants in an appropriate Clutter/Shell
  environment. Do not label plain JavaScript unit tests as overview validation.
- Keep a manual visual matrix for desktop, overview and thumbnails, including
  static/live media, transitions, fit modes and supported display configurations.
- Require baseline and patched screenshots, timestamped logs, exact loaded build
  identity and an explicit list of untested cases on rendering PRs.

Merge in stages: reproducibility and installation tooling first, then composition,
media paths, lifecycle and regression coverage. A release is ready only after
visual correctness and rollback are demonstrated, not merely when playback works.
