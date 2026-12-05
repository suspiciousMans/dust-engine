# Changelog

## Unreleased
- `pixel` module: CPU `PixelCanvas` (lines, rects, circles, polygons, sprites, 6x8 bitmap font) and `CrtPass` (phosphor persistence, scanlines, curvature, bloom, vignette, noise), plus `save_screenshot`.
- New game `games/phosphor` (green-phosphor NAV radar; story text lives in `games/phosphor/story/story.ron`).

## v0.1.0-dust
- Renamed Jame Engine → Dust Engine. Crate `engine` is now `dust_engine` (`use dust_engine::...`; Cargo: `dust_engine = { path = ".../engine" }`).
- Env var renamed: `JAME_TUNABLES` → `DUST_TUNABLES`.
- Editor config lives in `<assets>/.editor` and never contained "jame": no config migration needed.
- Scripting is Oxidized-only (`.pss` retired).
