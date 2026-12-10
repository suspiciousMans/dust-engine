# Changelog

## Unreleased
- Render styles (`dust_engine::style`): pick a whole look by name and switch at runtime. Presets `hifi`, `lightmapped` (2000s PC shooter: half-Lambert, Phong spec, bloom), `psx` (vertex lighting, affine UVs, vertex snap, 15-bit dither), `toon` (cel bands, ink outlines), `noir` (B&W with red accents, grain) and `pixel` (180p, 1px outlines, small palette). Custom styles load from RON with their own fragment body. Demo: `--example render_styles`.
- Renderer: `ColorGrade` (`set_color_grade`) for composite shaders that declare the `uGrade*` uniforms; `scene_size`, `resolution_scale`.
- Performance: particles draw instanced (one draw per mesh instead of one per particle); `PbrUniforms` resolves the built-in shader's ~60 uniform locations once per program (`SceneLighting::upload_to`, `PbrMaterial::upload_to`); `fade::begin_at` takes a cached location; sandbox, walkaround_demo and mushroom_man cache mesh uniform locations per program instead of re-resolving every frame and per draw; `ShaderVariantCache::destroy` frees programs on profile switches (they used to leak).
- New game `games/small_hours` (SMALL HOURS): first-person all-night diner, seven nights, six regulars with ledger secrets, storms and a rising lake, five endings, tutorial, 3 save slots, controller, PHOSPHOR-style palette CRT post, procedural audio, 17 tests.
- Open-world building blocks: `terrain` (Heightmap + chunk LOD + noise), `lod` (level select, far `Landmark` impostors), `follow` (breadcrumb party follow), `camera_rail` (spline shots); renderer gets opt-in bloom (`Renderer::set_bloom`) and `uTime` (`set_time`) for composite shaders.
- New game `games/moonlit_war` (dark-fantasy valley; story text lives in `games/moonlit_war/story/story.ron`). `MOONLIT_SHOTS=dir` runs a screenshot tour.
- moonlit_war is now a playable demo: title/pause/settings/map/end-card interface, save/continue, 3 echoes, lantern-path puzzle, procedural audio, Oxidized scripts (`games/moonlit_war/scripts`), 25 tests.
- `pixel` module: CPU `PixelCanvas` (lines, rects, circles, polygons, sprites, 6x8 bitmap font) and `CrtPass` (phosphor persistence, scanlines, curvature, bloom, vignette, noise), plus `save_screenshot`.
- New game `games/phosphor` (green-phosphor NAV radar; story text lives in `games/phosphor/story/story.ron`).

- moonlit_war is a full game: five regions, sculpted models, lived-in dressing and lighting, found objects and journal, stalking watchers with a lantern flare, richer echo scenes, 50 tests.

- `Input` tracks every connected controller: the old accessors merge all pads, new `pad_count`/`pad_id`/`pad_index`/`pad_left_stick`/`pad_right_stick`/`pad_n_axis`/`pad_button_down`/`pad_just_pressed`/`pad_buttons_just_pressed` address one pad (couch co-op).
- moonlit_war: couch co-op party mode (up to 4 players, lobby, per-character special moves, swap, dream shuffle, drop-in/out) and full controller support.
- moonlit_war: a sealed vault in every region. Two rune plates, one in each far corner, have to be held at once (they stay lit for 12s once left); it takes two players, or one who runs fast. Ten new notes inside, 64 tests.
- moonlit_war: "The Long Night". From the second night, resting at the fire starts a siege: shades walk in from every side, the party holds the fire with their specials, anyone touched goes down until a friend stands beside them. Optional in Settings. 72 tests.
- moonlit_war: party votes (in co-op every player picks and locks a choice; most votes wins, ties go to the leader) and the Stone Song, a camp memory game: four plates around the fire sing a phrase, the party walks it back, Brannoc tells something new. 78 tests.
- moonlit_war now uses the engine upgrade: conversations run on `dust_engine::dialogue` (Runner, Flags, party votes), three save slots on `dust_engine::save::SaveSlots` (Saves screen, save-to-slot from pause, old single save imported), ground fog defined as `dust_engine::fog::HeightFog` per region (also dulls the wind in mist), and bloom that swells with flares, singing stones and lit seal plates. 81 tests.

## v0.1.0-dust
- Renamed Jame Engine → Dust Engine. Crate `engine` is now `dust_engine` (`use dust_engine::...`; Cargo: `dust_engine = { path = ".../engine" }`).
- Env var renamed: `JAME_TUNABLES` → `DUST_TUNABLES`.
- Editor config lives in `<assets>/.editor` and never contained "jame": no config migration needed.
- Scripting is Oxidized-only (`.pss` retired).
