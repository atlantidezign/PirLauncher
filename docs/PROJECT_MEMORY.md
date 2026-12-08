# PirLauncher — Project Memory

> Knowledge file for AI agents working on this project.
> Last updated: 2026-12-08 (data generator built into the app, hamburger menu, TODO list). Also read `PROJECT_SPECS.md` (the original requests the project grew from; it is kept in Italian, as written by the author).
> Author: Alessandro "PirlAGA" Di Michele — [info@pirlaga.it](mailto:info@pirlaga.it) — [atlantide-design.it](http://www.atlantide-design.it)
> Git repo: https://github.com/atlantidezign/PirLauncher

## 1. What it is
PirLauncher is a desktop launcher for a game library on a Windows volume (the drive of whoever launches the app; overridable with a drive letter on the command line), built with **Tauri 1.x (Rust backend + WebView frontend)**. It shows games in collapsible categories (groups), with search, icons, launch, delete, **favorites, 1–10 ratings and full group management** (create/rename/move/delete). It also contains the **data generator** that scans the volume and builds the games list (it used to be a separate Node.js script, now removed).

## 2. Library layout (example on E:\)

```
E:\PirLauncher\
├── app_sources\                      # git repo root (github.com/atlantidezign/PirLauncher)
│   ├── .gitignore                   # node_modules, target/, OS junk; data/ is outside the repo
│   ├── package.json             # full metadata (author, engines node>=24); dev/build scripts via @tauri-apps/cli ^1.5
│   ├── README.md               # project README: logo, usage, author
│   ├── docs\
│   │   ├── DOCUMENTATION.md    # full documentation: app + built-in generator
│   │   ├── PROJECT_MEMORY.md   # this file
│   │   ├── PROJECT_SPECS.md    # original project specs (Italian)
│   │   ├── brand.png           # 400x300 logo (copy of data/) used by the README
│   │   └── screenshot.png      # app screenshot (1382x1037) used by the README
│   ├── src\                    # frontend (static, vanilla JS, no bundler)
│   │   ├── index.html          # UI: toolbar + menu, list, confirm/group/generator-log/About modals
│   │   ├── main.js             # frontend logic
│   │   ├── style.css           # styles; CSS variables in :root (--accent #900ff1 purple)
│   │   └── fonts\              # local Poppins (woff2, OFL)
│   └── src-tauri\
│       ├── Cargo.toml          # crate pir-launcher v1.0.0, Tauri 1.x
│       ├── data_template\data.zip # bootstrap template, embedded in the exe (include_bytes!)
│       └── src\
│           ├── main.rs         # backend: 15 Tauri commands
│           └── generator.rs    # data generator (1:1 port of the former generate_data.js)
├── data\
│   ├── games_list.json              # THE source of truth for the games list
│   ├── game_meta.json               # favorites + ratings memory (created by the app on first use)
│   ├── pirlauncher_overrides.json  # manual overrides "GameName" -> exe
│   ├── brand.png / icon.* / logo.* # branding (brand.png = README logo, 400px)
│   └── icons\*.png                 # game icons, named after the game folder
└── pirlauncher_todo_v01.txt        # user's personal TODO (ignore for technical context)
```

## 3. List generation — `src-tauri/src/generator.rs` (inside the app)
- **2026-12-08: the app/script duality is gone.** The Node script `scripts/generate_data.js` was ported 1:1 to Rust (same flow, criteria and output) and deleted. The app runs it: at startup, if `games_list.json` is missing, it shows a **Create games list** button; at any time via the hamburger menu → **Regenerate data** (with confirmation). What used to go to the console is now shown on screen in a log modal (Tauri event `generator-log`).
- The template zip is `src-tauri/data_template/data.zip`, embedded in the exe with `include_bytes!`, written to a temp file and expanded with PowerShell `Expand-Archive` (like the script did).
- Port details to preserve: folder order = whatever the OS returns (as Node on Windows); path-length tie-break in UTF-16 units like JS; the "+50 same level" bonus of `pick_best_exe` is ported literally (in the script it never fired: it compared against the segment count of the folder name); PowerShell is spawned without a console window (CREATE_NO_WINDOW). Verified on a test library: same games_list/overrides and same scores as the script (3000 cases).
- Volume: same as the app (`volume_root()`, drive-letter CLI override of the exe).
- Scans the top-level folders of the volume and, for each game folder, recursively searches for `.exe` files (max depth 4).
- **Excluded folders** (`EXCLUDES` constant in `generator.rs`): `PirLauncher`, `RECYCLE.BIN`, `$RECYCLE.BIN`, `System Volume Information`, `tmp`.
- Picks the "main" exe with `score_exe_name`: names are normalized; score 1000 if equal to the folder name, 800 if contained in it, otherwise token overlap; ties broken by depth and shorter path (`pick_best_exe`).
- Applies `data/pirlauncher_overrides.json` for manual fixes (override wins over auto-detection; games without an exe get an empty placeholder entry).
- Output: `data/games_list.json`:
  ```json
  { "last_updated": "<ISO>", "categories": [ { "name": "_EMU", "games": [ { "name": "MAMEUI", "exe": "E:\\_EMU\\MAMEUI\\mameui.exe", "icon": "data/icons/MAMEUI.png" } ] } ] }
  ```
- Exe path convention: `<volume>:\GROUP\GameFolder\...\game.exe` → group = `parts[1]`, **game folder = `parts[2]`** (it is the meta key). All exes have ≥4 segments, so the derivation is safe.
- **Structure bootstrap**: `ensure_library_structure()` — if `<volume>:\PirLauncher\data` does not exist, it extracts the embedded `data.zip` (PowerShell `Expand-Archive`) into `<volume>:\PirLauncher\` (the template already contains `data/` with brand, placeholder icons, empty meta/overrides; it does NOT contain games_list.json, which is generated right after). It never overwrites an existing structure. (The Node version was tested end-to-end with `subst` on a virtual drive; the Rust version uses the same commands but still has to be re-tested on Windows.)

## 4. Backend — `src-tauri/src/main.rs` (Tauri 1.x, volume-agnostic)
Tauri commands registered in `invoke_handler` (15):
- `library_status` → `{ volume, data_dir, games_list, games_list_exists }` (used by `boot()`).
- `generate_data` (async, blocking thread) → runs the generator, emits each log line as a `generator-log` event, returns the summary; one run at a time (AtomicBool).
- `app_version` → version string.
- `get_games_data` → reads `games_list.json` (helper `games_list_path()` = single source of the path).
- `get_icon { rel }` → reads a file from the data dir and returns a **base64 data URI** (the frontend passes `icons/X.png` via `iconRel()`).
- `launch_game { path }` → spawns the exe with the game folder as working directory.
- `delete_game { exePath, gameName }` → recursively deletes `<volume>:\GROUP\GameFolder`, removes the JSON entry **and cleans the folder's meta entry** (favorite/rating).
- `open_in_explorer { exePath }` → opens the folder in the system explorer (same derivation, `parts[0..3]`).
- **App memory** (`game_meta.json`, map `{ "<gameFolderName>": { "favorite": bool, "rating": 0-10 } }`):
  - `get_game_meta` → the whole map (empty if the file is missing/corrupt; created on first save).
  - `set_favorite { key, favorite }` / `set_rating { key, rating }` (rating validated 0–10, 0 = no rating). `key` = game folder name.
- **Group management** (top-level folders of the library volume; names validated by `validate_group_name`: no empty, no `..`, no `.`, none of `\/:*?"<>|`):
  - `create_group { name }` → creates `<volume>:\{name}` + an empty category in the JSON.
  - `delete_group { name }` → recursive `remove_dir_all` of the folder, removes the category from the JSON and cleans the meta of its games.
  - `rename_group { oldName, newName }` → renames the folder on disk, updates the category name and all exe paths in the JSON (`rewrite_exe_group`).
  - `move_game_to_group { exePath, gameName, newGroup }` → physically moves `<volume>:\old\GameFolder` to `<volume>:\new\GameFolder` (creates the folder if missing), moves the JSON entry, rewrites the exe and re-sorts the category by name.

✅ **Volume-agnostic**: no hardcoded `E:\` path. `volume_root()` (OnceLock) derives the volume: 1) single-letter CLI parameter (e.g. `Pirlauncher.exe G`; `G:` and `G:\` are accepted), 2) default = root of the current exe's volume (`current_exe()` → ancestors). From there: `data_dir()` = `<volume>:\PirLauncher\data`, and groups are top-level folders of the volume. ⚠️ The exe must live on the library volume (or be given the parameter), otherwise it looks at the wrong drive.

## 5. Frontend — `src/main.js` (vanilla JS, no build)
- `boot()`: first `library_status`; if `games_list.json` is missing it shows the empty state (`renderEmptyState`, **Create games list** button → `runGenerator()`). Otherwise it loads `get_games_data` + `get_game_meta` in parallel → `categoriesData` / `gameMeta` → `render()` + `updateStatus()`.
- **Meta key**: `metaKey(game)` derives the folder name from the exe (`parts[2]`, same logic as the backend) → favorite and rating follow the folder even when it is moved to another group.
- `render()`: one `<section class="category-section">` per category; header with a clickable title (toggles `.collapsed`), **double-click on the title → rename group**, trash button → delete group (with confirmation). CSS-grid rows.
- **Single column template** in `style.css` (`:root { --row-cols }`): `40px minmax(0,1.8fr) minmax(0,1.4fr) 58px 36px 165px` = icon | name | exe path | rating | favorite | actions. Same template for all rows.
- Row actions (order: play, folder, **move**, trash):
  - `.play-btn` → `launchGame()` with confirmation modal.
  - `.folder-btn` → `open_in_explorer`, no confirmation.
  - `.move-btn` (green on hover) → `handleMoveGame()`: group modal with chips of the existing groups + input for a new name → `move_game_to_group` → `boot()`.
  - `.delete-btn` → `deleteGame()` with confirmation modal.
- **Rating**: custom dropdown (button + flat `<ul>` popup; not the native WebView2 `<select>`, whose popup cannot be styled). Options `-`/1–10; current value highlighted; the popup flips upwards (`drop-up`) below 2/3 of the window height; closes on outside click/Esc/selection.
- **Favorite**: per-row `.fav-btn` star toggle; the `#fav-filter` toolbar button (**on the left, after the input** — it is a filter) shows favorites only (combines with the text search in `applyFilter`).
- **Toolbar**: `#filter` (real-time search, Esc clears), `#fav-filter` + separator, then `#collapse-all`, `#expand-all`, separator, `#create-group`, `#reload-list` (reload: `iconCache.clear()` + reset filters + `boot()`), `#menu-btn` (hamburger, menu `#app-menu`: **Regenerate data** with confirmation, **About**).
- **Generator**: `runGenerator()` opens `#gen-overlay` (monospace log, spinner, Close disabled while running), listens to `generator-log`, and at the end resets cache/filters and re-runs `boot()`.
- **About**: `#about-overlay` with logo.svg, name, tagline, version (`app_version`) and the repo link, opened in the system browser (`shell.open`).
- `openConfirmModal(game, ...)`: also accepts `game.iconUrl` (a direct image, e.g. the app icon).
- Modals: `openConfirmModal` (launch/delete/group-delete/regenerate) and `openGroupPrompt` (create/rename/move: chips + input, Enter/Esc/backdrop click).
- Backend errors are flashed in the status footer (`flashError`, back to normal after 4 s).
- `iconCache` = Map rel→data URI; it must be cleared when files on disk change (the reload button does it).
- `exeRelPath(exe)`: shows the relative path, stripping group + game folder.
- Status bar: categories • games • N favorites • updated.

## 6. Build & dev
- Dev: `cd E:\PirLauncher\app_sources && npm run dev` (or `cargo check` in `src-tauri` to compile without running).
- ⚠️ The MSVC linker uses `E:\tmp` as temp: on `LNK1104: cannot open E:\tmp\...`, create the `E:\tmp` folder (or set TMP/TEMP).
- The frontend uses Tauri `invoke`: it needs `tauri dev`, it cannot be opened as a static file.
- JS can be checked with `node --check src/main.js`.

## 7. Decisions (to be respected)
- No JS dependencies/framework on the frontend: vanilla + inline SVG.
- Confirmation always required for launch, delete game, delete group and regenerate data (explicitly wanted by the user).
- Deleting a game deletes ONLY the game folder (+ meta entry), not the icon in `data/icons`.
- Columns aligned across all groups through the single `--row-cols`: do not introduce per-section widths.
- **Meta key = game folder name** (user choice, 2026-12): data survives moves between groups; do not use the full path as a key.
- Dark style with **purple `#900ff1`** accent (the old blue #0963b6 was replaced).
- **Single executable**: no separate Node script any more; the generator lives in the app. UI text and code comments are always in English.
- **No hardcoded drive**: the app derives the volume (exe location, with a single-letter CLI override). Do not reintroduce literal `E:\` in paths.
- Custom rating dropdown (flat popup, no borders) instead of the native select: the native WebView2 popup cannot be styled.

## 8. TODO (requested by the user, not started)
- **Move to Tauri 2** (the app is on Tauri 1.x).
- **Library root option**: let the user say that the group folders live inside a root folder, instead of directly on the disk root (affects `volume_root()`-based paths, the generator scan, group create/rename/delete/move, and the exe path parsing `parts[1]`/`parts[2]`).
- **Two levels of groups?** (idea to evaluate: nested groups; would also change the exe path convention and the meta key derivation).

## 9. How to work with the user
The user (Italian, on Windows) prefers small, targeted changes; on ambiguity about structure/data, ask directly instead of inventing. The app UI, the code comments and the documentation are all in **English**; the conversation with the user is in Italian.
