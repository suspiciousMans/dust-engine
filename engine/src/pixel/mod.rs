//! Pixel-art 2D for low-resolution games: a CPU [`PixelCanvas`] (lines, rects,
//! circles, sprites, a built-in 6x8 bitmap font) plus a [`CrtPass`] that shows
//! it with scanlines, curvature, bloom and phosphor persistence.
//!
//! ```ignore
//! let mut canvas = PixelCanvas::new(320, 200);
//! let mut crt = CrtPass::new(ctx.gl(), 320, 200)?;
//! // each frame:
//! canvas.clear(rgb(0, 0, 0));
//! canvas.text(8, 8, "HELLO", hex(0x39FF6E));
//! crt.update(ctx.gl(), &canvas, dt, params.persistence);
//! crt.present(ctx.gl(), win_w, win_h, &params);
//! ```

pub mod audit;
mod canvas;
mod crt;
pub mod font;

pub use canvas::{hex, rgb, BlendMode, Color, PixelCanvas, Sprite, TextBox};
pub use crt::{save_screenshot, CrtParams, CrtPass, CRT_FRAG};
