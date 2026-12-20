<div align="center">

# BUILDSHAFT

**A deterministic, 165+ FPS voxel sandbox engine built from scratch with Rust, Tauri v2, TypeScript, and PlayCanvas.**

[![Rust](https://shields.io/badge/Rust-Core-dea584?style=for-the-badge&logo=rust&logoColor=white)](https://rust-lang.org)
[![Tauri](https://shields.io/badge/Tauri-v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=white)](https://tauri.app)
[![TypeScript](https://shields.io/badge/TypeScript-Strict-3178C6?style=for-the-badge&logo=typescript&logoColor=white)](https://typescriptlang.org)
[![PlayCanvas](https://shields.io/badge/PlayCanvas-165_FPS-FF6600?style=for-the-badge&logo=webgl&logoColor=white)](https://playcanvas.com)
[![Ko-fi](https://shields.io/badge/Support-Ko--fi-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/cakemanhd)

[Download Release](https://github.com/CakemanGit/buildshaft/releases) • [YouTube Showcase](YOUR_YOUTUBE_LINK) • [Support on Ko-fi](https://ko-fi.com/cakemanhd)

</div>

---

## Architecture & Highlights

Buildshaft isolates heavy world computation inside a multithreaded **Rust** backend while dedicating **PlayCanvas** to raw WebGL rendering at **165+ FPS**:

* **Zero-Copy Binary IPC:** Greedy-meshed chunks (`24 bytes/vertex`, `bytemuck`) stream directly from Rust via `tauri::ipc::Response` (`ArrayBuffer`) into `pc.VertexBuffer` with zero JSON overhead.
* **Multithreaded Voxel Core (`rayon`):** `16×256×16` chunks (`u16` block ID + metadata), Simplex noise biomes, 3D caves, Frustum Culling (`~67` draw calls per 81 chunks), and Vertex Ambient Occlusion.
* **20 TPS Simulation & 165 FPS Prediction:** Swept AABB physics, DDA raycasting, dual-channel Flood-Fill lighting (`SkyLight` + `BlockLight`), cellular automata fluids, and LZ4/RLE disk persistence.
* **Survival & AI:** Data-driven `registry.json` (`2×2` / `3×3` crafting, furnaces, chests), FSM + 3D A* entity AI (line-of-sight checks, swarm aggro), and Web Audio API voxel sound occlusion.
* **Developer Tools:** Built-in console (`~`) with live profiler, `.bprint` holographic blueprints, drag-and-drop ZIP resource packs, and shader presets (`Vanilla`, `Stylized`, `Retro CRT`).

---

## Controls

| Key | Action | Key | Action |
| :--- | :--- | :--- | :--- |
| **`W A S D`** | Move | **`LMB` / `RMB`** | Mine / Place & Interact |
| **`Space`** | Jump / Swim | **`1–9` / `Scroll`** | Hotbar slot |
| **`Left Shift`** | Sneak | **`E` / `Q`** | Inventory / Drop item |
| **`Left Ctrl`** | Sprint | **`~` / `F1`** | Dev Console / Hide HUD |

---

## Quick Start

### Pre-built Binaries
Download **`Buildshaft-Windows-x64.exe`** (or `.deb` for Linux) from [**GitHub Releases**](https://github.com) and run directly.

### Build from Source
Requires [Rust](https://rustup.rs), [Node.js 20+](https://nodejs.org), and [Tauri v2 prerequisites](https://tauri.app).

```bash
git clone https://github.com
cd buildshaft
npm install
npm run tauri dev      # Development mode
npm run tauri build    # Production release binary

---

## Support Development

**Buildshaft** is free to download and play. Donations on [**Ko-fi**](https://ko-fi.com/cakemanhd "Support Buildshaft on Ko-fi") directly fund **v1.1 (Multiplayer, Nether Dimension & Custom Shader Packs)**.

<a href="https://ko-fi.com/cakemanhd">
  <img src="https://ko-fi.com/cakemanhd" alt="Support Buildshaft on Ko-fi" />
</a>

---

## Contributing & Bug Reports

Found a bug or have a performance suggestion? Feel free to open an [**Issue**](https://github.com/CakemanGit/issues "Buildshaft GitHub Issues") or submit a **Pull Request** with reproduction steps and profiler metrics (`~`).

---

## License

Distributed under the **MIT License**. See [`LICENSE`](LICENSE) for more information.
