//! Fog beyond the distance ramp: exponential **height fog** and box
//! **fog volumes**.
//!
//! Height fog is promoted from Moonlit War's ground fog. It is rendered by the
//! built-in PBR vertex shader (`SceneLighting::height_fog`); the functions
//! here are the CPU mirror of that math, for gameplay (is the camera in fog?)
//! and for tests. [`FogVolume`] is an ECS component for local fog (a swamp, a
//! cave mouth) queried on the CPU with [`density_at`].

use glam::Vec3;
use hecs::World;
use serde::{Deserialize, Serialize};

use crate::ecs::Transform;

/// Exponential height fog. Strongest at/below `base_y`, thinning by
/// `exp(-falloff * height)` above it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeightFog {
    /// Strength at and below `base_y`, 0..1. 0 disables the fog.
    pub density: f32,
    /// World Y of the fog floor.
    pub base_y: f32,
    /// Per-unit falloff above the floor (Moonlit War used 0.19).
    pub falloff: f32,
}

impl HeightFog {
    pub const OFF: HeightFog = HeightFog { density: 0.0, base_y: 0.0, falloff: 0.0 };
}

impl Default for HeightFog {
    fn default() -> Self {
        Self { density: 0.5, base_y: 0.0, falloff: 0.19 }
    }
}

/// Fog factor (0 clear .. 1 fully fogged) at world height `y` seen from
/// `dist` away. Matches `pbr_mesh.vert`.
pub fn height_fog_factor(fog: HeightFog, y: f32, dist: f32) -> f32 {
    let fade_in = ((dist - 5.0) / 70.0).clamp(0.0, 1.0);
    (fog.density * (-(y - fog.base_y).max(0.0) * fog.falloff).exp() * fade_in).clamp(0.0, 1.0)
}

/// Combines the distance-ramp fog and height fog the way the shader does.
pub fn combine(distance_fog: f32, height_fog: f32) -> f32 {
    1.0 - (1.0 - distance_fog.clamp(0.0, 1.0)) * (1.0 - height_fog.clamp(0.0, 1.0))
}

/// A local box of fog centred on the entity's `Transform` (scaled by its
/// scale). Density falls off linearly to zero over `edge` world units inside
/// the box boundary so there is no hard wall.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FogVolume {
    /// Half size of the box at scale 1.
    pub half_extents: [f32; 3],
    /// Peak density, 0..1.
    pub density: f32,
    pub color: [f32; 3],
    /// Soft edge width in world units (0 = hard edge).
    pub edge: f32,
}

impl FogVolume {
    pub fn new(half_extents: Vec3, density: f32) -> Self {
        Self { half_extents: half_extents.to_array(), density, color: [0.6, 0.65, 0.7], edge: 1.0 }
    }

    /// Density at `p` for a volume placed at `t` (0 outside).
    pub fn density_at_point(&self, t: &Transform, p: Vec3) -> f32 {
        let local = (p - t.position).abs();
        let half = Vec3::from(self.half_extents) * t.scale.abs();
        // Distance to the nearest face, positive inside.
        let inside = (half - local).min_element();
        if inside < 0.0 {
            return 0.0;
        }
        let k = if self.edge <= 1e-4 { 1.0 } else { (inside / self.edge).clamp(0.0, 1.0) };
        (self.density * k).clamp(0.0, 1.0)
    }
}

/// Strongest fog-volume density at `p` across the world (volumes are
/// axis-aligned; rotation is ignored).
pub fn density_at(world: &World, p: Vec3) -> f32 {
    world
        .query::<(&FogVolume, &Transform)>()
        .iter()
        .map(|(_, (v, t))| v.density_at_point(t, p))
        .fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_fog_pools_low_and_thins_with_height() {
        let f = HeightFog { density: 0.8, base_y: 2.0, falloff: 0.2 };
        let at = |y| height_fog_factor(f, y, 100.0);
        assert!((at(0.0) - 0.8).abs() < 1e-5, "at/below the floor: full density");
        assert!((at(2.0) - 0.8).abs() < 1e-5);
        assert!(at(12.0) < at(5.0) && at(5.0) < at(2.0));
        assert!(at(50.0) < 0.001);
    }

    #[test]
    fn nearby_ground_stays_clear_and_off_means_off() {
        let f = HeightFog::default();
        assert_eq!(height_fog_factor(f, 0.0, 2.0), 0.0);
        assert!(height_fog_factor(f, 0.0, 80.0) > 0.4);
        assert_eq!(height_fog_factor(HeightFog::OFF, 0.0, 100.0), 0.0);
    }

    #[test]
    fn combine_is_a_soft_union() {
        assert_eq!(combine(0.0, 0.0), 0.0);
        assert_eq!(combine(1.0, 0.3), 1.0);
        assert!((combine(0.5, 0.5) - 0.75).abs() < 1e-6);
    }

    #[test]
    fn volume_density_fades_at_edges_and_is_zero_outside() {
        let v = FogVolume::new(Vec3::splat(5.0), 0.6);
        let t = Transform { position: Vec3::new(10.0, 0.0, 0.0), ..Transform::default() };
        assert!((v.density_at_point(&t, Vec3::new(10.0, 0.0, 0.0)) - 0.6).abs() < 1e-5);
        let edge = v.density_at_point(&t, Vec3::new(14.5, 0.0, 0.0));
        assert!(edge > 0.0 && edge < 0.6, "{edge}");
        assert_eq!(v.density_at_point(&t, Vec3::new(16.0, 0.0, 0.0)), 0.0);
    }

    #[test]
    fn world_query_takes_the_strongest_volume() {
        let mut w = World::new();
        w.spawn((FogVolume::new(Vec3::splat(10.0), 0.2), Transform::default()));
        w.spawn((FogVolume::new(Vec3::splat(2.0), 0.9), Transform::default()));
        assert!((density_at(&w, Vec3::ZERO) - 0.9).abs() < 1e-5);
        assert!((density_at(&w, Vec3::new(5.0, 0.0, 0.0)) - 0.2).abs() < 1e-5);
        assert_eq!(density_at(&w, Vec3::new(50.0, 0.0, 0.0)), 0.0);
    }

    #[test]
    fn builtin_vertex_shader_declares_the_uniforms() {
        let v = include_str!("shader/builtin/pbr_mesh.vert");
        for u in ["uHeightFogDensity", "uHeightFogBase", "uHeightFogFalloff"] {
            assert!(v.contains(u), "{u}");
        }
    }
}
