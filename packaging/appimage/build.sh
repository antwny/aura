#!/usr/bin/env bash
set -Eeuo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)"
LOCK="$ROOT/packaging/appimage/tools.lock"
VERSION="${1:-$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n 1)}"
OUTDIR="${2:-$ROOT/target/appimage}"
CANDIDATE_ID="${3:-}"

fail() {
    printf 'AppImage build: %s\n' "$*" >&2
    exit 1
}

for tool in cargo curl git meson ninja pacman patchelf sha256sum strace tar desktop-file-validate appstreamcli; do
    command -v "$tool" >/dev/null 2>&1 || fail "required build tool not found: $tool"
done

[[ "$(uname -m)" == x86_64 ]] || fail "only x86_64 builds are supported"
# A local CachyOS x86-64-v3 build passed tests on AVX2 machines but silently
# exited on an Intel N5000. The AppDir bundles host C libraries, so the Rust
# target alone cannot make an optimized host package portable.
for package in glibc mesa ffmpeg mpv cava; do
    package_arch="$(LC_ALL=C pacman -Qi "$package" | awk '$1 == "Architecture" { print $3; exit }')"
    [[ "$package_arch" == x86_64 ]] ||
        fail "$package is $package_arch; build in the pinned official Arch x86_64 environment, not a v3/v4 host"
done
export RUSTFLAGS="-C target-cpu=x86-64"
unset CARGO_ENCODED_RUSTFLAGS
export CFLAGS="-march=x86-64 -mtune=generic"
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+([+-][A-Za-z0-9.-]+)?$ ]] || fail "invalid version: $VERSION"
[[ -z "$CANDIDATE_ID" || "$CANDIDATE_ID" =~ ^[A-Za-z0-9._-]+$ ]] || fail "invalid candidate identifier"

read_lock() {
    sed -n "s/^$1=//p" "$LOCK"
}

QUICK_SHARUN_URL="$(read_lock quick_sharun_url)"
QUICK_SHARUN_SHA="$(read_lock quick_sharun_sha256)"
MPVPAPER_COMMIT="$(read_lock mpvpaper_commit)"
RUST_TOOLCHAIN="$(read_lock rust_toolchain)"
[[ "$(rustc --version)" == *" $RUST_TOOLCHAIN "* ]] || fail "expected rustc $RUST_TOOLCHAIN"

PACKAGE_VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n 1)"
[[ "$VERSION" == "$PACKAGE_VERSION" ]] || fail "requested $VERSION, Cargo.toml is $PACKAGE_VERSION"

ARTIFACT="Aura-v${VERSION}${CANDIDATE_ID:+-${CANDIDATE_ID}}-x86_64.AppImage"
INTEGRATOR="${ARTIFACT%.AppImage}-integrate.sh"
mkdir -p "$OUTDIR" "$ROOT/target/appimage"
OUTDIR="$(cd -- "$OUTDIR" && pwd -P)"
for path in "$OUTDIR/$ARTIFACT" "$OUTDIR/$ARTIFACT.sha256" "$OUTDIR/$ARTIFACT.components.json" "$OUTDIR/$INTEGRATOR"; do
    [[ ! -e "$path" ]] || fail "refusing to overwrite existing output: $path"
done

WORKDIR="$(mktemp -d "$ROOT/target/appimage/.build-${VERSION}.XXXXXX")"
cleanup() {
    if [[ "${AURA_KEEP_WORKDIR:-0}" == 1 ]]; then
        printf 'Keeping AppImage work directory for inspection: %s\n' "$WORKDIR" >&2
        return
    fi
    rm -rf -- "$WORKDIR"
}
trap cleanup EXIT

APPDIR="$WORKDIR/AppDir"
MPVPAPER_SRC="$WORKDIR/mpvpaper-src"
MPVPAPER_ROOT="$WORKDIR/mpvpaper-root"
mkdir -p "$APPDIR" "$MPVPAPER_ROOT"

cargo build --release --locked --manifest-path "$ROOT/Cargo.toml"

git -C "$WORKDIR" init --quiet "$MPVPAPER_SRC"
git -C "$MPVPAPER_SRC" fetch --quiet --depth 1 https://github.com/GhostNaN/mpvpaper.git "$MPVPAPER_COMMIT"
git -C "$MPVPAPER_SRC" checkout --quiet --detach FETCH_HEAD
[[ "$(git -C "$MPVPAPER_SRC" rev-parse HEAD)" == "$MPVPAPER_COMMIT" ]] || fail "mpvpaper source commit mismatch"
git -C "$MPVPAPER_SRC" apply --check "$ROOT/packaging/appimage/mpvpaper-lc-numeric.patch"
git -C "$MPVPAPER_SRC" apply "$ROOT/packaging/appimage/mpvpaper-lc-numeric.patch"
meson setup "$WORKDIR/mpvpaper-build" "$MPVPAPER_SRC" --prefix=/usr
ninja -C "$WORKDIR/mpvpaper-build"
DESTDIR="$MPVPAPER_ROOT" meson install -C "$WORKDIR/mpvpaper-build"

