// =============================================================================
// SPACE 3D RS — Unified f64 Floating-Origin WGSL Shaders (Metal + WebGL2/WebGPU)
// Real NASA 12-Tile Photographic Atlas + World-Space 3D Raycast Spheres & Rings
// =============================================================================

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;

struct Uniforms {
    view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    cam_pos_gal: vec4<f32>, // Camera position in Galactocentric ly (for star offset)
    sun_rel: vec4<f32>,     // Sun position relative to camera (for planet lighting)
    params: vec4<f32>,      // x: gal_angle, y: time_sec, z: full_bright (0/1), w: cam_dist_ly
    m31_offset: vec4<f32>,  // xyz: Andromeda M31 center relative to camera, w: active (0/1)
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

@group(0) @binding(1)
var t_atlas: texture_2d<f32>;

@group(0) @binding(2)
var s_atlas: sampler;

fn aces_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

// Sample one of the 12 equirectangular tiles in our 4x3 NASA photographic atlas
fn sample_tile(tile_id: i32, u_in: f32, v_in: f32) -> vec3<f32> {
    let col = f32(tile_id % 4);
    let row = f32(tile_id / 4);
    let uu = (col + clamp(fract(u_in), 0.002, 0.998)) * 0.25;
    let vv = (row + clamp(v_in, 0.002, 0.998)) / 3.0;
    return textureSampleLevel(t_atlas, s_atlas, vec2<f32>(uu, vv), 0.0).rgb;
}

// -----------------------------------------------------------------------------
// 1. INSTANCED MILKY WAY GPU SPECTRAL STAR SHADER (1.2M stars Metal / 220K WASM)
// -----------------------------------------------------------------------------
struct StarIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) size: f32,
    @location(3) speed_mult: f32,
};

struct StarOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec3<f32>,
    @location(2) alpha: f32,
};

@vertex
fn vs_star(@builtin(vertex_index) vid: u32, s: StarIn) -> StarOut {
    var quad = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>( 1.0, -1.0), vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>( 1.0,  1.0), vec2<f32>(-1.0,  1.0)
    );
    let corner = quad[vid];

    let a = u.params.x * s.speed_mult;
    let ca = cos(a);
    let sa = sin(a);
    let rot_pos = vec3<f32>(
        s.pos.x * ca - s.pos.z * sa,
        s.pos.y,
        s.pos.x * sa + s.pos.z * ca
    );

    let rel = rot_pos - u.cam_pos_gal.xyz;
    let dist = max(length(rel), 1.0);
    let world_sz = s.size * dist * 0.00105;
    let world_pos = rel + (u.cam_right.xyz * corner.x + u.cam_up.xyz * corner.y) * world_sz;

    var out: StarOut;
    out.clip_pos = u.view_proj * vec4<f32>(world_pos, 1.0);
    out.uv = corner;
    out.color = s.color;
    // Calibrated additive exposure so 220K–1.2M overlapping stars glow organically without blowing out to solid white!
    let bright = mix(0.24, 0.46, u.params.z);
    out.alpha = clamp(bright * smoothstep(2.0, 260.0, dist), 0.0, 1.0);
    return out;
}

@fragment
fn fs_star(in: StarOut) -> @location(0) vec4<f32> {
    let d = length(in.uv);
    if (d > 1.0) { discard; }
    // Crisp photographic Airy-disk star profile (pinprick core + delicate spectral halo)
    let core = exp(-d * d * 11.0);
    let halo = pow(1.0 - d, 3.4) * 0.28;
    let intensity = core * 0.85 + halo;
    let col = mix(in.color, vec3<f32>(1.0, 0.98, 0.94), core * 0.35);
    return vec4<f32>(col, intensity * in.alpha);
}

// Sun-anchored Asteroid Belt & Kuiper Belt particles (zero f64 jitter via u.sun_rel!)
@vertex
fn vs_belt(@builtin(vertex_index) vid: u32, s: StarIn) -> StarOut {
    var quad = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>( 1.0, -1.0), vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>( 1.0,  1.0), vec2<f32>(-1.0,  1.0)
    );
    let corner = quad[vid];
    let rel = u.sun_rel.xyz + s.pos;
    let dist = max(length(rel), 0.0001);
    let world_sz = s.size * dist * 0.0022;
    let world_pos = rel + (u.cam_right.xyz * corner.x + u.cam_up.xyz * corner.y) * world_sz;

    var out: StarOut;
    out.clip_pos = u.view_proj * vec4<f32>(world_pos, 1.0);
    out.uv = corner;
    out.color = s.color;
    // Fade belts out gracefully when zooming past 8 ly into Milky Way
    out.alpha = s.speed_mult * (1.0 - smoothstep(1.5, 8.0, u.params.w));
    return out;
}

