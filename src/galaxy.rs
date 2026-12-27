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
    /// Approximate Gaussian [-3..3] via sum of 3 uniforms
    fn gauss(&mut self) -> f32 {
        (self.f32() + self.f32() + self.f32() - 1.5) * 1.15
    }
}

const SPECTRAL: [[f32; 3]; 7] = [
    [0.64, 0.78, 1.00], // O (luminous silver-blue)
    [0.76, 0.85, 0.98], // B (silver-blue)
    [0.92, 0.95, 0.99], // A (crisp starlight white)
    [0.99, 0.95, 0.86], // F (warm cream)
    [1.00, 0.87, 0.66], // G (solar gold)
    [0.96, 0.68, 0.42], // K (amber)
    [0.86, 0.48, 0.30], // M (warm red)
];
const H2_ROSE: [f32; 3] = [0.92, 0.42, 0.58];
const CORE_GOLD: [f32; 3] = [0.99, 0.84, 0.58];

fn pick_spectral(rng: &mut Rng, young_arm: bool) -> [f32; 3] {
    let p = rng.f32();
    if young_arm {
        // Boost luminous silver-blue O/B/A arm stars to match HTML Gaia palette!
        if p < 0.22 { SPECTRAL[0] }
        else if p < 0.52 { SPECTRAL[1] }
        else if p < 0.76 { SPECTRAL[2] }
        else if p < 0.88 { SPECTRAL[3] }
        else if p < 0.96 { SPECTRAL[4] }
        else { SPECTRAL[5] }
    } else {
        if p < 0.16 { SPECTRAL[3] }
        else if p < 0.52 { SPECTRAL[4] }
        else if p < 0.84 { SPECTRAL[5] }
        else { SPECTRAL[6] }
    }
}

