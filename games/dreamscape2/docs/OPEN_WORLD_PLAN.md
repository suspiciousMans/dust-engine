# Open-world dreams: plan

Goal: dreams stop being single linear levels and become small open worlds whose size,
shape and character depend on the kind of dream. Level transitions between dreams stay.
55 dream types (the 25 we have plus 30 new ones), and the hooks that keep players playing.

## 1. Research: what hooks players (and what we take from it)

| Principle | Source idea | What it becomes here |
|---|---|---|
| Gravity / "triangle rule" | Breath of the Wild hides points of interest behind silhouettes so curiosity pulls you forward | Every medium+ dream has a **landmark** (a tall beacon at the hub) seen from everywhere, and districts with their own silhouettes |
| Diverse points of interest | POI diversity rule: vary what is found, not only where | Districts, **memory caches**, **wish tokens**, shard pieces, lanterns, exits, notes |
| Variable rewards | Variable-ratio schedules keep anticipation high (loot, RNG) | Caches roll a rarity (common to jackpot) with a coloured reveal |
| Curiosity / information gaps | Curiosity research: show the player that something is unknown | Fog-of-war **minimap**, "?" counters for caches and wish tokens per dream |
| Completion (Zeigarnik) | Unfinished sets nag | **Atlas** of 55 dreams, explored % per dream, wish per dream, 100% bonus |
| Agency / meaningful choice | Choice between known risks | Medium+ dreams have **several exits**, each labelled with the next dream and its size |
| Flow, momentum and juice | Feedback loops, combo meters | **Lucid chain**: quick pickups grow a dust multiplier (x1 to x5) |
| Risk / reward | Push-your-luck | Bigger dreams take longer and are riskier, pay more; sealed shard needs its pieces |
| "One more run" | Short sessions, near goals | Small dreams stay quick; the atlas and wish counters always show a next goal |

Sources: gamedeveloper.com "BotW open world analysis: gravity to go forward"; GMTK "How Nintendo solved Zelda's open world problem";
medium.com/my-games-company "POIs diversity rule"; White Rose "Designing for Curiosity"; cogconnected "Why randomness keeps us hooked".

## 2. Dream sizes

| Size | Districts | Grid | Shard | Exits | Caches | Wish tokens |
|---|---|---|---|---|---|---|
| SMALL (a glimpse) | 1 | ~25 | whole | 1 | 1 | 3 |
| MEDIUM (a dream) | 2x2 + hub | ~48 | 2 pieces + seal | 2 | 3 | 5 |
| LARGE (a deep dream) | 3x3 + hub | ~66 | 3 pieces + seal | 3 | 5 | 7 |
| VAST (an odyssey) | 4x3 + hub | ~86x66 | 4 pieces + seal | 3 | 7 | 9 |

Every theme has a home size; past depth 6 a dream can swell one size. Foes scale with districts.
Caught or fallen: you come back at the last **dreamstone** (district centre you reached), not the start.

## 3. World generation

1. Fill the world with wall (or void for sky dreams).
2. Split into districts. Each district uses one of the theme's layouts (primary + alternates) at district size, blitted in.
3. A hub plaza in the middle holds the landmark; spokes join hub to each district, and a ring joins neighbours (loops, not a line).
4. Drop anything not reachable from the start.
5. Place: start (edge district), sealed shard at the landmark, pieces in far districts, exits in far districts,
   caches preferring dead ends and corners, wish tokens one or more per district, lanterns/pads/belts by feature.
6. Every district gets a name ("THE HOLLOW ARCHIVE") announced on entry.

## 4. Each dream's twist

Each theme keeps a signature mechanic (Feature) and gets a signature **wish** (a themed collectible: "lost shopping bags", "unlit lamps").
Six new mechanics:

