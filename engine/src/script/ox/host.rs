//! Glue a game needs to run `.ox` behavior scripts: one [`OxScripts`] per game
//! owns the runtime, builds scripts on first use (cached on disk, ~3-6 s cold,
//! instant warm), hands out [`Behavior`]s for entities, feeds input in and
//! drains script commands out, and surfaces background hot-reload results.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use hecs::{Entity, World};

use super::api::{InputSnapshot, OxCommand, OxServices};
use super::runtime::OxRuntime;
use crate::behavior::Behavior;
use crate::ecs::Transform;
use crate::input::Input;

pub struct OxScripts {
    rt: OxRuntime,
    asset_root: PathBuf,
}

impl OxScripts {
    /// Scripts live in `<asset_root>/scripts/*.ox`; build output goes to
    /// `<asset_root>/.ox-build`. Fails if `oxidized`/`rustc` can't be found.
    /// Starts a (non-recursive) file watcher on the scripts dir when it exists.
    pub fn new(asset_root: &Path) -> Result<Self, String> {
        let scripts = asset_root.join("scripts");
        let mut rt = OxRuntime::new(&scripts, asset_root.join(".ox-build"))?;
        if scripts.is_dir() {
            if let Err(e) = rt.start_watching() {
                log::warn!("script hot reload unavailable: {e}");
            }
        }
        Ok(Self { rt, asset_root: asset_root.to_path_buf() })
    }

    /// True for paths this system handles (`*.ox`).
    pub fn is_script_path(path: &Path) -> bool {
        path.extension().map_or(false, |e| e == "ox")
    }

    /// A behavior for `entity` running the script at `relative` (relative to
    /// the asset root, e.g. `scripts/bob_demo.ox`). Builds it first if no build
    /// is loaded yet. On a build error the behavior is still returned (it
    /// no-ops until a fixed save hot-swaps in) together with the error lines.
    pub fn behavior(&mut self, relative: &Path, entity: Entity) -> (Box<dyn Behavior>, Vec<String>) {
        let file = self.asset_root.join(relative);
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("script").to_string();
        let mut errors = Vec::new();
        if !self.rt.is_loaded(&stem) {
            if let Err(d) = self.rt.reload(&file) {
                errors = d.to_strings();
            }
        }
        let mut b = self.rt.behavior(&stem);
        b.entity = entity.to_bits().get();
        (Box::new(b), errors)
    }

    /// Call once per frame before dispatching hooks.
    pub fn begin_frame(&self, input: &Input) {
        self.rt.services().set_input(snapshot(input));
    }

    /// Finished background rebuilds, as console lines (`ok` or diagnostics).
    pub fn poll(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for r in self.rt.poll() {
            match r.result {
                Ok(()) => lines.push(format!("script '{}' reloaded", r.script)),
                Err(d) => lines.extend(d.to_strings().into_iter().map(|l| format!("script error: {l}"))),
            }
        }
        lines
    }

    pub fn services(&self) -> Arc<OxServices> {
        self.rt.services()
    }

    /// Applies the commands scripts queued during the frame that only need the
    /// `World` (`set_rot`, `set_scale`). Returns the rest (`spawn`/`despawn`)
    /// for the game to handle.
    pub fn apply_commands(&self, world: &mut World) -> Vec<OxCommand> {
        apply_basic_commands(world, self.rt.services().drain_commands())
    }

    /// Like [`apply_commands`](Self::apply_commands), but also performs
    /// `spawn`/`despawn` through `spawner`. Returns only what is still
    /// unhandled (spawns of names with no registered template).
    pub fn apply_commands_with(&self, world: &mut World, spawner: &mut ScriptSpawner) -> Vec<OxCommand> {
        let rest = apply_basic_commands(world, self.rt.services().drain_commands());
        spawner.apply(world, rest)
    }

    pub fn runtime(&self) -> &OxRuntime {
        &self.rt
    }
}

/// Spawns and despawns entities for scripts.
///
/// A game registers a template per spawnable name (`"pickup_spark"`) as a
/// closure that builds the entity at a position. A script's `spawn(name,x,y,z)`
/// returns an id immediately; once the app applies commands, that id maps to
/// the real entity so a later `despawn(id)` removes it. Despawning an unknown
/// or already-removed id is a no-op, and ids never get reused.
#[derive(Default)]
pub struct ScriptSpawner {
    templates: std::collections::HashMap<String, Box<dyn Fn(&mut World, glam::Vec3) -> Entity>>,
    live: std::collections::HashMap<i64, Entity>,
}

