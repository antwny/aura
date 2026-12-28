# Justfile for Aura - Live Wallpaper Manager for Linux Wayland desktops

# Default recipe: build release binary
default: build

# Run Aura
run *args="":
    cargo run -- {{args}}

# Build release binary
build:
    cargo build --release

# Build debug binary
build-debug:
    cargo build

# Check code for errors and lints
check:
    cargo check

# Run the fast, offline test suite (unit + local integration tests)
test:
    cargo test

# Run network probes against the real wallpaper catalogs (slow, may fail
# when a third-party site changes; never part of the default suite)
test-live:
    cargo test -- --ignored --test-threads=1

# Validate desktop entry and AppStream metainfo
validate:
    @command -v desktop-file-validate >/dev/null 2>&1 && desktop-file-validate resources/io.github.antwny.aura.desktop || echo "desktop-file-validate not found"
    @command -v appstreamcli >/dev/null 2>&1 && appstreamcli validate --pedantic resources/io.github.antwny.aura.metainfo.xml || echo "appstreamcli not found"

# Build and smoke-test the x86_64 AnyLinux AppImage under target/appimage/
appimage:
    packaging/appimage/build.sh

# Format source code (if installed)
fmt:
    @command -v rustfmt >/dev/null 2>&1 && cargo fmt || echo "rustfmt not installed; skipping format"

# Run Clippy linter (if installed)
lint:
    cargo clippy --locked --all-targets

# Clean build artifacts
clean:
    cargo clean

# Install Aura binary, desktop file, icon, and AppStream metainfo for current user
install: build
    install -d "${HOME}/.local/bin"
    install -m 755 target/release/aura "${HOME}/.local/bin/aura"
    install -m 755 target/release/aura-effects "${HOME}/.local/bin/aura-effects"
    install -m 755 target/release/aura-depth "${HOME}/.local/bin/aura-depth"
    @if [ -f "packaging/mpvpaper" ]; then install -m 755 packaging/mpvpaper "${HOME}/.local/bin/mpvpaper"; elif [ -f "/usr/bin/mpvpaper" ]; then install -m 755 /usr/bin/mpvpaper "${HOME}/.local/bin/mpvpaper"; fi
    @if [ -f "packaging/mpvpaper-holder" ]; then install -m 755 packaging/mpvpaper-holder "${HOME}/.local/bin/mpvpaper-holder"; elif [ -f "/usr/bin/mpvpaper-holder" ]; then install -m 755 /usr/bin/mpvpaper-holder "${HOME}/.local/bin/mpvpaper-holder"; fi
    install -d "${HOME}/.local/share/applications"
    install -m 644 resources/io.github.antwny.aura.desktop "${HOME}/.local/share/applications/io.github.antwny.aura.desktop"
    sed -i "s|^Exec=aura switcher$|Exec=${HOME}/.local/bin/aura switcher|; s|^Exec=aura$|Exec=${HOME}/.local/bin/aura|; s|^TryExec=.*|TryExec=${HOME}/.local/bin/aura|" "${HOME}/.local/share/applications/io.github.antwny.aura.desktop"
    # Plasma sessions started by SDDM do not read shell rc files. environment.d
    # makes `aura switcher` resolvable from KDE global shortcuts after relogin.
    install -d "${HOME}/.config/environment.d"
    printf 'PATH=${HOME}/.local/bin:${PATH}\n' > "${HOME}/.config/environment.d/50-aura.conf"
    install -d "${HOME}/.local/share/icons/hicolor/scalable/apps"
    install -d "${HOME}/.local/share/icons/hicolor/scalable/actions"
    install -m 644 resources/icons/hicolor/scalable/apps/io.github.antwny.aura.svg "${HOME}/.local/share/icons/hicolor/scalable/apps/io.github.antwny.aura.svg"
    install -m 644 resources/icons/navbar-open-symbolic.svg "${HOME}/.local/share/icons/hicolor/scalable/actions/navbar-open-symbolic.svg"
    install -m 644 resources/icons/navbar-closed-symbolic.svg "${HOME}/.local/share/icons/hicolor/scalable/actions/navbar-closed-symbolic.svg"
    install -m 644 resources/icons/fire-symbolic.svg "${HOME}/.local/share/icons/hicolor/scalable/actions/fire-symbolic.svg"
    rm -f "${HOME}/.local/share/icons/hicolor/*/apps/io.github.antwny.aura.png"
    @command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${HOME}/.local/share/applications" 2>/dev/null || true
    @command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" 2>/dev/null || true
    install -d "${HOME}/.local/share/metainfo"
    install -m 644 resources/io.github.antwny.aura.metainfo.xml "${HOME}/.local/share/metainfo/io.github.antwny.aura.metainfo.xml"
    install -d "${HOME}/.local/share/doc/aura"
    install -m 644 resources/icons/sidebar/LICENSE "${HOME}/.local/share/doc/aura/LUCIDE-LICENSE"
    @echo "Aura successfully installed to ~/.local"

