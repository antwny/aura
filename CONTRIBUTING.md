# Contributing to Aura 🌌

Thank you for your interest in contributing to **Aura**! 

Aura is designed to be a high-performance, rock-solid, and aesthetically native live wallpaper manager for Wayland desktops—including COSMIC, GNOME, KDE Plasma, and Niri—across Linux distributions. We welcome community contributions, bug reports, and feature proposals.

---

## 🛠️ Development Setup

### 1. Prerequisites
Ensure you have the required system and build dependencies installed:

```bash
# Arch Linux / CachyOS
sudo pacman -S mpv ffmpeg pkgconf wayland libxkbcommon pipewire clang just

# Pop!_OS 24.04 LTS / Ubuntu-based systems
sudo apt update
sudo apt install mpvpaper ffmpeg pkg-config libwayland-dev libxkbcommon-dev libpipewire-0.3-dev libclang-dev just
```

Install a current stable Rust toolchain compatible with the pinned libcosmic revision:
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### 2. Building & Running Locally
Clone the repository and build:

```bash
git clone https://github.com/antwny/aura.git
cd aura

# Check code for compilation issues
just check

# Run Aura in debug mode
just run

# Build an optimized release binary
just build
```

---

## 📐 Code Style & Guidelines

1. **Idiomatic Rust**: Keep code clean, readable, and strictly typed. Prefer zero-cost abstractions and non-blocking asynchronous patterns (`tokio`).
2. **libcosmic Best Practices**:
   - Use native `libcosmic` widgets (`widget::container`, `widget::column`, `widget::row`, `widget::button`).
   - Follow standard COSMIC design guidelines: preserve clean monochrome symbolic icons in navigation bars, avoid hardcoded emojis next to system toggles, and respect system dark/light accent theming.
   - For dialogs and file selection, rely on the XDG Desktop Portal (`rfd` with `xdg-portal`).
3. **Format & Quality Check**:
   Before committing changes, format and verify the codebase:
   ```bash
   cargo fmt --check
   cargo check
   ```

### Testing

For GNOME integration work, follow the staged
[development and validation plan](resources/gnome-wallpaper/DEVELOPMENT.md).
It includes baseline capture, development installation, layout, lifecycle and
visual regression gates.

```bash
# Fast, offline suite (what CI runs on every push/PR)
just test

# Network smoke probes against the real wallpaper catalogs. These are
# #[ignore]d because they depend on third-party sites; run them manually
# before touching a catalog parser or downloader.
just test-live
```

Tests isolate `HOME`/XDG paths through `src/test_support.rs`, so they never
touch your real configuration, cache, or wallpaper folders. Filesystem tests
use `tempfile` directories and must not share fixed paths between tests.

---

## 🚀 Submitting Changes

1. **Fork & Branch**: Create a feature branch off `main`:
   ```bash
   git switch -c feat/your-feature-name
   ```
2. **Commit Messages**: Write clear, descriptive commit messages following Conventional Commits (e.g. `feat: ...`, `fix: ...`, `refactor: ...`, `docs: ...`).
3. **Test**: Ensure the application launches smoothly, switches wallpapers across displays, and doesn't leak memory or background processes.
4. **Open a PR**: Submit a Pull Request describing your changes, with screenshots or terminal output if applicable.

---

## 💬 Community & Support

- **Bug Reports**: If you find an issue or unexpected behavior, open an issue on GitHub with steps to reproduce and system details (`cosmic-randr list`, GPU model, etc.).
- **License**: By contributing to Aura, you agree that your contributions will be licensed under the **GNU General Public License v3.0**.
