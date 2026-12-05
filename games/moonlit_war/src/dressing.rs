//! Lived-in dressing: the things people left behind, placed in small
//! scenes that tell you what happened without a word. Each region gets a few
//! set-pieces (a camp half struck, a table laid for too many) and a scatter
//! of clutter, plus candle lamps so the small light stays warm.

use dust_engine::glam::{Quat, Vec3};

use crate::models::Model;
use crate::world::{part, Lamp, Part, Prop, Shape, World};

struct Dress<'a> {
    w: &'a mut World,
    parts: Vec<Part>,
}

impl Dress<'_> {
    /// Puts `m` on the ground at (x, z) (or at `y` when given).
    fn put(&mut self, m: Model, x: f32, z: f32, yaw: f32, scale: f32) {
        let y = self.w.map.height_at(x, z);
        self.put_at(m, Vec3::new(x, y, z), yaw, scale);
    }

    fn put_at(&mut self, m: Model, p: Vec3, yaw: f32, scale: f32) {
        // Bulky things block the way; small ones can be walked over.
        let r = match m {
            Model::Table => 1.0,
            Model::Cart | Model::Rowboat => 1.3,
            Model::Barrel | Model::CrateBox => 0.5,
            Model::TallyStone => 0.6,
            Model::CookPot => 0.4,
            _ => 0.0,
        };
        if r > 0.0 && p.y > -2.0 {
            self.w.obstacles.push(crate::world::Obstacle { x: p.x, z: p.z, r: r * scale });
        }
        self.parts.push(part(Shape::Model(m), p, Quat::from_rotation_y(yaw), Vec3::splat(scale), [1.0; 3], 0.0));
    }

    /// A small warm candle light with a flame.
    fn candle(&mut self, p: Vec3, radius: f32) {
        self.parts.push(part(Shape::Model(Model::Flame), p + Vec3::new(0.0, 0.0, 0.0), Quat::IDENTITY, Vec3::splat(0.12), [1.0; 3], 2.6));
        self.w.lamps.push(Lamp { pos: p + Vec3::new(0.0, 0.3, 0.0), color: [1.0, 0.62, 0.28], radius, floor: -99.0, pool: true });
    }

    fn candle_ground(&mut self, x: f32, z: f32, radius: f32) {
        let y = self.w.map.height_at(x, z);
        self.candle(Vec3::new(x, y + 0.14, z), radius);
    }
}

pub fn build(w: &mut World) {
    let region = w.region;
    let mut d = Dress { w, parts: Vec::new() };
    match region {
        0 => riverblade(&mut d),
        1 => spearhold(&mut d),
        2 => market(&mut d),
        3 => lake(&mut d),
        _ => crown(&mut d),
    }
    vault_inside(&mut d);
    let parts = std::mem::take(&mut d.parts);
    d.w.props.push(Prop { pos: Vec3::ZERO, parts, cull: 260.0 });
}

/// What was locked away in the region's vault: two offerings by the notes, candles, and a few things of the dead.
fn vault_inside(d: &mut Dress) {
    let region = d.w.region.min(4);
    let (cx, cz) = crate::notes::VAULTS[region];
    let y = d.w.map.height_at(cx, cz) + 0.2;
    let at = |dx: f32, dz: f32| Vec3::new(cx + dx, y, cz + dz);
    for sx in [-1.0f32, 1.0] {
        d.put_at(Model::Offering, at(sx * 2.2, -2.7), sx * 0.4, 1.0);
        d.candle(at(sx * 3.2, -3.6) + Vec3::new(0.0, 0.1, 0.0), 7.0);
    }
    match region {
        0 => {
            d.put_at(Model::Table, at(0.0, -3.2), 0.0, 1.0);
            d.put_at(Model::Chair, at(-1.2, -2.1), 2.6, 1.0);
        }
        1 => {
            d.put_at(Model::Barrel, at(-3.2, -0.5), 0.0, 1.0);
            d.put_at(Model::Barrel, at(3.2, -0.2), 0.7, 1.0);
            d.put_at(Model::Boots, at(0.0, -2.2), 0.5, 1.0);
        }
        2 => {
            d.put_at(Model::Doll, at(0.0, -2.6), 0.2, 1.0);
            d.put_at(Model::Sack, at(-3.2, 0.3), 0.3, 1.0);
            d.put_at(Model::CrateBox, at(3.2, 0.4), 0.2, 1.0);
        }
        3 => {
            d.put_at(Model::ClothLine, at(0.0, -3.4), 0.0, 1.0);
            d.put_at(Model::Barrel, at(3.2, 0.2), 0.0, 1.0);
        }
        _ => {
            d.put_at(Model::TallyStone, at(0.0, -3.0), 0.0, 1.0);
            d.put_at(Model::Sack, at(-3.2, 0.2), 0.5, 1.0);
        }
    }
}

