# PHOSPHOR

A green-phosphor night shift at the edge of an asteroid belt. You are the Signal
Technician of Beacon Station VESPER-7. Plan: see the project's PHOSPHOR plan doc.

Status: milestones 1 and 2 (the look, and a playable NAV radar). SURVEY, STATION
and COMMS are placeholders ("OFFLINE").

## Run

```
cargo run -p phosphor
```

## Controls (NAV)

| Input | Action |
|---|---|
| Mouse / arrows / WASD | move the cursor (Shift = faster) |
| Left click / Enter | add a waypoint to the selected ship's corridor; click the station to lock the corridor home |
| Right click / Backspace | remove the last waypoint |
| Tab | select the next ship |
| Space | beacon pulse: lights up rocks around the station (5 s recharge) |
| F1 to F4 | switch console tab; F5 reloads `story/story.ron` |
| Esc | quit |

Rocks drift and only show when the beacon sweep or a pulse touches them, then
fade like phosphor afterglow. Ships fly the corridor you draw with their own
inertia; unsteady pilots weave, nervous ones slow down near rocks they cannot
see. Log them all home.

## Writing the story

* **`story/story.ron`**: boot text, per-night handover logs, and every pilot's
  greeting / thanks / lost line. Lines marked `STORY` are placeholders.
  Press F5 in game to reload without restarting.
* **`src/story.rs`, `on_event`**: the single place where game events
  (ship arrives, ship home, ship lost, beacon pulse, night start) become text.
  Add branches, flags and the haunting here.

## Screenshots / CI

```
ENGINE_NOVSYNC=1 xvfb-run -a -s "-screen 0 1280x800x24" \
  cargo run -p phosphor -- --shot out.png --autoplay --frames 900
```

Flags: `--shot <png>`, `--frames N` (fixed 1/60 s steps), `--autoplay` (a demo
player plots corridors), `--seed N`, `--tab survey|station|comms`, `--boot`.
