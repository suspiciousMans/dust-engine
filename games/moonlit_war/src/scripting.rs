//! Small pieces of game logic written in Oxidized (`scripts/*.ox`).
//!
//! Scripts are compiled in the background to cdylibs (see
//! docs/SCRIPTING-OXIDIZED.md); until they are ready, or on a machine with no
//! compiler, the game uses the same formulas in Rust (`fallback_*`), so the
//! result never depends on scripting being available. A test checks that the
//! two agree.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

use dust_engine::behavior::Behavior;
use dust_engine::script::ox::{HeadlessApi, OxBehavior, OxRuntime};

pub fn fallback_flicker(t: f32) -> f32 {
    0.82 + 0.12 * (t * 11.0).sin() + 0.08 * (t * 23.0 + 1.3).sin() + 0.05 * (t * 41.0).sin()
}

pub fn fallback_fog(night: u32, base: [f32; 3]) -> [f32; 3] {
    let n = (night as f32).min(6.0);
    [base[0] + n * 0.006, base[1], base[2] - n * 0.006]
}

pub const NAMES: [&str; 4] = ["campfire", "mood", "lantern", "echo"];

/// Everything the scripts decide for one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    pub flicker: f32,
    pub fog: [f32; 3],
    pub lantern: f32,
    pub echo_alpha: f32,
}

pub fn fallback_lantern(t: f32) -> f32 {
    1.0 + 0.12 * (t * 3.0).sin() + 0.06 * (t * 7.1 + 0.5).sin()
}

pub fn fallback_echo_alpha(t: f32, len: f32) -> f32 {
    (t / 2.5).clamp(0.0, 1.0).min(((len - t) / 2.5).clamp(0.0, 1.0))
}

pub fn fallback(time: f32, night: u32, echo_t: f32, echo_len: f32, base: [f32; 3]) -> Mood {
    Mood { flicker: fallback_flicker(time), fog: fallback_fog(night, base), lantern: fallback_lantern(time), echo_alpha: fallback_echo_alpha(echo_t, echo_len) }
}

pub struct Live {
    _rt: OxRuntime,
    b: Vec<OxBehavior>,
    api: HeadlessApi,
}

impl Live {
    fn open(rt: OxRuntime) -> Option<Self> {
        if !NAMES.iter().all(|n| rt.is_loaded(n)) {
            return None;
        }
        let b = NAMES.iter().map(|n| rt.behavior(n)).collect();
        Some(Self { _rt: rt, b, api: HeadlessApi::default() })
    }

    fn run(&mut self, time: f32, dt: f32, night: u32, echo_t: f32, echo_len: f32, base: [f32; 3]) -> Option<Mood> {
        self.api.elapsed = time;
        self.b[1].state.tunables.insert("night".into(), night as f64);
        for (k, v) in ["base_r", "base_g", "base_b"].iter().zip(base) {
            self.b[1].state.tunables.insert((*k).into(), v as f64);
        }
        self.b[3].state.tunables.insert("t".into(), echo_t as f64);
        self.b[3].state.tunables.insert("len".into(), echo_len as f64);
        for b in self.b.iter_mut() {
            b.on_update(&mut self.api, dt);
        }
        let v = |i: usize, k: &str| self.b[i].state.vars.get(k).map(|x| *x as f32);
        Some(Mood {
            flicker: v(0, "flicker")?,
            fog: [v(1, "fog_r")?, v(1, "fog_g")?, v(1, "fog_b")?],
            lantern: v(2, "pulse")?,
            echo_alpha: v(3, "alpha")?,
        })
    }
}

pub struct Scripts {
    pending: Option<Receiver<Option<OxRuntime>>>,
    live: Option<Live>,
}

