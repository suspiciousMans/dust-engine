#!/usr/bin/env bash
# Runs inside the emulator: install, launch, wait, and print what happened.
PKG=com.dust.phosphor
adb install -r app-release.apk || exit 1
adb logcat -c
adb shell am start -W -n $PKG/com.dust.game.MainActivity
sleep 45
adb logcat -d > logcat.txt
adb exec-out screencap -p > screen.png
echo "=== focus ==="; adb shell dumpsys window | grep -E "mCurrentFocus|mFocusedApp" | head -3
echo "=== pid ==="; adb shell pidof $PKG | tee pid.txt
echo "=== log (game, SDL, crashes) ==="
grep -iE "phosphor|dreamscape|SDL|AndroidRuntime|FATAL|DEBUG|F libc|panic|EGL|GLES|UnsatisfiedLink" logcat.txt | tail -120
test -s pid.txt
