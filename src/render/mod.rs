//! Native OpenGL 3.3 renderer. The callback owns all GL resources on eframe's
//! render thread. A frame uses one arena draw and two indexed draws per rider
//! per scene pass, regardless of the number of components on a bike.
mod arena;
mod cyclist;
mod mesh;

use crate::race::*;
use eframe::{
    egui, egui_glow,
    glow::{self as gl, HasContext},
};
use glam::{Mat4, Vec3, vec3};
use mesh::{Mesh, Vertex};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Copy, Default)]
pub struct View {
    pub benchmark: Option<u32>,
    pub riders: [[f32; 4]; 4],
    pub colors: [[f32; 3]; 4],
    pub phase: [f32; 4],
    pub spin: [f32; 4],
    pub travel: f32,
    pub clock: f32,
    pub finish: f32,
    pub lobby: bool,
    pub stacked: bool,
    pub level: usize,
}
impl View {
    pub fn from_race(
        cfg: &Config,
        race: Option<&Race>,
        motion: [f32; 4],
        clock: f32,
        level: usize,
    ) -> Self {
        let mut v = Self {
            clock,
            level,
            lobby: race.is_none(),
            finish: -250.,
            ..Self::default()
        };
        let count = cfg.lanes().count();
        let lead = cfg.lanes().map(|i| motion[i]).fold(0., f32::max);
        v.travel = lead;
        if cfg.mode == Mode::Distance {
            v.finish = lead - cfg.distance as f32;
        }
        let spread = cfg.lanes().map(|i| lead - motion[i]).fold(0., f32::max);
        let width = (1.34 * count as f32).max(3.);
        for (index, i) in cfg.lanes().enumerate() {
            let rider = race.map(|r| r.riders[i]).unwrap_or_default();
            let x = (0.5 * (count as f32 - 1.) - index as f32) * 1.34;
            let x = if v.lobby { x } else { -x };
            // Keep every lane visible as gaps grow. HUD numbers always use actual metres.
            let z = if v.lobby {
                0.14 * index as f32
            } else {
                (lead - motion[i] - 0.5 * spread) * width / (width + spread)
            };
            v.riders[i] = [x, z, (rider.speed as f32 / 42.).min(1.), 1.];
            v.colors[i] = if rider.eliminated > 0 {
                [0.13; 3]
            } else {
                cfg.colors[i].map(|n| (n as f32 / 255.).powf(2.2))
            };
            v.spin[i] = motion[i] / 0.34;
            v.phase[i] = motion[i] * 0.79 + index as f32 * 1.52 + 0.74;
        }
        v
    }
    fn camera(&self, aspect: f32) -> (Mat4, Vec3) {
        let n = self.riders.iter().filter(|v| v[3] > 0.).count() as f32;

        let (eye, target, mut shift, fov) = if self.lobby {
            let d = 4.21 + 0.88 * (n - 2.).max(0.);
            let a = 0.69 + 0.058 * (self.clock * 0.17).sin();
            (
                vec3(
                    a.sin() * d,
                    1.14 + 0.085 * (self.clock * 0.25).sin(),
                    a.cos() * d,
                ),
                vec3(0., 0.77, -0.08),
                0.335,
                35.,
            )
        } else {
            let t = self.clock * 0.31;
            let distance = 3.6 + 0.94 * (n - 2.).max(0.);
            // Move behind the bunch when the gaps widen. A fixed side angle
            // lets a trailing rider hide the leader in the adjacent lane.
            let span = self.riders.iter().map(|r| r[1].abs()).fold(0., f32::max) * 2.;
            let angle = (0.30 + 0.23 * t.sin()) / (1. + span * 0.86);
            (
                vec3(
                    angle.sin() * distance,
                    1.46 + 0.18 * n + 0.17 * t.cos() + span * 0.17,
                    angle.cos() * distance,
                ),
                vec3(0., 0.78, -0.13),
                0.,
                44.,
            )
        };
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let mut half_angle = (fov * std::f32::consts::PI / 360.).tan();
        if self.lobby {
            // Centre the bike silhouettes within the space left by the controls.
            let (left, right) = if self.stacked {
                (-0.94, 0.94)
            } else {
                (-0.255, 0.94)
            };
            let mut min = f32::INFINITY;
            let mut max = f32::NEG_INFINITY;
            for &[x, z, _, active] in &self.riders {
                if active == 0. {
                    continue;
                }
                for point in [
                    vec3(x, 0.34, z + 0.78),
                    vec3(x, 0.34, z - 0.94),
                    vec3(x + 0.22, 0.9, z - 0.66),
                ] {
                    let p = view.transform_point3(point);
                    let u = p.x / (-p.z * aspect);
                    min = min.min(u);
                    max = max.max(u);
                }
            }
            if min.is_finite() {
                half_angle = half_angle.max((max - min) / (right - left));
                shift = (left + right) * 0.5 - (min + max) * 0.5 / half_angle;
            }
        } else {
            // Reserve the bottom of the picture for telemetry, even on the
            // inside of the curve and when one bike drops behind the pack.
            for &[x, z, _, active] in &self.riders {
                if active == 0. {
                    continue;
                }
                for corner in [
                    vec3(x, 0., z + 0.60),
                    vec3(x, 0.34, z + 0.77),
                    vec3(x, 1.67, z - 0.58),
                    vec3(x, 0.34, z - 0.92),
                ] {
                    let p = view.transform_point3(corner);
                    let vertical = if p.y > 0. { 0.77 } else { 0.63 };
                    half_angle = half_angle.max(
                        (p.y.abs() / vertical).max(p.x.abs() / (aspect * 0.93)) / (-p.z).max(0.1),
                    );
                }
            }
        }
        let mut projection = Mat4::perspective_rh_gl(2. * half_angle.atan(), aspect, 0.055, 166.);
        projection.z_axis.x = -shift;
        (projection * view, eye)
    }
}

