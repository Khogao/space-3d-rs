use eframe::egui;
use eframe::egui_wgpu;
use glam::DVec3;
use web_time::Instant;

use crate::astro::{
    build_universe_bodies, compute_all_positions, kepler_offset_ly, solar_gal_pos, BodyDef,
    BodyKind, J2000_UNIX_SEC, SOLAR_GAL_R_LY,
};
use crate::galaxy::generate_milky_way;
use crate::renderer::{
    build_camera_matrices, BodyInstance, CosmicGpuResources, CosmicPaintCallback, LineVertex,
    Uniforms,
};

const SPEEDS: &[(f64, &str, &str)] = &[
    (1.0, "1× Thực", "1× Live"),
    (60.0, "1 Phút/s", "1 Min/s"),
    (3600.0, "1 Giờ/s", "1 Hr/s"),
    (86400.0, "1 Ngày/s", "1 Day/s"),
    (604800.0, "1 Tuần/s", "1 Wk/s"),
    (2592000.0, "1 Tháng/s", "1 Mo/s"),
    (31557600.0, "1 Năm/s", "1 Yr/s"),
    (3.15576e10, "1K Năm/s", "1K Yr/s"),
    (3.15576e13, "1M Năm/s", "1M Yr/s"),
    (0.0, "Tạm dừng", "Paused"),
];

pub struct Space3DApp {
    bodies: Vec<BodyDef>,
    selected_idx: usize,
    // Floating-Origin f64 Orbital Camera
    cam_target_ly: DVec3,
    cam_yaw: f64,
    cam_pitch: f64,
    cam_dist_ly: f64,
    desired_dist_ly: f64,
    // Simulation Clock
    sim_unix_sec: f64,
    speed_idx: usize,
    prev_speed_idx: usize,
    last_frame: Instant,
    start_time: Instant,
    fps: f32,
    // Modes & UI
    vi_lang: bool,
    show_orbits: bool,
    full_bright: bool,
    measure_mode: bool,
    measure_a: Option<usize>,
    measure_b: Option<usize>,
    mobile_hud_expanded: bool,
    show_mobile_more: bool,
    show_wiki: bool,
    wiki_tab: u8, // 0=Article Info, 1=80+ POI Index
    wiki_query: String,
    wiki_cat: u8, // 0=All, 1=Solar System, 2=Spacecraft, 3=Milky Way
    star_count: usize,
}

impl Space3DApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Native Metal M1 Pro easily handles 1.2M instanced stars at 120 FPS; WASM/iPhone uses 220K!
        #[cfg(target_arch = "wasm32")]
        let star_count = 220_000;
        #[cfg(not(target_arch = "wasm32"))]
        let star_count = 1_200_000;

        let stars = generate_milky_way(star_count);
        if let Some(render_state) = cc.wgpu_render_state.as_ref() {
            let gpu = CosmicGpuResources::new(
                &render_state.device,
                &render_state.queue,
                render_state.target_format,
                &stars,
            );
            render_state.renderer.write().callback_resources.insert(gpu);
        }

        // Embed full-Vietnamese Be Vietnam Pro TTF directly inside Native & WASM binaries (zero □ tofu boxes on iPhone/macOS!)
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "be_vietnam_pro".to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
                "../assets/BeVietnamPro-Regular.ttf"
            ))),
        );
        if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            prop.insert(0, "be_vietnam_pro".to_owned());
        }
        if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
            mono.insert(0, "be_vietnam_pro".to_owned());
        }
        cc.egui_ctx.set_fonts(fonts);

        // Crisp high-contrast observatory theme (brighter widgets & borders for outdoor iPhone OLED readability)
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = egui::Color32::from_rgba_unmultiplied(16, 20, 28, 236);
        visuals.panel_fill = egui::Color32::from_rgba_unmultiplied(16, 20, 28, 232);
        visuals.override_text_color = Some(egui::Color32::from_rgb(238, 242, 248));
        visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgba_unmultiplied(22, 27, 38, 230);
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 58));
        visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(30, 37, 52, 235);
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgba_unmultiplied(30, 37, 52, 235);
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 72));
        visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(236, 242, 250));
        visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(46, 56, 78, 245);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgba_unmultiplied(46, 56, 78, 245);
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(228, 184, 96));
        visuals.widgets.active.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(64, 52, 28, 245);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgba_unmultiplied(64, 52, 28, 245);
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(236, 192, 102));
        visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(212, 168, 83, 64);
        visuals.selection.stroke = egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(236, 192, 102));
        cc.egui_ctx.set_visuals(visuals);

        let bodies = build_universe_bodies();
        // Start at Dec 2026 Unix time
        let now_unix = 1_797_718_800.0;
        let (sun_pos, _) = solar_gal_pos((now_unix - J2000_UNIX_SEC) / 86400.0);

        Self {
            bodies,
            selected_idx: 1, // Sun (Solar System overview — scroll out to seamlessly see the entire Milky Way!)
            cam_target_ly: sun_pos,
            cam_yaw: 0.72,
            cam_pitch: 0.56,
            cam_dist_ly: 0.0095, // Shows full Solar System; zoom in to ISS (0.00018) or out to Milky Way (95,000)!
            desired_dist_ly: 0.0095,
            sim_unix_sec: now_unix,
            speed_idx: 0,
            prev_speed_idx: 0,
            last_frame: Instant::now(),
            start_time: Instant::now(),
            fps: 60.0,
            vi_lang: true,
            show_orbits: true,
            full_bright: false,
            measure_mode: false,
            measure_a: None,
            measure_b: None,
            mobile_hud_expanded: false,
            show_mobile_more: false,
            show_wiki: false,
            wiki_tab: 0,
            wiki_query: String::new(),
            wiki_cat: 0,
            star_count,
        }
    }

    fn fly_to(&mut self, idx: usize) {
        self.selected_idx = idx;
        let b = &self.bodies[idx];
        self.desired_dist_ly = match b.id {
            "sgr-a" => 78_000.0, // Full Milky Way overview!
            "sun" => 0.0095,     // Full Solar System overview!
            "iss" | "jwst" | "moon" => b.vis_radius_ly * 7.5,
            _ if b.kind == BodyKind::Landmark => (b.vis_radius_ly * 18.0).max(2500.0),
            _ => (b.vis_radius_ly * 5.2).max(0.00025),
        };
    }

    fn format_distance(&self, ly: f64) -> String {
        if ly >= 1.0 {
            format!("{:.1} ly", ly)
        } else {
            let au = ly * 63_241.077;
            if au >= 0.01 {
                format!("{:.3} AU ({:.1}M km)", au, au * 149.6)
            } else {
                format!("{:.0} km", au * 149_597_870.0)
            }
        }
    }
}

