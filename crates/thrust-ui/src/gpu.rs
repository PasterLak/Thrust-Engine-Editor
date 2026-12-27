#![allow(unsafe_code)]
use crate::bake::{Baked, Bakery, Batch};
use crate::draw::{CELL, CELLS, Draw, Quad, SHEET};
use crate::glyphs::SIDE;
use crate::theme::Color;
use glow::HasContext;

use thrust_core::{Error, Result};
use thrust_platform::GlContext;

const MOST: usize = 32_768;
const VERTEX: &str = include_str!("quad.vert.glsl");
const FRAGMENT: &str = include_str!("quad.frag.glsl");

pub struct Gpu {
    gl: glow::Context,
    context: GlContext,
    program: glow::Program,
    array: glow::VertexArray,
    buffer: glow::Buffer,
    letters: glow::Texture,
    picture: glow::Texture,
    sheet: glow::Texture,
    picture_size: [u32; 2],
    hidden: Option<(glow::Framebuffer, glow::Texture, [u32; 2])>,
    screen: Option<glow::UniformLocation>,
    bakery: Option<Bakery>,
}

fn failed(text: String) -> Error {
    Error::new("ui.gl", text)
}

fn compile(gl: &glow::Context) -> Result<glow::Program> {
    unsafe {
        let program = gl.create_program().map_err(failed)?;
        for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
            let shader = gl.create_shader(kind).map_err(failed)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(failed(gl.get_shader_info_log(shader)));
            }
            gl.attach_shader(program, shader);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(failed(gl.get_program_info_log(program)));
        }
        Ok(program)
    }
}

fn texture(
    gl: &glow::Context,
    inner: u32,
    layout: u32,
    side: [usize; 2],
    filter: u32,
) -> Result<glow::Texture> {
    unsafe {
        let texture = gl.create_texture().map_err(failed)?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            inner as i32,
            side[0] as i32,
            side[1] as i32,
            0,
            layout,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        for (name, value) in [
            (glow::TEXTURE_MIN_FILTER, filter),
            (glow::TEXTURE_MAG_FILTER, filter),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
        }
        Ok(texture)
    }
}

