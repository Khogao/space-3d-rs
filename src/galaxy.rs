use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct StarVertex {
    pub pos: [f32; 3],   // Galactocentric position in light-years (f32 offset from Sgr A*)
    pub color: [f32; 3], // Harvard spectral RGB
    pub size: f32,
    pub speed_mult: f32, // Differential galactic rotation multiplier
}

/// Fast deterministic SplitMix64 PRNG (zero external crate needed, identical on macOS Metal & WASM!)
struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }
    fn signed(&mut self) -> f32 {
        self.f32() * 2.0 - 1.0
    }
}

const SPECTRAL: [[f32; 3]; 7] = [
    [0.62, 0.78, 1.00], // O
    [0.76, 0.87, 1.00], // B
    [0.93, 0.96, 1.00], // A
    [0.99, 0.96, 0.89], // F
    [1.00, 0.90, 0.72], // G
    [0.98, 0.74, 0.48], // K
    [0.90, 0.52, 0.34], // M
];
const H2_PINK: [f32; 3] = [0.92, 0.44, 0.58];

fn pick_spectral(rng: &mut Rng, young_arm: bool) -> [f32; 3] {
    let p = rng.f32();
    if young_arm {
        if p < 0.08 { SPECTRAL[0] }
        else if p < 0.28 { SPECTRAL[1] }
        else if p < 0.50 { SPECTRAL[2] }
        else if p < 0.70 { SPECTRAL[3] }
        else if p < 0.86 { SPECTRAL[4] }
        else { SPECTRAL[5] }
    } else {
        if p < 0.14 { SPECTRAL[3] }
        else if p < 0.48 { SPECTRAL[4] }
        else if p < 0.80 { SPECTRAL[5] }
        else { SPECTRAL[6] }
    }
}

