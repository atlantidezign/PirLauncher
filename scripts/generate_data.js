const fs = require('fs').promises;
const fsSync = require('fs');
const path = require('path');
const { exec, execSync } = require('child_process');
const util = require('util');

const execAsync = util.promisify(exec);

// Normalizza un nome per il confronto: minuscolo, solo alfanumerici.
const norm = (s) => s.toLowerCase().replace(/[^a-z0-9]/g, '');

// Punteggio di somiglianza tra nome di un exe e nome della cartella del gioco.
// Piu' alto = piu' probabile che sia l'exe principale.
function scoreExeName(exePath, folderName) {
  const base = norm(path.basename(exePath, '.exe'));
  const folder = norm(folderName);
  if (base === folder) return 1000;                 // coincidenza esatta
  if (base.includes(folder) || folder.includes(base)) return 800; // contenuto in
  // overlap di token (es. "007 first light" vs "007firstlight")
  const tokens = (s) => s.split(/[^a-z0-9]+/).filter(Boolean);
  const a = tokens(exePath.toLowerCase());
  const b = tokens(folderName.toLowerCase());
  if (a.length && b.length) {
    const inter = a.filter((t) => b.includes(t)).length;
    return Math.round((2 * inter) / (a.length + b.length) * 100);
  }
  return 0;
}

// Cerca tutti gli .exe dentro gamePath (ricorsivo, depth-limited).
// Restituisce array di path assoluti, ordine invariato rispetto a readdir.
async function findExes(gamePath, maxDepth = 4) {
  const results = [];
  async function walk(dir, depth) {
    if (depth > maxDepth) return;
    let entries;
    try { entries = await fs.readdir(dir, { withFileTypes: true }); }
    catch { return; }
    for (const e of entries) {
      const full = path.join(dir, e.name);
      if (e.isDirectory()) {
        await walk(full, depth + 1);
      } else if (e.isFile() && e.name.toLowerCase().endsWith('.exe')) {
        results.push(full);
      }
    }
  }
  await walk(gamePath, 1);
  return results;
}

// Sceglie l'exe "piu' probabile" tra i candidati:
// 1) score di somiglianza col nome cartella; 2) parita' a livello figlio;
// 3) path piu' corto.
function pickBestExe(exes, folderName) {
  const gameDepth = folderName.split(path.sep).length;
  return exes.slice().sort((a, b) => {
    const sa = scoreExeName(a, folderName) + (path.dirname(a).split(path.sep).length === gameDepth ? 50 : 0);
    const sb = scoreExeName(b, folderName) + (path.dirname(b).split(path.sep).length === gameDepth ? 50 : 0);
    if (sb !== sa) return sb - sa;
    return a.length - b.length;
  })[0];
}

async function extractIcon(exePath, iconPath) {
  const command = `powershell -Command "[Reflection.Assembly]::LoadWithPartialName('System.Drawing'); $icon = [System.Drawing.Icon]::ExtractAssociatedIcon('${exePath.replace(/'/g, "''")}'); if ($icon) { $bitmap = $icon.ToBitmap(); $bitmap.Save('${iconPath.replace(/'/g, "''")}', [System.Drawing.Imaging.ImageFormat]::Png); $icon.Dispose(); $bitmap.Dispose(); }"`;

  try {
    await execAsync(command);
    return true;
  } catch (err) {
    console.error(`   ⚠️ Could not extract icon for: ${path.basename(exePath)}`);
    return false;
  }
}

