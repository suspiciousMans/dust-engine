//! Dream postcards: photo mode's state and filters, and getting the picture
//! out of the game as a PNG (a file on desktop, a download in the browser).

use crate::look::Grade;
use anyhow::Result;
use dust_engine::glam::Vec3;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Natural,
    Polaroid,
    Film,
    Dreamy,
    Noir,
}

pub const FILTERS: [Filter; 5] = [Filter::Natural, Filter::Polaroid, Filter::Film, Filter::Dreamy, Filter::Noir];

impl Filter {
    pub fn name(self) -> &'static str {
        match self {
            Filter::Natural => "NATURAL",
            Filter::Polaroid => "POLAROID",
            Filter::Film => "FILM GRAIN",
            Filter::Dreamy => "DREAMY BLOOM",
            Filter::Noir => "BLACK & WHITE",
        }
    }

    pub fn next(self, d: i32) -> Filter {
        let i = FILTERS.iter().position(|f| *f == self).unwrap_or(0) as i32;
        FILTERS[(i + d).rem_euclid(FILTERS.len() as i32) as usize]
    }

    /// Only the polaroid has a paper border and a handwritten caption.
    pub fn framed(self) -> bool {
        self == Filter::Polaroid
    }

    pub fn grade(self) -> Grade {
        let g = Grade::default();
        match self {
            Filter::Natural => g,
            Filter::Polaroid => Grade { saturation: 0.9, contrast: 1.08, tint: [1.07, 1.02, 0.9], vignette: 0.18, grain: 0.06, ..g },
            Filter::Film => Grade { saturation: 0.82, contrast: 1.12, tint: [1.04, 1.0, 0.94], vignette: 0.4, grain: 0.34, ..g },
            Filter::Dreamy => Grade { saturation: 1.18, contrast: 0.92, tint: [1.06, 0.97, 1.1], vignette: 0.12, blur: 1.6, bloom: 0.5, ..g },
            Filter::Noir => Grade { saturation: 0.0, contrast: 1.25, vignette: 0.5, grain: 0.22, ..g },
        }
    }
}

/// Photo mode: where you look, how far you zoom, and which look is chosen.
#[derive(Clone, Debug)]
pub struct Photo {
    pub filter: Filter,
    /// Turned (0 = north, -z) and tilted (up is positive), from your own eyes.
    pub yaw: f32,
    pub pitch: f32,
    /// The lens: field of view in degrees.
    pub fov: f32,
    /// The shutter flash, 1 -> 0.
    pub shutter: f32,
    /// Take the picture on the next drawn frame (hides the controls for it).
    pub capture: bool,
    /// What happened to the last picture, and for how long to show it.
    pub note: Option<(String, f32)>,
}

impl Default for Photo {
    fn default() -> Self {
        Photo { filter: Filter::Natural, yaw: 0.0, pitch: 0.0, fov: 75.0, shutter: 0.0, capture: false, note: None }
    }
}

pub const FOV_RANGE: (f32, f32) = (18.0, 95.0);
pub const PITCH_RANGE: (f32, f32) = (-1.35, 1.35);

impl Photo {
    /// Turn, tilt and zoom (a `zoom_mul` under 1 narrows the lens).
    pub fn look(&mut self, dyaw: f32, dpitch: f32, zoom_mul: f32) {
        self.yaw = (self.yaw + dyaw).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + dpitch).clamp(PITCH_RANGE.0, PITCH_RANGE.1);
        self.fov = (self.fov * zoom_mul).clamp(FOV_RANGE.0, FOV_RANGE.1);
    }

    /// The camera's position and target, looking out from `eye`.
    pub fn camera(&self, eye: Vec3) -> (Vec3, Vec3) {
        let (s, c) = self.pitch.sin_cos();
        (eye, eye + Vec3::new(self.yaw.sin() * c, s, -self.yaw.cos() * c) * 6.0)
    }
}

// ------------------------------------------------------------------ files

/// Where postcards go on a desktop: a `Postcards` folder beside the save.
pub fn postcards_dir(save: &Path) -> PathBuf {
    if let Ok(p) = std::env::var("DREAMSCAPE_POSTCARDS") {
        return PathBuf::from(p);
    }
    save.parent().map(|p| p.join("Postcards")).unwrap_or_else(|| PathBuf::from("Postcards"))
}

/// `dream-postcard-0007-2026-12-11.png`, with the dream's name in it.
pub fn file_name(n: u32, date: &str, dream: &str) -> String {
    let slug: String = dream.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let slug = slug.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
    let slug: String = slug.chars().take(28).collect();
    if slug.is_empty() {
        format!("postcard-{n:04}-{date}.png")
    } else {
        format!("postcard-{n:04}-{slug}-{date}.png")
    }
}

