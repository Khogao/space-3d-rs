use eframe::egui;
use eframe::egui_wgpu;
use glam::DVec3;
use web_time::{Instant, SystemTime, UNIX_EPOCH};

use crate::astro::{
    build_universe_bodies, compute_all_positions, kepler_offset_ly, solar_gal_pos, BodyDef,
    BodyKind, J2000_UNIX_SEC, SOLAR_GAL_R_LY, SS_UNIT_LY,
};
use crate::galaxy::{generate_andromeda, generate_milky_way, generate_solar_belts};
use crate::renderer::{
    build_camera_matrices, BodyInstance, CosmicGpuResources, CosmicPaintCallback, LineVertex,
    MeshInstance, Uniforms,
};
use crate::spacecraft_meshes::{
    build_hubble_mesh, build_juno_mesh, build_jwst_mesh, build_parker_mesh, build_pioneer_mesh,
    build_tiangong_mesh, build_voyager_mesh, parse_iss_glb, MeshVertex,
};
use crate::wiki_fetch::{WikiCache, WikiLoadState};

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum VisualMode {
    Normal,
    LightWave,
    Habitable,
    HelicalVortex,
    GravityWell,
    Milkomeda,
}

impl VisualMode {
    fn label(self, vi: bool) -> &'static str {
        match (self, vi) {
            (VisualMode::Normal, true) => "Chuẩn J2000",
            (VisualMode::Normal, false) => "Planar J2000",
            (VisualMode::LightWave, true) => "Sóng Ánh Sáng",
            (VisualMode::LightWave, false) => "Light Wave (c)",
            (VisualMode::Habitable, true) => "Vùng Sự Sống",
            (VisualMode::Habitable, false) => "Habitable Zone",
            (VisualMode::HelicalVortex, true) => "Xoắn Ốc 60°",
            (VisualMode::HelicalVortex, false) => "Helical 60°",
            (VisualMode::GravityWell, true) => "Hố Hấp Dẫn",
            (VisualMode::GravityWell, false) => "Gravity Well",
            (VisualMode::Milkomeda, true) => "Milkomeda +4.5B",
            (VisualMode::Milkomeda, false) => "Milkomeda +4.5B",
        }
    }
    fn next(self) -> Self {
        match self {
            VisualMode::Normal => VisualMode::LightWave,
            VisualMode::LightWave => VisualMode::Habitable,
            VisualMode::Habitable => VisualMode::HelicalVortex,
            VisualMode::HelicalVortex => VisualMode::GravityWell,
            VisualMode::GravityWell => VisualMode::Milkomeda,
            VisualMode::Milkomeda => VisualMode::Normal,
        }
    }
}

// Historical Time Machine presets: (unix_sec, target_id, label_vi, label_en, desc_vi, desc_en)
const EPOCHS: &[(f64, &str, &str, &str, &str, &str)] = &[
    (0.0, "", "Hiện tại (Live)", "Live Now", "", ""),
    (-14_182_980.0, "moon", "1969: Apollo 11", "1969: Apollo 11",
     "20/07/1969 — Neil Armstrong & Buzz Aldrin đặt bước chân đầu tiên lên Mặt Trăng.",
     "Jul 20, 1969 — Apollo 11 touches down on the Sea of Tranquility."),
    (240_935_340.0, "sun", "1977: Phóng Voyager", "1977: Voyager Launch",
     "20/08/1977 — Đại Hội Tụ 176 năm của 4 hành tinh khí khổng lồ (Voyager 1 & 2 khởi hành).",
     "Aug 20, 1977 — Rare 176-year Grand Tour alignment launches Voyager 1 & 2."),
    (508_334_400.0, "halley", "1986: Halley cận nhật", "1986: Halley Perihelion",
     "09/02/1986 — Sao chổi Halley lao sát Mặt Trời, tàu Giotto chụp lõi tối đầu tiên.",
     "Feb 9, 1986 — Halley's Comet reaches perihelion; ESA's Giotto images its dark nucleus."),
    (634_996_800.0, "voyager1", "1990: Pale Blue Dot", "1990: Pale Blue Dot",
     "14/02/1990 — Voyager 1 quay camera từ cách 6 tỷ km chụp Trái Đất như một chấm xanh nhỏ bé.",
     "Feb 14, 1990 — Voyager 1 turns back from 6 billion km to capture the Pale Blue Dot."),
    (1_436_874_540.0, "pluto", "2015: Bay ngang Pluto", "2015: Pluto Flyby",
     "14/07/2015 — New Horizons hé lộ đồng bằng băng hình trái tim Tombaugh Regio.",
     "Jul 14, 2015 — New Horizons reveals Pluto's heart-shaped nitrogen glacier."),
    (1_608_574_800.0, "jupiter", "2020: Đại Giao Hội", "2020: Great Conjunction",
     "21/12/2020 — Sao Mộc và Sao Thổ tiến gần nhau nhất trên bầu trời sau gần 400 năm.",
     "Dec 21, 2020 — Jupiter and Saturn align within 0.1° for the first time since 1623."),
    (2_889_792_000.0, "halley", "2061: Halley trở lại", "2061: Halley Returns",
     "28/07/2061 — Sao chổi Halley quay lại cận nhật sau chu kỳ 75,3 năm.",
     "Jul 28, 2061 — Halley's Comet returns to the inner Solar System."),
    (-1.2623e14, "sgr-a", "-4M năm: Bong bóng Fermi", "-4M yr: Fermi Bubbles",
     "4 triệu năm trước — Lõi Sgr A* bùng phát năng lượng thổi cặp Bong bóng tia Gamma 50.000 ly.",
     "4 million years ago — Sgr A* erupts, blowing 50,000-ly gamma-ray Fermi Bubbles."),
];

const LIGHT_STOPS: &[(f64, f64, &str, &str)] = &[
    (0.0, 3.6, "Mặt Trời", "Sun"),
    (3.22, 7.5, "Sao Thủy", "Mercury"),
    (6.00, 11.0, "Sao Kim", "Venus"),
    (8.32, 15.5, "Trái Đất", "Earth"),
    (12.67, 20.5, "Sao Hỏa", "Mars"),
    (43.25, 31.5, "Sao Mộc", "Jupiter"),
    (79.68, 43.0, "Sao Thổ", "Saturn"),
    (159.7, 54.0, "Sao Thiên Vương", "Uranus"),
    (250.3, 64.0, "Sao Hải Vương", "Neptune"),
    (328.5, 74.0, "Sao Diêm Vương", "Pluto"),
];

fn now_unix_sec() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(1_797_718_800.0)
}

/// Howard Hinnant's civil Gregorian date from Unix timestamp (zero external crates!)
fn format_calendar(unix_sec: f64, vi: bool) -> String {
    let sim_year = 2000.0 + (unix_sec - J2000_UNIX_SEC) / (365.25 * 86400.0);
    if sim_year.abs() > 9999.0 {
        let diff_myr = (sim_year - 2026.0) / 1e6;
        return if vi {
            format!("{:+.2} triệu năm", diff_myr)
        } else {
            format!("{:+.2} Myr", diff_myr)
        };
    }
    let total_days = (unix_sec / 86400.0).floor() as i64;
    let rem_sec = (unix_sec - (total_days as f64) * 86400.0).clamp(0.0, 86399.0) as u32;
    let hh = rem_sec / 3600;
    let mm = (rem_sec % 3600) / 60;
    let ss = rem_sec % 60;

    let z = total_days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{:02}/{:02}/{:04} {:02}:{:02}:{:02}", d, m, year, hh, mm, ss)
}

fn body_gravity_and_day(id: &str) -> Option<(f64, &'static str, &'static str)> {
    Some(match id {
        "sun" => (27.9, "25,4 ngày", "25.4 days"),
        "mercury" => (0.38, "58,6 ngày", "58.6 days"),
        "venus" => (0.90, "243 ngày (ngược)", "243 d (retro)"),
        "earth" => (1.00, "23 giờ 56 phút", "23h 56m"),
        "moon" => (0.165, "27,3 ngày", "27.3 days"),
        "mars" => (0.38, "24 giờ 37 phút", "24h 37m"),
        "ceres" => (0.029, "9 giờ 4 phút", "9h 04m"),
        "jupiter" => (2.53, "9 giờ 55 phút", "9h 55m"),
        "io" => (0.183, "1,77 ngày", "1.77 days"),
        "europa" => (0.134, "3,55 ngày", "3.55 days"),
        "ganymede" => (0.146, "7,15 ngày", "7.15 days"),
        "saturn" => (1.065, "10 giờ 39 phút", "10h 39m"),
        "enceladus" => (0.011, "1,37 ngày", "1.37 days"),
        "titan" => (0.138, "15,9 ngày", "15.9 days"),
        "uranus" => (0.886, "17 giờ 14 phút", "17h 14m"),
        "neptune" => (1.14, "16 giờ 6 phút", "16h 06m"),
        "triton" => (0.079, "5,88 ngày (ngược)", "5.88 d (retro)"),
        "pluto" => (0.063, "6,39 ngày", "6.39 days"),
        "eris" => (0.084, "25,9 giờ", "25.9 hr"),
        _ => return None,
    })
}

fn spacecraft_archetype(id: &str) -> u8 {
    match id {
        "iss" => 0,
        "jwst" => 1,
        "parker" | "solar-orbiter" => 2,
        "voyager1" | "voyager2" | "osiris-apex" => 3,
        "hubble" | "chandra" | "tess" | "gaia" | "euclid" => 4,
        "juno" | "europa-clipper" | "juice" | "lucy" | "psyche-probe" | "bepicolombo" => 5,
        "pioneer10" | "pioneer11" | "newhorizons" => 6,
        _ => 7, // tiangong, lro, mro, soho, etc.
    }
}

fn is_exoplanet_landmark(id: &str, nm: &str) -> bool {
    nm.contains("Kepler-")
        || nm.contains("TRAPPIST-")
        || nm.contains("WASP-")
        || nm.contains("TOI-")
        || nm.contains("HD ")
        || nm.contains("GJ ")
        || nm.contains("Gliese ")
        || nm.contains("Cancri ")
        || nm.contains("Pegasi ")
        || nm.contains("Teegarden")
        || nm.contains("Proxima b")
        || nm.contains("Proxima d")
        || nm.contains("Ross 128")
        || nm.contains("LHS ")
        || nm.contains("K2-")
        || nm.contains("PSR B1257")
        || nm.contains("Exoplanet")
        || id.ends_with("-b")
        || id.ends_with("-c")
        || id.ends_with("-d")
        || id.ends_with("-e")
        || id.ends_with("-f")
}

/// Ray-sphere occlusion check: returns true if a planet at `planet_pos` (radius `planet_r`)
/// lies strictly between `cam_pos` and `craft_pos`, hiding the spacecraft behind the planet.
fn occluded_by_sphere(cam_pos: DVec3, craft_pos: DVec3, planet_pos: DVec3, planet_r: f64) -> bool {
    let to_craft = craft_pos - cam_pos;
    let dist_craft = to_craft.length();
    if dist_craft < 1e-12 {
        return false;
    }
    let dir = to_craft / dist_craft;
    let oc = planet_pos - cam_pos;
    let t = oc.dot(dir);
    if t <= 0.0 || t >= dist_craft {
        return false;
    }
    let closest = cam_pos + dir * t;
    closest.distance_squared(planet_pos) < (planet_r * 0.98) * (planet_r * 0.98)
}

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
    is_live_now: bool,
    speed_idx: usize,
    prev_speed_idx: usize,
    custom_speed: Option<f64>,
    show_custom_speed: bool,
    custom_speed_input: String,
    epoch_idx: usize,
    last_frame: Instant,
    start_time: Instant,
    fps: f32,
    // Modes & UI
    visual_mode: VisualMode,
    light_elapsed_min: f64,
    vortex_phase: f64,
    milkomeda_t: f64,
    vi_lang: bool,
    show_orbits: bool,
    full_bright: bool,
    cinema_mode: bool,
    measure_mode: bool,
    measure_a: Option<usize>,
    measure_b: Option<usize>,
    mobile_hud_expanded: bool,
    show_mobile_more: bool,
    show_wiki: bool,
    wiki_tab: u8, // 0=Info, 1=349 POI Index
    wiki_query: String,
    wiki_cat: u8, // 0=All, 1=Solar System, 2=Spacecraft, 3=Milky Way
    show_legend: bool,
    show_shortcuts_modal: bool,
    toast: Option<(String, String, Instant)>,
    wiki_cache: WikiCache,
    iss_ready: bool,
    iss_pending_upload: std::sync::Arc<std::sync::Mutex<Option<Vec<MeshVertex>>>>,
    star_count: usize,
}

