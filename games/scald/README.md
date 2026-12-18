# SCALD
First-person horror in a boiling bathhouse kitchen. Five nights, a cook who hunts you, guests hung over the water, skin that peels. Three endings plus a death ending.

- Run: `cargo run -p scald`. WASD/mouse or pad, E/A act, F/X unlock shackles, Shift run, Ctrl/C crouch, Esc pause.
- Look: 480x270 3D, red/black/light-gray remap with neon passthrough, grain, heat shimmer, breathing walls.
- Code: `sim.rs` is the whole game headless (tests in `tests.rs`); `scene.rs` draws; `story.rs` holds all the words.
- Shots: `SCALD_SHOTS=/tmp/out [SCALD_ONLY=01,05] xvfb-run ./target/debug/scald`.
