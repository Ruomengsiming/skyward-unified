#!/bin/bash
set -euo pipefail
export PATH="/home/han/.cargo/bin:$PATH"
export ANDROID_NDK_HOME=/home/han/android-ndk-r29
export ANDROID_NDK_ROOT="$ANDROID_NDK_HOME"
cd /home/han/build/skyward-unified
cargo ndk -t arm64-v8a --platform 30 build --release -p skyward
cargo build --release -p skyward-pack
# Tool folders come from devices/<codename>.toml [tools] (shared tools/).
# SukiSU for xuanyuan is prepared from [sukisu] when stock images exist.
python3 /mnt/f/DevCache/skyward_new/skyward/devices/odin/pack/odin_pack.py \
  --stock "/mnt/e/小米MIX4刷机/payload-dumper-go_64/img/boot.img" \
  --binary target/aarch64-linux-android/release/skyward \
  --system-init target/system-init/aarch64-linux-android/release/system-init \
  --config devices/odin.toml \
  --font resources/fonts/MiSansVF.ttf \
  --mono resources/fonts/KirkMono-Regular.ttf \
  --mono-license resources/fonts/KirkMono-OFL.txt \
  --task-profiles crates/skyward-pack/src/task_profiles.json \
  --mtp-rc crates/skyward-pack/src/mtp.rc \
  --libs-dir /mnt/f/DevCache/skyward_new/skyward/devices/odin/libs \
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
cp -f out/skyward-unified-odin.img out/skyward-unified-xuanyuan.img /mnt/e/MiMoProject/Skyward/out/
sha256sum out/skyward-unified-odin.img out/skyward-unified-xuanyuan.img
echo DONE