// Andromeda Galaxy (M31) Merger Simulation vertex shader
@vertex
fn vs_m31(@builtin(vertex_index) vid: u32, s: StarIn) -> StarOut {
    var quad = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>( 1.0, -1.0), vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>( 1.0,  1.0), vec2<f32>(-1.0,  1.0)
    );
    let corner = quad[vid];
    let rel = u.m31_offset.xyz + s.pos;
    let dist = max(length(rel), 1.0);
    let world_sz = s.size * dist * 0.0011;
    let world_pos = rel + (u.cam_right.xyz * corner.x + u.cam_up.xyz * corner.y) * world_sz;

    var out: StarOut;
    out.clip_pos = u.view_proj * vec4<f32>(world_pos, 1.0);
    out.uv = corner;
    out.color = s.color;
    out.alpha = s.speed_mult * u.m31_offset.w;
    return out;
}

// -----------------------------------------------------------------------------
// 2. WORLD-SPACE ANALYTIC RAYCAST SPHERE + 3D SATURN RINGS + NASA ATLAS SHADER
// -----------------------------------------------------------------------------
struct BodyIn {
    @location(0) rel_pos: vec3<f32>, // Already (body_f64 - cam_f64) as f32!
    @location(1) radius: f32,
    @location(2) color: vec3<f32>,
    @location(3) style_id: f32,      // 0=planet, 1=sun, 2=earth, 3=saturn, 4=sgr_a, 5=glow_landmark
    @location(4) extra: vec4<f32>,   // x: tex_id, y: spin_rad, z: tilt_rad, w: atmo_strength
};

struct BodyOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec3<f32>,
    @location(2) style_id: f32,
    @location(3) extra: vec4<f32>,
    @location(4) rel_pos: vec3<f32>,
    @location(5) radius: f32,
    @location(6) bb_right: vec3<f32>,
    @location(7) bb_up: vec3<f32>,
    @location(8) bb_fwd: vec3<f32>,
};

@vertex
fn vs_body(@builtin(vertex_index) vid: u32, b: BodyIn) -> BodyOut {
    var quad = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>( 1.0, -1.0), vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>( 1.0,  1.0), vec2<f32>(-1.0,  1.0)
    );
    let corner = quad[vid];
    // Expand quad for Sun corona, Saturn 3D rings, Sgr A*, Nebulae, Stars, Clusters, Spacecraft
    let sid = i32(b.style_id + 0.5);
    var pad = 1.12;
    if (sid == 1 || sid == 3 || sid == 4 || sid >= 5) {
        pad = 2.65;
    } else if (sid == 2) {
        pad = 1.18;
    }

    // Safe orthonormal billboard basis facing camera from sphere center (zero-length guarded!)
    let neg_rel = -b.rel_pos;
    let bb_fwd = select(vec3<f32>(0.0, 0.0, 1.0), normalize(neg_rel), dot(neg_rel, neg_rel) > 1e-12);
    let r_raw = cross(u.cam_up.xyz, bb_fwd);
    let bb_right = select(u.cam_right.xyz, normalize(r_raw), dot(r_raw, r_raw) > 1e-6);
    let bb_up = cross(bb_fwd, bb_right);

    let r = b.radius * pad;
    let world_pos = b.rel_pos + (bb_right * corner.x + bb_up * corner.y) * r;

    var out: BodyOut;
    out.clip_pos = u.view_proj * vec4<f32>(world_pos, 1.0);
    out.uv = corner * pad;
    out.color = b.color;
    out.style_id = b.style_id;
    out.extra = b.extra;
    out.rel_pos = b.rel_pos;
    out.radius = b.radius;
    out.bb_right = bb_right;
    out.bb_up = bb_up;
    out.bb_fwd = bb_fwd;
    return out;
}

