// Hides the console window in release builds (kept in dev for logging)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod generator;

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// Base64 encoding (minimal implementation, no extra dependencies).
fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[((n >> 18) & 63) as usize] as char);
        out.push(ALPHABET[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[tauri::command]
fn launch_game(path: String) -> Result<(), String> {
    println!("Launching: {}", path);
    let mut cmd = Command::new(&path);
    // Runs the game with its own folder as working directory,
    // so that relative paths inside the game work.
    if let Some(parent) = std::path::Path::new(&path).parent() {
        cmd.current_dir(parent);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

// ---------- Library volume (drive of the library) ----------
// Default: the volume the current executable lives on. Optional override:
// a command-line parameter with a single drive letter (e.g.
// "Pirlauncher.exe G"; "G:" and "G:\\" are accepted too).
static VOLUME_ROOT: OnceLock<std::path::PathBuf> = OnceLock::new();

fn volume_root() -> &'static std::path::Path {
    VOLUME_ROOT.get_or_init(|| {
        // 1) CLI parameter: a single letter (optionally followed by ":" or "\\")
        if let Some(letter) = std::env::args().skip(1).find_map(|a| {
            let t = a.trim();
            let t = t.trim_end_matches(|c| c == '\\' || c == '/');
            let mut chars = t.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphabetic() => Some(c.to_ascii_uppercase()),
                _ => None,
            }
        }) {
            return std::path::PathBuf::from(format!("{}:\\", letter));
        }
        // 2) Default: root of the current executable's volume
        //    (e.g. E:\foo\bar.exe -> E:\)
        std::env::current_exe()
            .ok()
            .and_then(|p| p.ancestors().last().map(|a| a.to_path_buf()))
            .unwrap_or_else(|| std::path::PathBuf::from("\\"))
    })
}

/// Library data folder: <volume>:\PirLauncher\data
fn data_dir() -> std::path::PathBuf {
    volume_root().join("PirLauncher").join("data")
}

/// Path of the categories JSON (single source of truth).
fn games_list_path() -> std::path::PathBuf {
    data_dir().join("games_list.json")
}

/// Validates a group name (a top-level folder of the library volume).
fn validate_group_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("The group name cannot be empty".to_string());
    }
    if n.contains("..") || n.contains('.') || n.chars().any(|c| "\\/:*?\"<>|".contains(c)) {
        return Err(format!("Invalid group name: '{}'", n));
    }
    Ok(n.to_string())
}

/// Rewrites an exe path replacing its group segment:
/// "<volume>\\old\\Folder\\..." -> "<volume>\\new\\Folder\\..."
fn rewrite_exe_group(exe: &str, new_group: &str) -> String {
    let normalized = exe.replace('/', "\\");
    let parts: Vec<&str> = normalized.split('\\').filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 {
        format!("{}\\{}\\{}", parts[0], new_group, parts[2..].join("\\"))
    } else {
        exe.to_string()
    }
}

#[tauri::command]
fn get_games_data() -> Result<serde_json::Value, String> {
    let json_path = games_list_path();
    let content = std::fs::read_to_string(json_path)
        .map_err(|e| format!("Error reading JSON: {}", e))?;
    let val: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| format!("Error parsing JSON: {}", e))?;
    Ok(val)
}

/// Returns an icon as a (base64) data URL. `rel` is the path relative
/// to the library data folder (e.g. "icons/MAMEUI.png").
#[tauri::command]
fn get_icon(rel: String) -> Result<String, String> {
    let base = data_dir();
    let path = base.join(rel.trim_start_matches('/').replace('/', std::path::MAIN_SEPARATOR_STR));
    let bytes = std::fs::read(&path)
        .map_err(|e| format!("Error reading icon {}: {}", rel, e))?;
    let mime = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| match e.to_ascii_lowercase().as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            _ => "application/octet-stream",
        })
        .unwrap_or("application/octet-stream");
    Ok(format!("data:{};base64,{}", mime, base64_encode(&bytes)))
}