# Install system-wide to /usr/local (requires root privileges)
install-system: build
    install -d "/usr/local/bin"
    install -m 755 target/release/aura "/usr/local/bin/aura"
    install -m 755 target/release/aura-effects "/usr/local/bin/aura-effects"
    install -m 755 target/release/aura-depth "/usr/local/bin/aura-depth"
    @if [ -f "packaging/mpvpaper" ]; then install -m 755 packaging/mpvpaper "/usr/local/bin/mpvpaper"; elif [ -f "/usr/bin/mpvpaper" ]; then install -m 755 /usr/bin/mpvpaper "/usr/local/bin/mpvpaper"; fi
    @if [ -f "packaging/mpvpaper-holder" ]; then install -m 755 packaging/mpvpaper-holder "/usr/local/bin/mpvpaper-holder"; elif [ -f "/usr/bin/mpvpaper-holder" ]; then install -m 755 /usr/bin/mpvpaper-holder "/usr/local/bin/mpvpaper-holder"; fi
    install -d "/usr/local/share/applications"
    install -m 644 resources/io.github.antwny.aura.desktop "/usr/local/share/applications/io.github.antwny.aura.desktop"
    sed -i "s|^Exec=aura switcher$|Exec=/usr/local/bin/aura switcher|; s|^Exec=aura$|Exec=/usr/local/bin/aura|; s|^TryExec=.*|TryExec=/usr/local/bin/aura|" "/usr/local/share/applications/io.github.antwny.aura.desktop"
    install -d "/usr/local/share/icons/hicolor/scalable/apps"
    install -d "/usr/local/share/icons/hicolor/scalable/actions"
    install -m 644 resources/icons/hicolor/scalable/apps/io.github.antwny.aura.svg "/usr/local/share/icons/hicolor/scalable/apps/io.github.antwny.aura.svg"
    install -m 644 resources/icons/navbar-open-symbolic.svg "/usr/local/share/icons/hicolor/scalable/actions/navbar-open-symbolic.svg"
    install -m 644 resources/icons/navbar-closed-symbolic.svg "/usr/local/share/icons/hicolor/scalable/actions/navbar-closed-symbolic.svg"
    install -m 644 resources/icons/fire-symbolic.svg "/usr/local/share/icons/hicolor/scalable/actions/fire-symbolic.svg"
    rm -f "/usr/local/share/icons/hicolor/*/apps/io.github.antwny.aura.png"
    @command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "/usr/local/share/applications" 2>/dev/null || true
    @command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f -t "/usr/local/share/icons/hicolor" 2>/dev/null || true
    install -d "/usr/local/share/metainfo"
    install -m 644 resources/io.github.antwny.aura.metainfo.xml "/usr/local/share/metainfo/io.github.antwny.aura.metainfo.xml"
    @echo "Aura successfully installed to /usr/local"