fn world_normal_to_uv(n_world: vec3<f32>, spin_rad: f32, tilt_rad: f32) -> vec2<f32> {
    // Undo axial tilt around X axis so poles align with equirectangular Y
    let ct = cos(-tilt_rad);
    let st = sin(-tilt_rad);
    let nt = vec3<f32>(
        n_world.x,
        n_world.y * ct - n_world.z * st,
        n_world.y * st + n_world.z * ct
    );
    // Undo sidereal spin around Y axis
    let cs = cos(-spin_rad);
    let ss = sin(-spin_rad);
    let nr = vec3<f32>(
        nt.x * cs + nt.z * ss,
        nt.y,
        -nt.x * ss + nt.z * cs
    );
    let u_eq = 0.5 + atan2(-nr.z, nr.x) / TAU;
    let v_eq = 0.5 - asin(clamp(nr.y, -1.0, 1.0)) / PI;
    return vec2<f32>(u_eq, v_eq);
}

fn hash21(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453123);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u2 = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), u2.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), u2.x),
        u2.y
    );
}

fn fbm4(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var a = 0.5;
    for (var i = 0; i < 4; i = i + 1) {
        v += a * vnoise(p);
        p = p * 2.07 + vec2<f32>(1.7, 9.2);
        a *= 0.5;
    }
    return v;
}

