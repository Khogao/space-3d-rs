# Space 3D RS — Unified `f64` Milky Way & Solar System Observatory (Rust + `wgpu` + `egui`)

One Rust codebase compiled to **Native Metal** (Apple M1 Pro, 1.2M GPU stars at 120 FPS) AND **WebAssembly** (2.6 MB `wasm-opt`, runs directly on iPhone Safari without Xcode signing!).

## Highlights
- **Single Unified `f64` Floating-Origin 3D Space:** Scroll or pinch seamlessly across 10 orders of magnitude — from **ISS (408 km)** & **Earth** → **Solar System** → **Orion Spur** → **Sagittarius A* Core** → **105,700 ly Milky Way & Magellanic Clouds** with zero `f32` jitter!
- **Custom WGSL Shaders (`wgpu 24`):** Instanced spectral Milky Way stars (`O–B–A–F–G–K–M`), analytic raycast sphere-in-quad planets (Earth day/night city lights & golden twilight, boiling plasma Sun with SDO limb darkening, Saturn Cassini ring, Sgr A* event horizon + Gargantua photon ring).
- **Exact NASA JPL J2000 & IAU `(l°, b°, d)` Astronomy:** All 8 planets, Pluto, retrograde Halley's Comet (`162.26°`), Moon, ISS (`51.6°`, `15.5 orbits/day`), JWST (`L2`), Voyager 1, and major Milky Way landmarks.

## Run Locally
```bash
# Native Metal (macOS Apple Silicon)
cargo run --release

# WASM Web Bundle (iPhone Safari / Desktop Browser)
trunk build --release
```
