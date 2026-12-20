use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct MeshVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4], // rgb = albedo, a = metallic/specular
}

const ORPHAN_ISS_NODES: &[&str] = &[
    "bendedtru1",
    "bendedtru2",
    "bendedtru3",
    "bendedtrus",
    "pCylinder1",
    "pCylinder2",
    "pCylinder8",
];

fn iss_material_color(mat_name: Option<&str>) -> [f32; 4] {
    let name = mat_name.unwrap_or("").to_lowercase();
    if name.contains("lambert7") {
        // 8 giant copper-gold photovoltaic solar array wings
        [0.78, 0.48, 0.16, 0.88]
    } else if name.contains("anisotropic") || name.contains("apollohorns") {
        // Brushed titanium backbone truss & SARJ rotary joints
        [0.74, 0.77, 0.82, 0.86]
    } else if name.contains("soyuz") {
        // Docked Soyuz spacecraft dark olive-green thermal blanket
        [0.24, 0.34, 0.25, 0.45]
    } else if name.contains("blinn4") || name.contains("blinn5") {
        // Crisp white ammonia thermal radiator panels
        [0.92, 0.94, 0.96, 0.35]
    } else if name.contains("blinn1") || name.contains("lambert6") {
        // Gold Kapton MLI foil accents
        [0.88, 0.70, 0.24, 0.90]
    } else if name.contains("blinn3") || name.contains("lambert2") || name.contains("lambert3") {
        // Pressurized habitat modules (Destiny, Harmony, Columbus, Kibo, Zvezda)
        [0.82, 0.85, 0.89, 0.72]
    } else {
        // General aerospace aluminum alloy
        [0.76, 0.79, 0.84, 0.65]
    }
}

/// Parse NASA's official `iss.glb` binary glTF in pure Rust, stripping the 7 detached orphan meshes
/// and assigning authentic copper-gold solar + titanium + white radiator PBR vertex colors.
pub fn parse_iss_glb(bytes: &[u8]) -> Option<Vec<MeshVertex>> {
    let glb = gltf::Glb::from_slice(bytes).ok()?;
    let root: gltf::json::Root = serde_json::from_slice(&glb.json).ok()?;
    let doc = gltf::Document::from_json(root).ok()?;
    let bin = glb.bin.as_deref()?;

    let mut raw: Vec<MeshVertex> = Vec::with_capacity(180_000);

    fn visit_node(
        node: gltf::Node<'_>,
        parent_mat: Mat4,
        bin: &[u8],
        out: &mut Vec<MeshVertex>,
    ) {
        if let Some(name) = node.name() {
            if ORPHAN_ISS_NODES.iter().any(|&o| o == name) {
                return;
            }
        }
        let local = Mat4::from_cols_array_2d(&node.transform().matrix());
        let world = parent_mat * local;
        let norm_mat = world.inverse().transpose();

        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                let reader = prim.reader(|_| Some(bin));
                let positions: Vec<[f32; 3]> = match reader.read_positions() {
                    Some(iter) => iter.collect(),
                    None => continue,
                };
                let normals: Option<Vec<[f32; 3]>> =
                    reader.read_normals().map(|iter| iter.collect());
                let indices: Vec<u32> = match reader.read_indices() {
                    Some(iter) => iter.into_u32().collect(),
                    None => (0..positions.len() as u32).collect(),
                };
                let color = iss_material_color(prim.material().name());

                for tri in indices.chunks_exact(3) {
                    let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    if i0 >= positions.len() || i1 >= positions.len() || i2 >= positions.len() {
                        continue;
                    }
                    let p0 = world.transform_point3(Vec3::from_array(positions[i0]));
                    let p1 = world.transform_point3(Vec3::from_array(positions[i1]));
                    let p2 = world.transform_point3(Vec3::from_array(positions[i2]));
                    let face_n = (p1 - p0).cross(p2 - p0).normalize_or_zero();
                    let get_n = |idx: usize| -> [f32; 3] {
                        if let Some(ref ns) = normals {
                            if idx < ns.len() {
                                let n = norm_mat
                                    .transform_vector3(Vec3::from_array(ns[idx]))
                                    .normalize_or_zero();
                                if n.length_squared() > 0.01 {
                                    return n.to_array();
                                }
                            }
                        }
                        face_n.to_array()
                    };
                    out.push(MeshVertex { pos: p0.to_array(), normal: get_n(i0), color });
                    out.push(MeshVertex { pos: p1.to_array(), normal: get_n(i1), color });
                    out.push(MeshVertex { pos: p2.to_array(), normal: get_n(i2), color });
                }
            }
        }

        for child in node.children() {
            visit_node(child, world, bin, out);
        }
    }

    for scene in doc.scenes() {
        for node in scene.nodes() {
            visit_node(node, Mat4::IDENTITY, bin, &mut raw);
        }
    }

    if raw.is_empty() {
        return None;
    }

    // Center & normalize bounding sphere to radius 1.0
    let mut min_v = Vec3::splat(f32::INFINITY);
    let mut max_v = Vec3::splat(f32::NEG_INFINITY);
    for v in &raw {
        let p = Vec3::from_array(v.pos);
        min_v = min_v.min(p);
        max_v = max_v.max(p);
    }
    let center = (min_v + max_v) * 0.5;
    let half_ext = ((max_v - min_v) * 0.5).max_element().max(1e-5);
    let inv = 1.0 / half_ext;
    for v in &mut raw {
        let p = (Vec3::from_array(v.pos) - center) * inv;
        v.pos = p.to_array();
    }
    Some(raw)
}

