// Nasconde la finestra console nelle build release (la mantiene in dev per il logging)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::Command;
use std::sync::OnceLock;

/// Codifica in base64 (implementazione minimale, senza dipendenze extra).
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
    // Esegue il gioco con la sua cartella come working directory,
    // cosi' i path relativi funzionano correttamente.
    if let Some(parent) = std::path::Path::new(&path).parent() {
        cmd.current_dir(parent);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

// ---------- Volume di riferimento (drive della libreria) ----------
// Default: il volume in cui risiede l'eseguibile corrente (l'exe vive
// di solito alla root del volume). Override opzionale: parametro da
// riga di comando con una sola lettera (es. "Pirlauncher.exe G", "G:"
// o "G:\\" sono tutti validi).
static VOLUME_ROOT: OnceLock<std::path::PathBuf> = OnceLock::new();

fn volume_root() -> &'static std::path::Path {
    VOLUME_ROOT.get_or_init(|| {
        // 1) Parametro CLI: una lettera sola (con eventuale ":" o "\\")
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
        // 2) Default: root del volume dell'eseguibile corrente
        //    (es. E:\foo\bar.exe -> E:\)
        std::env::current_exe()
            .ok()
            .and_then(|p| p.ancestors().last().map(|a| a.to_path_buf()))
            .unwrap_or_else(|| std::path::PathBuf::from("\\"))
    })
}

/// Cartella data della libreria: <volume>:\PirLauncher\data
fn data_dir() -> std::path::PathBuf {
    volume_root().join("PirLauncher").join("data")
}

/// Path del JSON delle categorie (unica sorgente di verita').
fn games_list_path() -> std::path::PathBuf {
    data_dir().join("games_list.json")
}

/// Valida il nome di un gruppo (cartella root del volume di riferimento).
fn validate_group_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("Il nome del gruppo non puo' essere vuoto".to_string());
    }
    if n.contains("..") || n.contains('.') || n.chars().any(|c| "\\/:*?\"<>|".contains(c)) {
        return Err(format!("Nome gruppo non valido: '{}'", n));
    }
    Ok(n.to_string())
}

/// Riscrive il path di un exe sostituendo il segmento del gruppo:
/// "<volume>\\vecchio\\Cartella\\..." -> "<volume>\\nuovo\\Cartella\\..."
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
        .map_err(|e| format!("Errore lettura JSON: {}", e))?;
    let val: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| format!("Errore parsing JSON: {}", e))?;
    Ok(val)
}

/// Restituisce l'icona come data URL (base64). `rel` e' il path
/// relativo alla cartella data della libreria (es. "data/icons/MAMEUI.png").
#[tauri::command]
fn get_icon(rel: String) -> Result<String, String> {
    let base = data_dir();
    let path = base.join(rel.trim_start_matches('/').replace('/', std::path::MAIN_SEPARATOR_STR));
    let bytes = std::fs::read(&path)
        .map_err(|e| format!("Errore lettura icona {}: {}", rel, e))?;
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

/// Cancella la cartella del gioco, rimuove la voce dal JSON e lo risalva.
/// Da "<volume>\\GRUPPO\\007 First Light\\Retail\\game.exe" ricava la
/// cartella del gioco: <volume>\\GRUPPO\\007 First Light.
#[tauri::command]
fn delete_game(exe_path: String, game_name: String) -> Result<(), String> {
    // 1. Ricava e cancella la cartella del gioco.
    let norm = exe_path.replace('/', "\\");
    let parts: Vec<&str> = norm.split('\\').filter(|p| !p.is_empty()).collect();
    // parts[0] = lettera dell'unita' (es. "E:")
    if parts.len() < 3 {
        return Err(format!("Impossibile determinare la cartella del gioco per: {}", exe_path));
    }
    let game_folder = format!("{}\\{}\\{}", parts[0], parts[1], parts[2]);
    let folder = std::path::Path::new(&game_folder);
    if folder.is_dir() {
        std::fs::remove_dir_all(folder)
            .map_err(|e| format!("Errore cancellazione cartella {}: {}", game_folder, e))?;
    }

    // 2. Rimuove la voce dal JSON e lo risalva sovrascritto.
    let json_path = games_list_path();
    let content = std::fs::read_to_string(&json_path)
        .map_err(|e| format!("Errore lettura JSON: {}", e))?;
    let mut val: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| format!("Errore parsing JSON: {}", e))?;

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
        .map_err(|e| format!("Errore serializzazione JSON: {}", e))?;
    std::fs::write(json_path, out + "\n")
        .map_err(|e| format!("Errore scrittura JSON: {}", e))?;

    // 3. Rimuove l'eventuale voce meta (preferito/voto) associata alla cartella.
    let mut meta = load_meta();
    if meta.remove(parts[2]).is_some() {
        save_meta(meta)?;
    }
    Ok(())
}

