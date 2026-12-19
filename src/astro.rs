use glam::DVec3;

pub const SOLAR_GAL_R_LY: f64 = 26_670.0;
pub const BASE_ANGLE_J2000: f64 = 1.18;
pub const GALACTIC_YEAR_DAYS: f64 = 225_000_000.0 * 365.25;
pub const J2000_UNIX_SEC: f64 = 946_728_000.0; // 2000-01-01T12:00:00Z

// Visual Solar System radius scale in light-years so zooming from ISS -> Sun -> Milky Way is continuous & silky!
// 1 visual Solar unit = 0.0001 ly (~6.32 AU visually, while HUD/Ruler always reports exact true AU & km!)
pub const SS_UNIT_LY: f64 = 0.0001;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BodyKind {
    GalacticCore,
    Star,
    Planet,
    Dwarf,
    Moon,
    Comet,
    Spacecraft,
    Landmark,
}

#[derive(Clone, Debug)]
pub struct BodyDef {
    pub id: &'static str,
    pub name_vi: &'static str,
    pub name_en: &'static str,
    pub kind: BodyKind,
    pub color: [f32; 3],
    pub vis_radius_ly: f64,
    // Real NASA JPL J2000 elements (for Solar System bodies)
    pub au: f64,
    pub orbit_r_ss: f64,
    pub period_days: f64,
    pub l0_deg: f64,
    pub ecc: f64,
    pub incl_deg: f64,
    pub node_deg: f64,
    pub peri_deg: f64,
    pub parent_idx: Option<usize>,
    pub launch_year: Option<f64>,
    // For Milky Way landmarks: IAU galactic (l, b, dist_ly)
    pub gal_lbd: Option<(f64, f64, f64)>,
    pub summary_vi: &'static str,
    pub summary_en: &'static str,
}