@fragment
fn fs_body(in: BodyOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    let d = sqrt(r2);
    let sid = i32(in.style_id + 0.5);
    let tex_id = i32(in.extra.x + 0.5);
    let spin_rad = in.extra.y;
    let tilt_rad = in.extra.z;
    let atmo_str = in.extra.w;
    let full_b = u.params.z;

    // -------------------------------------------------------------------------
    // STYLE 1: NASA SDO SUN + LIMB DARKENING + SOFT CORONA
    // -------------------------------------------------------------------------
    if (sid == 1) {
        if (d <= 1.0) {
            let z = sqrt(max(1.0 - r2, 0.0));
            let n_world = normalize(in.bb_right * in.uv.x + in.bb_up * in.uv.y + in.bb_fwd * z);
            let uv_eq = world_normal_to_uv(n_world, spin_rad, 0.12);
            let s1 = sample_tile(0, uv_eq.x, uv_eq.y);
            let s2 = sample_tile(0, uv_eq.x + 0.012 * sin(u.params.y * 0.18 + uv_eq.y * 12.0), uv_eq.y);
            let sun_tex = mix(s1, s2, 0.28);
            // Physical SDO limb darkening (hot yellow-white center, deep fiery orange rim)
            let limb = mix(0.42, 1.32, pow(z, 0.48));
            let col = aces_tonemap(sun_tex * limb * 1.45);
            return vec4<f32>(col, 1.0);
        }
        let corona = pow(max(1.0 - (d - 1.0) / 1.60, 0.0), 3.4);
        if (corona < 0.005) { discard; }
        let cor_col = mix(vec3<f32>(1.0, 0.46, 0.10), vec3<f32>(1.0, 0.86, 0.52), corona);
        return vec4<f32>(cor_col, corona * 0.58);
    }

    // -------------------------------------------------------------------------
    // STYLE 4: SGR A* SUPERMASSIVE BLACK HOLE + RELATIVISTIC ACCRETION RING
    // -------------------------------------------------------------------------
    if (sid == 4) {
        if (d < 0.48) {
            return vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
        let pr_v = (d - 0.54) * 14.0;
        let photon_ring = exp(-(pr_v * pr_v));
        let dk_v = (d - 0.84) * 3.6;
        let disk = exp(-(dk_v * dk_v));
        let doppler = 0.72 + 0.38 * (in.uv.x / max(d, 0.001));
        let glow = pow(max(1.0 - (d - 0.48) / 2.1, 0.0), 2.8);
        let col = mix(vec3<f32>(0.90, 0.36, 0.08), vec3<f32>(1.0, 0.94, 0.78), clamp(photon_ring + disk * 0.6, 0.0, 1.0)) * doppler;
        let a = clamp(photon_ring * 0.95 + disk * 0.85 + glow * 0.38, 0.0, 1.0);
        if (a < 0.008) { discard; }
        return vec4<f32>(aces_tonemap(col * 1.25), a);
    }

    // -------------------------------------------------------------------------
    // STYLE 6: VOLUMETRIC FILAMENT NEBULA (Domain-Warped Ionized Gas + Dust + Embedded Stars!)
    // -------------------------------------------------------------------------
    if (sid == 6) {
        if (d > 2.55) { discard; }
        let seed = in.extra.y;
        let q = in.uv * 1.45 + vec2<f32>(seed * 3.7, seed * 1.9);
        let warp = vec2<f32>(fbm4(q), fbm4(q + vec2<f32>(5.2, 1.3)));
        let fil = fbm4(q * 1.35 + warp * 1.65);
        let dust = smoothstep(0.38, 0.72, fbm4(q * 2.2 - warp * 1.1));
        let env = smoothstep(2.55, 0.35, d) * smoothstep(0.24, 0.78, fil);
        // Dual-band emission (H-alpha primary + O-III teal/cyan inner glow)
        let oiii = vec3<f32>(0.24, 0.76, 0.88);
        let gas_col = mix(in.color * 0.85, oiii, smoothstep(0.55, 0.88, fil) * smoothstep(1.6, 0.2, d));
        let darkened = gas_col * mix(0.22, 1.28, dust);
        // Embedded newborn stars twinkling inside the nebula
        let cell = floor((in.uv + vec2<f32>(seed)) * 11.0);
        let local = fract((in.uv + vec2<f32>(seed)) * 11.0) - vec2<f32>(0.5);
        let st_h = hash21(cell);
        var spark = 0.0;
        if (st_h > 0.88 && d < 1.75) {
            spark = exp(-dot(local, local) * 65.0) * smoothstep(1.75, 0.3, d);
        }
        let col = aces_tonemap(darkened * 1.35 + vec3<f32>(0.92, 0.96, 1.0) * spark * 2.2);
        let alpha = clamp(env * 0.78 + spark * 0.9, 0.0, 1.0);
        if (alpha < 0.01) { discard; }
        return vec4<f32>(col, alpha);
    }

    // -------------------------------------------------------------------------
    // STYLE 7: PHOTOSPHERIC STAR / SUPERGIANT WITH OPTICAL DIFFRACTION SPIKES
    // -------------------------------------------------------------------------
    if (sid == 7) {
        if (d > 2.55) { discard; }
        let spike_x = exp(-abs(in.uv.y) * 28.0) * exp(-abs(in.uv.x) * 1.45);
        let spike_y = exp(-abs(in.uv.x) * 28.0) * exp(-abs(in.uv.y) * 1.45);
        let spikes = (spike_x + spike_y) * 0.56;
        if (d <= 0.48) {
            let z = sqrt(max(1.0 - (d / 0.48) * (d / 0.48), 0.0));
            let gran = 0.72 + 0.42 * fbm4(in.uv * 11.0 + vec2<f32>(u.params.y * 0.06, in.extra.y));
            let limb = mix(0.42, 1.18, pow(z, 0.55));
            let core_c = mix(in.color, vec3<f32>(1.0, 0.98, 0.94), pow(z, 2.4) * 0.42);
            return vec4<f32>(aces_tonemap(core_c * gran * limb * 1.05), 1.0);
        }
        let corona = pow(max(1.0 - (d - 0.48) / 1.9, 0.0), 3.4) * 0.58;
        let alpha = clamp(corona + spikes, 0.0, 1.0);
        if (alpha < 0.008) { discard; }
        let col = mix(in.color, vec3<f32>(1.0, 0.98, 0.94), clamp(spikes * 0.72, 0.0, 1.0));
        return vec4<f32>(aces_tonemap(col * 1.15), alpha);
    }

    // -------------------------------------------------------------------------
    // STYLE 8: SPARKLING GLOBULAR / OPEN STAR CLUSTER & SATELLITE GALAXY
    // -------------------------------------------------------------------------
    if (sid == 8) {
        if (d > 2.45) { discard; }
        let seed = in.extra.y;
        let g1 = (in.uv + vec2<f32>(seed * 1.3, seed * 2.7)) * 16.0;
        let c1 = floor(g1);
        let f1 = fract(g1) - vec2<f32>(0.5);
        let h1 = hash21(c1);
        let jitter = vec2<f32>(hash21(c1 + vec2<f32>(11.3, 4.1)) - 0.5, hash21(c1 + vec2<f32>(3.7, 19.2)) - 0.5) * 0.65;
        let density = smoothstep(2.35, 0.15, d);
        var star_pt = 0.0;
        if (h1 > 1.0 - density * 0.72) {
            let sd = length(f1 - jitter);
            star_pt = exp(-sd * sd * 75.0) * (0.6 + 0.6 * hash21(c1 + vec2<f32>(7.1, 2.3)));
        }
        let core_mist = exp(-d * d * 2.8) * 0.42;
        let col = mix(in.color, vec3<f32>(1.0, 0.97, 0.90), clamp(star_pt * 0.8 + core_mist * 0.4, 0.0, 1.0));
        let alpha = clamp(star_pt * 0.95 + core_mist, 0.0, 1.0);
        if (alpha < 0.01) { discard; }
        return vec4<f32>(aces_tonemap(col * 1.3), alpha);
    }

    // -------------------------------------------------------------------------
    // STYLE 9: METALLIC SPACECRAFT / SOLAR-WING TELESCOPE SILHOUETTE
    // -------------------------------------------------------------------------
    if (sid == 9) {
        if (d > 2.2) { discard; }
        // Rotate silhouette slightly for dynamic 3D spacecraft attitude
        let ang = 0.42 + in.extra.y * 0.25;
        let ca = cos(ang);
        let sa = sin(ang);
        let p = vec2<f32>(in.uv.x * ca - in.uv.y * sa, in.uv.x * sa + in.uv.y * ca);
        // Twin solar array wings (dark bronze-blue metallic grid)
        let in_wing = abs(p.x) > 0.34 && abs(p.x) < 1.65 && abs(p.y) < 0.28;
        // Central metallic bus + gold MLI foil
        let in_bus = abs(p.x) <= 0.36 && abs(p.y) < 0.42;
        // High-gain antenna dish at +Y
        let dish_d = length(p - vec2<f32>(0.0, 0.62));
        let in_dish = dish_d < 0.34;
        if (in_bus) {
            let shade = 0.72 + 0.45 * (1.0 - abs(p.x) * 2.0);
            return vec4<f32>(vec3<f32>(0.92, 0.76, 0.38) * shade, 1.0);
        }
        if (in_dish) {
            let rim = 0.78 + 0.32 * (1.0 - dish_d / 0.34);
            return vec4<f32>(vec3<f32>(0.88, 0.91, 0.96) * rim, 1.0);
        }
        if (in_wing) {
            let grid = 0.78 + 0.22 * step(0.14, fract(p.x * 7.0)) * step(0.18, fract(p.y * 6.0));
            return vec4<f32>(vec3<f32>(0.42, 0.34, 0.22) * grid + vec3<f32>(0.10, 0.14, 0.22), 1.0);
        }
        let beacon = exp(-d * d * 4.5) * 0.35;
        if (beacon < 0.01) { discard; }
        return vec4<f32>(in.color, beacon);
    }

    // -------------------------------------------------------------------------
    // STYLE 10: GALACTIC CORE VOLUMETRIC WARM HAZE (2:1 Elliptical Bulge Glow)
    // -------------------------------------------------------------------------
    if (sid == 10) {
        let e = length(vec2<f32>(in.uv.x * 0.48, in.uv.y * 0.92));
        if (e > 1.0) { discard; }
        let g = pow(1.0 - e, 2.4);
        let col = mix(vec3<f32>(1.0, 0.78, 0.46), vec3<f32>(1.0, 0.98, 0.92), pow(1.0 - e, 3.0));
        return vec4<f32>(col, g * 0.36);
    }

    // -------------------------------------------------------------------------
    // STYLE 11: FERMI BUBBLES TRANSLUCENT GAMMA-RAY LOBES
    // -------------------------------------------------------------------------
    if (sid == 11) {
        let e = length(vec2<f32>(in.uv.x * 0.62, in.uv.y * 0.42));
        if (e > 1.0) { discard; }
        let shell = pow(1.0 - e, 1.35) * (0.35 + 0.65 * e);
        return vec4<f32>(vec3<f32>(0.61, 0.42, 0.66), shell * 0.14);
    }

    // -------------------------------------------------------------------------
    // STYLE 5: SOFT OBSERVATORY MARKER (Fallback)
    // -------------------------------------------------------------------------
    if (sid == 5) {
        if (d > 2.4) { discard; }
        let halo = pow(max(1.0 - d / 2.4, 0.0), 3.2);
        let core = smoothstep(0.55, 0.0, d);
        let col = mix(in.color, vec3<f32>(1.0, 0.98, 0.92), core * 0.55);
        return vec4<f32>(col, clamp(halo * 0.48 + core * 0.92, 0.0, 1.0));
    }

    // Exact world-space Sun lighting direction (zero-length guarded!)
    let to_sun_raw = u.sun_rel.xyz - in.rel_pos;
    let l_world = select(vec3<f32>(1.0, 0.0, 0.0), normalize(to_sun_raw), dot(to_sun_raw, to_sun_raw) > 1e-12);

    // -------------------------------------------------------------------------
    // STYLE 3: SATURN WITH TRUE 3D RAY-PLANE INTERSECTED CASSINI RINGS + SHADOW
    // -------------------------------------------------------------------------
    var ring_hit_front = false;
    var ring_hit_back = false;
    var ring_rgba = vec4<f32>(0.0);
    if (sid == 3) {
        let p_quad = in.rel_pos + (in.bb_right * in.uv.x + in.bb_up * in.uv.y) * in.radius;
        let ray_dir = normalize(p_quad);

        // Sphere intersection distance t_sphere (camera is at origin 0,0,0)
        let b_sph = dot(in.rel_pos, ray_dir);
        let c_sph = dot(in.rel_pos, in.rel_pos) - in.radius * in.radius;
        let disc = b_sph * b_sph - c_sph;
        let hit_sph = disc >= 0.0;
        let t_sph = select(1e30, b_sph - sqrt(max(disc, 0.0)), hit_sph);

        // Tilted Saturn equatorial plane (26.73 deg around X)
        let ring_n = normalize(vec3<f32>(0.0, cos(tilt_rad), sin(tilt_rad)));
        let denom = dot(ray_dir, ring_n);
        if (abs(denom) > 0.0005) {
            let t_ring = dot(in.rel_pos, ring_n) / denom;
            if (t_ring > 0.0) {
                let h_local = ray_dir * t_ring - in.rel_pos;
                let rr = length(h_local) / in.radius;
                if (rr > 1.24 && rr < 2.38) {
                    let t = (rr - 1.24) / 1.14;
                    let cassini = 1.0 - smoothstep(0.60, 0.625, t) * (1.0 - smoothstep(0.675, 0.70, t));
                    let en_v = (t - 0.87) * 55.0;
                    let encke = 1.0 - 0.55 * exp(-(en_v * en_v));
                    let fine_bands = 0.76 + 0.16 * sin(t * 58.0) + 0.08 * cos(t * 145.0);
                    let r_tint = mix(vec3<f32>(0.76, 0.69, 0.56), vec3<f32>(0.93, 0.86, 0.72), smoothstep(0.05, 0.52, t));

                    // Real Saturn planet shadow cast onto the rings!
                    let proj = dot(-h_local, l_world);
                    var shadow = 1.0;
                    if (proj > 0.0) {
                        let perp_sq = dot(h_local, h_local) - proj * proj;
                        let r_sq = in.radius * in.radius;
                        shadow = smoothstep(r_sq * 0.94, r_sq * 1.06, perp_sq);
                    }
                    let ring_lit = mix(mix(0.12, 1.15, shadow), 1.05, full_b);
                    let edge_fade = smoothstep(0.0, 0.06, t) * (1.0 - smoothstep(0.93, 1.0, t));
                    let alpha = edge_fade * cassini * encke * 0.86;
                    ring_rgba = vec4<f32>(aces_tonemap(r_tint * fine_bands * ring_lit), alpha);
                    if (t_ring < t_sph) {
                        ring_hit_front = true;
                    } else if (!hit_sph) {
                        ring_hit_back = true;
                    }
                }
            }
        }
    }

    // Outside sphere disk: render Earth atmosphere rim or back half of Saturn's 3D rings
    if (d > 1.0) {
        if (ring_hit_front || ring_hit_back) {
            return ring_rgba;
        }
        if (sid == 2 && d < 1.16) {
            let rim_n = normalize(in.bb_right * (in.uv.x / d) + in.bb_up * (in.uv.y / d));
            let sun_side = smoothstep(-0.22, 0.45, dot(rim_n, l_world));
            let rim = pow(1.0 - (d - 1.0) / 0.16, 2.8) * mix(sun_side, 0.75, full_b);
            if (rim < 0.005) { discard; }
            return vec4<f32>(vec3<f32>(0.28, 0.64, 1.0), rim * 0.55);
        }
        discard;
    }

    // -------------------------------------------------------------------------
    // EXACT 3D WORLD-SPACE SPHERE SURFACE NORMAL + NASA PHOTOGRAPHIC TEXTURE
    // -------------------------------------------------------------------------
    let z = sqrt(max(1.0 - r2, 0.0));
    let n_world = normalize(in.bb_right * in.uv.x + in.bb_up * in.uv.y + in.bb_fwd * z);
    let ndotl = dot(n_world, l_world);
    let diff = smoothstep(-0.08, 0.16, ndotl) * max(ndotl, 0.0);
    let uv_eq = world_normal_to_uv(n_world, spin_rad, tilt_rad);

    var final_rgb = vec3<f32>(0.0);

    if (sid == 2) {
        // EARTH: Real NASA Blue Marble Day + Black Marble Night City Lights + Clouds + Ocean Glint + Rayleigh Rim
        let day_tex = sample_tile(3, uv_eq.x, uv_eq.y);
        let night_tex = sample_tile(4, uv_eq.x, uv_eq.y);
        let cloud_tex = sample_tile(5, uv_eq.x + u.params.y * 0.0012, uv_eq.y).r;

        // Combine day surface + soft sunlit clouds
        let day_with_clouds = mix(day_tex, vec3<f32>(0.96, 0.98, 1.0), cloud_tex * 0.52);

        // Ocean specular glint (zero-length guarded for backlit eclipse angles!)
        let hv_raw = l_world + in.bb_fwd;
        let half_v = select(in.bb_fwd, normalize(hv_raw), dot(hv_raw, hv_raw) > 1e-6);
        let ocean_mask = smoothstep(0.02, 0.14, day_tex.b - day_tex.r) * (1.0 - cloud_tex * 0.75);
        let spec = pow(max(dot(n_world, half_v), 0.0), 36.0) * ocean_mask * max(ndotl, 0.0) * 0.42;

        // Warm golden sunset terminator band (explicit squaring — zero Metal/WebGL2 pow(neg) NaN!)
        let tw_v = (ndotl + 0.015) * 9.5;
        let twilight = exp(-(tw_v * tw_v)) * vec3<f32>(1.0, 0.44, 0.14) * 0.24;

        // Crisp NASA Black Marble city lights on the night hemisphere (masked slightly by thick clouds)
        let night_mask = smoothstep(0.06, -0.16, ndotl);
        let city_glow = night_tex * vec3<f32>(1.45, 1.08, 0.62) * night_mask * (1.0 - cloud_tex * 0.35) * 1.85;

        // Sunlit Rayleigh blue atmospheric Fresnel rim
        let fresnel = pow(1.0 - z, 3.0);
        let atmo_rim = fresnel * smoothstep(-0.12, 0.45, ndotl) * vec3<f32>(0.30, 0.68, 1.0) * 0.68;

        let real_col = day_with_clouds * (diff * 1.55 + 0.025) + vec3<f32>(spec) + twilight + city_glow + atmo_rim;
        let bright_col = day_with_clouds * 1.25 + fresnel * vec3<f32>(0.26, 0.60, 0.95) * 0.35;
        final_rgb = aces_tonemap(mix(real_col, bright_col, full_b));
    } else {
        // ALL OTHER PLANETS & MOON: Real NASA Atlas Texture + World-Space Sun Lighting + Subtle Atmosphere Rim
        var base = in.color;
        if (tex_id >= 0 && tex_id <= 11) {
            base = sample_tile(tex_id, uv_eq.x, uv_eq.y);
        }
        let fresnel = pow(1.0 - z, 3.2);
        let rim = fresnel * smoothstep(-0.1, 0.45, ndotl) * in.color * atmo_str;
        let real_col = base * (diff * 1.48 + 0.032) + rim;
        let bright_col = base * 1.22 + fresnel * in.color * atmo_str * 0.35;
        final_rgb = aces_tonemap(mix(real_col, bright_col, full_b));
    }

    // Blend front half of Saturn's 3D rings cleanly over Saturn's illuminated globe!
    if (ring_hit_front) {
        final_rgb = mix(final_rgb, ring_rgba.rgb, ring_rgba.a);
    }

    return vec4<f32>(final_rgb, 1.0);
}

// -----------------------------------------------------------------------------
// 3. 3D ORBIT LINES & DISTANCE RULER LASER
// -----------------------------------------------------------------------------
struct LineIn {
    @location(0) rel_pos: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct LineOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_line(l: LineIn) -> LineOut {
    var out: LineOut;
    out.clip_pos = u.view_proj * vec4<f32>(l.rel_pos, 1.0);
    out.color = l.color;
    return out;
}

@fragment
fn fs_line(in: LineOut) -> @location(0) vec4<f32> {
    return in.color;
}

// -----------------------------------------------------------------------------
// 4. 3D DEPTH-BUFFERED PBR SPACECRAFT MESH PIPELINE (NASA ISS GLB, JWST, PARKER)
// -----------------------------------------------------------------------------
struct MeshIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>, // rgb = albedo, a = metallic/specular
};

struct MeshInst {
    @location(3) pos_scale: vec4<f32>, // xyz = rel_pos, w = scale
    @location(4) rot: vec4<f32>,       // x = yaw, y = pitch, z = roll
};

struct MeshOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) color: vec4<f32>,
};

