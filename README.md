<div align="center">
  <img src="docs/public/assets/img/logo.svg" alt="Aura" width="104" />
  <h1>Aura</h1>
  <h3>Bring your desktop to life.</h3>
  <p>Bring your Linux desktop to life with animated wallpapers, dynamic colors and immersive effects.</p>
  <a href="https://github.com/antwny/aura/releases/latest"><img src="https://img.shields.io/github/v/release/antwny/aura?style=flat-square&amp;color=8B5CF6" alt="Release" /></a>
  <a href="https://github.com/antwny/aura/releases"><img src="https://img.shields.io/github/downloads/antwny/aura/total?style=flat-square&amp;color=8B5CF6" alt="Downloads" /></a>
  <a href="https://github.com/antwny/aura/stargazers"><img src="https://img.shields.io/github/stars/antwny/aura?style=flat-square&amp;color=8B5CF6" alt="Stars" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/antwny/aura?style=flat-square&amp;color=8B5CF6" alt="License" /></a>
  <p><a href="https://antwny.github.io/aura/">Website</a> · <a href="https://github.com/antwny/aura/releases/latest"><strong>Download</strong></a> · <a href="#desktop-compatibility">Compatibility</a> · <a href="CHANGELOG.md">Changelog</a></p>
  <br />
  <a href="https://antwny.github.io/aura/assets/video/aura-showcase.mp4"><img src="docs/public/assets/video/aura-showcase-preview.webp" alt="Aura desktop showcase — click to watch" width="100%" /></a>
  <sub>Click to watch Aura in motion.</sub>
</div>


## Quick Install (One Command)

```bash
curl -fsSL https://raw.githubusercontent.com/antwny/aura/main/install.sh | bash
```

Installs to `~/.local` by default. Launch **Aura** from your application menu.