#[derive(Default, Clone)]
pub struct Renderer(Arc<Mutex<Option<Gpu>>>);
impl Renderer {
    pub fn frame_count(&self) -> u32 {
        self.0.lock().unwrap().as_ref().map_or(0, |gpu| gpu.frames)
    }
    pub fn paint(&self, p: &egui::Painter, rect: egui::Rect, view: View) {
        let handle = self.0.clone();
        let callback = egui_glow::CallbackFn::new(move |info, painter| {
            let viewport = info.viewport_in_pixels();
            if viewport.width_px < 2 || viewport.height_px < 2 {
                return;
            }
            let g = painter.gl();
            let mut slot = handle.lock().unwrap();
            // SAFETY: eframe makes the GL context current for this callback. No GL
            // object is accessed outside this callback or the shutdown hook.
            unsafe {
                let gpu = slot.get_or_insert_with(|| Gpu::new(g));
                gpu.draw(
                    g,
                    &view,
                    [
                        viewport.left_px,
                        viewport.from_bottom_px,
                        viewport.width_px,
                        viewport.height_px,
                    ],
                    painter.intermediate_fbo(),
                );
            }
        });
        p.add(egui::PaintCallback {
            rect,
            callback: Arc::new(callback),
        });
    }
    pub fn destroy(&self, g: &gl::Context) {
        if let Some(gpu) = self.0.lock().unwrap().take() {
            unsafe { gpu.delete(g) }
        }
    }
}
type Gl = gl::Context;
struct Geometry {
    vao: gl::VertexArray,
    vbo: gl::Buffer,
    ibo: gl::Buffer,
    count: i32,
}
struct Target {
    fb: gl::Framebuffer,
    texture: gl::Texture,
    depth: gl::Renderbuffer,
    w: i32,
    h: i32,
}
struct Gpu {
    frames: u32,
    last: Instant,
    timings: Vec<f64>,
    world: gl::Program,
    post: gl::Program,
    arena: Geometry,
    bikes: [Geometry; 4],
    suits: [Geometry; 4],
    colors: [[f32; 3]; 4],
    scratch: Mesh,
    targets: Option<[Target; 4]>,
    upscale: Option<Target>,
}

