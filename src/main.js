// PirLauncher - Frontend (Tauri 1.5 Optimized)

window.addEventListener('error', (e) => {
    console.error('Global error:', e);
    const s = document.getElementById('status');
    if (s) s.textContent = 'JS error: ' + e.message;
});

// With Tauri 1.x the API is exposed under window.__TAURI__
// (direct check, for maximum compatibility with Tauri 1.5)
const invoke = (window.__TAURI__ && window.__TAURI__.invoke) ? window.__TAURI__.invoke : null;

// Window handling (Tauri 1.x)
let appWindow = null;
if (window.__TAURI__ && window.__TAURI__.window) {
    appWindow = window.__TAURI__.window.getCurrent();
}

if (!invoke) {
    console.error('Tauri API (invoke) not found. The app must be run through tauri dev.');
    const loader = document.getElementById('game-list');
    if (loader) loader.innerHTML = '<div class="loader">Tauri API not available (Run via tauri dev)</div>';
}

// --- Window Controls Setup ---
function setupWindowControls() {
    if (!appWindow) {
        console.warn('appWindow not found. Check the Tauri configuration.');
        return;
    }
    
    document.getElementById('btn-minimize')?.addEventListener('click', () => appWindow.minimize());
    document.getElementById('btn-maximize')?.addEventListener('click', () => appWindow.toggleMaximize());
    document.getElementById('btn-close')?.addEventListener('click', () => appWindow.close());
}

// --- Data Management ---
let categoriesData = [];
let lastUpdated = '';
// App memory: { "<folder name>": { favorite: bool, rating: 0-10 } }
let gameMeta = {};
let favOnly = false; // is the "favorites only" filter active?

const listEl = document.getElementById('game-list');
const filterEl = document.getElementById('filter');
const statusEl = document.getElementById('status-info');
const versionEl = document.getElementById('version');

// App version in the footer and in the About modal (custom Rust command: app_version)
let appVersion = '';
if (invoke) {
    invoke('app_version')
        .then((v) => { appVersion = v; if (versionEl) versionEl.textContent = 'v' + v; })
        .catch(() => { if (versionEl) versionEl.textContent = ''; });
} else if (versionEl) {
    versionEl.textContent = 'v1.0.0';
}

async function boot() {
    if (!invoke) return;
    try {
        // No games list yet (first run / new volume): offer to create it.
        const lib = await invoke('library_status');
        if (!lib.games_list_exists) {
            categoriesData = [];
            gameMeta = {};
            lastUpdated = '';
            renderEmptyState(lib);
            if (statusEl) statusEl.textContent = 'No games list found';
            return;
        }
        console.log('Loading data...');
        const [data, meta] = await Promise.all([
            invoke('get_games_data'),
            invoke('get_game_meta').catch(() => ({})),
        ]);
        console.log('Data received:', data);
        categoriesData = data.categories || [];
        gameMeta = meta || {};
        lastUpdated = data.last_updated || '';
        render();
        updateStatus();
    } catch (err) {
        console.error('Error during boot:', err);
        if (listEl) listEl.innerHTML = `<div class="loader">Error loading data:<br><small>${err}</small></div>`;
    }
}

function updateStatus() {
    const total = categoriesData.reduce((n, c) => n + (c.games ? c.games.length : 0), 0);
    const favs = Object.values(gameMeta).filter(m => m && m.favorite).length;
    if (statusEl) {
        statusEl.textContent = `${categoriesData.length} categories • ${total} games` +
            (favs ? ` • ${favs} favorites` : '') +
            (lastUpdated ? ` • updated: ${lastUpdated}` : '');
    }
}