[Download manually](https://github.com/antwny/aura/releases/latest) · [System requirements](#installation-options) · [Review installer](install.sh)

The website source lives in `docs/` and is built with Astro. Configure GitHub Pages to use **GitHub Actions** as its deployment source. For local development and production previews, see [`docs/README.md`](docs/README.md).

## Make your desktop yours

<table>
<tr>
<td width="50%" valign="top">
<h3>A library of your own</h3>
Organize local images and videos, save favorites, and schedule wallpaper rotation from a filtered collection.
</td>
<td width="50%" valign="top">
<h3>Discover something new</h3>
Browse and download wallpapers from online catalogs in Explore, with results appearing as each source responds.
</td>
</tr>
<tr>
<td valign="top">
<h3>Motion, on your terms</h3>
Control playback and automatically pause when fullscreen apps, covered desktops or battery conditions call for it. Options vary by backend.
</td>
<td valign="top">
<h3>Color in harmony</h3>
Extract colors from your wallpaper to personalize Aura and, on COSMIC, your system accent.
</td>
</tr>
<tr>
<td valign="top">
<h3>Every screen, its own mood</h3>
Assign wallpapers independently to each display or apply a single background across your setup.
</td>
<td valign="top">
<h3>More than a background</h3>
Bring wallpapers to life with optional cursor-driven depth and audio-reactive effects on supported setups.
</td>
</tr>
<tr>
<td valign="top">
<h3>Sound that knows when to stop</h3>
Control wallpaper audio from Aura or the tray. Automatically mute it while an MPRIS media player is playing.
</td>
<td valign="top">
<h3>Always up to date</h3>
Check for new releases and install updates directly from Aura, with visible download progress. AppImage updates require the optional integration step.
</td>
</tr>
</table>

## A faster way to change the mood

Open the quick wallpaper switcher from your terminal or bind it to a desktop shortcut.

```bash
aura switcher
```

**Classic** · **Cinematic** · **Honeycomb**

Three switcher layouts, one quick way to find your next wallpaper.

## Desktop compatibility

| Desktop | Images | Videos | Backend status |
| :--- | :---: | :---: | :--- |
| COSMIC | ✓ | ✓ | Supported · mpvpaper |
| Niri | ✓ | ✓ | Supported · mpvpaper |
| Hyprland | ✓ | ✓ | Supported · mpvpaper |
| Sway | ✓ | ✓ | Supported · mpvpaper |
| GNOME 51 (Wayland) | ✓ | ✓ | Aura GNOME Shell component |
| KDE Plasma 6 | ✓ | ✓* | Supported · Aura Plasma component |

On GNOME 51, Aura installs its own user-level Shell component when you apply a wallpaper. The component adds Aura controls to the top panel because GNOME does not provide a system tray by default. When the component changes, log out and back in once so GNOME loads the update. Video playback uses the system GTK 4 media backend; install your distribution's GJS, GTK 4, GStreamer and codec packages if playback is unavailable. The audio spectrum uses CAVA when enabled in Aura's Effects settings. Depth-map parallax is not available on GNOME yet. On KDE Plasma 6, Aura installs its bundled wallpaper component and plays videos with the system Qt Multimedia backend. Install your distribution's Qt Multimedia and FFmpeg backend packages if video decoding is unavailable.

Aura automatically detects your desktop. Other compatible Wayland layer-shell compositors may use the mpvpaper backend. You can override the backend in Settings or select Static if you do not want video playback. Available controls vary by backend.

## Installation options

The prebuilt Linux x86_64 release includes Aura, `aura-effects`, `aura-depth`, and precompiled `mpvpaper` 1.9. Video playback requires the relevant system libraries; thumbnails require FFmpeg.

### AppImage (x86_64, optional)

The AnyLinux AppImage is a separate download from the one-command installer and `.tar.gz` archive. It bundles Aura's Rust binaries, `mpvpaper`, FFmpeg, CAVA, and their detected user-space libraries. It does not replace the host Wayland compositor, kernel GPU driver, session D-Bus, PipeWire/PulseAudio service, or desktop-specific media runtimes. Only x86_64 is built; other architectures and all-distro compatibility are not claimed.

Download `Aura-vVERSION-x86_64.AppImage` and its matching `.sha256` file from [Releases](https://github.com/antwny/aura/releases/latest), then verify and launch it:

```bash
sha256sum -c Aura-vVERSION-x86_64.AppImage.sha256
chmod +x Aura-vVERSION-x86_64.AppImage
./Aura-vVERSION-x86_64.AppImage
```

Replace `VERSION` with the release version. A portable AppImage can be launched directly, but autostart, menu integration, and AppImage self-updates require a persistent path. Download the matching `Aura-vVERSION-x86_64-integrate.sh` release asset and opt in:

```bash
chmod +x Aura-vVERSION-x86_64-integrate.sh
./Aura-vVERSION-x86_64-integrate.sh integrate \
  ./Aura-vVERSION-x86_64.AppImage \
  ./Aura-vVERSION-x86_64.AppImage.sha256
```

This installs to `~/.local/opt/aura/Aura.AppImage`, adds the separate `aura-appimage` launcher and an “Aura (AppImage)” menu entry, and records owned files in `~/.local/share/aura/appimage-integration`. It does not overwrite the native `aura` command or migrate/remove another installation. When integrated, use `aura-appimage update` or Aura's update control to update the AppImage atomically. A portable, unintegrated AppImage never falls back to installing the `.tar.gz`.

To unintegrate, first disable Aura autostart in Aura's settings and close its running processes. Then run:

```bash
"${XDG_DATA_HOME:-$HOME/.local/share}/aura/appimage-integration.sh" unintegrate
```

Only files owned by the integration manifest are removed; user data and any native/Flatpak installation are kept. If the AppImage cannot mount because FUSE is unavailable, test the runtime's extraction fallback with `--appimage-extract-and-run`; environments that cannot execute the extracted files are unsupported.

**Desktop requirements remain specific:** COSMIC, Niri, Hyprland, and Sway use Wayland and the packaged `mpvpaper`; GPU acceleration still depends on host drivers. GNOME requires GNOME Shell 51 on Wayland plus host GJS, GTK 4, GStreamer, and codecs; Aura's depth effect is unavailable there. Plasma requires Plasma 6 on Wayland plus host Qt Multimedia and compatible FFmpeg plugins. X11, other GNOME versions, other architectures, and untested distro/desktop combinations are not guaranteed. The current CI CLI smoke test is not a substitute for graphical testing.

<details>
<summary><strong>Dependencies by distribution</strong></summary>

| Distribution | Command |
| :--- | :--- |
| Arch Linux / CachyOS | `sudo pacman -S --needed mpv ffmpeg` |
| Pop!_OS / Ubuntu / Debian | `sudo apt install libmpv2 ffmpeg` |
| Fedora | `sudo dnf install mpv-libs ffmpeg-free` |
| openSUSE | `sudo zypper install mpv ffmpeg` |

</details>

<details>
<summary><strong>System-wide installation</strong></summary>

```bash
curl -fsSL https://raw.githubusercontent.com/antwny/aura/main/install.sh | bash -s -- --system
```

Review [install.sh](install.sh) before executing a remote script.

</details>

<details>
<summary><strong>Install from a release archive</strong></summary>

Download the Linux archive and its `.sha256` file from [Releases](https://github.com/antwny/aura/releases/latest). Compare the archive hash with the expected hash in the `.sha256` file before extracting.

```bash
sha256sum aura-v2.0.0-x86_64-linux.tar.gz
tar -xzf aura-v2.0.0-x86_64-linux.tar.gz
cd aura-v2.0.0-x86_64-linux
./install.sh --user
```

Replace `2.0.0` with your downloaded version. Use `./install.sh --system` for a system-wide installation.

</details>

<details>
<summary><strong>Build from source</strong></summary>

Install a current Rust toolchain and the development dependencies in [CONTRIBUTING.md](CONTRIBUTING.md).

```bash
git clone https://github.com/antwny/aura.git
cd aura
cargo build --release --locked
just install
```

`just install` installs Aura, helper binaries, desktop entry and icons for the current user. For live wallpapers, it also installs `packaging/mpvpaper` when present or uses `/usr/bin/mpvpaper`.

</details>

## Under your control

Launch Aura with `aura` or from your application menu. Add a folder or file in Library, choose a display, and apply your wallpaper. Explore offers downloadable backgrounds; Settings contains playback, audio, appearance and rotation controls.

<details>
<summary><strong>Command-line reference</strong></summary>

| Command | Action |
| :--- | :--- |
| `aura switcher` | Open the wallpaper switcher |
| `aura next` / `aura prev` | Navigate the rotation pool |
| `aura toggle-pause` | Pause or resume playback |
| `aura apply /path/to/wallpaper.mp4` | Apply a local wallpaper |
| `aura stop` | Stop playback |
| `aura status` | Show current status |
| `aura check-update` / `aura update` | Check for or install an update |
| `aura uninstall` | Remove Aura (`--purge` also deletes settings and cache) |
| `aura --help` | List available commands |

Aura does not create global keyboard shortcuts. Bind commands in your desktop's shortcut settings.

</details>

<details>
<summary><strong>Automatic media muting</strong></summary>

Enable the option in **Settings → Engine → Performance**. Aura responds to media players that expose MPRIS playback state on the session bus and restores the selected wallpaper audio preference when appropriate.

</details>

## Built in the open

Aura is written in Rust and developed as free and open source software.

Contributions, bug reports and feedback are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for development dependencies and workflows (`just check`, `just test`, `just lint`, `just build`). When reporting a bug, include your distribution, desktop environment, Aura version and reproduction steps.

[Contribute](CONTRIBUTING.md) · [Report a bug](https://github.com/antwny/aura/issues) · [Release history](CHANGELOG.md)

Inspired by [Papyrus](https://github.com/PSGtatitos/papyrus) and [skwd-wall](https://github.com/liixini/skwd-wall).

Licensed under the [GNU GPL v3.0 or later](LICENSE).

---


## Community & Support

Aura is free and open-source software.

If you enjoy using Aura, consider starring the repository,
sharing it with others or supporting its development.

<div align="center">
  <a href="https://www.youtube.com/@antwny"><img src="https://img.shields.io/badge/YouTube-FF0000?style=for-the-badge&amp;logo=youtube&amp;logoColor=white" alt="YouTube" /></a>
  <a href="https://www.reddit.com/user/antw-ny/"><img src="https://img.shields.io/badge/Reddit-FF4500?style=for-the-badge&amp;logo=reddit&amp;logoColor=white" alt="Reddit" /></a>
  <a href="https://github.com/antwny"><img src="https://img.shields.io/badge/GitHub-181717?style=for-the-badge&amp;logo=github&amp;logoColor=white" alt="GitHub" /></a>
  <a href="https://www.paypal.com/donate/?business=antwnyab@gmail.com&amp;no_recurring=0&amp;currency_code=USD"><img src="https://img.shields.io/badge/Donate-003087?style=for-the-badge&amp;logo=paypal&amp;logoColor=white" alt="Donate" /></a>
</div>

---

<div align="center">
  <img src="docs/public/assets/img/logo.svg" width="48" alt="Aura" />
  <p><strong>Bring your desktop to life.</strong></p>
  <a href="https://github.com/antwny/aura"><img src="https://img.shields.io/badge/Star%20on%20GitHub-181717?style=for-the-badge&amp;logo=github&amp;logoColor=white" alt="Star on GitHub" /></a>
</div>