for tool in ffmpeg cava pactl; do
    command -v "$tool" >/dev/null 2>&1 || fail "runtime helper not found: $tool"
done
MPVPAPER_BIN="$MPVPAPER_ROOT/usr/bin/mpvpaper"
MPVPAPER_HOLDER_BIN="$MPVPAPER_ROOT/usr/bin/mpvpaper-holder"
[[ -x "$MPVPAPER_BIN" && -x "$MPVPAPER_HOLDER_BIN" ]] || fail "pinned mpvpaper build did not install both runtime executables"

VERSIONED_DESKTOP="$APPDIR/io.github.antwny.aura.desktop"
sed \
    -e 's/^TryExec=.*/TryExec=AppRun/' \
    -e 's/^Exec=aura switcher$/Exec=AppRun switcher/' \
    -e 's/^Exec=aura$/Exec=AppRun/' \
    "$ROOT/resources/io.github.antwny.aura.desktop" > "$VERSIONED_DESKTOP"

install -D -m 644 "$VERSIONED_DESKTOP" "$APPDIR/usr/share/applications/io.github.antwny.aura.desktop"
install -D -m 644 "$ROOT/resources/io.github.antwny.aura.metainfo.xml" "$APPDIR/usr/share/metainfo/io.github.antwny.aura.metainfo.xml"
install -D -m 644 "$ROOT/resources/icons/hicolor/scalable/apps/io.github.antwny.aura.svg" "$APPDIR/usr/share/icons/hicolor/scalable/apps/io.github.antwny.aura.svg"
install -D -m 644 "$ROOT/resources/icons/navbar-open-symbolic.svg" "$APPDIR/usr/share/icons/hicolor/scalable/actions/navbar-open-symbolic.svg"
install -D -m 644 "$ROOT/resources/icons/navbar-closed-symbolic.svg" "$APPDIR/usr/share/icons/hicolor/scalable/actions/navbar-closed-symbolic.svg"
install -D -m 644 "$ROOT/resources/icons/fire-symbolic.svg" "$APPDIR/usr/share/icons/hicolor/scalable/actions/fire-symbolic.svg"
install -D -m 644 "$ROOT/LICENSE" "$APPDIR/usr/share/licenses/aura/LICENSE"
install -D -m 644 "$ROOT/resources/icons/sidebar/LICENSE" "$APPDIR/usr/share/licenses/aura/LUCIDE-LICENSE"

export APPDIR
export ICON="$APPDIR/usr/share/icons/hicolor/scalable/apps/io.github.antwny.aura.svg"
export DESKTOP="$VERSIONED_DESKTOP"
export MAIN_BIN=aura
export OUTPATH="$WORKDIR"
# libEGL/libGL are already pulled in by the binaries. Bundle their matching
# Mesa drivers too; mixing the build host's EGL with a guest's DRI modules
# breaks software-rendered COSMIC sessions (llvmpipe in virtual machines).
export DEPLOY_OPENGL=1
export DEPLOY_VULKAN=1
export DEPLOY_VULKAN_ALL=1
# Software-rendered COSMIC VMs use llvmpipe, so the LLVM-backed Mesa build is
# intentional until a pinned debloated Mesa build passes the full GPU matrix.
export I_WANT_FAT_APPIMAGE=1
export DEPLOY_PIPEWIRE=1
# The explicit --make-appimage invocation below builds it once after deploy.
export OUTPUT_APPIMAGE=0
export STRACE_MODE=1
export STRACE_TIME=3
export STRACE_BINARY="aura aura-effects aura-depth mpvpaper mpvpaper-holder ffmpeg cava pactl"

curl --fail --location --retry 3 --silent --show-error "$QUICK_SHARUN_URL" -o "$WORKDIR/quick-sharun.sh"
printf '%s  %s\n' "$QUICK_SHARUN_SHA" "$WORKDIR/quick-sharun.sh" | sha256sum --check --status || fail "quick-sharun SHA-256 mismatch"
chmod 755 "$WORKDIR/quick-sharun.sh"

