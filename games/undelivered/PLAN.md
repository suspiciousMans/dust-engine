# UNDELIVERED

*A mail carrier on foot crosses a haunted winter forest between four villages that were buried thirty winters ago, carrying the Longest Night bag.*

Elevated from James's idea #9 ("survival RPG: a mail carrier on foot crossing a haunted winter forest between villages"). Mood of PHOSPHOR (lonely, eerie, quiet, a warm light in a cold dark) but a real **walkable 3D world**, third person, not a terminal GUI.

## Pitch
You are **Ines Hale, Carrier 12**. Eleven carriers have walked into the Kettle Wood since the Drift buried the Wend valley; none came back. One of them was your brother Tobiah, one was your teacher Anselm Roke. The Post still sends a Longest Night bag every Midwinter. This year it is you.

Five legs, five days: **Hollin Road, Drowned Pines, The Char, Glass Wood, The Dead Letter Office.** Each leg is a day of walking between waystation hearths, ending at a village hearth. The Wood is cold, the light is limited, and *something is walking when you are not looking*.

## Loop
- **Walk** the trail (posts with red ribbon). Off-trail snow is deep and slow. **Run** burns warmth.
- **Warmth** drains all the time (night, storm, running drain more). Refill at hearths, **fires you build** from kindling (G), tea (flask), or — a moral cost — **burning a letter**.
- **Lantern** (L): oil runs down while lit. Light keeps the Hush off. **Raise it (F)** to flare: stuns and drives back the Hush, costs oil.
- **The Hush**: pale figures in postal coats. Look at one and it freezes. In the dark, unseen, it walks to you. A touch takes a letter from your satchel (it drops in the snow, retrievable) and warmth.
- **Weather**: whiteouts cut sight to 20 units and double the cold. **Hunker** (hold C / B) to ride one out.
- **Thin ice** on the Drowned Pines river: running on weak slabs cracks them.
- **Letters**: deliver at doors and mailboxes (E). Each recipient has a short scene with a choice that sets flags. **Read** a letter in the satchel (TAB / Y) to learn the story, but an opened letter changes how it lands.
- **Journal** of found notes and Anselm's trail rules. **Map** (M).

## Story and twists
1. **Hollin** (prologue): Postmaster **Odile Venn** hands over a satchel and a black-waxed **Bag Zero** ("do not open, hand to the Warden at the Office"). Anselm's lantern hangs on a hook; his rule posts guide you.
2. **Leg 1 Hollin Road** (tutorial, unloseable): Thistledown Mill, Berta and old Teodor. Twist: *Berta's calendar is stuck on Midwinter Eve. The mill is a ruin when you leave in the morning.* The villages are the Drift's last evening, replayed.
3. **Leg 2 Drowned Pines**: Saint's Rest chapel (Sister Ness), the ice-fisher Pim. Twist: *the Hush wear numbered caps.* They are the eleven. Walker 9 wears a red scarf you knitted.
4. **Leg 3 The Char**: Cinderfold. Anselm's journal: he has walked beside you since the first night, at the edge of the lantern light (the Hush that never closes in). He cannot leave with unsent mail: **the Wood keeps what is undelivered**.
5. **Leg 4 Glass Wood**: whiteout forest, Brack Gate. Twist: Bag Zero is **Odile's bargain**: her own life for the carriers', written the winter she took the post, and every carrier fell before the Office.
6. **Leg 5 Dead Letter Office**: the counter. Deliver the carriers' last letters (Tobiah's, Anselm's), then choose.

### Endings (five)
- **FORWARDED**: ≥ 8 letters delivered, ≤ 1 burned, Bag Zero opened, carriers' letters delivered. You refuse the bargain; nothing left undelivered, so nothing to keep. Dawn. The eleven walk home.
- **THE BARGAIN**: deliver Bag Zero unopened. The carriers go free. In Hollin, Odile's window goes dark.
- **RETURN TO SENDER**: walk out with the bag. You live. The valley stays cold.
- **ASH**: burn the bag and the rest. You are warm, and alone.
- **FROZEN**: collapse three times. The Wood keeps its twelfth.

## Survivability
Leg 1 cannot kill you (the Wood "returns" you to the hearth). Later collapses return you to the last hearth minus a letter-on-the-ground and add a *keeping*; three keepings is the FROZEN ending. Autosave at every hearth; **three save slots**.

## Tutorial woven into play
Leg 1 is guided by Anselm's rule posts and one-line prompts that only appear when you need them (look, walk, lantern, fire, letter, hush). Skippable in Settings; `guide` is a saved flag. No pop-up walls.

## Tech (Dust engine)
Heightmap terrain (`dust_engine::terrain`), procedural modeling kit for every tree, house and figure, dialogue/flags (`dust_engine::dialogue`), `SaveSlots`, bloom pulses (lantern flare, hearth light), height-fog look in the shader, camera third-person with look stick. Snow, frost and whiteout are in the composite shader. Controller: left stick move, right stick look, A interact, X lantern, Y satchel, B hunker, RT run, RB flare, LB fire, Back map, Start pause. Headless `Sim` + a scripted bot that plays every ending in tests.

## Milestones
M1 world + walk + survival, M2 story + letters + dialogue, M3 Hush + weather + hazards, M4 five legs content, M5 UI/save/controller/tutorial, M6 audio + polish + shots, M7 install + friend zip.
