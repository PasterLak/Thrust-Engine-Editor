#![allow(unsafe_code)]
use glow::HasContext;

pub const WIDE: u32 = 1600;
pub const HIGH: u32 = 1232;
const VERTEX: &str = include_str!("bake.vert.glsl");
const FRAGMENT: &str = include_str!("bake.frag.glsl");
const PATIENCE: u32 = 600;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tile {
    pub place: [u32; 4],
    pub chosen: i32,
    pub shape: i32,
    pub camera: [f32; 3],
}

#[derive(Default)]
pub struct Batch {
    pub source: Option<String>,
    pub knobs: Vec<[f32; 4]>,
    pub tiles: Vec<Tile>,
    pub time: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Baked {
    Nothing,
    Waiting,
    Fresh,
    Broken(String),
}

struct Oven {
    program: glow::Program,
    places: [Option<glow::UniformLocation>; 5],
}

pub(crate) struct Bakery {
    pub texture: glow::Texture,
    frame: glow::Framebuffer,
    array: glow::VertexArray,
    oven: Option<Oven>,
    next: Option<(glow::Program, [glow::Shader; 2], u32)>,
    patient: bool,
}

fn part(gl: &glow::Context, kind: u32, source: &str) -> Result<glow::Shader, String> {
    unsafe {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        Ok(shader)
    }
}

impl Bakery {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                WIDE as i32,
                HIGH as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            let before = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            let frame = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(frame));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(texture),
                0,
            );
            gl.clear_color(0.07, 0.075, 0.085, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.bind_framebuffer(glow::FRAMEBUFFER, before);
            Ok(Self {
                texture,
                frame,
                array: gl.create_vertex_array()?,
                oven: None,
                next: None,
                patient: gl
                    .supported_extensions()
                    .contains("GL_KHR_parallel_shader_compile"),
            })
        }
    }

    pub fn free(self, gl: &glow::Context) {
        unsafe {
            if let Some(oven) = self.oven {
                gl.delete_program(oven.program);
            }
            if let Some((program, parts, _)) = self.next {
                gl.delete_program(program);
                for part in parts {
                    gl.delete_shader(part);
                }
            }
            gl.delete_framebuffer(self.frame);
            gl.delete_vertex_array(self.array);
            gl.delete_texture(self.texture);
        }
    }

    fn start(&mut self, gl: &glow::Context, source: &str) -> Result<(), String> {
        let whole = FRAGMENT.replacen("//SOURCE", source, 1);
        unsafe {
            let program = gl.create_program()?;
            let parts = [
                part(gl, glow::VERTEX_SHADER, VERTEX)?,
                part(gl, glow::FRAGMENT_SHADER, &whole)?,
            ];
            for part in parts {
                gl.attach_shader(program, part);
            }
            gl.link_program(program);
            if let Some((old, parts, _)) = self.next.replace((program, parts, 0)) {
                gl.delete_program(old);
                for part in parts {
                    gl.delete_shader(part);
                }
            }
        }
        Ok(())
    }

    fn settle(&mut self, gl: &glow::Context) -> Result<bool, String> {
        let Some((program, parts, tries)) = self.next.as_mut() else {
            return Ok(self.oven.is_some());
        };
        unsafe {
            *tries += 1;
            if self.patient
                && *tries < PATIENCE
                && gl.get_program_parameter_i32(*program, glow::COMPLETION_STATUS) == 0
            {
                return Ok(false);
            }
            let (program, parts) = (*program, *parts);
            self.next = None;
            let good = gl.get_program_link_status(program);
            let mut log = String::new();
            if !good {
                for part in parts {
                    if !gl.get_shader_compile_status(part) {
                        log.push_str(&gl.get_shader_info_log(part));
                    }
                }
                if log.is_empty() {
                    log = gl.get_program_info_log(program);
                }
            }
            for part in parts {
                gl.delete_shader(part);
            }
            if !good {
                gl.delete_program(program);
                return Err(log);
            }
            let places = ["knobs", "chosen", "shape", "camera", "time"]
                .map(|name| gl.get_uniform_location(program, name));
            if let Some(old) = self.oven.replace(Oven { program, places }) {
                gl.delete_program(old.program);
            }
        }
        Ok(true)
    }

    pub fn bake(&mut self, gl: &glow::Context, batch: &Batch) -> Baked {
        if let Some(source) = &batch.source
            && let Err(error) = self.start(gl, source)
        {
            return Baked::Broken(error);
        }
        match self.settle(gl) {
            Ok(true) => {}
            Ok(false) => {
                return if self.next.is_some() {
                    Baked::Waiting
                } else {
                    Baked::Nothing
                };
            }
            Err(error) => return Baked::Broken(error),
        }
        let Some(oven) = &self.oven else {
            return Baked::Nothing;
        };
        unsafe {
            let before = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.frame));
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::SCISSOR_TEST);
            gl.use_program(Some(oven.program));
            gl.bind_vertex_array(Some(self.array));
            let [knobs, chosen, shape, camera, time] = &oven.places;
            if !batch.knobs.is_empty() {
                gl.uniform_4_f32_slice(knobs.as_ref(), bytemuck::cast_slice(&batch.knobs));
            }
            gl.uniform_1_f32(time.as_ref(), batch.time);
            for tile in &batch.tiles {
                let [x, y, w, h] = tile.place.map(|side| side as i32);
                gl.viewport(x, y, w, h);
                gl.scissor(x, y, w, h);
                gl.uniform_1_i32(chosen.as_ref(), tile.chosen);
                gl.uniform_1_i32(shape.as_ref(), tile.shape);
                let [side, up, away] = tile.camera;
                gl.uniform_4_f32(camera.as_ref(), side, up, away, w as f32 / h.max(1) as f32);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            }
            gl.disable(glow::SCISSOR_TEST);
            gl.bind_framebuffer(glow::FRAMEBUFFER, before);
        }
        Baked::Fresh
    }
}
