#!/usr/bin/env bash
# One-shot setup for a fresh cloud container: system libs for Dust + the Oxidized (.ox) compiler.
#   bash scripts/setup-cloud.sh            # idempotent; ~20 s for oxidized, plus apt time
# Then:  export PATH="$HOME/.local/bin:$PATH"    (the script prints this too)
# Env: OXIDIZED_SRC (default ~/oxidized)   OXIDIZED_REPO (default github.com/suspiciousMans/oxidized)
#      SKIP_APT=1 to skip the apt step.
set -euo pipefail

SRC="${OXIDIZED_SRC:-$HOME/oxidized}"
REPO="${OXIDIZED_REPO:-https://github.com/suspiciousMans/oxidized.git}"
BIN="$HOME/.local/bin"

if [ "${SKIP_APT:-0}" != 1 ] && command -v apt-get >/dev/null; then
  SUDO=""; [ "$(id -u)" -ne 0 ] && SUDO="sudo"
  $SUDO apt-get update -qq >/dev/null 2>&1 || true
  $SUDO apt-get install -y -qq libwayland-dev libxkbcommon-dev libgl1-mesa-dev \
    libasound2-dev libudev-dev libdbus-1-dev libgtk-3-dev xvfb >/dev/null
fi

command -v cargo >/dev/null || { echo "cargo not found" >&2; exit 1; }

if [ ! -d "$SRC/.git" ]; then
  git clone --depth 1 "$REPO" "$SRC"
else
  git -C "$SRC" pull --ff-only -q 2>/dev/null || echo "note: could not update $SRC, using it as is"
fi

log=$(mktemp); cargo build --release --manifest-path "$SRC/Cargo.toml" >"$log" 2>&1 || { cat "$log"; exit 1; }
mkdir -p "$BIN"
install -m 755 "$SRC/target/release/oxidized" "$BIN/oxidized"

export PATH="$BIN:$PATH"
echo "oxidized installed: $BIN/oxidized"
echo "add to your shell:  export PATH=\"$BIN:\$PATH\""