pub fn build_universe_bodies() -> Vec<BodyDef> {
    vec![
        // 0: Sgr A* (Galactic Center)
        BodyDef {
            id: "sgr-a", name_vi: "Hố đen Sgr A* (Lõi Ngân Hà)", name_en: "Sagittarius A* (Galactic Core)",
            kind: BodyKind::GalacticCore, color: [1.0, 0.72, 0.28], vis_radius_ly: 420.0,
            au: 0.0, orbit_r_ss: 0.0, period_days: 0.0, l0_deg: 0.0, ecc: 0.0, incl_deg: 0.0, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: None, launch_year: None, gal_lbd: None,
            summary_vi: "Hố đen siêu khối lượng 4,3 triệu lần Mặt Trời tại tâm Dải Ngân Hà (cách 26.670 năm ánh sáng).",
            summary_en: "4.3 million solar-mass supermassive black hole at the center of the Milky Way (26,670 ly away).",
        },
        // 1: Sun
        BodyDef {
            id: "sun", name_vi: "Mặt Trời (Sun)", name_en: "The Sun (G2V)",
            kind: BodyKind::Star, color: [1.0, 0.86, 0.48], vis_radius_ly: 3.4 * SS_UNIT_LY,
            au: 0.0, orbit_r_ss: 0.0, period_days: 0.0, l0_deg: 0.0, ecc: 0.0, incl_deg: 0.0, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: None, launch_year: None, gal_lbd: None,
            summary_vi: "Sao lùn vàng G2V chiếm 99,86% khối lượng Hệ Mặt Trời, quay quanh Sgr A* với vận tốc 220 km/s.",
            summary_en: "G2V yellow dwarf holding 99.86% of Solar System mass, orbiting Sgr A* at 220 km/s.",
        },
        // 2..9: 8 Planets (Exact NASA JPL J2000 Orbital Elements)
        BodyDef {
            id: "mercury", name_vi: "Sao Thủy (Mercury)", name_en: "Mercury",
            kind: BodyKind::Planet, color: [0.68, 0.69, 0.72], vis_radius_ly: 0.42 * SS_UNIT_LY,
            au: 0.387, orbit_r_ss: 7.5, period_days: 87.969, l0_deg: 252.25, ecc: 0.2056, incl_deg: 7.00, node_deg: 48.33, peri_deg: 77.46,
            parent_idx: Some(1), launch_year: None, gal_lbd: None,
            summary_vi: "0,39 AU · Chu kỳ 88 ngày · Lõi sắt khổng lồ, biên độ nhiệt -180°C đến +430°C.",
            summary_en: "0.39 AU · 88-day orbit · Massive iron core, surface swings from -180°C to +430°C.",
        },
        BodyDef {
            id: "venus", name_vi: "Sao Kim (Venus)", name_en: "Venus",
            kind: BodyKind::Planet, color: [0.91, 0.76, 0.48], vis_radius_ly: 0.72 * SS_UNIT_LY,
            au: 0.723, orbit_r_ss: 11.0, period_days: 224.701, l0_deg: 181.98, ecc: 0.0068, incl_deg: 3.39, node_deg: 76.68, peri_deg: 131.53,
            parent_idx: Some(1), launch_year: None, gal_lbd: None,
            summary_vi: "0,72 AU · Nóng nhất Hệ (465°C) do hiệu ứng nhà kính CO₂ · Tự quay ngược chiều.",
            summary_en: "0.72 AU · Hottest planet (465°C) under dense CO₂ greenhouse · Retrograde spin.",
        },
        BodyDef {
            id: "earth", name_vi: "Trái Đất (Earth)", name_en: "Earth",
            kind: BodyKind::Planet, color: [0.24, 0.56, 0.94], vis_radius_ly: 0.80 * SS_UNIT_LY,
            au: 1.000, orbit_r_ss: 15.5, period_days: 365.256, l0_deg: 100.46, ecc: 0.0167, incl_deg: 0.00, node_deg: 0.00, peri_deg: 102.94,
            parent_idx: Some(1), launch_year: None, gal_lbd: None,
            summary_vi: "1,00 AU · Pale Blue Dot · Hành tinh sự sống duy nhất được biết, nghiêng trục 23,44°.",
            summary_en: "1.00 AU · Pale Blue Dot · Only known world with liquid oceans and life, 23.44° axial tilt.",
        },
        BodyDef {
            id: "mars", name_vi: "Sao Hỏa (Mars)", name_en: "Mars",
            kind: BodyKind::Planet, color: [0.86, 0.39, 0.25], vis_radius_ly: 0.56 * SS_UNIT_LY,
            au: 1.524, orbit_r_ss: 20.5, period_days: 686.980, l0_deg: 355.45, ecc: 0.0934, incl_deg: 1.85, node_deg: 49.58, peri_deg: 336.04,
            parent_idx: Some(1), launch_year: None, gal_lbd: None,
            summary_vi: "1,52 AU · Hành tinh Đỏ · Núi lửa Olympus Mons cao 21,9 km & hẻm núi Valles Marineris.",
            summary_en: "1.52 AU · The Red Planet · Olympus Mons (21.9 km) & Valles Marineris canyon.",
        },
        BodyDef {
            id: "jupiter", name_vi: "Sao Mộc (Jupiter)", name_en: "Jupiter",
            kind: BodyKind::Planet, color: [0.85, 0.67, 0.48], vis_radius_ly: 2.10 * SS_UNIT_LY,
            au: 5.204, orbit_r_ss: 31.5, period_days: 4332.59, l0_deg: 34.40, ecc: 0.0489, incl_deg: 1.30, node_deg: 100.56, peri_deg: 14.75,
            parent_idx: Some(1), launch_year: None, gal_lbd: None,
            summary_vi: "5,20 AU · Lớn nhất Hệ Mặt Trời (318× khối lượng Trái Đất), sở hữu 95 mặt trăng.",
            summary_en: "5.20 AU · Largest planet (318 Earth masses) with Great Red Spot & 95 moons.",
        },
        BodyDef {
            id: "saturn", name_vi: "Sao Thổ (Saturn)", name_en: "Saturn",
            kind: BodyKind::Planet, color: [0.91, 0.83, 0.62], vis_radius_ly: 1.75 * SS_UNIT_LY,
            au: 9.582, orbit_r_ss: 43.0, period_days: 10759.22, l0_deg: 49.94, ecc: 0.0565, incl_deg: 2.49, node_deg: 113.72, peri_deg: 92.43,
            parent_idx: Some(1), launch_year: None, gal_lbd: None,
            summary_vi: "9,58 AU · Hệ thống vành đai băng đá rộng 282.000 km & 146 mặt trăng (Titan, Enceladus).",
            summary_en: "9.58 AU · Iconic 282,000 km icy ring system & 146 moons (Titan, Enceladus).",
        },
        BodyDef {
            id: "uranus", name_vi: "Sao Thiên Vương (Uranus)", name_en: "Uranus",
            kind: BodyKind::Planet, color: [0.46, 0.87, 0.94], vis_radius_ly: 1.15 * SS_UNIT_LY,
            au: 19.20, orbit_r_ss: 54.0, period_days: 30688.5, l0_deg: 313.23, ecc: 0.0457, incl_deg: 0.77, node_deg: 74.23, peri_deg: 170.96,
            parent_idx: Some(1), launch_year: None, gal_lbd: None,
            summary_vi: "19,2 AU · Khổng lồ băng lăn ngang (nghiêng trục 97,8°), lạnh nhất Hệ (-224°C).",
            summary_en: "19.2 AU · Ice giant rolling on its side (97.8° tilt), coldest planet (-224°C).",
        },
        BodyDef {
            id: "neptune", name_vi: "Sao Hải Vương (Neptune)", name_en: "Neptune",
            kind: BodyKind::Planet, color: [0.24, 0.48, 0.96], vis_radius_ly: 1.12 * SS_UNIT_LY,
            au: 30.05, orbit_r_ss: 64.0, period_days: 60182.0, l0_deg: 304.88, ecc: 0.0113, incl_deg: 1.77, node_deg: 131.72, peri_deg: 44.97,
            parent_idx: Some(1), launch_year: None, gal_lbd: None,
            summary_vi: "30,1 AU · Tìm thấy bằng toán học năm 1846 · Gió siêu thanh 2.100 km/h.",
            summary_en: "30.1 AU · Discovered by math in 1846 · Supersonic 2,100 km/h winds.",
        },
        // 10: Pluto
        BodyDef {
            id: "pluto", name_vi: "Sao Diêm Vương (Pluto)", name_en: "Pluto",
            kind: BodyKind::Dwarf, color: [0.84, 0.76, 0.68], vis_radius_ly: 0.36 * SS_UNIT_LY,
            au: 39.48, orbit_r_ss: 74.0, period_days: 90560.0, l0_deg: 238.93, ecc: 0.2488, incl_deg: 17.16, node_deg: 110.30, peri_deg: 224.07,
            parent_idx: Some(1), launch_year: None, gal_lbd: None,
            summary_vi: "39,5 AU · Vua Vành đai Kuiper với đồng bằng băng nitơ hình trái tim Tombaugh Regio.",
            summary_en: "39.5 AU · King of the Kuiper Belt with heart-shaped nitrogen glacier Tombaugh Regio.",
        },
        // 11: Halley's Comet (true 162.26° retrograde!)
        BodyDef {
            id: "halley", name_vi: "Sao chổi Halley (1P)", name_en: "Halley's Comet (1P)",
            kind: BodyKind::Comet, color: [0.64, 0.84, 1.0], vis_radius_ly: 0.30 * SS_UNIT_LY,
            au: 17.83, orbit_r_ss: 42.0, period_days: 27510.0, l0_deg: 236.4, ecc: 0.84, incl_deg: 162.26, node_deg: 58.42, peri_deg: 170.0,
            parent_idx: Some(1), launch_year: None, gal_lbd: None,
            summary_vi: "Chu kỳ 75,3 năm · Quay ngược chiều 162,3° · Cận nhật 1986 & trở lại tháng 7/2061.",
            summary_en: "75.3-year retrograde (162.3°) orbit · Perihelion 1986 & returning July 2061.",
        },
        // 12: Moon (around Earth idx 4)
        BodyDef {
            id: "moon", name_vi: "Mặt Trăng (Moon)", name_en: "The Moon",
            kind: BodyKind::Moon, color: [0.78, 0.79, 0.81], vis_radius_ly: 0.22 * SS_UNIT_LY,
            au: 1.000, orbit_r_ss: 1.70, period_days: 27.321, l0_deg: 0.0, ecc: 0.0549, incl_deg: 5.14, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: Some(4), launch_year: None, gal_lbd: None,
            summary_vi: "384.400 km quanh Trái Đất · Chu kỳ 27,32 ngày · Nơi Apollo 11 đổ bộ năm 1969.",
            summary_en: "384,400 km from Earth · 27.32-day orbit · Apollo 11 landing site (1969).",
        },
        // 13: ISS (51.6° LEO around Earth idx 4, 15.5 orbits/day!)
        BodyDef {
            id: "iss", name_vi: "Trạm Vũ trụ Quốc tế (ISS)", name_en: "International Space Station (ISS)",
            kind: BodyKind::Spacecraft, color: [0.92, 0.72, 0.36], vis_radius_ly: 0.14 * SS_UNIT_LY,
            au: 1.000, orbit_r_ss: 1.06, period_days: 0.0645, l0_deg: 0.0, ecc: 0.0, incl_deg: 51.6, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: Some(4), launch_year: Some(1998.89), gal_lbd: None,
            summary_vi: "Độ cao 408 km · Nghiêng 51,6° · Bay 15,5 vòng quanh Trái Đất mỗi ngày (92,9 phút/vòng).",
            summary_en: "408 km LEO · 51.6° inclination · 15.5 orbits/day (92.9 min/orbit).",
        },
        // 14: JWST (L2 behind Earth)
        BodyDef {
            id: "jwst", name_vi: "Kính James Webb (JWST · L2)", name_en: "James Webb Space Telescope (L2)",
            kind: BodyKind::Spacecraft, color: [1.0, 0.82, 0.30], vis_radius_ly: 0.18 * SS_UNIT_LY,
            au: 1.010, orbit_r_ss: 2.35, period_days: 180.0, l0_deg: 0.0, ecc: 0.0, incl_deg: 0.0, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: Some(4), launch_year: Some(2021.98), gal_lbd: None,
            summary_vi: "Điểm Lagrange L2 (1,5 triệu km sau Trái Đất) · Gương vàng 6,5m nhìn về 13,5 tỷ năm trước.",
            summary_en: "Earth–Sun L2 point (1.5M km) · 6.5m gold mirror peering 13.5 billion years back.",
        },
        // 15: Voyager 1
        BodyDef {
            id: "voyager1", name_vi: "Tàu Voyager 1 (166 AU)", name_en: "Voyager 1 (~166 AU)",
            kind: BodyKind::Spacecraft, color: [1.0, 0.72, 0.19], vis_radius_ly: 0.25 * SS_UNIT_LY,
            au: 166.0, orbit_r_ss: 92.0, period_days: 0.0, l0_deg: 0.0, ecc: 0.0, incl_deg: 35.0, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: Some(1), launch_year: Some(1977.68), gal_lbd: None,
            summary_vi: "Vật thể nhân tạo xa Trái Đất nhất (~166 AU, >24,8 tỷ km), đang bay ra không gian liên sao 3,57 AU/năm.",
            summary_en: "Farthest human-made object (~166 AU, >24.8B km), escaping at 3.57 AU/year.",
        },
        // 16..24: Major Milky Way IAU (l°, b°, dist_ly) Landmarks!
        BodyDef {
            id: "polaris", name_vi: "Polaris (Sao Bắc Đẩu)", name_en: "Polaris (North Star)",
            kind: BodyKind::Landmark, color: [1.0, 0.94, 0.72], vis_radius_ly: 45.0,
            au: 0.0, orbit_r_ss: 0.0, period_days: 0.0, l0_deg: 0.0, ecc: 0.0, incl_deg: 0.0, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: None, launch_year: None, gal_lbd: Some((123.3, 26.5, 433.0)),
            summary_vi: "Cách 433 ly · Hệ 3 sao siêu khổng lồ vàng Cepheid dẫn đường phương Bắc.",
            summary_en: "433 ly · Yellow supergiant Cepheid triple star marking Celestial North.",
        },
        BodyDef {
            id: "orion-nebula", name_vi: "Tinh vân Orion (M42)", name_en: "Orion Nebula (M42)",
            kind: BodyKind::Landmark, color: [0.95, 0.45, 0.65], vis_radius_ly: 120.0,
            au: 0.0, orbit_r_ss: 0.0, period_days: 0.0, l0_deg: 0.0, ecc: 0.0, incl_deg: 0.0, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: None, launch_year: None, gal_lbd: Some((209.0, -19.4, 1344.0)),
            summary_vi: "Cách 1.344 ly · Vườn ươm sao lớn gần Trái Đất nhất, thấy được bằng mắt thường.",
            summary_en: "1,344 ly · Nearest massive star-forming nursery visible to the naked eye.",
        },
        BodyDef {
            id: "crab-nebula", name_vi: "Tinh vân Con Cua (M1 · SN 1054)", name_en: "Crab Nebula (M1 · SN 1054)",
            kind: BodyKind::Landmark, color: [0.55, 0.82, 1.0], vis_radius_ly: 140.0,
            au: 0.0, orbit_r_ss: 0.0, period_days: 0.0, l0_deg: 0.0, ecc: 0.0, incl_deg: 0.0, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: None, launch_year: Some(1054.0), gal_lbd: Some((184.6, -5.8, 6500.0)),
            summary_vi: "Cách 6.500 ly · Tàn tích siêu tân tinh nổ năm 1054 với sao xung quay 30 vòng/giây.",
            summary_en: "6,500 ly · Remnant of the 1054 AD supernova housing a 30 Hz pulsar.",
        },
        BodyDef {
            id: "pillars", name_vi: "Cột Sáng Tạo (M16)", name_en: "Pillars of Creation (M16)",
            kind: BodyKind::Landmark, color: [0.85, 0.62, 0.45], vis_radius_ly: 150.0,
            au: 0.0, orbit_r_ss: 0.0, period_days: 0.0, l0_deg: 0.0, ecc: 0.0, incl_deg: 0.0, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: None, launch_year: None, gal_lbd: Some((16.95, 0.8, 6500.0)),
            summary_vi: "Cách 6.500 ly · Những cột bụi khí khổng lồ cao 4–5 ly trong Tinh vân Đại Bàng.",
            summary_en: "6,500 ly · Iconic 4–5 ly towering star-forming trunks in the Eagle Nebula.",
        },
        BodyDef {
            id: "cygnus-x1", name_vi: "Hố đen Cygnus X-1", name_en: "Cygnus X-1 Black Hole",
            kind: BodyKind::Landmark, color: [0.60, 0.78, 1.0], vis_radius_ly: 150.0,
            au: 0.0, orbit_r_ss: 0.0, period_days: 0.0, l0_deg: 0.0, ecc: 0.0, incl_deg: 0.0, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: None, launch_year: None, gal_lbd: Some((71.3, 3.1, 7200.0)),
            summary_vi: "Cách 7.200 ly · Hố đen khối lượng sao đầu tiên được chứng minh (21,2× Mặt Trời).",
            summary_en: "7,200 ly · First confirmed stellar-mass black hole (21.2 solar masses).",
        },
        BodyDef {
            id: "omega-cen", name_vi: "Cụm sao Omega Centauri", name_en: "Omega Centauri",
            kind: BodyKind::Landmark, color: [0.98, 0.90, 0.72], vis_radius_ly: 260.0,
            au: 0.0, orbit_r_ss: 0.0, period_days: 0.0, l0_deg: 0.0, ecc: 0.0, incl_deg: 0.0, node_deg: 0.0, peri_deg: 0.0,
            parent_idx: None, launch_year: None, gal_lbd: Some((309.1, 15.0, 17090.0)),
            summary_vi: "Cách 17.090 ly · Cụm sao cầu lớn nhất Ngân Hà (~10 triệu ngôi sao cổ đại).",
            summary_en: "17,090 ly · Largest globular cluster in the Milky Way (~10 million ancient stars).",
        },
    ]
}