fn push_tri(out: &mut Vec<MeshVertex>, a: Vec3, b: Vec3, c: Vec3, color: [f32; 4]) {
    let n = (b - a).cross(c - a).normalize_or_zero().to_array();
    out.push(MeshVertex { pos: a.to_array(), normal: n, color });
    out.push(MeshVertex { pos: b.to_array(), normal: n, color });
    out.push(MeshVertex { pos: c.to_array(), normal: n, color });
}

fn push_quad(out: &mut Vec<MeshVertex>, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: [f32; 4]) {
    push_tri(out, a, b, c, color);
    push_tri(out, a, c, d, color);
}

fn push_box(out: &mut Vec<MeshVertex>, center: Vec3, half: Vec3, color: [f32; 4]) {
    let (x0, x1) = (center.x - half.x, center.x + half.x);
    let (y0, y1) = (center.y - half.y, center.y + half.y);
    let (z0, z1) = (center.z - half.z, center.z + half.z);
    let v = |x, y, z| Vec3::new(x, y, z);
    push_quad(out, v(x0, y0, z1), v(x1, y0, z1), v(x1, y1, z1), v(x0, y1, z1), color); // +Z
    push_quad(out, v(x1, y0, z0), v(x0, y0, z0), v(x0, y1, z0), v(x1, y1, z0), color); // -Z
    push_quad(out, v(x0, y1, z1), v(x1, y1, z1), v(x1, y1, z0), v(x0, y1, z0), color); // +Y
    push_quad(out, v(x0, y0, z0), v(x1, y0, z0), v(x1, y0, z1), v(x0, y0, z1), color); // -Y
    push_quad(out, v(x1, y0, z1), v(x1, y0, z0), v(x1, y1, z0), v(x1, y1, z1), color); // +X
    push_quad(out, v(x0, y0, z0), v(x0, y0, z1), v(x0, y1, z1), v(x0, y1, z0), color); // -X
}

