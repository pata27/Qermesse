use glam::{Vec3, vec3};
use std::f32::consts::TAU;

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
    tint: [f32; 3],
    pub material: f32,
}
#[derive(Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
pub type Paint = (Vec3, f32);
pub const CARBON: Paint = (vec3(0.021, 0.029, 0.052), 0.);
pub const TRIM: Paint = (vec3(0.103, 0.133, 0.172), 0.);
pub const CHROME: Paint = (vec3(0.36, 0.44, 0.53), 0.);
pub const RUBBER: Paint = (vec3(0.009, 0.012, 0.018), 1.);
pub const FABRIC: Paint = (vec3(0.029, 0.033, 0.057), 1.);
pub const WHITE: Paint = (vec3(0.82, 0.9, 1.), 0.);
impl Mesh {
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }
    fn vertex(&mut self, p: Vec3, n: Vec3, c: Paint) {
        self.vertices.push(Vertex {
            pos: p.to_array(),
            normal: n.to_array(),
            tint: c.0.to_array(),
            material: c.1,
        });
    }
    fn join(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.indices.extend_from_slice(&[a, b, c, a, c, d]);
    }
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, paint: Paint) {
        let n = (b - a).cross(d - a).normalize_or_zero();
        let k = self.vertices.len() as u32;
        for v in [a, b, c, d] {
            self.vertex(v, n, paint)
        }
        self.join(k, k + 1, k + 2, k + 3);
    }
    // Sweep an elliptical section along an axis. The profile stores axial fraction
    // and both local radii. Its derivative gives a continuous normal at each ring.
    pub fn loft(&mut self, a: Vec3, b: Vec3, rings: &[(f32, f32, f32)], sides: u32, c: Paint) {
        let axis = b - a;
        let length = axis.length();
        let w = axis / length;
        let u = if w.x.abs() < 0.97 {
            w.cross(Vec3::X).cross(w).normalize()
        } else {
            w.cross(Vec3::Y).normalize()
        };
        let v = w.cross(u);
        let start = self.vertices.len() as u32;
        for j in 0..sides {
            let (s, co) = (j as f32 * TAU / sides as f32).sin_cos();
            let base = start + j * rings.len() as u32;
            for (i, &(t, x, y)) in rings.iter().enumerate() {
                let p = rings[i.saturating_sub(1)];
                let q = rings[(i + 1).min(rings.len() - 1)];
                let tangent =
                    w * ((q.0 - p.0) * length) + u * (co * (q.1 - p.1)) + v * (s * (q.2 - p.2));
                let normal = (v * (co * y.max(0.00001)) - u * (s * x.max(0.00001)))
                    .cross(tangent)
                    .normalize_or_zero();
                self.vertex(a + t * axis + u * (co * x) + v * (s * y), normal, c);
                if i > 0 {
                    let k = base + i as u32;
                    let l = start + ((j + 1) % sides) * rings.len() as u32 + i as u32;
                    self.join(k - 1, k, l, l - 1);
                }
            }
        }
    }
    pub fn tube(&mut self, a: Vec3, b: Vec3, r: f32, c: Paint) {
        self.loft(a, b, &[(0., r, r), (1., r, r)], 10, c);
    }
    pub fn oval(&mut self, p: Vec3, r: Vec3, c: Paint) {
        let mut rings = [(0., 0., 0.); 11];
        for (i, ring) in rings.iter_mut().enumerate() {
            let (s, co) = (i as f32 * TAU / 20.).sin_cos();
            *ring = ((1. - co) * 0.5, s * r.x, s * r.z);
        }
        self.loft(p - Vec3::Y * r.y, p + Vec3::Y * r.y, &rings, 20, c);
    }
}
