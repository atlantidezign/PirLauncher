# PirLauncher — Complete Documentation

> Full documentation of the **Tauri desktop app**, including its built-in **data generator**
> (formerly the standalone Node.js script `generate_data.js`).
> For the AI-oriented project memory (decisions, conventions, gotchas) see
> [`PROJECT_MEMORY.md`](PROJECT_MEMORY.md). For the quick-start see [`README.md`](../README.md).
> For the original feature requests see [`PROJECT_SPECS.md`](PROJECT_SPECS.md).

---

## Table of contents

1. [Overview](#1-overview)
2. [Architecture](#2-architecture)
3. [Expected folder structure (the contract)](#3-expected-folder-structure-the-contract)
4. [Volume resolution](#4-volume-resolution)
5. [Data files](#5-data-files)
6. [The Tauri app — backend reference](#6-the-tauri-app--backend-reference)
7. [The Tauri app — frontend reference](#7-the-tauri-app--frontend-reference)
8. [The data generator](#8-the-data-generator)
9. [User guide (app usage)](#9-user-guide-app-usage)
10. [Building & development](#10-building--development)
11. [Design decisions & constraints](#11-design-decisions--constraints)
12. [Roadmap / TODO](#12-roadmap--todo)

---

## 1. Overview

**PirLauncher** is a personal game-library launcher for Windows. It scans one disk volume
(the drive the app lives on, or one given explicitly), shows every game grouped in
collapsible categories, and lets you launch games, rate them (1–10), mark them as
favorites, move them between groups, rename groups, and delete games or whole groups.

Everything lives in a single executable:

| Part | Technology | Role |
|---|---|---|
| **The app** | Tauri 1.x (Rust backend + WebView2 frontend, vanilla JS/CSS) | Browse, launch and manage the library |
| **The generator** | Rust module `src-tauri/src/generator.rs`, run by the app | Scan the volume and produce `games_list.json` + icons, with an on-screen log |

> Until 2026-12 the generator was a separate Node.js script (`scripts/generate_data.js`).
> It has been ported 1:1 into the app (same flow, criteria and output) and removed.

The app is deliberately lightweight: no frontend bundler, no framework, inline SVG icons,
local Poppins webfont. The result is a small, fast Windows executable.

## 2. Architecture

```
┌─────────────────────────── VOLUME:\ ───────────────────────────┐
│                                                                │
│  GROUP_A\                GROUP_B\              ...             │
│    GAME_1\                 GAME_3\                            │
│      sub\ ...                sub\ ...                           │
│      game.exe                game.exe                            │
│                                                                │
│  PirLauncher\                    ← library root (created by the │
│    data\                           generator from its template)  │
│      games_list.json           ← source of truth (generated)      │
│      game_meta.json            ← app memory: favorites + ratings   │
│      pirlauncher_overrides.json ← manual exe overrides             │
│      brand.png / icon.* / logo.*                                │
│      icons\*.png            ← one icon per game folder             │
│    app_sources\                ← this repo (git root)             │
│      src\ (index.html, main.js, style.css, fonts\)               │
│      src-tauri\ (main.rs, generator.rs, data_template\data.zip)  │
│      docs\ (this file, PROJECT_MEMORY.md, PROJECT_SPECS.md)        │
└────────────────────────────────────────────────────────────────────┘
```

Flow:

1. The built-in generator scans `VOLUME:\` → writes `games_list.json` and extracts icons
   (on first run, from the **Create games list** button; later from **Regenerate data**).
2. The app reads `games_list.json` on boot, renders the UI, and keeps its own
   per-installation memory (`game_meta.json`) keyed by **game folder name**.

## 3. Expected folder structure (the contract)

The whole system relies on one convention, repeated everywhere (backend, frontend, generator):

```
VOLUME:\
├── <GROUP>\              ← a category: ANY top-level folder on the volume
│   └── <GAME_FOLDER>\    ← a game: any folder directly inside a group
│       └── ...\game.exe  ← the main executable (found by the generator)
└── PirLauncher\           ← reserved: library root (excluded from scanning)
```

- **Group** = first-level folder on the volume root (e.g. `_GAMES_1`, `_EMU`). Groups are
  created/renamed/deleted by the app (`create_group`, `rename_group`, `delete_group`).
- **Game** = the folder directly inside a group. Its **folder name is the identity key**
  of the game everywhere: it is the key of `game_meta.json` (favorites/ratings) and
  `pirlauncher_overrides.json`.
- **Path parsing rule** (identical in Rust and JS): normalize separators, split on `\`,
  drop empty segments → `parts[0]` = drive (`E:`), `parts[1]` = group, `parts[2]` = game
  folder. All 151 current exe paths have ≥ 4 segments, so this is safe.
- **Reserved names**: the generator excludes `PirLauncher`, `RECYCLE.BIN`,
  `$RECYCLE.BIN`, `System Volume Information`, `tmp` from the scan. Group names are
  validated on creation/rename: no empty, no `.`, no `..`, none of `\/:*?"<>|`.

## 4. Volume resolution

The app is **volume-agnostic** — nothing is hardcoded to `E:\`.

`volume_root()` (a `OnceLock`, resolved once):

1. **CLI override**: if any command-line argument is a single ASCII letter
   (`Pirlauncher.exe G`, `G:` or `G:\` all work), that drive becomes the library volume.
2. **Default**: the root of the volume the executable lives on
   (`std::env::current_exe()` → last ancestor, e.g. `E:\some\dir\app.exe` → `E:\`).

From the volume root everything is derived: `data_dir()` = `<volume>:\PirLauncher\data`,
groups = top-level folders of the volume. The built-in generator scans the same volume.

> ⚠️ If the exe is launched from a different volume than the library, pass the letter
> explicitly; otherwise the app will look at the wrong drive.

## 5. Data files

All under `<volume>:\PirLauncher\data\`.

### `games_list.json` — source of truth (generated)

```json
{
  "last_updated": "2026-12-08T13:43:15.355Z",
  "categories": [
    {
      "name": "_EMU",
      "games": [
        { "name": "MAMEUI", "exe": "E:\\_EMU\\MAMEUI\\mameui.exe", "icon": "data/icons/MAMEUI.png" }
      ]
    }
  ]
}
```

- `exe` paths are absolute, with the letter of the volume they were generated on.
  If you move the library to another volume, regenerate the list.
- Games whose exe could not be found are still listed with empty `exe`/`icon`
  (placeholders) and get an entry in the overrides file.
- The app never edits this file except through `delete_game` / group operations
  (which keep it consistent on disk).

### `game_meta.json` — app memory (favorites + ratings)

```json
{ "007 First Light": { "favorite": true, "rating": 8 } }
```

- Key = **game folder name** (see §3). This is why favorites/ratings survive moves
  between groups and volume changes.
- `rating` is an integer 0–10; `0`/missing = no rating (shown as `-`).
- Created automatically on first save; missing/corrupt file = empty memory, never an error.
- Cleaned up automatically when a game is deleted (`delete_game`) or its group is
  deleted (`delete_group`).

### `pirlauncher_overrides.json` — manual exe overrides (generator input)

```json
{ "Some Game": "Retail\\somegame.exe" }
```

- Key = game folder name; value = path of the main exe **relative to the game folder**.
- Written/maintained by the generator: games without a detected exe get an empty-string
  placeholder entry to fill in manually. On the next run the override wins over
  auto-detection.

### `icons\*.png`

One icon per game, named `<game folder>.png`, extracted from the exe's embedded icon
via PowerShell (`System.Drawing.Icon.ExtractAssociatedIcon`). Only created if missing —
delete one to force re-extraction.

### Template zip — `src-tauri/data_template/data.zip`

Bootstrap template containing an empty `data/` skeleton (brand, icons, empty meta and
overrides). It is embedded in the executable at compile time (`include_bytes!`). See §8.

## 6. The Tauri app — backend reference

`src-tauri/src/main.rs` (Tauri 1.x). All commands are registered in `invoke_handler`.

| Command | Args | Behavior |
|---|---|---|
| `app_version` | — | Returns the crate version string (shown in the footer). |
| `get_games_data` | — | Reads `games_list.json`, returns it parsed. |
| `get_icon` | `rel` | Reads a file from the data dir, returns a base64 data-URI (MIME guessed from extension). Frontend passes `icons/X.png`. |
| `launch_game` | `path` | Spawns the exe with its folder as working directory (so relative paths inside the game work). |
| `open_in_explorer` | `exePath` | Opens the game folder (`parts[0..3]`) in the system file explorer. |
| `delete_game` | `exePath`, `gameName` | Recursively deletes the game folder, removes the entry from `games_list.json`, and removes its `game_meta.json` entry. |
| `get_game_meta` | — | Returns the whole meta map (empty map if file missing/corrupt). |
| `set_favorite` | `key`, `favorite` | Sets `favorite` boolean for a game folder key. |
| `set_rating` | `key`, `rating` | Sets integer rating, validated 0–10. |
| `create_group` | `name` | Validates the name, creates `<volume>:\<name>` (error if it exists), appends an empty category to the JSON. |
| `delete_group` | `name` | Recursively deletes `<volume>:\<name>`, removes the category from the JSON, cleans meta entries of its games. |
| `rename_group` | `oldName`, `newName` | Validates both, renames the folder on disk, updates the category name and rewrites every game exe path in the JSON. |
| `library_status` | — | Returns `{ volume, data_dir, games_list, games_list_exists }`; used at boot to choose between the list and the "Create games list" screen. |
| `generate_data` | — | Runs the data generator (§8) in a background thread. Every log line is emitted as a `generator-log` window event (and printed to stdout in dev). Returns `{ categories, total_games, no_exe, new_placeholders, structure_created, output_file }`, or the error message. Only one run at a time. |
| `move_game_to_group` | `exePath`, `gameName`, `newGroup` | Moves `<volume>:\old\GameFolder` → `<volume>:\new\GameFolder` (creates the new root if needed; errors if the destination already exists), moves the JSON entry to the target category (creating it if absent), rewrites the exe path, re-sorts the target category by name. No-op if the game is already in the target group. |

Internal helpers: `volume_root()` / `data_dir()` / `games_list_path()` / `meta_path()`
(§4), `validate_group_name()` (§3), `rewrite_exe_group()` (rebuilds an exe path with a
new group segment), `load_meta()` / `save_meta()` / `load_categories()` /
`save_categories()` (JSON round-trips, pretty-printed).

## 7. The Tauri app — frontend reference

`src/` — vanilla JS, no build step. `index.html` + `main.js` + `style.css`.
Tauri 1.x API accessed through `window.__TAURI__` (`invoke`, window controls).

### Boot flow

`boot()` first calls `library_status`: if `games_list.json` does not exist it renders the
**empty state** (message + **Create games list** button, which runs the generator) and
stops. Otherwise it loads `get_games_data` and `get_game_meta` in parallel → `categoriesData`,
`gameMeta` → `render()` → `updateStatus()` (footer: categories • games • favorites •
last updated). The reload button clears the icon cache, resets filters and re-boots —
so UI and disk JSON are always re-synced after any operation.

### Rendering

- One `<section class="category-section">` per group; header = title button
  (click toggles collapse, **double-click renames the group**) + group delete button.
- Game rows use a single shared CSS grid template (`:root { --row-cols }`):
  `40px | name | exe path | rating dropdown | favorite star | actions`.
- Row actions, in order: **play** (confirmation modal) → **open folder** (no confirmation)
  → **move to group** (confirmation modal) → **delete** (confirmation modal).
- Icons are lazy-loaded through `get_icon` and cached in `iconCache` (Map rel→data-URI).

### Rating dropdown (custom)

The native WebView2 `<select>` popup cannot be styled, so the rating uses a custom
widget: a button showing the current value (`-` or `1`–`10`) opening a flat popup list.
Features: current value highlighted, popup flips above the button when it sits in the
lower 2/3 of the window (`drop-up`), scroll-into-view of the current value, closes on
outside click / `Esc` / selection. Every change persists immediately via `set_rating`.

### Favorites & filtering

- Per-row star button toggles `favorite` (persisted via `set_favorite`).
- Toolbar star button (`#fav-filter`) toggles a **favorites-only** view; it combines
  with the text search in `applyFilter()` (a row must match both).
- The search box filters in real time; `Esc` inside it clears the filter.

### Group prompt modal

`openGroupPrompt()` is shared by create/rename/move flows: a grid of equal-size chips
(one per existing group, click fills the input and highlights it; typing manually
clears the highlight) plus a free-text input. Enter confirms, Esc/backdrop cancels.
Move additionally passes through the confirmation modal, which adapts its wording
("Move …" vs "Create new group … and move …").

### Toolbar menu (hamburger)

After the reload button, a hamburger button opens a small glass menu (closes on outside
click / `Esc`) with:

- **Regenerate data** — confirmation modal ("Are you sure…?"), then runs the generator.
- **About** — modal with logo, app name, tagline, version (`app_version`) and the
  repository link (opened in the system browser through `shell.open`).

### Generator log modal

`runGenerator()` opens a large modal with a monospace log panel. It listens to the
`generator-log` events and appends each line (auto-scroll while at the bottom), exactly
what the old script printed to the console. While running, a spinner is shown and the
Close button is disabled; at the end the footer shows the summary (or the error). On
success the icon cache and the filters are reset and the UI re-boots from disk.

### Error handling

Backend errors are surfaced as a transient message in the status footer
(`flashError`, auto-restores after 4 s) and logged to the console.

## 8. The data generator

`src-tauri/src/generator.rs` — a faithful Rust port of the former Node.js script
`scripts/generate_data.js` (same flow, same exclusions, same exe-scoring criteria, same
output files and formats). It runs inside the app:

- **Create games list** button — shown at boot when `games_list.json` does not exist;
- **Menu ☰ → Regenerate data** — at any time, after a confirmation.

Its output (what the script printed to the console) is shown on screen in the generator
log modal (§7).

What it does, in order:

1. **Use the app's volume** (§4) and **bootstrap the structure**: if
   `<volume>:\PirLauncher\data` does not exist, it is created by extracting the embedded
   template `data.zip` (written to a temp file, then PowerShell `Expand-Archive`) into
   `<volume>:\PirLauncher\`. An existing structure is never overwritten. This makes
   the app able to initialize a brand-new drive end-to-end.
2. **Scan** every top-level folder of the volume (skipping the reserved names, §3):
   each folder = a category; each subfolder = a game.
3. **Find the main exe** of each game:
   - manual override from `pirlauncher_overrides.json` wins (path relative to the game
     folder; a broken override is reported and ignored);
   - otherwise a recursive, depth-limited search (max depth 4) collects all `.exe` and
     scores them against the folder name: exact match 1000, contains 800, otherwise
     token overlap; ties broken by shallower depth and shorter path.
   - Games with no exe found are still listed (empty `exe`/`icon` placeholders) and get
     an empty-string entry in the overrides file to complete manually.
4. **Extract icons** from each chosen exe (PowerShell `System.Drawing`) into
   `data\icons\<folder>.png`, only if missing.
5. **Write** `games_list.json` (pretty-printed, with `last_updated`) and update the
   overrides file; print a summary (categories, games, missing exes).

Categories with zero games are omitted from the output. Re-running the generator is safe
and idempotent apart from newly appeared game folders. `game_meta.json` (favorites,
ratings) is never touched.

Port notes: folders are listed in the order the OS returns them (same as Node on
Windows); the exe tie-break compares path lengths in UTF-16 units like JavaScript; the
"same level" +50 bonus of `pickBestExe` is ported literally (in the script it compared
against the folder-name segment count, so it never applied — kept to pick the same exe).
PowerShell is spawned without a console window.

## 9. User guide (app usage)

| Action | How |
|---|---|
| Search games | Toolbar search box (real time; `Esc` clears) |
| Show favorites only | Star button in the toolbar (gold when active) |
| Collapse / expand a group | Click its title (or the toolbar buttons for all) |
| Rename a group | Double-click the group title, type the new name, Enter (Esc cancels) |
| Create a group | ➕ button in the toolbar |
| Delete a group | Trash button on the group header — recursive, with confirmation |
| Rate a game | Rating dropdown on the row (`-` = none, 1–10) |
| Favorite a game | Star button on the row |
| Launch a game | ▶️ button (confirmation modal) |
| Open the game folder | Folder button |
| Move a game to another group | Move button → pick a chip or type a new group name → confirm |
| Delete a game | Trash button on the row (confirmation modal) |
| Refresh everything | Reload button (re-reads both JSON files, resets filters) |
| Create the games list | **Create games list** button (shown when no list exists) |
| Regenerate the games list | Menu ☰ → **Regenerate data** → confirm; the log is shown on screen |
| App info | Menu ☰ → **About** (logo, name, version, repository link) |

Window controls: custom title bar (minimize / maximize / close), drag region included.

## 10. Building & development

Requirements: **Node.js ≥ 24** (Tauri CLI), Rust with the MSVC toolchain (Windows).

```bash
cd app_sources
npm install
npm run dev        # tauri dev — development with logging
npm run build      # produces the Windows executable (installer/bundle per tauri.conf.json)
```

Notes:

- The frontend has no bundler: `src/` is served as static files by Tauri.
- `cargo check` inside `src-tauri` is the fast way to validate backend changes.
- ⚠️ If the MSVC linker fails with `LNK1104: cannot open E:\tmp\...`, create the
  `E:\tmp` folder (or point `TMP`/`TEMP` somewhere writable).
- The app must run through Tauri (it uses `invoke`); opening `index.html` directly
  shows "Tauri API not available".
- Release exe: place it anywhere on the target volume — it will use that volume as the
  library root, or accept a drive-letter argument (§4).

## 11. Design decisions & constraints

- **Game identity = folder name**, never the full path: favorites, ratings and overrides
  survive moves between groups and volume changes.
- **Volume-agnostic**: no hardcoded drive letter (§4).
- **Single executable**: the data generator is part of the app (no Node.js script to run).
- **Confirmation always required** for destructive actions (launch, delete game,
  delete group, regenerate data); group rename/move use their own confirm step.
- **Single shared grid template** for all rows (`--row-cols`): aligned columns across
  groups, no per-section widths.
- **No frontend framework/dependencies**: vanilla JS + inline SVG + local Poppins font.
- **Dark glass theme**, accent purple `#900ff1` (CSS variables in `:root`).
- **Custom rating dropdown** instead of the native select (WebView2's native popup is
  not styleable).
- Data files are plain JSON, human-editable; the app re-syncs from disk on every reload.

## 12. Roadmap / TODO

- [ ] Move to **Tauri 2** (the app currently uses Tauri 1.x)
- [ ] Option to indicate that the group folders live inside a **root folder**, instead of directly on the disk root
- [ ] Option for **two levels of groups** (nested groups) — to be evaluated

---

*Author: Alessandro "PirlAGA" Di Michele — info@pirlaga.it —
http://www.atlantide-design.it — Repo: https://github.com/atlantidezign/PirLauncher*