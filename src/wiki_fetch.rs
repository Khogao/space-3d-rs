use eframe::egui;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Deserialize)]
struct WikiSummaryResp {
    extract: Option<String>,
    description: Option<String>,
    thumbnail: Option<WikiThumb>,
    content_urls: Option<WikiContentUrls>,
}

#[derive(Deserialize)]
struct WikiThumb {
    source: String,
}

#[derive(Deserialize)]
struct WikiContentUrls {
    desktop: Option<WikiDesktopUrl>,
}

#[derive(Deserialize)]
struct WikiDesktopUrl {
    page: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WikiLoadState {
    Loading,
    Ready,
    Unavailable,
}

pub struct WikiEntry {
    pub state: WikiLoadState,
    pub extract: Option<String>,
    pub description: Option<String>,
    pub page_url: Option<String>,
    pub pending_image: Option<egui::ColorImage>,
    pub texture: Option<egui::TextureHandle>,
}

#[derive(Clone, Default)]
pub struct WikiCache {
    inner: Arc<Mutex<HashMap<String, WikiEntry>>>,
}

fn percent_encode_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len() * 2);
    for &b in title.replace(' ', "_").as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'(' | b')' | b'\'') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// Curated Wikipedia article titles for major Solar System & Milky Way bodies so photos & deep bios match 100%.
fn resolve_wiki_title(id: &str, name_vi: &str, name_en: &str, vi_lang: bool) -> String {
    if vi_lang {
        match id {
            "sun" => return "Mặt Trời".to_owned(),
            "mercury" => return "Sao Thủy".to_owned(),
            "venus" => return "Sao Kim".to_owned(),
            "earth" => return "Trái Đất".to_owned(),
            "moon" => return "Mặt Trăng".to_owned(),
            "mars" => return "Sao Hỏa".to_owned(),
            "jupiter" => return "Sao Mộc".to_owned(),
            "saturn" => return "Sao Thổ".to_owned(),
            "uranus" => return "Sao Thiên Vương".to_owned(),
            "neptune" => return "Sao Hải Vương".to_owned(),
            "pluto" => return "Sao Diêm Vương".to_owned(),
            "ceres" => return "Ceres (hành tinh lùn)".to_owned(),
            "eris" => return "Eris (hành tinh lùn)".to_owned(),
            "io" => return "Io (vệ tinh)".to_owned(),
            "europa" => return "Europa (vệ tinh)".to_owned(),
            "ganymede" => return "Ganymede (vệ tinh)".to_owned(),
            "callisto" => return "Callisto (vệ tinh)".to_owned(),
            "titan" => return "Titan (vệ tinh)".to_owned(),
            "enceladus" => return "Enceladus".to_owned(),
            "triton" => return "Triton (vệ tinh)".to_owned(),
            "halley" => return "Sao chổi Halley".to_owned(),
            "iss" => return "Trạm vũ trụ Quốc tế".to_owned(),
            "jwst" => return "Kính viễn vọng không gian James Webb".to_owned(),
            "hubble" => return "Kính viễn vọng không gian Hubble".to_owned(),
            "voyager1" => return "Voyager 1".to_owned(),
            "voyager2" => return "Voyager 2".to_owned(),
            "parker" => return "Parker Solar Probe".to_owned(),
            "newhorizons" => return "New Horizons".to_owned(),
            "tiangong" => return "Trạm vũ trụ Thiên Cung".to_owned(),
            "sgr-a" => return "Sagittarius A*".to_owned(),
            "orion-nebula" => return "Tinh vân Lạp Hộ".to_owned(),
            "pillars" => return "Cột Sáng Tạo".to_owned(),
            "crab-nebula" => return "Tinh vân Con Cua".to_owned(),
            "horsehead" => return "Tinh vân Đầu Ngựa".to_owned(),
            "lmc" => return "Đám mây Magellan Lớn".to_owned(),
            "smc" => return "Đám mây Magellan Nhỏ".to_owned(),
            "betelgeuse" => return "Betelgeuse".to_owned(),
            "sirius" => return "Sao Thiên Lang".to_owned(),
            "polaris" => return "Sao Bắc Cực".to_owned(),
            "cygnus-x1" => return "Cygnus X-1".to_owned(),
            "omega-cen" => return "Omega Centauri".to_owned(),
            _ => {}
        }
        return name_vi.split(" (").next().unwrap_or(name_vi).trim().to_owned();
    }

    match id {
        "sun" => return "Sun".to_owned(),
        "mercury" => return "Mercury (planet)".to_owned(),
        "venus" => return "Venus".to_owned(),
        "earth" => return "Earth".to_owned(),
        "moon" => return "Moon".to_owned(),
        "mars" => return "Mars".to_owned(),
        "jupiter" => return "Jupiter".to_owned(),
        "saturn" => return "Saturn".to_owned(),
        "uranus" => return "Uranus".to_owned(),
        "neptune" => return "Neptune".to_owned(),
        "pluto" => return "Pluto".to_owned(),
        "ceres" => return "Ceres (dwarf planet)".to_owned(),
        "eris" => return "Eris (dwarf planet)".to_owned(),
        "io" => return "Io (moon)".to_owned(),
        "europa" => return "Europa (moon)".to_owned(),
        "ganymede" => return "Ganymede (moon)".to_owned(),
        "callisto" => return "Callisto (moon)".to_owned(),
        "titan" => return "Titan (moon)".to_owned(),
        "enceladus" => return "Enceladus".to_owned(),
        "triton" => return "Triton (moon)".to_owned(),
        "halley" => return "Halley's Comet".to_owned(),
        "iss" => return "International Space Station".to_owned(),
        "jwst" => return "James Webb Space Telescope".to_owned(),
        "hubble" => return "Hubble Space Telescope".to_owned(),
        "voyager1" => return "Voyager 1".to_owned(),
        "voyager2" => return "Voyager 2".to_owned(),
        "parker" => return "Parker Solar Probe".to_owned(),
        "newhorizons" => return "New Horizons".to_owned(),
        "tiangong" => return "Tiangong space station".to_owned(),
        "sgr-a" => return "Sagittarius A*".to_owned(),
        "orion-nebula" => return "Orion Nebula".to_owned(),
        "pillars" => return "Pillars of Creation".to_owned(),
        "crab-nebula" => return "Crab Nebula".to_owned(),
        "horsehead" => return "Horsehead Nebula".to_owned(),
        "lmc" => return "Large Magellanic Cloud".to_owned(),
        "smc" => return "Small Magellanic Cloud".to_owned(),
        "betelgeuse" => return "Betelgeuse".to_owned(),
        "sirius" => return "Sirius".to_owned(),
        "polaris" => return "Polaris".to_owned(),
        "cygnus-x1" => return "Cygnus X-1".to_owned(),
        "omega-cen" => return "Omega Centauri".to_owned(),
        _ => {}
    }
    name_en.split(" (").next().unwrap_or(name_en).trim().to_owned()
}

