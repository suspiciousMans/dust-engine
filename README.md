# Dust Engine

A lightweight Rust game engine (SDL2 + OpenGL) built around a PS2-era visual
style: low internal resolution upscaled with nearest-neighbor filtering,
per-vertex lighting, fog, optional vertex snapping and affine texture mapping,
and posterize/dither post-processing — all controlled by savable "shader
profiles" you can tweak live in an in-game editor GUI.

The engine and its demo game (`sandbox`) live side by side in one workspace,
so the sandbox doubles as both a working example and a dev-time level/shader
editor. Everything is documented in depth in **[GUIDE.md](GUIDE.md)** — this
README is just the quick tour.

## Quick start

```
cd dust-engine
cargo run -p sandbox
```

The first build compiles SDL2 from source and is slow (a minute or two);
subsequent builds are fast.

**Controls** (Edit mode): left-drag orbits the camera, scroll wheel zooms,
**F1** toggles the shader-profile panel, **F2** toggles the legacy level
editor panel, **Tab** cycles shader profiles, **F5** saves the current profile,
**F3** enters Play mode, **Escape** quits. **F4** opens the engine's docked
editor (viewport, hierarchy, inspector, gizmos, scenes and prefabs) in
`sandbox`, `mushroom_man` and `walkaround_demo`; `physics-sandbox` uses F1 for
it. Which key opens the dock is chosen by each game's `handle_event`, and is
being reworked, so check there if a key differs. Release builds have no editor.

## What's in it

- **Render pipeline** — opt-in hi-fi path (HDR, MSAA, per-pixel PBR, ACES tonemap; see GUIDE.md), plus the low-res offscreen framebuffer, per-vertex lighting/fog,
  vertex snapping, affine texture mapping, posterize/dither post-process,
  skybox, backface culling — all as savable, hot-swappable shader profiles
- **ECS** (`hecs`) with a legacy level editor GUI (F2) for placing/editing
  objects, lights, triggers, and particle emitters, all saved as
  human-readable RON, plus a docked editor (`EditorRuntime`, F4) with
  gizmos, undo, Play/Stop, RON scenes and prefabs
- **Systems and tests** — `Schedule`/`Resources`, effect components
  (`Lifetime`/`Fade`/`TextureOverride`), named audio tracks, `Tunables` and
  `Telemetry`, input action maps, skeletal animation, and a headless test
  harness (see GUIDE.md; none of these are used by the bundled games yet)
- **Turn-based multiplayer** (`net::turn`) — host-validated actions, per-seat hidden-information views, reconnect by token; see GUIDE.md
- **2026 additions** — per-profile bloom, rendered `Fade` alpha, height fog and
  fog volumes, a procedural modeling kit (`mesh::modeling`), save slots with
  versioning, local multiplayer slots, dialogue + flags, script
  spawn/despawn, and a layout-audit gallery harness. One short example each in
  **[docs/FEATURES.md](docs/FEATURES.md)**
- **Physics** — a small, readable RigidBody/Collider simulation (gravity,
  AABB/Sphere collision)
- **Object classes** — share mesh/texture/physics/behavior across many
  placed instances from one editable "class," like a lightweight prefab
- **Scripting** — Oxidized (`.ox` files, transpiled to Rust, hot-reloaded)
  for per-object behavior and scripted smoke tests, with native Rust as a
  drop-in alternative to a script for the same hooks (`docs/SCRIPTING-OXIDIZED.md`)
- **Character rigs** — segmented (non-skinned) rigid-part rigs with
  keyframed clips and smooth clip-to-clip blending
- **Particles**, **point lights**, **trigger volumes**, and simple
  **animation** (orbit/bob) as placeable level content
- **Audio** — procedural tones and real sample/OGG/MP3/WAV playback for SFX
  and looping level music
- **In-game HUD**, a **pause menu**, and **checkpoint save/load** (F9/F10)
  for Play mode
- **Gamepad support** alongside keyboard/mouse
- Release builds automatically strip out the dev-time editor entirely and
  boot straight into the game — see `package.ps1` / `package.sh` for shipping
  a standalone build

## Workspace layout

```
dust-engine/
  engine/            the reusable library — rendering, ECS, physics, scripting, etc.
  games/sandbox/      the demo game — also the template for starting a new one
  games/physics-sandbox/  small particle/physics toy; reference host for the docked editor (F1)
  games/mushroom_man/, games/walkaround_demo/  larger demos from the same template
  tools/oxc_scripts/   builds .ox scripts, prints the script API, migrates old .pss files
  new_game.ps1 / .sh   scaffold a new game from the sandbox template
  package.ps1 / .sh    builds a game in release mode, assembles a dist/ folder (`--zip` / `-Zip` adds a zip)
  docs/               ROADMAP.md (status), KNOWN-ISSUES.md, examples/
```

See **[GUIDE.md](GUIDE.md)** for the full breakdown of every module, how to
add a new game, and how to export a standalone build.