/// Generate realistic ESA Gaia / Hubble-style Organic Barred-Spiral Milky Way + Magellanic Clouds (in light-years!)
pub fn generate_milky_way(count: usize) -> Vec<StarVertex> {
    let mut rng = Rng(0x2026_1220_CAFE_BABE);
    let mut stars = Vec::with_capacity(count);

    // 2 major arms (Scutum-Centaurus, Perseus) + 2 secondary arms (Sagittarius, Norma)
    // Realistic ~13 deg logarithmic pitch angle (pitch_b = 2.15, NOT a tight snail coil!)
    let arm_offsets: [f32; 4] = [0.0, 1.65, std::f32::consts::PI, 4.75];
    let arm_max_r: [f32; 4] = [56_000.0, 48_000.0, 58_000.0, 46_000.0];
    let pitch_b: f32 = 2.18;
    let bar_angle: f32 = 0.47; // ~27°

    // 260 organic OB-associations & H-II star-forming knots scattered along arms + Orion Spur
    let mut clumps: Vec<(f32, f32, f32, f32, bool)> = Vec::with_capacity(260);
    for c in 0..260 {
        let arm = c % 4;
        let r = 8_500.0 + rng.f32().powf(0.82) * (arm_max_r[arm] - 11_000.0);
        let a = arm_offsets[arm] + pitch_b * (r / 8_000.0).ln() + rng.gauss() * 0.28;
        let cx = a.cos() * r;
        let cz = a.sin() * r;
        let cy = rng.gauss() * 480.0;
        let rad = 1_100.0 + rng.f32() * 3_400.0;
        clumps.push((cx, cy, cz, rad, c % 6 == 0));
    }

    let n_core = (count as f32 * 0.16) as usize;
    let n_disk = (count as f32 * 0.28) as usize; // Continuous exponential inter-arm disk (eliminates harsh black stripes!)
    let n_clumps = (count as f32 * 0.12) as usize;
    let n_mag = (count as f32 * 0.025) as usize;
    let n_halo = (count as f32 * 0.075) as usize;
    let n_arms = count - n_core - n_disk - n_clumps - n_mag - n_halo;

    // 1. Warm Golden Triaxial Galactic Bulge & Central Bar (27° tilt)
    for _ in 0..n_core {
        let u = rng.f32().powf(1.55);
        let bx = rng.gauss() * 9_800.0 * (0.25 + 0.75 * u);
        let bz = rng.gauss() * 4_200.0 * (0.25 + 0.75 * u);
        let x = bx * bar_angle.cos() - bz * bar_angle.sin();
        let z = bx * bar_angle.sin() + bz * bar_angle.cos();
        let r = (x * x + z * z).sqrt();
        let y = rng.gauss() * (2_600.0 * (-r / 9_000.0).exp() + 420.0);
        let base_c = pick_spectral(&mut rng, false);
        let col = [
            base_c[0] * 0.65 + CORE_GOLD[0] * 0.35,
            base_c[1] * 0.65 + CORE_GOLD[1] * 0.35,
            base_c[2] * 0.65 + CORE_GOLD[2] * 0.35,
        ];
        let sz = 0.65 + rng.f32().powf(2.2) * 1.45;
        stars.push(StarVertex { pos: [x, y, z], color: col, size: sz, speed_mult: (26_670.0 / r.max(2_500.0)).min(4.0) });
    }

    // 2. Smooth Exponential Stellar Disk (organic outer feathering — ZERO hard circular cutoff rim!)
    for _ in 0..n_disk {
        let mut r = 3_800.0 - rng.f32().max(1e-4).ln() * 16_500.0;
        if r > 68_000.0 {
            // Re-sample organically instead of clamping onto a hard circular ring!
            r = 6_000.0 + rng.f32().powf(1.5) * 52_000.0;
        }
        let a = rng.f32() * std::f32::consts::TAU;
        // Slight natural oval eccentricity + irregular outer edge
        let edge_fade = (1.0 - ((r - 36_000.0).max(0.0) / 34_000.0)).clamp(0.18, 1.0);
        let x = a.cos() * r;
        let z = a.sin() * r;
        let thickness = 1_500.0 * (-r / 22_000.0).exp() + 420.0;
        let y = rng.gauss() * thickness;
        let c = pick_spectral(&mut rng, false);
        let col = [c[0] * 0.68 * edge_fade, c[1] * 0.68 * edge_fade, c[2] * 0.72 * edge_fade];
        let sz = 0.55 + rng.f32().powf(2.4) * 1.15;
        stars.push(StarVertex { pos: [x, y, z], color: col, size: sz, speed_mult: (26_670.0 / r.max(2_500.0)).min(4.0) });
    }

    // 3. Asymmetric Logarithmic Spiral Arms + Dark Inner-Arm Dust Attenuation + S-Warp
    for i in 0..n_arms {
        let arm = i % 4;
        let is_major = arm == 0 || arm == 2;
        let r = 6_800.0 + rng.f32().powf(0.86) * (arm_max_r[arm] - 6_800.0);
        let spread = (if is_major { 0.34 } else { 0.44 }) + (r / 58_000.0) * 0.58;
        let jitter = rng.gauss() * spread;
        let a = arm_offsets[arm] + pitch_b * (r / 8_000.0).ln() + jitter;
        let x = a.cos() * r;
        let z = a.sin() * r;
        let warp = if r > 32_000.0 {
            ((r - 32_000.0) / 28_000.0).powf(1.6) * 2_200.0 * (a - 0.6).sin()
        } else {
            0.0
        };
        let thickness = 1_250.0 * (-r / 20_000.0).exp() + 340.0;
        let y = warp + rng.gauss() * thickness;
        // Subtle warm-sepia dust lane on inner edge of spiral arm (jitter < -0.15)
        let mut col = if i % 48 == 0 { H2_ROSE } else { pick_spectral(&mut rng, i % 3 != 0) };
        if jitter < -0.12 && jitter > -0.36 {
            col = [col[0] * 0.52, col[1] * 0.40, col[2] * 0.34];
        } else if !is_major {
            col = [col[0] * 0.80, col[1] * 0.80, col[2] * 0.85];
        }
        let sz = 0.60 + rng.f32().powf(2.4) * 1.75;
        stars.push(StarVertex { pos: [x, y, z], color: col, size: sz, speed_mult: (26_670.0 / r.max(2_500.0)).min(4.0) });
    }

    // 4. Clumpy OB-Associations & H-II Star-Forming Regions
    for i in 0..n_clumps {
        let (cx, cy, cz, rad, is_h2) = clumps[i % clumps.len()];
        let cr = rng.f32().powf(1.4) * rad;
        let th = rng.f32() * std::f32::consts::TAU;
        let ph = rng.signed().acos();
        let x = cx + cr * ph.sin() * th.cos();
        let y = cy + cr * ph.cos() * 0.30;
        let z = cz + cr * ph.sin() * th.sin();
        let r = (x * x + z * z).sqrt();
        let col = if is_h2 && i % 3 == 0 { H2_ROSE } else { pick_spectral(&mut rng, true) };
        stars.push(StarVertex { pos: [x, y, z], color: col, size: 0.72 + rng.f32().powf(2.0) * 1.45, speed_mult: (26_670.0 / r.max(2_500.0)).min(4.0) });
    }

    // 5. Stellar Halo + Deep Background Stars
    for _ in 0..n_halo {
        let r = 12_000.0 + rng.f32().powf(1.2) * 135_000.0;
        let th = rng.f32() * std::f32::consts::TAU;
        let ph = rng.signed().acos();
        let x = r * ph.sin() * th.cos();
        let y = r * ph.cos() * 0.65;
        let z = r * ph.sin() * th.sin();
        let c = pick_spectral(&mut rng, false);
        let col = [c[0] * 0.78, c[1] * 0.80, c[2] * 0.86];
        stars.push(StarVertex { pos: [x, y, z], color: col, size: 0.65 + rng.f32().powf(2.2) * 1.15, speed_mult: 0.15 });
    }

    // 6. Delicate Irregular Large & Small Magellanic Clouds (natural wispy bars, NOT white snowballs!)
    let lmc_c = [-32_000.0f32, -36_000.0, 58_000.0];
    let smc_c = [-14_000.0f32, -44_000.0, 72_000.0];
    for i in 0..n_mag {
        let is_lmc = i < (n_mag * 2 / 3);
        let (c, max_r) = if is_lmc { (lmc_c, 13_500.0) } else { (smc_c, 7_800.0) };
        let x = c[0] + rng.gauss() * max_r * 0.45;
        let y = c[1] + rng.gauss() * max_r * 0.16;
        let z = c[2] + rng.gauss() * max_r * 0.30;
        let base_c = if is_lmc && i % 14 == 0 { H2_ROSE } else { pick_spectral(&mut rng, true) };
        let col = [base_c[0] * 0.62, base_c[1] * 0.66, base_c[2] * 0.74];
        stars.push(StarVertex { pos: [x, y, z], color: col, size: 0.58 + rng.f32().powf(2.2) * 1.05, speed_mult: 0.0 });
    }

    stars
}