impl Gpu {
    pub fn new(context: GlContext) -> Result<Self> {
        context.make_current()?;
        let gl = unsafe { glow::Context::from_loader_function_cstr(|name| context.function(name)) };
        let program = compile(&gl)?;
        let letters = texture(&gl, glow::R8, glow::RED, [SIDE, SIDE], glow::NEAREST)?;
        let picture = texture(&gl, glow::RGBA8, glow::RGBA, [1, 1], glow::LINEAR)?;
        let sheet = texture(&gl, glow::RGBA8, glow::RGBA, [SHEET as usize; 2], glow::LINEAR)?;
        unsafe {
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.use_program(Some(program));
            for (unit, name) in ["letters", "picture", "sheet", "baked"].iter().enumerate() {
                let place = gl.get_uniform_location(program, name);
                gl.uniform_1_i32(place.as_ref(), unit as i32);
            }
            let screen = gl.get_uniform_location(program, "screen");
            let array = gl.create_vertex_array().map_err(failed)?;
            let buffer = gl.create_buffer().map_err(failed)?;
            gl.bind_vertex_array(Some(array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            let stride = size_of::<Quad>() as i32;
            for slot in 0..4 {
                gl.enable_vertex_attrib_array(slot);
                gl.vertex_attrib_pointer_f32(slot, 4, glow::FLOAT, false, stride, slot as i32 * 16);
                gl.vertex_attrib_divisor(slot, 1);
            }
            gl.enable_vertex_attrib_array(4);
            gl.vertex_attrib_pointer_f32(4, 4, glow::UNSIGNED_BYTE, true, stride, 64);
            gl.vertex_attrib_divisor(4, 1);
            Ok(Self {
                gl,
                context,
                program,
                array,
                buffer,
                letters,
                picture,
                sheet,
                picture_size: [1, 1],
                hidden: None,
                screen,
                bakery: None,
            })
        }
    }

    pub fn show_picture(&mut self, size: [u32; 2], rgba: &[u8]) {
        if rgba.len() != size[0] as usize * size[1] as usize * 4 {
            return;
        }
        let gl = &self.gl;
        let (width, height) = (size[0] as i32, size[1] as i32);
        let pixels = glow::PixelUnpackData::Slice(Some(rgba));
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.picture));
            let kind = glow::UNSIGNED_BYTE;
            if size == self.picture_size {
                gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, width, height, glow::RGBA, kind, pixels);
            } else {
                let inner = glow::RGBA8 as i32;
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    inner,
                    width,
                    height,
                    0,
                    glow::RGBA,
                    kind,
                    pixels,
                );
                self.picture_size = size;
            }
        }
    }

    pub fn settle(&self) {
        unsafe { self.gl.finish() };
    }

    pub fn put_thumb(&mut self, cell: u32, rgba: &[u8]) {
        if cell >= CELLS || rgba.len() != (CELL * CELL * 4) as usize {
            return;
        }
        let row = SHEET / CELL;
        let (x, y) = ((cell % row * CELL) as i32, (cell / row * CELL) as i32);
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.sheet));
            self.gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                x,
                y,
                CELL as i32,
                CELL as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(rgba)),
            );
        }
    }

    fn aim(&mut self, size: [u32; 2]) -> Result<()> {
        if self.context.has_window() {
            unsafe { self.gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
            return Ok(());
        }
        if self.hidden.is_none_or(|(.., old)| old != size) {
            let side = size.map(|side| side as usize);
            let color = texture(&self.gl, glow::RGBA8, glow::RGBA, side, glow::NEAREST)?;
            unsafe {
                let frame = self.gl.create_framebuffer().map_err(failed)?;
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
                self.gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(color),
                    0,
                );
                if let Some((frame, color, _)) = self.hidden.replace((frame, color, size)) {
                    self.gl.delete_framebuffer(frame);
                    self.gl.delete_texture(color);
                }
            }
        }
        unsafe {
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, self.hidden.map(|(frame, ..)| frame));
        }
        Ok(())
    }

    pub fn paint(&mut self, draw: &mut Draw, size: [u32; 2], ground: Color) -> Result<()> {
        self.aim(size)?;
        let gl = &self.gl;
        let quads = &draw.quads[..draw.quads.len().min(MOST)];
        unsafe {
            gl.viewport(0, 0, size[0] as i32, size[1] as i32);
            let [red, green, blue, _] = ground.map(|value| f32::from(value) / 255.0);
            gl.clear_color(red, green, blue, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.letters));
            if let Some([low, high]) = draw.glyphs.changed.take() {
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    low as i32,
                    SIDE as i32,
                    (high - low) as i32,
                    glow::RED,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&draw.glyphs.pixels[low * SIDE..high * SIDE])),
                );
            }
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.picture));
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.sheet));
            if let Some(bakery) = &self.bakery {
                gl.active_texture(glow::TEXTURE3);
                gl.bind_texture(glow::TEXTURE_2D, Some(bakery.texture));
            }
            gl.active_texture(glow::TEXTURE0);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.program));
            gl.uniform_2_f32(self.screen.as_ref(), size[0] as f32, size[1] as f32);
            gl.bind_vertex_array(Some(self.array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(quads), glow::STREAM_DRAW);
            gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, quads.len() as i32);
            match gl.get_error() {
                glow::NO_ERROR => Ok(()),
                code => Err(failed(format!("OpenGL error {code:#x}"))),
            }
        }
    }

    pub fn bake(&mut self, batch: &Batch) -> Baked {
        if self.bakery.is_none() {
            match Bakery::new(&self.gl) {
                Ok(bakery) => self.bakery = Some(bakery),
                Err(error) => return Baked::Broken(error),
            }
        }
        let bakery = self.bakery.as_mut();
        bakery.map_or(Baked::Nothing, |bakery| bakery.bake(&self.gl, batch))
    }

    pub fn stop_baking(&mut self) {
        if let Some(bakery) = self.bakery.take() {
            bakery.free(&self.gl);
        }
    }

    pub fn present(&mut self, size: [u32; 2]) -> Result<()> {
        self.context.present(size)
    }

    pub fn color_at(&self, [x, y]: [i32; 2]) -> [f32; 3] {
        let mut pixel = [0; 4];
        let out = glow::PixelPackData::Slice(Some(&mut pixel));
        unsafe {
            self.gl
                .read_pixels(x, y, 1, 1, glow::RGBA, glow::UNSIGNED_BYTE, out);
        }
        [pixel[0], pixel[1], pixel[2]].map(|side| f32::from(side) / 255.0)
    }

    pub fn read(&self, size: [u32; 2]) -> Vec<u8> {
        let row = size[0] as usize * 4;
        let mut pixels = vec![0; row * size[1] as usize];
        let out = glow::PixelPackData::Slice(Some(&mut pixels));
        let (width, height) = (size[0] as i32, size[1] as i32);
        unsafe {
            self.gl
                .read_pixels(0, 0, width, height, glow::RGBA, glow::UNSIGNED_BYTE, out);
        }
        pixels.chunks_exact(row).rev().flatten().copied().collect()
    }
}
