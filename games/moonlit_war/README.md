# Moonlit War (working title)

Third-person dark-fantasy walk through a valley where the night never ended.
Plan: see the project's "Moonlit War" plan doc. Built on the Dust engine.

```
cargo run -p moonlit_war --release        # the game: title screen, then Begin
cargo test -p moonlit_war                 # 25 tests: sim rules, story file, save/settings, audio loops, .ox parity
MOONLIT_SHOTS=out/ xvfb-run -a ./target/debug/moonlit_war   # screenshot tour of every screen -> PNGs
```

Controls: WASD move, mouse look, Shift run, E rest at the fire, Q light the lantern path (on the ledge),
M map, Esc pause. Settings (sensitivity, FOV, pixel size, bloom, volume) and the save live in `$MOONLIT_HOME`
(default `./moonlit_saves`).

## The demo
Walk the valley to the Riverblade, climb the pilgrim steps, hear three echoes of the war (the foot of the steps,
the middle of the blade, the broken tip), light the Wizard's lantern path from the ledge to reach the tip, rest at
the fire between nights. The third echo ends the demo.

## Layout
`sim.rs` is the whole game with no window (`SimInput` in, state out; what the tests drive). `scene.rs` draws it,
`ui.rs` is the interface (painter-only, Inter, hairlines), `main.rs` is the glue, `audio.rs` synthesizes the sound.
`scripts/*.ox` are Oxidized scripts (campfire flicker, fog mood) built in the background; without a compiler the
same formulas run in Rust (`scripting.rs`, with a test that the two agree).

## Where the story goes
Everything narrative lives in `story/story.ron` and every line there is a
`[STORY HOOK]` placeholder. Edit the RON file; no recompiling needed.

## Not done yet
- Other four regions (far landmarks only), combat, skinned characters, shadows.