/// Deletes the game folder, removes its entry from the JSON and saves it.
/// From "<volume>\\GROUP\\007 First Light\\Retail\\game.exe" it derives
/// the game folder: <volume>\\GROUP\\007 First Light.
#[tauri::command]
fn delete_game(exe_path: String, game_name: String) -> Result<(), String> {
    // 1. Derive and delete the game folder.
    let norm = exe_path.replace('/', "\\");
    let parts: Vec<&str> = norm.split('\\').filter(|p| !p.is_empty()).collect();
    // parts[0] = drive letter (e.g. "E:")
    if parts.len() < 3 {
        return Err(format!("Cannot determine the game folder for: {}", exe_path));
    }
    let game_folder = format!("{}\\{}\\{}", parts[0], parts[1], parts[2]);
    let folder = std::path::Path::new(&game_folder);
    if folder.is_dir() {
        std::fs::remove_dir_all(folder)
            .map_err(|e| format!("Error deleting folder {}: {}", game_folder, e))?;
    }

    // 2. Remove the entry from the JSON and overwrite it.
    let json_path = games_list_path();
    let content = std::fs::read_to_string(&json_path)
        .map_err(|e| format!("Error reading JSON: {}", e))?;
    let mut val: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| format!("Error parsing JSON: {}", e))?;

    if let Some(cats) = val.get_mut("categories").and_then(|c| c.as_array_mut()) {
        for cat in cats.iter_mut() {
            if let Some(games) = cat.get_mut("games").and_then(|g| g.as_array_mut()) {
                games.retain(|g| {
                    let same_exe = g.get("exe").and_then(|e| e.as_str()) == Some(exe_path.as_str());
                    let same_name = g.get("name").and_then(|n| n.as_str()) == Some(game_name.as_str());
                    !(same_exe || same_name)
                });
            }
        }
    }

    let out = serde_json::to_string_pretty(&val)
        .map_err(|e| format!("Error serializing JSON: {}", e))?;
    std::fs::write(json_path, out + "\n")
        .map_err(|e| format!("Error writing JSON: {}", e))?;

    // 3. Remove the folder's meta entry (favorite/rating), if any.
    let mut meta = load_meta();
    if meta.remove(parts[2]).is_some() {
        save_meta(meta)?;
    }
    Ok(())
}

/// Opens the game folder in the system file explorer.
/// The folder is derived from the exe path as in delete_game:
/// "<volume>\\GROUP\\GameName\\...\\game.exe" -> <volume>\\GROUP\\GameName
#[tauri::command]
fn open_in_explorer(exe_path: String) -> Result<(), String> {
    let norm = exe_path.replace('/', "\\");
    let parts: Vec<&str> = norm.split('\\').filter(|p| !p.is_empty()).collect();
    // Same folder derivation used by delete_game:
    // parts[0] = drive ("E:"), parts[1] = group, parts[2] = game folder.
    if parts.len() < 2 {
        return Err(format!("Cannot determine the folder for: {}", exe_path));
    }
    let folder = if parts.len() >= 3 {
        format!("{}\\{}\\{}", parts[0], parts[1], parts[2])
    } else {
        format!("{}\\{}", parts[0], parts[1])
    };
    let _ = std::process::Command::new("explorer")
        .arg(folder)
        .spawn();
    Ok(())
}

// ---------- App memory (favorites + ratings) ----------
// Persisted in <volume>:/PirLauncher/data/game_meta.json:
// { "<game folder name>": { "favorite": bool, "rating": 0-10 } }

fn meta_path() -> std::path::PathBuf {
    data_dir().join("game_meta.json")
}

