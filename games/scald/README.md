# SCALD
Co-op horror comedy: up to four friends are the night scullions of a boiling bathhouse kitchen. Five nights, a nine-foot cook named Harrow who hunts you, guests hung over the soup, skin that peels, three endings plus a death ending. Solo works too.

- Run: `cargo run -p scald`. WASD/mouse or pad, E/A act, F/X unlock shackles, Q/Y quack, G/RB shove, R/D-pad-left drop soap, Shift run, Ctrl/C crouch, Esc pause, H/J hat and colour.
- Friends: one person picks HOST WITH FRIENDS (TCP port 7777); the others pick JOIN A FRIEND and type the host's IP. Same wifi works; over the internet use a Tailscale/Radmin/ZeroTier address or forward the port.
- Chaos: die and you become a flying rubber duck whose quacks lure Harrow. Drop soap so Harrow (or a friend) slips. Shove friends into the steam.
- Look: 480x270 3D, red/black/light-gray remap with neon passthrough, grain, heat shimmer, breathing walls. Characters and props are Blender models.
- Models: `python3 tools/make_models.py` (needs `pip install bpy`) rebuilds `models/*.bin`.
- Code: `sim.rs` is the whole game headless (27 tests in `tests.rs`, including real-socket netplay); `net.rs` is host/client; `scene.rs` draws; `story.rs` holds all the words.
- Shots: `SCALD_SHOTS=/tmp/out [SCALD_ONLY=01,05] xvfb-run ./target/debug/scald`.