/// Apre la cartella del gioco nel file explorer di sistema.
/// Ricava la cartella dal path dell'exe come in delete_game:
/// "<volume>\\GRUPPO\\GameName\\...\\game.exe" -> <volume>\\GRUPPO\\GameName
#[tauri::command]
fn open_in_explorer(exe_path: String) -> Result<(), String> {
    let norm = exe_path.replace('/', "\\");
    let parts: Vec<&str> = norm.split('\\').filter(|p| !p.is_empty()).collect();
    // Stessa derivazione della cartella usata da delete_game:
    // parts[0] = unita' ("E:"), parts[1] = gruppo, parts[2] = cartella del gioco.
    if parts.len() < 2 {
        return Err(format!("Impossibile determinare la cartella per: {}", exe_path));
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

// ---------- Memoria app (preferiti + voti) ----------
// Persistenza in <volume>:/PirLauncher/data/game_meta.json:
// { "<nome cartella gioco>": { "favorite": bool, "rating": 0-10 } }

fn meta_path() -> std::path::PathBuf {
    data_dir().join("game_meta.json")
}

/// Carica il file meta; se assente o corrotto parte da un map vuoto.
fn load_meta() -> serde_json::Map<String, serde_json::Value> {
    std::fs::read_to_string(meta_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_meta(map: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let out = serde_json::to_string_pretty(&map)
        .map_err(|e| format!("Errore serializzazione meta: {}", e))?;
    std::fs::write(meta_path(), out + "\n")
        .map_err(|e| format!("Errore scrittura meta: {}", e))?;
    Ok(())
}

/// Restituisce l'intera mappa meta (nome cartella -> {favorite, rating}).
#[tauri::command]
fn get_game_meta() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    Ok(load_meta())
}

/// Imposta lo stato "preferito" di un gioco.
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
        .ok_or("voce meta non valida".to_string())?
        .insert("favorite".to_string(), serde_json::Value::Bool(favorite));
    save_meta(map)
}

/// Imposta il voto (1-10; 0 azzera il voto).
#[tauri::command]
fn set_rating(key: String, rating: i32) -> Result<(), String> {
    if !(0..=10).contains(&rating) {
        return Err(format!("Voto non valido: {} (atteso 0-10)", rating));
    }
    let mut map = load_meta();
    let entry = map
        .entry(key)
        .or_insert_with(|| serde_json::json!({}));
    if !entry.is_object() {
        *entry = serde_json::json!({});
    }
    entry.as_object_mut()
        .ok_or("voce meta non valida".to_string())?
        .insert("rating".to_string(), serde_json::Value::Number(rating.into()));
    save_meta(map)
}

// ---------- Gestione gruppi (cartelle root del volume di riferimento) ----------

fn load_categories() -> Result<serde_json::Value, String> {
    let content = std::fs::read_to_string(games_list_path())
        .map_err(|e| format!("Errore lettura JSON: {}", e))?;
    serde_json::from_str(&content).map_err(|e| format!("Errore parsing JSON: {}", e))
}

fn save_categories(val: &serde_json::Value) -> Result<(), String> {
    let out = serde_json::to_string_pretty(val)
        .map_err(|e| format!("Errore serializzazione JSON: {}", e))?;
    std::fs::write(games_list_path(), out + "\n")
        .map_err(|e| format!("Errore scrittura JSON: {}", e))
}

/// Crea un nuovo gruppo: cartella root <volume>\<name> + voce nel JSON.
#[tauri::command]
fn create_group(name: String) -> Result<(), String> {
    let name = validate_group_name(&name)?;
    let dir = volume_root().join(&name);
    if dir.exists() {
        return Err(format!("Il gruppo '{}' esiste gia'.", name));
    }
    std::fs::create_dir(&dir)
        .map_err(|e| format!("Errore creazione cartella {}: {}", dir.display(), e))?;

    let mut val = load_categories()?;
    if let Some(cats) = val.get_mut("categories").and_then(|c| c.as_array_mut()) {
        cats.push(serde_json::json!({ "name": name, "games": [] }));
    }
    save_categories(&val)
}

/// Elimina un gruppo: rimuove la cartella root (ricorsivamente) e la voce
/// dal JSON; pulisce anche il meta (preferiti/voti) dei giochi contenuti.
#[tauri::command]
fn delete_group(name: String) -> Result<(), String> {
    let name = validate_group_name(&name)?;
    let dir = volume_root().join(&name);
    if !dir.is_dir() {
        return Err(format!("Il gruppo '{}' non esiste su disco.", name));
    }
    std::fs::remove_dir_all(&dir)
        .map_err(|e| format!("Errore eliminazione {}: {}", dir.display(), e))?;

    // Rimuove la categoria dal JSON e il meta dei suoi giochi.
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

/// Rinomina un gruppo: rinomina la cartella su disco, aggiorna il nome
/// categoria nel JSON e i path exe di tutti i suoi giochi.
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
        return Err(format!("Il gruppo '{}' non esiste su disco.", old_name));
    }
    if new_dir.exists() {
        return Err(format!("Il gruppo '{}' esiste gia'.", new_name));
    }
    std::fs::rename(&old_dir, &new_dir)
        .map_err(|e| format!("Errore rinomina {}: {}", old_dir.display(), e))?;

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

/// Sposta la cartella di un gioco in un altro gruppo (esistente o nuovo
/// creato al volo) e aggiorna il path exe nel JSON.
/// Identifica il gioco per nome cartella (parts[2] del path exe), come
/// chiave del meta: cosi' preferito/voto follow della cartella.
#[tauri::command]
fn move_game_to_group(exe_path: String, game_name: String, new_group: String) -> Result<(), String> {
    let new_group = validate_group_name(&new_group)?;
    let norm = exe_path.replace('/', "\\");
    let parts: Vec<&str> = norm.split('\\').filter(|p| !p.is_empty()).collect();
    if parts.len() < 3 {
        return Err(format!("Impossibile determinare la cartella del gioco per: {}", exe_path));
    }
    let old_group = parts[1];
    let game_folder = parts[2];
    if old_group == new_group {
        return Ok(());
    }

    // Se il gruppo di destinazione non esiste, crea la cartella root.
    let new_dir = volume_root().join(&new_group);
    if !new_dir.exists() {
        std::fs::create_dir(&new_dir)
            .map_err(|e| format!("Errore creazione gruppo {}: {}", new_group, e))?;
    }

    // Sposta fisicamente la cartella del gioco.
    let src = volume_root().join(old_group).join(game_folder);
    let dst = new_dir.join(game_folder);
    if src.is_dir() {
        if dst.exists() {
            return Err(format!("'{}' esiste gia' nel gruppo '{}'.", game_folder, new_group));
        }
        std::fs::rename(&src, &dst)
            .map_err(|e| format!("Errore spostamento {}: {}", src.display(), e))?;
    }

    // Aggiorna il JSON: sposta la voce di categoria e riscrive l'exe.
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
        // Troca (o crea) la categoria di destinazione e vi aggiunge il gioco.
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
            app_version
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}