fn push_hex_prism(
    out: &mut Vec<MeshVertex>,
    center: Vec3,
    radius: f32,
    half_thick: f32,
    axis_z: bool,
    front_col: [f32; 4],
    side_col: [f32; 4],
) {
    let mut ring_f = [Vec3::ZERO; 6];
    let mut ring_b = [Vec3::ZERO; 6];
    for i in 0..6 {
        let a = (i as f32) * std::f32::consts::TAU / 6.0 + std::f32::consts::FRAC_PI_6;
        let (ca, sa) = (a.cos() * radius, a.sin() * radius);
        if axis_z {
            ring_f[i] = center + Vec3::new(ca, sa, half_thick);
            ring_b[i] = center + Vec3::new(ca, sa, -half_thick);
        } else {
            ring_f[i] = center + Vec3::new(ca, half_thick, sa);
            ring_b[i] = center + Vec3::new(ca, -half_thick, sa);
        }
    }
    let cf = if axis_z {
        center + Vec3::new(0.0, 0.0, half_thick)
    } else {
        center + Vec3::new(0.0, half_thick, 0.0)
    };
    let cb = if axis_z {
        center - Vec3::new(0.0, 0.0, half_thick)
    } else {
        center - Vec3::new(0.0, half_thick, 0.0)
    };
    for i in 0..6 {
        let j = (i + 1) % 6;
        push_tri(out, cf, ring_f[i], ring_f[j], front_col);
        push_tri(out, cb, ring_b[j], ring_b[i], side_col);
        push_quad(out, ring_b[i], ring_b[j], ring_f[j], ring_f[i], side_col);
    }
}

/// Procedural 3D James Webb Space Telescope (JWST): 5-layer Kapton sunshield + 18 golden hexagonal
/// beryllium primary mirrors + tripod secondary mirror + spacecraft bus.
pub fn build_jwst_mesh() -> Vec<MeshVertex> {
    let mut out = Vec::with_capacity(2048);

    // 1. 5-layer kite-shaped Kapton sunshield (horizontal XZ plane, slight y-stacking)
    for layer in 0..5 {
        let f = layer as f32 / 4.0;
        let y = -0.18 - f * 0.14;
        let s = 1.0 - f * 0.04;
        let col = [
            0.78 - f * 0.04,
            0.62 + f * 0.16,
            0.74 + f * 0.12,
            0.72,
        ];
        let front = Vec3::new(0.0, y, 0.96 * s);
        let back = Vec3::new(0.0, y, -0.88 * s);
        let left = Vec3::new(-0.62 * s, y, -0.08 * s);
        let right = Vec3::new(0.62 * s, y, -0.08 * s);
        let thick = 0.008;
        let off = Vec3::new(0.0, thick, 0.0);
        // Top & bottom kite faces
        push_tri(&mut out, front + off, right + off, left + off, col);
        push_tri(&mut out, back + off, left + off, right + off, col);
        push_tri(&mut out, front - off, left - off, right - off, [0.58, 0.44, 0.56, 0.55]);
        push_tri(&mut out, back - off, right - off, left - off, [0.58, 0.44, 0.56, 0.55]);
    }

    // 2. 18 Gold Beryllium Hexagonal Primary Mirror Segments (2-ring honeycomb facing +Z)
    let gold = [0.96, 0.77, 0.22, 0.96];
    let back_dark = [0.14, 0.16, 0.20, 0.35];
    let r_hex = 0.082_f32;
    let dx = r_hex * 1.78;
    let dy = r_hex * 1.54;
    let mirror_center = Vec3::new(0.0, 0.32, 0.04);
    let coords: &[(i32, i32)] = &[
        // Inner ring (6 hexes around central optical baffle)
        (1, 0), (-1, 0), (0, 1), (-1, 1), (0, -1), (1, -1),
        // Outer ring (12 hexes)
        (2, 0), (-2, 0), (1, 1), (-2, 1), (0, 2), (-1, 2), (-2, 2),
        (-1, -1), (2, -1), (0, -2), (1, -2), (2, -2),
    ];
    for &(q, r) in coords {
        let hx = (q as f32 + (r as f32) * 0.5) * dx;
        let hy = (r as f32) * dy;
        let c = mirror_center + Vec3::new(hx, hy, 0.0);
        push_hex_prism(&mut out, c, r_hex * 0.94, 0.022, true, gold, back_dark);
    }

    // Central dark optical baffle + aft instrument module (ISIM)
    push_box(&mut out, mirror_center + Vec3::new(0.0, 0.0, -0.14), Vec3::new(0.16, 0.16, 0.12), back_dark);
    // Spacecraft bus below sunshield
    push_box(&mut out, Vec3::new(0.0, -0.44, -0.12), Vec3::new(0.22, 0.12, 0.24), [0.76, 0.78, 0.82, 0.70]);

    // 3. Secondary Mirror Tripod & Pod
    let sec_pos = mirror_center + Vec3::new(0.0, 0.0, 0.62);
    push_hex_prism(&mut out, sec_pos, 0.065, 0.028, true, back_dark, gold);
    let strut_col = [0.22, 0.25, 0.30, 0.60];
    let anchors = [
        mirror_center + Vec3::new(0.0, 0.34, 0.02),
        mirror_center + Vec3::new(-0.30, -0.28, 0.02),
        mirror_center + Vec3::new(0.30, -0.28, 0.02),
    ];
    for a in anchors {
        let mid = (a + sec_pos) * 0.5;
        let dir = (sec_pos - a).normalize_or_zero();
        let side = dir.cross(Vec3::Y).normalize_or_zero().max(Vec3::X) * 0.012;
        push_quad(&mut out, a - side, a + side, sec_pos + side, sec_pos - side, strut_col);
        push_quad(&mut out, a + side, a - side, sec_pos - side, sec_pos + side, strut_col);
        let _ = mid;
    }

    out
}