# Uninstall user installation
uninstall:
    @if [ -f "${HOME}/.local/share/gnome-shell/extensions/aura-wallpaper@antwny.github.io/metadata.json" ]; then gnome-extensions disable aura-wallpaper@antwny.github.io 2>/dev/null || true; rm -rf "${HOME}/.local/share/gnome-shell/extensions/aura-wallpaper@antwny.github.io"; fi
    rm -f "${HOME}/.local/bin/aura"
    rm -f "${HOME}/.local/bin/aura-effects"
    rm -f "${HOME}/.local/bin/aura-depth"
    rm -f "${HOME}/.local/bin/mpvpaper"
    rm -f "${HOME}/.local/bin/mpvpaper-holder"
    rm -f "${HOME}/.local/share/applications/io.github.antwny.aura.desktop"
    rm -f "${HOME}/.config/environment.d/50-aura.conf"
    rm -f "${HOME}/.local/share/icons/hicolor/scalable/apps/io.github.antwny.aura.svg"
    rm -f "${HOME}/.local/share/icons/hicolor/scalable/actions/navbar-open-symbolic.svg" "${HOME}/.local/share/icons/hicolor/scalable/actions/navbar-closed-symbolic.svg" "${HOME}/.local/share/icons/hicolor/scalable/actions/fire-symbolic.svg"
    rm -f "${HOME}/.local/share/metainfo/io.github.antwny.aura.metainfo.xml"
    rm -f "${HOME}/.local/share/doc/aura/LUCIDE-LICENSE"
    @command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${HOME}/.local/share/applications" 2>/dev/null || true
    @command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" 2>/dev/null || true
    @echo "Aura uninstalled from ~/.local"

# Package binary and assets for release
package version="2.2.0": build
    @rm -rf "target/package/aura-v{{version}}-x86_64-linux"
    @mkdir -p "target/package/aura-v{{version}}-x86_64-linux"
    cp target/release/aura "target/package/aura-v{{version}}-x86_64-linux/"
    cp target/release/aura-effects "target/package/aura-v{{version}}-x86_64-linux/"
    cp target/release/aura-depth "target/package/aura-v{{version}}-x86_64-linux/"
    cp resources/io.github.antwny.aura.desktop "target/package/aura-v{{version}}-x86_64-linux/"
    cp resources/icons/hicolor/scalable/apps/io.github.antwny.aura.svg "target/package/aura-v{{version}}-x86_64-linux/"
    cp resources/icons/navbar-open-symbolic.svg resources/icons/navbar-closed-symbolic.svg resources/icons/fire-symbolic.svg "target/package/aura-v{{version}}-x86_64-linux/"
    cp resources/io.github.antwny.aura.metainfo.xml "target/package/aura-v{{version}}-x86_64-linux/"
    cp LICENSE "target/package/aura-v{{version}}-x86_64-linux/"
    cp resources/icons/sidebar/LICENSE "target/package/aura-v{{version}}-x86_64-linux/LUCIDE-LICENSE"
    @if [ -f "packaging/mpvpaper" ]; then cp packaging/mpvpaper "target/package/aura-v{{version}}-x86_64-linux/"; elif [ -f "/usr/bin/mpvpaper" ]; then cp /usr/bin/mpvpaper "target/package/aura-v{{version}}-x86_64-linux/"; fi
    @if [ -f "packaging/mpvpaper-holder" ]; then cp packaging/mpvpaper-holder "target/package/aura-v{{version}}-x86_64-linux/"; elif [ -f "/usr/bin/mpvpaper-holder" ]; then cp /usr/bin/mpvpaper-holder "target/package/aura-v{{version}}-x86_64-linux/"; fi
    cp packaging/install.sh "target/package/aura-v{{version}}-x86_64-linux/install.sh"
    cp packaging/uninstall.sh "target/package/aura-v{{version}}-x86_64-linux/uninstall.sh"
    chmod +x "target/package/aura-v{{version}}-x86_64-linux/install.sh"
    chmod +x "target/package/aura-v{{version}}-x86_64-linux/uninstall.sh"
    tar -czf "target/package/aura-v{{version}}-x86_64-linux.tar.gz" -C "target/package" "aura-v{{version}}-x86_64-linux"
    (cd target/package && sha256sum "aura-v{{version}}-x86_64-linux.tar.gz" > "aura-v{{version}}-x86_64-linux.tar.gz.sha256")
    @echo "Package created at target/package/aura-v{{version}}-x86_64-linux.tar.gz"