/// Generate 3,600 Solar System Asteroid Belt (1,400) + Kuiper Belt (2,200) particles in Sun-relative light-years!
pub fn generate_solar_belts() -> Vec<StarVertex> {
    let mut rng = Rng(0x501A_4B31_7000_2026);
    let mut pts = Vec::with_capacity(3600);
    let ss_ly = 0.0001_f32;
    // Asteroid Belt (23.5..28.0 visual SS units)
    for _ in 0..1400 {
        let r = (23.5 + rng.f32() * 4.5) * ss_ly;
        let a = rng.f32() * std::f32::consts::TAU;
        let y = rng.signed() * 0.42 * ss_ly;
        pts.push(StarVertex {
            pos: [a.cos() * r, y, a.sin() * r],
            color: [0.62, 0.68, 0.76],
            size: 0.75 + rng.f32() * 0.65,
            speed_mult: 0.50, // used as base alpha in vs_belt
        });
    }
    // Outer Kuiper Belt (67.0..86.0 visual SS units)
    for _ in 0..2200 {
        let r = (67.0 + rng.f32() * 19.0) * ss_ly;
        let a = rng.f32() * std::f32::consts::TAU;
        let y = rng.signed() * 1.45 * ss_ly;
        pts.push(StarVertex {
            pos: [a.cos() * r, y, a.sin() * r],
            color: [0.54, 0.69, 0.84],
            size: 0.85 + rng.f32() * 0.75,
            speed_mult: 0.36,
        });
    }
    pts
}

/// Generate 32,000 Andromeda Galaxy (M31) stars for the Milkomeda (+4.5B yr) merger simulation!
pub fn generate_andromeda(count: usize) -> Vec<StarVertex> {
    let mut rng = Rng(0xA4D8_031A_4500_2026);
    let mut stars = Vec::with_capacity(count);
    let tilt_x: f32 = 0.62; // ~35 deg inclined relative to Milky Way disk
    let tilt_z: f32 = -0.34;
    let (cx, sx) = (tilt_x.cos(), tilt_x.sin());
    let (cz, sz_r) = (tilt_z.cos(), tilt_z.sin());

    for i in 0..count {
        let is_core = i < count / 4;
        let (lx, ly, lz, col) = if is_core {
            let r = rng.f32().powf(1.8) * 14_000.0;
            let a = rng.f32() * std::f32::consts::TAU;
            (a.cos() * r, rng.gauss() * 2_400.0, a.sin() * r, [1.0, 0.88, 0.64])
        } else {
            let arm = i % 2;
            let r = 8_000.0 + rng.f32().powf(0.88) * 66_000.0;
            let a = (arm as f32) * std::f32::consts::PI + 2.35 * (r / 9_000.0).ln() + rng.gauss() * 0.48;
            let c = if i % 36 == 0 { H2_ROSE } else { pick_spectral(&mut rng, true) };
            (a.cos() * r, rng.gauss() * 1_100.0, a.sin() * r, [c[0] * 0.88, c[1] * 0.90, c[2]])
        };
        // Tilt Andromeda in 3D space
        let y1 = ly * cx - lz * sx;
        let z1 = ly * sx + lz * cx;
        let x2 = lx * cz - y1 * sz_r;
        let y2 = lx * sz_r + y1 * cz;
        stars.push(StarVertex {
            pos: [x2, y2, z1],
            color: col,
            size: 0.70 + rng.f32().powf(2.1) * 1.45,
            speed_mult: 0.34, // base alpha for vs_m31
        });
    }
    stars
}