- **Bounce**: spring pads throw you high, over walls into hidden pockets.
- **Ice**: the floor keeps your momentum.
- **Conveyor**: walkways push you along their arrow.
- **Lanterns**: deep dark; light lanterns to see and to set your respawn.
- **Meteors**: shadows grow under you, then something lands.
- **Amber**: honey patches where foes slow to a crawl (a refuge).

## 5. Thirty new dreams

| # | Dream | Size | Layout mix | Mechanic | Wish |
|---|---|---|---|---|---|
| 1 | The Endless Mall | Vast | rooms, hall | Conveyor | lost shopping bags |
| 2 | Grandmother's House | Small | rooms | Lanterns | old photographs |
| 3 | School at Night | Medium | maze, rooms | Gates | forgotten homework |
| 4 | The Frozen Lake | Medium | scatter, hall | Ice | frozen fish |
| 5 | The Bouncy Castle | Small | hall | Bounce | balloons |
| 6 | Meteor Desert | Large | scatter, platforms | Meteors | star fragments |
| 7 | The Amber Museum | Medium | rooms, hall | Amber | exhibits |
| 8 | Carnival After Hours | Large | hall, network | Bounce | prize tickets |
| 9 | The Sunken City | Large | network, rooms | Tide | pearls |
| 10 | The Train That Never Stops | Medium | corridor | Conveyor | luggage tags |
| 11 | The Candy Works | Medium | rooms, maze | Conveyor | wrapped sweets |
| 12 | Cloud Kingdom | Vast | platforms, network | Drift | feathers |
| 13 | The Clocktower | Medium | spiral, rings | Amber | loose cogs |
| 14 | Hospital of Echoes | Medium | corridor, rooms | Echoes | patient charts |
| 15 | The Dollhouse | Small | rooms | Watchers | porcelain dolls |
| 16 | The Snow Globe | Small | rings | Ice | snowflakes |
| 17 | Lighthouse Coast | Large | scatter, terraces | Lanterns | message bottles |
| 18 | The Volcano Heart | Medium | platforms | Meteors | embers |
| 19 | The Observatory | Medium | rings, hall | Warp | constellations |
| 20 | Haunted Ballroom | Medium | hall, mirrored | Beat | masquerade masks |
| 21 | Paper Town | Large | rooms, hall | Crumble | paper cranes |
| 22 | The Impossible Stairs | Medium | terraces, spiral | Upside | brass keys |
| 23 | The Giant's Bedroom | Small | scatter | Bounce | toy soldiers |
| 24 | Rainy Rooftops | Large | platforms, network | Gale | umbrellas |
| 25 | The Drifting Station | Medium | rooms, corridor | Drift | fuel cells |
| 26 | The Glowing Reef | Medium | network, scatter | Veins | shells |
| 27 | The Exam Hall | Small | hall | Loop | answer sheets |
| 28 | The Wedding Cake | Small | rings | Crumble | sugar roses |
| 29 | The Closed Theme Park | Vast | scatter, rooms | Conveyor | ride tokens |
| 30 | Desert of Doors | Large | scatter, rooms | Warp | brass keys |

The existing 25 dreams get a home size and a wish too, and their exits now also lead into the new dreams.

## 6. Engagement systems

- **Memory caches**: open on touch; roll common (dust), uncommon (more dust, a nerve), rare (ticket), jackpot (big dust). Coloured burst and toast.
- **Wishes**: gather the themed tokens; WISH GRANTED pays dust scaled by size.
- **Lucid chain**: each pickup within 8 s of the last grows a multiplier (x5 cap) on pickup dust; HUD bar shows it draining.
- **Minimap + compass**: fog-of-war map fills as you see; known caches, tokens, pieces, exits and the landmark are marked.
- **Exits as choices**: each exit's destination and size shows when you near it and on the map.
- **Atlas**: dreams discovered N/55 (toast on a new one, with a dust bonus), best explored % per dream; 100% explored pays a bonus.
- **Dream rating** on leaving: explored %, caches, wish, hits, gives a letter (S to D) and dust.

## 7. Work order