// All functions in this module require the issuing GL context to be current.
// Object names never escape Gpu and its two resource types.
#[allow(unsafe_op_in_unsafe_fn)]
mod commands {
    use super::*;
    unsafe fn program(g: &Gl, vs: &str, fs: &str) -> gl::Program {
        let p = g.create_program().unwrap();
        for (stage, source) in [(gl::VERTEX_SHADER, vs), (gl::FRAGMENT_SHADER, fs)] {
            let shader = g.create_shader(stage).unwrap();
            g.shader_source(shader, source);
            g.compile_shader(shader);
            assert!(
                g.get_shader_compile_status(shader),
                "GLSL: {}",
                g.get_shader_info_log(shader)
            );
            g.attach_shader(p, shader);
            g.delete_shader(shader);
        }
        g.link_program(p);
        assert!(
            g.get_program_link_status(p),
            "GLSL: {}",
            g.get_program_info_log(p)
        );
        p
    }
    impl Geometry {
        unsafe fn new(g: &Gl) -> Self {
            let geom = Self {
                vao: g.create_vertex_array().unwrap(),
                vbo: g.create_buffer().unwrap(),
                ibo: g.create_buffer().unwrap(),
                count: 0,
            };
            g.bind_vertex_array(Some(geom.vao));
            g.bind_buffer(gl::ARRAY_BUFFER, Some(geom.vbo));
            g.bind_buffer(gl::ELEMENT_ARRAY_BUFFER, Some(geom.ibo));
            for (i, n, offset) in [(0, 3, 0), (1, 3, 12), (2, 3, 24), (3, 1, 36)] {
                g.enable_vertex_attrib_array(i);
                g.vertex_attrib_pointer_f32(
                    i,
                    n,
                    gl::FLOAT,
                    false,
                    size_of::<Vertex>() as i32,
                    offset,
                );
            }
            geom
        }
        unsafe fn upload(&mut self, g: &Gl, m: &Mesh, dynamic: bool) {
            g.bind_vertex_array(Some(self.vao));
            g.bind_buffer(gl::ARRAY_BUFFER, Some(self.vbo));
            g.buffer_data_u8_slice(
                gl::ARRAY_BUFFER,
                bytemuck::cast_slice(&m.vertices),
                if dynamic {
                    gl::STREAM_DRAW
                } else {
                    gl::STATIC_DRAW
                },
            );
            if !dynamic || self.count != m.indices.len() as i32 {
                g.buffer_data_u8_slice(
                    gl::ELEMENT_ARRAY_BUFFER,
                    bytemuck::cast_slice(&m.indices),
                    gl::STATIC_DRAW,
                );
            }
            self.count = m.indices.len() as i32;
        }
        unsafe fn draw(&self, g: &Gl) {
            g.bind_vertex_array(Some(self.vao));
            g.draw_elements(gl::TRIANGLES, self.count, gl::UNSIGNED_INT, 0);
        }
        unsafe fn delete(self, g: &Gl) {
            g.delete_vertex_array(self.vao);
            g.delete_buffer(self.vbo);
            g.delete_buffer(self.ibo);
        }
    }
    impl Target {
        unsafe fn new(g: &Gl, w: i32, h: i32) -> Self {
            let fb = g.create_framebuffer().unwrap();
            let texture = g.create_texture().unwrap();
            let depth = g.create_renderbuffer().unwrap();
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(fb));
            g.bind_texture(gl::TEXTURE_2D, Some(texture));
            for (k, v) in [
                (gl::TEXTURE_MIN_FILTER, gl::LINEAR),
                (gl::TEXTURE_MAG_FILTER, gl::LINEAR),
                (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
                (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
            ] {
                g.tex_parameter_i32(gl::TEXTURE_2D, k, v as i32);
            }
            g.tex_image_2d(
                gl::TEXTURE_2D,
                0,
                gl::R11F_G11F_B10F as i32,
                w,
                h,
                0,
                gl::RGB,
                gl::FLOAT,
                gl::PixelUnpackData::Slice(None),
            );
            g.framebuffer_texture_2d(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::TEXTURE_2D,
                Some(texture),
                0,
            );
            g.bind_renderbuffer(gl::RENDERBUFFER, Some(depth));
            g.renderbuffer_storage(gl::RENDERBUFFER, gl::DEPTH_COMPONENT24, w, h);
            g.framebuffer_renderbuffer(
                gl::FRAMEBUFFER,
                gl::DEPTH_ATTACHMENT,
                gl::RENDERBUFFER,
                Some(depth),
            );
            assert_eq!(
                g.check_framebuffer_status(gl::FRAMEBUFFER),
                gl::FRAMEBUFFER_COMPLETE
            );
            Self {
                fb,
                texture,
                depth,
                w,
                h,
            }
        }
        unsafe fn bind(&self, g: &Gl) {
            g.bind_framebuffer(gl::FRAMEBUFFER, Some(self.fb));
            g.viewport(0, 0, self.w, self.h);
        }
        unsafe fn delete(self, g: &Gl) {
            g.delete_texture(self.texture);
            g.delete_framebuffer(self.fb);
            g.delete_renderbuffer(self.depth);
        }
    }
    impl Gpu {
        pub(super) unsafe fn new(g: &Gl) -> Self {
            eprintln!(
                "OpenGL {} · {}",
                g.get_parameter_string(gl::VERSION),
                g.get_parameter_string(gl::RENDERER)
            );
            let world = program(g, include_str!("scene.vert"), include_str!("scene.frag"));
            let post = program(g, include_str!("post.vert"), include_str!("post.frag"));
            let mut arena = Geometry::new(g);
            arena.upload(g, &arena::build(), false);
            Self {
                frames: 0,
                last: Instant::now(),
                timings: Vec::new(),
                world,
                post,
                arena,
                bikes: std::array::from_fn(|_| Geometry::new(g)),
                suits: std::array::from_fn(|_| Geometry::new(g)),
                colors: [[-1.; 3]; 4],
                scratch: Mesh::default(),
                targets: None,
                upscale: None,
            }
        }
        pub(super) unsafe fn draw(
            &mut self,
            g: &Gl,
            v: &View,
            [x, y, width, height]: [i32; 4],
            output: Option<gl::Framebuffer>,
        ) {
            let level = v.level.clamp(1, 3);
            let cap = [0., 720., 900., 1800.][level];
            let scale = (cap / height as f32).min([0., 0.7, 0.9, 1.][level]);
            let w = ((width as f32 * scale) as i32).max(8);
            let h = ((height as f32 * scale) as i32).max(8);
            g.disable(gl::BLEND);
            g.disable(gl::SCISSOR_TEST);
            g.disable(gl::CULL_FACE);
            g.enable(gl::DEPTH_TEST);
            g.depth_mask(true);
            g.depth_func(gl::LESS);
            g.active_texture(gl::TEXTURE0);
            if self
                .targets
                .as_ref()
                .is_none_or(|t| t[0].w != w || t[0].h != h)
            {
                if let Some(old) = self.targets.take() {
                    for t in old {
                        t.delete(g)
                    }
                }
                if let Some(old) = self.upscale.take() {
                    old.delete(g)
                }
                if w < width || h < height {
                    self.upscale = Some(Target::new(g, w, h));
                }
                self.targets = Some([
                    Target::new(g, w, h),
                    Target::new(g, w / 2, h / 2),
                    Target::new(g, w / 4, h / 4),
                    Target::new(g, w / 4, h / 4),
                ]);
            }
            let [scene, reflection, bright, bloom] = self.targets.as_ref().unwrap();
            for i in 0..4 {
                if v.riders[i][3] == 0. {
                    continue;
                }
                let color = Vec3::from_array(v.colors[i]);
                if self.colors[i] != v.colors[i] {
                    self.scratch.clear();
                    cyclist::bicycle(&mut self.scratch, color);
                    self.bikes[i].upload(g, &self.scratch, false);
                    self.colors[i] = v.colors[i];
                }
                self.scratch.clear();
                cyclist::suit(&mut self.scratch, color, v.phase[i], v.clock);
                self.suits[i].upload(g, &self.scratch, true);
            }
            g.use_program(Some(self.world));
            let (vp, eye) = v.camera(width as f32 / height as f32);
            let u = |name| g.get_uniform_location(self.world, name);
            g.uniform_matrix_4_f32_slice(u("vp").as_ref(), false, &vp.to_cols_array());
            g.uniform_3_f32_slice(u("eye").as_ref(), &eye.to_array());
            g.uniform_4_f32_slice(u("bikes").as_ref(), bytemuck::cast_slice(&v.riders));
            g.uniform_3_f32_slice(u("teams").as_ref(), bytemuck::cast_slice(&v.colors));
            g.uniform_1_f32(u("travel").as_ref(), v.travel);
            g.uniform_1_f32(u("finish").as_ref(), v.finish);
            g.uniform_2_f32(u("size").as_ref(), w as f32, h as f32);
            g.uniform_1_i32(u("reflective").as_ref(), (level >= 2) as i32);
            g.uniform_1_i32(u("reflection").as_ref(), 0);
            let spin = u("spin");
            let offset = u("offset");
            let arena = u("arena");
            for mirror in [true, false] {
                if mirror && level == 1 {
                    continue;
                }
                if mirror {
                    reflection.bind(g)
                } else {
                    scene.bind(g)
                }
                g.bind_texture(
                    gl::TEXTURE_2D,
                    if !mirror && level > 1 {
                        Some(reflection.texture)
                    } else {
                        None
                    },
                );
                g.clear_color(0.21, 0.31, 0.57, 1.);
                g.clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
                g.uniform_1_i32(u("mirror").as_ref(), mirror as i32);
                g.uniform_1_i32(arena.as_ref(), 0);
                for (i, &[x, z, _, active]) in v.riders.iter().enumerate() {
                    if active == 0. {
                        continue;
                    }
                    g.uniform_3_f32(offset.as_ref(), x, 0., z);
                    let (s, c) = v.spin[i].sin_cos();
                    g.uniform_2_f32(spin.as_ref(), c, s);
                    self.bikes[i].draw(g);
                    self.suits[i].draw(g);
                }
                g.uniform_3_f32(offset.as_ref(), 0., 0., 0.);
                g.uniform_1_i32(arena.as_ref(), 1);
                self.arena.draw(g);
            }
            g.disable(gl::DEPTH_TEST);
            g.use_program(Some(self.post));
            let post = |name| g.get_uniform_location(self.post, name);
            g.uniform_2_f32(post("pixel").as_ref(), 1. / w as f32, 1. / h as f32);
            g.uniform_1_i32(post("frame").as_ref(), 0);
            g.uniform_1_i32(post("bloom").as_ref(), 1);
            g.bind_texture(gl::TEXTURE_2D, Some(scene.texture));
            g.active_texture(gl::TEXTURE1);
            g.bind_texture(gl::TEXTURE_2D, None);
            if level >= 2 {
                bright.bind(g);
                g.uniform_1_i32(post("pass").as_ref(), 1);
                g.draw_arrays(gl::TRIANGLES, 0, 3);
                bloom.bind(g);
                g.active_texture(gl::TEXTURE0);
                g.bind_texture(gl::TEXTURE_2D, Some(bright.texture));
                g.uniform_1_i32(post("pass").as_ref(), 3);
                g.draw_arrays(gl::TRIANGLES, 0, 3);
                g.bind_texture(gl::TEXTURE_2D, Some(scene.texture));
                g.active_texture(gl::TEXTURE1);
                g.bind_texture(gl::TEXTURE_2D, Some(bloom.texture));
            }
            if let Some(temp) = &self.upscale {
                temp.bind(g);
            } else {
                g.bind_framebuffer(gl::FRAMEBUFFER, output);
                g.viewport(x, y, width, height);
            }
            g.uniform_1_i32(post("pass").as_ref(), if level == 1 { 2 } else { 0 });
            g.draw_arrays(gl::TRIANGLES, 0, 3);
            // Scale the fully shaded scene. egui draws type at display resolution.
            if self.upscale.is_some() {
                g.bind_framebuffer(gl::DRAW_FRAMEBUFFER, output);
                g.blit_framebuffer(
                    0,
                    0,
                    w,
                    h,
                    x,
                    y,
                    x + width,
                    y + height,
                    gl::COLOR_BUFFER_BIT,
                    gl::LINEAR,
                );
                g.bind_framebuffer(gl::FRAMEBUFFER, output);
            }
            g.bind_texture(gl::TEXTURE_2D, None);
            g.active_texture(gl::TEXTURE0);
            g.bind_texture(gl::TEXTURE_2D, None);
            g.bind_vertex_array(None);
            g.bind_buffer(gl::ARRAY_BUFFER, None);
            self.frames = self.frames.saturating_add(1);
            if let Some(limit) = v.benchmark {
                if self.frames == 30 || self.frames == limit + 30 {
                    g.finish();
                }
                let now = Instant::now();
                if self.frames > 30 && self.frames <= limit + 30 {
                    self.timings
                        .push(now.duration_since(self.last).as_secs_f64() * 1000.);
                }
                self.last = now;
                if self.frames == limit + 30 {
                    self.timings.sort_by(f64::total_cmp);
                    let mean = self.timings.iter().sum::<f64>() / limit as f64;
                    let percentile =
                        |p: usize| self.timings[(limit as usize * p).div_ceil(100) - 1];
                    println!(
                        "{width}×{height} · rendu {w}×{h} · {limit} images · {:.1} i/s · moyenne {mean:.2} ms · p95 {:.2} ms · p99 {:.2} ms",
                        1000. / mean,
                        percentile(95),
                        percentile(99)
                    );
                }
            }
        }
        pub(super) unsafe fn delete(self, g: &Gl) {
            self.arena.delete(g);
            if let Some(temp) = self.upscale {
                temp.delete(g);
            }
            for mesh in self.bikes.into_iter().chain(self.suits) {
                mesh.delete(g)
            }
            if let Some(targets) = self.targets {
                for t in targets {
                    t.delete(g)
                }
            }
            g.delete_program(self.world);
            g.delete_program(self.post);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn camera_stays_inside_track_and_covers_all_lanes() {
        for n in 1..=4 {
            let cfg = Config {
                active: std::array::from_fn(|i| i < n),
                ..Default::default()
            };
            for aspect in [0.82, 1., 1.4, 1.77, 2.1] {
                for race in [None, Some(Race::new(cfg.clone()))] {
                    for t in 0..24 {
                        let mut v = View::from_race(
                            &cfg,
                            race.as_ref(),
                            [100., 92., 98., 28.],
                            t as f32,
                            2,
                        );
                        v.stacked = aspect < 1.17;
                        let (vp, eye) = v.camera(aspect);
                        assert!(eye.x.abs() < 4.72);
                        for &[x, z, _, active] in &v.riders {
                            if active == 0. {
                                continue;
                            }
                            for p in [
                                vec3(x, 0.34, z + 0.76),
                                vec3(x, 0.34, z - 0.92),
                                vec3(x, 1.63, z - 0.58),
                            ] {
                                let ndc = vp.project_point3(p);
                                assert!(
                                    ndc.x.abs() < 1. && ndc.y.abs() < 1.,
                                    "{p:?} projected to {ndc:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn suit_topology_is_constant_across_the_pedal_stroke() {
        let mut m = Mesh::default();
        let mut indices = vec![];
        for k in 0..12 {
            m.clear();
            cyclist::suit(&mut m, Vec3::ONE, k as f32 * 0.53, 0.);
            if k == 0 {
                indices.clone_from(&m.indices)
            }
            assert_eq!(indices, m.indices);
            assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
            assert!(
                bytemuck::cast_slice::<Vertex, f32>(&m.vertices)
                    .iter()
                    .all(|x| x.is_finite())
            );
        }
    }
}