/// Exact Solar System Galactocentric f64 position (in light-years) at days_since_j2000
pub fn solar_gal_pos(days_since_j2000: f64) -> (DVec3, f64) {
    let gal_angle = (days_since_j2000 / GALACTIC_YEAR_DAYS) * std::f64::consts::TAU;
    let theta = BASE_ANGLE_J2000 + gal_angle;
    (
        DVec3::new(theta.cos() * SOLAR_GAL_R_LY, 65.0, theta.sin() * SOLAR_GAL_R_LY),
        gal_angle,
    )
}

/// Convert IAU Galactic (l°, b°, dist_ly) to exact Galactocentric DVec3 at J2000 + differential galactic rotation
pub fn galactic_to_dvec3(l_deg: f64, b_deg: f64, dist_ly: f64, gal_angle: f64) -> DVec3 {
    let sol_x = SOLAR_GAL_R_LY * BASE_ANGLE_J2000.cos();
    let sol_z = SOLAR_GAL_R_LY * BASE_ANGLE_J2000.sin();
    let u_gc_x = -BASE_ANGLE_J2000.cos();
    let u_gc_z = -BASE_ANGLE_J2000.sin();
    let u_rot_x = -BASE_ANGLE_J2000.sin();
    let u_rot_z = BASE_ANGLE_J2000.cos();

    let l = l_deg.to_radians();
    let b = b_deg.to_radians();
    let cb = b.cos();
    let d_gc = dist_ly * cb * l.cos();
    let d_rot = dist_ly * cb * l.sin();
    let x0 = sol_x + d_gc * u_gc_x + d_rot * u_rot_x;
    let y0 = 65.0 + dist_ly * b.sin();
    let z0 = sol_z + d_gc * u_gc_z + d_rot * u_rot_z;

    // Differential galactic rotation around Sgr A*
    let r = (x0 * x0 + z0 * z0).sqrt().max(500.0);
    let speed_mult = (SOLAR_GAL_R_LY / r).min(4.0);
    let ang = z0.atan2(x0) + gal_angle * speed_mult;
    DVec3::new(ang.cos() * r, y0, ang.sin() * r)
}