/// Procedural 3D Parker Solar Probe: thick hexagonal white-ceramic/carbon TPS heat shield,
/// gold-wrapped hexagonal bus, cooling radiators, and aft FIELDS magnetometer boom.
pub fn build_parker_mesh() -> Vec<MeshVertex> {
    let mut out = Vec::with_capacity(1024);
    let tps_white = [0.94, 0.95, 0.97, 0.32];
    let tps_carbon = [0.16, 0.18, 0.22, 0.48];
    let bus_gold = [0.88, 0.70, 0.24, 0.88];
    let bus_silver = [0.74, 0.78, 0.84, 0.76];
    let solar_blue = [0.20, 0.34, 0.58, 0.84];

    // 1. Thick Hexagonal Thermal Protection System (TPS) Heat Shield at +Y
    push_hex_prism(&mut out, Vec3::new(0.0, 0.42, 0.0), 0.72, 0.065, false, tps_white, tps_carbon);

    // 2. Hexagonal Spacecraft Bus tucked in the shadow behind TPS
    push_hex_prism(&mut out, Vec3::new(0.0, 0.0, 0.0), 0.36, 0.30, false, bus_silver, bus_gold);

    // 3. Two Retracted Liquid-Cooled Solar Array Wings
    push_box(&mut out, Vec3::new(0.56, -0.14, 0.0), Vec3::new(0.24, 0.018, 0.14), solar_blue);
    push_box(&mut out, Vec3::new(-0.56, -0.14, 0.0), Vec3::new(0.24, 0.018, 0.14), solar_blue);

    // 4. High-Gain Dish Antenna & Aft Magnetometer Boom
    push_hex_prism(&mut out, Vec3::new(0.0, -0.10, 0.42), 0.16, 0.02, true, tps_white, bus_silver);
    push_box(&mut out, Vec3::new(0.0, -0.58, 0.0), Vec3::new(0.025, 0.32, 0.025), bus_silver);
    push_box(&mut out, Vec3::new(0.0, -0.90, 0.0), Vec3::new(0.055, 0.055, 0.055), bus_gold);

    out
}

/// Helper: parabolic dish along +Y (or +Z) with subtle concavity
fn push_dish_y(out: &mut Vec<MeshVertex>, center: Vec3, radius: f32, depth: f32, segs: usize, col_top: [f32; 4], col_bot: [f32; 4]) {
    let hub = center + Vec3::new(0.0, -depth, 0.0);
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
        let m0 = center + Vec3::new(a0.cos() * radius * 0.55, -depth * 0.45, a0.sin() * radius * 0.55);
        let m1 = center + Vec3::new(a1.cos() * radius * 0.55, -depth * 0.45, a1.sin() * radius * 0.55);
        let r0 = center + Vec3::new(a0.cos() * radius, 0.0, a0.sin() * radius);
        let r1 = center + Vec3::new(a1.cos() * radius, 0.0, a1.sin() * radius);
        push_tri(out, hub, m1, m0, col_top);
        push_quad(out, m0, m1, r1, r0, col_top);
        push_tri(out, hub - Vec3::Y * 0.015, m0 - Vec3::Y * 0.015, m1 - Vec3::Y * 0.015, col_bot);
        push_quad(out, m1 - Vec3::Y * 0.015, m0 - Vec3::Y * 0.015, r0 - Vec3::Y * 0.015, r1 - Vec3::Y * 0.015, col_bot);
    }
}