// --- Meta (favorites / ratings) ---
// The key is the game folder name, derived from the exe path
// with the same logic used on the Rust side: E:\__GROUP\GameName\...\game.exe -> GameName
function metaKey(game) {
    const exe = String(game.exe || '').replace(/\//g, '\\');
    const parts = exe.split('\\').filter(p => p.length > 0);
    if (parts.length >= 3) return parts[2];
    if (parts.length === 2) return parts[1];
    return game.name;
}

function metaOf(key) {
    if (!gameMeta[key]) gameMeta[key] = {};
    return gameMeta[key];
}

async function toggleFavorite(key, btn) {
    const cur = !!(gameMeta[key] && gameMeta[key].favorite);
    const next = !cur;
    try {
        await invoke('set_favorite', { key, favorite: next });
        metaOf(key).favorite = next;
        btn.classList.toggle('active', next);
        updateStatus();
        applyFilter(filterEl.value);
    } catch (err) {
        console.error('set_favorite error:', err);
    }
}

async function rateGame(key, rating) {
    try {
        await invoke('set_rating', { key, rating });
        metaOf(key).rating = rating;
    } catch (err) {
        console.error('set_rating error:', err);
    }
}

// --- Custom rating dropdown (the native WebView2 select popup cannot be styled) ---
let openRatingMenu = null;
function closeRatingMenu() {
    if (openRatingMenu) {
        openRatingMenu.classList.add('hidden');
        const row = openRatingMenu.closest('.game-row');
        if (row) row.classList.remove('rating-open');
        openRatingMenu = null;
    }
}
document.addEventListener('click', (e) => {
    if (openRatingMenu && !e.target.closest('.rating-select')) closeRatingMenu();
});
document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') closeRatingMenu();
});

// Builds the rating selector (0-10) for a row.
// 0 = no rating, shown as "-".
function buildRating(game, row) {
    const key = metaKey(game);

    const wrap = document.createElement('div');
    wrap.className = 'cell-rating';

    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'rating-select';
    btn.title = 'Rating (1-10)';

    const list = document.createElement('ul');
    list.className = 'rs-list hidden';
    const items = [];
    for (let v = 0; v <= 10; v++) {
        const li = document.createElement('li');
        li.textContent = v === 0 ? '-' : String(v);
        li.dataset.value = String(v);
        li.addEventListener('click', (e) => {
            e.stopPropagation();
            rateGame(key, v);
            paintValue();
            closeRatingMenu();
        });
        items.push(li);
        list.appendChild(li);
    }

    function paintValue() {
        const cur = gameMeta[key] ? (gameMeta[key].rating || 0) : 0;
        btn.textContent = cur === 0 ? '-' : String(cur);
        // highlight the current value in the popup
        for (const li of items) {
            li.classList.toggle('current', Number(li.dataset.value) === cur);
        }
    }
    paintValue();

    btn.addEventListener('click', (e) => {
        e.stopPropagation();
        const wasOpen = openRatingMenu === list;
        closeRatingMenu();
        if (!wasOpen) {
            // flip upwards when the button sits in the lower part of the window
            // (threshold: 2/3 of the viewport height)
            const rect = btn.getBoundingClientRect();
            const lowZone = rect.top > (window.innerHeight * 2) / 3;
            list.classList.toggle('drop-up', lowZone);
            list.classList.remove('hidden');
            openRatingMenu = list;
            // scroll the current rating into view
            const cur = gameMeta[key] ? (gameMeta[key].rating || 0) : 0;
            const curLi = items[cur];
            if (curLi) curLi.scrollIntoView({ block: 'nearest' });
            // the open row goes above the following ones (stacking context)
            row.classList.add('rating-open');
        } else {
            row.classList.remove('rating-open');
        }
    });

    wrap.appendChild(btn);
    wrap.appendChild(list);
    row.appendChild(wrap);
}

