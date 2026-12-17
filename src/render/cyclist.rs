use super::mesh::*;
use glam::{Vec3, vec3 as p};
use std::f32::consts::TAU;

fn wheel(m: &mut Mesh, hub: Vec3, rear: bool, team: Paint) {
    let start = m.vertices.len();
    let x = Vec3::X;
    let a = hub - x * 0.02;
    let b = hub + x * 0.02;
    let ring = |m: &mut Mesh, profile: &[(f32, f32, f32)], c| m.loft(a, b, profile, 64, c);
    ring(
        m,
        &[
            (0.20, 0.314, 0.314),
            (0.14, 0.326, 0.326),
            (0.25, 0.337, 0.337),
            (0.50, 0.34, 0.34),
            (0.75, 0.337, 0.337),
            (0.86, 0.326, 0.326),
            (0.80, 0.314, 0.314),
        ],
        RUBBER,
    );
    let r = if rear { 0.018 } else { 0.257 };
    ring(
        m,
        &[
            (0.50, r, r),
            (0.16, r + 0.009, r + 0.009),
            (0.13, 0.31, 0.31),
            (0.23, 0.319, 0.319),
            (0.77, 0.319, 0.319),
            (0.87, 0.31, 0.31),
            (0.84, r + 0.009, r + 0.009),
            (0.50, r, r),
        ],
        CARBON,
    );
    ring(
        m,
        &[
            (0.12, 0.302, 0.302),
            (0.12, 0.307, 0.307),
            (0.88, 0.307, 0.307),
            (0.88, 0.302, 0.302),
        ],
        team,
    );
    // Printed arcs on the deep section rims make the rotation legible.
    for sign in [-1., 1.] {
        for j in 0..3 {
            for k in 0..6 {
                let a = TAU * j as f32 / 3. + k as f32 * 0.082;
                let mark = |a: f32, r: f32| hub + p(sign * 0.0155, r * a.cos(), r * a.sin());
                m.quad(
                    mark(a, 0.28),
                    mark(a + 0.082, 0.28),
                    mark(a + 0.10, 0.29),
                    mark(a + 0.018, 0.29),
                    if k == 0 { team } else { CHROME },
                );
            }
        }
    }
    m.tube(hub - x * 0.065, hub + x * 0.065, 0.022, CHROME);
    if !rear {
        for j in 0..12 {
            let (s, c) = (j as f32 * TAU / 12.).sin_cos();
            m.tube(
                hub + p(if j % 2 == 0 { 0.023 } else { -0.023 }, 0., 0.),
                hub + p(0., 0.26 * s, 0.26 * c),
                0.0026,
                TRIM,
            );
        }
    }
    for vertex in &mut m.vertices[start..] {
        vertex.material += if rear { 10. } else { 20. };
    }
}

pub fn bicycle(m: &mut Mesh, color: Vec3) {
    let team = (color, 0.);
    let neon = (color * 1.65, 2.);
    let rear = p(0., 0.34, 0.426);
    let front = p(0., 0.34, -0.584);
    wheel(m, rear, true, neon);
    wheel(m, front, false, neon);
    let bb = p(0., 0.296, 0.);
    let seat = p(0., 0.828, 0.16);
    let head = p(0., 0.8, -0.4);
    let fork = p(0., 0.686, -0.439);
    let saddle = p(0., 0.977, 0.207);
    let aero = |m: &mut Mesh, a, b, w: f32, h: f32, c| {
        m.loft(
            a,
            b,
            &[
                (0., w, h),
                (0.15, w, h),
                (0.85, w * 0.82, h * 0.8),
                (1., w, h),
            ],
            14,
            c,
        )
    };
    aero(m, bb, fork, 0.032, 0.055, team);
    aero(m, seat, head, 0.025, 0.023, team);
    aero(m, bb, seat, 0.03, 0.046, CARBON);
    aero(m, seat, saddle, 0.017, 0.029, TRIM);
    aero(m, fork, head, 0.031, 0.045, team);
    for side in [-1., 1.] {
        let x = Vec3::X * side;
        let arm = rear + x * 0.054;
        m.tube(arm, bb + x * 0.033, 0.015, CARBON);
        aero(m, arm, seat.lerp(bb, 0.18) + x * 0.016, 0.01, 0.014, team);
        aero(m, front + x * 0.052, fork + x * 0.02, 0.014, 0.027, CARBON);
        m.tube(
            front + x * 0.052,
            front.lerp(fork, 0.32) + x * 0.042,
            0.015,
            team,
        );
        let bar = p(0., 0.864, -0.52);
        let grip = bar + x * 0.199;
        m.tube(head, bar, 0.018, TRIM);
        m.tube(bar, grip, 0.016, CARBON);
        let mut pt = grip;
        for j in 0..=10 {
            let (s, c) = (j as f32 * 0.32).sin_cos();
            let next = grip + p(0., (c - 1.) * 0.071, -0.066 - s * 0.068);
            m.tube(pt, next, 0.014, RUBBER);
            pt = next;
        }
        m.tube(pt, pt + Vec3::Z * 0.103, 0.015, TRIM);
        m.tube(
            grip - Vec3::Z * 0.083,
            grip + p(0., 0.051, -0.115),
            0.019,
            CARBON,
        );
        for j in 0..4 {
            let a = bb.lerp(fork, 0.29 + 0.08 * j as f32) + x * 0.031;
            m.tube(a - p(0., 0.02, 0.006), a + p(0., 0.02, 0.006), 0.005, WHITE);
        }
    }
    m.oval(saddle, p(0.084, 0.026, 0.152), RUBBER);
    m.oval(saddle + p(0., -0.017, 0.116), p(0.044, 0.011, 0.018), neon);
    let drive = Vec3::X * 0.069;
    for side in [-1., 1.] {
        m.tube(
            bb + drive + Vec3::Y * 0.099 * side,
            rear + drive + Vec3::Y * 0.04 * side,
            0.004,
            CHROME,
        );
    }
    for (pt, r) in [(rear, 0.044), (bb, 0.101)] {
        m.loft(
            pt + drive,
            pt + drive * 1.17,
            &[(0., 0., 0.), (0., r, r), (1., r, r), (1., 0., 0.)],
            40,
            TRIM,
        );
    }
    m.tube(bb - Vec3::X * 0.09, bb + Vec3::X * 0.09, 0.031, CARBON);
}

