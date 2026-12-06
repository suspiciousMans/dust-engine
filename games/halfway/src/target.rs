//! A tiny offscreen render target: the 3D view is drawn here at canvas size,
//! then read back and snapped onto the palette.

use anyhow::Result;
use dust_engine::glow::{self, HasContext};

pub struct LowRes {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    depth: glow::Renderbuffer,
    pub w: i32,
    pub h: i32,
    buf: Vec<u8>,
}

impl LowRes {
    pub fn new(gl: &glow::Context, w: i32, h: i32) -> Result<Self> {
        unsafe {
            let tex = gl.create_texture().map_err(anyhow::Error::msg)?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, None);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
            let depth = gl.create_renderbuffer().map_err(anyhow::Error::msg)?;
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
            gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, w, h);
            let fbo = gl.create_framebuffer().map_err(anyhow::Error::msg)?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
            gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(depth));
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            Ok(Self { fbo, tex, depth, w, h, buf: vec![0; (w * h * 4) as usize] })
        }
    }

    pub fn bind(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.viewport(0, 0, self.w, self.h);
        }
    }

    /// Reads the frame back (rows bottom-up) and unbinds.
    pub fn read(&mut self, gl: &glow::Context) -> &[u8] {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            gl.read_pixels(0, 0, self.w, self.h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut self.buf));
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        &self.buf
    }

    pub fn texture(&self) -> glow::Texture {
        self.tex
    }
    pub fn renderbuffer(&self) -> glow::Renderbuffer {
        self.depth
    }
}
