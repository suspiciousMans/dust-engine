# Dreamscape 2

A rebuild of Dreamscape on the Dust engine. You fall into dreams, collect lucidity shards, avoid or strike
the dream's inhabitants, and either wake up (keeping cards and dust) or go deeper. Every fifth depth is a
nightmare with a hunter.

## Open dreams
Dreams are small open worlds, sized by kind: a glimpse (one area), a dream (2x2 districts), a deep dream
(3x3) or an odyssey (4x3), around a beacon you can see from anywhere. In the bigger ones the shard is sealed
at the beacon until you find its pieces; memory caches roll random rewards; every dream has its own wish
(gather its pearls, umbrellas, lost shopping bags...); a fog-of-war map fills in as you look; quick pickups
build a lucid chain that multiplies dust; each dream ends with a rating. Several exits each lead to a named
next dream, so you choose where to fall. 55 dream types, six new mechanics (springs, ice, walkways, lanterns,
meteors, amber). Plan and research: `docs/OPEN_WORLD_PLAN.md`.

## Run
```
cargo run --release
```
Linux build deps: `libasound2-dev libudev-dev libgl1-mesa-dev libwayland-dev libxkbcommon-dev libdbus-1-dev`.

## Controls
WASD/arrows/stick move, Space/A jump (again in the air with Double Jump or Float), F/B strike,
Shift/E and X/Y abilities, mouse / arrows / right stick to look (always first person), Esc pause, H look at your hands, P photo mode, 1-3 / arrows / Enter to pick, R reroll, X skip.

## Comfort and touch to link
Settings has FIELD OF VIEW (60 to 110), HEAD BOB, SCREEN SHAKE, CROSSHAIR (off, dot, cross) and COLOUR-SAFE MARKERS
(exits in sky blue, orange and white). Touch to link, after LSD Dream Emulator: walk into any wall and keep leaning for
a moment; a ring fills and the dream takes you somewhere far off in it, or, once you hold its shard, through a door you
did not pick. Not in nightmares. Debug: `DREAMSCAPE_LINK=0..1` holds the ring.

## Things players asked for (after LSD Dream Emulator and Yume Nikki)
- **Dream chart**: each night is plotted UPPER/DOWNER (calm against frightened moments) and STATIC/DYNAMIC (moving against
  standing). It shows beside the morning journal, and the last five nights lean one door of each dream toward a mood
  (`chart.rs`).
- **Effects**: six hidden in far corners, one to a kind of dream (umbrella in Rainy Rooftops, lamp in the Clocktower,
  bicycle in Paper Town, cat in the Garden, small in the Dollhouse, frog in the Sunken City). G cycles what you wear
  (`effects.rs`). Debug: `DREAMSCAPE_EFFECT_NEAR=1`.
- **The Gray Man**: in about one dream in eight from depth 2, a gray figure in a hat walks slowly toward you through anything.
  If he reaches you, the rest of the night is not remembered: no flashbacks, no photos, a blank journal page (`gray.rs`).
  Debug: `DREAMSCAPE_GRAY=1` (or `front`).
- **Rare sightings**: ten things that happen about once in forty dreams (a whale in the sky, a train on no tracks, a second
  moon...), listed in MEMORIES > FINDS with the effects (`sightings.rs`). Debug: `DREAMSCAPE_SIGHTING=0..9`.
- **Dreams that age**: from the third visit to a kind of dream its colours fade toward sepia, dust hangs in the air, and a
  shrine near where you wake keeps a candle per visit (`aging.rs`).
- **Music**: it drops out for a moment before frightening things (the Gray Man, a turn, the shadow, a boss winding up). The
  Basement has a music box beside the stairs that plays the songs of dreams you have been to.
- **Secret rooms**: some dead ends are closed by a wall that is not there; walk through for dust (`secret.rs`). Debug:
  `DREAMSCAPE_SECRET=1`.
- **Soft hints**: once a dream, after a minute, the eye says one quiet line about what this dream is hiding (`hints.rs`).
- Other debug: `DREAMSCAPE_YAW=radians` turns the head for screenshots; `DREAMSCAPE_FINDS=1` with `DREAMSCAPE_SCREEN=memories`.

## Lucidity, postcards, journal
Lucidity replaces hearts: fear drains it (hits, nightmares, the dark), noticing raises it (notes, landmarks, H to look at
your hands). Above 80% you can jump once more in mid-air; at zero you wake up and the night is written in the morning
journal (kept in the save, leaf through it under MEMORIES > NIGHTS). P is photo mode: look, zoom, pick a look, Enter to keep a
postcard (a `Postcards` folder beside the save; in the browser it downloads). Reading a note first plays a short sepia
flashback through the place (Enter skips; reduced motion turns it off).
Debug env: `DREAMSCAPE_LUCID=0..1`, `DREAMSCAPE_HANDS=1`, `DREAMSCAPE_PHOTO=0..4`, `DREAMSCAPE_PHOTO_AT=frame`,
`DREAMSCAPE_PHOTO_SAVE=1`, `DREAMSCAPE_POSTCARDS=dir`, `DREAMSCAPE_SCREEN=journal` (`DREAMSCAPE_EARLY=1`),
`DREAMSCAPE_SCREEN=memories DREAMSCAPE_NIGHTS=1`.