impl eframe::App for Space3DApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f64().min(0.1);
        self.last_frame = now;
        if dt > 0.0 {
            self.fps = self.fps * 0.9 + (1.0 / dt as f32) * 0.1;
        }

        // Advance simulation clock
        let time_scale = SPEEDS[self.speed_idx].0;
        self.sim_unix_sec += dt * time_scale;
        let days_since_j2000 = (self.sim_unix_sec - J2000_UNIX_SEC) / 86400.0;
        let sim_year = 2000.0 + days_since_j2000 / 365.25;

        // Keyboard shortcuts (Space, [, ], 0-9, O, B, D, L, Esc)
        ctx.input(|inp| {
            if inp.key_pressed(egui::Key::Space) {
                if self.speed_idx == SPEEDS.len() - 1 {
                    self.speed_idx = self.prev_speed_idx;
                } else {
                    self.prev_speed_idx = self.speed_idx;
                    self.speed_idx = SPEEDS.len() - 1;
                }
            }
            if inp.key_pressed(egui::Key::OpenBracket) || inp.key_pressed(egui::Key::Comma) {
                self.speed_idx = self.speed_idx.saturating_sub(1);
            }
            if inp.key_pressed(egui::Key::CloseBracket) || inp.key_pressed(egui::Key::Period) {
                self.speed_idx = (self.speed_idx + 1).min(SPEEDS.len() - 2);
            }
            if inp.key_pressed(egui::Key::O) { self.show_orbits = !self.show_orbits; }
            if inp.key_pressed(egui::Key::B) { self.full_bright = !self.full_bright; }
            if inp.key_pressed(egui::Key::D) {
                self.measure_mode = !self.measure_mode;
                if !self.measure_mode { self.measure_a = None; self.measure_b = None; }
            }
            if inp.key_pressed(egui::Key::L) { self.vi_lang = !self.vi_lang; }
            if inp.key_pressed(egui::Key::W) { self.show_wiki = !self.show_wiki; }
            if inp.key_pressed(egui::Key::Escape) {
                if self.measure_mode { self.measure_mode = false; self.measure_a = None; self.measure_b = None; }
                else if self.show_wiki { self.show_wiki = false; }
                else { self.fly_to(0); } // Zoom out to full Milky Way!
            }
            if inp.key_pressed(egui::Key::Num0) { self.fly_to(0); } // Milky Way Overview
            if inp.key_pressed(egui::Key::Num1) { self.fly_to(2); } // Mercury
            if inp.key_pressed(egui::Key::Num2) { self.fly_to(3); } // Venus
            if inp.key_pressed(egui::Key::Num3) { self.fly_to(4); } // Earth
            if inp.key_pressed(egui::Key::Num4) { self.fly_to(5); } // Mars
            if inp.key_pressed(egui::Key::Num5) { self.fly_to(6); } // Jupiter
            if inp.key_pressed(egui::Key::Num6) { self.fly_to(7); } // Saturn
            if inp.key_pressed(egui::Key::Num7) { self.fly_to(8); } // Uranus
            if inp.key_pressed(egui::Key::Num8) { self.fly_to(9); } // Neptune
            if inp.key_pressed(egui::Key::Num9) { self.fly_to(1); } // Solar System Overview
        });

        // Compute exact f64 positions of ALL celestial bodies in unified Milky Way space
        let positions = compute_all_positions(&self.bodies, days_since_j2000);
        let (sun_pos, gal_angle) = solar_gal_pos(days_since_j2000);

        // Smoothly follow selected target & animate logarithmic zoom across 10 orders of magnitude!
        let target_pos = positions[self.selected_idx].0;
        let lerp_t = (dt * 7.0).min(1.0);
        self.cam_target_ly = self.cam_target_ly.lerp(target_pos, lerp_t);
        let log_cur = self.cam_dist_ly.ln();
        let log_des = self.desired_dist_ly.ln();
        self.cam_dist_ly = (log_cur + (log_des - log_cur) * (dt * 6.0).min(1.0)).exp();

        let screen_rect = ctx.screen_rect();
        let is_mobile = screen_rect.width() < 760.0;

        // Larger touch targets on iPhone / mobile so taps never miss!
        ctx.style_mut(|s| {
            s.spacing.interact_size.y = if is_mobile { 36.0 } else { 24.0 };
            s.spacing.button_padding = if is_mobile { egui::vec2(10.0, 7.0) } else { egui::vec2(7.0, 4.0) };
        });

        // Full-bleed 3D wgpu Canvas + Touch / Mouse Orbit, Pinch Zoom & Tap-to-Pick 3D Bodies!
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(4, 5, 7)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());

                // Orbit 360° drag (ignore 2-finger pinch so pinch only zooms cleanly on iPhone)
                let multi_touch_active = ui.input(|i| i.multi_touch().is_some());
                if resp.dragged() && !multi_touch_active {
                    let delta = resp.drag_delta();
                    self.cam_yaw -= (delta.x as f64) * 0.0065;
                    self.cam_pitch = (self.cam_pitch + (delta.y as f64) * 0.0065).clamp(-1.52, 1.52);
                }

                // Smooth logarithmic scroll + iPhone 2-finger pinch zoom!
                let (scroll_y, pinch) = ui.input(|i| {
                    let mt_zoom = i.multi_touch().map(|mt| mt.zoom_delta).unwrap_or(1.0);
                    let z = if (mt_zoom - 1.0).abs() > 0.001 { mt_zoom } else { i.zoom_delta() };
                    (i.raw_scroll_delta.y, z)
                });
                if scroll_y.abs() > 0.1 {
                    let factor = (-scroll_y as f64 * 0.0028).exp();
                    self.desired_dist_ly = (self.desired_dist_ly * factor).clamp(0.00004, 240_000.0);
                }
                if (pinch - 1.0).abs() > 0.001 {
                    self.desired_dist_ly = (self.desired_dist_ly / pinch as f64).clamp(0.00004, 240_000.0);
                }

                let aspect = rect.width() / rect.height().max(1.0);
                let (cam_pos, view_proj, cam_right, cam_up) = build_camera_matrices(
                    self.cam_target_ly,
                    self.cam_yaw,
                    self.cam_pitch,
                    self.cam_dist_ly,
                    aspect,
                );

                // Tap / Click 2D-projected 3D body picking (works on both Mouse and iPhone Touch!)
                if resp.clicked() {
                    if let Some(tap_pos) = resp.interact_pointer_pos() {
                        let pick_radius = if is_mobile { 40.0_f32 } else { 28.0_f32 };
                        let mut best: Option<(usize, f32)> = None;
                        for (i, b) in self.bodies.iter().enumerate() {
                            let (pos_ly, exists) = positions[i];
                            if !exists { continue; }
                            if b.parent_idx.is_some() && self.cam_dist_ly > 15.0 { continue; }
                            let rel = (pos_ly - cam_pos).as_vec3();
                            let clip = view_proj * glam::Vec4::new(rel.x, rel.y, rel.z, 1.0);
                            if clip.w > 0.0 {
                                let ndc = clip.truncate() / clip.w;
                                if ndc.z >= 0.0 && ndc.z <= 1.0 {
                                    let sx = rect.left() + (ndc.x * 0.5 + 0.5) * rect.width();
                                    let sy = rect.top() + (0.5 - ndc.y * 0.5) * rect.height();
                                    let d = tap_pos.distance(egui::pos2(sx, sy));
                                    if d <= pick_radius && best.map_or(true, |(_, bd)| d < bd) {
                                        best = Some((i, d));
                                    }
                                }
                            }
                        }
                        if let Some((hit_idx, _)) = best {
                            if self.measure_mode {
                                if self.measure_a.is_none() || self.measure_b.is_some() {
                                    self.measure_a = Some(hit_idx);
                                    self.measure_b = None;
                                } else {
                                    self.measure_b = Some(hit_idx);
                                }
                            } else {
                                self.fly_to(hit_idx);
                            }
                        }
                    }
                }

                // Build floating-origin f32 body instances with real NASA atlas tile IDs, axial tilts & sidereal spins!
                let mut body_insts: Vec<(f64, BodyInstance)> = Vec::with_capacity(self.bodies.len());
                for (i, b) in self.bodies.iter().enumerate() {
                    let (pos_ly, exists) = positions[i];
                    if !exists { continue; }
                    let rel = pos_ly - cam_pos;
                    let dist = rel.length();
                    // Hide microscopic Solar System planets when zoomed far out at galactic scale (> 15 ly)
                    if b.parent_idx.is_some() && self.cam_dist_ly > 15.0 { continue; }
                    let style_id = match b.id {
                        "sun" => 1.0,
                        "earth" => 2.0,
                        "saturn" => 3.0,
                        "sgr-a" | "cygnus-x1" | "gaia-bh1" | "gaia-bh2" | "gaia-bh3"
                        | "v616-mon" | "grs1915" | "ss433" | "gro1655" | "cygnus-x3" => 4.0,
                        _ if b.kind == BodyKind::Spacecraft => 9.0,
                        _ if b.kind == BodyKind::Landmark => {
                            let id = b.id;
                            let nm = b.name_en;
                            if nm.contains("Nebula") || nm.contains("Pillars") || nm.contains("Supernova")
                                || nm.contains("SNR") || nm.contains("Bubble") || nm.contains("Cassiopeia")
                                || nm.contains("Starburst") || nm.contains("Arm") || nm.contains("Spur")
                                || id.contains("neb") || id.contains("snr") || id == "horsehead" || id == "tarantula"
                                || id == "ic443" || id == "sh2-155" || id == "ngc7023" || id == "m78" || id == "m20"
                                || id == "m17" || id == "m27" || id == "m76" || id == "m97" || id == "eskimo"
                                || id == "hourglass" || id == "blinking" || id == "ghost-jup" || id == "ant-neb"
                                || id == "red-rect" || id == "butterfly-neb" || id == "california" || id == "pelican"
                                || id == "north-am" || id == "crescent" || id == "wizard" || id == "pacman"
                                || id == "elephant" || id == "gum-nebula" || id == "witch-head" || id == "running-chk"
                                || id == "statue-lib" || id == "ngc6357" || id == "cat-paw" || id == "ngc2818"
                                || id == "ngc2440" || id == "cas-a" || id == "cas-b" || id == "puppis-a"
                            {
                                6.0 // Volumetric filament nebula!
                            } else if nm.contains("Cluster") || nm.contains("Cloud") || nm.contains("Galaxy")
                                || nm.contains("Messier") || nm.contains("Tucanae") || nm.contains("Centauri")
                                || nm.contains("Stream") || nm.contains("Overdensity") || nm.contains("Wanderer")
                                || nm.contains("Association") || nm.contains("Pleiades") || id == "lmc" || id == "smc"
                                || id == "omega-cen" || id == "arches" || id == "quintuplet" || id == "westerlund1"
                                || id == "westerlund2" || id == "trapezium" || id == "m24"
                            {
                                8.0 // Sparkling star cluster / satellite galaxy!
                            } else {
                                7.0 // Photospheric star / supergiant with diffraction spikes!
                            }
                        }
                        _ => 0.0,
                    };
                    // Map each celestial body to its real NASA photographic tile in planets_atlas.jpg (0..11)
                    let (tex_id, rot_hours, tilt_deg, atmo_str): (f32, f64, f32, f32) = match b.id {
                        "sun"     => (0.0,  609.12,   7.25, 0.0),
                        "mercury" => (1.0, 1407.60,   0.03, 0.0),
                        "venus"   => (2.0,-5832.50, 177.40, 0.45),
                        "earth"   => (3.0,   23.9345,-23.44, 0.68),
                        "moon"    => (6.0,  655.72,   6.68, 0.0),
                        "mars"    => (7.0,   24.6229, 25.19, 0.32),
                        "jupiter" => (8.0,    9.9250,  3.13, 0.25),
                        "saturn"  => (9.0,   10.6560, 26.73, 0.24),
                        "uranus"  => (10.0, -17.2400, 97.77, 0.38),
                        "neptune" => (11.0,  16.1100, 28.32, 0.42),
                        "pluto"   => (6.0, -153.290, 122.50, 0.12),
                        _         => (-1.0,  24.0,     0.0,  0.0),
                    };
                    let spin_rad = if style_id >= 6.0 {
                        // Deterministic per-POI seed for unique procedural nebula filaments / star clusters / craft angle
                        (i as f32) * 1.618_034
                    } else if b.id == "earth" {
                        // Exact real-time UTC subsolar longitude alignment!
                        let utc_sec = self.sim_unix_sec.rem_euclid(86400.0);
                        let utc_hours = utc_sec / 3600.0;
                        let subsolar_lon = (12.0 - utc_hours) * 15.0_f64.to_radians();
                        let sun_dir = (sun_pos - pos_ly).normalize();
                        let sun_az = (-sun_dir.z).atan2(sun_dir.x);
                        (sun_az - subsolar_lon) as f32
                    } else {
                        ((days_since_j2000 * 24.0 / rot_hours).rem_euclid(1.0) * std::f64::consts::TAU) as f32
                    };
                    // Ensure Sun remains visible as a crisp gold beacon when zoomed out in Milky Way!
                    let rad = if b.id == "sun" && self.cam_dist_ly > 20.0 {
                        (self.cam_dist_ly * 0.008).min(380.0) as f32
                    } else {
                        b.vis_radius_ly as f32
                    };
                    body_insts.push((
                        dist,
                        BodyInstance {
                            rel_pos: rel.as_vec3().to_array(),
                            radius: rad,
                            color: b.color,
                            style_id,
                            extra: [tex_id, spin_rad, tilt_deg.to_radians(), atmo_str],
                        },
                    ));
                }
                body_insts.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
                let gpu_bodies: Vec<BodyInstance> = body_insts.into_iter().map(|x| x.1).collect();

                // Build 3D orbit lines (Solar System J2000 ellipses + Milky Way Solar Orbit + Distance Ruler!)
                let mut lines: Vec<LineVertex> = Vec::with_capacity(2048);
                if self.show_orbits {
                    if self.cam_dist_ly < 40.0 {
                        // Planetary J2000 3D ellipses around Sun
                        for (i, b) in self.bodies.iter().enumerate() {
                            if b.parent_idx == Some(1) && b.period_days > 0.0 {
                                let is_sel = i == self.selected_idx;
                                let col = if is_sel {
                                    [0.83, 0.66, 0.33, 0.72]
                                } else {
                                    [1.0, 1.0, 1.0, 0.14]
                                };
                                let segs = 96;
                                for s in 0..segs {
                                    let d0 = (s as f64 / segs as f64) * b.period_days;
                                    let d1 = ((s + 1) as f64 / segs as f64) * b.period_days;
                                    let p0 = (sun_pos + kepler_offset_ly(b, d0) - cam_pos).as_vec3().to_array();
                                    let p1 = (sun_pos + kepler_offset_ly(b, d1) - cam_pos).as_vec3().to_array();
                                    lines.push(LineVertex { rel_pos: p0, color: col });
                                    lines.push(LineVertex { rel_pos: p1, color: col });
                                }
                            }
                        }
                    } else {
                        // Solar System's 26,670-ly Galactic Orbit around Sgr A*
                        let col = [0.83, 0.66, 0.33, 0.35];
                        let segs = 128;
                        for s in 0..segs {
                            let a0 = (s as f64 / segs as f64) * std::f64::consts::TAU;
                            let a1 = ((s + 1) as f64 / segs as f64) * std::f64::consts::TAU;
                            let p0 = (DVec3::new(a0.cos() * SOLAR_GAL_R_LY, 65.0, a0.sin() * SOLAR_GAL_R_LY) - cam_pos).as_vec3().to_array();
                            let p1 = (DVec3::new(a1.cos() * SOLAR_GAL_R_LY, 65.0, a1.sin() * SOLAR_GAL_R_LY) - cam_pos).as_vec3().to_array();
                            lines.push(LineVertex { rel_pos: p0, color: col });
                            lines.push(LineVertex { rel_pos: p1, color: col });
                        }
                    }
                }

                // 3D Distance Ruler Laser (A <-> B)
                if let (Some(ia), Some(ib)) = (self.measure_a, self.measure_b) {
                    let pa = (positions[ia].0 - cam_pos).as_vec3().to_array();
                    let pb = (positions[ib].0 - cam_pos).as_vec3().to_array();
                    lines.push(LineVertex { rel_pos: pa, color: [0.98, 0.84, 0.38, 0.95] });
                    lines.push(LineVertex { rel_pos: pb, color: [0.98, 0.84, 0.38, 0.95] });
                }

                let uniforms = Uniforms {
                    view_proj: view_proj.to_cols_array_2d(),
                    cam_right: [cam_right.x, cam_right.y, cam_right.z, 0.0],
                    cam_up: [cam_up.x, cam_up.y, cam_up.z, 0.0],
                    cam_pos_gal: [cam_pos.x as f32, cam_pos.y as f32, cam_pos.z as f32, 0.0],
                    sun_rel: [(sun_pos.x - cam_pos.x) as f32, (sun_pos.y - cam_pos.y) as f32, (sun_pos.z - cam_pos.z) as f32, 0.0],
                    params: [
                        gal_angle as f32,
                        now.duration_since(self.start_time).as_secs_f32(),
                        if self.full_bright { 1.0 } else { 0.0 },
                        self.cam_dist_ly as f32,
                    ],
                };

                ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                    rect,
                    CosmicPaintCallback {
                        uniforms,
                        bodies: gpu_bodies,
                        lines,
                        draw_stars: true,
                    },
                ));

                // Crisp 3D Floating Observatory Labels (prioritized, capped for clean iPhone 14 Pro Max & Laptop views, clickable!)
                let painter = ui.painter();
                let mut placed_lbls: Vec<egui::Rect> = Vec::with_capacity(24);
                let mut clickable_lbls: Vec<(usize, egui::Rect)> = Vec::with_capacity(24);
                let max_labels = if is_mobile { 13 } else { 22 };
                let font_id = egui::FontId::proportional(if is_mobile { 11.0 } else { 11.5 });
                let in_galactic = self.cam_dist_ly > 15.0;

                // Prioritize: selected target -> Sun/Sgr A*/8 planets -> nearest visible POIs
                let mut cand: Vec<(u8, f64, usize)> = Vec::with_capacity(64);
                for (i, b) in self.bodies.iter().enumerate() {
                    let (pos_ly, exists) = positions[i];
                    if !exists { continue; }
                    if in_galactic && b.parent_idx.is_some() { continue; }
                    if !in_galactic && b.kind == BodyKind::Landmark && i != self.selected_idx { continue; }
                    let prio = if i == self.selected_idx {
                        0
                    } else if b.id == "sun" || b.id == "sgr-a" || b.kind == BodyKind::Planet {
                        1
                    } else if matches!(b.id, "moon" | "iss" | "jwst" | "voyager1" | "halley" | "pluto" | "polaris" | "orion-nebula" | "pillars" | "crab-nebula" | "omega-cen" | "lmc" | "betelgeuse" | "sirius") {
                        2
                    } else {
                        3
                    };
                    cand.push((prio, pos_ly.distance_squared(cam_pos), i));
                }
                cand.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)));

                for (_, _, i) in cand {
                    if placed_lbls.len() >= max_labels { break; }
                    let b = &self.bodies[i];
                    let pos_ly = positions[i].0;
                    let is_sel = i == self.selected_idx;
                    let rel = (pos_ly - cam_pos).as_vec3();
                    let clip = view_proj * glam::Vec4::new(rel.x, rel.y, rel.z, 1.0);
                    if clip.w <= 0.0 { continue; }
                    let ndc = clip.truncate() / clip.w;
                    if ndc.z < 0.0 || ndc.z > 1.0 { continue; }
                    let sx = rect.left() + (ndc.x * 0.5 + 0.5) * rect.width();
                    let sy = rect.top() + (0.5 - ndc.y * 0.5) * rect.height();
                    if sx < rect.left() + 12.0 || sx > rect.right() - 84.0 || sy < rect.top() + 58.0 || sy > rect.bottom() - 88.0 {
                        continue;
                    }
                    let txt = if self.vi_lang { b.name_vi } else { b.name_en };
                    let short_txt = txt.split(" (").next().unwrap_or(txt);
                    let galley = painter.layout_no_wrap(
                        short_txt.to_owned(),
                        font_id.clone(),
                        if is_sel { egui::Color32::from_rgb(245, 200, 106) } else { egui::Color32::from_rgb(232, 238, 245) },
                    );
                    let pos = egui::pos2(sx + 10.0, sy - galley.size().y * 0.5);
                    let pill = egui::Rect::from_min_size(pos - egui::vec2(5.0, 2.0), galley.size() + egui::vec2(10.0, 4.0));
                    if !is_sel && placed_lbls.iter().any(|r| r.intersects(pill.expand(3.0))) {
                        continue;
                    }
                    placed_lbls.push(pill);
                    clickable_lbls.push((i, pill));
                    painter.rect(
                        pill,
                        4.0,
                        egui::Color32::from_rgba_unmultiplied(16, 20, 28, 224),
                        egui::Stroke::new(
                            1.0_f32,
                            if is_sel {
                                egui::Color32::from_rgba_unmultiplied(236, 192, 102, 220)
                            } else {
                                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 92)
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    painter.galley(pos, galley, egui::Color32::WHITE);
                }

                // Single-click directly on any 3D floating label pill selects & flies to that body!
                if resp.clicked() {
                    if let Some(tap_pos) = resp.interact_pointer_pos() {
                        if let Some((hit_idx, _)) = clickable_lbls.iter().find(|(_, r)| r.expand(4.0).contains(tap_pos)) {
                            let idx = *hit_idx;
                            if self.measure_mode {
                                if self.measure_a.is_none() || self.measure_b.is_some() {
                                    self.measure_a = Some(idx); self.measure_b = None;
                                } else {
                                    self.measure_b = Some(idx);
                                }
                            } else {
                                self.fly_to(idx);
                            }
                        }
                    }
                }
            });

        // --- TOP-LEFT OBSERVATORY INSTRUMENT READOUT (clean sentence-case per /frontend-design!) ---
        let sel_name: &'static str = if self.vi_lang { self.bodies[self.selected_idx].name_vi } else { self.bodies[self.selected_idx].name_en };
        let sel_summary: &'static str = if self.vi_lang { self.bodies[self.selected_idx].summary_vi } else { self.bodies[self.selected_idx].summary_en };
        let realm_lbl = if self.cam_dist_ly > 20.0 {
            if self.vi_lang { "Dải Ngân Hà" } else { "Milky Way" }
        } else {
            if self.vi_lang { "Hệ Mặt Trời" } else { "Solar System" }
        };

        egui::Area::new(egui::Id::new("hud_top"))
            .fixed_pos(egui::pos2(10.0, if is_mobile { 14.0 } else { 12.0 }))
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(11, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            // Painted 3x14 Astrolabe Brass indicator bar (zero missing-glyph boxes!)
                            let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(3.0, 15.0), egui::Sense::hover());
                            ui.painter().rect_filled(bar_rect, 1.5, egui::Color32::from_rgb(223, 179, 92));
                            ui.label(egui::RichText::new(sel_name.split(" (").next().unwrap_or(sel_name)).strong().size(14.5).color(egui::Color32::from_rgb(236, 242, 250)));
                            if is_mobile {
                                let icon = if self.mobile_hud_expanded { "^" } else { "v" };
                                if ui.small_button(icon).clicked() {
                                    self.mobile_hud_expanded = !self.mobile_hud_expanded;
                                }
                            }
                        });
                        if !is_mobile || self.mobile_hud_expanded {
                            ui.add_space(3.0);
                            egui::Grid::new("kv_grid").num_columns(2).spacing([14.0, 3.0]).show(ui, |ui| {
                                ui.label(egui::RichText::new(if self.vi_lang { "Vùng" } else { "Scale" }).color(egui::Color32::from_rgb(143, 156, 178)).size(11.5));
                                ui.label(egui::RichText::new(realm_lbl).color(egui::Color32::from_rgb(223, 179, 92)).size(11.5));
                                ui.end_row();
                                ui.label(egui::RichText::new(if self.vi_lang { "Năm" } else { "Epoch" }).color(egui::Color32::from_rgb(143, 156, 178)).size(11.5));
                                ui.label(egui::RichText::new(format!("{:.2}", sim_year)).size(11.5));
                                ui.end_row();
                                ui.label(egui::RichText::new(if self.vi_lang { "Tầm nhìn" } else { "Distance" }).color(egui::Color32::from_rgb(143, 156, 178)).size(11.5));
                                ui.label(egui::RichText::new(self.format_distance(self.cam_dist_ly)).size(11.5));
                                ui.end_row();
                                ui.label(egui::RichText::new(if self.vi_lang { "Dữ liệu" } else { "Catalog" }).color(egui::Color32::from_rgb(143, 156, 178)).size(11.5));
                                ui.label(egui::RichText::new(format!("{} POI · {}K · {:.0} FPS", self.bodies.len(), self.star_count / 1000, self.fps)).color(egui::Color32::from_rgb(138, 176, 212)).size(11.5));
                                ui.end_row();
                            });
                        }
                    });
            });

        // --- DISTANCE RULER BANNER ---
        if self.measure_mode {
            egui::Area::new(egui::Id::new("measure_hud"))
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, if is_mobile { 92.0 } else { 14.0 }))
                .show(ctx, |ui| {
                    egui::Frame::window(ui.style()).corner_radius(8.0).inner_margin(8.0).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let label = match (self.measure_a, self.measure_b) {
                                (Some(a), Some(b)) => {
                                    let d = positions[a].0.distance(positions[b].0);
                                    let na = if self.vi_lang { self.bodies[a].name_vi } else { self.bodies[a].name_en };
                                    let nb = if self.vi_lang { self.bodies[b].name_vi } else { self.bodies[b].name_en };
                                    format!("📏 {} ↔ {}: {}", na, nb, self.format_distance(d))
                                }
                                (Some(a), None) => format!("📏 A: {} → Chọn điểm B...", self.bodies[a].name_vi),
                                _ => (if self.vi_lang { "📏 Chọn 2 thiên thể ở thanh dưới để đo..." } else { "📏 Pick 2 bodies below to measure..." }).to_string(),
                            };
                            ui.label(egui::RichText::new(label).color(egui::Color32::from_rgb(212, 168, 83)).strong());
                            if ui.small_button("×").clicked() {
                                self.measure_mode = false; self.measure_a = None; self.measure_b = None;
                            }
                        });
                    });
                });
        }

        // --- SEARCHABLE ASTRO-WIKI & 80+ POI DIRECTORY ---
        // iPhone: tall full-width iOS bottom sheet (~68% screen height) with 2 tabs (Info / 80+ Index);
        // Laptop: tall right-side docked observatory drawer!
        if self.show_wiki {
            let mut fly_req: Option<usize> = None;
            let mut measure_req: Option<usize> = None;
            let sel_b = &self.bodies[self.selected_idx];
            let sel_kind_lbl = match sel_b.kind {
                BodyKind::GalacticCore => if self.vi_lang { "Lõi Thiên Hà (Hố đen siêu khối lượng)" } else { "Galactic Core (SMBH)" },
                BodyKind::Star => if self.vi_lang { "Ngôi sao trung tâm (G2V)" } else { "Central Star (G2V)" },
                BodyKind::Planet => if self.vi_lang { "Hành tinh (Hệ Mặt Trời)" } else { "Planet (Solar System)" },
                BodyKind::Dwarf => if self.vi_lang { "Hành tinh lùn / Tiểu hành tinh" } else { "Dwarf Planet / Asteroid" },
                BodyKind::Moon => if self.vi_lang { "Vệ tinh tự nhiên (Mặt Trăng)" } else { "Natural Satellite (Moon)" },
                BodyKind::Comet => if self.vi_lang { "Sao chổi / Vật thể liên sao" } else { "Comet / Interstellar Object" },
                BodyKind::Spacecraft => if self.vi_lang { "Tàu vũ trụ / Kính thiên văn" } else { "Spacecraft / Telescope" },
                BodyKind::Landmark => if self.vi_lang { "Danh thắng Dải Ngân Hà" } else { "Milky Way Deep-Sky Landmark" },
            };
            let dist_sun_ly = positions[self.selected_idx].0.distance(sun_pos);
            let dist_core_ly = positions[self.selected_idx].0.length();
            let sel_period = sel_b.period_days;
            let sel_ecc = sel_b.ecc;
            let sel_incl = sel_b.incl_deg;
            let sel_launch = sel_b.launch_year;
            let sel_gal_lbd = sel_b.gal_lbd;
            let sel_au_real = sel_b.au;

            let wiki_area = if is_mobile {
                egui::Area::new(egui::Id::new("wiki_panel"))
                    .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -70.0))
            } else {
                egui::Area::new(egui::Id::new("wiki_panel"))
                    .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 14.0))
            };
            wiki_area.show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .corner_radius(if is_mobile { 14.0 } else { 8.0 })
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        let panel_w = if is_mobile { screen_rect.width() - 20.0 } else { 356.0 };
                        let body_h = if is_mobile {
                            (screen_rect.height() * 0.58).clamp(320.0, 560.0)
                        } else {
                            (screen_rect.height() - 180.0).max(320.0)
                        };
                        ui.set_width(panel_w);

                        // Header + Tab Switcher (Info vs 349 POI Index)
                        ui.horizontal(|ui| {
                            let tab0 = if self.vi_lang { "Thông tin" } else { "Info" };
                            let tab1 = if self.vi_lang {
                                format!("Mục lục ({})", self.bodies.len())
                            } else {
                                format!("Index ({})", self.bodies.len())
                            };
                            if ui.selectable_label(self.wiki_tab == 0, tab0).clicked() { self.wiki_tab = 0; }
                            if ui.selectable_label(self.wiki_tab == 1, tab1).clicked() { self.wiki_tab = 1; }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("×").clicked() { self.show_wiki = false; }
                            });
                        });
                        ui.separator();

                        if self.wiki_tab == 0 {
                            // --- TAB 0: RICH ASTRONOMICAL ARTICLE & INFOBOX ---
                            egui::ScrollArea::vertical().max_height(body_h).show(ui, |ui| {
                                ui.label(egui::RichText::new(sel_name).strong().size(16.0).color(egui::Color32::from_rgb(223, 179, 92)));
                                ui.label(egui::RichText::new(sel_kind_lbl).size(11.5).color(egui::Color32::from_rgb(138, 176, 212)));
                                ui.add_space(6.0);

                                // Quick Action Row
                                ui.horizontal(|ui| {
                                    if ui.button(if self.vi_lang { "Đo khoảng cách từ đây" } else { "Measure from here" }).clicked() {
                                        measure_req = Some(self.selected_idx);
                                    }
                                    if ui.button(if self.vi_lang {
                                        format!("Mục lục {} POI >", self.bodies.len())
                                    } else {
                                        format!("Browse {} POIs >", self.bodies.len())
                                    }).clicked() {
                                        self.wiki_tab = 1;
                                    }
                                });
                                ui.add_space(8.0);

                                // Structured Astronomical Infobox
                                egui::Frame::NONE
                                    .fill(egui::Color32::from_rgba_unmultiplied(24, 30, 44, 210))
                                    .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 42)))
                                    .corner_radius(6.0)
                                    .inner_margin(9.0)
                                    .show(ui, |ui| {
                                        ui.set_width(panel_w - 22.0);
                                        egui::Grid::new("wiki_infobox").num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                                            let kcol = egui::Color32::from_rgb(143, 156, 178);
                                            if sel_au_real > 0.0 {
                                                ui.label(egui::RichText::new(if self.vi_lang { "Khoảng cách Mặt Trời" } else { "Heliocentric Dist" }).color(kcol).size(11.5));
                                                let lmin = sel_au_real * 8.3167;
                                                let lstr = if lmin >= 60.0 { format!("{:.2} AU ({:.1}h c)", sel_au_real, lmin / 60.0) } else { format!("{:.3} AU ({:.1}m c)", sel_au_real, lmin) };
                                                ui.label(egui::RichText::new(lstr).strong().size(11.5));
                                                ui.end_row();
                                            } else if dist_sun_ly > 1.0 {
                                                ui.label(egui::RichText::new(if self.vi_lang { "Cách Hệ Mặt Trời" } else { "Dist from Sun" }).color(kcol).size(11.5));
                                                ui.label(egui::RichText::new(format!("{:.0} ly", dist_sun_ly)).strong().size(11.5));
                                                ui.end_row();
                                            }
                                            ui.label(egui::RichText::new(if self.vi_lang { "Cách tâm Ngân Hà" } else { "Galactocentric R" }).color(kcol).size(11.5));
                                            ui.label(egui::RichText::new(format!("{:.0} ly", dist_core_ly)).size(11.5));
                                            ui.end_row();

                                            if sel_period.abs() > 0.0 {
                                                ui.label(egui::RichText::new(if self.vi_lang { "Chu kỳ quỹ đạo" } else { "Orbital Period" }).color(kcol).size(11.5));
                                                let pstr = if sel_period.abs() >= 365.25 {
                                                    format!("{:.2} {}", sel_period.abs() / 365.25, if self.vi_lang { "năm" } else { "yr" })
                                                } else if sel_period.abs() < 1.0 {
                                                    format!("{:.1} {}", sel_period.abs() * 24.0, if self.vi_lang { "giờ" } else { "hr" })
                                                } else {
                                                    format!("{:.2} {}", sel_period.abs(), if self.vi_lang { "ngày" } else { "d" })
                                                };
                                                ui.label(egui::RichText::new(pstr).size(11.5));
                                                ui.end_row();
                                            }
                                            if sel_ecc > 0.0 {
                                                ui.label(egui::RichText::new(if self.vi_lang { "Độ lệch tâm (e)" } else { "Eccentricity (e)" }).color(kcol).size(11.5));
                                                ui.label(egui::RichText::new(format!("{:.4}", sel_ecc)).size(11.5));
                                                ui.end_row();
                                            }
                                            if sel_incl.abs() > 0.0 {
                                                ui.label(egui::RichText::new(if self.vi_lang { "Độ nghiêng quỹ đạo" } else { "Inclination" }).color(kcol).size(11.5));
                                                ui.label(egui::RichText::new(format!("{:.2}°", sel_incl)).size(11.5));
                                                ui.end_row();
                                            }
                                            if let Some(ly) = sel_launch {
                                                ui.label(egui::RichText::new(if self.vi_lang { "Mốc thời gian" } else { "Epoch / Launch" }).color(kcol).size(11.5));
                                                ui.label(egui::RichText::new(format!("{:.0}", ly)).size(11.5));
                                                ui.end_row();
                                            }
                                            if let Some((gl, gb, _)) = sel_gal_lbd {
                                                ui.label(egui::RichText::new(if self.vi_lang { "Tọa độ Thiên Hà (l, b)" } else { "Galactic (l, b)" }).color(kcol).size(11.5));
                                                ui.label(egui::RichText::new(format!("{:.1}°, {:+.1}°", gl, gb)).size(11.5));
                                                ui.end_row();
                                            }
                                        });
                                    });

                                ui.add_space(10.0);
                                ui.label(egui::RichText::new(if self.vi_lang { "Tổng quan" } else { "Overview" }).strong().size(12.5).color(egui::Color32::from_rgb(223, 179, 92)));
                                ui.add_space(3.0);
                                ui.label(egui::RichText::new(sel_summary).size(13.0).color(egui::Color32::from_rgb(228, 236, 246)));
                                ui.add_space(10.0);
                                ui.label(egui::RichText::new(if self.vi_lang {
                                    "Mẹo điều khiển: Chạm trực tiếp vào bất kỳ thiên thể nào trên màn hình để bay tới; dùng 2 ngón tay chụm/mở để xuyên suốt từ quỹ đạo ISS ra toàn bộ Dải Ngân Hà trong 1 không gian f64 duy nhất."
                                } else {
                                    "Tip: Tap any celestial body directly on screen to focus; pinch with two fingers to zoom seamlessly from ISS orbit out to the full Milky Way in one unified f64 space."
                                }).size(11.5).color(egui::Color32::from_rgb(143, 156, 178)));
                            });
                        } else {
                            // --- TAB 1: FULL-HEIGHT SEARCHABLE 80+ POI DIRECTORY ---
                            ui.add(
                                egui::TextEdit::singleline(&mut self.wiki_query)
                                    .desired_width(panel_w - 8.0)
                                    .hint_text(if self.vi_lang { "Tìm 80+ thiên thể, Kepler, hố đen, tàu..." } else { "Search 80+ planets, Kepler, nebulae, probes..." }),
                            );
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                let cats = if self.vi_lang {
                                    [(0u8, "Tất cả"), (1, "Hệ MT"), (2, "Tàu"), (3, "Ngân Hà")]
                                } else {
                                    [(0u8, "All"), (1, "Solar Sys"), (2, "Probes"), (3, "Milky Way")]
                                };
                                for (cid, clbl) in cats {
                                    if ui.selectable_label(self.wiki_cat == cid, clbl).clicked() {
                                        self.wiki_cat = cid;
                                    }
                                }
                            });
                            ui.add_space(5.0);
                            let q = self.wiki_query.trim().to_lowercase();
                            egui::ScrollArea::vertical().max_height((body_h - 68.0).max(200.0)).show(ui, |ui| {
                                for i in 0..self.bodies.len() {
                                    let b = &self.bodies[i];
                                    let cat_ok = match self.wiki_cat {
                                        1 => b.kind != BodyKind::Landmark && b.kind != BodyKind::GalacticCore && b.kind != BodyKind::Spacecraft,
                                        2 => b.kind == BodyKind::Spacecraft,
                                        3 => b.kind == BodyKind::Landmark || b.kind == BodyKind::GalacticCore,
                                        _ => true,
                                    };
                                    if !cat_ok { continue; }
                                    let nm = if self.vi_lang { b.name_vi } else { b.name_en };
                                    let sm = if self.vi_lang { b.summary_vi } else { b.summary_en };
                                    if !q.is_empty() && !nm.to_lowercase().contains(&q) && !sm.to_lowercase().contains(&q) {
                                        continue;
                                    }
                                    if ui.selectable_label(self.selected_idx == i, nm).clicked() {
                                        fly_req = Some(i);
                                    }
                                }
                            });
                        }
                    });
            });
            if let Some(m_idx) = measure_req {
                self.measure_mode = true;
                self.measure_a = Some(m_idx);
                self.measure_b = None;
                self.wiki_tab = 1;
            }
            if let Some(idx) = fly_req {
                if self.measure_mode {
                    if self.measure_a.is_none() || self.measure_b.is_some() {
                        self.measure_a = Some(idx); self.measure_b = None;
                    } else {
                        self.measure_b = Some(idx);
                    }
                } else {
                    self.fly_to(idx);
                    self.wiki_tab = 0;
                }
            }
        }

        // --- LAPTOP-ONLY BOTTOM-LEFT KEYBOARD SHORTCUT HINT (hidden on iPhone!) ---
        if !is_mobile {
            egui::Area::new(egui::Id::new("kb_hint"))
                .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(12.0, -14.0))
                .show(ctx, |ui| {
                    egui::Frame::window(ui.style())
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("Space · [ ] · 0–9 · O · B · D · W · Esc")
                                    .size(10.5)
                                    .color(egui::Color32::from_rgb(143, 156, 178)),
                            );
                        });
                });
        }

        // --- IPHONE-ONLY SECONDARY TOOLS POPOVER (keeps bottom bar 1 slim row on iPhone!) ---
        if is_mobile && self.show_mobile_more {
            egui::Area::new(egui::Id::new("mobile_more_pop"))
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-10.0, -64.0))
                .show(ctx, |ui| {
                    egui::Frame::window(ui.style())
                        .corner_radius(12.0)
                        .inner_margin(egui::Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                                if ui.selectable_label(self.show_orbits, if self.vi_lang { "Quỹ đạo" } else { "Orbits" }).clicked() {
                                    self.show_orbits = !self.show_orbits;
                                }
                                if ui.selectable_label(self.measure_mode, if self.vi_lang { "Đo" } else { "Ruler" }).clicked() {
                                    self.measure_mode = !self.measure_mode;
                                    if !self.measure_mode { self.measure_a = None; self.measure_b = None; }
                                }
                                if ui.selectable_label(self.full_bright, if self.vi_lang { "Sáng" } else { "Bright" }).clicked() {
                                    self.full_bright = !self.full_bright;
                                }
                                if ui.button(if self.vi_lang { "VI" } else { "EN" }).clicked() {
                                    self.vi_lang = !self.vi_lang;
                                }
                            });
                        });
                });
        }

        // --- BOTTOM CONTROL BAR: Tuned for iPhone 14 Pro Max (430x932) vs Laptop ---
        egui::Area::new(egui::Id::new("hud_bottom"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, if is_mobile { -18.0 } else { -12.0 }))
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .corner_radius(if is_mobile { 22.0 } else { 14.0 })
                    .inner_margin(egui::Margin::symmetric(if is_mobile { 7 } else { 9 }, 5))
                    .show(ui, |ui| {
                        if is_mobile {
                            // iPhone 14 Pro Max (430pt): single slim thumb-friendly row above Home Indicator!
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(5.0, 0.0);
                                let sp_lbl = if self.vi_lang { SPEEDS[self.speed_idx].1 } else { SPEEDS[self.speed_idx].2 };
                                egui::ComboBox::from_id_salt("sel_speed_m")
                                    .selected_text(sp_lbl)
                                    .width(86.0)
                                    .show_ui(ui, |ui| {
                                        for (idx, (_, vi, en)) in SPEEDS.iter().enumerate() {
                                            let t = if self.vi_lang { *vi } else { *en };
                                            if ui.selectable_label(self.speed_idx == idx, t).clicked() {
                                                self.speed_idx = idx;
                                            }
                                        }
                                    });
                                if ui.button(if self.vi_lang { "Ngân Hà" } else { "MW" }).clicked() { self.fly_to(0); }
                                if ui.button(if self.vi_lang { "Hệ MT" } else { "SS" }).clicked() { self.fly_to(1); }
                                if ui.selectable_label(self.show_wiki, "Wiki").clicked() {
                                    self.show_wiki = !self.show_wiki;
                                    if self.show_wiki { self.show_mobile_more = false; }
                                }
                                if ui.selectable_label(self.show_mobile_more, "...").clicked() {
                                    self.show_mobile_more = !self.show_mobile_more;
                                    if self.show_mobile_more { self.show_wiki = false; }
                                }
                            });
                        } else {
                            // Laptop / Desktop: full 1-row observatory instrument console
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 0.0);
                                egui::ComboBox::from_id_salt("sel_target")
                                    .selected_text(sel_name.split(" (").next().unwrap_or(sel_name))
                                    .width(152.0)
                                    .show_ui(ui, |ui| {
                                        for i in 0..self.bodies.len() {
                                            let lbl = if self.vi_lang { self.bodies[i].name_vi } else { self.bodies[i].name_en };
                                            if ui.selectable_label(self.selected_idx == i, lbl).clicked() {
                                                if self.measure_mode {
                                                    if self.measure_a.is_none() || self.measure_b.is_some() {
                                                        self.measure_a = Some(i); self.measure_b = None;
                                                    } else {
                                                        self.measure_b = Some(i);
                                                    }
                                                } else {
                                                    self.fly_to(i);
                                                }
                                            }
                                        }
                                    });

                                let sp_lbl = if self.vi_lang { SPEEDS[self.speed_idx].1 } else { SPEEDS[self.speed_idx].2 };
                                egui::ComboBox::from_id_salt("sel_speed")
                                    .selected_text(sp_lbl)
                                    .width(90.0)
                                    .show_ui(ui, |ui| {
                                        for (idx, (_, vi, en)) in SPEEDS.iter().enumerate() {
                                            let t = if self.vi_lang { *vi } else { *en };
                                            if ui.selectable_label(self.speed_idx == idx, t).clicked() {
                                                self.speed_idx = idx;
                                            }
                                        }
                                    });

                                ui.separator();
                                if ui.button(if self.vi_lang { "Ngân Hà" } else { "Milky Way" }).clicked() { self.fly_to(0); }
                                if ui.button(if self.vi_lang { "Hệ MT" } else { "Solar Sys" }).clicked() { self.fly_to(1); }
                                ui.separator();
                                if ui.selectable_label(self.show_orbits, if self.vi_lang { "Quỹ đạo" } else { "Orbits" }).clicked() {
                                    self.show_orbits = !self.show_orbits;
                                }
                                if ui.selectable_label(self.measure_mode, if self.vi_lang { "Đo" } else { "Ruler" }).clicked() {
                                    self.measure_mode = !self.measure_mode;
                                    if !self.measure_mode { self.measure_a = None; self.measure_b = None; }
                                }
                                if ui.selectable_label(self.full_bright, if self.vi_lang { "Sáng" } else { "Bright" }).clicked() {
                                    self.full_bright = !self.full_bright;
                                }
                                if ui.selectable_label(self.show_wiki, "Wiki").clicked() {
                                    self.show_wiki = !self.show_wiki;
                                }
                                if ui.button(if self.vi_lang { "VI" } else { "EN" }).clicked() {
                                    self.vi_lang = !self.vi_lang;
                                }
                            });
                        }
                    });
            });

        ctx.request_repaint();
    }
}