/// Loads the meta file; if missing or corrupt, starts from an empty map.
fn load_meta() -> serde_json::Map<String, serde_json::Value> {
    std::fs::read_to_string(meta_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_meta(map: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let out = serde_json::to_string_pretty(&map)
        .map_err(|e| format!("Error serializing meta: {}", e))?;
    std::fs::write(meta_path(), out + "\n")
        .map_err(|e| format!("Error writing meta: {}", e))?;
    Ok(())
}

/// Returns the whole meta map (folder name -> {favorite, rating}).
#[tauri::command]
fn get_game_meta() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    Ok(load_meta())
}

/// Sets the "favorite" flag of a game.
#[tauri::command]
fn set_favorite(key: String, favorite: bool) -> Result<(), String> {
    let mut map = load_meta();
    let entry = map
        .entry(key)
        .or_insert_with(|| serde_json::json!({}));
    if !entry.is_object() {
        *entry = serde_json::json!({});
    }
    entry.as_object_mut()
        .ok_or("invalid meta entry".to_string())?
        .insert("favorite".to_string(), serde_json::Value::Bool(favorite));
    save_meta(map)
}

/// Sets the rating (1-10; 0 clears it).
#[tauri::command]
fn set_rating(key: String, rating: i32) -> Result<(), String> {
    if !(0..=10).contains(&rating) {
        return Err(format!("Invalid rating: {} (expected 0-10)", rating));
    }
    let mut map = load_meta();
    let entry = map
        .entry(key)
        .or_insert_with(|| serde_json::json!({}));
    if !entry.is_object() {
        *entry = serde_json::json!({});
    }
    entry.as_object_mut()
        .ok_or("invalid meta entry".to_string())?
        .insert("rating".to_string(), serde_json::Value::Number(rating.into()));
    save_meta(map)
}

// ---------- Group management (top-level folders of the library volume) ----------

fn load_categories() -> Result<serde_json::Value, String> {
    let content = std::fs::read_to_string(games_list_path())
        .map_err(|e| format!("Error reading JSON: {}", e))?;
    serde_json::from_str(&content).map_err(|e| format!("Error parsing JSON: {}", e))
}

fn save_categories(val: &serde_json::Value) -> Result<(), String> {
    let out = serde_json::to_string_pretty(val)
        .map_err(|e| format!("Error serializing JSON: {}", e))?;
    std::fs::write(games_list_path(), out + "\n")
        .map_err(|e| format!("Error writing JSON: {}", e))
}

/// Creates a new group: top-level folder <volume>\<name> + JSON entry.
#[tauri::command]
fn create_group(name: String) -> Result<(), String> {
    let name = validate_group_name(&name)?;
    let dir = volume_root().join(&name);
    if dir.exists() {
        return Err(format!("The group '{}' already exists.", name));
    }
    std::fs::create_dir(&dir)
        .map_err(|e| format!("Error creating folder {}: {}", dir.display(), e))?;

    let mut val = load_categories()?;
    if let Some(cats) = val.get_mut("categories").and_then(|c| c.as_array_mut()) {
        cats.push(serde_json::json!({ "name": name, "games": [] }));
    }
    save_categories(&val)
}

/// Deletes a group: removes the top-level folder (recursively) and its JSON
/// entry; also cleans the meta (favorites/ratings) of the games it contained.
#[tauri::command]
fn delete_group(name: String) -> Result<(), String> {
    let name = validate_group_name(&name)?;
    let dir = volume_root().join(&name);
    if !dir.is_dir() {
        return Err(format!("The group '{}' does not exist on disk.", name));
    }
    std::fs::remove_dir_all(&dir)
        .map_err(|e| format!("Error deleting {}: {}", dir.display(), e))?;

    // Remove the category from the JSON and the meta of its games.
    let mut val = load_categories()?;
    let mut removed_keys: Vec<String> = Vec::new();
    if let Some(cats) = val.get_mut("categories").and_then(|c| c.as_array_mut()) {
        for cat in cats.iter_mut() {
            if cat.get("name").and_then(|n| n.as_str()) == Some(name.as_str()) {
                if let Some(games) = cat.get("games").and_then(|g| g.as_array()) {
                    for g in games {
                        if let Some(exe) = g.get("exe").and_then(|e| e.as_str()) {
                            let normalized = exe.replace('/', "\\");
                            let parts: Vec<&str> = normalized.split('\\').filter(|p| !p.is_empty()).collect();
                            if parts.len() >= 3 {
                                removed_keys.push(parts[2].to_string());
                            }
                        }
                    }
                }
            }
        }
        cats.retain(|cat| cat.get("name").and_then(|n| n.as_str()) != Some(name.as_str()));
    }
    save_categories(&val)?;

    if !removed_keys.is_empty() {
        let mut meta = load_meta();
        for k in &removed_keys {
            meta.remove(k);
        }
        save_meta(meta)?;
    }
    Ok(())
}

/// Renames a group: renames the folder on disk, updates the category name
/// in the JSON and the exe paths of all its games.
#[tauri::command]
fn rename_group(old_name: String, new_name: String) -> Result<(), String> {
    let old_name = validate_group_name(&old_name)?;
    let new_name = validate_group_name(&new_name)?;
    if old_name == new_name {
        return Ok(());
    }
    let old_dir = volume_root().join(&old_name);
    let new_dir = volume_root().join(&new_name);
    if !old_dir.is_dir() {
        return Err(format!("The group '{}' does not exist on disk.", old_name));
    }
    if new_dir.exists() {
        return Err(format!("The group '{}' already exists.", new_name));
    }
    std::fs::rename(&old_dir, &new_dir)
        .map_err(|e| format!("Error renaming {}: {}", old_dir.display(), e))?;

    let mut val = load_categories()?;
    if let Some(cats) = val.get_mut("categories").and_then(|c| c.as_array_mut()) {
        for cat in cats.iter_mut() {
            if cat.get("name").and_then(|n| n.as_str()) == Some(old_name.as_str()) {
                cat.as_object_mut().map(|o| o.insert("name".to_string(), serde_json::Value::String(new_name.clone())));
                if let Some(games) = cat.get_mut("games").and_then(|g| g.as_array_mut()) {
                    for g in games.iter_mut() {
                        if let Some(exe) = g.get("exe").and_then(|e| e.as_str()).map(|s| s.to_string()) {
                            let new_exe = rewrite_exe_group(&exe, &new_name);
                            g.as_object_mut().map(|o| o.insert("exe".to_string(), serde_json::Value::String(new_exe)));
                        }
                    }
                }
            }
        }
    }
    save_categories(&val)
}

/// Moves a game folder to another group (existing, or created on the fly)
/// and updates the exe path in the JSON.
/// The game is identified by its folder name (parts[2] of the exe path), the
/// same key as the meta: favorite/rating follow the folder.
#[tauri::command]
fn move_game_to_group(exe_path: String, game_name: String, new_group: String) -> Result<(), String> {
    let new_group = validate_group_name(&new_group)?;
    let norm = exe_path.replace('/', "\\");
    let parts: Vec<&str> = norm.split('\\').filter(|p| !p.is_empty()).collect();
    if parts.len() < 3 {
        return Err(format!("Cannot determine the game folder for: {}", exe_path));
    }
    let old_group = parts[1];
    let game_folder = parts[2];
    if old_group == new_group {
        return Ok(());
    }

    // If the target group does not exist, create its top-level folder.
    let new_dir = volume_root().join(&new_group);
    if !new_dir.exists() {
        std::fs::create_dir(&new_dir)
            .map_err(|e| format!("Error creating group {}: {}", new_group, e))?;
    }

    // Physically move the game folder.
    let src = volume_root().join(old_group).join(game_folder);
    let dst = new_dir.join(game_folder);
    if src.is_dir() {
        if dst.exists() {
            return Err(format!("'{}' already exists in group '{}'.", game_folder, new_group));
        }
        std::fs::rename(&src, &dst)
            .map_err(|e| format!("Error moving {}: {}", src.display(), e))?;
    }

    // Update the JSON: move the entry between categories and rewrite the exe.
    let mut val = load_categories()?;
    let mut moved_entry: Option<serde_json::Value> = None;
    if let Some(cats) = val.get_mut("categories").and_then(|c| c.as_array_mut()) {
        for cat in cats.iter_mut() {
            if let Some(games) = cat.get_mut("games").and_then(|g| g.as_array_mut()) {
                if let Some(idx) = games.iter().position(|g| {
                    let same_exe = g.get("exe").and_then(|e| e.as_str()) == Some(exe_path.as_str());
                    let same_name = g.get("name").and_then(|n| n.as_str()) == Some(game_name.as_str());
                    same_exe || same_name
                }) {
                    let mut entry = games.remove(idx);
                    if let Some(exe) = entry.get_mut("exe") {
                        if let Some(s) = exe.as_str() {
                            let new_exe = serde_json::Value::String(rewrite_exe_group(s, &new_group));
                            *exe = new_exe;
                        }
                    }
                    moved_entry = Some(entry);
                    break;
                }
            }
        }
    }

    if let Some(entry) = moved_entry {
        // Find (or create) the target category and add the game to it.
        let mut found = false;
        if let Some(cats) = val.get_mut("categories").and_then(|c| c.as_array_mut()) {
            for cat in cats.iter_mut() {
                if cat.get("name").and_then(|n| n.as_str()) == Some(new_group.as_str()) {
                    if let Some(games) = cat.get_mut("games").and_then(|g| g.as_array_mut()) {
                        games.push(entry.clone());
                        games.sort_by(|a, b| {
                            let an = a.get("name").and_then(|n| n.as_str()).unwrap_or("");
                            let bn = b.get("name").and_then(|n| n.as_str()).unwrap_or("");
                            an.cmp(bn)
                        });
                    }
                    found = true;
                    break;
                }
            }
        }
        if !found {
            if let Some(cats) = val.get_mut("categories").and_then(|c| c.as_array_mut()) {
                cats.push(serde_json::json!({ "name": new_group, "games": [entry] }));
            }
        }
    }
    save_categories(&val)
}

// ---------- Library data generation (former generate_data.js) ----------

/// Guard against two generations running at the same time.
static GENERATING: AtomicBool = AtomicBool::new(false);

/// Library status, used by the frontend at boot to decide whether to show
/// the list or the "Create games list" screen.
#[derive(serde::Serialize)]
struct LibraryStatus {
    volume: String,
    data_dir: String,
    games_list: String,
    games_list_exists: bool,
}

#[tauri::command]
fn library_status() -> LibraryStatus {
    let list = games_list_path();
    LibraryStatus {
        volume: volume_root().display().to_string(),
        data_dir: data_dir().display().to_string(),
        games_list: list.display().to_string(),
        games_list_exists: list.is_file(),
    }
}

/// Runs the data generator (bootstrap + scan + icons + games_list.json) on
/// the library volume. Every log line is emitted to the window as a
/// "generator-log" event (the UI shows it on screen) and also printed to
/// stdout (visible in dev). Returns the summary, or the error message.
#[tauri::command]
async fn generate_data(window: tauri::Window) -> Result<generator::Summary, String> {
    if GENERATING.swap(true, Ordering::SeqCst) {
        return Err("A data generation is already running.".to_string());
    }
    let root = volume_root().to_path_buf();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let log = |line: &str| {
            println!("{}", line);
            let _ = window.emit("generator-log", line.to_string());
        };
        generator::run(&root, &log)
    })
    .await
    .map_err(|e| format!("Generator task failed: {}", e))
    .and_then(|r| r);
    GENERATING.store(false, Ordering::SeqCst);
    result
}

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            launch_game,
            get_games_data,
            get_icon,
            delete_game,
            open_in_explorer,
            get_game_meta,
            set_favorite,
            set_rating,
            create_group,
            delete_group,
            rename_group,
            move_game_to_group,
            library_status,
            generate_data,
            app_version
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}