// --- Rendering Logic ---
function render() {
    if (!listEl) return;
    listEl.innerHTML = '';
    for (const cat of categoriesData) {
        const section = document.createElement('section');
        section.className = 'category-section';
        section.dataset.cat = cat.name.toLowerCase();

        const header = document.createElement('div');
        header.className = 'category-header';

        const title = document.createElement('button');
        title.className = 'category-title';
        title.innerHTML =
            `<span class="chevron">▼</span> ${escapeHtml(cat.name)}` +
            `<span class="count">${(cat.games || []).length}</span>`;
        title.addEventListener('click', () => section.classList.toggle('collapsed'));
        title.addEventListener('dblclick', (e) => { e.stopPropagation(); handleRenameGroup(cat); });
        title.title = `${cat.name} — double click to rename`;

        const delGroupBtn = document.createElement('button');
        delGroupBtn.className = 'row-btn delete-btn';
        delGroupBtn.title = 'Delete group (and all its games)';
        delGroupBtn.innerHTML = `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 4h11M6 4V2.5h4V4M4 4l.75 9.5h6.5L12 4M6.5 6.5v5M9.5 6.5v5"/></svg>`;
        delGroupBtn.addEventListener('click', (e) => { e.stopPropagation(); handleDeleteGroup(cat); });

        header.appendChild(title);
        header.appendChild(delGroupBtn);

        const table = document.createElement('div');
        table.className = 'game-table';

        for (const game of cat.games || []) {
            const row = document.createElement('div');
            row.className = 'game-row';
            row.dataset.name = game.name.toLowerCase();
            row.dataset.key = metaKey(game);
            row.title = game.exe || game.name;

            const iconCell = document.createElement('div');
            iconCell.className = 'cell-icon';
            const ph = document.createElement('span');
            ph.className = 'initial';
            ph.textContent = game.name.charAt(0).toUpperCase();
            iconCell.appendChild(ph);
            if (game.icon) {
                iconSrc(game.icon).then((url) => {
                    if (url) {
                        const img = document.createElement('img');
                        img.src = url;
                        img.loading = 'lazy';
                        iconCell.replaceChild(img, ph);
                    }
                });
            }

            const nameCell = document.createElement('div');
            nameCell.className = 'cell-name';
            nameCell.textContent = game.name;

            const pathCell = document.createElement('div');
            pathCell.className = 'cell-path';
            pathCell.textContent = exeRelPath(game.exe);

            // Meta columns: favorite star + 1-10 rating
            const favBtn = document.createElement('button');
            favBtn.className = 'row-btn fav-btn';
            const key = metaKey(game);
            favBtn.title = 'Favorite';
            favBtn.innerHTML = `<svg viewBox="0 0 16 16" fill="currentColor"><path d="M8 1.5l2 4.1 4.5.65-3.25 3.17.77 4.48L8 11.78l-4.02 2.12.77-4.48L1.5 6.25 6 5.6z"/></svg>`;
            favBtn.classList.toggle('active', !!(gameMeta[key] && gameMeta[key].favorite));
            favBtn.addEventListener('click', (e) => { e.stopPropagation(); toggleFavorite(key, favBtn); });

            const actionsCell = document.createElement('div');
            actionsCell.className = 'cell-actions';

            const playBtn = document.createElement('button');
            playBtn.className = 'row-btn play-btn';
			playBtn.title = "Launch game";
            playBtn.innerHTML = `<svg viewBox="0 0 16 16" fill="currentColor"><path d="M4.5 2.2v11.6a.6.6 0 0 0 .92.5l9.1-5.8a.6.6 0 0 0 0-1L5.42 1.7a.6.6 0 0 0-.92.5z"/></svg>`;
            playBtn.addEventListener('click', (e) => { e.stopPropagation(); launchGame(game); });

            const folderBtn = document.createElement('button');
            folderBtn.className = 'row-btn folder-btn';
            folderBtn.title = "Open folder";
            folderBtn.innerHTML = `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M1.75 3.5h4.2l1.3 1.75h7v8.75a.75.75 0 0 1-.75.75H2.5a.75.75 0 0 1-.75-.75z"/><path d="M1.75 7h12.5l1.75 6.75a.5.5 0 0 1-.48.75H2.5a.75.75 0 0 1-.73-.9z"/></svg>`;
            folderBtn.addEventListener('click', (e) => { e.stopPropagation(); openGameFolder(game); });

            const moveBtn = document.createElement('button');
            moveBtn.className = 'row-btn move-btn';
            moveBtn.title = 'Move to group';
            moveBtn.innerHTML = `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M1.75 4.25h4l1.5 2h6.25a.75.75 0 0 1 .75.75v6.25a.75.75 0 0 1-.75.75H2.5a.75.75 0 0 1-.75-.75z"/><path d="M6.75 10h4.5M9.5 8l2 2-2 2"/></svg>`;
            moveBtn.addEventListener('click', (e) => { e.stopPropagation(); handleMoveGame(game); });

            const delBtn = document.createElement('button');
            delBtn.className = 'row-btn delete-btn';
            delBtn.title = "Delete folder";
            delBtn.innerHTML = `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.5 4h11M6 4V2.5h4V4M4 4l.75 9.5h6.5L12 4M6.5 6.5v5M9.5 6.5v5"/></svg>`;
            delBtn.addEventListener('click', (e) => { e.stopPropagation(); deleteGame(game, row, section); });

            actionsCell.appendChild(playBtn);
            actionsCell.appendChild(folderBtn);
            actionsCell.appendChild(moveBtn);
            actionsCell.appendChild(delBtn);

            row.appendChild(iconCell);
            row.appendChild(nameCell);
            row.appendChild(pathCell);
            buildRating(game, row);
            row.appendChild(favBtn);
            row.appendChild(actionsCell);
            table.appendChild(row);
        }

        section.appendChild(header);
        section.appendChild(table);
        listEl.appendChild(section);
    }
    applyFilter(filterEl.value);
}