// Volume di riferimento: parametro opzionale da CLI (una sola lettera,
// es. "node generate_data.js G" oppure "G:" o "G:\\).
// Default: il volume in cui risiede lo script (la struttura PirLauncher
// vive alla root del volume: <volume>:\PirLauncher\app_sources\scripts).
function resolveVolumeRoot() {
  const arg = process.argv[2];
  if (arg !== undefined) {
    const t = String(arg).trim().replace(/[:\\/]+$/, '');
    if (!/^[A-Za-z]$/.test(t)) {
      console.error(`❌ Parametro volume non valido: "${arg}" (attesa una sola lettera, es. G)`);
      process.exit(1);
    }
    return `${t.toUpperCase()}:\\`;
  }
  // Default: root del volume dello script (es. E:\PirLauncher\app_sources\scripts -> E:\)
  return path.parse(path.resolve(__dirname)).root;
}

// Bootstrap della struttura libreria: se <volume>:\PirLauncher\data non
// esiste, scompatta il template zip (scripts/data_template/data.zip) dentro
// <volume>:\PirLauncher\ — il template contiene gia' la sottocartella data/.
// Non sovrascrive mai una struttura esistente.
function ensureLibraryStructure(rootDir) {
  const baseDir = path.resolve(rootDir, 'PirLauncher');
  const dataDir = path.join(baseDir, 'data');
  if (fsSync.existsSync(dataDir)) return false;

  const templateZip = path.join(__dirname, 'data_template', 'data.zip');
  if (!fsSync.existsSync(templateZip)) {
    console.error(`❌ Template mancante: ${templateZip}`);
    process.exit(1);
  }

  console.log(`📦 Struttura ${baseDir} non trovata: la creo dal template ${path.basename(templateZip)}...`);
  try {
    fsSync.mkdirSync(baseDir, { recursive: true });
    const cmd = `powershell -NoProfile -Command "Expand-Archive -LiteralPath '${templateZip}' -DestinationPath '${baseDir}' -Force"`;
    execSync(cmd, { stdio: 'inherit' });
  } catch (err) {
    console.error(`❌ Creazione struttura fallita su ${rootDir} (volume inesistente?): ${err.message.split('\n')[0]}`);
    process.exit(1);
  }
  if (!fsSync.existsSync(dataDir)) {
    console.error(`❌ Il template non ha creato ${dataDir}`);
    process.exit(1);
  }
  console.log(`✅ Struttura creata: ${dataDir}`);
  return true;
}

