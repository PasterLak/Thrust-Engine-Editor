#![allow(unsafe_code)]
use super::letters::SIDE;
use super::umbra::ANGLES;
use glow::HasContext;
use thrust_core::bytemuck::{self, Pod, Zeroable};
use thrust_core::{Error, Result};
use thrust_platform::{GlContext, GlFlavor};

const VERTEX: &str = include_str!("quad.vert.glsl");
const FRAGMENT: &str = include_str!("quad.frag.glsl");
const SHEET_LEVELS: i32 = 4;
pub const LAMPS: usize = 32;

pub struct Mood {
    pub light: f32,
    pub places: Vec<[f32; 4]>,
    pub colors: Vec<[f32; 4]>,
    pub shade: Vec<f32>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
#[bytemuck(crate = "thrust_core::bytemuck")]
pub struct Quad {
    pub axes: [f32; 4],
    pub place: [f32; 4],
    pub source: [f32; 4],
    pub color: [f32; 4],
}

#[cfg(feature = "live")]
const PATIENCE: i32 = 1_000_000_000;

pub struct Texture(glow::Texture);

struct Target {
    frame: glow::Framebuffer,
    color: glow::Texture,
    size: [u32; 2],
}

pub struct Gpu {
    gl: glow::Context,
    context: GlContext,
    program: glow::Program,
    array: glow::VertexArray,
    buffer: glow::Buffer,
    letters: glow::Texture,
    shade: glow::Texture,
    view: Option<glow::UniformLocation>,
    mood: [Option<glow::UniformLocation>; 3],
    target: Option<Target>,
    #[cfg(feature = "live")]
    parcels: std::collections::VecDeque<Parcel>,
    #[cfg(feature = "live")]
    spare: Vec<glow::Buffer>,
    #[cfg(feature = "live")]
    pub page: Vec<u8>,
    #[cfg(feature = "live")]
    carried: bool,
}

#[cfg(feature = "live")]
struct Parcel {
    buffer: glow::Buffer,
    fence: glow::Fence,
    size: [u32; 2],
}

fn failed(text: String) -> Error {
    Error::new("flat.gl", text)
}

fn compile(gl: &glow::Context, embedded: bool) -> Result<glow::Program> {
    let head = if embedded {
        "#version 300 es\nprecision highp float;\nprecision highp int;\n"
    } else {
        "#version 330 core\n"
    };
    unsafe {
        let program = gl.create_program().map_err(failed)?;
        for (kind, source) in [(glow::VERTEX_SHADER, VERTEX), (glow::FRAGMENT_SHADER, FRAGMENT)] {
            let shader = gl.create_shader(kind).map_err(failed)?;
            gl.shader_source(shader, &format!("{head}{source}"));
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(failed(gl.get_shader_info_log(shader)));
            }
            gl.attach_shader(program, shader);
            gl.delete_shader(shader);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(failed(gl.get_program_info_log(program)));
        }
        Ok(program)
    }
}

