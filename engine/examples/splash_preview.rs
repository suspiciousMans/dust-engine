//! Renders the Dust splash to PNG frames: `cargo run -p dust_engine --example splash_preview -- out_dir`
use dust_engine::pixel::PixelCanvas;
use dust_engine::splash::Splash;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "splash_frames".into());
    std::fs::create_dir_all(&dir).unwrap();
    let (w, h, k) = (320u32, 180u32, 4u32);
    let mut c = PixelCanvas::new(w, h);
    let mut s = Splash::new();
    let fps = 30.0;
    let n = (Splash::DURATION * fps) as u32 + 1;
    for i in 0..n {
        s.seek(i as f32 / fps);
        s.draw(&mut c);
        let src = c.pixels();
        let mut img = image::RgbaImage::new(w * k, h * k);
        for y in 0..h * k {
            for x in 0..w * k {
                let j = (((y / k) * w + x / k) * 4) as usize;
                img.put_pixel(x, y, image::Rgba([src[j], src[j + 1], src[j + 2], 255]));
            }
        }
        img.save(format!("{dir}/f{i:03}.png")).unwrap();
    }
}