async function main() {
  const rootDir = resolveVolumeRoot();
  ensureLibraryStructure(rootDir);
  const baseDir = path.resolve(rootDir, 'PirLauncher');
  const dataDir = path.join(baseDir, 'data');
  const iconsDir = path.join(dataDir, 'icons');
  const outputFile = path.join(dataDir, 'games_list.json');
  const overridesFile = path.join(dataDir, 'pirlauncher_overrides.json');

  const excludes = ['PirLauncher', 'RECYCLE.BIN', '$RECYCLE.BIN', 'System Volume Information', 'tmp'];
  const excludesNorm = excludes.map((s) => s.toLowerCase());

  const structure = {
    last_updated: new Date().toISOString(),
    categories: []
  };

  // Override: nome cartella -> path RELATIVO dell'exe rispetto alla cartella
  // del gioco (es. "007 First Light": "Retail\\007FirstLight.exe").
  // Se il file esiste viene caricato e applicato; altrimenti viene creato
  // con placeholder vuoti per tutti i giochi in cui non si trova l'exe.
  let overrides = {};
  if (fsSync.existsSync(overridesFile)) {
    try {
      overrides = JSON.parse(await fs.readFile(overridesFile, 'utf8'));
      console.log(`📋 Caricati ${Object.keys(overrides).length} override da ${overridesFile}`);
    } catch (err) {
      console.error(`⚠️ Overrides JSON non valido, li ignoro: ${err.message}`);
    }
  }

  console.log(`🚀 Inizio scansione di ${rootDir}...`);

  try {
    await fs.mkdir(iconsDir, { recursive: true });
    const entries = await fs.readdir(rootDir, { withFileTypes: true });

    for (const entry of entries) {
      if (entry.isDirectory() && !excludesNorm.includes(entry.name.toLowerCase())) {
        const categoryPath = path.join(rootDir, entry.name);
        console.log(`\n📂 Categoria trovata: ${entry.name}`);

        const category = {
          name: entry.name,
          games: []
        };

        try {
          const subEntries = await fs.readdir(categoryPath, { withFileTypes: true });

          for (const subEntry of subEntries) {
            if (!subEntry.isDirectory()) continue;
            const gamePath = path.join(categoryPath, subEntry.name);
            const folderName = subEntry.name;

            let exeFile = null;

            // 1) Override specifico per nome cartella (ha priorita').
            const ov = overrides[folderName];
            if (ov) {
              const candidate = path.resolve(gamePath, ov);
              if (fsSync.existsSync(candidate)) {
                exeFile = candidate;
                console.log(`   🎮 Gioco: ${folderName} [override: ${ov}]`);
              } else {
                console.error(`   ⚠️ Override per "${folderName}" punta a file inesistente: ${ov}`);
              }
            }

            // 2) Ricerca automatica: cerca tutti gli exe (anche in
            //    sottocartelle) e sceglie il piu' probabile per nome.
            if (!exeFile) {
              const exes = await findExes(gamePath);
              if (exes.length > 0) {
                exeFile = pickBestExe(exes, folderName);
                if (exes.length > 1) {
                  console.log(`   ℹ️ "${folderName}": trovati ${exes.length} exe, scelgo ${path.basename(exeFile)}`);
                }
                console.log(`   🎮 Gioco: ${folderName}`);
              } else {
                console.log(`   🎮 Gioco: ${folderName} [NESSUN ESEGUIBILE TROVATO]`);
              }
            }

            if (exeFile) {
              const iconName = `${folderName}.png`;
              const iconTarget = path.join(iconsDir, iconName);

              if (!fsSync.existsSync(iconTarget)) {
                console.log(`      [Estrazione icona...]`);
                await extractIcon(exeFile, iconTarget);
              } else {
                console.log(`      [Icona già esistente]`);
              }

              category.games.push({
                name: folderName,
                exe: exeFile,
                icon: `data/icons/${iconName}`
              });
            } else {
              // L'elemento viene incluso comunque, con campi vuoti come
              // placeholder; verra' segnalato negli override da compilare.
              category.games.push({
                name: folderName,
                exe: '',
                icon: ''
              });
            }
          }
        } catch (err) {
          console.error(`      ❌ Errore nella scansione di ${entry.name}: ${err.message}`);
        }

        if (category.games.length > 0) {
          structure.categories.push(category);
        }
      }
    }

    // Genera/aggiorna gli override: per ogni gioco senza exe crea una voce
    // con placeholder vuoto da compilare manualmente (path relativo dell'exe).
    let newOverrideCount = 0;
    for (const cat of structure.categories) {
      for (const g of cat.games) {
        if (!g.exe && !(g.name in overrides)) {
          overrides[g.name] = '';
          newOverrideCount++;
        }
      }
    }
    await fs.writeFile(overridesFile, JSON.stringify(overrides, null, 2));
    if (newOverrideCount > 0) {
      console.log(`\n📝 Aggiunti ${newOverrideCount} placeholder in ${overridesFile} (compilali con il path relativo dell'exe).`);
    }

    await fs.writeFile(outputFile, JSON.stringify(structure, null, 2));
    const totalGames = structure.categories.reduce((n, c) => n + c.games.length, 0);
    const noExe = structure.categories.reduce(
      (n, c) => n + c.games.filter((g) => !g.exe).length, 0);
    console.log(`\n✅ Operazione completata!`);
    console.log(`📂 File generato: ${outputFile}`);
    console.log(`🎮 Giochi totali: ${totalGames} (senza exe: ${noExe})`);
    console.log(`🖼️ Icone salvate in: ${iconsDir}`);
  } catch (err) {
    console.error(`\n❌ Errore critico: ${err.message}`);
  }
}

main();