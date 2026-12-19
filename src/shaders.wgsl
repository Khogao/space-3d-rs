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
    // Expand quad for Sun corona, Saturn 3D rings, Sgr A* accretion disk, or Earth atmosphere rim
    let sid = i32(b.style_id + 0.5);
    var pad = 1.12;
    if (sid == 1 || sid == 3 || sid == 4 || sid == 5) {
        pad = 2.65;
    } else if (sid == 2) {
        pad = 1.18;
    }

    // Orthonormal billboard basis facing camera from sphere center
    let bb_fwd = normalize(-b.rel_pos);
    let bb_right = normalize(cross(u.cam_up.xyz, bb_fwd));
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
        let photon_ring = exp(-pow((d - 0.54) * 14.0, 2.0));
        let disk = exp(-pow((d - 0.84) * 3.6, 2.0));
        let doppler = 0.72 + 0.38 * (in.uv.x / max(d, 0.001));
        let glow = pow(max(1.0 - (d - 0.48) / 2.1, 0.0), 2.8);
        let col = mix(vec3<f32>(0.90, 0.36, 0.08), vec3<f32>(1.0, 0.94, 0.78), clamp(photon_ring + disk * 0.6, 0.0, 1.0)) * doppler;
        let a = clamp(photon_ring * 0.95 + disk * 0.85 + glow * 0.38, 0.0, 1.0);
        if (a < 0.008) { discard; }
        return vec4<f32>(aces_tonemap(col * 1.25), a);
    }

    // -------------------------------------------------------------------------
    // STYLE 5: SOFT OBSERVATORY LANDMARK / SPACECRAFT BEACON
    // -------------------------------------------------------------------------
    if (sid == 5) {
        if (d > 2.4) { discard; }
        let halo = pow(max(1.0 - d / 2.4, 0.0), 3.2);
        let core = smoothstep(0.55, 0.0, d);
        let col = mix(in.color, vec3<f32>(1.0, 0.98, 0.92), core * 0.55);
        return vec4<f32>(col, clamp(halo * 0.48 + core * 0.92, 0.0, 1.0));
    }

    // Exact world-space Sun lighting direction for this body
    let l_world = normalize(u.sun_rel.xyz - in.rel_pos);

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
                    let encke = 1.0 - 0.55 * exp(-pow((t - 0.87) * 55.0, 2.0));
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

        // Ocean specular glint (Blinn-Phong where blue channel dominates land)
        let half_v = normalize(l_world + in.bb_fwd);
        let ocean_mask = smoothstep(0.02, 0.14, day_tex.b - day_tex.r) * (1.0 - cloud_tex * 0.75);
        let spec = pow(max(dot(n_world, half_v), 0.0), 36.0) * ocean_mask * max(ndotl, 0.0) * 0.42;

        // Warm golden sunset terminator band
        let twilight = exp(-pow((ndotl + 0.015) * 9.5, 2.0)) * vec3<f32>(1.0, 0.44, 0.14) * 0.24;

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