## Features
55 dream themes in four sizes, 6 foe kinds, 9 dream mechanics, 12 twists, 8 abilities, 15 boons, 5 banes, combos,
nightmares with a boss, 11 ascension levels, daily dream, lucid store, 100-card booklet, codex,
24 achievements, settings, atomic saves with continue, procedural music and sound.

## Layout
`dream.rs` generation, `run.rs` run rules, `sim.rs` deterministic simulation, `bot.rs` autopilot used by tests,
`meta.rs` saves/cards/achievements, `flow.rs` screen state machine, `gfx/scene/ui/audio/main.rs` presentation.

## Models made in Blender
The giants, the NPCs, the other dreamers, the critters, the nightmare foes, the dream props (columns,
stairs, blooms, totems, doors, chairs, lamps, clocks), the hidden effects, the Gray Man, the rare
sightings and the basement's music box and furniture are sculpted in Blender by
`../tools/blender/build_models.py` (metaballs, lathed profiles and swept tubes, decimated to low poly).
It writes `assets/models/dreamscape.obj`, which `src/blend.rs` bakes into the binary; each part is drawn
as `Mesh::Blend(Part::…)` in one colour. To change a model, edit its function in the script and run
`pip install bpy && python3 ../tools/blender/build_models.py` (add `--preview dir/` for clay renders,
`--blend file.blend` to open the parts in Blender). Close-ups: `DREAMSCAPE_GIANT=kind,dist DREAMSCAPE_GIANT_VIEW=40,0.1`,
`DREAMSCAPE_NEAR_NPC=k DREAMSCAPE_CAM_YAW=-0.588`, `DREAMSCAPE_NEAR_CRITTER=Grazer` (Wisp, Hopper, Flutter, Crawler),
`DREAMSCAPE_MEET=id DREAMSCAPE_MEET_NEAR=1 DREAMSCAPE_CAM_YAW=meet`. With `DREAMSCAPE_CAM_YAW=0` (looking along -Z):
`DREAMSCAPE_FOES=Pacer,Stalker,...` stands foes in a row ahead, held still (`DREAMSCAPE_FOES_AT=metres`;
`none` just clears the floor), `DREAMSCAPE_PROPS=Pillar,Doorway,...` does the same with props,
`DREAMSCAPE_FX=Umbrella` lays an effect ahead, `DREAMSCAPE_FX_ROW=1` lays all six out, `DREAMSCAPE_WEAR=Lamp`
puts one on, `DREAMSCAPE_GRAY_AT=metres` stands the Gray Man ahead, and `DREAMSCAPE_SIGHT_NOW=i`
(`DREAMSCAPE_SIGHT_AGE=seconds`) shows a sighting. `DREAMSCAPE_DOOR_ROW=1` stands every kind of exit doorway in a row ahead. `DREAMSCAPE_HANDS=1` raises your hands at once (shoot at `DREAMSCAPE_SHOT_AT=30`..`60`); they are James's real hands, cut out of his video and photos by `python3 -I tools/handcut/cut.py VIDEO PHOTO_DIR` (u2net via `pip install rembg opencv-python-headless`, plus `pngquant`), which also writes `src/hand_pics.rs`. `DREAMSCAPE_HANDS_DEMO=1` plays every hand gesture in turn; add `DREAMSCAPE_REC=dir` to save each frame for a video. Hand emotes (hold V in play): `DREAMSCAPE_EMOTE=thumbs_up` plays one at frame `DREAMSCAPE_EMOTE_AT` (default 20); `DREAMSCAPE_WHEEL=wave` holds the wheel open on it; `DREAMSCAPE_EMOTE_DEMO=440` plays the wheel and every emote in turn (record with `DREAMSCAPE_REC=dir DREAMSCAPE_REC_FROM=430`). `DREAMSCAPE_NOCLAY=1` turns the clay look off (for comparisons); `DREAMSCAPE_NOFP=1` hides your hands. The claymation trial dream is the Garden (`scene::clay_level`); `DREAMSCAPE_CLAYLEVEL=Theme` tries it in another dream.