impl Gpu {
    pub fn new(context: GlContext) -> Result<Self> {
        context.make_current()?;
        let gl = unsafe { glow::Context::from_loader_function_cstr(|name| context.function(name)) };
        let program = compile(&gl, context.flavor() != GlFlavor::Desktop)?;
        unsafe {
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            gl.use_program(Some(program));
            for (unit, name) in ["picture", "letters", "shade"].into_iter().enumerate() {
                let place = gl.get_uniform_location(program, name);
                gl.uniform_1_i32(place.as_ref(), unit as i32);
            }
            let view = gl.get_uniform_location(program, "view");
            let mood =
                ["light", "lamp_places", "lamp_colors"].map(|name| gl.get_uniform_location(program, name));
            let layout = gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING);
            let array = gl.create_vertex_array().map_err(failed)?;
            let buffer = gl.create_buffer().map_err(failed)?;
            gl.bind_vertex_array(Some(array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            for slot in 0..4 {
                gl.enable_vertex_attrib_array(slot);
                gl.vertex_attrib_pointer_f32(
                    slot,
                    4,
                    glow::FLOAT,
                    false,
                    size_of::<Quad>() as i32,
                    slot as i32 * 16,
                );
                gl.vertex_attrib_divisor(slot, 1);
            }
            let letters = gl.create_texture().map_err(failed)?;
            gl.bind_texture(glow::TEXTURE_2D, Some(letters));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::R8 as i32,
                SIDE as i32,
                SIDE as i32,
                0,
                glow::RED,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&vec![0; SIDE * SIDE])),
            );
            filter(&gl, false, false);
            let shade = gl.create_texture().map_err(failed)?;
            gl.bind_texture(glow::TEXTURE_2D, Some(shade));
            gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::R32F, ANGLES as i32, LAMPS as i32);
            filter(&gl, true, false);
            gl.bind_vertex_array(layout);
            Ok(Self {
                gl,
                context,
                program,
                array,
                buffer,
                letters,
                shade,
                view,
                mood,
                target: None,
                #[cfg(feature = "live")]
                parcels: std::collections::VecDeque::new(),
                #[cfg(feature = "live")]
                spare: Vec::new(),
                #[cfg(feature = "live")]
                page: Vec::new(),
                #[cfg(feature = "live")]
                carried: false,
            })
        }
    }

    pub fn sheet(&self, side: u32, crisp: bool) -> Result<Texture> {
        self.context.make_current()?;
        let gl = &self.gl;
        let side = side as i32;
        unsafe {
            let texture = gl.create_texture().map_err(failed)?;
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_storage_2d(glow::TEXTURE_2D, SHEET_LEVELS, glow::RGBA8, side, side);
            filter(gl, crisp, true);
            Ok(Texture(texture))
        }
    }

    pub fn fill(&self, texture: &Texture, [x, y]: [u32; 2], size: [u32; 2], rgba: &[u8]) -> Result<()> {
        self.context.make_current()?;
        unsafe {
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture.0));
            self.gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                x as i32,
                y as i32,
                size[0] as i32,
                size[1] as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(rgba)),
            );
        }
        Ok(())
    }

    pub fn shrink(&self, texture: &Texture) {
        if self.context.make_current().is_ok() {
            unsafe {
                self.gl.active_texture(glow::TEXTURE0);
                self.gl.bind_texture(glow::TEXTURE_2D, Some(texture.0));
                self.gl.generate_mipmap(glow::TEXTURE_2D);
            }
        }
    }

    pub fn picture(&self, size: [u32; 2], rgba: &[u8], crisp: bool, shrinks: bool) -> Result<Texture> {
        self.context.make_current()?;
        let gl = &self.gl;
        unsafe {
            let texture = gl.create_texture().map_err(failed)?;
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                size[0] as i32,
                size[1] as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(rgba)),
            );
            if shrinks {
                gl.generate_mipmap(glow::TEXTURE_2D);
            }
            filter(gl, crisp, shrinks);
            Ok(Texture(texture))
        }
    }

    pub fn forget(&self, texture: &Texture) {
        if self.context.make_current().is_ok() {
            unsafe { self.gl.delete_texture(texture.0) };
        }
    }

    pub fn put_letters(&self, [x, y, wide, high]: [usize; 4], coverage: &[u8]) -> Result<()> {
        self.context.make_current()?;
        unsafe {
            self.gl.active_texture(glow::TEXTURE1);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.letters));
            self.gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                x as i32,
                y as i32,
                wide as i32,
                high as i32,
                glow::RED,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(coverage)),
            );
        }
        Ok(())
    }

    fn aim(&mut self, size: [u32; 2]) -> Result<()> {
        let gl = &self.gl;
        if self.context.has_window() {
            unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, None) };
            return Ok(());
        }
        if self.target.as_ref().is_none_or(|target| target.size != size) {
            unsafe {
                if let Some(old) = self.target.take() {
                    gl.delete_framebuffer(old.frame);
                    gl.delete_texture(old.color);
                }
                let color = gl.create_texture().map_err(failed)?;
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(color));
                gl.tex_storage_2d(glow::TEXTURE_2D, 1, glow::RGBA8, size[0] as i32, size[1] as i32);
                let frame = gl.create_framebuffer().map_err(failed)?;
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
                gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(color),
                    0,
                );
                self.target = Some(Target { frame, color, size });
            }
        }
        let frame = self.target.as_ref().map(|target| target.frame);
        unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, frame) };
        Ok(())
    }

    pub fn draw(
        &mut self,
        size: [u32; 2],
        back: Option<[f32; 3]>,
        view: [f32; 4],
        mood: &Mood,
        quads: &[Quad],
        runs: &[(Option<&Texture>, usize)],
    ) -> Result<()> {
        self.context.make_current()?;
        self.aim(size)?;
        #[cfg(feature = "live")]
        let carried = std::mem::take(&mut self.carried);
        #[cfg(not(feature = "live"))]
        let carried = false;
        let gl = &self.gl;
        unsafe {
            let layout = gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING);
            let culled = gl.is_enabled(glow::CULL_FACE);
            gl.color_mask(true, true, true, true);
            gl.viewport(0, 0, size[0] as i32, size[1] as i32);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::SCISSOR_TEST);
            let [red, green, blue] = back.unwrap_or_default();
            if back.is_some() || !carried && !self.context.has_window() {
                gl.clear_color(red, green, blue, f32::from(u8::from(back.is_some())));
                gl.clear(glow::COLOR_BUFFER_BIT);
            }
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.program));
            gl.uniform_4_f32_slice(self.view.as_ref(), &view);
            gl.uniform_2_f32(self.mood[0].as_ref(), mood.light, mood.places.len() as f32);
            if !mood.places.is_empty() {
                gl.uniform_4_f32_slice(self.mood[1].as_ref(), mood.places.as_flattened());
                gl.uniform_4_f32_slice(self.mood[2].as_ref(), mood.colors.as_flattened());
            }
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.shade));
            if !mood.shade.is_empty() {
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    ANGLES as i32,
                    (mood.shade.len() / ANGLES) as i32,
                    glow::RED,
                    glow::FLOAT,
                    glow::PixelUnpackData::Slice(Some(bytemuck::cast_slice(&mood.shade))),
                );
            }
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.letters));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_vertex_array(Some(self.array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(quads), glow::STREAM_DRAW);
            let mut first = 0;
            for (texture, end) in runs {
                gl.bind_texture(glow::TEXTURE_2D, texture.map(|texture| texture.0));
                for slot in 0..4 {
                    gl.vertex_attrib_pointer_f32(
                        slot,
                        4,
                        glow::FLOAT,
                        false,
                        size_of::<Quad>() as i32,
                        (first * size_of::<Quad>()) as i32 + slot as i32 * 16,
                    );
                }
                gl.draw_arrays_instanced(glow::TRIANGLE_STRIP, 0, 4, (end - first) as i32);
                first = *end;
            }
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(layout);
            if culled {
                gl.enable(glow::CULL_FACE);
            }
            match gl.get_error() {
                glow::NO_ERROR => Ok(()),
                error => Err(failed(format!("OpenGL error {error:#x}"))),
            }
        }
    }

    #[cfg(any(feature = "live", all(test, feature = "rays")))]
    pub fn read(&self, [wide, high]: [u32; 2]) -> Result<Vec<u8>> {
        self.context.make_current()?;
        let row = wide as usize * 4;
        let mut pixels = vec![0; row * high as usize];
        let frame = self.target.as_ref().map(|target| target.frame);
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, frame);
            self.gl.read_pixels(
                0,
                0,
                wide as i32,
                high as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
        }
        Ok(upright(&pixels, row, Vec::new()))
    }

    pub fn present(&mut self, size: [u32; 2]) -> Result<()> {
        self.context.make_current()?;
        self.context.present(size)
    }
}

