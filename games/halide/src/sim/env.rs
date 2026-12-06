//! Time of day: sun, sky, fog colour and how thick the fog lies.

use dust_engine::glam::Vec3;

pub struct Sky {
    pub fog: [f32; 3],
    pub horizon: [f32; 3],
    pub zenith: [f32; 3],
    pub sun_color: [f32; 3],
    pub ambient: [f32; 3],
    pub sun_dir: Vec3,
    pub stars: f32,
    pub daylight: f32,
}

struct Key {
    h: f32,
    fog: [f32; 3],
    zen: [f32; 3],
    sun: [f32; 3],
    amb: [f32; 3],
}

const KEYS: [Key; 9] = [
    Key { h: 0.0, fog: [0.07, 0.09, 0.13], zen: [0.03, 0.04, 0.08], sun: [0.04, 0.05, 0.09], amb: [0.08, 0.10, 0.16] },
    Key { h: 4.6, fog: [0.07, 0.09, 0.13], zen: [0.03, 0.04, 0.08], sun: [0.04, 0.05, 0.09], amb: [0.08, 0.10, 0.16] },
    Key { h: 5.9, fog: [0.62, 0.62, 0.60], zen: [0.40, 0.48, 0.56], sun: [0.50, 0.34, 0.22], amb: [0.34, 0.37, 0.41] },
    Key { h: 7.6, fog: [0.67, 0.71, 0.69], zen: [0.50, 0.62, 0.70], sun: [0.56, 0.52, 0.43], amb: [0.42, 0.47, 0.48] },
    Key { h: 12.0, fog: [0.75, 0.79, 0.77], zen: [0.60, 0.72, 0.80], sun: [0.76, 0.74, 0.68], amb: [0.50, 0.55, 0.55] },
    Key { h: 16.5, fog: [0.71, 0.71, 0.66], zen: [0.55, 0.62, 0.68], sun: [0.72, 0.60, 0.42], amb: [0.45, 0.46, 0.44] },
    Key { h: 18.3, fog: [0.60, 0.48, 0.50], zen: [0.30, 0.32, 0.45], sun: [0.50, 0.25, 0.17], amb: [0.30, 0.28, 0.34] },
    Key { h: 19.6, fog: [0.20, 0.19, 0.27], zen: [0.09, 0.10, 0.19], sun: [0.10, 0.08, 0.14], amb: [0.14, 0.14, 0.23] },
    Key { h: 21.5, fog: [0.07, 0.09, 0.13], zen: [0.03, 0.04, 0.08], sun: [0.04, 0.05, 0.09], amb: [0.08, 0.10, 0.16] },
];

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 at night, 1 in full day.
pub fn daylight(hour: f32) -> f32 {
    let h = hour.rem_euclid(24.0);
    (smooth(5.2, 7.0, h) * (1.0 - smooth(17.6, 19.4, h))).max(0.06)
}

/// How thick the fog lies at this hour before the day and place add to it.
pub fn base_fog(hour: f32) -> f32 {
    const P: [(f32, f32); 8] = [(0.0, 0.92), (5.5, 0.92), (7.0, 0.84), (9.5, 0.58), (12.5, 0.34), (16.0, 0.44), (19.0, 0.70), (22.0, 0.9)];
    let h = hour.rem_euclid(24.0);
    for w in P.windows(2) {
        if h >= w[0].0 && h <= w[1].0 {
            let t = (h - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1 + (w[1].1 - w[0].1) * t;
        }
    }
    0.92
}

pub fn sky(hour: f32) -> Sky {
    let h = hour.rem_euclid(24.0);
    let mut a = &KEYS[0];
    let mut b = &KEYS[KEYS.len() - 1];
    for w in KEYS.windows(2) {
        if h >= w[0].h && h <= w[1].h {
            a = &w[0];
            b = &w[1];
            break;
        }
    }
    let t = if b.h > a.h { ((h - a.h) / (b.h - a.h)).clamp(0.0, 1.0) } else { 0.0 };
    let fog = mix(a.fog, b.fog, t);
    let zen = mix(a.zen, b.zen, t);
    // The sun rides from the east at 6 to the west at 18.5, low, because it is autumn.
    let p = ((h - 6.0) / 12.5).clamp(-0.1, 1.1) * std::f32::consts::PI;
    let el = (p.sin() * 0.85).max(0.04) * 0.9;
    let az = p;
    let dir = Vec3::new(az.cos() * el.cos(), el.sin(), -az.sin().abs() * 0.4 * el.cos() + 0.15).normalize();
    Sky {
        fog,
        horizon: [fog[0] * 1.05, fog[1] * 1.05, fog[2] * 1.05],
        zenith: zen,
        sun_color: mix(a.sun, b.sun, t),
        ambient: mix(a.amb, b.amb, t),
        sun_dir: dir,
        stars: 1.0 - smooth(4.8, 6.0, h) * (1.0 - smooth(19.4, 21.0, h)),
        daylight: daylight(h),
    }
}

/// Sleeping hours of the wood: past this the fog turns you home.
pub const LATE: f32 = 23.2;
pub const DAWN: f32 = 5.5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_is_bright_and_night_is_dark() {
        assert!(daylight(12.0) > 0.95);
        assert!(daylight(2.0) < 0.1);
        assert!(base_fog(6.0) > base_fog(12.5));
        let s = sky(12.0);
        assert!(s.sun_dir.y > 0.2);
        assert!(sky(1.0).stars > 0.9 && sky(12.0).stars < 0.1);
    }
}
