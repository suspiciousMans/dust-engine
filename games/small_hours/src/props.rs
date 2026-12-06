//! Small dynamic things: plates of food, cups, bills, a tiny block font for neon.

use dust_engine::glam::{Mat4, Vec3};

use crate::geo::{hex, mat, Geo};
use crate::items::Item;

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A plate or cup with the thing on it, sitting on y = 0.
pub fn item_geo(item: Item) -> Geo {
    let mut g = Geo::new();
    let c = item.color();
    let white = hex(0xe8e3d3);
    if item.is_drink() {
        match item {
            Item::Coffee | Item::Tea => {
                g.style(white, mat::PLAIN, 0.0).cylinder(v3(0.0, 0.0, 0.0), 0.05, 0.015, 10);
                g.frustum(v3(0.0, 0.015, 0.0), 0.034, 0.045, 0.06, 10);
                g.style(c, mat::PLAIN, 0.1).disc(v3(0.0, 0.07, 0.0), 0.04, 10, true);
                g.style(white, mat::PLAIN, 0.0).bbox(v3(0.04, 0.035, -0.008), v3(0.065, 0.06, 0.008));
            }
            Item::Soda => {
                g.style(hex(0xcfd8d8), mat::PLAIN, 0.2).frustum(v3(0.0, 0.0, 0.0), 0.035, 0.045, 0.13, 10);
                g.style(c, mat::PLAIN, 0.3).frustum(v3(0.0, 0.01, 0.0), 0.033, 0.042, 0.1, 10);
                g.style(hex(0xe8e3d3), mat::PLAIN, 0.0).rod(v3(0.01, 0.1, 0.0), v3(0.03, 0.2, 0.0), 0.006, 4);
            }
            _ => {
                g.style(hex(0xcfd8d8), mat::PLAIN, 0.2).frustum(v3(0.0, 0.0, 0.0), 0.04, 0.052, 0.17, 10);
                g.style(c, mat::PLAIN, 0.4).frustum(v3(0.0, 0.01, 0.0), 0.038, 0.05, 0.12, 10);
                g.style(hex(0xfff0f0), mat::PLAIN, 0.3).sphere(v3(0.0, 0.14, 0.0), 0.04);
            }
        }
        return g;
    }
    g.style(white, mat::PLAIN, 0.0).frustum(v3(0.0, 0.0, 0.0), 0.1, 0.13, 0.02, 12);
    g.style(shade(white), mat::PLAIN, 0.0).disc(v3(0.0, 0.021, 0.0), 0.09, 12, true);
    match item {
        Item::Burger => {
            g.style(hex(0xb7792f), mat::CLOTH, 0.0).ellipsoid(v3(0.0, 0.035, 0.0), v3(0.075, 0.025, 0.075), 10, 4);
            g.style(hex(0x4a2a1c), mat::CLOTH, 0.0).cylinder(v3(0.0, 0.055, 0.0), 0.078, 0.02, 10);
            g.style(hex(0x5a9a3a), mat::CLOTH, 0.0).cylinder(v3(0.0, 0.075, 0.0), 0.08, 0.01, 10);
            g.style(hex(0xc89a4a), mat::CLOTH, 0.0).ellipsoid(v3(0.0, 0.09, 0.0), v3(0.075, 0.04, 0.075), 10, 4);
        }
        Item::Fries => {
            g.style(c, mat::CLOTH, 0.1);
            for i in 0..9 {
                let a = i as f32 * 0.7;
                g.bbox(v3(a.cos() * 0.045 - 0.007, 0.02, a.sin() * 0.045 - 0.007), v3(a.cos() * 0.045 + 0.007, 0.09 + (i % 3) as f32 * 0.015, a.sin() * 0.045 + 0.007));
            }
        }
        Item::Eggs => {
            g.style(hex(0xfaf6e8), mat::CLOTH, 0.1).ellipsoid(v3(-0.02, 0.028, 0.0), v3(0.06, 0.012, 0.05), 10, 3);
            g.style(c, mat::CLOTH, 0.3).sphere(v3(-0.02, 0.04, 0.0), 0.02);
            g.style(hex(0xc89a4a), mat::CLOTH, 0.0).bbox(v3(0.03, 0.022, -0.04), v3(0.085, 0.04, 0.04));
        }
        Item::Toast => {
            g.style(c, mat::CLOTH, 0.0).bbox(v3(-0.06, 0.022, -0.06), v3(0.06, 0.04, 0.0));
            g.bbox(v3(-0.05, 0.04, -0.01), v3(0.07, 0.058, 0.05));
        }
        Item::Pancakes => {
            g.style(c, mat::CLOTH, 0.0);
            for k in 0..3 {
                g.cylinder(v3(0.0, 0.022 + k as f32 * 0.02, 0.0), 0.075, 0.018, 10);
            }
            g.style(hex(0xf5d46a), mat::PLAIN, 0.4).bbox(v3(-0.015, 0.082, -0.015), v3(0.015, 0.095, 0.015));
        }
        Item::Soup => {
            g.style(hex(0xdcd7c7), mat::PLAIN, 0.0).frustum(v3(0.0, 0.02, 0.0), 0.06, 0.09, 0.06, 12);
            g.style(c, mat::PLAIN, 0.3).disc(v3(0.0, 0.075, 0.0), 0.08, 12, true);
        }
        Item::Pie => {
            g.style(hex(0xcf9a54), mat::CLOTH, 0.0).frustum(v3(0.0, 0.02, 0.0), 0.08, 0.1, 0.04, 3);
            g.style(c, mat::PLAIN, 0.2).bbox(v3(-0.03, 0.058, -0.03), v3(0.03, 0.064, 0.03));
        }
        Item::Meatloaf => {
            g.style(c, mat::CLOTH, 0.0).bbox(v3(-0.08, 0.02, -0.04), v3(0.08, 0.075, 0.04));
            g.style(hex(0xa83a2a), mat::PLAIN, 0.3).bbox(v3(-0.07, 0.075, -0.03), v3(0.07, 0.082, 0.03));
        }
        _ => {}
    }
    g
}