1. Plan (this file).
2. Size, districts, hub, connectors, placement in `dream.rs`; keep every old test green, extend the solvability test to all sizes.
3. Sim: pieces/seal, caches, wish tokens, districts/dreamstones, exits, six mechanics, lucid chain, explored map.
4. Flow: rewards, exit choice drives the next dream, atlas save, rating.
5. Scene and HUD: landmark, pieces, caches, tokens, exits, new mechanics, minimap, chain bar, district banner.
6. 30 new themes with palettes, props, foes, music, wishes and exits.
7. Bot learns pieces and exits; tests: every theme x size solvable, bot finishes each theme.
8. Screenshots under xvfb, README, PR.

## 8. Look (decided with James)

The cube-block look is replaced by floating surreal worlds, each dream in one of five styles:

| Style | Inspiration | Walls | Sky | Texture |
|---|---|---|---|---|
| Uncanny | LSD Dream Emulator, Yume Nikki | slabs hovering off the floor, doors that do not open | doors, upside-down houses, stairs to nowhere, an eye | medium |
| Vast | Journey | monoliths and broken columns | floating islands with ruins, giant rings, spires | calm |
| Playful | Psychonauts | soft round lumps that breathe | balloons, spinning toy blocks, rings | bright |
| Spirit | Spirited Away | little wooden houses with roofs and lit windows | drifting lanterns, floating bathhouses | warm, light |
| Trippy | the first game | patterned blocks | spinning rings and crystals | full |

Districts are separate islands over the void, joined by bridges; every island edge hangs rock, roots or foundations.
Every dream is first person (you never see yourself; the mouse is your head). Scenery stays light enough for the web build.

## 9. Planes: parallel sides and levels

Every open dream (Medium and up, not the tile-crumbling or loop dreams) is several places at once (`src/planes.rs`):

- **Parallel sides** (1 for Medium, 2 for Large and Vast): the same land in another dream's colours. Walls go soft, stones and holes appear, bridges cross the void as shortcuts, and pockets float out where the dream has nothing. Press **Q** (Tab, right stick) to shift where you stand; it fails if the other side has no ground there.
- **Sky islands** above about half the districts, reached by jumping on an updraft; jump on it again to sink back.
- **The underworld** under everything: fall off the dream and you land there instead of being thrown back. Climb out by jumping on a root.
- Each other plane holds its own memory cache, some of the wish and its own foes. Things on the side beside you show as faint outlines; the minimap shows them as rings.
- Shard pieces, the shard and the exits stay on the dream's own level, so every dream can still be finished without leaving it. A (plane, cell) reachability check proves everything else can be reached.

## 10. Turns: every dream twists

Partway through, every dream changes (`src/turns.rs`). Each of the 55 dream types has its own turn with its own words
("CLOSING TIME" in the Endless Mall, "SOMEONE SHAKES THE GLOBE" in the Snow Globe) and a rarer second one.

| Turn | What happens |
|---|---|
| Blackout | the lights go out: you see about half as far for 30 s |
| Flight | the next shard piece (or a small dream's shard) runs when you come close, up to 3 times, always over walkable ground |
| Hush | every foe freezes for 10 s, then something wakes up hunting |
| Hunt | new stalkers come for you from out of sight |
| Bloom | a gift: caches, wish tokens and pieces show on the map, and calm rains down |
| Bleed | you are pulled to the dream's other side |
| Reshuffle | every exit leads somewhere new (one to a dream you have never seen) and a hidden memory cache appears near the beacon |
| Starfall | meteors fall for 24 s in any dream |

Timing by size: small dreams turn once you have seen 30% of them or after 30 s; medium and large dreams turn on the first piece;
vast dreams turn twice (the first and the third piece). Small and medium dreams take their rarer turn one time in four, so
a dream you know can still surprise you (variable reward and anticipation). Nightmares keep their boss instead.
Debug: `DREAMSCAPE_TURN=1` starts the turn at once.
