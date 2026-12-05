# PHOSPHOR

A green-phosphor night shift at the edge of an asteroid belt. You are the keeper of VESPER-7, the beacon
that guides ships through the Halden Drift. Seven nights, one inbox, one dish, one cold room.

```
cargo run -p phosphor            # play (ENGINE_NOVSYNC=1 xvfb-run -a ... in a container)
cargo test -p phosphor           # 88 tests: sim, UI fit, story validation, every ending
```

## How it plays

| Tab | What you do |
|---|---|
| NAV (F1) | Plot lanes for ships by clicking waypoints; rocks are only visible after the sweep lights them. SPACE fires a loud manual pulse. |
| SURVEY (F2) | Tune frequency and gain on the dish until a source locks. Seven tones found across the nights form the Choir's key. |
| STATION (F3) | Share a six-unit reactor between BEACON, DISH and HEAT; reset tripped breakers (hold ENTER); watch the three cameras. |
| COMMS (F4) | Read messages and documents, answer them. Replies set story flags. Some expire. |

Between nights: the log entry you write, and the shop (upgrades).

## Where things live

- `story/story.ron` is the whole story: seven nights (`cues`), `threads` (the inbox), `targets` (survey finds),
  `pilots`, `lines`, and four `endings`. Edit it and press F5 in-game to reload. A test validates every reference.
- `ox/phosphor.ox` is game logic in Oxidized (signal lock, scope trace, heartbeat). Rebuild with
  `bash games/phosphor/scripts/build-ox.sh` (needs `oxidized`; see `docs/SCRIPTING-OXIDIZED.md`). A test fails if
  `src/ox_gen.rs` is stale.
- `src/shift.rs` runs a night; `nav.rs` the radar sim; `survey.rs`, `station.rs`, `comms.rs` the other tabs;
  `report.rs` the end-of-night ledger and shop; `game.rs` the state machine; `audio.rs` procedural sound.
- UI rules (4 px grid, four greens, amber reserved for the mug, the cat's eyes and Mara) are in `kit.rs` and `palette.rs`.

## Dev flags (with `--shot out.png`)

`--night N --tab T --cam C --lean --autoplay --nobot --tune --ff --frames N --step S --seed S --phase title|boot|help`.
`--ff` plays the earlier nights with the scripted player first, so the inbox and survey are populated.
