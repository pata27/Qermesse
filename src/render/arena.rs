use super::mesh::*;
use glam::{Vec3, vec3 as p};

/// A continuous strip in track coordinates. The vertex shader curves all strips
/// together and moves only a single repeating 12 m section under the camera.
fn strip(m: &mut Mesh, x: f32, y: f32, u: f32, v: f32, paint: Paint) {
    for j in -120..32 {
        let z = j as f32;
        m.quad(
            p(x, y, z),
            p(u, v, z),
            p(u, v, z + 1.),
            p(x, y, z + 1.),
            paint,
        );
    }
}
pub fn build() -> Mesh {
    let mut m = Mesh::default();
    let blue = (p(0.18, 0.64, 1.) * 3., 2.);
    let ice = (p(0.65, 0.83, 1.) * 6., 2.);
    let plum = (p(0.53, 0.18, 1.) * 2., 2.);
    let steel = (p(0.045, 0.063, 0.105), 0.);
    for side in [-1., 1.] {
        let x = |v: f32| side * v;
        for (u, y, v, h, paint) in [
            (4.72, 0., 5.42, 0.23, TRIM),
            (5.42, 0.23, 5.55, 0.32, blue),
            (5.55, 0.31, 5.83, 1.26, (Vec3::ONE, 5.)),
            (5.83, 1.26, 5.98, 1.44, steel),
            (5.97, 1.43, 6., 1.47, ice),
            (6., 1.47, 6.45, 1.53, TRIM),
            (6.45, 1.53, 13., 5.03, (Vec3::ONE, 6.)),
            (13., 5.03, 13., 5.4, steel),
            (12.98, 5.38, 12.98, 5.48, plum),
            (13., 5.48, 13., 6.37, (Vec3::ONE, 5.)),
            (13., 6.37, 13., 6.44, ice),
            (13., 6.44, 17.4, 9., (Vec3::ONE, 6.)),
            (17.4, 9., 17.4, 13., steel),
            (17.4, 13., 7., 16., steel),
            (7., 16., 0., 16.8, (Vec3::ONE, 7.)),
            (7., 15.93, 7.25, 15.86, blue),
        ] {
            strip(&mut m, x(u), y, x(v), h, paint);
        }
        for i in 0..14 {
            let t = i as f32 / 14.;
            strip(
                &mut m,
                x(6.43 + 6.55 * t),
                1.53 + 3.5 * t,
                x(6.43 + 6.55 * t),
                1.57 + 3.5 * t,
                steel,
            );
        }
        for j in -10..3 {
            let z = j as f32 * 12.;
            let f = |u, y, d| p(x(u), y, z + d);
            for k in 0..6 {
                let d = k as f32 * 2.;
                m.tube(f(5.79, 1.20, d), f(5.9, 1.97, d), 0.025, TRIM);
                m.tube(f(5.9, 1.97, d), f(5.9, 1.97, d + 2.), 0.026, CHROME);
            }
            // Cantilevered roof and paired floodlight arrays.
            for d in [0., 1.3] {
                for (u, y, v, h) in [
                    (7., 1.8, 11., 7.3),
                    (11., 7.3, 9., 10.4),
                    (9., 10.4, 4., 13.3),
                    (4., 13.3, 0., 13.45),
                ] {
                    m.tube(f(u, y, d), f(v, h, d), 0.185, steel);
                    m.tube(
                        f(u - 0.1, y - 0.14, d),
                        f(v - 0.1, h - 0.14, d),
                        0.039,
                        if d == 0. { blue } else { plum },
                    );
                }
            }
            for k in 0..7 {
                let d = 2.2 + k as f32 * 0.73;
                m.quad(
                    f(8.7, 9.43, d),
                    f(7.86, 9.92, d),
                    f(7.86, 9.92, d + 0.58),
                    f(8.7, 9.43, d + 0.58),
                    ice,
                );
            }
            m.tube(f(5., 12.62, 0.), f(5., 12.62, 12.), 0.055, ice);
            m.tube(f(11.9, 6.83, 0.), f(11.9, 6.83, 12.), 0.065, ice);
        }
    }
    strip(&mut m, -4.73, 0., 4.73, 0., (Vec3::ONE, 4.));
    m
}
