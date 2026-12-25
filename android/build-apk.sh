#!/usr/bin/env bash
# Builds a sideloadable PHOSPHOR APK for arm64 Android (Ayaneo Pocket Air Mini).
# Needs: rustup target aarch64-linux-android, `cargo install cargo-ndk`,
# Android SDK + NDK (ANDROID_HOME, ANDROID_NDK_HOME), JDK 17, cmake, gradle 8.
# Output: android/app/build/outputs/apk/release/app-release.apk
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
APP=android/app/src/main
ABI=${ABI:-arm64-v8a}   # x86_64 builds the emulator test APK
case "$ABI" in arm64-v8a) TRIPLE=aarch64-linux-android;; x86_64) TRIPLE=x86_64-linux-android;; esac
JNI=$APP/jniLibs/$ABI
mkdir -p "$JNI" "$APP/assets"

# sdl2-sys copies SDL into target/<triple>/release/deps without creating it
mkdir -p target/$TRIPLE/release/deps

# 1. the game, as libmain.so (SDL's activity calls SDL_main in it)
cargo ndk -t $ABI build --release -p phosphor --lib
cp target/$TRIPLE/release/libmain.so "$JNI/libmain.so"

# 2. SDL2 itself, built by the sdl2-sys crate as a shared library
SDL_SO=$(find target/$TRIPLE/release/build -path '*/out/lib/libSDL2.so' | head -1)
cp "$SDL_SO" "$JNI/libSDL2.so"
HID_SO=$(find target/$TRIPLE/release/build -path '*/out/lib/libhidapi.so' | head -1 || true)
[ -n "$HID_SO" ] && cp "$HID_SO" "$JNI/libhidapi.so" || true
cp "$(find "$ANDROID_NDK_HOME" -path "*$TRIPLE/libc++_shared.so" | head -1)" "$JNI/"

# 3. SDL's Java glue, from the same SDL source the crate built
SDL_JAVA=$(ls -d ~/.cargo/registry/src/*/sdl2-sys-*/SDL/android-project/app/src/main/java/org/libsdl/app | head -1)
mkdir -p "$APP/java/org/libsdl"
rm -rf "$APP/java/org/libsdl/app"
cp -r "$SDL_JAVA" "$APP/java/org/libsdl/app"

# 4. assets
# the pak root is the game folder, so "assets/" and "story/" sit at the working directory
python3 android/make-pak.py "$APP/assets/assets.pak" "$ROOT/games/phosphor" assets story

# 5. the APK
cd android
gradle --no-daemon -Pabi=$ABI assembleRelease
echo "built: $PWD/app/build/outputs/apk/release/app-release.apk"