/// Procedural 3D Voyager 1 / 2: 3.7m white parabolic High-Gain Dish, decagonal bus,
/// 3-cylinder RTG nuclear boom, magnetometer boom & golden record!
pub fn build_voyager_mesh() -> Vec<MeshVertex> {
    let mut out = Vec::with_capacity(1024);
    let dish_white = [0.93, 0.94, 0.96, 0.38];
    let dish_back = [0.68, 0.72, 0.78, 0.55];
    let bus_dark = [0.18, 0.20, 0.25, 0.55];
    let gold = [0.92, 0.74, 0.24, 0.92];
    let silver = [0.76, 0.80, 0.86, 0.78];

    // 1. Massive 3.7m High-Gain Parabolic Dish (+Y) + Feed Horn Tripod
    push_dish_y(&mut out, Vec3::new(0.0, 0.34, 0.0), 0.62, 0.16, 12, dish_white, dish_back);
    push_box(&mut out, Vec3::new(0.0, 0.48, 0.0), Vec3::new(0.045, 0.045, 0.045), silver);
    push_box(&mut out, Vec3::new(0.0, 0.34, 0.0), Vec3::new(0.012, 0.16, 0.012), silver);

    // 2. Decagonal/Hexagonal Bus + Golden Record plaque
    push_hex_prism(&mut out, Vec3::new(0.0, -0.02, 0.0), 0.28, 0.14, false, bus_dark, [0.24, 0.26, 0.32, 0.60]);
    push_hex_prism(&mut out, Vec3::new(0.0, -0.02, 0.26), 0.085, 0.012, true, gold, gold);

    // 3. RTG Nuclear Power Boom (-X) with 3 black-finned cylinders
    push_box(&mut out, Vec3::new(-0.46, -0.10, 0.0), Vec3::new(0.28, 0.022, 0.022), silver);
    for k in 0..3 {
        let x = -0.52 - (k as f32) * 0.14;
        push_box(&mut out, Vec3::new(x, -0.10, 0.0), Vec3::new(0.055, 0.055, 0.055), [0.22, 0.22, 0.24, 0.65]);
    }

    // 4. Long Magnetometer Boom (+X) & Twin Plasma Wave Whip Antennas
    push_box(&mut out, Vec3::new(0.56, -0.06, 0.0), Vec3::new(0.42, 0.014, 0.014), gold);
    push_box(&mut out, Vec3::new(0.0, -0.12, -0.52), Vec3::new(0.012, 0.012, 0.36), silver);
    push_box(&mut out, Vec3::new(0.22, -0.26, -0.26), Vec3::new(0.012, 0.24, 0.012), silver);

    out
}