## Testing
`cargo test` runs headless tests, including a bot that finishes every theme at several depths and a
nightmare, plus full-run flow and save round-trips. Visual checks under `xvfb-run` using
`DREAMSCAPE_SCREEN`, `DREAMSCAPE_THEME`, `DREAMSCAPE_DEPTH`, `DREAMSCAPE_SEED`, `DREAMSCAPE_NIGHTMARE`,
`DREAMSCAPE_SHOT=/path.png`, `DREAMSCAPE_SHOT_AT=frames`, `DREAMSCAPE_AUTOPILOT=1`, `DREAMSCAPE_MUTE=1`,
`DREAMSCAPE_SAVE=/path` (save file).
Basement: `DREAMSCAPE_SCREEN=basement DREAMSCAPE_NOTES=n DREAMSCAPE_DREAMERS=n DREAMSCAPE_AT=room DREAMSCAPE_OVERHEAD=1`; stairs in a Lobby: `DREAMSCAPE_AT_STAIRS=1 DREAMSCAPE_SAVESEED=1`.

## Ported from the original
Twenty dream themes, twelve foe types, thirty abilities in five slots, the deck and hand scoring system, relics with pity-backed pulls, the lottery, tickets, daily fortune and streaks, the four-tab Lucid Store, pacts, forms, shareable `DS-XXXXX-XXXXX-XXXXX` dream codes, the lore (nine dreamers, notes found in dreams, a Memories screen), companions that ride along with a boon and a burden, and the ending. Twenty-five dreams in all: the original twenty, all seen in first person, plus five new ones (The Long Descent, The Tidal Atrium, Gale Terraces, The Hall of Doors, The Inverse Garden), with fourteen surface patterns and a per-dream texture warp, and sixteen twists including Upside Down and Echo.

## Not carried over yet
Co-op (skipped for now), Steam, the extra hard-mode rules (shard rules, tunnel vision, pressure, tactics), secret rooms and the moth shop, pack merge and fusion.

## Look per mood

Each dream mood borrows a render style from the engine (`src/mood.rs`): Uncanny is PSX (vertex snap, swimming
textures, fat texels), Playful is toon (cel bands, ink outline), Vast is lightmapped (half-lambert, Blinn, bloom),
nightmares are noir (greyscale, red kept, hard shadows, grain). Spirit and Trippy keep the game's own look. The
strength fades with the lore act (100/70/40/15%). Settings > DREAM LOOK: MOOD / OFF / PSX / TOON / NOIR / LIGHTMAP /
PIXEL. It is one `uStyle` uniform in the mesh shaders plus the composite grade, so no extra passes (web-cheap).
Debug: `DREAMSCAPE_STYLE=psx|toon|noir|lightmap|pixel|off`, `DREAMSCAPE_ACT=0..3`.

## Story in Oxidized scripts

Some of the story's words are decided by `story/story.ox` (the Oxidized language, run by the engine's
script runtime): the chapter card for each act, the eye's line when you put a note down, the shadow's lines in the
final talk (they change with what you did) and the turn announcements (they can change with depth). The Rust text in
`lore.rs`, `story.rs` and `turns.rs` is the fallback whenever the script gives no answer.

How it works: the game calls the script's one hook, `on_trigger_enter(query)`, with numbers in flags (`a` act, `d` depth,
`listened`, `fought`, ...), and the script replies with `ui_text(slot, text)`. The queries and slots are listed at the top
of `story/story.ox`; the glue is `src/storyscript.rs`.

The scripts ship pre-compiled: `src/story_gen.rs` is generated Rust, so players need neither `oxidized` nor `rustc`, and
the web build runs the same code. After editing `story/story.ox`, regenerate and commit the result:

```
SKIP_APT=1 bash path/to/dust-engine/scripts/setup-cloud.sh && export PATH=$HOME/.local/bin:$PATH   # once: installs oxidized
cargo build --release -p oxc_scripts --manifest-path path/to/dust-engine/Cargo.toml
path/to/dust-engine/target/release/oxc_scripts static story --out src/story_gen.rs --engine-path dust_engine
cargo test --release     # storyscript tests check the script loads and answers
```

Oxidized has no string methods, only free functions (`starts_with(s, p)`, `replace(s, a, b)`), and a script `ui_text`
answer with a missing slot is treated as no answer.

## House style: the night-printed journal
Every dream is drawn like an engraving pulled on warm paper, and every screen is set like the journal it is
printed in. Shaders: `mesh.frag` cuts shadows with screen-space hatching (cross-hatched in deep shade) and inks
the contours of props and beings; `sky.frag` rules the sky with lines of latitude and outlines the clouds;
`post.frag` lays the frame between one ink and one paper, inks edges, adds paper tooth and a plate-mark vignette
(amount in overlay slot `look::PRINT_SLOT`, from `Mood::print()`; the retro looks keep their own character).
Interface: `src/plate.rs` holds the inks (bone, night, rubric red, ochre, verdigris, madder), the type (IM Fell
English roman, italic and small caps; IBM Plex Mono for keys only, both OFL) and the pieces (plates, rules,
lozenges, keycaps, dotted leaders, the engraved eye). Lines written in capitals are set in small capitals.