/// Full 3D Keplerian orbital position in local Solar System units (1 unit = SS_UNIT_LY)
pub fn kepler_offset_ly(b: &BodyDef, days_since_j2000: f64) -> DVec3 {
    if b.period_days.abs() < 1e-6 {
        return DVec3::ZERO;
    }
    let e = b.ecc;
    let a = b.orbit_r_ss * SS_UNIT_LY;
    let bb = a * (1.0 - e * e).sqrt();
    let mean_lon = (b.l0_deg + (360.0 / b.period_days) * days_since_j2000).to_radians();
    let peri = b.peri_deg.to_radians();
    let node = b.node_deg.to_radians();
    let inc = b.incl_deg.to_radians();
    let arg_peri = peri - node;

    let m = mean_lon - peri;
    let mut ea = m;
    if e > 0.001 {
        for _ in 0..5 {
            ea -= (ea - e * ea.sin() - m) / (1.0 - e * ea.cos());
        }
    }
    let x_orb = a * (ea.cos() - e);
    let y_orb = bb * ea.sin();

    let (cw, sw) = (arg_peri.cos(), arg_peri.sin());
    let (co, so) = (node.cos(), node.sin());
    let (ci, si) = (inc.cos(), inc.sin());

    let x_ecl = (co * cw - so * sw * ci) * x_orb + (-co * sw - so * cw * ci) * y_orb;
    let y_ecl = (so * cw + co * sw * ci) * x_orb + (-so * sw + co * cw * ci) * y_orb;
    let z_ecl = (sw * si) * x_orb + (cw * si) * y_orb;
    DVec3::new(x_ecl, z_ecl, -y_ecl)
}