impl Scripts {
    /// Starts building the scripts on a worker thread. Cheap when the build cache is warm.
    pub fn start(dir: PathBuf, cache: PathBuf) -> Self {
        if std::env::var_os("MOONLIT_NO_SCRIPTS").is_some() || !dir.is_dir() {
            return Self { pending: None, live: None };
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let rt = match OxRuntime::new(&dir, &cache) {
                Ok(rt) => rt,
                Err(e) => {
                    log::info!("oxidized scripts unavailable ({e}); using built-in logic");
                    let _ = tx.send(None);
                    return;
                }
            };
            let mut ok = true;
            for r in rt.build_all() {
                match &r.result {
                    Ok(()) => log::info!("script {} ready", r.script),
                    Err(d) => {
                        ok = false;
                        log::warn!("script {} failed:\n{d}", r.script);
                    }
                }
            }
            let _ = tx.send(ok.then_some(rt));
        });
        Self { pending: Some(rx), live: None }
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.pending {
            if let Ok(res) = rx.try_recv() {
                self.pending = None;
                self.live = res.and_then(Live::open);
                if let Some(l) = self.live.as_mut() {
                    for b in l.b.iter_mut() {
                        b.on_ready(&mut l.api);
                    }
                    log::info!("oxidized scripts active: {}", NAMES.join(", "));
                }
            }
        }
    }

    /// Runs the scripts for this frame.
    pub fn tick(&mut self, time: f32, dt: f32, night: u32, echo_t: f32, echo_len: f32, base: [f32; 3]) -> Mood {
        self.poll();
        if let Some(m) = self.live.as_mut().and_then(|l| l.run(time, dt, night, echo_t, echo_len, base)) {
            return m;
        }
        fallback(time, night, echo_t, echo_len, base)
    }
}

pub fn scripts_dir(root: &Path) -> PathBuf {
    root.join("scripts")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_is_sane() {
        for i in 0..2000 {
            let f = fallback_flicker(i as f32 * 0.037);
            assert!((0.5..=1.2).contains(&f), "flicker {f}");
        }
        let b = [0.032, 0.048, 0.092];
        assert!(fallback_fog(0, b)[2] > fallback_fog(5, b)[2]);
        assert_eq!(fallback_fog(99, b), fallback_fog(6, b));
        assert_eq!(fallback_echo_alpha(0.0, 24.0), 0.0);
        assert_eq!(fallback_echo_alpha(12.0, 24.0), 1.0);
        assert_eq!(fallback_echo_alpha(24.0, 24.0), 0.0);
    }

    /// With the compiler present, the scripts must match the Rust fallbacks.
    #[test]
    fn scripts_match_the_rust_fallbacks() {
        let out = std::env::temp_dir().join(format!("moonlit_ox_{}", std::process::id()));
        let dir = scripts_dir(Path::new(env!("CARGO_MANIFEST_DIR")));
        let Ok(rt) = OxRuntime::new(&dir, &out) else {
            eprintln!("oxidized not installed; skipping");
            return;
        };
        for r in rt.build_all() {
            r.result.unwrap_or_else(|d| panic!("script {} failed:\n{d}", r.script));
        }
        let mut live = Live::open(rt).expect("all scripts load");
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        for i in 0..400 {
            let t = i as f32 * 0.061;
            let night = (i / 40) as u32;
            let echo_t = (i as f32 * 0.07) % 26.0;
            let base = crate::regions::INFO[(i / 100) % 5].fog;
            let got = live.run(t, 0.016, night, echo_t, 24.0, base).expect("outputs");
            let want = fallback(t, night, echo_t, 24.0, base);
            assert!(near(got.flicker, want.flicker), "flicker t={t}: {} vs {}", got.flicker, want.flicker);
            assert!(near(got.lantern, want.lantern), "lantern t={t}");
            assert!(near(got.echo_alpha, want.echo_alpha), "echo alpha t={echo_t}: {} vs {}", got.echo_alpha, want.echo_alpha);
            for k in 0..3 {
                assert!(near(got.fog[k], want.fog[k]), "fog night {night}");
            }
        }
        for b in live.b.iter_mut() {
            assert!(b.take_errors().is_empty());
        }
        std::fs::remove_dir_all(&out).ok();
    }
}
