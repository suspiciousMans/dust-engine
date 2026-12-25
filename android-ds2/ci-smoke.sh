#!/usr/bin/env bash
# Runs inside the emulator: install, launch, wait, and print what happened.
PKG=com.dust.dreamscape2
adb install -r app-release.apk || exit 1
adb logcat -c
adb shell am start -W -n $PKG/com.dust.game.MainActivity
# sample the screen every 10 s for a minute: the picture must not be blank at the end
python3 -m pip install -q pillow >/dev/null 2>&1
for i in 1 2 3 4 5 6; do
  sleep 10
  adb exec-out screencap -p > shot_$i.png
  python3 - shot_$i.png <<'PY'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB")
print(sys.argv[1], im.size, len(im.getcolors(maxcolors=1 << 24) or []), "distinct colours")
PY
done
adb logcat -d > logcat.txt
adb exec-out screencap -p > screen.png
echo "=== focus ==="; adb shell dumpsys window | grep -E "mCurrentFocus|mFocusedApp" | tee focus.txt | head -3
echo "=== heartbeat ==="; grep -c ": frame " logcat.txt; grep ": frame " logcat.txt | tail -2
echo "=== pid ==="; adb shell pidof $PKG | tee pid.txt
echo "=== log (game, SDL, crashes) ==="
grep -iE "phosphor|dreamscape|SDL|AndroidRuntime|FATAL|DEBUG|F libc|panic|EGL|GLES|UnsatisfiedLink" logcat.txt | grep -v "EGL_emulation\|HostConnection\|libEGL\|Bugle\|FA  \|GAv4\|NetworkSecurity" | tail -80
if grep -qE "dlopen failed|UnsatisfiedLinkError|Could not load" logcat.txt; then echo "FAIL: a native library did not load:"; grep -E "dlopen failed|UnsatisfiedLinkError" logcat.txt | head -3; exit 1; fi
# something other than a blank screen must have been drawn
python3 -m pip install -q pillow >/dev/null 2>&1
python3 - <<'PY' || exit 1
from PIL import Image
im = Image.open("screen.png").convert("RGB")
cols = im.getcolors(maxcolors=1 << 24) or []
top = max(c for c, _ in cols) / (im.width * im.height)
print(f"screenshot {im.size}: {len(cols)} distinct colours, most common covers {top:.1%}")
if len(cols) < 8:
    print("FAIL: the screen is blank"); raise SystemExit(1)
PY
# the game must be alive AND not showing its own crash dialog / an ANR
if grep -qiE "crashed|game stopped|could not start|not responding|has stopped" focus.txt; then echo "FAIL: crash dialog is showing"; exit 1; fi
test -s pid.txt