pub type WikiSnapshot = (
    WikiLoadState,
    Option<egui::TextureHandle>,
    Option<String>,
    Option<String>,
    Option<String>,
);

impl WikiCache {
    pub fn key(id: &str, vi_lang: bool) -> String {
        format!("{}:{}", if vi_lang { "vi" } else { "en" }, id)
    }

    /// Ensure an async Wikipedia REST summary + thumbnail fetch has been started for `(id, vi_lang)`.
    /// Safe to call every frame: caches immediately and returns without re-fetching.
    pub fn ensure_fetched(
        &self,
        ctx: &egui::Context,
        id: &str,
        name_vi: &str,
        name_en: &str,
        vi_lang: bool,
    ) {
        let key = Self::key(id, vi_lang);
        {
            let mut map = self.inner.lock().unwrap();
            if map.contains_key(&key) {
                return;
            }
            map.insert(
                key.clone(),
                WikiEntry {
                    state: WikiLoadState::Loading,
                    extract: None,
                    description: None,
                    page_url: None,
                    pending_image: None,
                    texture: None,
                },
            );
        }

        let lang_sub = if vi_lang { "vi" } else { "en" };
        let title = resolve_wiki_title(id, name_vi, name_en, vi_lang);
        let url = format!(
            "https://{}.wikipedia.org/api/rest_v1/page/summary/{}",
            lang_sub,
            percent_encode_title(&title)
        );
        let en_fallback_url = if vi_lang {
            let en_title = resolve_wiki_title(id, name_vi, name_en, false);
            Some(format!(
                "https://en.wikipedia.org/api/rest_v1/page/summary/{}",
                percent_encode_title(&en_title)
            ))
        } else {
            None
        };

        let store = self.inner.clone();
        let ctx_c = ctx.clone();
        let req = ehttp::Request::get(url);

        ehttp::fetch(req, move |res| {
            let parsed = res
                .ok()
                .filter(|r| r.status == 200)
                .and_then(|r| serde_json::from_slice::<WikiSummaryResp>(&r.bytes).ok());

            if let Some(summary) = parsed {
                let thumb_url = summary.thumbnail.map(|t| t.source);
                let page_url = summary
                    .content_urls
                    .and_then(|c| c.desktop)
                    .map(|d| d.page);
                {
                    let mut map = store.lock().unwrap();
                    if let Some(entry) = map.get_mut(&key) {
                        entry.state = WikiLoadState::Ready;
                        entry.extract = summary.extract.filter(|s| !s.trim().is_empty());
                        entry.description = summary.description.filter(|s| !s.trim().is_empty());
                        entry.page_url = page_url;
                    }
                }
                ctx_c.request_repaint();

                if let Some(turl) = thumb_url {
                    let store_img = store.clone();
                    let ctx_img = ctx_c.clone();
                    let key_img = key.clone();
                    ehttp::fetch(ehttp::Request::get(turl), move |img_res| {
                        if let Ok(resp) = img_res {
                            if resp.status == 200 {
                                if let Ok(dyn_img) = image::load_from_memory(&resp.bytes) {
                                    let rgba = dyn_img.to_rgba8();
                                    let size = [rgba.width() as usize, rgba.height() as usize];
                                    let color_img = egui::ColorImage::from_rgba_unmultiplied(
                                        size,
                                        rgba.as_raw(),
                                    );
                                    let mut map = store_img.lock().unwrap();
                                    if let Some(entry) = map.get_mut(&key_img) {
                                        entry.pending_image = Some(color_img);
                                    }
                                    ctx_img.request_repaint();
                                }
                            }
                        }
                    });
                }
            } else if let Some(fb_url) = en_fallback_url {
                // Fallback to English Wikipedia summary (for niche Kepler/deep-sky POIs without Vietnamese articles)
                let store_fb = store.clone();
                let ctx_fb = ctx_c.clone();
                ehttp::fetch(ehttp::Request::get(fb_url), move |fb_res| {
                    let fb_parsed = fb_res
                        .ok()
                        .filter(|r| r.status == 200)
                        .and_then(|r| serde_json::from_slice::<WikiSummaryResp>(&r.bytes).ok());
                    if let Some(summary) = fb_parsed {
                        let thumb_url = summary.thumbnail.map(|t| t.source);
                        let page_url = summary.content_urls.and_then(|c| c.desktop).map(|d| d.page);
                        {
                            let mut map = store_fb.lock().unwrap();
                            if let Some(entry) = map.get_mut(&key) {
                                entry.state = WikiLoadState::Ready;
                                entry.extract = summary.extract.filter(|s| !s.trim().is_empty());
                                entry.description = summary.description.filter(|s| !s.trim().is_empty());
                                entry.page_url = page_url;
                            }
                        }
                        ctx_fb.request_repaint();
                        if let Some(turl) = thumb_url {
                            let store_img = store_fb.clone();
                            let ctx_img = ctx_fb.clone();
                            let key_img = key.clone();
                            ehttp::fetch(ehttp::Request::get(turl), move |img_res| {
                                if let Ok(resp) = img_res {
                                    if resp.status == 200 {
                                        if let Ok(dyn_img) = image::load_from_memory(&resp.bytes) {
                                            let rgba = dyn_img.to_rgba8();
                                            let size = [rgba.width() as usize, rgba.height() as usize];
                                            let color_img = egui::ColorImage::from_rgba_unmultiplied(
                                                size,
                                                rgba.as_raw(),
                                            );
                                            let mut map = store_img.lock().unwrap();
                                            if let Some(entry) = map.get_mut(&key_img) {
                                                entry.pending_image = Some(color_img);
                                            }
                                            ctx_img.request_repaint();
                                        }
                                    }
                                }
                            });
                        }
                    } else {
                        let mut map = store_fb.lock().unwrap();
                        if let Some(entry) = map.get_mut(&key) {
                            entry.state = WikiLoadState::Unavailable;
                        }
                        ctx_fb.request_repaint();
                    }
                });
            } else {
                let mut map = store.lock().unwrap();
                if let Some(entry) = map.get_mut(&key) {
                    entry.state = WikiLoadState::Unavailable;
                }
                ctx_c.request_repaint();
            }
        });
    }

    /// Upload any pending decoded image to GPU texture on the UI thread, and return a snapshot for rendering.
    pub fn snapshot(&self, ctx: &egui::Context, id: &str, vi_lang: bool) -> Option<WikiSnapshot> {
        let key = Self::key(id, vi_lang);
        let mut map = self.inner.lock().unwrap();
        let entry = map.get_mut(&key)?;
        if let Some(img) = entry.pending_image.take() {
            let tex = ctx.load_texture(
                format!("wiki_photo_{}", key),
                img,
                egui::TextureOptions::LINEAR,
            );
            entry.texture = Some(tex);
        }
        Some((
            entry.state,
            entry.texture.clone(),
            entry.description.clone(),
            entry.extract.clone(),
            entry.page_url.clone(),
        ))
    }
}
