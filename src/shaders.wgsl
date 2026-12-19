// =============================================================================
// SPACE 3D RS — Unified f64 Floating-Origin WGSL Shaders (Metal + WebGL2/WebGPU)
// =============================================================================

struct Uniforms {
    view_proj: mat4x4<f32>,
    cam_right: vec4<f32>,
    cam_up: vec4<f32>,
    cam_pos_gal: vec4<f32>, // Camera position in Galactocentric ly (for star offset)
    sun_rel: vec4<f32>,     // Sun position relative to camera (for planet lighting)
    params: vec4<f32>,      // x: gal_angle, y: time_sec, z: full_bright (0/1), w: cam_dist_ly
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

// -----------------------------------------------------------------------------
// 1. INSTANCED MILKY WAY GPU SPECTRAL STAR SHADER (1.5M stars Metal / 250K WASM)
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

    // Differential galactic rotation around Sgr A* (0,0,0)
    let a = u.params.x * s.speed_mult;
    let ca = cos(a);
    let sa = sin(a);
    let rot_pos = vec3<f32>(
        s.pos.x * ca - s.pos.z * sa,
        s.pos.y,
        s.pos.x * sa + s.pos.z * ca
    );

    // Floating-Origin relative position in light-years
    let rel = rot_pos - u.cam_pos_gal.xyz;
    let dist = max(length(rel), 1.0);
    // Scale billboard angular size cleanly across 10 orders of magnitude!
    let world_sz = s.size * dist * 0.0022;
    let world_pos = rel + (u.cam_right.xyz * corner.x + u.cam_up.xyz * corner.y) * world_sz;

    var out: StarOut;
    out.clip_pos = u.view_proj * vec4<f32>(world_pos, 1.0);
    out.uv = corner;
    out.color = s.color;
    // Fade nearby galaxy stars gracefully when zoomed deep inside the Solar System
    let bright = mix(0.78, 1.15, u.params.z);
    out.alpha = clamp(bright * smoothstep(2.0, 250.0, dist), 0.0, 1.0);
    return out;
}

@fragment
fn fs_star(in: StarOut) -> @location(0) vec4<f32> {
    let d = length(in.uv);
    if (d > 1.0) { discard; }
    let core = pow(1.0 - d, 2.6);
    let col = in.color * (0.75 + 0.55 * core);
    return vec4<f32>(col, core * in.alpha * 0.72);
}

// -----------------------------------------------------------------------------
// 2. ANALYTIC RAYCAST SPHERE-IN-QUAD SHADER FOR SUN, PLANETS, EARTH, SGR A*
//    Zero polygon edges + f64 Floating Origin + Day/Night City Lights!
// -----------------------------------------------------------------------------
struct BodyIn {
    @location(0) rel_pos: vec3<f32>, // Already (body_f64 - cam_f64) as f32!
    @location(1) radius: f32,
    @location(2) color: vec3<f32>,
    @location(3) style_id: f32,      // 0=planet, 1=sun, 2=earth, 3=saturn, 4=sgr_a, 5=glow_landmark
};

struct BodyOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec3<f32>,
    @location(2) style_id: f32,
    @location(3) light_dir: vec3<f32>,
};

fn hash21(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453123);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u2 = f * f * (3.0 - 2.0 * f);
    let a = hash21(i + vec2<f32>(0.0, 0.0));
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u2.x), mix(c, d, u2.x), u2.y);
}

fn fbm2(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 4; i = i + 1) {
        v += amp * noise2(p);
        p *= 2.06;
        amp *= 0.5;
    }
    return v;
}

@vertex
fn vs_body(@builtin(vertex_index) vid: u32, b: BodyIn) -> BodyOut {
    var quad = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>( 1.0, -1.0), vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>( 1.0,  1.0), vec2<f32>(-1.0,  1.0)
    );
    let corner = quad[vid];
    // Expand quad slightly for Sun corona / Saturn rings / Sgr A* accretion ring
    let pad = select(1.15, 2.6, b.style_id > 0.5 && b.style_id != 2.0);
    let r = b.radius * pad;
    let world_pos = b.rel_pos + (u.cam_right.xyz * corner.x + u.cam_up.xyz * corner.y) * r;

    // Transform Sun light direction into camera billboard basis (right, up, -forward)
    let to_sun = normalize(u.sun_rel.xyz - b.rel_pos);
    let cam_fwd = normalize(-b.rel_pos);
    let l_local = vec3<f32>(
        dot(to_sun, u.cam_right.xyz),
        dot(to_sun, u.cam_up.xyz),
        dot(to_sun, cam_fwd)
    );

    var out: BodyOut;
    out.clip_pos = u.view_proj * vec4<f32>(world_pos, 1.0);
    out.uv = corner * pad;
    out.color = b.color;
    out.style_id = b.style_id;
    out.light_dir = normalize(l_local);
    return out;
}