pub fn suit(m: &mut Mesh, color: Vec3, phase: f32, time: f32) {
    let team = (color * 0.88, 1.);
    let bright = (color * 1.9, 2.);
    let light = (color * 0.45 + Vec3::splat(0.42), 1.);
    let sway = phase.sin() * 0.017;
    let hip = p(sway, 1.056 + 0.008 * (phase * 2.).cos(), 0.158);
    let shoulder = p(-sway, 1.36 + 0.009 * (time * 3.).sin(), -0.382);
    let axis = shoulder - hip;
    let back = p(0., -axis.z, axis.y).normalize();
    let chest = shoulder + back * 0.014;
    m.oval(hip, p(0.161, 0.131, 0.157), FABRIC);
    // Fitted skinsuit with shaped waist, shoulder blades and contrasting yoke.
    let section =
        |m: &mut Mesh, rings: &[(f32, f32, f32)], paint| m.loft(hip, chest, rings, 32, paint);
    section(
        m,
        &[
            (-0.15, 0.130, 0.090),
            (0., 0.16, 0.133),
            (0.13, 0.151, 0.132),
            (0.31, 0.134, 0.11),
        ],
        FABRIC,
    );
    section(
        m,
        &[
            (0.24, 0.143, 0.122),
            (0.38, 0.146, 0.12),
            (0.61, 0.173, 0.143),
            (0.79, 0.201, 0.148),
            (0.91, 0.207, 0.134),
            (1., 0.168, 0.11),
            (1.095, 0.075, 0.066),
        ],
        team,
    );
    section(m, &[(0.267, 0.147, 0.125), (0.30, 0.15, 0.124)], bright);
    section(
        m,
        &[
            (0.72, 0.194, 0.151),
            (0.85, 0.209, 0.145),
            (0.95, 0.198, 0.13),
        ],
        CARBON,
    );
    section(m, &[(0.725, 0.195, 0.153), (0.744, 0.199, 0.153)], light);
    // Three staggered insignia on the back of the jersey.
    for i in -1..=1 {
        let o = Vec3::X * (i as f32 * 0.045);
        let a = hip.lerp(chest, 0.48) + back * 0.148 + o;
        let b = hip.lerp(chest, 0.65) + back * 0.152 + o + Vec3::X * 0.033;
        m.quad(a, b, b + Vec3::X * 0.025, a + Vec3::X * 0.025, CARBON);
    }
    for side in [-1., 1.] {
        let x = Vec3::X * side;
        let crank = p(
            0.102 * side,
            0.296 + side * phase.cos() * 0.171,
            -side * phase.sin() * 0.171,
        );
        let ankle = crank + p(0., 0.082, 0.077);
        let socket = hip + x * 0.098;
        let line = ankle - socket;
        let bend = (0.444_f32.powi(2) - line.length_squared() * 0.25)
            .max(0.001)
            .sqrt();
        let knee = socket + line * 0.5 + p(0., -line.z, line.y).normalize() * bend + x * 0.023;
        m.tube(p(side * 0.086, 0.296, 0.), crank, 0.016, TRIM);
        m.tube(crank - x * 0.027, crank + x * 0.041, 0.018, CARBON);
        m.loft(
            socket,
            knee,
            &[
                (-0.13, 0.047, 0.062),
                (0., 0.083, 0.098),
                (0.25, 0.092, 0.11),
                (0.48, 0.087, 0.102),
                (0.68, 0.077, 0.086),
                (0.86, 0.061, 0.068),
                (1., 0.052, 0.058),
            ],
            20,
            FABRIC,
        );
        m.loft(
            socket,
            knee,
            &[(0.53, 0.087, 0.101), (0.66, 0.08, 0.091)],
            20,
            team,
        );
        m.loft(
            socket,
            knee,
            &[(0.67, 0.08, 0.09), (0.70, 0.078, 0.087)],
            20,
            bright,
        );
        m.oval(knee, p(0.057, 0.065, 0.063), FABRIC);
        m.loft(
            knee,
            ankle,
            &[
                (0., 0.05, 0.052),
                (0.23, 0.059, 0.074),
                (0.38, 0.057, 0.064),
                (0.65, 0.038, 0.044),
                (1., 0.032, 0.038),
            ],
            16,
            FABRIC,
        );
        m.loft(
            knee,
            ankle,
            &[
                (0.54, 0.05, 0.056),
                (0.74, 0.043, 0.045),
                (1., 0.035, 0.041),
            ],
            16,
            team,
        );
        m.oval(crank + p(0., 0.049, 0.025), p(0.052, 0.054, 0.139), WHITE);
        m.oval(crank + p(0., 0.016, 0.025), p(0.054, 0.017, 0.138), CARBON);
        let joint = shoulder + x * 0.173;
        let elbow = p(side * 0.239, 1.035, -0.359);
        let hand = p(side * 0.20, 0.88, -0.611);
        m.oval(joint, p(0.087, 0.095, 0.097), team);
        m.loft(
            joint,
            elbow,
            &[
                (-0.09, 0.08, 0.086),
                (0.18, 0.088, 0.094),
                (0.40, 0.071, 0.078),
                (0.77, 0.054, 0.059),
                (1., 0.047, 0.052),
            ],
            20,
            team,
        );
        m.loft(
            joint,
            elbow,
            &[(0.42, 0.072, 0.081), (0.53, 0.067, 0.074)],
            20,
            CARBON,
        );
        m.loft(
            joint,
            elbow,
            &[(0.55, 0.066, 0.073), (0.59, 0.064, 0.07)],
            20,
            light,
        );
        m.oval(elbow, p(0.048, 0.056, 0.053), FABRIC);
        m.loft(
            elbow,
            hand,
            &[
                (0., 0.048, 0.049),
                (0.21, 0.055, 0.06),
                (0.52, 0.047, 0.049),
                (1., 0.029, 0.036),
            ],
            16,
            FABRIC,
        );
        m.oval(hand, p(0.046, 0.049, 0.072), CARBON);
        m.oval(hand + Vec3::Y * 0.034, p(0.041, 0.019, 0.055), team);
    }
    // Overshoe straps and ankle tabs.
    for side in [-1., 1.] {
        let foot = p(
            0.102 * side,
            0.296 + side * phase.cos() * 0.171,
            -side * phase.sin() * 0.171,
        );
        for j in 0..2 {
            m.oval(
                foot + p(0., 0.091, 0.003 - j as f32 * 0.032),
                p(0.043, 0.009, 0.007),
                TRIM,
            );
        }
    }
    let head = chest + p(0., 0.133, -0.173);
    m.tube(chest, head, 0.086, FABRIC);
    m.oval(head, p(0.108, 0.141, 0.127), CARBON);
    m.oval(
        head + p(0., 0.005, -0.037),
        p(0.125, 0.095, 0.132),
        (color * 0.35, 3.),
    );
    let a = head + p(0., 0.10, 0.232);
    let b = head + p(0., 0.049, -0.162);
    m.loft(
        a,
        b,
        &[
            (0., 0.019, 0.011),
            (0.22, 0.106, 0.059),
            (0.53, 0.137, 0.109),
            (0.71, 0.132, 0.112),
            (0.90, 0.098, 0.082),
            (1., 0.005, 0.008),
        ],
        32,
        team,
    );
    for j in -2..=2 {
        let pos = head + p(j as f32 * 0.035, 0.176 - 0.009 * (j * j) as f32, 0.012);
        m.oval(pos, p(0.010, 0.015, 0.084), CARBON);
    }
    m.oval(a + p(0., -0.017, -0.056), p(0.073, 0.014, 0.058), bright);
}
