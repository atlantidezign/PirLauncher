# PirLauncher — Memoria di progetto

> File di conoscenza per gli agenti AI che lavorano su questo progetto.
> Aggiornato il: 2026-12-08. Leggere anche `PROJECT_SPECS.md` (richieste originali da cui è nato il progetto).
> Autore: Alessandro "PirlAGA" Di Michele — [info@pirlaga.it](mailto:info@pirlaga.it) — [atlantide-design.it](http://www.atlantide-design.it)
> Repo git: https://github.com/atlantidezign/PirLauncher

## 1. Cos'è
PirLauncher è un launcher desktop per una libreria di giochi su un volume Windows (il drive di chi lancia l'app, override con lettera via CLI), costruito con **Tauri 1.x (Rust backend + WebView frontend)**. Mostra i giochi in categorie (gruppi) collassabili, con ricerca, icone, avvio, eliminazione, **preferiti, voti 1–10 e gestione completa dei gruppi** (crea/rinomina/sposta/elimina).

## 2. Layout della libreria (esempio su E:\)

```
E:\PirLauncher\
├── app_sources\                      # root del repo git (github.com/atlantidezign/PirLauncher)
│   ├── .gitignore                   # node_modules, target/, OS junk; data/ è fuori dal repo
│   ├── package.json             # metadati completi (author, engines node>=24); scripts dev/build via @tauri-apps/cli ^1.5
│   ├── README.md               # README progetto (inglese): logo, uso, autore
│   ├── docs\
│   │   ├── DOCUMENTATION.md    # documentazione completa (inglese): app + script
│   │   ├── PROJECT_MEMORY.md   # questo file
│   │   ├── PROJECT_SPECS.md    # specifiche originali del progetto
│   │   ├── brand.png           # logo 400x300 (copia da data/) usato dal README
│   │   └── screenshot.png      # screenshot app (1382x1037) usato dal README (thumb 400px + link full)
│   ├── scripts\
│   │   ├── generate_data.js    # script Node che genera games_list.json scandendo E:\
│   │   └── data_template\data.zip
│   ├── src\                    # frontend (statico, vanilla JS, niente bundler)
│   │   ├── index.html          # UI: toolbar, lista, modale conferma, modale gruppo
│   │   ├── main.js             # logica frontend
│   │   ├── style.css           # stili; variabili CSS in :root (--accent #900ff1 viola)
│   │   └── fonts\              # Poppins locale (woff2, OFL)
│   └── src-tauri\
│       ├── Cargo.toml          # crate pir-launcher v1.0.0, Tauri 1.x
│       └── src\main.rs         # backend: 13 comandi Tauri, path hardcoded
├── data\
│   ├── games_list.json              # LA fonte di verità della lista giochi
│   ├── game_meta.json               # memoria preferiti+voti (creato dall'app al primo uso)
│   ├── pirlauncher_overrides.json  # override manuali "NomeGioco" -> exe
│   ├── brand.png / icon.* / logo.* # branding (brand.png = logo README, 400px)
│   └── icons\*.png                 # icone dei giochi, nominate come la cartella gioco
└── pirlauncher_todo_v01.txt        # TODO utente (ignorare per il contesto tecnico)
```

## 3. Generazione della lista — `scripts/generate_data.js`
- Scandisce le cartelle di `E:\` (depth-limited) e per ogni cartella gioco cerca ricorsivamente gli `.exe` (max depth 4).
- **Esclusioni cartelle** (hardcoded in `excludes`, linea ~85): `PirLauncher`, `RECYCLE.BIN`, `$RECYCLE.BIN`, `System Volume Information`, `tmp`.
- Sceglie l'exe "principale" con `scoreExeName`: normalizza i nomi, punteggio 1000 se coincide col nome cartella, 800 se contenuto-in, altrimenti overlap di token; pareggia con parità di profondità e path più corto (`pickBestExe`).
- Applica `data/pirlauncher_overrides.json` per fix manuali puntuali.
- Output: `data/games_list.json`:
  ```json
  { "last_updated": "<ISO>", "categories": [ { "name": "_EMU", "games": [ { "name": "MAMEUI", "exe": "E:\\_EMU\\MAMEUI\\mameui.exe", "icon": "data/icons/MAMEUI.png" } ] } ] }
  ```
- Convenzione percorso exe: `<volume>:\GRUPPO\CartellaGioco\...\game.exe` → gruppo = `parts[1]`, **cartella gioco = `parts[2]`** (è la chiave del meta). Tutti gli exe hanno ≥4 segmenti: la derivazione è sicura.
- **Volume**: parametro CLI opzionale (una lettera, es. `node generate_data.js G`); default = volume in cui vive lo script (`path.parse(__dirname).root`). `rootDir` = volume, `baseDir` = `<volume>:\PirLauncher`.
- **Bootstrap struttura (2026-12)**: `ensureLibraryStructure()` — se `<volume>:\PirLauncher\data` non esiste, scompatta `scripts/data_template/data.zip` (PowerShell `Expand-Archive`) in `<volume>:\PirLauncher\` (il template contiene gia' `data/` con brand, icone placeholder, meta/override vuoti; NON contiene games_list.json, che viene generato). Non sovrascrive mai una struttura esistente. Testato end-to-end con `subst` su unité virtuale.

## 4. Backend — `src-tauri/src/main.rs` (Tauri 1.x, volume-agnostic)
Comandi Tauri registrati in `invoke_handler` (13):
- `app_version` → stringa versione.
- `get_games_data` → legge `games_list.json` (helper `games_list_path()` = unica sorgente del path).
- `get_icon { rel }` → legge un file da `E:/PirLauncher/data` e lo restituisce in **base64 data-URI** (frontend passa `icons/X.png` via `iconRel()`).
- `launch_game { path }` → spawn dell'exe con working directory = cartella del gioco.
- `delete_game { exePath, gameName }` → cancella ricorsivamente `E:\GRUPPO\CartellaGioco`, rimuove la voce dal JSON **e pulisce la voce meta** (preferito/voto) della cartella.
- `open_in_explorer { exePath }` → apre la cartella nel explorer di sistema (derivazione identica, `parts[0..3]`).
- **Memoria app** (`game_meta.json`, mappa `{ "<nomeCartellaGioco>": { "favorite": bool, "rating": 0-10 } }`):
  - `get_game_meta` → l'intera mappa (mappa vuota se il file non esiste/corrotto; viene creato al primo salvataggio).
  - `set_favorite { key, favorite }` / `set_rating { key, rating }` (rating validato 0–10, 0 = nessun voto). `key` = nome cartella gioco.
- **Gestione gruppi** (cartelle root del volume di riferimento; nomi validati da `validate_group_name`: no vuoti, no `..`, no `.`, no `\/:*?"<>|`):
  - `create_group { name }` → crea `<volume>:\{name}` + categoria vuota nel JSON.
  - `delete_group { name }` → `remove_dir_all` ricorsivo della cartella root, rimuove la categoria dal JSON e pulisce il meta dei suoi giochi.
  - `rename_group { oldName, newName }` → rinomina la cartella su disco, aggiorna nome categoria e tutti i path exe nel JSON (`rewrite_exe_group`).
  - `move_game_to_group { exePath, gameName, newGroup }` → sposta fisicamente `<volume>:\vecchio\CartellaGioco` in `<volume>:\nuovo\CartellaGioco` (crea la root se manca), sposta la voce nel JSON, riscrive l'exe e riordina la categoria per nome.

✅ **Volume-agnostic (2026-12)**: nessun path `E:\` hardcoded. `volume_root()` (OnceLock) deriva il volume: 1) parametro CLI a una lettera (es. `Pirlauncher.exe G`, accetta anche `G:` / `G:\`), 2) default = root del volume dell'exe corrente (`current_exe()` → ancestors). Da lì: `data_dir()` = `<volume>:\PirLauncher\data`, e i gruppi sono cartelle root del volume. ⚠️ L'exe deve vivere sul volume della libreria (o passare il parametro), altrimenti guarda il volume sbagliato.

## 5. Frontend — `src/main.js` (vanilla JS, niente build)
- `boot()`: carica in parallelo `get_games_data` + `get_game_meta` → `categoriesData` / `gameMeta` → `render()` + `updateStatus()`.
- **Meta/chiave**: `metaKey(game)` deriva il nome cartella dall'exe (`parts[2]`, stesso logica del backend) → preferito e voto follow della cartella anche se spostata di gruppo.
- `render()`: una `<section class="category-section">` per categoria; header con titolo cliccabile (toggle `.collapsed`), **doppio click sul titolo → rinomina gruppo**, bottino cestino → elimina gruppo (con conferma). Tabella con righe a griglia CSS.
- **Template colonne unico** in `style.css` (`:root { --row-cols }`): `40px minmax(0,1.8fr) minmax(0,1.4fr) 58px 36px 165px` = icona | nome | path exe | voto | preferito | azioni. Stesso template per tutte le righe.
- Azioni riga (ordine: play, cartella, **move**, cestino):
  - `.play-btn` → `launchGame()` con modale conferma.
  - `.folder-btn` → `open_in_explorer`, senza conferma.
  - `.move-btn` (verde hover) → `handleMoveGame()`: modale gruppo con chip dei gruppi esistenti + input per nome nuovo → `move_game_to_group` → `boot()`.
  - `.delete-btn` → `deleteGame()` con modale conferma.
- **Voto**: dropdown custom (bottone + `<ul>` popup flat, non il `<select>` nativo di WebView2 perché il suo popup non è styllabile). Opzioni `-`/1–10; voce corrente evidenziata; il popup si flipa in alto (`drop-up`) sotto i 2/3 dell'altezza finestra; chiusura con click fuori/Esc/click voce.
- **Preferito**: stellina `.fav-btn` toggle per riga; filtro `#fav-filter` nella toolbar (**a sinistra, dopo l'input** — è un filtro) mostra solo i favoriti (si combina con la ricerca testuale in `applyFilter`).
- **Toolbar**: `#filter` (search in tempo reale, Esc pulisce), `#fav-filter` + separatore, poi `#collapse-all`, `#expand-all`, separatore, `#create-group`, `#reload-list` (reload: `iconCache.clear()` + azzera filtri + `boot()`).
- Modali: `openConfirmModal` (launch/delete/group-delete) e `openGroupPrompt` (create/rename/move: chip + input, Enter/Esc/click backdrop).
- Errori backend mostrati lampeggianti nello status footer (`flashError`, 4s poi ritorna normale).
- `iconCache` = Map rel→data-URI; va svuotata quando i file su disco cambiano (il bottone reload lo fa).
- `exeRelPath(exe)`: mostra il path relativo togliendo gruppo + cartella gioco.
- Status bar: categorie • giochi • N favorites • updated.

## 6. Build & dev
- Dev: `cd E:\PirLauncher\app_sources && npm run dev` (o `cargo check` in `src-tauri` per compilare senza avviare).
- ⚠️ Il linker MSVC usa `E:\tmp` come temp: se dà `LNK1104: impossible to open E:\tmp\...`, creare la cartella `E:\tmp` (o impostare TMP/TEMP).
- Frontend usa invoke Tauri: serve `tauri dev`, non si apre come file statico.
- JS verificabile con `node --check src/main.js`.

## 7. Scelte e decisioni (da rispettare)
- Nessuna dipendenza JS/framework sul frontend: vanilla + SVG inline.
- Conferma sempre richiesta per launch, delete gioco e delete gruppo (voluto esplicitamente dall'utente).
- Delete gioco cancella SOLO la cartella gioco (+ voce meta), non l'icona in `data/icons`.
- Colonne allineate tra tutti i gruppi via `--row-cols` unico: non introdurre larghezze per-sezione.
- **Chiave meta = nome cartella gioco** (scelta utente 2026-12): i dati sopravvivono agli spostamenti di gruppo; non usare il path completo come chiave.
- Stile scuro con accent **viola `#900ff1`** (il vecchio blu #0963b6 è stato sostituito).
- **Nessun drive hardcoded**: app e script derivano il volume (exe/proprio posizione, con override a una lettera via CLI). Non reintrodurre `E:\` letterali nei path.
- Dropdown voto custom (popup flat senza bordi) invece del select nativo: il popup nativo WebView2 non è styllabile.

## 8. Come chiedere all'utente
L'utente (Italiano, su Windows) preferisce modifiche piccole e mirate; per ambiguità su struttura/dati chiedere direttamente invece di inventare. Le UI dell'app sono in **inglese** (label/bottoni), la comunicazione con l'utente in italiano.