@fragment
fn fs_body(in: BodyOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.uv, in.uv);
    let d = sqrt(r2);
    let sid = i32(in.style_id + 0.5);

    // Style 1: Animated Boiling Plasma Sun + SDO Limb Darkening + Corona
    if (sid == 1) {
        if (d <= 1.0) {
            let z = sqrt(max(1.0 - r2, 0.0));
            let n = vec2<f32>(in.uv.x, in.uv.y) * 5.2 + vec2<f32>(u.params.y * 0.08, -u.params.y * 0.05);
            let g = fbm2(n) * 0.65 + fbm2(n * 2.4 - vec2<f32>(u.params.y * 0.12)) * 0.35;
            let limb = mix(0.45, 1.15, pow(z, 0.45));
            let col = mix(vec3<f32>(0.95, 0.32, 0.04), vec3<f32>(1.0, 0.96, 0.80), smoothstep(0.2, 0.85, g)) * limb;
            return vec4<f32>(col, 1.0);
        }
        let corona = pow(max(1.0 - (d - 1.0) / 1.55, 0.0), 3.0);
        if (corona < 0.01) { discard; }
        return vec4<f32>(vec3<f32>(1.0, 0.68, 0.22), corona * 0.68);
    }

    // Style 4: Sgr A* Supermassive Black Hole + Gargantua Accretion Ring
    if (sid == 4) {
        if (d < 0.52) {
            return vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
        let ring = exp(-pow((d - 0.82) * 3.8, 2.0));
        let glow = pow(max(1.0 - (d - 0.52) / 2.0, 0.0), 2.4);
        let col = mix(vec3<f32>(0.92, 0.44, 0.10), vec3<f32>(1.0, 0.92, 0.72), ring);
        let a = clamp(ring * 0.95 + glow * 0.45, 0.0, 1.0);
        if (a < 0.01) { discard; }
        return vec4<f32>(col, a);
    }

    // Style 5: Soft Observatory Landmark Glow (Nebula / Star / Probe)
    if (sid == 5) {
        if (d > 2.4) { discard; }
        let halo = pow(max(1.0 - d / 2.4, 0.0), 2.8);
        let core = smoothstep(0.65, 0.0, d);
        return vec4<f32>(in.color * (0.85 + core * 0.6), clamp(halo * 0.55 + core * 0.85, 0.0, 1.0));
    }

    // Style 3: Saturn with tilted Cassini-Division Ring!
    if (sid == 3 && d > 1.0) {
        let rx = in.uv.x * 0.94 - in.uv.y * 0.34;
        let ry = (in.uv.x * 0.34 + in.uv.y * 0.94) * 3.2;
        let rd = sqrt(rx * rx + ry * ry);
        if (rd > 1.28 && rd < 2.35) {
            let t = (rd - 1.28) / 1.07;
            let cassini = 1.0 - smoothstep(0.60, 0.63, t) * (1.0 - smoothstep(0.69, 0.72, t));
            let bands = 0.75 + 0.25 * sin(t * 48.0);
            let rcol = vec3<f32>(0.88, 0.80, 0.64) * bands;
            let ra = smoothstep(0.0, 0.08, t) * (1.0 - smoothstep(0.92, 1.0, t)) * cassini * 0.78;
            return vec4<f32>(rcol, ra);
        }
        discard;
    }

    // Analytic Lit 3D Planet Sphere (Earth Day/Night City Lights for Style 2, Procedural Banded/Rocky for Style 0/3)
    if (d > 1.0) {
        // Delicate sunlit atmospheric rim for Earth
        if (sid == 2 && d < 1.14) {
            let rim = pow(1.0 - (d - 1.0) / 0.14, 2.4);
            return vec4<f32>(vec3<f32>(0.32, 0.68, 1.0), rim * 0.45);
        }
        discard;
    }

    let z = sqrt(max(1.0 - r2, 0.0));
    let n3 = vec3<f32>(in.uv.x, in.uv.y, z);
    let ndotl = dot(n3, in.light_dir);
    let diff = smoothstep(-0.08, 0.20, ndotl) * max(ndotl, 0.0);
    let full_b = u.params.z;

    if (sid == 2) {
        // Earth: Procedural Continents, Oceans, Clouds, Golden Twilight & Night City Lights!
        let lon = atan2(n3.x, n3.z) + u.params.y * 0.04;
        let lat = asin(clamp(n3.y, -1.0, 1.0));
        let p = vec2<f32>(lon * 1.6, lat * 2.2);
        let land = fbm2(p + vec2<f32>(2.1, 0.7));
        let clouds = smoothstep(0.56, 0.78, fbm2(p * 2.3 + vec2<f32>(u.params.y * 0.015, 1.2)));
        let ocean = vec3<f32>(0.06, 0.24, 0.56);
        let cont = mix(vec3<f32>(0.16, 0.42, 0.18), vec3<f32>(0.62, 0.54, 0.36), smoothstep(0.54, 0.74, land));
        var surf = mix(ocean, cont, smoothstep(0.49, 0.53, land));
        surf = mix(surf, vec3<f32>(0.94, 0.96, 0.99), clouds * 0.65);

        let twilight = exp(-pow((ndotl + 0.01) * 9.0, 2.0)) * vec3<f32>(0.98, 0.42, 0.14) * 0.24;
        let night_mask = smoothstep(0.06, -0.18, ndotl);
        let cities = smoothstep(0.50, 0.56, land) * pow(noise2(p * 14.0), 4.5) * night_mask;
        let city_glow = vec3<f32>(1.0, 0.76, 0.34) * cities * 2.2;
        let atmo_rim = pow(1.0 - z, 3.0) * smoothstep(-0.1, 0.4, ndotl) * vec3<f32>(0.32, 0.72, 1.0) * 0.55;

        let real_col = surf * (diff * 1.25 + 0.035) + twilight + city_glow + atmo_rim;
        let bright_col = surf * 1.12 + atmo_rim * 0.5;
        return vec4<f32>(mix(real_col, bright_col, full_b), 1.0);
    }

    // Other Planets: realistic subtle bands / surface variation + Sun-facing day/night terminator
    let surf_var = 0.82 + 0.26 * fbm2(vec2<f32>(n3.x * 2.2, n3.y * 7.5));
    let base = in.color * surf_var;
    let real_col = base * (diff * 1.22 + 0.045);
    let bright_col = base * 1.10;
    return vec4<f32>(mix(real_col, bright_col, full_b), 1.0);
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
