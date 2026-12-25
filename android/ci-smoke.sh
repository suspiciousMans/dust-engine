#!/usr/bin/env bash
# Runs inside the emulator: install, launch, wait, and print what happened.
PKG=com.dust.phosphor
adb install -r app-release.apk || exit 1
adb logcat -c
adb shell am start -W -n $PKG/com.dust.game.MainActivity
sleep 45
adb logcat -d > logcat.txt
adb exec-out screencap -p > screen.png
echo "=== focus ==="; adb shell dumpsys window | grep -E "mCurrentFocus|mFocusedApp" | tee focus.txt | head -3
echo "=== pid ==="; adb shell pidof $PKG | tee pid.txt
echo "=== log (game, SDL, crashes) ==="
grep -iE "phosphor|dreamscape|SDL|AndroidRuntime|FATAL|DEBUG|F libc|panic|EGL|GLES|UnsatisfiedLink" logcat.txt | grep -v "EGL_emulation\|HostConnection\|libEGL\|Bugle\|FA  \|GAv4\|NetworkSecurity" | tail -80
if grep -qE "dlopen failed|UnsatisfiedLinkError|Could not load" logcat.txt; then echo "FAIL: a native library did not load:"; grep -E "dlopen failed|UnsatisfiedLinkError" logcat.txt | head -3; exit 1; fi
# the game must be alive AND not showing its own crash dialog / an ANR
if grep -qiE "crashed|game stopped|could not start|not responding|has stopped" focus.txt; then echo "FAIL: crash dialog is showing"; exit 1; fi
test -s pid.txt