fn shade(c: [f32; 3]) -> [f32; 3] {
    [c[0] * 0.85, c[1] * 0.85, c[2] * 0.85]
}

/// A little stack of bills and coins on a saucer.
pub fn bills_geo() -> Geo {
    let mut g = Geo::new();
    g.style(hex(0x7bb86f), mat::PLAIN, 0.25);
    g.bbox(v3(-0.07, 0.0, -0.035), v3(0.07, 0.012, 0.035));
    g.bbox(v3(-0.06, 0.012, -0.03), v3(0.08, 0.022, 0.04));
    g.style(hex(0xe8dca0), mat::CHROME, 0.3).cylinder(v3(0.09, 0.0, 0.05), 0.02, 0.006, 8);
    g
}

/// Something old and wet that a quiet one left.
pub fn keepsake_geo() -> Geo {
    let mut g = Geo::new();
    g.style(hex(0xbfe8f0), mat::CHROME, 1.2).cylinder(v3(0.0, 0.0, 0.0), 0.025, 0.008, 8);
    g.sphere(v3(0.0, 0.02, 0.0), 0.012);
    g
}

pub fn ticket_geo() -> Geo {
    let mut g = Geo::new();
    g.style(hex(0xf2ead2), mat::PLAIN, 0.35);
    g.bbox(v3(-0.05, -0.16, -0.004), v3(0.05, 0.0, 0.004));
    g
}

pub fn dirty_geo() -> Geo {
    let mut g = Geo::new();
    g.style(hex(0xd8d2c0), mat::PLAIN, 0.0).frustum(v3(0.0, 0.0, 0.0), 0.1, 0.13, 0.02, 12);
    g.style(hex(0x6b4a2a), mat::PLAIN, 0.0).bbox(v3(-0.05, 0.02, -0.03), v3(0.03, 0.03, 0.04));
    g
}

/// 5x5 block glyphs: each row is 5 bits, top to bottom.
fn glyph(c: char) -> [u8; 5] {
    match c.to_ascii_uppercase() {
        'A' => [0b01110, 0b10001, 0b11111, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b11110, 0b10001, 0b11110],
        'C' => [0b01111, 0b10000, 0b10000, 0b10000, 0b01111],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b11110, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b11110, 0b10000, 0b10000],
        'G' => [0b01111, 0b10000, 0b10011, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b11111, 0b10001, 0b10001],
        'I' => [0b11111, 0b00100, 0b00100, 0b00100, 0b11111],
        'J' => [0b00111, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b11100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b11110, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b11110, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b01110, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b01010, 0b00100, 0b01010, 0b10001],
        'Y' => [0b10001, 0b01010, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00010, 0b00100, 0b01000, 0b11111],
        '\'' => [0b00100, 0b00100, 0b00000, 0b00000, 0b00000],
        _ => [0; 5],
    }
}

/// Block-letter text lying in the XY plane facing +z, left edge at x = 0, baseline y = 0, `k` metres per cell.
pub fn block_text(g: &mut Geo, text: &str, k: f32, depth: f32) {
    let mut x = 0.0;
    for ch in text.chars() {
        let rows = glyph(ch);
        for (r, bits) in rows.iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    let (x0, y0) = (x + col as f32 * k, (4 - r) as f32 * k);
                    g.bbox(v3(x0, y0, 0.0), v3(x0 + k * 0.82, y0 + k * 0.82, depth));
                }
            }
        }
        x += 6.0 * k;
    }
}

pub fn text_width(text: &str, k: f32) -> f32 {
    text.chars().count() as f32 * 6.0 * k - k
}

/// Wraps `block_text` centred on x = 0.
pub fn centered_text(g: &mut Geo, text: &str, k: f32, depth: f32) {
    let w = text_width(text, k);
    g.at(Mat4::from_translation(v3(-w * 0.5, 0.0, 0.0)), |g| block_text(g, text, k, depth));
}
