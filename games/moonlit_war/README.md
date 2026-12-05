# Moonlit War (working title)

Third-person dark-fantasy walk through a valley where the night never ended.
Plan: see the project's "Moonlit War" plan doc. Built on the Dust engine.

```
cargo run -p moonlit_war --release        # WASD move, mouse look, Shift run, E rest at the fire, B bloom, Esc quit
MOONLIT_SHOTS=out/ xvfb-run -a ./target/debug/moonlit_war   # screenshot tour -> PNGs (no human needed)
```

## Where the story goes
Everything narrative lives in `story/story.ron` and every line there is a
`[STORY HOOK]` placeholder. Edit the RON file; no recompiling needed.

## What is engine and what is game
Engine (generic, reusable): `terrain`, `lod`, `follow`, `camera_rail`, bloom + `uTime` in the renderer.
Game: `world.rs` (valley, Riverblade, camp, far landmarks), `party.rs`, `gfx.rs` + `assets/shaders`, `story.rs`.

## Not done yet
- Small per-object logic is still Rust. The plan puts it in Oxidized (`.ox`); `oxidized` is not installed on
  the cloud machine this was built on, so no `.ox` could be compiled or checked.
- Only the Riverblade region, one echo and one camp scene exist; the other four regions are far landmarks only.