{
    "$WORKDIR/quick-sharun.sh" \
        "$ROOT/target/release/aura" \
        "$ROOT/target/release/aura-effects" \
        "$ROOT/target/release/aura-depth" \
        "$MPVPAPER_BIN" \
        "$MPVPAPER_HOLDER_BIN" \
        "$(command -v ffmpeg)" \
        "$(command -v cava)" \
        "$(command -v pactl)"
    "$WORKDIR/quick-sharun.sh" --make-appimage
    desktop-file-validate "$VERSIONED_DESKTOP"
    desktop-file-validate "$APPDIR/usr/share/applications/io.github.antwny.aura.desktop"
    appstreamcli validate --pedantic "$APPDIR/usr/share/metainfo/io.github.antwny.aura.metainfo.xml"

    for binary in aura aura-effects aura-depth mpvpaper mpvpaper-holder ffmpeg cava pactl; do
        [[ -x "$APPDIR/bin/$binary" ]] || fail "AppDir is missing executable $binary"
    done
    [[ -e "$APPDIR/lib/dri/swrast_dri.so" ]] ||
        fail "AppDir is missing Mesa's llvmpipe/swrast driver"
    [[ -x "$APPDIR/AppRun" ]] || fail "AppDir is missing AppRun"
    "$APPDIR/bin/aura" --version
    "$APPDIR/bin/aura" status
    "$APPDIR/bin/mpvpaper" -h >/dev/null
    "$APPDIR/bin/mpvpaper-holder" -h >/dev/null
    "$APPDIR/bin/ffmpeg" -version >/dev/null
    "$APPDIR/bin/cava" --version >/dev/null
    "$APPDIR/bin/pactl" --version >/dev/null

    generated_images=("$WORKDIR"/*.AppImage)
    [[ "${#generated_images[@]}" == 1 ]] || fail "expected quick-sharun to create exactly one AppImage"
    local_image="${generated_images[0]}"
    if [[ "$local_image" != "$WORKDIR/$ARTIFACT" ]]; then
        mv -- "$local_image" "$WORKDIR/$ARTIFACT"
        local_image="$WORKDIR/$ARTIFACT"
    fi
    [[ -s "$local_image" ]] || fail "appimagetool did not create $ARTIFACT"
    mkdir "$WORKDIR/extracted"
    (cd "$WORKDIR/extracted" && "$local_image" --appimage-extract >/dev/null)
    extracted="$WORKDIR/extracted/squashfs-root"
    [[ -x "$extracted/AppRun" && -x "$extracted/bin/aura" ]] || fail "AppImage extraction is incomplete"
    for binary in aura aura-effects aura-depth mpvpaper mpvpaper-holder ffmpeg cava pactl; do
        [[ -x "$extracted/bin/$binary" ]] || fail "extracted AppImage is missing $binary"
    done
    [[ -e "$extracted/lib/dri/swrast_dri.so" ]] ||
        fail "extracted AppImage is missing Mesa's llvmpipe/swrast driver"
    (cd "$WORKDIR/extracted" && "$local_image" --appimage-extract-and-run --version)

    cp -- "$local_image" "$OUTDIR/$ARTIFACT"
    chmod 755 "$OUTDIR/$ARTIFACT"
    (cd "$OUTDIR" && sha256sum "$ARTIFACT" > "$ARTIFACT.sha256")
    cat > "$OUTDIR/$ARTIFACT.components.json" <<EOF
{
  "app": "Aura",
  "version": "$VERSION",
  "architecture": "x86_64",
  "format": "AnyLinux AppImage (sharun)",
  "anylinux_commit": "$(read_lock anylinux_appimages_commit)",
  "quick_sharun_sha256": "$QUICK_SHARUN_SHA",
  "sharun_version": "$(read_lock sharun_version)",
  "appimagetool_version": "$(read_lock appimagetool_version)",
  "mpvpaper_commit": "$MPVPAPER_COMMIT",
  "rust_toolchain": "$RUST_TOOLCHAIN",
  "components": ["aura", "aura-effects", "aura-depth", "mpvpaper", "mpvpaper-holder", "ffmpeg", "cava", "pactl"],
  "gpu_drivers": "bundled Mesa OpenGL/Vulkan (host kernel driver and NVIDIA integration still required)",
  "graphical_validation": "not implied by CLI smoke tests"
}
EOF
    install -m 755 "$ROOT/packaging/appimage/integrate.sh" "$OUTDIR/$INTEGRATOR"
} 2>&1 | tee "$OUTDIR/$ARTIFACT.log"

printf 'Built %s\nChecksum: %s\nManifest: %s\n' \
    "$OUTDIR/$ARTIFACT" "$OUTDIR/$ARTIFACT.sha256" "$OUTDIR/$ARTIFACT.components.json"
