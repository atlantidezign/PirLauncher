<div align="center">

<img src="docs/brand.png" alt="PirLauncher" width="400">

# PirLauncher

### The PirlAGA's Game Launcher

[![GitHub](https://img.shields.io/badge/GitHub-atlantidezign%2FPirLauncher-181717?style=for-the-badge&logo=github)](https://github.com/atlantidezign/PirLauncher)

<a href="docs/screenshot.png"><img src="docs/screenshot.png" alt="PirLauncher screenshot" width="400"></a>

</div>

A slim, fast desktop game launcher for a personal game library.
Built with [Tauri](https://tauri.app) (Rust backend + WebView frontend), it compiles to a
**very lightweight and snappy Windows executable** — no Electron, no bundled runtime.

**Volume-agnostic**: the app uses the drive it lives on as its game library volume
(the library structure is `<volume>:\PirLauncher\`). You can also point it to a
different volume with a launch parameter: a single drive letter, e.g.
`Pirlauncher.exe G` (or `G:` / `G:\`).

## What it does

**The app** (`src/` + `src-tauri/`) shows your games grouped in collapsible categories with:

- 🔍 Real-time search filter, plus a **favorites-only** filter
- ⭐ **Favorites** toggle and a **1–10 rating** dropdown per game (persisted in `data/game_meta.json`, keyed by game folder name — so favorites and ratings survive folder moves)
- ▶️ Launch a game (with confirmation), open its folder in Explorer, **move it to another group**, or delete it
- 🗂️ Full group management: **create**, **rename** (double-click the group title), **delete** (recursive, with confirmation)
- 🖼️ Game icons served from `data/icons/`

**The list generator** (`scripts/generate_data.js`) is a Node.js script that scans the
library volume, finds the main `.exe` of each game folder (smart name-based scoring,
depth-limited search), applies manual overrides from `data/pirlauncher_overrides.json`,
and writes the final `data/games_list.json` that the app reads as its source of truth.
By default it uses the volume the script lives on; you can target another volume with a
parameter: `node scripts/generate_data.js G`.
On first run against an empty volume it **bootstraps the whole library structure**
(`<volume>:\PirLauncher\data\`) by extracting the bundled template
(`scripts/data_template/data.zip`), so the launcher works out of the box on any drive.

## Requirements

- **Node.js ≥ 24**
- Rust (MSVC toolchain on Windows) for building the Tauri app

## Getting started

```bash
cd app_sources
npm install
npm run dev        # development mode
npm run build      # produces the Windows executable
```

## Usage recap

| Action | How |
|---|---|
| Search games | Type in the toolbar search box (`Esc` clears it) |
| Show favorites only | Star button in the toolbar |
| Collapse / expand groups | Toolbar buttons, or click a group title |
| Rate a game (1–10) | Rating dropdown on the game row (`-` = no rating) |
| Favorite a game | Star button on the game row |
| Launch a game | ▶️ button (asks for confirmation) |
| Open game folder | Folder button |
| Move game to another group | Move button — pick an existing group or type a new name |
| Delete a game | Trash button (asks for confirmation) |
| Create a group | ➕ button in the toolbar |
| Rename a group | Double-click the group title |
| Delete a group | Trash button on the group header (recursive, with confirmation) |
| Refresh the list | Reload button in the toolbar |

Game data lives in `<volume>:\PirLauncher\data\` (`games_list.json`, `game_meta.json`, `icons\`),
where `<volume>` is the drive the app (or the generator script) lives on — see above.

> 📚 Full documentation: see [`docs/DOCUMENTATION.md`](docs/DOCUMENTATION.md).

## About this project

This project was created entirely with the help of **local, open-weight AI models only** —
no cloud AI services were used. It was built through
[Bionic](https://lmstudio.ai), running on a local machine with:

- **Qwen4 35B A3B** — for more complex tasks
- **Gemma 4 26B A4B QAT** — for faster tasks
- Hardware: Intel i9, 128 GB RAM, NVIDIA RTX 3090 (24 GB VRAM)

## Author

**Alessandro "PirlAGA" Di Michele**

- ✉️ [info@pirlaga.it](mailto:info@pirlaga.it)
- 🌐 [http://www.atlantide-design.it](http://www.atlantide-design.it)
- 🐙 Source code: [github.com/atlantidezign/PirLauncher](https://github.com/atlantidezign/PirLauncher)