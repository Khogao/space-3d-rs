# Space 3D RS — Unified `f64` Milky Way & Solar System Observatory (Rust + `wgpu` + `egui`)

100% pure Rust + WGSL codebase compiled to **Native Metal** (Apple Silicon, 1.2M GPU stars at 120 FPS) and **WebAssembly** (`docs/`, 4.8 MB `wasm-opt`, runs directly on iPhone Safari & Desktop browsers).

**Live Web / iPhone App:** https://khogao.github.io/space-3d-rs/  
**Mandatory Multi-Screen & Aspect-Ratio Spec:** [REQUIREMENTS.md](./REQUIREMENTS.md)

## Highlights
- **Single Unified `f64` Floating-Origin 3D Space:** Scroll or pinch seamlessly across 10 orders of magnitude — from **ISS (408 km)** & **Earth** → **Solar System** → **Orion Spur** → **Sagittarius A* Core** → **105,700 ly Milky Way & Magellanic Clouds** with zero `f32` jitter.
- **349 Real Astronomical POIs (`117` Solar System + `232` Milky Way):** All 8 planets, dwarf planets, major moons, 16 comets with dual physical Ion + Dust tails, 25 spacecraft, and 232 calibrated IAU `(l°, b°, d)` Milky Way stars, nebulae, clusters, black holes, and textured 3D exoplanets.
- **All 25/25 Spacecraft as True 3D PBR Meshes (`Depth24Plus` Instanced):** Official NASA `iss.glb` (172K triangles, orphan meshes stripped, lazy-loaded on WASM) plus 7 procedural 3D PBR spacecraft archetypes (`JWST`, `Parker Solar Probe`, `Voyager`, `Hubble`, `Juno`, `Pioneer / New Horizons`, `Tiangong`) with parent-planet occlusion.
- **4K 12-Tile NASA Surface Atlas & Custom WGSL Shaders:** Real-time UTC Earth Day/Night Black Marble city lights & golden twilight, boiling plasma Sun, 3D ray-plane Saturn rings with planet shadow, organic ESA Gaia Milky Way, Fermi Bubbles, and Galactic Core haze.
- **6 Visual Modes (`M`) & Time Machine (`T` / `S`):** Planar J2000, Speed of Light (`c`) in both Solar System & Milky Way, Habitable Zone, Helical Vortex 60°, Einstein Gravity Well, and Milkomeda (+4.5B yr Andromeda M31 merger), plus historical epochs and custom speed input (`S`).
- **Bilingual Astro-Wiki (`VI / EN`, `W`):** Live NASA/Wikipedia photography & multi-paragraph articles (async cached, offline-safe), Earth-scale comparison cards, 3D Distance Ruler (`D`), Cinema Mode (`H`), and dedicated iPhone 14 Pro Max layout.

## Structure
- `src/main.rs` — Native Metal & WASM entrypoints
- `src/app.rs` — Floating-origin camera, simulation loop, HUD, Wiki, shortcuts
- `src/renderer.rs` & `src/shaders.wgsl` — `wgpu 24` pipelines (stars, belts, M31, planets, lines, offscreen `Depth24Plus` 3D spacecraft meshes)
- `src/spacecraft_meshes.rs` — Pure-Rust `iss.glb` parser + 7 procedural 3D PBR spacecraft builders
- `src/astro.rs`, `src/pois_extra.rs`, `src/catalog_ss.rs`, `src/catalog_mw.rs` — J2000 Keplerian solver & 349-POI catalog
- `src/galaxy.rs` — Procedural Milky Way, Asteroid/Kuiper belts, and Andromeda M31 starfields
- `src/wiki_fetch.rs` — Async VI/EN Wikipedia REST photo & article cache
- `assets/` — Embedded `BeVietnamPro-Regular.ttf`, 4K `planets_atlas.jpg`, NASA `iss.glb`
- `docs/` — Published GitHub Pages WASM distribution

## Run & Test
```bash
# Run unit tests (catalog integrity, Kepler solver, spacecraft meshes)
cargo test

# Native Metal (macOS Apple Silicon)
cargo run --release

# WASM Web Bundle (GitHub Pages / iPhone Safari)
trunk build --release --public-url ./
```