fn riverblade(d: &mut Dress) {
    // The camp, lived in: bedrolls by the tents, a pot still hanging over cold ash, washing on a line.
    d.put(Model::Bedroll, -6.3, 3.6, 0.7, 1.0);
    d.put(Model::Bedroll, 6.2, 2.9, -0.6, 1.0);
    d.put(Model::Bedroll, -3.8, 8.6, 2.3, 1.0);
    d.put(Model::CookPot, 2.9, 3.1, 0.0, 1.0);
    d.put(Model::ClothLine, -3.0, -6.0, 0.35, 1.0);
    d.put(Model::Barrel, -12.0, -2.6, 0.0, 1.0);
    d.put(Model::Barrel, -12.9, -1.5, 0.0, 1.0);
    d.put(Model::CrateBox, -12.3, -4.0, 0.4, 1.0);
    d.put(Model::Sack, -11.0, -4.2, 0.0, 1.0);
    d.put(Model::CrateBox, 11.8, -2.2, -0.3, 1.0);
    d.put(Model::Sack, 12.8, -1.1, 0.0, 1.0);
    d.put(Model::Boots, -7.6, -0.2, 0.5, 1.0);
    d.put(Model::Boots, 5.0, -0.4, -0.3, 1.0);
    // An abandoned handcart on the road, and another half a day further.
    d.put(Model::Cart, -24.0, 12.0, 0.5, 1.0);
    d.put(Model::Cart, 30.0, -14.0, 2.6, 1.0);
    // Offerings at the foot of the Riverblade's pommel.
    for (i, (x, z)) in [(-20.0f32, -28.0f32), (-16.5, -42.5), (-23.5, -36.0), (-19.0, -48.0)].iter().enumerate() {
        d.put(Model::Offering, *x, *z, i as f32, 1.0);
        d.candle_ground(*x + 0.5, *z + 0.3, 7.0);
    }
    d.put(Model::Doll, -21.5, -33.2, 0.8, 1.0);
    d.put(Model::TallyStone, -26.0, -30.0, 1.4, 1.4);
}

fn spearhold(d: &mut Dress) {
    use crate::regions::SPX;
    let kz = -135.0f32;
    // The garrison's quarters: bedrolls in rows, a mess table left mid-meal, a pot, tally stones.
    for i in 0..6 {
        let (x, z) = (SPX - 24.0 + (i % 3) as f32 * 3.2, kz + 8.0 + (i / 3) as f32 * 3.0);
        d.put(Model::Bedroll, x, z, 1.5708 + 0.1 * i as f32, 1.0);
    }
    d.put(Model::Boots, SPX - 21.0, kz + 5.4, 0.2, 1.0);
    d.put(Model::Boots, SPX - 17.5, kz + 11.2, -0.5, 1.0);
    d.put(Model::Table, SPX + 14.0, kz - 7.0, 0.0, 1.3);
    d.put(Model::Chair, SPX + 12.2, kz - 8.4, 0.2, 1.1);
    d.put(Model::Chair, SPX + 15.9, kz - 8.2, -0.3, 1.1);
    d.put(Model::Chair, SPX + 13.0, kz - 5.5, 3.3, 1.1);
    d.put(Model::Chair, SPX + 15.8, kz - 5.9, 2.6, 1.1);
    d.candle_ground(SPX + 14.2, kz - 7.2, 8.0);
    d.put(Model::CookPot, SPX - 10.0, kz + 14.0, 0.0, 1.2);
    d.put(Model::Barrel, SPX + 24.0, kz + 6.0, 0.0, 1.2);
    d.put(Model::Barrel, SPX + 25.4, kz + 7.0, 0.0, 1.2);
    d.put(Model::CrateBox, SPX + 23.6, kz + 8.6, 0.5, 1.2);
    d.put(Model::ClothLine, SPX - 6.0, kz - 18.0, 1.5708, 1.2);
    for (i, a) in [0.6f32, 1.9, 3.5, 5.2].iter().enumerate() {
        d.put(Model::TallyStone, SPX + a.cos() * 33.0, kz + a.sin() * 33.0, -a - 1.5708, 1.5 + i as f32 * 0.1);
    }
    // Along the shaft's south rim: a cart that never reached the keep.
    d.put(Model::Cart, SPX - 12.0, -28.0, 1.57, 1.1);
    d.put(Model::Sack, SPX - 10.0, -26.5, 0.0, 1.0);
    d.put(Model::Boots, SPX - 7.0, -24.0, 0.7, 1.0);
}