/// Procedural 3D Hubble Space Telescope (also Chandra/TESS/Gaia/Euclid):
/// Gleaming silver optical cylinder, angled aperture door, aft shroud, twin dark-blue solar wings.
pub fn build_hubble_mesh() -> Vec<MeshVertex> {
    let mut out = Vec::with_capacity(1024);
    let silver = [0.82, 0.85, 0.90, 0.86];
    let chrome = [0.64, 0.68, 0.74, 0.88];
    let dark_inner = [0.10, 0.12, 0.16, 0.30];
    let gold = [0.88, 0.72, 0.26, 0.88];
    let solar_blue = [0.16, 0.30, 0.56, 0.86];

    // 1. Main Cylindrical Optical Tube (along Z axis)
    push_hex_prism(&mut out, Vec3::new(0.0, 0.0, 0.18), 0.22, 0.44, true, dark_inner, silver);
    // Aft Equipment Shroud (wider silver-gold section)
    push_hex_prism(&mut out, Vec3::new(0.0, 0.0, -0.34), 0.28, 0.24, true, chrome, chrome);
    push_hex_prism(&mut out, Vec3::new(0.0, 0.0, -0.10), 0.25, 0.04, true, gold, gold);

    // 2. Open Hinged Aperture Door at +Z
    push_box(&mut out, Vec3::new(0.0, 0.24, 0.66), Vec3::new(0.18, 0.018, 0.16), silver);

    // 3. Twin Deep-Blue Photovoltaic Solar Array Wings (+X / -X)
    push_box(&mut out, Vec3::new(0.58, 0.0, -0.05), Vec3::new(0.36, 0.016, 0.14), solar_blue);
    push_box(&mut out, Vec3::new(-0.58, 0.0, -0.05), Vec3::new(0.36, 0.016, 0.14), solar_blue);
    push_box(&mut out, Vec3::new(0.0, 0.0, -0.05), Vec3::new(0.92, 0.012, 0.018), silver);

    // 4. High-Gain Dish Antennas on dorsal/ventral booms
    push_box(&mut out, Vec3::new(0.0, 0.36, -0.22), Vec3::new(0.014, 0.14, 0.014), silver);
    push_dish_y(&mut out, Vec3::new(0.0, 0.52, -0.22), 0.12, 0.03, 8, [0.92, 0.94, 0.96, 0.4], chrome);

    out
}

/// Procedural 3D Juno / 3-Wing Deep-Space Probe (Juno, Europa Clipper, JUICE, Lucy, Psyche, BepiColombo):
/// Hexagonal gold-wrapped bus + 3 massive radial solar array wings at 120° + white HGA dish.
pub fn build_juno_mesh() -> Vec<MeshVertex> {
    let mut out = Vec::with_capacity(1024);
    let bus_gold = [0.90, 0.72, 0.24, 0.90];
    let bus_dark = [0.22, 0.25, 0.30, 0.55];
    let wing_blue = [0.18, 0.32, 0.58, 0.85];
    let wing_frame = [0.74, 0.78, 0.84, 0.76];
    let dish_white = [0.94, 0.95, 0.97, 0.36];

    // 1. Central Hexagonal Bus & White High-Gain Dish (+Y)
    push_hex_prism(&mut out, Vec3::new(0.0, 0.0, 0.0), 0.24, 0.16, false, bus_dark, bus_gold);
    push_dish_y(&mut out, Vec3::new(0.0, 0.26, 0.0), 0.22, 0.06, 10, dish_white, wing_frame);

    // 2. Three Giant Radial Solar Wings at 0°, 120°, 240°
    for i in 0..3 {
        let a = (i as f32) * std::f32::consts::TAU / 3.0;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::new(-a.sin(), 0.0, a.cos()) * 0.11;
        let inner = dir * 0.24;
        let outer = dir * 0.96;
        let top = Vec3::Y * 0.015;
        push_quad(&mut out, inner - side + top, outer - side + top, outer + side + top, inner + side + top, wing_blue);
        push_quad(&mut out, inner + side - top, outer + side - top, outer - side - top, inner - side - top, wing_frame);
        // Side edges
        push_quad(&mut out, inner - side - top, outer - side - top, outer - side + top, inner - side + top, wing_frame);
        push_quad(&mut out, inner + side + top, outer + side + top, outer + side - top, inner + side - top, wing_frame);
    }

    out
}