/// RGBA pixels (top row first) to a PNG, dropping the alpha.
pub fn encode_png(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>> {
    use image::codecs::png::PngEncoder;
    use image::{ExtendedColorType, ImageEncoder};
    anyhow::ensure!(rgba.len() == (w * h * 4) as usize, "pixel buffer does not match {w}x{h}");
    let rgb: Vec<u8> = rgba.chunks(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut out = Vec::new();
    PngEncoder::new(&mut out).write_image(&rgb, w, h, ExtendedColorType::Rgb8)?;
    Ok(out)
}

#[cfg_attr(not(target_os = "emscripten"), allow(dead_code))]
pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg_attr(not(target_os = "emscripten"), allow(dead_code))]
/// The script that makes a browser download `bytes` as `name`.
pub fn download_script(name: &str, bytes: &[u8]) -> String {
    let safe: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')).collect();
    format!(
        "(function(){{var b=atob('{}');var a=new Uint8Array(b.length);for(var i=0;i<b.length;i++)a[i]=b.charCodeAt(i);\
         var u=URL.createObjectURL(new Blob([a],{{type:'image/png'}}));var l=document.createElement('a');l.href=u;l.download='{}';\
         document.body.appendChild(l);l.click();setTimeout(function(){{document.body.removeChild(l);URL.revokeObjectURL(u);}},1500);}})()",
        base64(bytes),
        safe
    )
}

#[cfg(target_os = "emscripten")]
fn browser_download(name: &str, bytes: &[u8]) -> bool {
    extern "C" {
        fn emscripten_run_script(script: *const std::ffi::c_char);
    }
    match std::ffi::CString::new(download_script(name, bytes)) {
        Ok(s) => {
            unsafe { emscripten_run_script(s.as_ptr()) };
            true
        }
        Err(_) => false,
    }
}

#[cfg(not(target_os = "emscripten"))]
fn browser_download(_name: &str, _bytes: &[u8]) -> bool {
    false
}

/// Keep a postcard. Returns what to tell the player: the path on a desktop,
/// or that the browser was asked to download it.
pub fn keep(dir: &Path, name: &str, png: &[u8]) -> Result<String> {
    if cfg!(target_os = "emscripten") {
        let downloaded = browser_download(name, png);
        // The browser's virtual disk is a fine second copy; its failure is not an error.
        let _ = std::fs::create_dir_all(dir).and_then(|_| std::fs::write(dir.join(name), png));
        if downloaded {
            return Ok(format!("downloading {name}"));
        }
        return Ok(format!("kept in the browser's files as {name} (downloads are unavailable here)"));
    }
    std::fs::create_dir_all(dir)?;
    let path = dir.join(name);
    std::fs::write(&path, png)?;
    Ok(path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_the_standard_vectors() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn png_encoding_round_trips() {
        let mut px = vec![0u8; 4 * 3 * 4];
        for (i, p) in px.chunks_mut(4).enumerate() {
            p.copy_from_slice(&[i as u8 * 10, 200, 30, 255]);
        }
        let png = encode_png(&px, 4, 3).unwrap();
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        let img = image::load_from_memory(&png).unwrap().to_rgb8();
        assert_eq!((img.width(), img.height()), (4, 3));
        assert_eq!(img.get_pixel(1, 0).0, [10, 200, 30]);
        assert!(encode_png(&px, 5, 3).is_err());
    }

    #[test]
    fn file_names_are_safe_and_carry_the_dream() {
        let n = file_name(7, "2026-12-11", "The Long Lobby: \"Floor 9\"/../x");
        assert_eq!(n, "postcard-0007-the-long-lobby-floor-9-x-2026-12-11.png");
        assert!(!n.contains('/') && !n.contains(' '));
        assert_eq!(file_name(1, "d", "???"), "postcard-0001-d.png");
    }

    #[test]
    fn the_download_script_cannot_be_broken_out_of() {
        let s = download_script("a'b\");alert(1);//.png", b"hello");
        assert!(s.contains("aGVsbG8="));
        assert!(s.contains("download='abalert1.png'"), "{s}");
        assert!(!s.contains("alert(1)"));
        assert!(!s.contains("a'b"));
    }

    #[test]
    fn postcards_are_kept_beside_the_save() {
        let dir = std::env::temp_dir().join(format!("ds2-postcards-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let shown = keep(&dir.join("Postcards"), "p.png", b"png").unwrap();
        assert!(shown.ends_with("p.png"));
        assert_eq!(std::fs::read(dir.join("Postcards/p.png")).unwrap(), b"png");
        let _ = std::fs::remove_dir_all(&dir);
        std::env::remove_var("DREAMSCAPE_POSTCARDS");
        assert_eq!(postcards_dir(Path::new("/x/y/save.ron")), PathBuf::from("/x/y/Postcards"));
    }

    #[test]
    fn the_lens_looks_from_your_eyes_within_its_limits() {
        let mut p = Photo::default();
        let eye = Vec3::new(5.0, 1.55, 5.0);
        let (pos, tgt) = p.camera(eye);
        assert_eq!(pos, eye);
        assert!(tgt.z < eye.z && (tgt.y - eye.y).abs() < 1e-4, "level, looking north");
        p.look(0.0, 9.0, 0.0001);
        assert_eq!(p.pitch, PITCH_RANGE.1);
        assert_eq!(p.fov, FOV_RANGE.0);
        assert!(p.camera(eye).1.y > eye.y, "tilted up");
        p.look(0.0, -9.0, 1e6);
        assert_eq!(p.pitch, PITCH_RANGE.0);
        assert_eq!(p.fov, FOV_RANGE.1);
        let mut q = Photo::default();
        let a = q.camera(eye).1;
        q.look(std::f32::consts::TAU, 0.0, 1.0);
        assert!((q.camera(eye).1 - a).length() < 1e-3);
    }

    #[test]
    fn filters_cycle_and_look_different() {
        let mut f = Filter::Natural;
        for _ in 0..FILTERS.len() {
            f = f.next(1);
        }
        assert_eq!(f, Filter::Natural);
        assert_eq!(Filter::Natural.next(-1), Filter::Noir);
        assert!(Filter::Natural.grade().is_neutral());
        assert_eq!(Filter::Noir.grade().saturation, 0.0);
        assert!(Filter::Film.grade().grain > Filter::Polaroid.grade().grain);
        assert!(Filter::Dreamy.grade().bloom > 0.0 && Filter::Dreamy.grade().blur > 0.0);
        assert!(Filter::Polaroid.framed() && !Filter::Film.framed());
        let names: std::collections::HashSet<_> = FILTERS.iter().map(|f| f.name()).collect();
        assert_eq!(names.len(), FILTERS.len());
    }
}
