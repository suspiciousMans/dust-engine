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

pub fn fallback_fog(night: u32) -> [f32; 3] {
    let n = (night as f32).min(6.0);
    [0.032 + n * 0.006, 0.048, 0.092 - n * 0.006]
}

pub struct Live {
    _rt: OxRuntime,
    fire: OxBehavior,
    mood: OxBehavior,
    api: HeadlessApi,
}

impl Live {
    fn open(rt: OxRuntime) -> Option<Self> {
        if !(rt.is_loaded("campfire") && rt.is_loaded("mood")) {
            return None;
        }
        let (fire, mood) = (rt.behavior("campfire"), rt.behavior("mood"));
        Some(Self { _rt: rt, fire, mood, api: HeadlessApi::default() })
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
                    l.fire.on_ready(&mut l.api);
                    l.mood.on_ready(&mut l.api);
                    log::info!("oxidized scripts active: campfire, mood");
                }
            }
        }
    }

    /// Runs the scripts for this frame; returns (flame flicker, fog colour).
    pub fn tick(&mut self, time: f32, dt: f32, night: u32) -> (f32, [f32; 3]) {
        self.poll();
        if let Some(l) = self.live.as_mut() {
            l.api.elapsed = time;
            l.fire.on_update(&mut l.api, dt);
            l.mood.state.tunables.insert("night".into(), night as f64);
            l.mood.on_update(&mut l.api, dt);
            let g = |b: &OxBehavior, k: &str| b.state.vars.get(k).copied();
            if let (Some(f), Some(r), Some(gr), Some(b)) = (g(&l.fire, "flicker"), g(&l.mood, "fog_r"), g(&l.mood, "fog_g"), g(&l.mood, "fog_b")) {
                return (f as f32, [r as f32, gr as f32, b as f32]);
            }
        }
        (fallback_flicker(time), fallback_fog(night))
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
        assert!(fallback_fog(0)[2] > fallback_fog(5)[2]);
        assert_eq!(fallback_fog(99), fallback_fog(6));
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
        let mut live = Live::open(rt).expect("both scripts load");
        for i in 0..200 {
            let t = i as f32 * 0.053;
            live.api.elapsed = t;
            live.fire.on_update(&mut live.api, 0.016);
            let got = live.fire.state.vars["flicker"] as f32;
            assert!((got - fallback_flicker(t)).abs() < 1e-3, "t={t}: script {got} vs rust {}", fallback_flicker(t));
        }
        for night in 0..9u32 {
            live.mood.state.tunables.insert("night".into(), night as f64);
            live.mood.on_update(&mut live.api, 0.016);
            let want = fallback_fog(night);
            for (k, w) in [("fog_r", want[0]), ("fog_g", want[1]), ("fog_b", want[2])] {
                let got = live.mood.state.vars[k] as f32;
                assert!((got - w).abs() < 1e-4, "night {night} {k}: script {got} vs rust {w}");
            }
        }
        assert!(live.fire.take_errors().is_empty() && live.mood.take_errors().is_empty());
        std::fs::remove_dir_all(&out).ok();
    }
}
