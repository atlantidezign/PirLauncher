<div align="center">

<img src="docs/brand.png" alt="PirLauncher" width="400">

# PirLauncher

### The PirlAGA's Game Launcher

[![GitHub](https://img.shields.io/badge/GitHub-atlantidezign%2FPirLauncher-181717?style=for-the-badge&logo=github)](https://github.com/atlantidezign/PirLauncher)

<a href="docs/screenshot_blur.png"><img src="docs/screenshot_blur.png" alt="PirLauncher screenshot" width="400"></a>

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
- 🔄 **Built-in data generator**: scans the library volume and builds the games list,
  with its log shown on screen (no separate script to run)

**The data generator** is built into the app. If `data/games_list.json` does not exist,
the app shows a **Create games list** button; the list can be rebuilt at any time with
**Menu ☰ → Regenerate data** (after a confirmation). It scans the library volume, finds
the main `.exe` of each game folder (smart name-based scoring, depth-limited search),
applies manual overrides from `data/pirlauncher_overrides.json`, extracts the icons and
writes `data/games_list.json`, the app's source of truth. On an empty volume it first
**bootstraps the whole library structure** (`<volume>:\PirLauncher\data\`) from a template
embedded in the executable, so the launcher works out of the box on any drive.

## Requirements

To **run** the ready-made executable (Option A below) you need nothing but Windows.

To **build it yourself** (Option B below):

- **Node.js ≥ 24** (only for the Tauri CLI at build time)
- Rust (MSVC toolchain on Windows) for building the Tauri app

## Getting started

There are two ways to get PirLauncher: download the ready-made executable, or build it yourself.

### Option A — Download the executable (quickest)

1. Download the latest `.exe` from the [Releases](https://github.com/atlantidezign/PirLauncher/releases) section of the repository.
2. Put it on the drive that contains your games (or anywhere on it) and run it.

### Option B — Build it from source

```bash
cd app_sources
npm install
npm run dev        # development mode
npm run build      # produces the Windows executable
```

### Which volume is used?

In both cases the app uses **the volume where the launched executable is located** as the
game library volume. If the first run finds no games list, it offers a **Create games list**
button that scans that volume (and creates `<volume>:\PirLauncher\data\` if needed).
To use a different volume, pass a drive letter when launching, e.g. `Pirlauncher.exe G`.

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
| Create the games list (first run) | **Create games list** button, shown when no list exists |
| Regenerate the games list | Menu ☰ → **Regenerate data** (asks for confirmation) |
| App info (version, repository) | Menu ☰ → **About** |

Game data lives in `<volume>:\PirLauncher\data\` (`games_list.json`, `game_meta.json`, `icons\`),
where `<volume>` is the drive the app lives on — see above.

> 📚 Full documentation: see [`docs/DOCUMENTATION.md`](docs/DOCUMENTATION.md).

## Legal notice & disclaimer

**PirLauncher is a launcher, not a game source.** It is intended exclusively for people
who own their games legitimately (purchased or otherwise lawfully obtained) and want a
convenient way to browse and start the copies they already have on their own disks.

- **No games and no game material are provided.** No games, executables, installers,
  cracks, patches, keys, ROMs, BIOS files, images or any other copyrighted content —
  and no links, references or instructions to obtain them — are distributed with
  PirLauncher, in this repository or in its releases. The app only reads the folders
  already present on the user's own drive and lists what it finds.
- **No piracy.** PirLauncher does not download, copy, unlock, crack or bypass the
  protection of any software, and must not be used for that purpose. The author does not
  condone piracy or any infringement of copyright.
- **User responsibility.** You are solely responsible for the content of your library and
  for complying with the licenses, terms of service and laws that apply to it in your
  country. The author is not responsible for how the software is used.
- **No affiliation.** PirLauncher is an independent personal project. It is not affiliated
  with, endorsed by, or sponsored by any game publisher, developer, platform or trademark
  owner. All game names, trademarks, logos and icons that may appear in the app (for
  example icons extracted from the user's own executables) belong to their respective
  owners and are used for identification only.
- **Provided "as is".** The software is provided without warranty of any kind, express or
  implied. The author shall not be liable for any damage, data loss or claim arising from
  its use. Be careful with the delete actions: deleting a game or a group permanently
  removes its folder from your disk.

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