//! Library data generator.
//!
//! Faithful port of the former standalone Node.js script
//! `scripts/generate_data.js`: same flow, same exclusions, same exe-scoring
//! criteria, same output files and formats. Everything the script printed to
//! the console is now sent, line by line, to a logger callback, which the app
//! forwards to the UI (on-screen log).
//!
//! Flow (identical to the script):
//! 1. bootstrap `<volume>:\PirLauncher\data` from the embedded template zip
//!    if it does not exist yet (an existing structure is never overwritten);
//! 2. load `pirlauncher_overrides.json` (if present);
//! 3. scan every top-level folder of the volume (= category) and every
//!    sub-folder of it (= game), picking the main exe (override first, then a
//!    depth-limited search scored by name);
//! 4. extract the missing icons (PowerShell / System.Drawing);
//! 5. write the overrides file (with empty placeholders for the games without
//!    an exe) and `games_list.json`, then print a summary.

use serde::Serialize;
use std::fs;
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR};
use std::process::Command;

/// Bootstrap template (empty `data/` skeleton: brand, icons, empty meta and
/// overrides). Embedded in the executable, so the app can initialize a
/// brand-new volume on its own.
static TEMPLATE_ZIP: &[u8] = include_bytes!("../data_template/data.zip");
const TEMPLATE_NAME: &str = "data.zip";

/// Top-level folders of the volume that are never scanned.
const EXCLUDES: [&str; 5] = [
    "PirLauncher",
    "RECYCLE.BIN",
    "$RECYCLE.BIN",
    "System Volume Information",
    "tmp",
];

/// Max depth of the recursive exe search inside a game folder.
const MAX_EXE_DEPTH: usize = 4;

// ---------- Output structures (field order = the script's JSON) ----------

#[derive(Serialize)]
struct Game {
    name: String,
    exe: String,
    icon: String,
}

#[derive(Serialize)]
struct Category {
    name: String,
    games: Vec<Game>,
}

#[derive(Serialize)]
struct Structure {
    last_updated: String,
    categories: Vec<Category>,
}

/// Result of a successful run, returned to the frontend.
#[derive(Serialize, Clone, Debug)]
pub struct Summary {
    pub categories: usize,
    pub total_games: usize,
    pub no_exe: usize,
    pub new_placeholders: usize,
    pub structure_created: bool,
    pub output_file: String,
}

// ---------- Helpers ----------