/// Generate realistic organic Barred-Spiral Milky Way + Magellanic Clouds (in light-years!)
pub fn generate_milky_way(count: usize) -> Vec<StarVertex> {
    let mut rng = Rng(0x2026_1220_CAFE_BABE);
    let mut stars = Vec::with_capacity(count);

    // 4 asymmetric logarithmic arms + Orion Spur
    let arm_offsets: [f32; 4] = [0.0, 1.62, 3.14, 4.78];
    let arm_max_r: [f32; 4] = [62_000.0, 56_000.0, 66_000.0, 51_000.0];
    let pitch_b: f32 = 4.25;
    let bar_angle: f32 = 0.47; // ~27°

    // 220 clumpy OB-associations & H-II star-forming knots along spiral arms
    let mut clumps: Vec<(f32, f32, f32, f32, bool)> = Vec::with_capacity(220);
    for c in 0..220 {
        let arm = c % 4;
        let r = 8_500.0 + rng.f32().powf(0.85) * (arm_max_r[arm] - 12_000.0);
        let a = arm_offsets[arm] + pitch_b * (r / 7_500.0).ln() + rng.signed() * 0.24;
        let cx = a.cos() * r;
        let cz = a.sin() * r;
        let cy = rng.signed() * 550.0;
        let rad = 900.0 + rng.f32() * 2_800.0;
        clumps.push((cx, cy, cz, rad, c % 5 == 0));
    }

    let n_core = (count as f32 * 0.18) as usize;
    let n_clumps = (count as f32 * 0.14) as usize;
    let n_mag = (count as f32 * 0.04) as usize;
    let n_halo = (count as f32 * 0.06) as usize;
    let n_arms = count - n_core - n_clumps - n_mag - n_halo;

    // 1. Triaxial Galactic Bulge & Bar (27° tilt)
    for _ in 0..n_core {
        let u = rng.f32().powf(1.85);
        let bx = (rng.f32() + rng.f32() - 1.0) * 14_500.0 * (0.2 + 0.8 * u);
        let bz = (rng.f32() + rng.f32() - 1.0) * 5_600.0 * (0.2 + 0.8 * u);
        let x = bx * bar_angle.cos() - bz * bar_angle.sin();
        let z = bx * bar_angle.sin() + bz * bar_angle.cos();
        let r = (x * x + z * z).sqrt();
        let y = (rng.f32() + rng.f32() - 1.0) * (3_600.0 * (-r / 9_000.0).exp() + 450.0);
        let col = pick_spectral(&mut rng, false);
        let sz = 1.2 + rng.f32() * 1.9;
        stars.push(StarVertex { pos: [x, y, z], color: col, size: sz, speed_mult: (26_670.0 / r.max(2_500.0)).min(4.0) });
    }

    // 2. Asymmetric Logarithmic Spiral Arms + Outer Galactic S-Warp
    for i in 0..n_arms {
        let arm = i % 4;
        let r = 6_500.0 + rng.f32().powf(0.88) * (arm_max_r[arm] - 6_500.0);
        let spread = 0.24 + (r / 60_000.0) * 0.65;
        let a = arm_offsets[arm] + pitch_b * (r / 7_500.0).ln() + (rng.f32() + rng.f32() - 1.0) * spread;
        let x = a.cos() * r;
        let z = a.sin() * r;
        // Real Milky Way outer S-Warp!
        let warp = if r > 32_000.0 {
            ((r - 32_000.0) / 30_000.0).powf(1.6) * 2_400.0 * (a - 0.6).sin()
        } else {
            0.0
        };
        let thickness = 1_400.0 * (-r / 22_000.0).exp() + 380.0;
        let y = warp + (rng.f32() + rng.f32() - 1.0) * thickness;
        let col = if i % 42 == 0 { H2_PINK } else { pick_spectral(&mut rng, i % 3 != 0) };
        let sz = 0.9 + rng.f32().powf(2.0) * 2.2;
        stars.push(StarVertex { pos: [x, y, z], color: col, size: sz, speed_mult: (26_670.0 / r.max(2_500.0)).min(4.0) });
    }

    // 3. Clumpy OB-Associations & H-II Star-Forming Regions
    for i in 0..n_clumps {
        let (cx, cy, cz, rad, is_h2) = clumps[i % clumps.len()];
        let cr = rng.f32().powf(1.6) * rad;
        let th = rng.f32() * std::f32::consts::TAU;
        let ph = (rng.signed()).acos();
        let x = cx + cr * ph.sin() * th.cos();
        let y = cy + cr * ph.cos() * 0.32;
        let z = cz + cr * ph.sin() * th.sin();
        let r = (x * x + z * z).sqrt();
        let col = if is_h2 && i % 3 == 0 { H2_PINK } else { pick_spectral(&mut rng, true) };
        stars.push(StarVertex { pos: [x, y, z], color: col, size: 1.1 + rng.f32() * 1.8, speed_mult: (26_670.0 / r.max(2_500.0)).min(4.0) });
    }

    // 4. Stellar Halo + Deep Background Stars
    for _ in 0..n_halo {
        let r = 8_000.0 + rng.f32().powf(1.4) * 95_000.0;
        let th = rng.f32() * std::f32::consts::TAU;
        let ph = rng.signed().acos();
        let x = r * ph.sin() * th.cos();
        let y = r * ph.cos() * 0.55;
        let z = r * ph.sin() * th.sin();
        let col = pick_spectral(&mut rng, false);
        stars.push(StarVertex { pos: [x, y, z], color: col, size: 0.9 + rng.f32() * 1.2, speed_mult: 0.25 });
    }

    // 5. Large & Small Magellanic Clouds (Southern Galactic Halo)
    let lmc_c = [-32_000.0f32, -38_000.0, 62_000.0];
    let smc_c = [-14_000.0f32, -46_000.0, 74_000.0];
    for i in 0..n_mag {
        let is_lmc = i < (n_mag * 2 / 3);
        let (c, max_r) = if is_lmc { (lmc_c, 11_000.0) } else { (smc_c, 6_500.0) };
        let r = rng.f32().powf(1.3) * max_r;
        let a = rng.f32() * std::f32::consts::TAU;
        let x = c[0] + a.cos() * r;
        let y = c[1] + rng.signed() * (max_r * 0.28);
        let z = c[2] + a.sin() * r * 0.72;
        let col = if is_lmc && i % 16 == 0 { H2_PINK } else { pick_spectral(&mut rng, true) };
        stars.push(StarVertex { pos: [x, y, z], color: col, size: 1.0 + rng.f32() * 1.5, speed_mult: 0.0 });
    }

    stars
}
