# Changelog

## Unreleased
- Open-world building blocks: `terrain` (Heightmap + chunk LOD + noise), `lod` (level select, far `Landmark` impostors), `follow` (breadcrumb party follow), `camera_rail` (spline shots); renderer gets opt-in bloom (`Renderer::set_bloom`) and `uTime` (`set_time`) for composite shaders.
- New game `games/moonlit_war` (dark-fantasy valley; story text lives in `games/moonlit_war/story/story.ron`). `MOONLIT_SHOTS=dir` runs a screenshot tour.
- moonlit_war is now a playable demo: title/pause/settings/map/end-card interface, save/continue, 3 echoes, lantern-path puzzle, procedural audio, Oxidized scripts (`games/moonlit_war/scripts`), 25 tests.
- `pixel` module: CPU `PixelCanvas` (lines, rects, circles, polygons, sprites, 6x8 bitmap font) and `CrtPass` (phosphor persistence, scanlines, curvature, bloom, vignette, noise), plus `save_screenshot`.
- New game `games/phosphor` (green-phosphor NAV radar; story text lives in `games/phosphor/story/story.ron`).

- moonlit_war is a full game: five regions, sculpted models, lived-in dressing and lighting, found objects and journal, stalking watchers with a lantern flare, richer echo scenes, 50 tests.

## v0.1.0-dust
- Renamed Jame Engine → Dust Engine. Crate `engine` is now `dust_engine` (`use dust_engine::...`; Cargo: `dust_engine = { path = ".../engine" }`).
- Env var renamed: `JAME_TUNABLES` → `DUST_TUNABLES`.
- Editor config lives in `<assets>/.editor` and never contained "jame": no config migration needed.
- Scripting is Oxidized-only (`.pss` retired).
