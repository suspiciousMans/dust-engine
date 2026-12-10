//! Region streaming: decides which cells of a square grid should be loaded
//! around a moving point. Pure bookkeeping — the game loads or unloads
//! whatever it keeps per region when told to. Loading starts inside
//! `load_radius` and unloading only past `unload_radius` (> load), so a
//! viewer hovering near a border does not thrash.

use glam::Vec3;
use std::collections::HashSet;

/// A cell of the region grid (x/z indices, y is ignored).
pub type RegionId = (i32, i32);

/// What changed after an [`RegionStreamer::update`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RegionChanges {
    pub load: Vec<RegionId>,
    pub unload: Vec<RegionId>,
}

#[derive(Debug, Clone)]
pub struct RegionStreamer {
    /// Side length of a region in world units.
    pub region_size: f32,
    /// Regions whose nearest edge is within this distance are loaded.
    pub load_radius: f32,
    /// Loaded regions farther than this are unloaded (clamped >= load_radius).
    pub unload_radius: f32,
    loaded: HashSet<RegionId>,
}

impl RegionStreamer {
    pub fn new(region_size: f32, load_radius: f32, unload_radius: f32) -> Self {
        Self {
            region_size: region_size.max(0.001),
            load_radius,
            unload_radius: unload_radius.max(load_radius),
            loaded: HashSet::new(),
        }
    }

    pub fn region_of(&self, p: Vec3) -> RegionId {
        ((p.x / self.region_size).floor() as i32, (p.z / self.region_size).floor() as i32)
    }

    pub fn is_loaded(&self, id: RegionId) -> bool {
        self.loaded.contains(&id)
    }

    pub fn loaded_count(&self) -> usize {
        self.loaded.len()
    }

    /// Horizontal distance from `p` to the nearest point of region `id`.
    pub fn distance_to(&self, id: RegionId, p: Vec3) -> f32 {
        let s = self.region_size;
        let (x0, z0) = (id.0 as f32 * s, id.1 as f32 * s);
        let dx = (x0 - p.x).max(0.0).max(p.x - (x0 + s));
        let dz = (z0 - p.z).max(0.0).max(p.z - (z0 + s));
        (dx * dx + dz * dz).sqrt()
    }

    /// Moves the viewer to `eye` and returns the regions to load and unload,
    /// each sorted nearest-first (load) / farthest-first (unload).
    pub fn update(&mut self, eye: Vec3) -> RegionChanges {
        let mut changes = RegionChanges::default();
        let reach = (self.load_radius / self.region_size).ceil() as i32 + 1;
        let (cx, cz) = self.region_of(eye);
        for x in cx - reach..=cx + reach {
            for z in cz - reach..=cz + reach {
                let id = (x, z);
                if !self.loaded.contains(&id) && self.distance_to(id, eye) <= self.load_radius {
                    changes.load.push(id);
                }
            }
        }
        for &id in &self.loaded {
            if self.distance_to(id, eye) > self.unload_radius {
                changes.unload.push(id);
            }
        }
        changes.load.sort_by(|a, b| self.distance_to(*a, eye).total_cmp(&self.distance_to(*b, eye)).then(a.cmp(b)));
        changes.unload.sort_by(|a, b| self.distance_to(*b, eye).total_cmp(&self.distance_to(*a, eye)).then(a.cmp(b)));
        for id in &changes.load {
            self.loaded.insert(*id);
        }
        for id in &changes.unload {
            self.loaded.remove(id);
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_update_loads_nearby_regions_nearest_first() {
        let mut s = RegionStreamer::new(10.0, 12.0, 20.0);
        let c = s.update(Vec3::new(5.0, 0.0, 5.0));
        assert_eq!(c.load[0], (0, 0));
        assert!(c.unload.is_empty());
        assert!(s.is_loaded((1, 0)) && s.is_loaded((-1, -1)));
        assert!(!s.is_loaded((3, 0)));
        assert_eq!(s.loaded_count(), c.load.len());
    }

    #[test]
    fn a_still_viewer_changes_nothing() {
        let mut s = RegionStreamer::new(10.0, 12.0, 20.0);
        s.update(Vec3::ZERO);
        assert_eq!(s.update(Vec3::ZERO), RegionChanges::default());
    }

    #[test]
    fn moving_loads_ahead_and_unloads_behind_with_hysteresis() {
        let mut s = RegionStreamer::new(10.0, 12.0, 25.0);
        s.update(Vec3::new(5.0, 0.0, 5.0));
        // A small step does not unload what is just behind (hysteresis).
        let c = s.update(Vec3::new(22.0, 0.0, 5.0));
        assert!(c.unload.is_empty(), "{c:?}");
        assert!(c.load.contains(&(3, 0)));
        // A long walk drops the far-behind region.
        let c = s.update(Vec3::new(65.0, 0.0, 5.0));
        assert!(c.unload.contains(&(0, 0)));
        assert!(!s.is_loaded((0, 0)) && s.is_loaded((6, 0)));
    }

    #[test]
    fn unload_radius_is_never_below_load_radius() {
        let s = RegionStreamer::new(10.0, 30.0, 5.0);
        assert_eq!(s.unload_radius, 30.0);
    }

    #[test]
    fn height_is_ignored() {
        let mut a = RegionStreamer::new(10.0, 12.0, 20.0);
        let mut b = a.clone();
        assert_eq!(a.update(Vec3::new(3.0, 0.0, 3.0)), b.update(Vec3::new(3.0, 500.0, 3.0)));
    }
}
