# Feature quick reference

One short example per engine feature added in the 2026 upgrade plan. Snippets
are sketches against the real APIs (they are not compiled as doctests); each
module's own unit tests are the runnable examples. See [GUIDE.md](../GUIDE.md)
for the older features.

## Bloom (per shader profile)

`RenderParams.bloom: Option<BloomSettings>` lives in the shader profile, so a
look carries its own glow. `None` (the default) allocates nothing.

```rust
profile.render.bloom = Some(BloomSettings { threshold: 0.7, knee: 0.15, intensity: 0.8, iterations: 2 });
// each frame, before present:
renderer.apply_profile_bloom(gl, &profile.render);
```

The composite shader must declare `uBloomTex` and `uBloomStrength`; shaders
without them ignore bloom.

## Fade alpha

`effects::Fade` animates alpha over an entity's `Lifetime`. Shaders that
declare `uniform float uFadeOut;` and multiply their alpha by `1.0 - uFadeOut`
(the built-in PBR shader does) can draw it:

```rust
let alpha = renderer::fade::entity_alpha(&world, entity);
let blended = renderer::fade::begin(gl, program, alpha); // sets uFadeOut, enables blend if < 1
mesh.draw(gl);
renderer::fade::end(gl, blended);
```

## Height fog and fog volumes

```rust
lighting.height_fog = Some(HeightFog { density: 0.5, base_y: 0.0, falloff: 0.19 });
let f = fog::height_fog_factor(hf, y, dist);        // CPU mirror of the shader
world.spawn((FogVolume::new(Vec3::splat(8.0), 0.6), Transform::from_position(p)));
let d = fog::density_at(&world, camera_pos);        // volumes are a CPU query, not drawn
```

## Procedural modeling kit

`mesh::modeling::Builder` builds a `MeshData` with vertex colours from lathes,
sweeps, tubes, blobs, rounded boxes and cloth sheets. It is deterministic and
needs no GPU.

```rust
let mut b = Builder::new();
b.color([0.8, 0.7, 0.5]).lathe(&[(0.0, 0.0), (0.4, 0.1), (0.3, 1.0)], 16, |_, _| 1.0);
let mesh_data = b.finish();
```

## Save slots

```rust
let slots = SaveSlots::new("saves", 2);                    // format version 2
slots.save(1, "Ch. 2 - Lantern Hill", &my_state)?;         // atomic write
let env = slots.load::<MyState, _>(1, |from, value| migrate(from, value))?; // runs only for older versions
for info in slots.list() { /* slot, label, saved_at_unix */ }
```

## Local multiplayer

```rust
let mut players = PlayerSlots::new(4);
let (joined, left) = players.poll_join_leave(&input); // Start/Enter joins, Back/Esc leaves
for slot in players.active() {
    let (x, y) = players.move_axis(slot, &input);
    if players.action_pressed(slot, &input) { /* ... */ }
}
```

## Dialogue and flags

```rust
let story = Story::from_ron(include_str!("story.ron"))?;
let idx = story.find_scene("camp", &flags, &seen_ids, |sc| true);
let mut run = Runner::start(idx.unwrap());
let (finished, events) = run.update(dt, &story, &mut flags, &[VoterInput { confirm, nav }]);
draw(run.view(&story, 1));
```

Pass one `VoterInput` per player to make choices a party vote. `Flags` is
serde-able, so it goes into your save data.

## Script spawn/despawn

```rust
let mut spawner = ScriptSpawner::new();
spawner.register("pickup_spark", |world, pos| world.spawn((Transform::from_position(pos),)));
let unhandled = scripts.apply_commands_with(&mut world, &mut spawner);
```

## Layout audit (gallery harness)

```rust
let mut audit = LayoutAudit::new("MYGAME_GALLERY", "");   // set MYGAME_GALLERY=/tmp/shots for PNGs
let mut c = recording_canvas(320, 200);
draw_screen(&mut c);
audit.check("title", &c);
audit.assert_clean(1);   // fails on overlapping or off-canvas text
```

## Packaging

`./package.sh <game> --zip` (or `.\package.ps1 -Game <game> -Zip`) builds a
release binary, assembles `dist/<game>/`, and writes `dist/<game>.zip`.

## Region streaming (`region.rs`)

Distance-based mesh LOD already lives in `lod.rs` (`select_level`, hysteresis, landmarks) and `terrain.rs` (per-chunk LOD). `RegionStreamer::new(region_size, load_radius, unload_radius)` adds region load/unload: call `update(eye)` each frame and load/unload whatever your game keeps per `RegionId` from the returned `RegionChanges`.
