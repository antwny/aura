<div align="center">
  <img src="docs/public/assets/img/logo.svg" alt="Aura" width="104" />
  <h1>Aura</h1>
  <h3>Bring your desktop to life.</h3>
  <p>Bring your Linux desktop to life with animated wallpapers, dynamic colors and immersive effects.</p>
  <a href="https://github.com/antwny/aura/releases/latest"><img src="https://img.shields.io/github/v/release/antwny/aura?style=for-the-badge&amp;color=8B5CF6" alt="Release" /></a>
  <a href="https://github.com/antwny/aura/releases"><img src="https://img.shields.io/github/downloads/antwny/aura/total?style=for-the-badge&amp;color=8B5CF6" alt="Downloads" /></a>
  <a href="https://github.com/antwny/aura/stargazers"><img src="https://img.shields.io/github/stars/antwny/aura?style=for-the-badge&amp;color=8B5CF6" alt="Stars" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/antwny/aura?style=for-the-badge&amp;color=8B5CF6" alt="License" /></a>
  <p><a href="https://antwny.github.io/aura/">Website</a> · <a href="https://github.com/antwny/aura/releases/latest"><strong>Download</strong></a> · <a href="#desktop-compatibility">Compatibility</a> · <a href="CHANGELOG.md">Changelog</a></p>
<br/>
  <a href="https://antwny.github.io/aura/assets/video/aura-showcase.mp4"><img src="docs/public/screenshots/v2.0.0/aura-library.png" alt="Aura desktop showcase — click to watch" width="100%" /></a>
  <sub>Click to watch Aura in motion.</sub>
</div>


## Quick Install (One Command)

```bash
curl -fsSL https://raw.githubusercontent.com/antwny/aura/main/install.sh | bash
```

Installs to `~/.local` by default. Launch **Aura** from your application menu.

[Download manually](https://github.com/antwny/aura/releases/latest) · [System requirements](#installation-options) · [Review installer](install.sh)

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
Bring wallpapers to life with optional cursor-driven depth, audio-reactive effects, and synced lyrics on GNOME 51 and Wayland layer-shell compositors.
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

Aura detects your desktop automatically. You can change the backend in Settings or choose Static for still images. Controls vary by desktop. On GNOME, you may need to log out and back in after Aura updates its Shell component. GNOME video needs GJS, GTK 4, GStreamer and compatible codecs; Plasma video needs Qt Multimedia and its FFmpeg backend.

## Installation options

Use the [one-command installer](#quick-install-one-command) for the easiest setup, or get an [AppImage or release archive](https://github.com/antwny/aura/releases/latest). Aura supports Linux x86_64; video playback may need desktop media libraries, and thumbnails need FFmpeg.

### AppImage (x86_64, optional)

Download the AppImage and matching `.sha256` file from [Releases](https://github.com/antwny/aura/releases/latest). Replace `VERSION` with the downloaded version, then verify and launch:

```bash
sha256sum -c Aura-vVERSION-x86_64.AppImage.sha256
chmod +x Aura-vVERSION-x86_64.AppImage
./Aura-vVERSION-x86_64.AppImage
```

For autostart, a menu entry and in-app updates, download the matching integration script and opt in:

```bash
chmod +x Aura-vVERSION-x86_64-integrate.sh
./Aura-vVERSION-x86_64-integrate.sh integrate \
  ./Aura-vVERSION-x86_64.AppImage \
  ./Aura-vVERSION-x86_64.AppImage.sha256
```

The integration script enables autostart, adds a separate `aura-appimage` launcher and supports in-app updates. Disable autostart and close Aura before removing the integration with `"${XDG_DATA_HOME:-$HOME/.local/share}/aura/appimage-integration.sh" unintegrate`.

AppImage requires a Wayland session and working GPU drivers. GNOME and Plasma may need their system media packages for video playback. Other architectures and desktop combinations are not supported.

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

</details>

<details>
<summary><strong>Install from a release archive</strong></summary>

Download the archive and checksum from [Releases](https://github.com/antwny/aura/releases/latest), verify it, extract it and run `./install.sh --user`. Add `--system` for a system-wide installation.

</details>

<details>
<summary><strong>Build from source</strong></summary>

To build from source, install Rust and the dependencies in [CONTRIBUTING.md](CONTRIBUTING.md), then run:

```bash
git clone https://github.com/antwny/aura.git
cd aura
cargo build --release --locked
just install
```

</details>

## Under your control

Open Aura from your application menu, add a file or folder in Library, choose a display and apply a wallpaper. Find more backgrounds in Explore; adjust playback, audio and rotation in Settings.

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
<br />
  <img src="docs/public/assets/img/logo.svg" width="48" alt="Aura" />
  <p><strong>Bring your desktop to life.</strong></p>
  <a href="https://github.com/antwny/aura"><img src="https://img.shields.io/badge/Star%20on%20GitHub-181717?style=for-the-badge&amp;logo=github&amp;logoColor=white" alt="Star on GitHub" /></a>
  <a href="https://www.youtube.com/@antwny"><img src="https://img.shields.io/badge/YouTube-FF0000?style=for-the-badge&amp;logo=youtube&amp;logoColor=white" alt="YouTube" /></a>
  <a href="https://www.reddit.com/user/antw-ny/"><img src="https://img.shields.io/badge/Reddit-FF4500?style=for-the-badge&amp;logo=reddit&amp;logoColor=white" alt="Reddit" /></a>
 
  <a href="https://www.paypal.com/donate/?business=antwnyab@gmail.com&amp;no_recurring=0&amp;currency_code=USD"><img src="https://img.shields.io/badge/Donate-003087?style=for-the-badge&amp;logo=paypal&amp;logoColor=white" alt="Donate" /></a>
</div>
