//! Screenshot tour: `MOONLIT_SHOTS=<dir> cargo run -p moonlit_war` renders a
//! fixed list of camera setups, writes PNGs and exits. Used to review the look
//! without a human at the keyboard (run under Xvfb on CI / cloud machines).

use std::path::PathBuf;

use dust_engine::glow::{self, HasContext};

use crate::Moonlit;

struct Shot {
    name: &'static str,
    pos: (f32, f32),
    yaw: f32,
    pitch: f32,
    dist: f32,
    night: u32,
    intro_t: Option<f32>,
    echo_t: Option<f32>,
    settle: u32,
    free: Option<([f32; 3], [f32; 3])>,
    rest_t: Option<f32>,
}

const fn shot(name: &'static str, pos: (f32, f32), yaw: f32, pitch: f32, dist: f32) -> Shot {
    Shot { name, pos, yaw, pitch, dist, night: 0, intro_t: None, echo_t: None, settle: 24, free: None, rest_t: None }
}

pub struct Tour {
    dir: PathBuf,
    shots: Vec<Shot>,
    idx: usize,
    frame: u32,
}

impl Tour {
    pub fn from_env() -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("MOONLIT_SHOTS")?);
        std::fs::create_dir_all(&dir).ok()?;
        let only: Option<Vec<String>> = std::env::var("MOONLIT_ONLY").ok().map(|s| s.split(',').map(str::to_owned).collect());
        let mut shots = vec![
            Shot { intro_t: Some(1.8), ..shot("01_intro_the_moon", (-6.0, 22.0), 0.0, 0.2, 9.0) },
            Shot { intro_t: Some(6.5), ..shot("02_intro_push_in", (-6.0, 22.0), 0.0, 0.2, 9.0) },
            shot("03_the_valley", (-6.0, 22.0), 0.0, 0.09, 12.0),
            Shot { free: Some(([-44.0, 15.0, 12.0], [48.0, 9.0, -40.0])), ..shot("04_riverblade_hilt", (-24.0, -14.0), -1.2, 0.12, 12.0) },
            Shot { free: Some(([104.0, 14.0, 8.0], [58.0, 4.0, -36.0])), ..shot("04b_riverblade_bridge", (99.0, 0.0), -0.5, 0.12, 12.0) },
            Shot { free: Some(([-20.0, 16.0, 60.0], [40.0, 62.0, -100.0])), ..shot("06_far_landmarks", (-14.0, 52.0), -0.57, 0.1, 12.0) },
            Shot { echo_t: Some(9.0), settle: 6, free: Some(([118.0, 11.0, -66.0], [96.0, 7.0, -35.0])), ..shot("07_echo_ghosts", (92.0, -52.0), 3.14, 0.28, 11.0) },
            Shot { night: 1, free: Some(([5.0, 3.0, 19.5], [-3.0, 2.6, 6.0])), ..shot("05_camp_night", (3.0, 10.0), 3.4, 0.12, 8.0) },
            Shot { night: 3, free: Some(([-55.0, 2.2, 63.0], [-60.0, 3.0, 70.0])), ..shot("08_staring_figures", (-45.0, 60.0), 2.16, 0.08, 6.0) },
            Shot { night: 1, rest_t: Some(2.2), settle: 4, ..shot("10_the_dream", (3.0, 10.0), 3.4, 0.12, 8.0) },
            shot("09_on_the_blade", (70.0, -35.0), -1.5708, 0.2, 12.0),
        ];
        if let Some(only) = only {
            shots.retain(|s| only.iter().any(|o| s.name.starts_with(o.as_str())));
        }
        Some(Self { dir, shots, idx: 0, frame: 0 })
    }

    pub fn finished(&self) -> bool {
        self.idx >= self.shots.len()
    }

    pub fn update(&mut self, g: &mut Moonlit, _dt: f32) {
        let Some(s) = self.shots.get(self.idx) else { return };
        if self.frame == 0 {
            let y = g.world.support(s.pos.0, s.pos.1, 200.0);
            g.player.pos = dust_engine::glam::Vec3::new(s.pos.0, y, s.pos.1);
            g.player.yaw = dust_engine::follow::heading_of(dust_engine::glam::Vec3::new(-s.yaw.sin(), 0.0, -s.yaw.cos())).unwrap_or(0.0);
            g.player.moving = false;
            g.night = s.night;
            g.echo.active = s.echo_t.is_some();
            g.echo.t = s.echo_t.unwrap_or(0.0);
            g.echo.cooldown = 999.0;
            g.caption = None;
            g.rest = s.rest_t;
            if s.rest_t.is_some() {
                g.night = s.night;
                g.caption = Some((g.story.dreams[0].clone(), 99.0));
            }
            g.build_rail();
            let heading = g.player.yaw;
            g.place_party_behind(heading);
        }
        g.cam_yaw = s.yaw;
        g.cam_pitch = s.pitch;
        g.cam_dist = s.dist;
        g.cam_override = s.free.map(|(e, t)| (dust_engine::glam::Vec3::from(e), dust_engine::glam::Vec3::from(t)));
        g.rail_t = s.intro_t;
        if s.echo_t.is_none() {
            g.echo.active = false;
        }
        self.frame += 1;
    }

    pub fn after_render(&mut self, gl: &glow::Context, size: (u32, u32)) {
        let Some(s) = self.shots.get(self.idx) else { return };
        if self.frame < s.settle {
            return;
        }
        let (w, h) = (size.0 as usize, size.1 as usize);
        let mut buf = vec![0u8; w * h * 4];
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.read_buffer(glow::BACK);
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut buf));
        }
        // GL's origin is bottom-left; flip rows.
        let mut flipped = vec![0u8; buf.len()];
        for row in 0..h {
            let src = &buf[row * w * 4..(row + 1) * w * 4];
            let dst = (h - 1 - row) * w * 4;
            flipped[dst..dst + w * 4].copy_from_slice(src);
        }
        let path = self.dir.join(format!("{}.png", s.name));
        match image::save_buffer(&path, &flipped, w as u32, h as u32, image::ColorType::Rgba8) {
            Ok(()) => log::info!("wrote {}", path.display()),
            Err(e) => log::error!("screenshot {}: {e}", path.display()),
        }
        self.idx += 1;
        self.frame = 0;
    }
}
