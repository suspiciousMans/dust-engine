# BLACKSEAM — plan

*A mining town goes dark. You are the Warden. Every lantern you place pushes the unknown back one tile.*

Idea #21 from the game list, built as a full 3D game in the Dust engine (not a terminal game): a top-down/orbit
city builder where **light is the map**. Mood: PHOSPHOR — lonely, hushed, a little wrong.

## The pitch
Blackseam was a lumen mine. The seam was solid daylight. Twenty years after the Company sank the deepest
shaft ("the Throat"), the sky over the valley stayed dusk and then the Dim came up out of the ground. The
Warden's lamp is the last thing that still burns. You rebuild the town from the Hearth outward, and you can
only build where the light already reaches. Past it, nothing is known, and it is coming for the lamps.

## How it plays (12 nights, ~50 min)
* **Light is the map.** Unlit tiles are black and unknown. Lanterns (Tallow Lamp r5, Lumen Lantern r8,
  Beacon r14) reveal ground, resources and ruins. You build only on lit tiles; a lantern can go on the very edge.
* **Economy.** Timber, Stone, Ore→Iron, Food, Tallow, Lumen. ~20 buildings: homes, camps, mines, smelter,
  cellar, chandlery, foundry, tavern, chapel, watch post, searchlight, bell tower, radio mast, names wall.
  Buildings only work while lit. Workers are assigned automatically by priority (0-3) you set.
* **Fuel.** Lanterns have tanks. A Lamplighter's Hall sends crews to refill and relight in range. No hall = they go out.
  Lived-in homes glow a little: a thriving town is its own light.
* **Day cycle (per night):** Dusk (build, 100 s) → the Dim rises (Hushes walk in from fissures, light shrinks, ~70 s)
  → Dawn reckoning (food, hope, new settlers, a story scene).
* **Hushes** cross the dark toward lights. Light slows and burns them. They snuff lanterns, frighten homes, take
  people. Overlapping light, Watch Posts, Searchlights and the Bell hold them. Lose = Hearth snuffed or hope 0.
* **Hope** drives productivity and immigration. **Pressure** (hidden until night 5): burning Lumen darkens the world.
  Tallow is clean but weak. The whole game is that tradeoff.
* **Tutorial** is Night 1 with Odell: action-gated steps (look, lamp, camp, cabin, lamplighter), skippable.
* **Controls:** mouse+keys or controller (stick cursor, A place, B cancel, bumpers cycle build wheel, triggers zoom,
  right stick rotate, Y ledger). 3 save slots + dawn autosave. Settings: pixel scale, bloom, volume, FOV, pace.

## Story (spoilers)
Cast: **Odell Rusk** (old foreman), **Nan Pellow** (14, apprentice lamplighter), **Brother Aubrey** (chapel
keeper), **Tamsin Vey** (Company dispatcher on the radio), **Inspector Dray** (Company), the **Warden** (you).
* N1 the Hearth still burns. Odell hands you the Warden's lamp. N2 first Hushes. They wear brass check tags.
* **Twist 1 (N3):** Nan reads a tag: *No. 114, D. Pellow* — her father. The Hushes are the miners who went down.
* **Twist 2 (N5):** The Company ledger: lumen is bottled daylight. *Every lumen burned darkens the sky a shade.*
  The Pressure meter appears. The more you light, the worse the night. Tallow lamps and the chandlery matter now.
* **Twist 3 (N7):** Tamsin's radio: the Relief train is coming — to collect a lumen quota. Rescue is a harvest.
* **Twist 4 (N10):** Odell signed the Deepening Order. The Hushes aren't attacking, they are carrying the light
  back down: lanterns burn what they were owed. Offerings at the Throat lull them.
* **Twist 5 (N12):** the Warden's lamp was never lit by oil. It is the day, kept by a Warden every generation.
  You choose what to do with it.
* **Endings (5):** SUNRISE (seal the seam, give the day back), ISLAND (Beacon: a town of light in endless dark),
  COMPANY (hand over the quota, the train takes you), DESCENT (walk down, join the Hushes), and the hidden
  THE LONG DAY (every tag returned, Pressure low, Nan and Odell trusted: the miners come home and the sky opens).

## Tech
* `games/blackseam` in dust-engine. `sim` has no window and is what tests drive (bot plays full runs to every ending).
* Renderer: custom mesh shader that samples a **light-map texture** (R light, G explored, B lumen tint, A dim ink),
  PS2-style vertex snap + posterize + engine bloom. Terrain chunk meshes; props baked per chunk; models from the
  modeling kit. Camera orbit with edge pan; cursor picks tiles.
* UI: egui painter-only with Inter, as Moonlit War. Dialogue via `dust_engine::dialogue` (flags in saves).
  Saves via `SaveSlots`. Audio procedural (wind, drones, bells, whispers, lamp hiss, hush chorus).
* Milestones (each merged to master): M1 renderer+light, M2 sim+economy, M3 Hushes+nights, M4 story+tutorial+endings,
  M5 UI/controller/saves/settings, M6 models+audio+polish, M7 bot tests+balance+packaging+install.