/// Compute exact f64 Galactocentric positions (in light-years) for all bodies at days_since_j2000
pub fn compute_all_positions(bodies: &[BodyDef], days_since_j2000: f64) -> Vec<(DVec3, bool)> {
    let sim_year = 2000.0 + days_since_j2000 / 365.25;
    let (sun_pos, gal_angle) = solar_gal_pos(days_since_j2000);
    let mut out = vec![(DVec3::ZERO, true); bodies.len()];

    for (i, b) in bodies.iter().enumerate() {
        let exists = b.launch_year.map(|ly| sim_year >= ly).unwrap_or(true);
        let pos = if b.id == "sgr-a" {
            DVec3::ZERO
        } else if b.id == "sun" {
            sun_pos
        } else if let Some((l, bb, d)) = b.gal_lbd {
            galactic_to_dvec3(l, bb, d, gal_angle)
        } else if b.id == "voyager1" {
            let live_au = (166.0 + (sim_year - 2026.97) * 3.57).max(1.0);
            let r_ly = (64.0 + (live_au - 30.0).max(0.0) * 0.35) * SS_UNIT_LY;
            sun_pos + DVec3::new(0.69, 0.34, -0.63).normalize() * r_ly
        } else if b.id == "jwst" {
            let earth_pos = out[4].0;
            let dir = (earth_pos - sun_pos).normalize_or_zero();
            let halo = (days_since_j2000 / 180.0) * std::f64::consts::TAU;
            let perp = DVec3::new(-dir.z, 0.0, dir.x);
            earth_pos + dir * (2.35 * SS_UNIT_LY) + perp * (halo.cos() * 0.4 * SS_UNIT_LY) + DVec3::Y * (halo.sin() * 0.28 * SS_UNIT_LY)
        } else if let Some(pidx) = b.parent_idx {
            let parent_pos = out[pidx].0;
            if pidx == 1 {
                parent_pos + kepler_offset_ly(b, days_since_j2000)
            } else {
                // Moon / ISS orbiting planet around non-rotating anchor
                let m_rad = ((days_since_j2000 / b.period_days) % 1.0) * std::f64::consts::TAU;
                let inc = b.incl_deg.to_radians();
                let r = b.orbit_r_ss * SS_UNIT_LY;
                let x = m_rad.cos() * r;
                let z0 = -m_rad.sin() * r;
                parent_pos + DVec3::new(x, z0 * inc.sin(), z0 * inc.cos())
            }
        } else {
            sun_pos
        };
        out[i] = (pos, exists);
    }
    out
}