/// Spawns a hidden process (no console window flashing in release builds).
fn hidden_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Lexical equivalent of Node's `path.resolve(base, rel)`: joins (an absolute
/// `rel` wins) and normalizes `.` / `..` segments. Forward slashes are
/// accepted as separators, as on win32.
fn resolve_path(base: &Path, rel: &str) -> PathBuf {
    let rel = if MAIN_SEPARATOR == '\\' { rel.replace('/', "\\") } else { rel.to_string() };
    let joined = base.join(rel);
    let mut out = PathBuf::new();
    for comp in joined.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn path_str(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

/// `path.basename(p)`.
fn basename(p: &str) -> String {
    Path::new(p)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// String length as JavaScript counts it (UTF-16 code units): used for the
/// "shorter path wins" tie-break, exactly as in the script.
fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Normalizes a name for comparison: lowercase, alphanumerics only.
fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

/// Splits on every run of non `[a-z0-9]` characters, dropping empty tokens.
fn tokens(s: &str) -> Vec<String> {
    s.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .collect()
}

/// Similarity score between an exe name and the game folder name.
/// Higher = more likely to be the main exe.
pub fn score_exe_name(exe_path: &str, folder_name: &str) -> i64 {
    // path.basename(exePath, '.exe'): the suffix is removed only when it
    // matches exactly (case-sensitive), as Node does.
    let file = basename(exe_path);
    let stem = if file.len() > 4 && file.ends_with(".exe") { &file[..file.len() - 4] } else { file.as_str() };
    let base = norm(stem);
    let folder = norm(folder_name);
    if base == folder {
        return 1000; // exact match
    }
    if base.contains(&folder) || folder.contains(&base) {
        return 800; // contained in
    }
    // Token overlap (e.g. "007 first light" vs "007firstlight")
    let a = tokens(&exe_path.to_lowercase());
    let b = tokens(&folder_name.to_lowercase());
    if !a.is_empty() && !b.is_empty() {
        let inter = a.iter().filter(|t| b.contains(t)).count();
        let v = (2.0 * inter as f64) / ((a.len() + b.len()) as f64) * 100.0;
        return v.round() as i64;
    }
    0
}

/// Finds every `.exe` inside `game_path` (recursive, depth-limited).
/// Returns absolute paths, in directory-listing order.
pub fn find_exes(game_path: &Path, max_depth: usize) -> Vec<String> {
    fn walk(dir: &Path, depth: usize, max_depth: usize, results: &mut Vec<String>) {
        if depth > max_depth {
            return;
        }
        let entries = match fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return,
        };
        for e in entries.flatten() {
            let ft = match e.file_type() {
                Ok(ft) => ft,
                Err(_) => continue,
            };
            let full = dir.join(e.file_name());
            if ft.is_dir() {
                walk(&full, depth + 1, max_depth, results);
            } else if ft.is_file() && e.file_name().to_string_lossy().to_lowercase().ends_with(".exe") {
                results.push(path_str(&full));
            }
        }
    }
    let mut results = Vec::new();
    walk(game_path, 1, max_depth, &mut results);
    results
}

/// Picks the "most likely" exe among the candidates:
/// 1) name similarity score; 2) bonus for an exe at the same level;
/// 3) shorter path.
///
/// Note: the level bonus is ported literally from the script, which compares
/// the depth of the exe's folder with the segment count of the *folder name*
/// (normally 1), so in practice it never applies. Kept as-is on purpose, to
/// pick exactly the same exe the script picked.
pub fn pick_best_exe(exes: &[String], folder_name: &str) -> String {
    let game_depth = folder_name.split(MAIN_SEPARATOR).count();
    let score = |p: &str| -> i64 {
        let dir_depth = Path::new(p)
            .parent()
            .map(|d| path_str(d).split(MAIN_SEPARATOR).count())
            .unwrap_or(1);
        score_exe_name(p, folder_name) + if dir_depth == game_depth { 50 } else { 0 }
    };
    let mut sorted = exes.to_vec();
    // Stable sort, like V8's Array.prototype.sort.
    sorted.sort_by(|a, b| {
        let (sa, sb) = (score(a), score(b));
        sb.cmp(&sa).then_with(|| js_len(a).cmp(&js_len(b)))
    });
    sorted.into_iter().next().unwrap_or_default()
}

/// Extracts the exe's associated icon as PNG (same PowerShell command as the
/// script). Returns false (and logs a warning) on failure.
fn extract_icon(exe_path: &str, icon_path: &Path, log: &dyn Fn(&str)) -> bool {
    let script = format!(
        "[Reflection.Assembly]::LoadWithPartialName('System.Drawing'); $icon = [System.Drawing.Icon]::ExtractAssociatedIcon('{}'); if ($icon) {{ $bitmap = $icon.ToBitmap(); $bitmap.Save('{}', [System.Drawing.Imaging.ImageFormat]::Png); $icon.Dispose(); $bitmap.Dispose(); }}",
        exe_path.replace('\'', "''"),
        path_str(icon_path).replace('\'', "''")
    );
    let ok = hidden_command("powershell")
        .args(["-Command", &script])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        log(&format!("   ⚠️ Could not extract icon for: {}", basename(exe_path)));
    }
    ok
}

/// Returns the current time as an ISO-8601 UTC string with milliseconds,
/// like JavaScript's `new Date().toISOString()`.
fn iso_now() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let secs = ms.div_euclid(1000);
    let millis = ms.rem_euclid(1000);
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        y, m, d, sod / 3600, (sod % 3600) / 60, sod % 60, millis
    )
}

/// Logs every non-empty line of a process output.
fn log_output(bytes: &[u8], log: &dyn Fn(&str)) {
    let text = String::from_utf8_lossy(bytes);
    for line in text.lines() {
        let line = line.trim_end();
        if !line.is_empty() {
            log(line);
        }
    }
}

