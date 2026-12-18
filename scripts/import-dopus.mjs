#!/usr/bin/env node
/**
 * One-time migration from Directory Opus into Glint's state.json:
 * - Per-folder view modes (thumbnails/tiles -> grid, details -> list) and sort orders from Formats/folders.off
 *   (only folders that still exist on disk).
 * - Global file hide patterns from ConfigFiles/prefs.oxc (e.g. *.import, desktop.ini, thumbs.db).
 * - Existing non-drive/non-home favorite folders from ConfigFiles/favorites.ofv into Glint's pinned sidebar list.
 *
 * Refuses to run while Glint.exe is running so the live app doesn't overwrite the merged state.
 * Always backs up state.json to .tmp/ before modifying it.
 */
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const args = new Set(process.argv.slice(2));
const dryRun = args.has('--dry-run');
const enableHorizontalTabs = args.has('--horizontal-tabs');
const skipFavorites = args.has('--no-favorites');

const appData = process.env.APPDATA;
if (!appData) {
  console.error('APPDATA is not set.');
  process.exit(1);
}

const dopusDir = path.join(appData, 'GPSoftware', 'Directory Opus');
const glintDir = path.join(appData, 'com.shado.shadui-ripgrep');
const statePath = path.join(glintDir, 'state.json');

if (!fs.existsSync(dopusDir)) {
  console.error(`Directory Opus config not found at ${dopusDir}`);
  process.exit(1);
}
if (!fs.existsSync(statePath)) {
  console.error(`Glint state.json not found at ${statePath}`);
  process.exit(1);
}

// Guard against running while Glint is open (unless --dry-run).
if (!dryRun) {
  const out = execFileSync(
    'powershell.exe',
    ['-NoProfile', '-Command', '(Get-Process -Name Glint -ErrorAction SilentlyContinue).Count'],
    { encoding: 'utf8' },
  ).trim();
  if (Number(out) > 0) {
    console.error('Glint.exe is currently running. Close Glint gracefully first so it flushes state.json.');
    process.exit(1);
  }
}

function unescapeXml(text) {
  return text
    .replaceAll('&amp;', '&')
    .replaceAll('&lt;', '<')
    .replaceAll('&gt;', '>')
    .replaceAll('&quot;', '"')
    .replaceAll('&apos;', "'");
}

function parseFolderViews(xml) {
  const results = [];
  const pathBlocks = xml.matchAll(/<path\b[^>]*>([\s\S]*?)<\/path>/g);
  for (const match of pathBlocks) {
    const block = match[1];
    const pMatch = block.match(/<pathstring>([\s\S]*?)<\/pathstring>/);
    const fmtMatch = block.match(/<format\b([^>]*)>([\s\S]*?)<\/format>/);
    if (!pMatch || !fmtMatch) continue;
    const folderPath = unescapeXml(pMatch[1].trim());
    if (!folderPath || !fs.existsSync(folderPath)) continue;

    const fmtAttrs = fmtMatch[1];
    const fmtBody = fmtMatch[2];
    const vmMatch = fmtAttrs.match(/\bview_mode="([^"]+)"/);
    const viewMode = vmMatch ? vmMatch[1].toLowerCase() : null;
    let view = null;
    if (viewMode === 'thumbnails' || viewMode === 'tiles' || viewMode === 'largeicons') {
      view = 'grid';
    } else if (viewMode === 'details' || viewMode === 'list' || viewMode === 'power') {
      view = 'list';
    }

    const fmtReverse = /\bsort_reverse="yes"/i.test(fmtAttrs);
    let sort = null;
    const fieldMatches = fmtBody.matchAll(/<field\b([^>]*)\/?>/g);
    for (const fm of fieldMatches) {
      const attrs = fm[1];
      if (!/\bsort="1"/.test(attrs)) continue;
      const idMatch = attrs.match(/\bid="([^"]+)"/);
      if (!idMatch) continue;
      const id = idMatch[1].toLowerCase();
      const fieldRev = /\breverse="yes"/i.test(attrs) || fmtReverse;
      if (id === 'modified') {
        sort = { key: 'modified', desc: !fieldRev };
      } else if (id === 'name') {
        sort = { key: 'name', desc: fieldRev };
      } else if (id === 'sizeauto' || id === 'size' || id === 'sizekb') {
        sort = { key: 'size', desc: !fieldRev };
      } else if (id === 'type') {
        sort = { key: 'type', desc: fieldRev };
      }
      break;
    }

    if (view || sort) {
      results.push({ path: folderPath, view, sort });
    }
  }
  return results;
}

function parseHidePatterns(prefsXml) {
  const m = prefsXml.match(/<filters\b[^>]*>[\s\S]*?<hide>[\s\S]*?<file>([\s\S]*?)<\/file>/);
  if (!m) return [];
  let raw = unescapeXml(m[1].trim());
  if (raw.startsWith('(') && raw.endsWith(')')) {
    raw = raw.slice(1, -1);
  }
  return raw
    .split('|')
    .map((s) => s.trim())
    .filter(Boolean);
}