/// Procedural 3D Pioneer 10/11 & New Horizons:
/// Large white parabolic dish + gold hexagonal/triangular bus + dual RTG booms.
pub fn build_pioneer_mesh() -> Vec<MeshVertex> {
    let mut out = Vec::with_capacity(1024);
    let dish_white = [0.94, 0.95, 0.96, 0.36];
    let dish_back = [0.70, 0.74, 0.80, 0.55];
    let gold = [0.92, 0.74, 0.22, 0.92];
    let silver = [0.76, 0.80, 0.86, 0.78];

    // 1. Large Parabolic High-Gain Dish (+Y)
    push_dish_y(&mut out, Vec3::new(0.0, 0.28, 0.0), 0.66, 0.17, 12, dish_white, dish_back);
    push_box(&mut out, Vec3::new(0.0, 0.42, 0.0), Vec3::new(0.04, 0.04, 0.04), gold);

    // 2. Gold-Wrapped Thermal Bus
    push_hex_prism(&mut out, Vec3::new(0.0, -0.06, 0.0), 0.30, 0.14, false, gold, [0.80, 0.62, 0.18, 0.88]);

    // 3. Dual RTG Booms & Aft Magnetometer Boom
    push_box(&mut out, Vec3::new(0.54, -0.08, 0.0), Vec3::new(0.32, 0.018, 0.018), silver);
    push_box(&mut out, Vec3::new(0.84, -0.08, 0.0), Vec3::new(0.08, 0.05, 0.05), [0.22, 0.24, 0.28, 0.6]);
    push_box(&mut out, Vec3::new(-0.54, -0.08, 0.0), Vec3::new(0.32, 0.018, 0.018), silver);
    push_box(&mut out, Vec3::new(-0.84, -0.08, 0.0), Vec3::new(0.08, 0.05, 0.05), [0.22, 0.24, 0.28, 0.6]);

    out
}

/// Procedural 3D Tiangong Orbital Station (also LRO, MRO, SOHO):
/// T-shaped white pressurized core + twin lab modules + 4 large blue-gold solar arrays.
pub fn build_tiangong_mesh() -> Vec<MeshVertex> {
    let mut out = Vec::with_capacity(1024);
    let white = [0.92, 0.94, 0.96, 0.55];
    let silver = [0.76, 0.80, 0.86, 0.78];
    let solar = [0.18, 0.34, 0.62, 0.88];
    let gold = [0.88, 0.70, 0.24, 0.88];

    // 1. Tianhe Core Module (Z axis) + Wentian/Mengtian Lab Modules (X axis)
    push_hex_prism(&mut out, Vec3::new(0.0, 0.0, 0.0), 0.11, 0.48, true, silver, white);
    push_box(&mut out, Vec3::new(0.0, 0.0, 0.18), Vec3::new(0.56, 0.09, 0.09), white);
    push_box(&mut out, Vec3::new(0.0, 0.0, 0.18), Vec3::new(0.14, 0.12, 0.12), gold);

    // 2. Four Large Flexible Solar Wings at lab module tips
    for sx in [-0.62_f32, 0.62_f32] {
        push_box(&mut out, Vec3::new(sx, 0.34, 0.18), Vec3::new(0.14, 0.28, 0.012), solar);
        push_box(&mut out, Vec3::new(sx, -0.34, 0.18), Vec3::new(0.14, 0.28, 0.012), solar);
    }
    // Core rear solar wings
    push_box(&mut out, Vec3::new(0.28, 0.0, -0.32), Vec3::new(0.18, 0.012, 0.09), solar);
    push_box(&mut out, Vec3::new(-0.28, 0.0, -0.32), Vec3::new(0.18, 0.012, 0.09), solar);

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacecraft_meshes_parse_and_normalize() {
        let iss = parse_iss_glb(include_bytes!("../assets/iss.glb"))
            .expect("NASA iss.glb must parse cleanly");
        assert!(iss.len() > 50_000 && iss.len() % 3 == 0);
        for v in &iss {
            assert!(v.pos.iter().all(|c| c.is_finite() && c.abs() <= 1.01));
            assert!(v.normal.iter().all(|c| c.is_finite()));
        }
        for (name, m) in [
            ("jwst", build_jwst_mesh()),
            ("parker", build_parker_mesh()),
            ("voyager", build_voyager_mesh()),
            ("hubble", build_hubble_mesh()),
            ("juno", build_juno_mesh()),
            ("pioneer", build_pioneer_mesh()),
            ("tiangong", build_tiangong_mesh()),
        ] {
            assert!(m.len() > 100 && m.len() % 3 == 0, "{name} invalid mesh");
        }
    }
}