fn market(d: &mut Dress) {
    // A feast laid for more people than came: seven chairs, two plates still full.
    for (i, x) in [-9.0f32, -6.6, -4.2].iter().enumerate() {
        d.put(Model::Table, *x, -66.0, 0.0, 1.35);
        d.candle_ground(*x, -66.0, 7.5);
        let _ = i;
    }
    for x in [-9.6f32, -7.2, -4.8] {
        d.put(Model::Chair, x, -68.4, 0.0, 1.15);
        d.put(Model::Chair, x + 0.6, -63.6, 3.14159, 1.15);
    }
    d.put(Model::Chair, -11.4, -66.0, 1.5708, 1.15);
    // Clutter at the stalls.
    for k in 0..16 {
        let f = k as f32;
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let z = -16.0 - f * 11.0 - (f * 1.7).sin() * 3.0;
        if (-110.0..-90.0).contains(&z) {
            continue;
        }
        let x = side * (16.4 + (f * 0.9).cos().abs() * 2.0);
        let m = [Model::Barrel, Model::CrateBox, Model::Sack, Model::Barrel][k % 4];
        d.put(m, x, z, f, 1.1);
        if k % 3 == 0 {
            d.put(Model::CrateBox, x + side * 1.0, z + 1.2, f * 1.7, 1.1);
        }
    }
    d.put(Model::Cart, 12.0, -34.0, 0.3, 1.2);
    d.put(Model::Cart, -13.0, -190.0, 2.4, 1.2);
    // Children's things by the well.
    d.put(Model::Doll, 2.9, -50.4, 0.6, 1.0);
    d.put(Model::Doll, -3.4, -48.8, -0.8, 1.0);
    d.put(Model::Offering, 0.0, -53.8, 0.0, 1.0);
    d.candle_ground(0.8, -53.5, 7.0);
    d.put(Model::ClothLine, 12.0, -150.0, 0.2, 1.3);
    d.put(Model::TallyStone, -16.0, -12.0, 0.4, 1.4);
}

fn lake(d: &mut Dress) {
    let (deck, water) = (0.8f32, -3.0f32);
    // Boats pulled up on the shore, one adrift with a lantern still lit.
    d.put(Model::Rowboat, -9.0, -27.0, 0.3, 1.1);
    d.put(Model::Rowboat, 10.5, -26.0, -0.4, 1.1);
    d.put_at(Model::Rowboat, Vec3::new(-15.0, water - 0.15, -78.0), 0.9, 1.1);
    d.put_at(Model::Rowboat, Vec3::new(16.0, water - 0.15, -138.0), -0.5, 1.1);
    d.parts.push(part(Shape::Model(Model::Lantern), Vec3::new(14.8, water + 0.55, -138.6), Quat::IDENTITY, Vec3::splat(0.5), [1.0; 3], 0.0));
    d.w.lamps.push(Lamp { pos: Vec3::new(14.8, water + 1.0, -138.6), color: [0.7, 0.85, 1.0], radius: 14.0, floor: water, pool: true });
    d.put(Model::ClothLine, -5.5, -22.0, 0.1, 1.4);
    d.put(Model::ClothLine, 7.5, -21.0, -0.2, 1.4);
    d.put(Model::Barrel, -2.0, -23.0, 0.0, 1.1);
    d.put(Model::CrateBox, 4.2, -23.4, 0.3, 1.1);
    // The pier-end seat: a chair, a cup of something, a rod propped, as if they stepped away.
    d.put_at(Model::Chair, Vec3::new(0.4, deck, -158.0), 0.1, 1.2);
    d.put_at(Model::Offering, Vec3::new(1.7, deck, -158.6), 0.0, 0.8);
    d.candle(Vec3::new(1.9, deck + 0.14, -158.4), 8.0);
    d.put_at(Model::Barrel, Vec3::new(2.2, deck, -141.0), 0.0, 1.1);
    d.put_at(Model::Barrel, Vec3::new(-2.2, deck, -128.0), 0.0, 1.1);
    d.put_at(Model::CrateBox, Vec3::new(2.0, deck, -42.0), 0.2, 1.1);
    d.put_at(Model::Sack, Vec3::new(-2.0, deck, -35.0), 0.0, 1.0);
    d.put_at(Model::Boots, Vec3::new(1.0, deck, -94.0), 0.4, 1.0);
}

fn crown(d: &mut Dress) {
    // Offerings laid before Ossan's open palm: dolls, bowls, candles, little swords.
    for i in 0..14 {
        let f = i as f32;
        let a = f * 2.399;
        let r = 4.0 + (f * 0.77).fract() * 9.0;
        let (x, z) = (a.cos() * r * 1.1, -84.0 + a.sin() * r * 0.8);
        match i % 4 {
            0 => {
                d.put(Model::Offering, x, z, f, 1.0);
                d.candle_ground(x + 0.5, z, 7.0);
            }
            1 => d.put(Model::Doll, x, z, f, 1.0),
            2 => d.put(Model::ToySword, x, z, f, 1.0),
            _ => d.put(Model::Boots, x, z, f * 0.7, 1.0),
        }
    }
    // Soldiers' boots and tally stones under the banners.
    for i in 0..9 {
        let f = i as f32;
        let x = -90.0 + (f * 47.3) % 180.0;
        let z = -26.0 - (f * 29.0) % 62.0;
        if x.abs() < 16.0 {
            continue;
        }
        d.put(if i % 3 == 0 { Model::TallyStone } else { Model::Boots }, x, z, f, 1.3);
    }
    d.put(Model::Cart, 22.0, -40.0, 0.6, 1.3);
    d.put(Model::Cart, -30.0, -56.0, 2.1, 1.3);
}