/// Library structure bootstrap: if `<volume>:\PirLauncher\data` does not
/// exist, extracts the template zip into `<volume>:\PirLauncher\` (the
/// template already contains the `data/` sub-folder).
/// Never overwrites an existing structure. Returns true if it was created.
fn ensure_library_structure(root_dir: &Path, log: &dyn Fn(&str)) -> Result<bool, String> {
    let base_dir = resolve_path(root_dir, "PirLauncher");
    let data_dir = base_dir.join("data");
    if data_dir.exists() {
        return Ok(false);
    }

    log(&format!(
        "📦 Structure {} not found: creating it from the template {}...",
        base_dir.display(),
        TEMPLATE_NAME
    ));

    let fail = |msg: String| -> Result<bool, String> {
        let line = format!(
            "❌ Structure creation failed on {} (does the volume exist?): {}",
            root_dir.display(),
            msg
        );
        log(&line);
        Err(line)
    };

    if let Err(e) = fs::create_dir_all(&base_dir) {
        return fail(e.to_string());
    }
    // The template is embedded in the executable: write it to a temporary
    // file and expand it with PowerShell, as the script did.
    let tmp_zip = std::env::temp_dir().join(format!("pirlauncher_data_template_{}.zip", std::process::id()));
    if let Err(e) = fs::write(&tmp_zip, TEMPLATE_ZIP) {
        return fail(e.to_string());
    }
    let cmd = format!(
        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
        path_str(&tmp_zip).replace('\'', "''"),
        path_str(&base_dir).replace('\'', "''")
    );
    let result = hidden_command("powershell").args(["-NoProfile", "-Command", &cmd]).output();
    let _ = fs::remove_file(&tmp_zip);
    match result {
        Ok(out) => {
            log_output(&out.stdout, log);
            log_output(&out.stderr, log);
            if !out.status.success() {
                return fail(format!(
                    "Command failed: powershell Expand-Archive (exit code {})",
                    out.status.code().map(|c| c.to_string()).unwrap_or_else(|| "?".into())
                ));
            }
        }
        Err(e) => return fail(e.to_string()),
    }
    if !data_dir.exists() {
        let line = format!("❌ The template did not create {}", data_dir.display());
        log(&line);
        return Err(line);
    }
    log(&format!("✅ Structure created: {}", data_dir.display()));
    Ok(true)
}

/// JavaScript truthiness of a JSON value (used for override entries).
fn js_truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0 && !f.is_nan()).unwrap_or(true),
        serde_json::Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// Scans one category folder, appending its games to `category`.
/// Games pushed before an error are kept, as in the script.
fn scan_category(
    category_path: &Path,
    category: &mut Category,
    overrides: &serde_json::Map<String, serde_json::Value>,
    icons_dir: &Path,
    log: &dyn Fn(&str),
) -> Result<(), String> {
    let sub_entries = fs::read_dir(category_path).map_err(|e| e.to_string())?;
    for sub_entry in sub_entries {
        let sub_entry = sub_entry.map_err(|e| e.to_string())?;
        let is_dir = sub_entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if !is_dir {
            continue;
        }
        let folder_name = sub_entry.file_name().to_string_lossy().to_string();
        let game_path = category_path.join(&folder_name);

        let mut exe_file: Option<String> = None;

        // 1) Override for this folder name (takes priority).
        if let Some(ov) = overrides.get(&folder_name) {
            if js_truthy(ov) {
                let ov = match ov.as_str() {
                    Some(s) => s,
                    None => {
                        return Err(format!(
                            "The override for \"{}\" must be a string (relative exe path), got: {}",
                            folder_name, ov
                        ))
                    }
                };
                let candidate = resolve_path(&game_path, ov);
                if candidate.exists() {
                    exe_file = Some(path_str(&candidate));
                    log(&format!("   🎮 Game: {} [override: {}]", folder_name, ov));
                } else {
                    log(&format!(
                        "   ⚠️ Override for \"{}\" points to a missing file: {}",
                        folder_name, ov
                    ));
                }
            }
        }

        // 2) Automatic search: finds every exe (sub-folders included) and
        //    picks the most likely one by name.
        if exe_file.is_none() {
            let exes = find_exes(&game_path, MAX_EXE_DEPTH);
            if !exes.is_empty() {
                let best = pick_best_exe(&exes, &folder_name);
                if exes.len() > 1 {
                    log(&format!(
                        "   ℹ️ \"{}\": found {} exes, picking {}",
                        folder_name,
                        exes.len(),
                        basename(&best)
                    ));
                }
                log(&format!("   🎮 Game: {}", folder_name));
                exe_file = Some(best);
            } else {
                log(&format!("   🎮 Game: {} [NO EXECUTABLE FOUND]", folder_name));
            }
        }

        if let Some(exe) = exe_file {
            let icon_name = format!("{}.png", folder_name);
            let icon_target = icons_dir.join(&icon_name);

            if !icon_target.exists() {
                log("      [Extracting icon...]");
                extract_icon(&exe, &icon_target, log);
            } else {
                log("      [Icon already exists]");
            }

            category.games.push(Game {
                name: folder_name,
                exe,
                icon: format!("data/icons/{}", icon_name),
            });
        } else {
            // The entry is listed anyway, with empty placeholder fields;
            // it will get an entry in the overrides file to fill in.
            category.games.push(Game {
                name: folder_name,
                exe: String::new(),
                icon: String::new(),
            });
        }
    }
    Ok(())
}