#[cfg(any(feature = "live", all(test, feature = "rays")))]
fn upright(pixels: &[u8], row: usize, mut picture: Vec<u8>) -> Vec<u8> {
    picture.clear();
    picture.reserve_exact(pixels.len());
    for line in pixels.chunks_exact(row).rev() {
        picture.extend_from_slice(line);
    }
    picture
}

#[cfg(feature = "live")]
impl Gpu {
    pub fn source(&self) -> Option<glow::Framebuffer> {
        unsafe { self.gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING) }
    }

    pub fn carry(&mut self, from: glow::Framebuffer, size: [u32; 2]) -> Result<()> {
        self.context.make_current()?;
        self.aim(size)?;
        let [wide, high] = size.map(|side| side as i32);
        let gl = &self.gl;
        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(from));
            let (mask, filter) = (glow::COLOR_BUFFER_BIT, glow::NEAREST);
            gl.blit_framebuffer(0, 0, wide, high, 0, 0, wide, high, mask, filter);
            gl.color_mask(false, false, false, true);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.color_mask(true, true, true, true);
        }
        self.carried = true;
        Ok(())
    }

    pub fn post(&mut self, size: [u32; 2]) -> Result<()> {
        self.context.make_current()?;
        self.carried = false;
        let buffer = match self.spare.pop() {
            Some(buffer) => buffer,
            None => unsafe { self.gl.create_buffer() }.map_err(failed)?,
        };
        let frame = self.target.as_ref().map(|target| target.frame);
        let [wide, high] = size.map(|side| side as i32);
        let gl = &self.gl;
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, frame);
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(buffer));
            gl.buffer_data_size(glow::PIXEL_PACK_BUFFER, wide * high * 4, glow::STREAM_READ);
            let start = glow::PixelPackData::BufferOffset(0);
            gl.read_pixels(0, 0, wide, high, glow::RGBA, glow::UNSIGNED_BYTE, start);
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
            let fence = gl
                .fence_sync(glow::SYNC_GPU_COMMANDS_COMPLETE, 0)
                .map_err(failed)?;
            gl.flush();
            self.parcels.push_back(Parcel { buffer, fence, size });
        }
        Ok(())
    }

    pub fn arrived(&mut self, waits: bool) -> Result<Option<([u32; 2], Vec<u8>)>> {
        let Some(parcel) = self.parcels.front() else {
            return Ok(None);
        };
        self.context.make_current()?;
        let gl = &self.gl;
        let (size, buffer) = (parcel.size, parcel.buffer);
        let bytes = size[0] as usize * size[1] as usize * 4;
        let patience = if waits { PATIENCE } else { 0 };
        let page = &mut self.page;
        let picture = unsafe {
            let told = gl.client_wait_sync(parcel.fence, glow::SYNC_FLUSH_COMMANDS_BIT, patience);
            if told == glow::TIMEOUT_EXPIRED && !waits {
                return Ok(None);
            }
            gl.delete_sync(parcel.fence);
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, Some(buffer));
            let start = gl.map_buffer_range(glow::PIXEL_PACK_BUFFER, 0, bytes as i32, glow::MAP_READ_BIT);
            let picture = (!start.is_null()).then(|| {
                let pixels = std::slice::from_raw_parts(start, bytes);
                let picture = upright(pixels, size[0] as usize * 4, std::mem::take(page));
                gl.unmap_buffer(glow::PIXEL_PACK_BUFFER);
                picture
            });
            gl.bind_buffer(glow::PIXEL_PACK_BUFFER, None);
            picture
        };
        self.parcels.pop_front();
        self.spare.push(buffer);
        let picture = picture.ok_or_else(|| failed("a picture could not be read".into()))?;
        Ok(Some((size, picture)))
    }
}

fn filter(gl: &glow::Context, crisp: bool, mipmaps: bool) {
    let small = match (crisp, mipmaps) {
        (true, false) => glow::NEAREST,
        (false, false) => glow::LINEAR,
        (true, true) => glow::NEAREST_MIPMAP_LINEAR,
        (false, true) => glow::LINEAR_MIPMAP_LINEAR,
    };
    let large = if crisp { glow::NEAREST } else { glow::LINEAR };
    for (name, value) in [
        (glow::TEXTURE_MIN_FILTER, small),
        (glow::TEXTURE_MAG_FILTER, large),
        (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
        (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
    ] {
        unsafe { gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32) };
    }
}