impl ScriptSpawner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers (or replaces) the template for `name`.
    pub fn register(&mut self, name: &str, build: impl Fn(&mut World, glam::Vec3) -> Entity + 'static) -> &mut Self {
        self.templates.insert(name.to_string(), Box::new(build));
        self
    }

    /// Entity a script id currently refers to.
    pub fn entity(&self, id: i64) -> Option<Entity> {
        self.live.get(&id).copied()
    }

    pub fn live_count(&self) -> usize {
        self.live.len()
    }

    /// Handles `Spawn`/`Despawn`; returns commands it could not handle.
    pub fn apply(&mut self, world: &mut World, commands: Vec<OxCommand>) -> Vec<OxCommand> {
        let mut rest = Vec::new();
        for c in commands {
            match c {
                OxCommand::Spawn { id, name, position, requested_by } => match self.templates.get(&name) {
                    Some(build) => {
                        let e = build(world, glam::Vec3::from(position));
                        self.live.insert(id, e);
                    }
                    None => rest.push(OxCommand::Spawn { id, name, position, requested_by }),
                },
                OxCommand::Despawn { id } => {
                    if let Some(e) = self.live.remove(&id) {
                        let _ = world.despawn(e);
                    }
                }
                other => rest.push(other),
            }
        }
        rest
    }
}

/// `set_rot`/`set_scale` onto `Transform`s (rotation is XYZ Euler radians, matching
/// `euler_deg_to_quat`); everything else is returned.
pub fn apply_basic_commands(world: &mut World, commands: Vec<OxCommand>) -> Vec<OxCommand> {
    let mut rest = Vec::new();
    for c in commands {
        match c {
            OxCommand::SetRotation { entity, rotation } => {
                if let Some(e) = Entity::from_bits(entity) {
                    if let Ok(mut t) = world.get::<&mut Transform>(e) {
                        t.rotation = glam::Quat::from_euler(glam::EulerRot::XYZ, rotation[0], rotation[1], rotation[2]);
                    }
                }
            }
            OxCommand::SetScale { entity, scale } => {
                if let Some(e) = Entity::from_bits(entity) {
                    if let Ok(mut t) = world.get::<&mut Transform>(e) {
                        t.scale = glam::Vec3::from(scale);
                    }
                }
            }
            other => rest.push(other),
        }
    }
    rest
}

/// The input a script sees: held/just-pressed key names (SDL names, e.g.
/// `"Space"`, `"W"`) and `move_x`/`move_y` axes from WASD + the left stick.
pub fn snapshot(input: &Input) -> InputSnapshot {
    use sdl2::keyboard::Keycode as K;
    let mut s = InputSnapshot::default();
    s.down.extend(input.keys_down().map(|k| k.name()));
    s.pressed.extend(input.keys_just_pressed().map(|k| k.name()));
    let held = |k: K| input.is_key_down(k) as i32 as f32;
    let (sx, sy) = input.left_stick();
    s.axes.insert("move_x".into(), (held(K::D) - held(K::A) + sx).clamp(-1.0, 1.0));
    s.axes.insert("move_y".into(), (held(K::W) - held(K::S) - sy).clamp(-1.0, 1.0));
    s
}

#[cfg(test)]
mod spawner_tests {
    use super::*;

    fn spark(w: &mut World, p: glam::Vec3) -> Entity {
        w.spawn((Transform::from_position(p),))
    }

    fn spawn_cmd(id: i64, name: &str, p: [f32; 3]) -> OxCommand {
        OxCommand::Spawn { id, name: name.into(), position: p, requested_by: 1 }
    }

    #[test]
    fn spawn_places_the_entity_and_despawn_removes_it() {
        let mut w = World::new();
        let mut sp = ScriptSpawner::new();
        sp.register("spark", spark);
        let rest = sp.apply(&mut w, vec![spawn_cmd(5, "spark", [1.0, 2.0, 3.0])]);
        assert!(rest.is_empty());
        let e = sp.entity(5).expect("mapped");
        assert_eq!(w.get::<&Transform>(e).unwrap().position, glam::Vec3::new(1.0, 2.0, 3.0));
        sp.apply(&mut w, vec![OxCommand::Despawn { id: 5 }]);
        assert!(!w.contains(e));
        assert_eq!(sp.live_count(), 0);
    }

    #[test]
    fn unknown_names_and_ids_are_handled_gracefully() {
        let mut w = World::new();
        let mut sp = ScriptSpawner::new();
        let rest = sp.apply(&mut w, vec![spawn_cmd(1, "nope", [0.0; 3]), OxCommand::Despawn { id: 99 }]);
        assert_eq!(rest, vec![spawn_cmd(1, "nope", [0.0; 3])], "unknown template is returned, stray despawn ignored");
        assert_eq!(w.len(), 0);
    }

    #[test]
    fn spawn_then_despawn_in_one_batch_and_double_despawn() {
        let mut w = World::new();
        let mut sp = ScriptSpawner::new();
        sp.register("spark", spark);
        sp.apply(
            &mut w,
            vec![spawn_cmd(1, "spark", [0.0; 3]), OxCommand::Despawn { id: 1 }, OxCommand::Despawn { id: 1 }],
        );
        assert_eq!(w.len(), 0);
    }

    #[test]
    fn other_commands_pass_through() {
        let mut w = World::new();
        let mut sp = ScriptSpawner::new();
        let c = OxCommand::SetScale { entity: 3, scale: [1.0; 3] };
        assert_eq!(sp.apply(&mut w, vec![c.clone()]), vec![c]);
    }
}
