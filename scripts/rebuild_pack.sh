#!/bin/bash
set -euo pipefail

# Resolve the repository root from this script's own location, so nothing here
# depends on where the checkout lives.
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/.." && pwd)"
cd "$REPO"

# Machine-local inputs (stock boot image, odin packer, odin libs, output copy
# target) live in scripts/rebuild_local.env, which is gitignored.
if [ -f "$HERE/rebuild_local.env" ]; then
  # shellcheck source=/dev/null
  . "$HERE/rebuild_local.env"
fi
: "${SKYWARD_ODIN_STOCK:?set SKYWARD_ODIN_STOCK in scripts/rebuild_local.env (path to the stock boot.img)}"
: "${SKYWARD_ODIN_PACK:?set SKYWARD_ODIN_PACK in scripts/rebuild_local.env (path to odin_pack.py)}"
: "${SKYWARD_ODIN_LIBS:?set SKYWARD_ODIN_LIBS in scripts/rebuild_local.env (odin-pack libs directory)}"

# A local build authenticates its update checks: skyward-net reads
# SKYWARD_GITHUB_TOKEN at compile time, so it has to be in the environment
# of the cargo build. The token itself stays outside the repository; only
# the path to it is named in the local env file. Without the file the
# build still goes through, and its update checks ask anonymously.
if [ -n "${SKYWARD_GITHUB_TOKEN_FILE:-}" ]; then
  SKYWARD_GITHUB_TOKEN="$(tr -d '\r\n' < "$SKYWARD_GITHUB_TOKEN_FILE")"
  if [ -z "$SKYWARD_GITHUB_TOKEN" ]; then
    echo "no GitHub token in $SKYWARD_GITHUB_TOKEN_FILE" >&2
    exit 1
  fi
  export SKYWARD_GITHUB_TOKEN
  echo "update checks: authenticated"
else
  echo "warning: SKYWARD_GITHUB_TOKEN_FILE unset in rebuild_local.env; update checks will be anonymous" >&2
fi

export PATH="$HOME/.cargo/bin:$PATH"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$HOME/android-ndk-r29}"
export ANDROID_NDK_ROOT="$ANDROID_NDK_HOME"

cargo ndk -t arm64-v8a --platform 30 build --release -p skyward
# The second system's first program is static: it runs before any system
# library is loaded. Its own target-dir keeps it out of skyward's build.
env RUSTFLAGS='-C target-feature=+crt-static' \
  cargo ndk -t arm64-v8a --platform 30 build --release -p skyward-system-init --target-dir target/system-init
cargo build --release -p skyward-pack
# Tool folders come from devices/<codename>.toml [tools] (shared tools/).
# SukiSU for xuanyuan is prepared from [sukisu] when stock images exist.
python3 "$SKYWARD_ODIN_PACK" \
  --stock "$SKYWARD_ODIN_STOCK" \
  --binary target/aarch64-linux-android/release/skyward \
  --system-init target/system-init/aarch64-linux-android/release/system-init \
  --config devices/odin.toml \
  --font resources/fonts/MiSansVF.ttf \
  --mono resources/fonts/KirkMono-Regular.ttf \
  --mono-license resources/fonts/KirkMono-OFL.txt \
  --task-profiles crates/skyward-pack/src/task_profiles.json \
  --mtp-rc crates/skyward-pack/src/mtp.rc \
  --libs-dir "$SKYWARD_ODIN_LIBS" \
  --magisk-dir tools/magisk \
  --magisk-alpha-dir tools/magisk-alpha \
  --magisk-runtime-dir tools/magisk-runtime \
  --patch-magisk tools/magisk-alpha \
  --magisk-recoverymode false \
  --magisk-qemu /usr/bin/qemu-aarch64-static \
  --partition boot \
  --out out/skyward-unified-odin.img
target/release/skyward-pack recovery \
  --stock stock/xuanyuan-recovery.img \
  --binary target/aarch64-linux-android/release/skyward \
  --system-init target/system-init/aarch64-linux-android/release/system-init \
  --config devices/xuanyuan.toml \
  --font resources/fonts/MiSansVF.ttf \
  --mono resources/fonts/KirkMono-Regular.ttf \
  --mono-license resources/fonts/KirkMono-OFL.txt \
  --out out/skyward-unified-xuanyuan.img
if [ -n "${SKYWARD_OUT_COPY:-}" ]; then
  cp -f out/skyward-unified-odin.img out/skyward-unified-xuanyuan.img "$SKYWARD_OUT_COPY/"
fi
sha256sum out/skyward-unified-odin.img out/skyward-unified-xuanyuan.img
echo DONE
