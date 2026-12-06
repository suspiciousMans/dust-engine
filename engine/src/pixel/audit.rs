//! Screenshot / gallery test harness for pixel-art games.
//!
//! Promoted from PHOSPHOR's `gallery` test. Draw every screen of a game onto a
//! [`PixelCanvas`] with `text_log` on, hand each one to
//! [`LayoutAudit::check`], and finish with [`LayoutAudit::assert_clean`]. It
//! needs no window or GPU, so it runs in CI. The audit fails on text that
//! overlaps other text or leaves the canvas.
//!
//! Set the environment variable you pass to [`LayoutAudit::new`] (for example
//! `MYGAME_GALLERY=/tmp/shots`) to also write each screen as a 4x PNG.

use std::path::PathBuf;

use super::{PixelCanvas, TextBox};

/// A canvas ready for auditing: text drawing is recorded.
pub fn recording_canvas(w: u32, h: u32) -> PixelCanvas {
    let mut c = PixelCanvas::new(w, h);
    c.text_log = Some(Vec::new());
    c
}

/// Problems found in one canvas's recorded text: boxes off the canvas, and
/// pairs of boxes that overlap. Pure, so it can be tested without files.
pub fn layout_problems(name: &str, c: &PixelCanvas) -> Vec<String> {
    let mut out = Vec::new();
    let boxes: &[TextBox] = c.text_log.as_deref().unwrap_or(&[]);
    for (i, a) in boxes.iter().enumerate() {
        if a.x < 0 || a.y < 0 || a.x + a.w > c.width() || a.y + a.h > c.height() {
            out.push(format!("{name}: off canvas {a:?}"));
        }
        for b in &boxes[i + 1..] {
            if a.overlaps(b) {
                out.push(format!("{name}: {:?} @({},{}) overlaps {:?} @({},{})", a.text, a.x, a.y, b.text, b.x, b.y));
            }
        }
    }
    out
}

pub struct LayoutAudit {
    dir: Option<PathBuf>,
    prefix: String,
    pub problems: Vec<String>,
    pub shots: usize,
}

impl LayoutAudit {
    /// `env_var` names the variable that, when set to a directory, makes
    /// `check` also save PNGs there. `prefix` is prepended to file names.
    pub fn new(env_var: &str, prefix: &str) -> Self {
        let dir = std::env::var_os(env_var).filter(|d| !d.is_empty()).map(PathBuf::from);
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).expect("create gallery dir");
        }
        Self { dir, prefix: prefix.to_string(), problems: Vec::new(), shots: 0 }
    }

    /// Records the layout problems of `c` and, if a gallery dir is set, saves
    /// it as `<prefix><name>.png` at 4x.
    pub fn check(&mut self, name: &str, c: &PixelCanvas) {
        self.shots += 1;
        self.problems.extend(layout_problems(name, c));
        if let Some(d) = &self.dir {
            let (w, h) = (c.width() as u32, c.height() as u32);
            let img = image::RgbaImage::from_raw(w, h, c.pixels().to_vec()).expect("canvas size");
            let big = image::imageops::resize(&img, w * 4, h * 4, image::imageops::FilterType::Nearest);
            big.save(d.join(format!("{}{name}.png", self.prefix))).expect("save gallery png");
        }
    }

    /// Panics listing every problem, or if fewer than `min_shots` canvases
    /// were checked (a guard against a gallery that silently draws nothing).
    pub fn assert_clean(&mut self, min_shots: usize) {
        assert!(self.shots >= min_shots, "gallery drew {} screens, expected at least {min_shots}", self.shots);
        self.problems.dedup();
        assert!(self.problems.is_empty(), "{} layout problems:\n{}", self.problems.len(), self.problems.join("\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_layout_passes_and_counts_shots() {
        let mut c = recording_canvas(100, 50);
        c.text(2, 2, "HI", super::super::hex(0xFFFFFF));
        c.text(2, 20, "THERE", super::super::hex(0xFFFFFF));
        let mut a = LayoutAudit::new("DUST_TEST_NO_SUCH_GALLERY_VAR", "");
        a.check("ok", &c);
        a.assert_clean(1);
    }

    #[test]
    fn overlap_and_off_canvas_are_reported() {
        let mut c = recording_canvas(40, 20);
        c.text(2, 2, "OVERLAP", super::super::hex(0xFFFFFF));
        c.text(4, 3, "HIT", super::super::hex(0xFFFFFF));
        c.text(30, 2, "WAYTOOLONG", super::super::hex(0xFFFFFF));
        let p = layout_problems("s", &c);
        assert!(p.iter().any(|m| m.contains("overlaps")), "{p:?}");
        assert!(p.iter().any(|m| m.contains("off canvas")), "{p:?}");
    }

    #[test]
    #[should_panic(expected = "layout problems")]
    fn assert_clean_panics_on_problems() {
        let mut c = recording_canvas(40, 20);
        c.text(2, 2, "ABCDEFG", super::super::hex(0xFFFFFF));
        c.text(3, 2, "ABCDEFG", super::super::hex(0xFFFFFF));
        let mut a = LayoutAudit::new("DUST_TEST_NO_SUCH_GALLERY_VAR", "");
        a.check("bad", &c);
        a.assert_clean(1);
    }

    #[test]
    #[should_panic(expected = "expected at least")]
    fn an_empty_gallery_fails() {
        LayoutAudit::new("DUST_TEST_NO_SUCH_GALLERY_VAR", "").assert_clean(1);
    }

    #[test]
    fn png_is_written_when_the_dir_is_set() {
        let dir = std::env::temp_dir().join(format!("dust_audit_{}", std::process::id()));
        std::env::set_var("DUST_TEST_GALLERY_DIR_A", &dir);
        let mut a = LayoutAudit::new("DUST_TEST_GALLERY_DIR_A", "p_");
        a.check("shot", &recording_canvas(8, 8));
        assert!(dir.join("p_shot.png").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
