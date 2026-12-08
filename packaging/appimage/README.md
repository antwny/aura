# Aura AppImage packaging inventory

The x86_64 AppImage is built with `quick-sharun` from the pinned AnyLinux
AppImages revision in `tools.lock`. The script verifies its SHA-256 before
execution; `quick-sharun` also verifies the pinned sharun, appimagetool,
onelf, and cross-libc-dlopen assets listed there.

## Packaged

- `aura`, `aura-effects`, and `aura-depth`, built with the pinned Rust
  toolchain and `cargo build --release --locked`.
- `mpvpaper` and its required `mpvpaper-holder` helper, built from the pinned
  source commit in `tools.lock`. The local `mpvpaper-lc-numeric.patch` calls
  `setlocale(LC_NUMERIC, "C")` before libmpv initialization; libmpv otherwise
  rejects some desktop locales even when the Wayland and GPU paths work.
- `ffmpeg`, `cava`, and `pactl`, plus their detected shared libraries.
- Aura's desktop entry, metainfo, application/action icons, GPL license, and
  Lucide license.
- Shared libraries resolved by `quick-sharun`, including Mesa OpenGL/Vulkan
  drivers and the software `swrast` renderer. Its runtime and launcher are
  supplied by the pinned sharun release.

The current `swrast` build includes LLVM so COSMIC virtual machines using
`llvmpipe` can render wallpapers. `I_WANT_FAT_APPIMAGE=1` acknowledges the
resulting size in `quick-sharun`. Optimize with a pinned Mesa build only after
software rendering and the Intel/AMD/NVIDIA matrix pass on the replacement.

## Host-provided interfaces

- Wayland compositor and protocols, session D-Bus, portals, and user services.
- Kernel GPU drivers, device nodes, and any proprietary NVIDIA userspace
  driver. The packaged Mesa stack covers supported open drivers and software
  rendering; it does not create GPU capabilities absent from the guest.
- PipeWire/PulseAudio service and socket; the bundled `pactl` is only a client.
- GNOME Shell 51/GJS/GTK4/GStreamer/codecs, or Plasma 6/Qt Multimedia/FFmpeg
  plugins, when running those desktop-specific backends. Those components run
  inside host desktop processes and are not replaced by AppImage libraries.
- Host desktop tools used for integration, such as `gnome-extensions`,
  `gsettings`, `glib-compile-schemas`, `kpackagetool6`, `qdbus6`, `gdbus`,
  `busctl`, compositor-specific output tools, and `systemctl`.

The ONNX model remains in Aura's user cache. The application must keep XDG
configuration, data, cache, runtime, and host tool paths outside the read-only
AppDir. Dynamic-library discovery in CI is a packaging aid, not a substitute
for media, GPU, and desktop-session tests.

## Reproducibility and validation

Run `just appimage` in an x86_64 Arch Linux environment with Rust
`1.100.1`, `git`, `meson`, `ninja`, `strace`, `patchelf`, FFmpeg, CAVA,
PulseAudio client tools, and Aura's normal Rust build dependencies. CI uses
the exact Arch OCI image digest in `tools.lock`. Runtime package repositories
are refreshed during the build; the container digest and all downloaded
packaging tools are pinned, but Arch package repository snapshots are not.
The build script rejects x86-64-v3/v4 packages for glibc, Mesa, FFmpeg,
mpv/libmpv, and CAVA. In particular, building on a CachyOS x86-64-v3 host bundled
libraries unsuitable for an Intel Pentium Silver N5000; `--version` could then
exit without printing Aura's version. Use the official Arch x86_64 package
baseline for local candidates too. Depth inference remains an optional helper
and is disabled on CPUs without AVX; the main app must still start.

Build output, AppDir, dependency trace, component manifest, checksum, and
extraction tests are placed under `target/appimage/`. The build script refuses
to overwrite an existing final artifact. It tests CLI startup, `mpvpaper -h`,
the AppImage runtime extraction path, and the extracted payload. It does not
claim graphical compatibility: video, GPU, compositor, GNOME/Plasma, FUSE,
namespace, and no-FHS behavior require manual testing in real sessions.
