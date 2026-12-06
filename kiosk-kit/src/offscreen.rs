//! Offscreen rendering through EGL "surfaceless" (Mesa), for screenshots and
//! tests without a display. Works on the Pi too.

use std::ffi::c_void;
use std::sync::Arc;

use anyhow::anyhow;
use glow::HasContext as _;
use khronos_egl as egl;

use crate::gfx::Gfx;

/// An offscreen GL context with a bound framebuffer of the given size.
pub struct Offscreen {
    pub gfx: Gfx,
    pub size: [u32; 2],
    // keep the EGL library loaded for the lifetime of the context
    _egl: egl::DynamicInstance<egl::EGL1_5>,
}

impl Offscreen {
    pub fn new(size: [u32; 2]) -> anyhow::Result<Self> {
        let egl = unsafe { egl::DynamicInstance::<egl::EGL1_5>::load_required() }.map_err(|e| anyhow!("loading libEGL: {e}"))?;
        const PLATFORM_SURFACELESS_MESA: egl::Enum = 0x31DD;
        let display = unsafe { egl.get_platform_display(PLATFORM_SURFACELESS_MESA, std::ptr::null_mut(), &[egl::ATTRIB_NONE]) }?;
        egl.initialize(display)?;
        egl.bind_api(egl::OPENGL_ES_API)?;
        let config = egl
            .choose_first_config(display, &[egl::SURFACE_TYPE, egl::PBUFFER_BIT, egl::RENDERABLE_TYPE, egl::OPENGL_ES2_BIT, egl::NONE])?
            .ok_or_else(|| anyhow!("no EGL config"))?;
        let context = egl.create_context(display, config, None, &[egl::CONTEXT_CLIENT_VERSION, 2, egl::NONE])?;
        egl.make_current(display, None, None, Some(context))?;
        let gl = unsafe {
            glow::Context::from_loader_function(|name| egl.get_proc_address(name).map(|f| f as *const c_void).unwrap_or(std::ptr::null()))
        };
        let gl = Arc::new(gl);
        let [w, h] = size;
        unsafe {
            let tex = gl.create_texture().map_err(|e| anyhow!(e))?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, w as i32, h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
            let fbo = gl.create_framebuffer().map_err(|e| anyhow!(e))?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
            gl.bind_texture(glow::TEXTURE_2D, None);
        }
        Ok(Self { gfx: Gfx::new(gl)?, size, _egl: egl })
    }

    /// RGBA8 pixels, rows top-down, opaque.
    pub fn read(&self) -> Vec<u8> {
        let [w, h] = self.size;
        let mut px = vec![0u8; (w * h * 4) as usize];
        unsafe {
            self.gfx.gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
        }
        let row = (w * 4) as usize;
        let mut img = Vec::with_capacity(px.len());
        for y in (0..h as usize).rev() {
            img.extend_from_slice(&px[y * row..(y + 1) * row]);
        }
        img.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        img
    }
}