impl Space3DApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        #[cfg(target_arch = "wasm32")]
        let star_count = 220_000;
        #[cfg(not(target_arch = "wasm32"))]
        let star_count = 1_200_000;

        let stars = generate_milky_way(star_count);
        let belts = generate_solar_belts();
        let m31 = generate_andromeda(32_000);
        let jwst_verts = build_jwst_mesh();
        let parker_verts = build_parker_mesh();
        let voyager_verts = build_voyager_mesh();
        let hubble_verts = build_hubble_mesh();
        let juno_verts = build_juno_mesh();
        let pioneer_verts = build_pioneer_mesh();
        let tiangong_verts = build_tiangong_mesh();
        let iss_pending_upload: std::sync::Arc<std::sync::Mutex<Option<Vec<MeshVertex>>>> =
            std::sync::Arc::new(std::sync::Mutex::new(None));

        #[cfg(not(target_arch = "wasm32"))]
        let iss_verts_init = parse_iss_glb(include_bytes!("../assets/iss.glb"));
        #[cfg(target_arch = "wasm32")]
        let iss_verts_init: Option<Vec<MeshVertex>> = None;

        let iss_ready = iss_verts_init.is_some();

        #[cfg(target_arch = "wasm32")]
        {
            let slot = iss_pending_upload.clone();
            let ctx_c = cc.egui_ctx.clone();
            ehttp::fetch(ehttp::Request::get("./iss.glb"), move |res| {
                if let Ok(resp) = res {
                    if resp.status == 200 {
                        if let Some(verts) = parse_iss_glb(&resp.bytes) {
                            *slot.lock().unwrap() = Some(verts);
                            ctx_c.request_repaint();
                        }
                    }
                }
            });
        }

        if let Some(render_state) = cc.wgpu_render_state.as_ref() {
            let gpu = CosmicGpuResources::new(
                &render_state.device,
                &render_state.queue,
                render_state.target_format,
                &stars,
                &belts,
                &m31,
                [
                    iss_verts_init.as_deref(),
                    Some(jwst_verts.as_slice()),
                    Some(parker_verts.as_slice()),
                    Some(voyager_verts.as_slice()),
                    Some(hubble_verts.as_slice()),
                    Some(juno_verts.as_slice()),
                    Some(pioneer_verts.as_slice()),
                    Some(tiangong_verts.as_slice()),
                ],
            );
            render_state.renderer.write().callback_resources.insert(gpu);
        }

        // Embed full-Vietnamese Be Vietnam Pro TTF directly inside Native & WASM binaries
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

        // Exact HTML Obsidian-Glass Observatory Palette + Concentric Radii & Layered Depth Shadows
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = egui::Color32::from_rgba_unmultiplied(10, 12, 16, 236);
        visuals.panel_fill = egui::Color32::from_rgba_unmultiplied(10, 12, 16, 232);
        visuals.override_text_color = Some(egui::Color32::from_rgb(236, 239, 244));
        visuals.window_shadow = egui::Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: egui::Color32::from_black_alpha(150),
        };
        visuals.popup_shadow = egui::Shadow {
            offset: [0, 6],
            blur: 18,
            spread: 0,
            color: egui::Color32::from_black_alpha(140),
        };
        visuals.menu_corner_radius = egui::CornerRadius::same(8);
        let btn_radius = egui::CornerRadius::same(7);
        visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(6);
        visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgba_unmultiplied(14, 17, 23, 230);
        visuals.widgets.noninteractive.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36));
        visuals.widgets.inactive.corner_radius = btn_radius;
        visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(22, 26, 36, 224);
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgba_unmultiplied(22, 26, 36, 224);
        visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 42));
        visuals.widgets.inactive.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(236, 239, 244));
        visuals.widgets.hovered.corner_radius = btn_radius;
        visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(36, 42, 56, 244);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgba_unmultiplied(36, 42, 56, 244);
        visuals.widgets.hovered.bg_stroke =
            egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(212, 168, 83));
        visuals.widgets.active.corner_radius = btn_radius;
        visuals.widgets.active.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(54, 44, 22, 244);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgba_unmultiplied(54, 44, 22, 244);
        visuals.widgets.active.bg_stroke =
            egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(212, 168, 83));
        visuals.widgets.open.corner_radius = btn_radius;
        visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(212, 168, 83, 56);
        visuals.selection.stroke = egui::Stroke::new(1.1_f32, egui::Color32::from_rgb(212, 168, 83));
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.set_visuals(visuals);

        let bodies = build_universe_bodies();
        let now_unix = now_unix_sec();
        let (sun_pos, _) = solar_gal_pos((now_unix - J2000_UNIX_SEC) / 86400.0);

        Self {
            bodies,
            selected_idx: 1, // Sun (Solar System Overview)
            cam_target_ly: sun_pos,
            cam_yaw: 0.72,
            cam_pitch: 0.56,
            cam_dist_ly: 0.0095,
            desired_dist_ly: 0.0095,
            sim_unix_sec: now_unix,
            is_live_now: true,
            speed_idx: 0,
            prev_speed_idx: 0,
            custom_speed: None,
            show_custom_speed: false,
            custom_speed_input: "86400".to_owned(),
            epoch_idx: 0,
            last_frame: Instant::now(),
            start_time: Instant::now(),
            fps: 60.0,
            visual_mode: VisualMode::Normal,
            light_elapsed_min: 0.0,
            vortex_phase: 0.0,
            milkomeda_t: 0.0,
            vi_lang: true,
            show_orbits: true,
            full_bright: false,
            cinema_mode: false,
            measure_mode: false,
            measure_a: None,
            measure_b: None,
            mobile_hud_expanded: false,
            show_mobile_more: false,
            show_wiki: false,
            wiki_tab: 0,
            wiki_query: String::new(),
            wiki_cat: 0,
            show_legend: false,
            show_shortcuts_modal: false,
            toast: None,
            wiki_cache: WikiCache::default(),
            iss_ready,
            iss_pending_upload,
            star_count,
        }
    }

    fn show_toast(&mut self, key: &str, msg: &str) {
        self.toast = Some((key.to_owned(), msg.to_owned(), Instant::now()));
    }

    fn fly_to(&mut self, idx: usize) {
        if idx >= self.bodies.len() {
            return;
        }
        self.selected_idx = idx;
        let b = &self.bodies[idx];
        self.desired_dist_ly = match b.id {
            "sgr-a" => 78_000.0,
            "sun" => 0.0095,
            "iss" | "jwst" | "parker" => b.vis_radius_ly * 4.2,
            "moon" | "hubble" | "tiangong" => b.vis_radius_ly * 7.5,
            _ if b.kind == BodyKind::Landmark => (b.vis_radius_ly * 14.0).max(1800.0),
            _ => (b.vis_radius_ly * 5.2).max(0.00025),
        };
    }

    fn set_visual_mode(&mut self, mode: VisualMode) {
        self.visual_mode = mode;
        match mode {
            VisualMode::Milkomeda => {
                self.selected_idx = 0; // Galactic Core
                self.desired_dist_ly = 165_000.0;
                self.milkomeda_t = 0.0;
            }
            VisualMode::HelicalVortex | VisualMode::GravityWell => {
                if self.cam_dist_ly > 40.0 {
                    self.selected_idx = 1; // Sun
                    self.desired_dist_ly = 0.0115;
                }
                if mode == VisualMode::HelicalVortex {
                    self.vortex_phase = 0.0;
                }
            }
            _ => {}
        }
    }

    fn apply_epoch(&mut self, idx: usize) {
        self.epoch_idx = idx;
        if idx == 0 {
            self.sim_unix_sec = now_unix_sec();
            self.is_live_now = true;
            self.speed_idx = 0;
            self.show_toast("R", if self.vi_lang { "Về Hiện tại (1× Live)" } else { "Reset to 1× Live" });
            return;
        }
        let (unix, tid, l_vi, l_en, _, _) = EPOCHS[idx];
        self.sim_unix_sec = unix;
        self.is_live_now = false;
        if let Some(pos) = self.bodies.iter().position(|b| b.id == tid) {
            self.fly_to(pos);
        }
        self.show_toast("T", if self.vi_lang { l_vi } else { l_en });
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

fn push_circle_lines(
    lines: &mut Vec<LineVertex>,
    center: DVec3,
    cam_pos: DVec3,
    radius: f64,
    y_offset: f64,
    segs: usize,
    color: [f32; 4],
) {
    for s in 0..segs {
        let a0 = (s as f64 / segs as f64) * std::f64::consts::TAU;
        let a1 = ((s + 1) as f64 / segs as f64) * std::f64::consts::TAU;
        let p0 = (center + DVec3::new(a0.cos() * radius, y_offset, a0.sin() * radius) - cam_pos)
            .as_vec3()
            .to_array();
        let p1 = (center + DVec3::new(a1.cos() * radius, y_offset, a1.sin() * radius) - cam_pos)
            .as_vec3()
            .to_array();
        lines.push(LineVertex { rel_pos: p0, color });
        lines.push(LineVertex { rel_pos: p1, color });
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
        let elapsed_s = now.duration_since(self.start_time).as_secs_f32();

        // Advance simulation clock
        let time_scale = self.custom_speed.unwrap_or(SPEEDS[self.speed_idx].0);
        if self.is_live_now && self.speed_idx == 0 && self.custom_speed.is_none() {
            self.sim_unix_sec = now_unix_sec();
        } else {
            self.sim_unix_sec += dt * time_scale;
        }
        let days_since_j2000 = (self.sim_unix_sec - J2000_UNIX_SEC) / 86400.0;
        let sim_year = 2000.0 + days_since_j2000 / 365.25;

        // Keyboard shortcuts (ignored while typing inside Wiki search box)
        let typing = ctx.wants_keyboard_input();
        if !typing {
            let mut toast_req: Option<(&'static str, &'static str)> = None;
            ctx.input(|inp| {
                if inp.key_pressed(egui::Key::Space) {
                    if self.speed_idx == SPEEDS.len() - 1 {
                        self.speed_idx = self.prev_speed_idx;
                        toast_req = Some(("Space", if self.vi_lang { "Tiếp tục" } else { "Resume" }));
                    } else {
                        self.prev_speed_idx = self.speed_idx;
                        self.speed_idx = SPEEDS.len() - 1;
                        toast_req = Some(("Space", if self.vi_lang { "Tạm dừng" } else { "Paused" }));
                    }
                }
                if inp.key_pressed(egui::Key::OpenBracket) || inp.key_pressed(egui::Key::Comma) {
                    self.custom_speed = None;
                    self.speed_idx = self.speed_idx.saturating_sub(1);
                    toast_req = Some(("[", if self.vi_lang { SPEEDS[self.speed_idx].1 } else { SPEEDS[self.speed_idx].2 }));
                }
                if inp.key_pressed(egui::Key::CloseBracket) || inp.key_pressed(egui::Key::Period) {
                    self.custom_speed = None;
                    self.speed_idx = (self.speed_idx + 1).min(SPEEDS.len() - 2);
                    toast_req = Some(("]", if self.vi_lang { SPEEDS[self.speed_idx].1 } else { SPEEDS[self.speed_idx].2 }));
                }
                if inp.key_pressed(egui::Key::S) {
                    self.show_custom_speed = !self.show_custom_speed;
                }
                if inp.key_pressed(egui::Key::R) {
                    self.custom_speed = None;
                    self.epoch_idx = 0;
                    self.sim_unix_sec = now_unix_sec();
                    self.is_live_now = true;
                    self.speed_idx = 0;
                    toast_req = Some(("R", if self.vi_lang { "Thời gian thực 1×" } else { "1× Realtime" }));
                }
                if inp.key_pressed(egui::Key::M) {
                    let nxt = self.visual_mode.next();
                    self.set_visual_mode(nxt);
                    toast_req = Some(("M", self.visual_mode.label(self.vi_lang)));
                }
                if inp.key_pressed(egui::Key::T) {
                    let next_ep = (self.epoch_idx + 1) % EPOCHS.len();
                    self.apply_epoch(next_ep);
                }
                if inp.key_pressed(egui::Key::O) {
                    self.show_orbits = !self.show_orbits;
                    toast_req = Some(("O", if self.vi_lang { "Bật/Tắt Quỹ đạo" } else { "Toggle Orbits" }));
                }
                if inp.key_pressed(egui::Key::B) {
                    self.full_bright = !self.full_bright;
                    toast_req = Some(("B", if self.vi_lang { "Chế độ Sáng bừng" } else { "Full-Bright Mode" }));
                }
                if inp.key_pressed(egui::Key::H) {
                    self.cinema_mode = !self.cinema_mode;
                    toast_req = Some(("H", if self.vi_lang { "Toàn màn hình (Cinema)" } else { "Cinema Mode" }));
                }
                if inp.key_pressed(egui::Key::K) {
                    self.show_legend = !self.show_legend;
                }
                if inp.key_pressed(egui::Key::Questionmark) || inp.key_pressed(egui::Key::F1) {
                    self.show_shortcuts_modal = !self.show_shortcuts_modal;
                }
                if inp.key_pressed(egui::Key::D) {
                    self.measure_mode = !self.measure_mode;
                    if !self.measure_mode {
                        self.measure_a = None;
                        self.measure_b = None;
                    }
                    toast_req = Some(("D", if self.vi_lang { "Đo khoảng cách 3D" } else { "3D Distance Ruler" }));
                }
                if inp.key_pressed(egui::Key::L) {
                    self.vi_lang = !self.vi_lang;
                }
                if inp.key_pressed(egui::Key::W) {
                    self.show_wiki = !self.show_wiki;
                }
                if inp.key_pressed(egui::Key::Escape) {
                    // Exact HTML Esc cascade
                    if self.show_shortcuts_modal {
                        self.show_shortcuts_modal = false;
                    } else if self.cinema_mode {
                        self.cinema_mode = false;
                    } else if self.measure_mode {
                        self.measure_mode = false;
                        self.measure_a = None;
                        self.measure_b = None;
                    } else if self.show_wiki {
                        self.show_wiki = false;
                    } else if self.selected_idx != 1 && self.cam_dist_ly < 15.0 {
                        self.fly_to(1);
                        toast_req = Some(("Esc", if self.vi_lang { "Toàn cảnh Hệ Mặt Trời" } else { "Solar System Overview" }));
                    } else {
                        self.fly_to(0);
                        toast_req = Some(("Esc", if self.vi_lang { "Toàn cảnh Dải Ngân Hà" } else { "Milky Way Overview" }));
                    }
                }
                if inp.key_pressed(egui::Key::Num0) { self.fly_to(0); }
                if inp.key_pressed(egui::Key::Num1) { self.fly_to(2); }
                if inp.key_pressed(egui::Key::Num2) { self.fly_to(3); }
                if inp.key_pressed(egui::Key::Num3) { self.fly_to(4); }
                if inp.key_pressed(egui::Key::Num4) { self.fly_to(5); }
                if inp.key_pressed(egui::Key::Num5) { self.fly_to(6); }
                if inp.key_pressed(egui::Key::Num6) { self.fly_to(7); }
                if inp.key_pressed(egui::Key::Num7) { self.fly_to(8); }
                if inp.key_pressed(egui::Key::Num8) { self.fly_to(9); }
                if inp.key_pressed(egui::Key::Num9) { self.fly_to(1); }
            });
            if let Some((k, m)) = toast_req {
                self.show_toast(k, m);
            }
        }

        // Compute exact f64 positions of ALL 349 celestial bodies in unified Milky Way space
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
        let screen_aspect = screen_rect.width() / screen_rect.height().max(1.0);
        // Multi-resolution & aspect-ratio breakpoints (see REQUIREMENTS.md):
        // - is_mobile (compact): iPhone Portrait & Landscape, iPad Portrait (<900w or <520h)
        // - is_short: landscape phones (<540h)
        // - is_ultrawide: 21:9 / 32:9 ultrawide displays (>2.05 aspect)
        let is_mobile = screen_rect.width() < 900.0 || screen_rect.height() < 520.0;
        let is_short = screen_rect.height() < 540.0;
        let is_ultrawide = screen_aspect > 2.05 && !is_short;

        // Larger touch targets on iPhone/iPad compact mode (>= 40pt hit area per UI craft spec)
        ctx.style_mut(|s| {
            s.spacing.interact_size.y = if is_mobile { 40.0 } else { 28.0 };
            s.spacing.button_padding = if is_mobile {
                egui::vec2(11.0, 8.0)
            } else {
                egui::vec2(9.0, 4.5)
            };
        });

        // High-speed clutter isolation (mirrors HTML solar-system.html!)
        let high_speed_focus = time_scale >= 86400.0;
        let sel_parent = self.bodies[self.selected_idx].parent_idx;

        let mut light_status_str: Option<String> = None;
        if self.visual_mode == VisualMode::LightWave && self.cam_dist_ly < 40.0 {
            let eff_scale = time_scale.min(3600.0);
            if eff_scale > 0.0 {
                self.light_elapsed_min = (self.light_elapsed_min + (dt * eff_scale) / 60.0) % 330.0;
            }
        }
        if self.visual_mode == VisualMode::HelicalVortex && time_scale > 0.0 {
            self.vortex_phase = (self.vortex_phase + dt * 0.45) % 10_000.0;
        }
        if self.visual_mode == VisualMode::Milkomeda {
            if time_scale > 0.0 {
                self.milkomeda_t = (self.milkomeda_t + dt * 0.045) % 1.0;
            }
            let gyr = 2.0 + self.milkomeda_t * 3.5;
            light_status_str = Some(if self.vi_lang {
                format!("Milkomeda: +{:.2} tỷ năm (M31 va chạm Ngân Hà)", gyr)
            } else {
                format!("Milkomeda: +{:.2} Gyr (M31-MW Merger)", gyr)
            });
        }

        // Full-bleed 3D wgpu Canvas
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(4, 5, 7)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let resp = ui.allocate_rect(rect, egui::Sense::click_and_drag());

                // Orbit 360° drag (ignore 2-finger pinch on iPhone)
                let multi_touch_active = ui.input(|i| i.multi_touch().is_some());
                if resp.dragged() && !multi_touch_active {
                    let delta = resp.drag_delta();
                    self.cam_yaw -= (delta.x as f64) * 0.0065;
                    self.cam_pitch = (self.cam_pitch + (delta.y as f64) * 0.0065).clamp(-1.52, 1.52);
                }

                // Smooth logarithmic scroll + iPhone 2-finger pinch zoom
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

                // Check if WASM lazy-loaded NASA iss.glb finished parsing
                let upload_iss = self.iss_pending_upload.lock().unwrap().take();
                if upload_iss.is_some() {
                    self.iss_ready = true;
                }

                // Multi-instance 3D PBR spacecraft draws (ALL 25 spacecraft render in true 3D, zero 2D billboards!)
                let mut mesh_draws: Vec<(u8, MeshInstance)> = Vec::with_capacity(28);
                let mut body_insts: Vec<(f64, BodyInstance)> = Vec::with_capacity(self.bodies.len() + 4);

                // Volumetric Galactic Core Warm Glow (style 10) + Fermi Bubbles (style 11) in Milky Way view!
                if self.cam_dist_ly > 200.0 {
                    let core_rel = DVec3::ZERO - cam_pos;
                    body_insts.push((
                        core_rel.length() + 100.0,
                        BodyInstance {
                            rel_pos: core_rel.as_vec3().to_array(),
                            radius: 13_500.0,
                            color: [1.0, 0.86, 0.56],
                            style_id: 10.0,
                            extra: [-1.0, 0.0, 0.0, 0.0],
                        },
                    ));
                }
                if self.cam_dist_ly > 2_000.0 && sim_year >= -4_500_000.0 {
                    for sign in [1.0_f64, -1.0_f64] {
                        let fpos = DVec3::new(0.0, sign * 11_500.0, 0.0);
                        let frel = fpos - cam_pos;
                        body_insts.push((
                            frel.length() + 50.0,
                            BodyInstance {
                                rel_pos: frel.as_vec3().to_array(),
                                radius: 10_800.0,
                                color: [0.61, 0.42, 0.66],
                                style_id: 11.0,
                                extra: [-1.0, 0.0, 0.0, 0.0],
                            },
                        ));
                    }
                }

                for (i, b) in self.bodies.iter().enumerate() {
                    let (pos_ly, exists) = positions[i];
                    if !exists {
                        continue;
                    }
                    if b.parent_idx.is_some() && self.cam_dist_ly > 15.0 {
                        continue;
                    }
                    // Hide oversized galactic-scale Milky Way landmarks when zoomed inside the Solar System!
                    if b.kind == BodyKind::Landmark && self.cam_dist_ly < 15.0 && i != self.selected_idx {
                        continue;
                    }
                    // High-speed isolation: hide whizzing moons/satellites around focused planet (or parent when focused on moon/craft)
                    if high_speed_focus {
                        if b.parent_idx == Some(self.selected_idx) && self.selected_idx != 1 {
                            continue;
                        }
                        if let Some(sp) = sel_parent {
                            if sp != 1 && (i == sp || (b.parent_idx == Some(sp) && i != self.selected_idx)) {
                                continue;
                            }
                        }
                    }

                    // Render ALL 25 spacecraft as true 3D PBR instanced meshes (with planet occlusion!)
                    if b.kind == BodyKind::Spacecraft {
                        let arch = spacecraft_archetype(b.id);
                        if arch != 0 || self.iss_ready {
                            // Hide spacecraft if occluded behind its parent planet (e.g. ISS behind Earth)
                            let mut occluded = false;
                            if let Some(pidx) = b.parent_idx {
                                if pidx != 1 {
                                    let ppos = positions[pidx].0;
                                    let prad = self.bodies[pidx].vis_radius_ly;
                                    occluded = occluded_by_sphere(cam_pos, pos_ly, ppos, prad);
                                }
                            }
                            if !occluded {
                                let rel = (pos_ly - cam_pos).as_vec3();
                                // Orient spacecraft naturally in world space (never camera-facing!)
                                let to_sun = (sun_pos - pos_ly).as_vec3();
                                let yaw = to_sun.x.atan2(to_sun.z) + (i as f32) * 0.35;
                                let pitch = if b.id == "iss" { 0.18 } else { 0.25 };
                                let scale = (b.vis_radius_ly * if i == self.selected_idx { 1.15 } else { 0.95 }) as f32;
                                mesh_draws.push((
                                    arch,
                                    MeshInstance {
                                        pos_scale: [rel.x, rel.y, rel.z, scale],
                                        rot: [yaw, pitch, 0.0, 0.0],
                                    },
                                ));
                            }
                            continue;
                        }
                    }

                    let rel = pos_ly - cam_pos;
                    let dist = rel.length();
                    let is_exo = b.kind == BodyKind::Landmark && is_exoplanet_landmark(b.id, b.name_en);
                    let style_id = match b.id {
                        "sun" => 1.0,
                        "earth" => 2.0,
                        "saturn" => 3.0,
                        "sgr-a" | "cygnus-x1" | "gaia-bh1" | "gaia-bh2" | "gaia-bh3"
                        | "v616-mon" | "grs1915" | "ss433" | "gro1655" | "cygnus-x3" => 4.0,
                        _ if b.kind == BodyKind::Spacecraft => 9.0,
                        _ if is_exo => 0.0, // Real 3D textured raycast exoplanet!
                        _ if b.kind == BodyKind::Landmark => {
                            let id = b.id;
                            let nm = b.name_en;
                            if nm.contains("Nebula") || nm.contains("Pillars") || nm.contains("Supernova")
                                || nm.contains("SNR") || nm.contains("Bubble")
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
                                6.0
                            } else if nm.contains("Cluster") || nm.contains("Cloud") || nm.contains("Galaxy")
                                || nm.contains("Messier") || nm.contains("Tucanae")
                                || nm.contains("Stream") || nm.contains("Overdensity") || nm.contains("Wanderer")
                                || nm.contains("Association") || nm.contains("Pleiades") || id == "lmc" || id == "smc"
                                || id == "omega-cen" || id == "arches" || id == "quintuplet" || id == "westerlund1"
                                || id == "westerlund2" || id == "trapezium" || id == "m24"
                            {
                                8.0
                            } else {
                                7.0
                            }
                        }
                        _ => 0.0,
                    };
                    let (tex_id, rot_hours, tilt_deg, atmo_str): (f32, f64, f32, f32) = match b.id {
                        "sun" => (0.0, 609.12, 7.25, 0.0),
                        "mercury" => (1.0, 1407.60, 0.03, 0.0),
                        "venus" => (2.0, -5832.50, 177.40, 0.45),
                        "earth" => (3.0, 23.9345, -23.44, 0.68),
                        "moon" => (6.0, 655.72, 6.68, 0.0),
                        "mars" => (7.0, 24.6229, 25.19, 0.32),
                        "jupiter" => (8.0, 9.9250, 3.13, 0.25),
                        "saturn" => (9.0, 10.6560, 26.73, 0.24),
                        "uranus" => (10.0, -17.2400, 97.77, 0.38),
                        "neptune" => (11.0, 16.1100, 28.32, 0.42),
                        "pluto" => (6.0, -153.290, 122.50, 0.12),
                        _ if is_exo => {
                            // Deterministic realistic planet texture tile for each exoplanet
                            let tiles = [1.0_f32, 2.0, 7.0, 8.0, 9.0, 10.0, 11.0];
                            let tile = tiles[i % tiles.len()];
                            (tile, 18.0 + (i % 20) as f64, 14.0, 0.42)
                        }
                        _ => (-1.0, 24.0, 0.0, 0.0),
                    };
                    let spin_rad = if style_id >= 6.0 {
                        (i as f32) * 2.399_963
                    } else if b.id == "earth" {
                        let utc_sec = self.sim_unix_sec.rem_euclid(86400.0);
                        let subsolar_lon = (12.0 - utc_sec / 3600.0) * 15.0_f64.to_radians();
                        let sun_dir = (sun_pos - pos_ly).normalize();
                        let sun_az = (-sun_dir.z).atan2(sun_dir.x);
                        (sun_az - subsolar_lon) as f32
                    } else {
                        ((days_since_j2000 * 24.0 / rot_hours).rem_euclid(1.0) * std::f64::consts::TAU) as f32
                    };
                    let rad = if b.id == "sun" && self.cam_dist_ly > 20.0 {
                        (self.cam_dist_ly * 0.008).min(380.0) as f32
                    } else if b.kind == BodyKind::Spacecraft {
                        (b.vis_radius_ly * 0.52) as f32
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

                // Build 3D orbit lines + Visual Modes (Light Wave c, Habitable Zone) + Distance Ruler
                let mut lines: Vec<LineVertex> = Vec::with_capacity(4096);
                if self.show_orbits {
                    if self.cam_dist_ly < 40.0 {
                        // Major planets + selected body J2000 ellipses
                        for (i, b) in self.bodies.iter().enumerate() {
                            let is_sel = i == self.selected_idx;
                            if b.parent_idx == Some(1) && b.period_days > 0.0 && (b.kind == BodyKind::Planet || is_sel || matches!(b.id, "pluto" | "halley")) {
                                let col = if is_sel {
                                    [0.83, 0.66, 0.33, 0.78]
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
                            // Interstellar escape trajectory rays for the 5 probes!
                            if matches!(b.id, "voyager1" | "voyager2" | "pioneer10" | "pioneer11" | "newhorizons") && positions[i].1 {
                                let col = [b.color[0], b.color[1], b.color[2], 0.52];
                                let p0 = (sun_pos - cam_pos).as_vec3().to_array();
                                let p1 = (positions[i].0 - cam_pos).as_vec3().to_array();
                                lines.push(LineVertex { rel_pos: p0, color: col });
                                lines.push(LineVertex { rel_pos: p1, color: col });
                            }
                            // Physical Dual Comet Tails (Anti-Solar Ion Tail + Velocity-Curved Dust Tail!)
                            if b.kind == BodyKind::Comet && positions[i].1 {
                                let cpos = positions[i].0;
                                let away = (cpos - sun_pos).normalize_or_zero();
                                let dist_ss = (cpos - sun_pos).length() / SS_UNIT_LY;
                                // Brighter & longer when closer to Sun (1 / r^0.65)
                                let strength = (28.0 / dist_ss.max(6.0)).powf(0.65).clamp(0.25, 2.2);
                                let tail_len = (2.6 * strength) * SS_UNIT_LY;
                                // 1. Straight blue-cyan Ion tail pointing directly away from Sun
                                let segs = 8;
                                for s in 0..segs {
                                    let t0 = s as f64 / segs as f64;
                                    let t1 = (s + 1) as f64 / segs as f64;
                                    let p0 = (cpos + away * (tail_len * 1.15 * t0) - cam_pos).as_vec3().to_array();
                                    let p1 = (cpos + away * (tail_len * 1.15 * t1) - cam_pos).as_vec3().to_array();
                                    let a = ((1.0 - t0) * 0.78 * strength.min(1.2)) as f32;
                                    lines.push(LineVertex { rel_pos: p0, color: [0.45, 0.80, 1.0, a] });
                                    lines.push(LineVertex { rel_pos: p1, color: [0.35, 0.72, 1.0, a * 0.7] });
                                }
                                // 2. Curved warm cream Dust tail lagging behind orbital velocity vector
                                let vel_dir = if b.period_days > 0.0 {
                                    let next_p = sun_pos + kepler_offset_ly(b, days_since_j2000 + 2.0);
                                    (next_p - cpos).normalize_or_zero()
                                } else {
                                    away
                                };
                                for s in 0..segs {
                                    let t0 = s as f64 / segs as f64;
                                    let t1 = (s + 1) as f64 / segs as f64;
                                    let off0 = away * (tail_len * 0.92 * t0) - vel_dir * (tail_len * 0.36 * t0 * t0);
                                    let off1 = away * (tail_len * 0.92 * t1) - vel_dir * (tail_len * 0.36 * t1 * t1);
                                    let p0 = (cpos + off0 - cam_pos).as_vec3().to_array();
                                    let p1 = (cpos + off1 - cam_pos).as_vec3().to_array();
                                    let a = ((1.0 - t0) * 0.68 * strength.min(1.2)) as f32;
                                    lines.push(LineVertex { rel_pos: p0, color: [0.98, 0.86, 0.62, a] });
                                    lines.push(LineVertex { rel_pos: p1, color: [0.94, 0.78, 0.50, a * 0.65] });
                                }
                            }
                        }
                    } else {
                        push_circle_lines(&mut lines, DVec3::ZERO, cam_pos, SOLAR_GAL_R_LY, 65.0, 128, [0.83, 0.66, 0.33, 0.36]);
                    }
                }

                // Visual Mode: Speed of Light Wavefront (c)
                if self.visual_mode == VisualMode::LightWave && self.cam_dist_ly < 40.0 {
                    let mut r_vis = 74.0;
                    let mut next_stop = LIGHT_STOPS[LIGHT_STOPS.len() - 1];
                    for idx in 0..LIGHT_STOPS.len() - 1 {
                        let (t0, r0, _, _) = LIGHT_STOPS[idx];
                        let (t1, r1, _, _) = LIGHT_STOPS[idx + 1];
                        if self.light_elapsed_min <= t1 {
                            r_vis = r0 + ((self.light_elapsed_min - t0) / (t1 - t0)) * (r1 - r0);
                            next_stop = LIGHT_STOPS[idx + 1];
                            break;
                        }
                    }
                    let r_ly = r_vis * SS_UNIT_LY;
                    push_circle_lines(&mut lines, sun_pos, cam_pos, r_ly, 0.0, 144, [0.996, 0.941, 0.541, 0.92]);
                    // Orthogonal vertical meridian rings for 3D light-sphere feel
                    let segs = 72;
                    for s in 0..segs {
                        let a0 = (s as f64 / segs as f64) * std::f64::consts::TAU;
                        let a1 = ((s + 1) as f64 / segs as f64) * std::f64::consts::TAU;
                        let c = [0.996, 0.941, 0.541, 0.24];
                        let p0 = (sun_pos + DVec3::new(a0.cos() * r_ly, a0.sin() * r_ly, 0.0) - cam_pos).as_vec3().to_array();
                        let p1 = (sun_pos + DVec3::new(a1.cos() * r_ly, a1.sin() * r_ly, 0.0) - cam_pos).as_vec3().to_array();
                        lines.push(LineVertex { rel_pos: p0, color: c });
                        lines.push(LineVertex { rel_pos: p1, color: c });
                    }
                    let hrs = (self.light_elapsed_min / 60.0).floor() as u32;
                    let mins = (self.light_elapsed_min % 60.0).floor() as u32;
                    let secs = ((self.light_elapsed_min * 60.0) % 60.0).floor() as u32;
                    let rem = (next_stop.0 - self.light_elapsed_min).max(0.0);
                    let nxt = if self.vi_lang { next_stop.2 } else { next_stop.3 };
                    light_status_str = Some(format!(
                        "{}{:02}m {:02}s -> {} (-{:.1}m)",
                        if hrs > 0 { format!("{}h ", hrs) } else { String::new() },
                        mins, secs, nxt, rem
                    ));
                } else if self.visual_mode == VisualMode::LightWave && self.cam_dist_ly >= 40.0 {
                    // Milky Way Radio / Light Sphere expanding from Solar System at real c (1 ly/yr!)
                    let yr_since_radio = (sim_year - 1900.0).max(1.0);
                    let r_ly = (yr_since_radio % 50_000.0).max(20.0);
                    push_circle_lines(&mut lines, sun_pos, cam_pos, r_ly, 0.0, 128, [0.996, 0.941, 0.541, 0.88]);
                    let segs = 72;
                    for s in 0..segs {
                        let a0 = (s as f64 / segs as f64) * std::f64::consts::TAU;
                        let a1 = ((s + 1) as f64 / segs as f64) * std::f64::consts::TAU;
                        let c = [0.996, 0.941, 0.541, 0.26];
                        let p0 = (sun_pos + DVec3::new(a0.cos() * r_ly, a0.sin() * r_ly, 0.0) - cam_pos).as_vec3().to_array();
                        let p1 = (sun_pos + DVec3::new(a1.cos() * r_ly, a1.sin() * r_ly, 0.0) - cam_pos).as_vec3().to_array();
                        lines.push(LineVertex { rel_pos: p0, color: c });
                        lines.push(LineVertex { rel_pos: p1, color: c });
                    }
                    light_status_str = Some(if self.vi_lang {
                        format!("Bong bóng ánh sáng (c): {:.1} ly từ Trái Đất", r_ly)
                    } else {
                        format!("Light Sphere (c): {:.1} ly from Earth", r_ly)
                    });
                }

                // Visual Mode: Habitable Zone & Frost Line (SS) / Galactic Habitable Zone (MW)
                if self.visual_mode == VisualMode::Habitable {
                    if self.cam_dist_ly < 40.0 {
                        for k in 0..=8 {
                            let r = (14.0 + (k as f64) * 0.6) * SS_UNIT_LY;
                            let a = if k == 0 || k == 8 { 0.65 } else { 0.26 };
                            push_circle_lines(&mut lines, sun_pos, cam_pos, r, -0.12 * SS_UNIT_LY, 112, [0.204, 0.827, 0.600, a]);
                        }
                        // Ice-blue Frost Line (25.0 SS units)
                        push_circle_lines(&mut lines, sun_pos, cam_pos, 25.0 * SS_UNIT_LY, -0.08 * SS_UNIT_LY, 128, [0.576, 0.773, 0.992, 0.75]);
                    } else {
                        for k in 0..=6 {
                            let r = 23_000.0 + (k as f64) * 1_166.0;
                            let a = if k == 0 || k == 6 { 0.58 } else { 0.24 };
                            push_circle_lines(&mut lines, DVec3::ZERO, cam_pos, r, 65.0, 128, [0.204, 0.827, 0.600, a]);
                        }
                    }
                }

                // Visual Mode: Helical Vortex 60° (Sun + 8 Planets corkscrewing through the Milky Way!)
                if self.visual_mode == VisualMode::HelicalVortex && self.cam_dist_ly < 40.0 {
                    // 60° inclination relative to ecliptic plane (Sun moving at 220 km/s through Orion Arm)
                    let axis = DVec3::new(0.0, 0.5_f64, 0.866_025_4);
                    let trail_len = 84.0 * SS_UNIT_LY;
                    let segs = 72usize;
                    // Sun's central golden trajectory beam
                    for s in 0..segs {
                        let t0 = s as f64 / segs as f64;
                        let t1 = (s + 1) as f64 / segs as f64;
                        let p0 = (sun_pos - axis * (t0 * trail_len) - cam_pos).as_vec3().to_array();
                        let p1 = (sun_pos - axis * (t1 * trail_len) - cam_pos).as_vec3().to_array();
                        let a = ((1.0 - t0) * 0.72) as f32;
                        lines.push(LineVertex { rel_pos: p0, color: [1.0, 0.78, 0.28, a] });
                        lines.push(LineVertex { rel_pos: p1, color: [1.0, 0.78, 0.28, a * 0.85] });
                    }
                    // 8 Planets leaving helical corkscrew trails behind their instantaneous orbits
                    for b in self.bodies.iter() {
                        if b.parent_idx != Some(1) || b.kind != BodyKind::Planet || b.period_days <= 0.0 {
                            continue;
                        }
                        // Inner planets coil tightly, outer planets sweep grand arcs
                        let rewind_days = (b.period_days * 2.2).min(9500.0);
                        for s in 0..segs {
                            let t0 = s as f64 / segs as f64;
                            let t1 = (s + 1) as f64 / segs as f64;
                            let off0 = kepler_offset_ly(b, days_since_j2000 - t0 * rewind_days) - axis * (t0 * trail_len);
                            let off1 = kepler_offset_ly(b, days_since_j2000 - t1 * rewind_days) - axis * (t1 * trail_len);
                            let p0 = (sun_pos + off0 - cam_pos).as_vec3().to_array();
                            let p1 = (sun_pos + off1 - cam_pos).as_vec3().to_array();
                            let a = ((1.0 - t0) * 0.82) as f32;
                            lines.push(LineVertex { rel_pos: p0, color: [b.color[0], b.color[1], b.color[2], a] });
                            lines.push(LineVertex { rel_pos: p1, color: [b.color[0], b.color[1], b.color[2], a * 0.88] });
                        }
                    }
                }

                // Visual Mode: Einstein Spacetime Gravity Well (3D Warped Wireframe Mesh)
                if self.visual_mode == VisualMode::GravityWell && self.cam_dist_ly < 40.0 {
                    let n = 28usize;
                    let half = 68.0 * SS_UNIT_LY;
                    // Collect major gravity sources: Sun, Earth, Jupiter, Saturn
                    let mut wells: Vec<(DVec3, f64, f64)> = Vec::with_capacity(4);
                    wells.push((sun_pos, 18.0 * SS_UNIT_LY, 4.8 * SS_UNIT_LY));
                    for (idx, b) in self.bodies.iter().enumerate() {
                        match b.id {
                            "jupiter" => wells.push((positions[idx].0, 4.2 * SS_UNIT_LY, 2.2 * SS_UNIT_LY)),
                            "saturn" => wells.push((positions[idx].0, 2.6 * SS_UNIT_LY, 2.0 * SS_UNIT_LY)),
                            "earth" => wells.push((positions[idx].0, 1.3 * SS_UNIT_LY, 1.4 * SS_UNIT_LY)),
                            _ => {}
                        }
                    }
                    let sample_well = |gx: usize, gz: usize| -> (DVec3, f32) {
                        let fx = (gx as f64 / n as f64) * 2.0 - 1.0;
                        let fz = (gz as f64 / n as f64) * 2.0 - 1.0;
                        let wx = sun_pos.x + fx * half;
                        let wz = sun_pos.z + fz * half;
                        let mut dep = 0.0_f64;
                        for &(wp, gm, eps) in &wells {
                            let dx = wx - wp.x;
                            let dz = wz - wp.z;
                            let r = (dx * dx + dz * dz + eps * eps).sqrt();
                            dep += gm * eps / r;
                        }
                        let depth_norm = (dep / (18.0 * SS_UNIT_LY)).clamp(0.0, 1.0) as f32;
                        (DVec3::new(wx, sun_pos.y - 1.2 * SS_UNIT_LY - dep, wz), depth_norm)
                    };
                    let well_color = |d: f32| -> [f32; 4] {
                        // Cool Astrolabe slate-blue in flat spacetime -> warm brass/gold deep inside gravity well
                        let r = 0.28 + d * 0.68;
                        let g = 0.52 + d * 0.24;
                        let b = 0.82 - d * 0.56;
                        let a = 0.22 + d * 0.56;
                        [r, g, b, a]
                    };
                    for i in 0..=n {
                        for j in 0..n {
                            // X-direction grid lines
                            let (p0, d0) = sample_well(j, i);
                            let (p1, d1) = sample_well(j + 1, i);
                            lines.push(LineVertex { rel_pos: (p0 - cam_pos).as_vec3().to_array(), color: well_color(d0) });
                            lines.push(LineVertex { rel_pos: (p1 - cam_pos).as_vec3().to_array(), color: well_color(d1) });
                            // Z-direction grid lines
                            let (q0, e0) = sample_well(i, j);
                            let (q1, e1) = sample_well(i, j + 1);
                            lines.push(LineVertex { rel_pos: (q0 - cam_pos).as_vec3().to_array(), color: well_color(e0) });
                            lines.push(LineVertex { rel_pos: (q1 - cam_pos).as_vec3().to_array(), color: well_color(e1) });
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

                // Compute Andromeda M31 position during Milkomeda +4.5B yr merger mode
                let m31_offset = if self.visual_mode == VisualMode::Milkomeda {
                    let t = self.milkomeda_t;
                    // Smooth inspiral from [130k, 42k, -110k] -> close passage -> merger near [0, 0, 0]
                    let decay = (1.0 - t).powf(1.35);
                    let ang = t * std::f64::consts::TAU * 0.85;
                    let m31_pos = DVec3::new(
                        decay * (130_000.0 * ang.cos() + 35_000.0 * ang.sin()),
                        decay * 42_000.0 * (1.0 - 0.5 * t),
                        decay * (-110_000.0 * ang.cos() + 45_000.0 * ang.sin()),
                    );
                    let m31_rel = m31_pos - cam_pos;
                    [m31_rel.x as f32, m31_rel.y as f32, m31_rel.z as f32, 1.0]
                } else {
                    [0.0, 0.0, 0.0, 0.0]
                };

                let uniforms = Uniforms {
                    view_proj: view_proj.to_cols_array_2d(),
                    cam_right: [cam_right.x, cam_right.y, cam_right.z, 0.0],
                    cam_up: [cam_up.x, cam_up.y, cam_up.z, 0.0],
                    cam_pos_gal: [cam_pos.x as f32, cam_pos.y as f32, cam_pos.z as f32, 0.0],
                    sun_rel: [
                        (sun_pos.x - cam_pos.x) as f32,
                        (sun_pos.y - cam_pos.y) as f32,
                        (sun_pos.z - cam_pos.z) as f32,
                        0.0,
                    ],
                    params: [
                        gal_angle as f32,
                        elapsed_s,
                        if self.full_bright { 1.0 } else { 0.0 },
                        self.cam_dist_ly as f32,
                    ],
                    m31_offset,
                };

                ui.painter().add(egui_wgpu::Callback::new_paint_callback(
                    rect,
                    CosmicPaintCallback {
                        uniforms,
                        bodies: gpu_bodies,
                        lines,
                        draw_stars: true,
                        mesh_draws,
                        upload_iss,
                    },
                ));

                // Project visible 3D floating labels + compute unified hover/click hit
                let painter = ui.painter();
                let mut placed_lbls: Vec<egui::Rect> = Vec::with_capacity(24);
                let mut clickable_lbls: Vec<(usize, egui::Rect)> = Vec::with_capacity(24);
                let in_galactic = self.cam_dist_ly > 15.0;
                let close_planet_inspect = !in_galactic && self.selected_idx != 1 && self.cam_dist_ly < 0.0012;
                let fast_ss_overview = !in_galactic && self.selected_idx == 1 && time_scale >= 2_592_000.0;

                if !self.cinema_mode {
                    let max_labels = if is_mobile { 13 } else if is_ultrawide { 28 } else { 22 };
                    let font_id = egui::FontId::proportional(if is_mobile { 11.0 } else { 11.5 });
                    let mut cand: Vec<(u8, f64, usize)> = Vec::with_capacity(64);
                    for (i, b) in self.bodies.iter().enumerate() {
                        let (pos_ly, exists) = positions[i];
                        if !exists { continue; }
                        if in_galactic && b.parent_idx.is_some() { continue; }
                        if !in_galactic && b.kind == BodyKind::Landmark && i != self.selected_idx { continue; }
                        let is_escape = matches!(b.id, "voyager1" | "voyager2" | "pioneer10" | "pioneer11" | "newhorizons");
                        if fast_ss_overview && !is_escape && i != self.selected_idx { continue; }
                        if close_planet_inspect && i != self.selected_idx && b.kind != BodyKind::Planet && b.parent_idx != Some(self.selected_idx) {
                            continue;
                        }
                        if high_speed_focus && b.parent_idx == Some(self.selected_idx) && self.selected_idx != 1 {
                            continue;
                        }
                        let prio = if i == self.selected_idx {
                            0
                        } else if b.id == "sun" || b.id == "sgr-a" || b.kind == BodyKind::Planet || is_escape {
                            1
                        } else if matches!(b.id, "moon" | "iss" | "jwst" | "halley" | "pluto" | "polaris" | "orion-nebula" | "pillars" | "crab-nebula" | "omega-cen" | "lmc" | "betelgeuse" | "sirius") {
                            2
                        } else {
                            3
                        };
                        cand.push((prio, pos_ly.distance_squared(cam_pos), i));
                    }
                    cand.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)));

                    let hover_pt = if !is_mobile && !resp.dragged() { resp.hover_pos() } else { None };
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
                        let base_txt = (if self.vi_lang { b.name_vi } else { b.name_en }).split(" (").next().unwrap_or("");
                        let display_txt = if matches!(b.id, "voyager1" | "voyager2" | "pioneer10" | "pioneer11" | "newhorizons") {
                            let (au26, rate) = match b.id {
                                "voyager1" => (166.0, 3.57),
                                "voyager2" => (139.0, 3.24),
                                "pioneer10" => (137.0, 2.51),
                                "pioneer11" => (116.0, 2.36),
                                _ => (62.0, 2.90),
                            };
                            let live_au = (au26 + (sim_year - 2026.97) * rate).max(1.0);
                            if live_au >= 6324.0 {
                                format!("{} · {:.2} ly", base_txt, live_au / 63_241.077)
                            } else {
                                format!("{} · {:.1} AU", base_txt, live_au)
                            }
                        } else {
                            base_txt.to_owned()
                        };
                        let galley = painter.layout_no_wrap(
                            display_txt,
                            font_id.clone(),
                            if is_sel { egui::Color32::from_rgb(212, 168, 83) } else { egui::Color32::from_rgb(232, 238, 245) },
                        );
                        let pos = egui::pos2(sx + 10.0, sy - galley.size().y * 0.5);
                        let pill = egui::Rect::from_min_size(pos - egui::vec2(5.0, 2.0), galley.size() + egui::vec2(10.0, 4.0));
                        if !is_sel && placed_lbls.iter().any(|r| r.intersects(pill.expand(3.0))) {
                            continue;
                        }
                        let is_hov = hover_pt.is_some_and(|hp| pill.expand(2.0).contains(hp));
                        placed_lbls.push(pill);
                        clickable_lbls.push((i, pill));
                        painter.rect(
                            pill,
                            3.5,
                            egui::Color32::from_rgba_unmultiplied(10, 12, 16, 224),
                            egui::Stroke::new(
                                1.0_f32,
                                if is_sel || is_hov {
                                    egui::Color32::from_rgb(212, 168, 83)
                                } else {
                                    egui::Color32::from_rgba_unmultiplied(255, 255, 255, 58)
                                },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        painter.galley(pos, galley, egui::Color32::WHITE);
                    }
                }

                // Unified 2D screen-space pick helper (checks label pills first, then 3D body centers)
                let pick_at = |pt: egui::Pos2, rad: f32| -> Option<usize> {
                    if let Some((idx, _)) = clickable_lbls.iter().find(|(_, r)| r.expand(4.0).contains(pt)) {
                        return Some(*idx);
                    }
                    let mut best: Option<(usize, f32)> = None;
                    for (i, b) in self.bodies.iter().enumerate() {
                        let (pos_ly, exists) = positions[i];
                        if !exists { continue; }
                        if in_galactic && b.parent_idx.is_some() { continue; }
                        if !in_galactic && b.kind == BodyKind::Landmark && i != self.selected_idx { continue; }
                        let rel = (pos_ly - cam_pos).as_vec3();
                        let clip = view_proj * glam::Vec4::new(rel.x, rel.y, rel.z, 1.0);
                        if clip.w > 0.0 {
                            let ndc = clip.truncate() / clip.w;
                            if ndc.z >= 0.0 && ndc.z <= 1.0 {
                                let sx = rect.left() + (ndc.x * 0.5 + 0.5) * rect.width();
                                let sy = rect.top() + (0.5 - ndc.y * 0.5) * rect.height();
                                let d = pt.distance(egui::pos2(sx, sy));
                                if d <= rad && best.is_none_or(|(_, bd)| d < bd) {
                                    best = Some((i, d));
                                }
                            }
                        }
                    }
                    best.map(|x| x.0)
                };

                // Desktop Hover Tooltip (#hover-tip) & Pointer Cursor
                let mut hovered_idx: Option<usize> = None;
                if !is_mobile && !self.cinema_mode && !resp.dragged() {
                    if let Some(hp) = resp.hover_pos() {
                        hovered_idx = pick_at(hp, 24.0);
                        if let Some(hi) = hovered_idx {
                            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                            let hb = &self.bodies[hi];
                            let hname = (if self.vi_lang { hb.name_vi } else { hb.name_en }).split(" (").next().unwrap_or("");
                            let hdist = if hb.au > 0.0 {
                                format!(" · {:.2} AU", hb.au)
                            } else if let Some((_, _, dly)) = hb.gal_lbd {
                                format!(" · {:.0} ly", dly)
                            } else {
                                String::new()
                            };
                            let tip_txt = format!("{}{}", hname, hdist);
                            let g = painter.layout_no_wrap(tip_txt, egui::FontId::proportional(11.5), egui::Color32::from_rgb(236, 239, 244));
                            let tx = (hp.x + 14.0).min(rect.right() - g.size().x - 20.0);
                            let ty = (hp.y - 12.0).clamp(rect.top() + 12.0, rect.bottom() - 32.0);
                            let t_rect = egui::Rect::from_min_size(egui::pos2(tx - 6.0, ty - 3.0), g.size() + egui::vec2(12.0, 6.0));
                            painter.rect(
                                t_rect,
                                4.0,
                                egui::Color32::from_rgba_unmultiplied(12, 14, 18, 238),
                                egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(212, 168, 83, 180)),
                                egui::StrokeKind::Inside,
                            );
                            painter.galley(egui::pos2(tx, ty), g, egui::Color32::WHITE);
                        } else {
                            ctx.set_cursor_icon(egui::CursorIcon::Grab);
                        }
                    }
                } else if resp.dragged() && !is_mobile {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                }

                // Single-click / tap body or label picking
                if resp.clicked() {
                    if let Some(tap_pos) = resp.interact_pointer_pos() {
                        let pick_r = if is_mobile { 40.0_f32 } else { 26.0_f32 };
                        if let Some(hit_idx) = pick_at(tap_pos, pick_r) {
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

                // Double-click empty space -> Zoom out cleanly to Overview!
                if resp.double_clicked() && hovered_idx.is_none() {
                    if !in_galactic && self.selected_idx != 1 {
                        self.fly_to(1);
                    } else if self.selected_idx == 1 {
                        self.fly_to(0);
                    }
                }
            });

        // --- CINEMA MODE EXIT PILL ---
        if self.cinema_mode {
            egui::Area::new(egui::Id::new("cinema_exit"))
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -18.0))
                .show(ctx, |ui| {
                    if ui.button(if self.vi_lang { "Thoát Cinema Mode (H)" } else { "Exit Cinema Mode (H)" }).clicked() {
                        self.cinema_mode = false;
                    }
                });
            ctx.request_repaint();
            return;
        }

        // --- TOP-LEFT OBSERVATORY TELEMETRY CARD (Obsidian-Glass + Pulsing LIVE Badge + Real Calendar Clock!) ---
        let sel_name: &'static str = if self.vi_lang { self.bodies[self.selected_idx].name_vi } else { self.bodies[self.selected_idx].name_en };
        let sel_summary: &'static str = if self.vi_lang { self.bodies[self.selected_idx].summary_vi } else { self.bodies[self.selected_idx].summary_en };
        let realm_lbl = if self.cam_dist_ly > 20.0 {
            if self.vi_lang { "Dải Ngân Hà" } else { "Milky Way" }
        } else {
            if self.vi_lang { "Hệ Mặt Trời" } else { "Solar System" }
        };
        let cal_str = format_calendar(self.sim_unix_sec, self.vi_lang);
        let live_ok = self.is_live_now && self.speed_idx == 0;

        egui::Area::new(egui::Id::new("hud_top"))
            .fixed_pos(egui::pos2(10.0, 14.0))
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .corner_radius(if is_mobile { 12.0 } else { 8.0 })
                    .inner_margin(egui::Margin::symmetric(11, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            // Painted 3x15 Astrolabe Brass indicator bar
                            let (bar_rect, _) = ui.allocate_exact_size(egui::vec2(3.0, 15.0), egui::Sense::hover());
                            ui.painter().rect_filled(bar_rect, 1.5, egui::Color32::from_rgb(212, 168, 83));
                            ui.label(
                                egui::RichText::new(sel_name.split(" (").next().unwrap_or(sel_name))
                                    .strong()
                                    .size(if is_mobile { 13.5 } else { 14.5 })
                                    .color(egui::Color32::from_rgb(236, 239, 244)),
                            );
                            // Pulsing Green LIVE / Amber TIME-WARP status pill!
                            let pulse = 0.45 + 0.55 * (0.5 + 0.5 * (elapsed_s * 4.2).sin());
                            let badge_col = if live_ok {
                                egui::Color32::from_rgb(74, 222, 128)
                            } else {
                                egui::Color32::from_rgb(212, 168, 83)
                            };
                            let (dot_r, _) = ui.allocate_exact_size(egui::vec2(8.0, 10.0), egui::Sense::hover());
                            ui.painter().circle_filled(
                                dot_r.center(),
                                3.0,
                                egui::Color32::from_rgba_unmultiplied(
                                    badge_col.r(),
                                    badge_col.g(),
                                    badge_col.b(),
                                    (pulse * 255.0) as u8,
                                ),
                            );
                            let badge_txt = if live_ok {
                                if self.vi_lang { "THỰC TẾ" } else { "LIVE" }
                            } else if self.vi_lang {
                                "MÔ PHỎNG"
                            } else {
                                "WARP"
                            };
                            ui.label(egui::RichText::new(badge_txt).size(10.5).strong().color(badge_col));

                            if is_mobile {
                                let icon = if self.mobile_hud_expanded { "^" } else { "v" };
                                if ui.small_button(icon).clicked() {
                                    self.mobile_hud_expanded = !self.mobile_hud_expanded;
                                }
                            }
                        });
                        if let Some(ref lstr) = light_status_str {
                            ui.label(egui::RichText::new(format!("c: {}", lstr)).size(11.0).color(egui::Color32::from_rgb(254, 240, 138)));
                        }
                        if !is_mobile || self.mobile_hud_expanded {
                            ui.add_space(4.0);
                            let kcol = egui::Color32::from_rgb(139, 149, 165);
                            egui::Grid::new("kv_grid").num_columns(2).spacing([14.0, 3.0]).show(ui, |ui| {
                                ui.label(egui::RichText::new(if self.vi_lang { "Vùng" } else { "Scale" }).color(kcol).size(11.5));
                                ui.label(egui::RichText::new(realm_lbl).color(egui::Color32::from_rgb(212, 168, 83)).size(11.5));
                                ui.end_row();
                                ui.label(egui::RichText::new(if self.vi_lang { "Thời gian" } else { "Epoch" }).color(kcol).size(11.5));
                                ui.label(egui::RichText::new(cal_str).size(11.5));
                                ui.end_row();
                                ui.label(egui::RichText::new(if self.vi_lang { "Tầm nhìn" } else { "Distance" }).color(kcol).size(11.5));
                                ui.label(egui::RichText::new(self.format_distance(self.cam_dist_ly)).size(11.5));
                                ui.end_row();
                                ui.label(egui::RichText::new(if self.vi_lang { "Dữ liệu" } else { "Catalog" }).color(kcol).size(11.5));
                                ui.label(
                                    egui::RichText::new(format!("{} POI · {}K · {:.0} FPS", self.bodies.len(), self.star_count / 1000, self.fps))
                                        .color(egui::Color32::from_rgb(138, 176, 212))
                                        .size(11.5),
                                );
                                ui.end_row();
                            });
                        }
                    });
            });

        // --- HISTORICAL EPOCH BANNER ---
        if self.epoch_idx > 0 && !self.measure_mode {
            let (_, _, t_vi, t_en, d_vi, d_en) = EPOCHS[self.epoch_idx];
            egui::Area::new(egui::Id::new("epoch_banner"))
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, if is_mobile { 64.0 } else { 14.0 }))
                .show(ctx, |ui| {
                    egui::Frame::window(ui.style())
                        .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(212, 168, 83, 140)))
                        .corner_radius(8.0)
                        .inner_margin(9.0)
                        .show(ui, |ui| {
                            ui.set_max_width(if is_mobile { screen_rect.width() - 24.0 } else { 440.0 });
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(if self.vi_lang { t_vi } else { t_en }).strong().color(egui::Color32::from_rgb(212, 168, 83)));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button(if self.vi_lang { "Về Hiện tại" } else { "Live" }).clicked() {
                                        self.apply_epoch(0);
                                    }
                                });
                            });
                            ui.label(egui::RichText::new(if self.vi_lang { d_vi } else { d_en }).size(11.5).color(egui::Color32::from_rgb(216, 222, 233)));
                        });
                });
        }

        // --- KEY TOAST NOTIFICATION (top-center, 1.35s) ---
        if let Some((ref k, ref m, ts)) = self.toast {
            if now.duration_since(ts).as_secs_f32() < 1.35 {
                egui::Area::new(egui::Id::new("key_toast"))
                    .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, if is_mobile { 60.0 } else { 16.0 }))
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::window(ui.style())
                            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(212, 168, 83, 150)))
                            .corner_radius(999.0)
                            .inner_margin(egui::Margin::symmetric(12, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(format!("[{}]", k)).strong().color(egui::Color32::from_rgb(212, 168, 83)).size(11.5));
                                    ui.label(egui::RichText::new(m).size(11.5));
                                });
                            });
                    });
            } else {
                self.toast = None;
            }
        }

        // --- DISTANCE RULER BANNER ---
        if self.measure_mode {
            egui::Area::new(egui::Id::new("measure_hud"))
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, if is_mobile { 64.0 } else { 14.0 }))
                .show(ctx, |ui| {
                    egui::Frame::window(ui.style()).corner_radius(8.0).inner_margin(8.0).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let label = match (self.measure_a, self.measure_b) {
                                (Some(a), Some(b)) => {
                                    let d = positions[a].0.distance(positions[b].0);
                                    let na = (if self.vi_lang { self.bodies[a].name_vi } else { self.bodies[a].name_en }).split(" (").next().unwrap_or("");
                                    let nb = (if self.vi_lang { self.bodies[b].name_vi } else { self.bodies[b].name_en }).split(" (").next().unwrap_or("");
                                    format!("{} <-> {}: {}", na, nb, self.format_distance(d))
                                }
                                (Some(a), None) => format!("A: {} -> ...", self.bodies[a].name_vi.split(" (").next().unwrap_or("")),
                                _ => (if self.vi_lang { "Chọn 2 thiên thể để đo khoảng cách..." } else { "Pick 2 bodies to measure distance..." }).to_string(),
                            };
                            ui.label(egui::RichText::new(label).color(egui::Color32::from_rgb(212, 168, 83)).strong());
                            if ui.small_button("×").clicked() {
                                self.measure_mode = false;
                                self.measure_a = None;
                                self.measure_b = None;
                            }
                        });
                    });
                });
        }

        // --- SEARCHABLE ASTRO-WIKI & 349 POI DIRECTORY (with Earth-Scale Cards!) ---
        if self.show_wiki {
            let mut fly_req: Option<usize> = None;
            let mut measure_req: Option<usize> = None;
            let sel_b = &self.bodies[self.selected_idx];
            let sel_id = sel_b.id;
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
                    .fill(egui::Color32::from_rgba_unmultiplied(11, 13, 18, 245))
                    .corner_radius(if is_mobile { 14.0 } else { 8.0 })
                    .inner_margin(12.0)
                    .show(ui, |ui| {
                        let panel_w = if is_mobile {
                            (screen_rect.width() - 20.0).min(460.0)
                        } else {
                            356.0
                        };
                        let body_h = if is_short {
                            (screen_rect.height() - 120.0).clamp(180.0, 320.0)
                        } else if is_mobile {
                            (screen_rect.height() * 0.56).clamp(280.0, 560.0)
                        } else {
                            (screen_rect.height() - 180.0).clamp(320.0, 760.0)
                        };
                        ui.set_width(panel_w);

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
                            let sel_b_vi = self.bodies[self.selected_idx].name_vi;
                            let sel_b_en = self.bodies[self.selected_idx].name_en;
                            self.wiki_cache.ensure_fetched(ctx, sel_id, sel_b_vi, sel_b_en, self.vi_lang);
                            let wiki_snap = self.wiki_cache.snapshot(ctx, sel_id, self.vi_lang);

                            egui::ScrollArea::vertical()
                                .min_scrolled_height(body_h)
                                .max_height(body_h)
                                .show(ui, |ui| {
                                ui.label(egui::RichText::new(sel_name).strong().size(16.0).color(egui::Color32::from_rgb(212, 168, 83)));
                                ui.label(egui::RichText::new(sel_kind_lbl).size(11.5).color(egui::Color32::from_rgb(138, 176, 212)));
                                ui.add_space(6.0);

                                // Live NASA / Wikipedia photograph (async cached, offline-safe)
                                if let Some((w_state, ref w_tex, ref w_desc, _, ref w_url)) = wiki_snap {
                                    if let Some(tex) = w_tex {
                                        let max_w = panel_w - 22.0;
                                        let max_h = if is_mobile { 155.0 } else { 190.0 };
                                        let sz = tex.size_vec2();
                                        let scale = (max_w / sz.x.max(1.0)).min(max_h / sz.y.max(1.0)).min(1.0);
                                        let draw_sz = sz * scale;
                                        egui::Frame::NONE
                                            .fill(egui::Color32::from_rgba_unmultiplied(4, 6, 10, 228))
                                            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 30)))
                                            .corner_radius(8.0) // concentric: inner(4) + margin(4) = 8
                                            .inner_margin(4.0)
                                            .show(ui, |ui| {
                                                ui.set_width(max_w);
                                                ui.vertical_centered(|ui| {
                                                    ui.add(egui::Image::new((tex.id(), draw_sz)).corner_radius(4.0));
                                                });
                                                if w_desc.is_some() || w_url.is_some() {
                                                    ui.add_space(3.0);
                                                    ui.horizontal(|ui| {
                                                        if let Some(desc) = w_desc {
                                                            ui.label(egui::RichText::new(desc).size(10.5).color(egui::Color32::from_rgb(154, 166, 184)));
                                                        }
                                                        if let Some(url) = w_url {
                                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                                ui.hyperlink_to(
                                                                    egui::RichText::new("Wikipedia >").size(10.5).color(egui::Color32::from_rgb(212, 168, 83)),
                                                                    url,
                                                                );
                                                            });
                                                        }
                                                    });
                                                }
                                            });
                                        ui.add_space(7.0);
                                    } else if w_state == WikiLoadState::Loading {
                                        ui.label(egui::RichText::new(if self.vi_lang { "Đang tải ảnh & tư liệu Wikipedia..." } else { "Fetching Wikipedia photo & article..." }).size(10.5).color(egui::Color32::from_rgb(139, 149, 165)));
                                        ui.add_space(4.0);
                                    }
                                }

                                ui.horizontal(|ui| {
                                    if ui.button(if self.vi_lang { "Đo từ đây" } else { "Measure here" }).clicked() {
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

                                // Earth-Scale Comparison Cards (mirrors HTML solar-system.html!)
                                if let Some((g, day_vi, day_en)) = body_gravity_and_day(sel_id) {
                                    egui::Grid::new("earth_scale_cards").num_columns(2).spacing([6.0, 6.0]).show(ui, |ui| {
                                        let card_w = (panel_w - 28.0) * 0.5;
                                        egui::Frame::NONE
                                            .fill(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 9))
                                            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 26)))
                                            .corner_radius(5.0)
                                            .inner_margin(7.0)
                                            .show(ui, |ui| {
                                                ui.set_width(card_w);
                                                ui.label(egui::RichText::new(if self.vi_lang { "60 kg trên Trái Đất" } else { "60 kg on Earth" }).size(10.0).color(egui::Color32::from_rgb(139, 149, 165)));
                                                ui.label(egui::RichText::new(format!("{:.1} kg ({:.2} g)", 60.0 * g, g)).strong().size(12.0));
                                            });
                                        egui::Frame::NONE
                                            .fill(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 9))
                                            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 26)))
                                            .corner_radius(5.0)
                                            .inner_margin(7.0)
                                            .show(ui, |ui| {
                                                ui.set_width(card_w);
                                                ui.label(egui::RichText::new(if self.vi_lang { "1 ngày tự quay" } else { "Rotation Day" }).size(10.0).color(egui::Color32::from_rgb(139, 149, 165)));
                                                ui.label(egui::RichText::new(if self.vi_lang { day_vi } else { day_en }).strong().size(12.0));
                                            });
                                        ui.end_row();
                                    });
                                    ui.add_space(6.0);
                                }

                                // Structured Astronomical Infobox
                                egui::Frame::NONE
                                    .fill(egui::Color32::from_rgba_unmultiplied(138, 176, 212, 14))
                                    .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36)))
                                    .corner_radius(6.0)
                                    .inner_margin(9.0)
                                    .show(ui, |ui| {
                                        ui.set_width(panel_w - 22.0);
                                        egui::Grid::new("wiki_infobox").num_columns(2).spacing([14.0, 5.0]).show(ui, |ui| {
                                            let kcol = egui::Color32::from_rgb(139, 149, 165);
                                            if sel_au_real > 0.0 {
                                                ui.label(egui::RichText::new(if self.vi_lang { "Cách Mặt Trời" } else { "Heliocentric" }).color(kcol).size(11.5));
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
                                                ui.label(egui::RichText::new(if self.vi_lang { "Độ nghiêng" } else { "Inclination" }).color(kcol).size(11.5));
                                                ui.label(egui::RichText::new(format!("{:.2}°", sel_incl)).size(11.5));
                                                ui.end_row();
                                            }
                                            if let Some(ly) = sel_launch {
                                                ui.label(egui::RichText::new(if self.vi_lang { "Mốc thời gian" } else { "Epoch / Launch" }).color(kcol).size(11.5));
                                                ui.label(egui::RichText::new(format!("{:.0}", ly)).size(11.5));
                                                ui.end_row();
                                            }
                                            if let Some((gl, gb, _)) = sel_gal_lbd {
                                                ui.label(egui::RichText::new(if self.vi_lang { "Tọa độ (l, b)" } else { "Galactic (l, b)" }).color(kcol).size(11.5));
                                                ui.label(egui::RichText::new(format!("{:.1}°, {:+.1}°", gl, gb)).size(11.5));
                                                ui.end_row();
                                            }
                                        });
                                    });

                                ui.add_space(10.0);
                                ui.label(egui::RichText::new(if self.vi_lang { "Tổng quan" } else { "Overview" }).strong().size(12.5).color(egui::Color32::from_rgb(212, 168, 83)));
                                ui.add_space(3.0);
                                ui.label(egui::RichText::new(sel_summary).size(13.0).color(egui::Color32::from_rgb(220, 232, 246)));

                                if let Some((_, _, _, Some(ref ext), ref w_url)) = wiki_snap {
                                    ui.add_space(10.0);
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(if self.vi_lang { "Tư liệu Wikipedia" } else { "Wikipedia Encyclopedia" }).strong().size(12.0).color(egui::Color32::from_rgb(138, 176, 212)));
                                        if let Some(url) = w_url {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                ui.hyperlink_to(
                                                    egui::RichText::new(if self.vi_lang { "Đọc đầy đủ >" } else { "Full article >" }).size(11.0).color(egui::Color32::from_rgb(212, 168, 83)),
                                                    url,
                                                );
                                            });
                                        }
                                    });
                                    ui.add_space(3.0);
                                    ui.label(egui::RichText::new(ext).size(12.2).color(egui::Color32::from_rgb(198, 210, 226)));
                                }
                            });
                        } else {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.wiki_query)
                                    .desired_width(panel_w - 8.0)
                                    .hint_text(if self.vi_lang { "Tìm 349 thiên thể, Kepler, hố đen, tàu..." } else { "Search 349 planets, Kepler, nebulae, probes..." }),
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
                            let list_h = (body_h - 86.0).max(240.0);
                            egui::ScrollArea::vertical()
                                .min_scrolled_height(list_h)
                                .max_height(list_h)
                                .show(ui, |ui| {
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

        // --- LAPTOP TOGGLEABLE BOTTOM-LEFT SHORTCUT LEGEND (K key) ---
        if !is_mobile {
            egui::Area::new(egui::Id::new("sc_legend"))
                .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(14.0, -14.0))
                .show(ctx, |ui| {
                    egui::Frame::window(ui.style())
                        .corner_radius(if self.show_legend { 8.0 } else { 999.0 })
                        .inner_margin(egui::Margin::symmetric(10, 5))
                        .show(ui, |ui| {
                            if !self.show_legend {
                                if ui.button(if self.vi_lang { "Phím tắt (K)" } else { "Shortcuts (K)" }).clicked() {
                                    self.show_legend = true;
                                }
                            } else {
                                ui.set_width(214.0);
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(if self.vi_lang { "Phím tắt" } else { "Shortcuts" }).strong().size(11.0).color(egui::Color32::from_rgb(212, 168, 83)));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("-").clicked() { self.show_legend = false; }
                                    });
                                });
                                ui.separator();
                                let rows: &[(&str, &str)] = if self.vi_lang {
                                    &[
                                        ("Tạm dừng / Chạy", "Space"),
                                        ("Giảm / Tăng tốc", "[ / ]"),
                                        ("Về Live / Kỷ nguyên", "R / T"),
                                        ("Toàn cảnh", "0 / Esc"),
                                        ("8 Hành tinh / MT", "1 - 9"),
                                        ("Chế độ (Ánh sáng/HZ)", "M"),
                                        ("Quỹ đạo / Wiki", "O / W"),
                                        ("Sáng / Đo / Cinema", "B / D / H"),
                                        ("Tất cả / Ẩn bảng", "? / K"),
                                    ]
                                } else {
                                    &[
                                        ("Pause / Play", "Space"),
                                        ("Slower / Faster", "[ / ]"),
                                        ("Live / Time Machine", "R / T"),
                                        ("Overview", "0 / Esc"),
                                        ("8 Planets / Sun", "1 - 9"),
                                        ("Visual Mode", "M"),
                                        ("Orbits / Wiki", "O / W"),
                                        ("Bright / Ruler / Cinema", "B / D / H"),
                                        ("All / Hide Legend", "? / K"),
                                    ]
                                };
                                egui::Grid::new("sc_rows").num_columns(2).spacing([8.0, 2.5]).show(ui, |ui| {
                                    for (desc, key) in rows {
                                        ui.label(egui::RichText::new(*desc).size(10.5).color(egui::Color32::from_rgb(184, 194, 209)));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(egui::RichText::new(*key).size(10.5).strong().color(egui::Color32::from_rgb(241, 245, 249)));
                                        });
                                        ui.end_row();
                                    }
                                });
                            }
                        });
                });
        }

        // --- CUSTOM SPEED POPOVER (S key) ---
        if self.show_custom_speed {
            egui::Area::new(egui::Id::new("custom_speed_modal"))
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::window(ui.style())
                        .fill(egui::Color32::from_rgba_unmultiplied(11, 13, 18, 248))
                        .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(212, 168, 83, 150)))
                        .corner_radius(10.0)
                        .inner_margin(14.0)
                        .show(ui, |ui| {
                            ui.set_width(if is_mobile { screen_rect.width() - 40.0 } else { 320.0 });
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(if self.vi_lang { "Tốc độ tùy chỉnh (giây mô phỏng / giây thực)" } else { "Custom Time Speed (sim sec / real sec)" }).strong().size(12.5).color(egui::Color32::from_rgb(212, 168, 83)));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("×").clicked() { self.show_custom_speed = false; }
                                });
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                let resp = ui.add(egui::TextEdit::singleline(&mut self.custom_speed_input).desired_width(150.0));
                                let apply = ui.button(if self.vi_lang { "Áp dụng" } else { "Apply" }).clicked()
                                    || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                                if apply {
                                    if let Ok(v) = self.custom_speed_input.trim().parse::<f64>() {
                                        if v.is_finite() && v >= 0.0 {
                                            self.custom_speed = Some(v.clamp(0.0, 1e16));
                                            self.is_live_now = false;
                                            self.show_custom_speed = false;
                                        }
                                    }
                                }
                                if ui.button("1× Live").clicked() {
                                    self.custom_speed = None;
                                    self.speed_idx = 0;
                                    self.is_live_now = true;
                                    self.show_custom_speed = false;
                                }
                            });
                            ui.add_space(4.0);
                            ui.label(egui::RichText::new(if self.vi_lang { "Ví dụ: 3600 (1 giờ/s), 86400 (1 ngày/s), 31557600 (1 năm/s)" } else { "Examples: 3600 (1 hr/s), 86400 (1 day/s), 31557600 (1 yr/s)" }).size(10.5).color(egui::Color32::from_rgb(139, 149, 165)));
                        });
                });
        }

        // --- '?' CHEAT-SHEET MODAL ---
        if self.show_shortcuts_modal {
            egui::Area::new(egui::Id::new("sc_modal"))
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::window(ui.style())
                        .fill(egui::Color32::from_rgba_unmultiplied(11, 13, 18, 248))
                        .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(212, 168, 83, 140)))
                        .corner_radius(10.0)
                        .inner_margin(16.0)
                        .show(ui, |ui| {
                            ui.set_width(if is_mobile { screen_rect.width() - 32.0 } else { 440.0 });
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(if self.vi_lang { "Phím tắt điều khiển — Space 3D RS" } else { "Keyboard Shortcuts — Space 3D RS" }).strong().size(14.0).color(egui::Color32::from_rgb(212, 168, 83)));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("×").clicked() { self.show_shortcuts_modal = false; }
                                });
                            });
                            ui.separator();
                            let pairs: &[(&str, &str)] = if self.vi_lang {
                                &[
                                    ("Space", "Tạm dừng / Tiếp tục mô phỏng"),
                                    ("[ / ]", "Giảm / Tăng tốc độ thời gian"),
                                    ("R / T", "Về 1× Live · Chuyển sự kiện lịch sử"),
                                    ("0 / 9 / Esc", "Toàn cảnh Ngân Hà · Hệ Mặt Trời · Thoát lớp"),
                                    ("1 – 8", "Bay thẳng tới 8 Hành tinh"),
                                    ("M", "Đổi chế độ (Chuẩn / Sóng Ánh Sáng c / Vùng Sự Sống)"),
                                    ("O / B / D", "Bật tắt Quỹ đạo · Sáng bừng 360° · Đo khoảng cách 3D"),
                                    ("W / L / H", "Mở Bách khoa 349 POI · Đổi VI/EN · Cinema Mode"),
                                    ("? / K", "Mở bảng này · Ẩn/hiện chú giải góc dưới-trái"),
                                ]
                            } else {
                                &[
                                    ("Space", "Pause / Resume simulation"),
                                    ("[ / ]", "Decrease / Increase time speed"),
                                    ("R / T", "Reset 1× Live · Cycle historical epochs"),
                                    ("0 / 9 / Esc", "Milky Way · Solar System · Cascade Escape"),
                                    ("1 – 8", "Fly directly to the 8 planets"),
                                    ("M", "Cycle mode (J2000 / Light Wave c / Habitable Zone)"),
                                    ("O / B / D", "Toggle Orbits · Full-Bright 360° · 3D Distance Ruler"),
                                    ("W / L / H", "Open 349-POI Wiki · Switch VI/EN · Cinema Mode"),
                                    ("? / K", "Toggle this help · Toggle bottom-left legend"),
                                ]
                            };
                            egui::Grid::new("sc_modal_grid").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
                                for (k, d) in pairs {
                                    ui.label(egui::RichText::new(*k).strong().color(egui::Color32::from_rgb(212, 168, 83)).size(12.0));
                                    ui.label(egui::RichText::new(*d).size(12.0));
                                    ui.end_row();
                                }
                            });
                        });
                });
        }

        // --- IPHONE-ONLY SECONDARY TOOLS POPOVER ---
        if is_mobile && self.show_mobile_more {
            egui::Area::new(egui::Id::new("mobile_more_pop"))
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-10.0, -70.0))
                .show(ctx, |ui| {
                    egui::Frame::window(ui.style())
                        .corner_radius(12.0)
                        .inner_margin(egui::Margin::symmetric(9, 7))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                                    if ui.button(self.visual_mode.label(self.vi_lang)).clicked() {
                                        let nxt = self.visual_mode.next();
                                        self.set_visual_mode(nxt);
                                    }
                                    if ui.button(if self.vi_lang { "Lịch sử" } else { "Epoch" }).clicked() {
                                        let nxt = (self.epoch_idx + 1) % EPOCHS.len();
                                        self.apply_epoch(nxt);
                                    }
                                    if ui.button("Cinema").clicked() {
                                        self.cinema_mode = true;
                                        self.show_mobile_more = false;
                                    }
                                });
                                ui.add_space(4.0);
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
                });
        }

        // --- BOTTOM CONTROL BAR: iPhone 14 Pro Max (1 slim row) vs Laptop (Full HTML-parity Observatory Console) ---
        egui::Area::new(egui::Id::new("hud_bottom"))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, if is_mobile { -18.0 } else { -14.0 }))
            .show(ctx, |ui| {
                egui::Frame::window(ui.style())
                    .corner_radius(if is_mobile { 22.0 } else { 16.0 })
                    .inner_margin(egui::Margin::symmetric(if is_mobile { 7 } else { 10 }, 5))
                    .show(ui, |ui| {
                        if is_mobile {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(5.0, 0.0);
                                let sp_lbl = if self.vi_lang { SPEEDS[self.speed_idx].1 } else { SPEEDS[self.speed_idx].2 };
                                egui::ComboBox::from_id_salt("sel_speed_m")
                                    .selected_text(sp_lbl)
                                    .width(86.0)
                                    .show_ui(ui, |ui| {
                                        for (idx, (_, vi, en)) in SPEEDS.iter().enumerate() {
                                            let t = if self.vi_lang { *vi } else { *en };
                                            if ui.selectable_label(self.custom_speed.is_none() && self.speed_idx == idx, t).clicked() {
                                                self.custom_speed = None;
                                                self.speed_idx = idx;
                                                if idx != 0 { self.is_live_now = false; }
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
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(5.0, 0.0);
                                let sp_lbl = if self.vi_lang { SPEEDS[self.speed_idx].1 } else { SPEEDS[self.speed_idx].2 };
                                egui::ComboBox::from_id_salt("sel_speed")
                                    .selected_text(sp_lbl)
                                    .width(88.0)
                                    .show_ui(ui, |ui| {
                                        for (idx, (_, vi, en)) in SPEEDS.iter().enumerate() {
                                            let t = if self.vi_lang { *vi } else { *en };
                                            if ui.selectable_label(self.custom_speed.is_none() && self.speed_idx == idx, t).clicked() {
                                                self.custom_speed = None;
                                                self.speed_idx = idx;
                                                if idx != 0 { self.is_live_now = false; }
                                            }
                                        }
                                    });

                                let mut mode_req: Option<VisualMode> = None;
                                egui::ComboBox::from_id_salt("sel_mode")
                                    .selected_text(self.visual_mode.label(self.vi_lang))
                                    .width(114.0)
                                    .show_ui(ui, |ui| {
                                        for m in [
                                            VisualMode::Normal,
                                            VisualMode::LightWave,
                                            VisualMode::Habitable,
                                            VisualMode::HelicalVortex,
                                            VisualMode::GravityWell,
                                            VisualMode::Milkomeda,
                                        ] {
                                            if ui.selectable_label(self.visual_mode == m, m.label(self.vi_lang)).clicked() {
                                                mode_req = Some(m);
                                            }
                                        }
                                    });
                                if let Some(m) = mode_req {
                                    self.set_visual_mode(m);
                                }

                                let ep_lbl = if self.vi_lang { EPOCHS[self.epoch_idx].2 } else { EPOCHS[self.epoch_idx].3 };
                                let mut ep_req: Option<usize> = None;
                                egui::ComboBox::from_id_salt("sel_epoch")
                                    .selected_text(ep_lbl)
                                    .width(114.0)
                                    .show_ui(ui, |ui| {
                                        for (idx, (_, _, vi, en, _, _)) in EPOCHS.iter().enumerate() {
                                            if ui.selectable_label(self.epoch_idx == idx, if self.vi_lang { *vi } else { *en }).clicked() {
                                                ep_req = Some(idx);
                                            }
                                        }
                                    });
                                if let Some(ei) = ep_req { self.apply_epoch(ei); }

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
                                if ui.button("?").clicked() {
                                    self.show_shortcuts_modal = !self.show_shortcuts_modal;
                                }
                            });
                        }
                    });
            });

        ctx.request_repaint();
    }
}