/// Runs the whole generation for the library volume `root_dir`
/// (e.g. `E:\`). Every progress line goes to `log`.
pub fn run(root_dir: &Path, log: &dyn Fn(&str)) -> Result<Summary, String> {
    let structure_created = ensure_library_structure(root_dir, log)?;
    let base_dir = resolve_path(root_dir, "PirLauncher");
    let data_dir = base_dir.join("data");
    let icons_dir = data_dir.join("icons");
    let output_file = data_dir.join("games_list.json");
    let overrides_file = data_dir.join("pirlauncher_overrides.json");

    let excludes_norm: Vec<String> = EXCLUDES.iter().map(|s| s.to_lowercase()).collect();

    let mut structure = Structure {
        last_updated: iso_now(),
        categories: Vec::new(),
    };

    // Overrides: folder name -> exe path RELATIVE to the game folder
    // (e.g. "007 First Light": "Retail\\007FirstLight.exe").
    // Loaded and applied if the file exists; otherwise it is created with
    // empty placeholders for every game whose exe was not found.
    let mut overrides: serde_json::Map<String, serde_json::Value> = serde_json::Map::new();
    if overrides_file.exists() {
        let parsed = fs::read_to_string(&overrides_file)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).map_err(|e| e.to_string()));
        match parsed {
            Ok(serde_json::Value::Object(map)) => {
                overrides = map;
                log(&format!(
                    "📋 Loaded {} overrides from {}",
                    overrides.len(),
                    overrides_file.display()
                ));
            }
            Ok(_) => log("⚠️ Invalid overrides JSON, ignoring it: not a JSON object"),
            Err(e) => log(&format!("⚠️ Invalid overrides JSON, ignoring it: {}", e)),
        }
    }

    log(&format!("🚀 Starting scan of {}...", root_dir.display()));

    let result = (|| -> Result<Summary, String> {
        fs::create_dir_all(&icons_dir).map_err(|e| e.to_string())?;
        let entries = fs::read_dir(root_dir).map_err(|e| e.to_string())?;

        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            let name = entry.file_name().to_string_lossy().to_string();
            if !is_dir || excludes_norm.contains(&name.to_lowercase()) {
                continue;
            }
            let category_path = root_dir.join(&name);
            log(&format!("\n📂 Category found: {}", name));

            let mut category = Category {
                name: name.clone(),
                games: Vec::new(),
            };

            if let Err(e) = scan_category(&category_path, &mut category, &overrides, &icons_dir, log) {
                log(&format!("      ❌ Error scanning {}: {}", name, e));
            }

            if !category.games.is_empty() {
                structure.categories.push(category);
            }
        }

        // Create/update the overrides: every game without an exe gets an
        // empty placeholder entry, to be filled in by hand (relative exe path).
        let mut new_override_count = 0;
        for cat in &structure.categories {
            for g in &cat.games {
                if g.exe.is_empty() && !overrides.contains_key(&g.name) {
                    overrides.insert(g.name.clone(), serde_json::Value::String(String::new()));
                    new_override_count += 1;
                }
            }
        }
        let ov_json = serde_json::to_string_pretty(&serde_json::Value::Object(overrides.clone()))
            .map_err(|e| e.to_string())?;
        fs::write(&overrides_file, ov_json).map_err(|e| e.to_string())?;
        if new_override_count > 0 {
            log(&format!(
                "\n📝 Added {} placeholders in {} (fill them in with the exe's relative path).",
                new_override_count,
                overrides_file.display()
            ));
        }

        let out_json = serde_json::to_string_pretty(&structure).map_err(|e| e.to_string())?;
        fs::write(&output_file, out_json).map_err(|e| e.to_string())?;
        let total_games: usize = structure.categories.iter().map(|c| c.games.len()).sum();
        let no_exe: usize = structure
            .categories
            .iter()
            .map(|c| c.games.iter().filter(|g| g.exe.is_empty()).count())
            .sum();
        log("\n✅ Done!");
        log(&format!("📂 Generated file: {}", output_file.display()));
        log(&format!("🎮 Total games: {} (without exe: {})", total_games, no_exe));
        log(&format!("🖼️ Icons saved in: {}", icons_dir.display()));

        Ok(Summary {
            categories: structure.categories.len(),
            total_games,
            no_exe,
            new_placeholders: new_override_count,
            structure_created,
            output_file: path_str(&output_file),
        })
    })();

    result.map_err(|e| {
        let line = format!("\n❌ Critical error: {}", e);
        log(&line);
        line.trim_start().to_string()
    })
}