function iconRel(icon) {
    if (!icon) return '';
    return icon.replace(/^\/?data\//, '');
}

const iconCache = new Map();

async function iconSrc(icon) {
    const rel = iconRel(icon);
    if (!rel) return '';
    if (iconCache.has(rel)) return iconCache.get(rel);
    try {
        const url = await invoke('get_icon', { rel });
        iconCache.set(rel, url);
        return url;
    } catch (e) {
        return '';
    }
}

function exeRelPath(exe) {
    if (!exe) return '';
    const norm = String(exe).replace(/[\\/]+/g, '\\');
    const m = norm.match(/^[A-Za-z]:\\(.*)$/);
    const rel = m ? m[1] : norm.replace(/^\\+/, '');
    const parts = rel.split('\\');
    const rest = parts.slice(2);
    return rest.length ? rest.join('\\') : parts[parts.length - 1];
}

async function launchGame(game) {
    const confirmed = await openConfirmModal(
        game,
        `Are you sure you want to launch<br><strong>${escapeHtml(game.name)}</strong>?`,
        'Launch');
    if (!confirmed) return;
    try {
        await invoke('launch_game', { path: game.exe });
    } catch (err) {
        console.error(err);
    }
}

async function openGameFolder(game) {
    try {
        await invoke('open_in_explorer', { exePath: game.exe });
    } catch (err) {
        console.error(err);
    }
}

async function deleteGame(game, row, section) {
    const confirmed = await openConfirmModal(
        game,
        `Delete <strong>${escapeHtml(game.name)}</strong>?`,
        'Delete');
    if (!confirmed) return;
    try {
        await invoke('delete_game', { exePath: game.exe, gameName: game.name });
        const cat = categoriesData.find(c => (c.games || []).includes(game));
        if (cat && cat.games) {
            cat.games = cat.games.filter(g => g !== game);
            const countEl = section.querySelector('.category-title .count');
            if (countEl) countEl.textContent = cat.games.length;
            if (cat.games.length === 0) section.classList.add('hidden');
        }
        row.remove();
        updateStatus();
    } catch (err) {
        console.error(err);
    }
}

function applyFilter(query) {
    const q = query.trim().toLowerCase();
    for (const section of listEl.querySelectorAll('.category-section')) {
        let visible = 0;
        for (const card of section.querySelectorAll('.game-row')) {
            const textMatch = !q || card.dataset.name.includes(q);
            const favMatch = !favOnly || !!(gameMeta[card.dataset.key] && gameMeta[card.dataset.key].favorite);
            const match = textMatch && favMatch;
            card.classList.toggle('hidden', !match);
            if (match) visible++;
        }
        section.classList.toggle('hidden', visible === 0);
        if (q || favOnly) section.classList.remove('collapsed');
    }
}

function escapeHtml(s) {
    return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

// --- Errors: flashed in the status footer ---
function flashError(err) {
    console.error(err);
    if (!statusEl) return;
    statusEl.textContent = '⚠ ' + err;
    clearTimeout(flashError._t);
    flashError._t = setTimeout(() => updateStatus(), 4000);
}

// --- Reusable group prompt ---
// Chips = existing groups (click => fills the input); the input always
// accepts a new name too. Resolves: string (name) or null (cancel).
const groupOverlayEl = document.getElementById('group-overlay');
const groupTitleEl = document.getElementById('group-modal-title');
const groupChipsEl = document.getElementById('group-modal-chips');
const groupInputEl = document.getElementById('group-modal-input');
const groupConfirmEl = document.getElementById('group-modal-confirm');
const groupCancelEl = document.getElementById('group-modal-cancel');

function openGroupPrompt(opts) {
    return new Promise((resolve) => {
        groupTitleEl.textContent = opts.title || '';
        groupChipsEl.innerHTML = '';
        const clearSelection = () =>
            groupChipsEl.querySelectorAll('.chip.selected').forEach((c) => c.classList.remove('selected'));
        for (const g of opts.chips || []) {
            const b = document.createElement('button');
            b.type = 'button';
            b.className = 'chip';
            b.textContent = g;
            b.title = g;
            b.addEventListener('click', () => {
                groupInputEl.value = g;
                clearSelection();
                b.classList.add('selected');
                groupInputEl.focus();
            });
            groupChipsEl.appendChild(b);
        }
        // typing by hand clears the highlighted chip
        groupInputEl.oninput = clearSelection;
        groupInputEl.value = opts.initialValue || '';
        groupInputEl.placeholder = opts.placeholder || 'New group name...';
        groupConfirmEl.textContent = opts.confirmLabel || 'OK';
        groupOverlayEl.classList.remove('hidden');
        setTimeout(() => groupInputEl.focus(), 0);

        const finish = (val) => {
            groupOverlayEl.classList.add('hidden');
            groupConfirmEl.onclick = null;
            groupCancelEl.onclick = null;
            groupOverlayEl.onclick = null;
            groupInputEl.onkeydown = null;
            groupInputEl.oninput = null;
            resolve(val);
        };
        groupConfirmEl.onclick = () => finish(groupInputEl.value.trim() || null);
        groupCancelEl.onclick = () => finish(null);
        groupOverlayEl.onclick = (e) => { if (e.target === groupOverlayEl) finish(null); };
        groupInputEl.onkeydown = (e) => {
            e.stopPropagation();
            if (e.key === 'Enter') finish(groupInputEl.value.trim() || null);
            else if (e.key === 'Escape') finish(null);
        };
    });
}

// --- Group operations ---
async function handleCreateGroup() {
    const name = await openGroupPrompt({ title: 'New group', confirmLabel: 'Create' });
    if (!name) return;
    try {
        await invoke('create_group', { name });
        await boot();
    } catch (err) { flashError(err); }
}

async function handleDeleteGroup(cat) {
    const n = (cat.games || []).length;
    const confirmed = await openConfirmModal(
        { name: cat.name },
        `Delete group <strong>${escapeHtml(cat.name)}</strong> and its ${n} game(s)?<br><small>This cannot be undone.</small>`,
        'Delete');
    if (!confirmed) return;
    try {
        await invoke('delete_group', { name: cat.name });
        await boot();
    } catch (err) { flashError(err); }
}

async function handleRenameGroup(cat) {
    const newName = await openGroupPrompt({
        title: `Rename group "${cat.name}"`,
        initialValue: cat.name,
        confirmLabel: 'Rename',
        placeholder: 'New group name...',
    });
    if (!newName || newName === cat.name) return;
    try {
        await invoke('rename_group', { oldName: cat.name, newName });
        await boot();
    } catch (err) { flashError(err); }
}

// Current group of a game, derived from the exe path: <volume>\GROUP\Folder\...
function currentGroupOf(game) {
    const parts = String(game.exe || '').replace(/\//g, '\\').split('\\').filter((p) => p.length > 0);
    return parts.length >= 2 ? parts[1] : '';
}

async function handleMoveGame(game) {
    const groups = categoriesData.map(c => c.name);
    const target = await openGroupPrompt({
        title: `Move "${game.name}" — pick or type a group`,
        chips: groups,
        confirmLabel: 'Move',
        placeholder: 'Or type a new group name...',
    });
    if (!target) return;

    const cur = currentGroupOf(game);
    if (target.toLowerCase() === cur.toLowerCase()) return; // already in that group: nothing to do

    // Confirmation step: does the group exist already, or must it be created?
    const isNew = !groups.some((g) => g.toLowerCase() === target.toLowerCase());
    const msg = isNew
        ? `Create new group <strong>${escapeHtml(target)}</strong> and move<br><strong>${escapeHtml(game.name)}</strong> into it?`
        : `Move <strong>${escapeHtml(game.name)}</strong> to group<br><strong>${escapeHtml(target)}</strong>?`;
    const confirmed = await openConfirmModal(game, msg, isNew ? 'Create & move' : 'Move');
    if (!confirmed) return;

    try {
        await invoke('move_game_to_group', { exePath: game.exe, gameName: game.name, newGroup: target });
        await boot();
    } catch (err) { flashError(err); }
}

// --- Modal ---
const modalOverlay = document.getElementById('modal-overlay');
const modalIcon = document.getElementById('modal-icon');
const modalText = document.getElementById('modal-text');
const modalCancel = document.getElementById('modal-cancel');
const modalConfirm = document.getElementById('modal-confirm');

// `game` provides the modal icon: `iconUrl` (a direct image URL, e.g. the
// app icon) or `icon` (a library icon, loaded via get_icon); otherwise the
// initial of `name` is shown.
async function openConfirmModal(game, textHtml, confirmLabel) {
    modalIcon.innerHTML = '';
    const initial = document.createElement('span');
    initial.className = 'initial';
    initial.textContent = game.name.charAt(0).toUpperCase();
    modalIcon.appendChild(initial);
    if (game.iconUrl) {
        const img = document.createElement('img');
        img.src = game.iconUrl;
        img.alt = '';
        modalIcon.replaceChild(img, initial);
    } else if (game.icon) {
        const url = await iconSrc(game.icon);
        if (url) {
            const img = document.createElement('img');
            img.src = url;
            img.alt = '';
            modalIcon.replaceChild(img, initial);
        }
    }
    modalText.innerHTML = textHtml;
    modalConfirm.textContent = confirmLabel;
    modalOverlay.classList.remove('hidden');

    return new Promise((resolve) => {
        const onConfirm = () => { modalOverlay.classList.add('hidden'); resolve(true); };
        const onCancel = () => { modalOverlay.classList.add('hidden'); resolve(false); };
        const onBackdrop = (e) => { if (e.target === modalOverlay) { modalOverlay.classList.add('hidden'); resolve(false); } };
        
        modalConfirm.onclick = onConfirm;
        modalCancel.onclick = onCancel;
        modalOverlay.onclick = onBackdrop;
    });
}

// --- Data generator (former generate_data.js, now inside the app) ---
// The Rust command `generate_data` runs the whole procedure (bootstrap of
// the library structure, scan, icon extraction, games_list.json) and emits
// every log line as a "generator-log" event, shown here on screen.
const genOverlay = document.getElementById('gen-overlay');
const genTitle = document.getElementById('gen-title');
const genSpinner = document.getElementById('gen-spinner');
const genLog = document.getElementById('gen-log');
const genResult = document.getElementById('gen-result');
const genClose = document.getElementById('gen-close');
let generating = false;

function appendGenLog(text) {
    // Lines may carry leading "\n" (blank separator lines, as in the console).
    const stick = genLog.scrollTop + genLog.clientHeight >= genLog.scrollHeight - 4;
    genLog.textContent += String(text) + '\n';
    if (stick) genLog.scrollTop = genLog.scrollHeight;
}

if (window.__TAURI__ && window.__TAURI__.event) {
    window.__TAURI__.event.listen('generator-log', (e) => appendGenLog(e.payload));
}

async function runGenerator() {
    if (!invoke || generating) return;
    generating = true;
    closeAppMenu();
    genLog.textContent = '';
    genResult.textContent = '';
    genResult.className = '';
    genTitle.textContent = 'Generating games list...';
    genSpinner.classList.remove('hidden');
    genClose.disabled = true;
    genOverlay.classList.remove('hidden');
    let ok = false;
    try {
        const summary = await invoke('generate_data');
        ok = true;
        genTitle.textContent = 'Games list generated';
        genResult.textContent =
            `${summary.total_games} game${summary.total_games === 1 ? '' : 's'} in ${summary.categories} ` +
            `categor${summary.categories === 1 ? 'y' : 'ies'}` +
            (summary.no_exe ? ` • ${summary.no_exe} without exe` : '');
        genResult.className = 'ok';
    } catch (err) {
        genTitle.textContent = 'Generation failed';
        genResult.textContent = String(err);
        genResult.className = 'error';
    } finally {
        generating = false;
        genSpinner.classList.add('hidden');
        genClose.disabled = false;
        genClose.focus();
    }
    if (ok) {
        // Re-sync the UI with the new data on disk.
        iconCache.clear();
        if (filterEl) filterEl.value = '';
        favOnly = false;
        const favBtn = document.getElementById('fav-filter');
        if (favBtn) favBtn.classList.remove('active');
    }
    await boot();
}

genClose.addEventListener('click', () => {
    if (!generating) genOverlay.classList.add('hidden');
});

// Shown in place of the list when games_list.json does not exist yet.
function renderEmptyState(lib) {
    if (!listEl) return;
    listEl.innerHTML = '';
    const box = document.createElement('div');
    box.className = 'empty-state';
    box.innerHTML =
        `<img src="icon.svg" alt="">` +
        `<p class="empty-title">No games list found</p>` +
        `<p class="empty-text">PirLauncher could not find <code>${escapeHtml(lib.games_list)}</code>.<br>` +
        `Create it now: the volume <strong>${escapeHtml(lib.volume)}</strong> will be scanned for games ` +
        `(the library structure is created first, if missing).</p>`;
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'empty-create';
    btn.textContent = 'Create games list';
    btn.addEventListener('click', runGenerator);
    box.appendChild(btn);
    listEl.appendChild(box);
}

async function handleRegenerateData() {
    closeAppMenu();
    if (generating) return;
    const confirmed = await openConfirmModal(
        { name: 'PirLauncher', iconUrl: 'icon.svg' },
        `Are you sure you want to <strong>regenerate the data</strong>?<br>` +
        `<small>The whole volume is rescanned and the games list is rewritten. ` +
        `Favorites, ratings and overrides are kept.</small>`,
        'Regenerate');
    if (!confirmed) return;
    await runGenerator();
}

// --- Hamburger menu ---
const menuBtn = document.getElementById('menu-btn');
const appMenu = document.getElementById('app-menu');

function closeAppMenu() {
    appMenu.classList.add('hidden');
    menuBtn.classList.remove('active');
    menuBtn.setAttribute('aria-expanded', 'false');
}

menuBtn.addEventListener('click', (e) => {
    e.stopPropagation();
    const open = appMenu.classList.contains('hidden');
    closeRatingMenu();
    appMenu.classList.toggle('hidden', !open);
    menuBtn.classList.toggle('active', open);
    menuBtn.setAttribute('aria-expanded', String(open));
});
document.addEventListener('click', (e) => {
    if (!e.target.closest('#menu-wrap')) closeAppMenu();
});
document.getElementById('menu-regenerate').addEventListener('click', handleRegenerateData);
document.getElementById('menu-about').addEventListener('click', () => { closeAppMenu(); openAbout(); });

// --- About modal ---
const aboutOverlay = document.getElementById('about-overlay');
const aboutVersion = document.getElementById('about-version');
const aboutRepo = document.getElementById('about-repo');

function openAbout() {
    aboutVersion.textContent = appVersion ? `Version ${appVersion}` : '';
    aboutOverlay.classList.remove('hidden');
}
function closeAbout() {
    aboutOverlay.classList.add('hidden');
}
document.getElementById('about-close').addEventListener('click', closeAbout);
aboutOverlay.addEventListener('click', (e) => { if (e.target === aboutOverlay) closeAbout(); });
aboutRepo.addEventListener('click', (e) => {
    // Open the repository in the system browser, not inside the app window.
    e.preventDefault();
    const url = aboutRepo.href;
    if (window.__TAURI__ && window.__TAURI__.shell) {
        window.__TAURI__.shell.open(url).catch((err) => flashError(err));
    }
});

document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') return;
    closeAppMenu();
    if (!aboutOverlay.classList.contains('hidden')) closeAbout();
    if (!generating && !genOverlay.classList.contains('hidden')) genOverlay.classList.add('hidden');
});

// --- Init ---
document.addEventListener('DOMContentLoaded', () => {
    setupWindowControls();
    boot();
});

// Real-time filter: applied on every keystroke
filterEl.addEventListener('input', () => applyFilter(filterEl.value));
filterEl.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') {
        filterEl.value = '';
        applyFilter('');
        e.stopPropagation();
    }
});

document.getElementById('collapse-all').addEventListener('click', () => {
    for (const s of listEl.querySelectorAll('.category-section:not(.hidden)')) {
        s.classList.add('collapsed');
    }
});
document.getElementById('expand-all').addEventListener('click', () => {
    for (const s of listEl.querySelectorAll('.category-section:not(.hidden)')) {
        s.classList.remove('collapsed');
    }
});
document.getElementById('create-group').addEventListener('click', handleCreateGroup);

document.getElementById('reload-list').addEventListener('click', async () => {
    iconCache.clear();
    if (filterEl) filterEl.value = '';   // reload also clears the active filter
    favOnly = false;
    const favBtn = document.getElementById('fav-filter');
    if (favBtn) favBtn.classList.remove('active');
    await boot();
});

// "Favorites only" filter: toolbar toggle
const favFilterBtn = document.getElementById('fav-filter');
if (favFilterBtn) {
    favFilterBtn.addEventListener('click', () => {
        favOnly = !favOnly;
        favFilterBtn.classList.toggle('active', favOnly);
        applyFilter(filterEl.value);
    });
}