function parseFavorites(favXml) {
  const userProfile = (process.env.USERPROFILE || '').toLowerCase();
  const skipExact = new Set([
    userProfile,
    path.join(userProfile, 'desktop'),
    path.join(userProfile, 'downloads'),
    path.join(userProfile, 'documents'),
    path.join(userProfile, 'pictures'),
    path.join(userProfile, 'music'),
    path.join(userProfile, 'videos'),
    path.join(userProfile, 'onedrive'),
  ]);
  const results = [];
  const seen = new Set();
  for (const m of favXml.matchAll(/<pathstring>([\s\S]*?)<\/pathstring>/g)) {
    const p = unescapeXml(m[1].trim());
    if (!p) continue;
    // Skip drive roots (already in Drives section) and standard Quick Access places.
    if (/^[a-zA-Z]:\\?$/.test(p)) continue;
    const key = p.toLowerCase().replace(/\\+$/, '');
    if (skipExact.has(key) || seen.has(key)) continue;
    if (!fs.existsSync(p)) continue;
    seen.add(key);
    results.push(p);
  }
  return results;
}

const rawState = fs.readFileSync(statePath, 'utf8').replace(/^\uFEFF/, '');
const persisted = JSON.parse(rawState);
const state = persisted.state;
if (!state || typeof state !== 'object') {
  console.error('Unexpected state.json structure.');
  process.exit(1);
}

const now = Date.now();
let addedViews = 0;
let updatedViews = 0;
let addedPatterns = 0;
let addedPins = 0;

// 1. Per-folder views from Formats/folders.off
const foldersFile = path.join(dopusDir, 'Formats', 'folders.off');
if (fs.existsSync(foldersFile)) {
  const views = parseFolderViews(fs.readFileSync(foldersFile, 'utf8'));
  if (!state.folderViews || typeof state.folderViews !== 'object') {
    state.folderViews = {};
  }
  for (const item of views) {
    // Glint keys folderViews by lower_key() (lowercase path, drive root keeps trailing '\', others trimmed).
    let key = item.path.toLowerCase();
    if (key.length > 3) {
      key = key.replace(/\\+$/, '');
    }
    const existing = state.folderViews[key];
    const next = existing ? { ...existing } : {};
    if (item.view && !next.view) next.view = item.view;
    if (item.sort && !next.sort) next.sort = item.sort;
    next.at = next.at || now;
    if (!existing) {
      addedViews++;
    } else if (next.view !== existing.view || JSON.stringify(next.sort) !== JSON.stringify(existing.sort)) {
      updatedViews++;
    }
    state.folderViews[key] = next;
  }
}

// 2. Global hide patterns from ConfigFiles/prefs.oxc
const prefsFile = path.join(dopusDir, 'ConfigFiles', 'prefs.oxc');
if (fs.existsSync(prefsFile)) {
  const patterns = parseHidePatterns(fs.readFileSync(prefsFile, 'utf8'));
  if (!Array.isArray(state.settings.hidePatterns)) {
    state.settings.hidePatterns = [];
  }
  const have = new Set(state.settings.hidePatterns.map((p) => p.toLowerCase()));
  for (const pat of patterns) {
    if (!have.has(pat.toLowerCase())) {
      state.settings.hidePatterns.push(pat);
      have.add(pat.toLowerCase());
      addedPatterns++;
    }
  }
}

// 3. Existing favorite folders from ConfigFiles/favorites.ofv
const favFile = path.join(dopusDir, 'ConfigFiles', 'favorites.ofv');
if (!skipFavorites && fs.existsSync(favFile)) {
  const favs = parseFavorites(fs.readFileSync(favFile, 'utf8'));
  if (!Array.isArray(state.pinned)) {
    state.pinned = [];
  }
  const have = new Set(state.pinned.map((p) => String(p).toLowerCase().replace(/\\+$/, '')));
  for (const fav of favs) {
    const key = fav.toLowerCase().replace(/\\+$/, '');
    if (!have.has(key)) {
      state.pinned.push(fav);
      have.add(key);
      addedPins++;
    }
  }
}

if (enableHorizontalTabs) {
  state.settings.horizontalTabs = true;
}

console.log(
  `Migration summary${dryRun ? ' (dry run)' : ''}: +${addedViews} folder views (${updatedViews} updated), +${addedPatterns} hide patterns, +${addedPins} pinned folders${enableHorizontalTabs ? ', horizontalTabs=true' : ''}.`,
);

if (!dryRun) {
  const backupDir = path.resolve('.tmp');
  fs.mkdirSync(backupDir, { recursive: true });
  const stamp = new Date().toISOString().replace(/[:.]/g, '-');
  const backupPath = path.join(backupDir, `state-backup-${stamp}.json`);
  fs.writeFileSync(backupPath, rawState, 'utf8');
  console.log(`Backed up state.json to ${backupPath}`);

  const tmpOut = path.join(glintDir, `state.json.migrate-${process.pid}`);
  fs.writeFileSync(tmpOut, JSON.stringify(persisted, null, 2), 'utf8');
  fs.renameSync(tmpOut, statePath);
  console.log('Updated state.json successfully.');
}