fn rot_y_vec(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x * c + v.z * s, v.y, -v.x * s + v.z * c);
}

fn rot_x_vec(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x, v.y * c - v.z * s, v.y * s + v.z * c);
}

@vertex
fn vs_mesh(m: MeshIn, inst: MeshInst) -> MeshOut {
    var out: MeshOut;
    let p_rot = rot_y_vec(rot_x_vec(m.pos, inst.rot.y), inst.rot.x);
    let n_rot = rot_y_vec(rot_x_vec(m.normal, inst.rot.y), inst.rot.x);
    let w_rel = inst.pos_scale.xyz + p_rot * inst.pos_scale.w;
    out.clip_pos = u.view_proj * vec4<f32>(w_rel, 1.0);
    out.world_rel = w_rel;
    out.world_normal = n_rot;
    out.color = m.color;
    return out;
}

@fragment
fn fs_mesh(in: MeshOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let n_len = dot(in.world_normal, in.world_normal);
    var n = select(vec3<f32>(0.0, 1.0, 0.0), normalize(in.world_normal), n_len > 1e-10);
    if (!front) {
        n = -n;
    }

    let to_sun_raw = u.sun_rel.xyz - in.world_rel;
    let l_dir = select(vec3<f32>(1.0, 0.2, 0.0), normalize(to_sun_raw), dot(to_sun_raw, to_sun_raw) > 1e-12);
    let to_cam_raw = -in.world_rel;
    let v_dir = select(vec3<f32>(0.0, 0.0, 1.0), normalize(to_cam_raw), dot(to_cam_raw, to_cam_raw) > 1e-12);

    let ndotl = max(dot(n, l_dir), 0.0);
    let half_raw = l_dir + v_dir;
    let h_dir = select(v_dir, normalize(half_raw), dot(half_raw, half_raw) > 1e-10);
    let ndoth = max(dot(n, h_dir), 0.0);

    let metal = in.color.a;
    let spec_pow = mix(14.0, 56.0, metal);
    let spec = pow(ndoth, spec_pow) * (0.28 + 0.72 * metal) * smoothstep(0.0, 0.15, ndotl);

    // Subtle cool Earth-albedo & starlight fill so the dark side still reads as sculptural 3D
    let earth_fill = max(dot(n, normalize(vec3<f32>(-0.3, -0.8, 0.4))), 0.0) * 0.22;
    let rim = pow(1.0 - max(dot(n, v_dir), 0.0), 2.8) * 0.28;

    let albedo = in.color.rgb;
    var lit: vec3<f32>;
    if (u.params.z > 0.5) {
        lit = albedo * (0.68 + 0.38 * ndotl) + vec3<f32>(1.0, 0.96, 0.88) * spec * 0.65;
    } else {
        lit = albedo * (0.14 + 0.98 * ndotl)
            + albedo * vec3<f32>(0.55, 0.72, 1.0) * earth_fill
            + mix(vec3<f32>(1.0, 0.97, 0.92), albedo, metal * 0.65) * spec * 1.15
            + vec3<f32>(0.68, 0.80, 1.0) * rim;
    }

    return vec4<f32>(aces_tonemap(lit), 1.0);
}
