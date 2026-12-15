'use strict';

const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const { version: APP_VERSION } = require('../package.json');
const { AppStore } = require('./store');
const { Logger } = require('./logger');
const { AppError, translateSystemError } = require('./errors');
const {
  INTERNAL_MARKER_FILE,
  normalizeWinPath,
  isSameOrSubpath,
  assertSafeGameSavePath,
  inspectPath,
  scanDirectory,
  buildDirectoryFingerprint,
  diffFingerprints,
  checkDirectoryWritableAndUnlocked,
  copyDirectoryVerified,
  removeJunctionOnly,
  createJunction,
  removeRealDirectory,
  writeJsonAtomic,
  readJsonSafe,
  formatBytes,
  slugify
} = require('./fs-utils');
const {
  detectRunningGameProcesses,
  findExecutablesInDir,
  launchExecutable,
  openFileDefault,
  openInExplorer,
  createZipFromDir,
  extractZipSafe
} = require('./windows-dialogs');

const PROFILE_COLORS = [
  '#ff2e93', // Vice Pink
  '#00e5ff', // Vice Cyan
  '#ff9f1c', // Sunset Orange
  '#9b5de5', // Neon Purple
  '#00f5a0', // Miami Mint
  '#ff595e'  // Coral Red
];

const TRUEKEYS_MAIN_DLL = 'amd_fidelityfx_loader_xbox.dll';
const TRUEKEYS_ORIG_DLL = 'amd_fidelityfx_loader_xbox_original.dll';
const TRUEKEYS_STASHED_DLL = 'amd_fidelityfx_loader_xbox_truekeys.dll';
const TRUEKEYS_INI_FILE = 'truekeys.ini';
const TRUEKEYS_EXPORT_MARKER = Buffer.from('truekeys_dll_main', 'ascii');
const DLC_OWNED_VALUE = '9PN4LLBR8RCH,9PLVSSH8849X';
const DLC_REQUIRED_IDS = ['9PN4LLBR8RCH', '9PLVSSH8849X'];
const ACHIEVEMENTS_DLL_NAME = 'Achievements.dll';
const ACHIEVEMENTS_DISABLED_DLL_NAME = 'Achievements.dll.disabled';
const ACHIEVEMENTS_CONFIG_FILE = 'config.ini';
const ACHIEVEMENTS_LOG_FILE = 'achievements.log';
const ACHIEVEMENTS_PROGRESS_FILE = 'progress.txt';
const ACHIEVEMENTS_PINNED_FILE = 'pinned-achievements.txt';
const ACHIEVEMENTS_TOTAL = 54;
const MERITLINE_MARKER = Buffer.from('meritline.invalid', 'ascii');

function isTrueKeysDll(filePath) {
  try {
    const buf = fs.readFileSync(filePath);
    return buf.includes(TRUEKEYS_EXPORT_MARKER);
  } catch {
    return false;
  }
}

function resolveGameDirForLauncher(launcherDir) {
  const trimmed = String(launcherDir || '').trim();
  if (!trimmed || !fs.existsSync(trimmed)) return null;
  try {
    if (!fs.statSync(trimmed).isDirectory()) return null;
  } catch {
    return null;
  }

  // 1) GimzzyLarp: game-dir.txt
  const gameDirTxt = path.join(trimmed, 'game-dir.txt');
  if (fs.existsSync(gameDirTxt)) {
    try {
      const content = fs.readFileSync(gameDirTxt, 'utf8').replace(/^\uFEFF/, '');
      const firstLine = content
        .split(/\r?\n/)
        .map((l) => l.trim().replace(/^"|"$/g, ''))
        .find((l) => l.length > 0);
      if (firstLine && fs.existsSync(firstLine) && fs.statSync(firstLine).isDirectory()) {
        return firstLine;
      }
    } catch { /* ignore */ }
  }

  // 2) CNF larp: options.ini (game_dir = ...)
  const optionsIni = path.join(trimmed, 'options.ini');
  if (fs.existsSync(optionsIni)) {
    try {
      const content = fs.readFileSync(optionsIni, 'utf8').replace(/^\uFEFF/, '');
      for (const rawLine of content.split(/\r?\n/)) {
        const clean = rawLine.split(/[;#]/)[0].trim();
        const eqIdx = clean.indexOf('=');
        if (eqIdx > 0) {
          const k = clean.slice(0, eqIdx).trim().toLowerCase();
          const v = clean.slice(eqIdx + 1).trim().replace(/^"|"$/g, '');
          if (k === 'game_dir' && v && fs.existsSync(v) && fs.statSync(v).isDirectory()) {
            return v;
          }
        }
      }
    } catch { /* ignore */ }
  }

  // 3) Launcher dir itself is the game dir
  if (
    fs.existsSync(path.join(trimmed, 'game_scarlett_master.exe')) ||
    fs.existsSync(path.join(trimmed, TRUEKEYS_MAIN_DLL))
  ) {
    return trimmed;
  }

  // 4) Sibling folder containing game_scarlett_master.exe
  const parent = path.dirname(trimmed);
  if (parent && parent !== trimmed && fs.existsSync(parent)) {
    try {
      for (const entry of fs.readdirSync(parent, { withFileTypes: true })) {
        if (!entry.isDirectory()) continue;
        const candidate = path.join(parent, entry.name);
        if (fs.existsSync(path.join(candidate, 'game_scarlett_master.exe'))) {
          return candidate;
        }
      }
    } catch { /* ignore */ }
  }

  return null;
}

function inspectTrueKeysInGameDir(gameDir, disableOnPlay = false) {
  if (!gameDir) {
    return {
      gameDir: null,
      installed: false,
      state: 'not_installed',
      disableOnPlay: Boolean(disableOnPlay),
      iniPath: null,
      iniExists: false
    };
  }

  const mainDll = path.join(gameDir, TRUEKEYS_MAIN_DLL);
  const origDll = path.join(gameDir, TRUEKEYS_ORIG_DLL);
  const stashedDll = path.join(gameDir, TRUEKEYS_STASHED_DLL);
  const iniPath = path.join(gameDir, TRUEKEYS_INI_FILE);
  const iniExists = fs.existsSync(iniPath);

  const mainExists = fs.existsSync(mainDll);
  const origExists = fs.existsSync(origDll);
  const stashedExists = fs.existsSync(stashedDll);

  const mainIsTk = mainExists && isTrueKeysDll(mainDll);
  const origIsTk = origExists && isTrueKeysDll(origDll);
  const stashedIsTk = stashedExists && isTrueKeysDll(stashedDll);

  let state = 'unknown';
  let installed = mainIsTk || stashedIsTk;

  if (mainIsTk && origExists && !origIsTk) {
    state = 'enabled';
    installed = true;
  } else if (mainExists && !mainIsTk && stashedIsTk) {
    state = 'disabled';
    installed = true;
  } else if (!mainIsTk && !origExists && !stashedExists) {
    state = 'not_installed';
    installed = false;
  }

  return {
    gameDir,
    installed,
    state,
    disableOnPlay: Boolean(disableOnPlay),
    iniPath,
    iniExists
  };
}

function resolveGameAchievementsDir(gameSaveDir) {
  const trimmed = String(gameSaveDir || '').trim();
  if (!trimmed) return null;
  const titleDir = path.dirname(trimmed);
  const dataDir = path.dirname(titleDir);
  if (!dataDir || dataDir === titleDir) return null;
  return path.join(dataDir, 'achievements');
}

function resolveMeritlineAchievementsDir() {
  const override = String(process.env.GTAVI_SWITCHER_MERITLINE_ACH_DIR || '').trim();
  if (override) return path.resolve(override);
  const envDir = String(process.env.VICTORY_ACH_DIR || '').trim();
  if (envDir) return path.resolve(envDir);
  const localAppData = String(process.env.LOCALAPPDATA || '').trim();
  if (!localAppData) return null;
  return path.join(localAppData, 'victory', 'Achievements');
}

function detectAchievementsProvider(dllPath) {
  if (!dllPath || !fs.existsSync(dllPath)) return 'unknown';
  try {
    const buf = fs.readFileSync(dllPath);
    if (buf.includes(MERITLINE_MARKER)) return 'meritline';
    return 'sumonoir';
  } catch {
    return 'unknown';
  }
}

function resolveAchievementsModsDir(launcherDir) {
  const trimmed = String(launcherDir || '').trim();
  if (!trimmed || !fs.existsSync(trimmed) || !fs.statSync(trimmed).isDirectory()) return null;
  const rootMods = path.join(trimmed, 'mods');
  const binMods = path.join(trimmed, 'bin', 'mods');
  for (const cand of [rootMods, binMods]) {
    if (
      fs.existsSync(path.join(cand, ACHIEVEMENTS_DLL_NAME)) ||
      fs.existsSync(path.join(cand, ACHIEVEMENTS_DISABLED_DLL_NAME))
    ) {
      return cand;
    }
  }
  if (fs.existsSync(rootMods) && fs.statSync(rootMods).isDirectory()) return rootMods;
  if (fs.existsSync(binMods) && fs.statSync(binMods).isDirectory()) return binMods;
  return rootMods;
}

function readTextMaybeUtf16(filePath) {
  try {
    const buf = fs.readFileSync(filePath);
    if (buf.length >= 2 && buf[0] === 0xff && buf[1] === 0xfe) {
      return buf.subarray(2).toString('utf16le');
    }
    return buf.toString('utf8');
  } catch {
    return null;
  }
}

function parseAchievementsProgressEntries(dir) {
  const text = readTextMaybeUtf16(path.join(dir, ACHIEVEMENTS_PROGRESS_FILE));
  if (!text) return [];
  const byId = new Map();
  for (const raw of text.replace(/^\uFEFF/, '').split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    const nums = line.split(/\s+/).map((x) => Number.parseInt(x, 10)).filter((n) => Number.isFinite(n));
    if (nums.length < 2) continue;
    const [id, rawPct, rawAt = 0] = nums;
    if (id <= 0 || id > 4096) continue;
    const pct = Math.max(0, Math.min(100, rawPct));
    const unlockedAt = rawAt > 0 ? rawAt : 0;
    const prev = byId.get(id);
    if (!prev) {
      byId.set(id, { id, pct, unlockedAt });
    } else {
      prev.pct = Math.max(prev.pct, pct);
      if (unlockedAt > 0) {
        prev.unlockedAt = prev.unlockedAt > 0 ? Math.min(prev.unlockedAt, unlockedAt) : unlockedAt;
      }
    }
  }
  return Array.from(byId.values()).sort((a, b) => a.id - b.id);
}

function readPinnedAchievements(dir) {
  const text = readTextMaybeUtf16(path.join(dir, ACHIEVEMENTS_PINNED_FILE));
  if (!text) return [];
  const set = new Set();
  for (const raw of text.replace(/^\uFEFF/, '').split(/\r?\n/)) {
    const id = Number.parseInt(raw.trim(), 10);
    if (Number.isFinite(id) && id >= 1 && id <= ACHIEVEMENTS_TOTAL + 1) {
      set.add(id);
    }
  }
  return Array.from(set).sort((a, b) => a - b);
}

function writePinnedAchievements(dir, ids) {
  fs.mkdirSync(dir, { recursive: true });
  const uniqueSorted = Array.from(new Set(ids.filter((id) => Number.isInteger(id) && id >= 1 && id <= ACHIEVEMENTS_TOTAL + 1)))
    .sort((a, b) => a - b);
  const content = uniqueSorted.map((id) => `${id}\n`).join('');
  const target = path.join(dir, ACHIEVEMENTS_PINNED_FILE);
  const tmp = `${target}.tmp`;
  fs.writeFileSync(tmp, content, 'utf8');
  fs.renameSync(tmp, target);
  return uniqueSorted;
}

function countAchievementsProgress(dir) {
  const entries = parseAchievementsProgressEntries(dir);
  let unlocked = 0;
  for (const e of entries) {
    if (e.pct >= 100 || e.unlockedAt > 0) unlocked += 1;
  }
  return { unlocked, total: Math.max(ACHIEVEMENTS_TOTAL, unlocked) };
}

function inspectAchievementsStatus(launcherDir, gameSaveDir, profileAchDir, disableOnPlay = false) {
  const modsDir = resolveAchievementsModsDir(launcherDir);
  const gameAchDir = resolveGameAchievementsDir(gameSaveDir);
  const meritlineAchDir = resolveMeritlineAchievementsDir();
  let installed = false;
  let state = 'not_installed';
  let dllPath = null;
  if (modsDir) {
    const active = path.join(modsDir, ACHIEVEMENTS_DLL_NAME);
    const disabled = path.join(modsDir, ACHIEVEMENTS_DISABLED_DLL_NAME);
    if (fs.existsSync(active) && fs.statSync(active).isFile()) {
      installed = true;
      state = 'enabled';
      dllPath = active;
    } else if (fs.existsSync(disabled) && fs.statSync(disabled).isFile()) {
      installed = true;
      state = 'disabled';
      dllPath = disabled;
    } else {
      dllPath = active;
    }
  }
  const provider = installed ? detectAchievementsProvider(dllPath) : 'unknown';
  const pickFile = (fname, includeMeritline = false) => {
    const cands = [];
    if (profileAchDir) cands.push(path.join(profileAchDir, fname));
    if (includeMeritline && meritlineAchDir) cands.push(path.join(meritlineAchDir, fname));
    if (gameAchDir) cands.push(path.join(gameAchDir, fname));
    const found = cands.find((p) => fs.existsSync(p) && fs.statSync(p).isFile());
    return found || cands[0] || null;
  };
  const configPath = pickFile(ACHIEVEMENTS_CONFIG_FILE, false);
  const logPath = pickFile(ACHIEVEMENTS_LOG_FILE, true);
  const themesDir = profileAchDir
    ? path.join(profileAchDir, 'themes')
    : (meritlineAchDir ? path.join(meritlineAchDir, 'themes') : null);
  return {
    installed,
    state,
    provider,
    disableOnPlay: Boolean(disableOnPlay),
    modsDir,
    dllPath,
    gameAchievementsDir: gameAchDir,
    meritlineAchievementsDir: meritlineAchDir,
    themesDir,
    configPath,
    configExists: Boolean(configPath && fs.existsSync(configPath)),
    logPath,
    logExists: Boolean(logPath && fs.existsSync(logPath))
  };
}

function copyAchievementsForShare(srcDir, dstDir) {
  if (!srcDir || !fs.existsSync(srcDir) || !fs.statSync(srcDir).isDirectory()) return 0;
  let copied = 0;
  fs.mkdirSync(dstDir, { recursive: true });
  for (const entry of fs.readdirSync(srcDir, { withFileTypes: true })) {
    const lower = entry.name.toLowerCase();
    if (lower === ACHIEVEMENTS_LOG_FILE || lower.endsWith('.tmp')) continue;
    const from = path.join(srcDir, entry.name);
    const to = path.join(dstDir, entry.name);
    if (entry.isDirectory()) {
      copied += copyAchievementsForShare(from, to);
    } else if (entry.isFile()) {
      fs.copyFileSync(from, to);
      copied += 1;
    }
  }
  return copied;
}

function resolveSmartSaveRoot(dir) {
  if (fs.existsSync(path.join(dir, '0009000000000001')) && fs.statSync(path.join(dir, '0009000000000001')).isDirectory()) {
    return dir;
  }
  const cands = [
    path.join(dir, 'save'),
    path.join(dir, 'saves'),
    path.join(dir, '7952987A', 'saves'),
    path.join(dir, 'data', '7952987A', 'saves')
  ];
  for (const c of cands) {
    if (fs.existsSync(path.join(c, '0009000000000001')) && fs.statSync(path.join(c, '0009000000000001')).isDirectory()) {
      return c;
    }
  }
  try {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      if (!entry.isDirectory()) continue;
      const s = path.join(dir, entry.name, 'saves');
      if (fs.existsSync(path.join(s, '0009000000000001')) && fs.statSync(path.join(s, '0009000000000001')).isDirectory()) {
        return s;
      }
    }
  } catch { /* ignore */ }
  return dir;
}

function copyMissingRecursive(srcDir, dstDir) {
  if (!fs.existsSync(srcDir) || !fs.statSync(srcDir).isDirectory()) return;
  fs.mkdirSync(dstDir, { recursive: true });
  for (const entry of fs.readdirSync(srcDir, { withFileTypes: true })) {
    const from = path.join(srcDir, entry.name);
    const to = path.join(dstDir, entry.name);
    if (entry.isDirectory()) {
      copyMissingRecursive(from, to);
    } else if (entry.isFile() && !fs.existsSync(to)) {
      fs.copyFileSync(from, to);
    }
  }
}

function inspectDlcStatus(launcherDir) {
  const trimmed = String(launcherDir || '').trim();
  if (!trimmed || !fs.existsSync(trimmed) || !fs.statSync(trimmed).isDirectory()) {
    return {
      available: false,
      enabled: false,
      partial: false,
      hasOptionsLicense: false,
      hasExtraEnvOwned: false,
      optionsPath: null,
      extraEnvPath: null
    };
  }

  const optionsPath = path.join(trimmed, 'options.ini');
  const extraEnvPath = path.join(trimmed, 'bin', 'extra-env.txt');

  let hasOptionsLicense = false;
  if (fs.existsSync(optionsPath)) {
    try {
      const content = fs.readFileSync(optionsPath, 'utf8').replace(/^\uFEFF/, '');
      for (const rawLine of content.split(/\r?\n/)) {
        const clean = rawLine.split(/[;#]/)[0].trim();
        const eqIdx = clean.indexOf('=');
        if (eqIdx > 0) {
          const k = clean.slice(0, eqIdx).trim().toLowerCase();
          const v = clean.slice(eqIdx + 1).trim().toLowerCase();
          if (k === 'licenses') {
            hasOptionsLicense = v === 'all';
          }
        }
      }
    } catch { /* ignore */ }
  }

  let hasExtraEnvOwned = false;
  if (fs.existsSync(extraEnvPath)) {
    try {
      const content = fs.readFileSync(extraEnvPath, 'utf8').replace(/^\uFEFF/, '');
      for (const rawLine of content.split(/\r?\n/)) {
        const trimmedLine = rawLine.trim();
        if (!trimmedLine || trimmedLine.startsWith('#') || trimmedLine.startsWith(';')) continue;
        const eqIdx = trimmedLine.indexOf('=');
        if (eqIdx > 0) {
          const k = trimmedLine.slice(0, eqIdx).trim();
          const v = trimmedLine.slice(eqIdx + 1).trim().toUpperCase();
          if (k === 'LARP_OWNED') {
            hasExtraEnvOwned = DLC_REQUIRED_IDS.every((id) => v.includes(id));
          }
        }
      }
    } catch { /* ignore */ }
  }

  const enabled = hasOptionsLicense && hasExtraEnvOwned;
  const partial = hasOptionsLicense !== hasExtraEnvOwned;

  return {
    available: true,
    enabled,
    partial,
    hasOptionsLicense,
    hasExtraEnvOwned,
    optionsPath,
    extraEnvPath
  };
}

function updateOptionsIniLicenses(optionsPath, enabled) {
  if (!enabled && !fs.existsSync(optionsPath)) return;
  const existing = fs.existsSync(optionsPath) ? fs.readFileSync(optionsPath, 'utf8') : '';
  const eol = existing.includes('\r\n') || existing.length === 0 ? '\r\n' : '\n';
  const lines = existing.length === 0 ? [] : existing.replace(/\r?\n$/, '').split(/\r?\n/);
  const targetLine = enabled ? 'licenses = all' : 'licenses = none';

  let replaced = false;
  const outLines = [];
  for (const line of lines) {
    const clean = line.replace(/^\uFEFF/, '').split(/[;#]/)[0].trim();
    const eqIdx = clean.indexOf('=');
    const isLicenses = eqIdx > 0 && clean.slice(0, eqIdx).trim().toLowerCase() === 'licenses';
    if (isLicenses) {
      if (!replaced) {
        outLines.push(targetLine);
        replaced = true;
      }
    } else {
      outLines.push(line);
    }
  }
  if (enabled && !replaced) {
    outLines.push(targetLine);
  }
  const finalText = outLines.length > 0 ? outLines.join(eol) + eol : '';
  fs.writeFileSync(optionsPath, finalText, 'utf8');
}

function updateExtraEnvOwned(extraEnvPath, enabled) {
  if (!enabled && !fs.existsSync(extraEnvPath)) return;
  if (enabled) {
    fs.mkdirSync(path.dirname(extraEnvPath), { recursive: true });
  }
  const existing = fs.existsSync(extraEnvPath) ? fs.readFileSync(extraEnvPath, 'utf8') : '';
  const eol = existing.includes('\r\n') || existing.length === 0 ? '\r\n' : '\n';
  const lines = existing.length === 0 ? [] : existing.replace(/\r?\n$/, '').split(/\r?\n/);
  const targetLine = `LARP_OWNED=${DLC_OWNED_VALUE}`;

  let replaced = false;
  const outLines = [];
  for (const line of lines) {
    const trimmed = line.replace(/^\uFEFF/, '').trim();
    const eqIdx = trimmed.indexOf('=');
    const isOwned =
      !trimmed.startsWith('#') &&
      !trimmed.startsWith(';') &&
      eqIdx > 0 &&
      trimmed.slice(0, eqIdx).trim() === 'LARP_OWNED';
    if (isOwned) {
      if (enabled && !replaced) {
        outLines.push(targetLine);
        replaced = true;
      }
    } else {
      outLines.push(line);
    }
  }
  if (enabled && !replaced) {
    outLines.push(targetLine);
  }
  const finalText = outLines.length > 0 ? outLines.join(eol) + eol : '';
  fs.writeFileSync(extraEnvPath, finalText, 'utf8');
}

class SaveSwitcher {
  /**
   * @param {object} [options]
   * @param {string} [options.dataDir] Diretório de dados customizado (padrão: %APPDATA%\GTAVISaveSwitcher)
   * @param {function} [options.processDetector] Injeção opcional para testes
   * @param {function} [options.launcherRunner] Injeção opcional para testes
   */
  constructor(options = {}) {
    this.store = new AppStore(options.dataDir || null);
    this.logger = new Logger(this.store.logsDir);
    this.processDetector = options.processDetector || detectRunningGameProcesses;
    this.launcherRunner = options.launcherRunner || launchExecutable;
    this.operationLock = false;
    this.playtimeTracker = {
      pendingProfileId: null,
      pendingArmedAtMs: 0,
      trackingProfileId: null,
      sessionStartedAtMs: 0,
      lastFlushedAtMs: 0,
      sessionCounted: false
    };
  }

  armPlaytimeTracker(profileId, nowMs = Date.now()) {
    this.playtimeTracker.pendingProfileId = profileId || null;
    this.playtimeTracker.pendingArmedAtMs = nowMs;
  }

  persistPlaytimeDelta(profileId, deltaSecs, sessionSecs, countSession) {
    if (deltaSecs <= 0 && !countSession) return;
    const profile = this.store.getProfileRaw(profileId);
    if (!profile) return;
    const next = {
      ...profile,
      playtimeSeconds: Math.max(0, Math.floor(Number(profile.playtimeSeconds) || 0)) + Math.max(0, Math.floor(deltaSecs)),
      playtimeSessions: Math.max(0, Math.floor(Number(profile.playtimeSessions) || 0)) + (countSession ? 1 : 0),
      lastSessionSeconds: sessionSecs > 0 ? Math.floor(sessionSecs) : Math.max(0, Math.floor(Number(profile.lastSessionSeconds) || 0))
    };
    this.store.saveProfileMeta(next);
  }

  async tickPlaytimeTracker(nowMs = Date.now()) {
    const cfg = this.store.getConfig();
    if (Array.isArray(cfg.launchers) && cfg.launchers.length > 0) {
      this.syncSelectedLauncherToTopLevel(cfg);
    }
    let running = [];
    try {
      const detected = await this.processDetector(this.resolveLauncherExePath(cfg));
      running = Array.isArray(detected) ? detected : [];
    } catch {
      running = [];
    }
    const isRunning = running.length > 0;
    const t = this.playtimeTracker;

    if (isRunning) {
      if (!t.trackingProfileId) {
        const pendingValid = t.pendingProfileId && (nowMs - t.pendingArmedAtMs) <= 180000;
        let resolvedId = pendingValid ? t.pendingProfileId : null;
        if (!resolvedId) {
          const gs = this.inspectGameSaveStatus(cfg);
          resolvedId = gs.linkedProfileId || cfg.activeProfileId || null;
        }
        if (resolvedId) {
          t.trackingProfileId = resolvedId;
          t.sessionStartedAtMs = nowMs;
          t.lastFlushedAtMs = nowMs;
          t.sessionCounted = false;
          t.pendingProfileId = null;
          t.pendingArmedAtMs = 0;
        }
      } else {
        const deltaSecs = Math.max(0, Math.floor((nowMs - t.lastFlushedAtMs) / 1000));
        const totalSessionSecs = Math.max(0, Math.floor((nowMs - t.sessionStartedAtMs) / 1000));
        if (deltaSecs >= 30) {
          const shouldCount = !t.sessionCounted && totalSessionSecs >= 15;
          if (shouldCount) t.sessionCounted = true;
          t.lastFlushedAtMs = nowMs;
          this.persistPlaytimeDelta(t.trackingProfileId, deltaSecs, totalSessionSecs, shouldCount);
        }
      }
    } else if (t.trackingProfileId) {
      const pid = t.trackingProfileId;
      const deltaSecs = Math.max(0, Math.floor((nowMs - t.lastFlushedAtMs) / 1000));
      const totalSessionSecs = Math.max(0, Math.floor((nowMs - t.sessionStartedAtMs) / 1000));
      const shouldCount = !t.sessionCounted && totalSessionSecs >= 15;
      t.trackingProfileId = null;
      t.sessionStartedAtMs = 0;
      t.lastFlushedAtMs = 0;
      t.sessionCounted = false;
      this.persistPlaytimeDelta(pid, deltaSecs, totalSessionSecs, shouldCount);
      if (totalSessionSecs >= 15) {
        const prof = this.store.getProfileRaw(pid);
        this.logger.info(
          'PLAYTIME_SESSION_ENDED',
          `Sessão de jogo encerrada em "${prof ? prof.name : pid}" (+${totalSessionSecs}s).`,
          { profileId: pid, sessionSeconds: totalSessionSecs }
        );
      }
    }
  }

  flushPlaytimeOnExit(nowMs = Date.now()) {
    const t = this.playtimeTracker;
    if (!t.trackingProfileId) return;
    const pid = t.trackingProfileId;
    const deltaSecs = Math.max(0, Math.floor((nowMs - t.lastFlushedAtMs) / 1000));
    const totalSessionSecs = Math.max(0, Math.floor((nowMs - t.sessionStartedAtMs) / 1000));
    const shouldCount = !t.sessionCounted && totalSessionSecs >= 15;
    t.trackingProfileId = null;
    t.sessionStartedAtMs = 0;
    t.lastFlushedAtMs = 0;
    t.sessionCounted = false;
    this.persistPlaytimeDelta(pid, deltaSecs, totalSessionSecs, shouldCount);
  }

  getLivePlaytimeSnapshot(nowMs = Date.now()) {
    const t = this.playtimeTracker;
    if (!t.trackingProfileId || !t.sessionStartedAtMs) {
      return { profileId: null, unflushedSecs: 0, sessionSecs: 0 };
    }
    return {
      profileId: t.trackingProfileId,
      unflushedSecs: Math.max(0, Math.floor((nowMs - t.lastFlushedAtMs) / 1000)),
      sessionSecs: Math.max(0, Math.floor((nowMs - t.sessionStartedAtMs) / 1000))
    };
  }

  /**
   * Garante que duas operações críticas (ex: cliques duplos em Play) não rodem ao mesmo tempo.
   */
  async withLock(operationName, fn) {
    if (this.operationLock) {
      throw new AppError({
        code: 'ERR_OPERATION_IN_PROGRESS',
        title: 'Outra operação já está em andamento',
        message: `Aguarde a operação atual terminar antes de ${operationName}.`,
        suggestion: 'Espere alguns segundos e tente novamente.',
        statusCode: 409
      });
    }
    this.operationLock = true;
    try {
      return await fn();
    } finally {
      this.operationLock = false;
    }
  }

  resolveLauncherExeFromParts(launcherDir = '', launcherExe = '') {
    if (launcherExe && String(launcherExe).trim()) {
      const exe = String(launcherExe).trim();
      if (path.isAbsolute(exe)) {
        return exe;
      }
      if (launcherDir && String(launcherDir).trim()) {
        return path.join(String(launcherDir).trim(), exe);
      }
    }
    if (launcherDir && String(launcherDir).trim() && fs.existsSync(launcherDir)) {
      const found = findExecutablesInDir(launcherDir);
      if (found.length === 1) {
        return found[0].fullPath;
      }
    }
    return '';
  }

  /**
   * Resolve o caminho completo do executável do launcher a partir da configuração.
   */
  resolveLauncherExePath(config = null) {
    const cfg = config || this.store.getConfig();
    return this.resolveLauncherExeFromParts(cfg.launcherDir, cfg.launcherExe);
  }

  syncSelectedLauncherToTopLevel(cfg) {
    const launchers = Array.isArray(cfg.launchers) ? cfg.launchers : [];
    if (launchers.length === 0) {
      cfg.launchers = [];
      cfg.selectedLauncherId = null;
      return cfg;
    }
    let selected = launchers.find((l) => l.id === cfg.selectedLauncherId) || launchers[0];
    cfg.selectedLauncherId = selected.id;
    cfg.gameSaveDir = selected.gameSaveDir || '';
    cfg.launcherDir = selected.launcherDir || '';
    cfg.launcherExe = selected.launcherExe || '';
    cfg.launcherArgs = selected.launcherArgs || '';
    cfg.disableTrueKeys = Boolean(selected.disableTrueKeys);
    cfg.disableAchievements = Boolean(selected.disableAchievements);
    cfg.activeProfileId = selected.activeProfileId || null;
    cfg.activeSession = selected.activeSession || null;
    return cfg;
  }

  syncTopLevelSessionToLaunchers(cfg) {
    const launchers = Array.isArray(cfg.launchers) ? cfg.launchers : [];
    if (launchers.length === 0) return cfg;
    const normGameDir = normalizeWinPath(cfg.gameSaveDir || '');
    for (const l of launchers) {
      const isSel = cfg.selectedLauncherId === l.id;
      const sameDir = normGameDir && normalizeWinPath(l.gameSaveDir || '') === normGameDir;
      if (isSel || sameDir) {
        l.activeProfileId = cfg.activeProfileId || null;
        l.activeSession = cfg.activeSession || null;
      }
    }
    return cfg;
  }

  validateLauncherPaths({ launcherDir = '', launcherExe = '', gameSaveDir = '', autoDetectExe = true }) {
    let normSaveDir = '';
    if (String(gameSaveDir || '').trim()) {
      normSaveDir = assertSafeGameSavePath(String(gameSaveDir).trim(), this.store.dataDir);
    }

    let normLauncherDir = '';
    if (String(launcherDir || '').trim()) {
      const resolved = path.resolve(String(launcherDir).trim());
      if (!fs.existsSync(resolved) || !fs.statSync(resolved).isDirectory()) {
        throw new AppError({
          code: 'ERR_INVALID_LAUNCHER_DIR',
          title: 'Pasta do Launcher inválida',
          message: `A pasta "${resolved}" não existe ou não é um diretório válido.`,
          suggestion: 'Use o botão "Procurar Pasta" para escolher a pasta onde o launcher está instalado.'
        });
      }
      normLauncherDir = resolved;
    }

    let normLauncherExe = '';
    const exeTrimmed = String(launcherExe || '').trim();
    if (exeTrimmed) {
      const full = path.isAbsolute(exeTrimmed)
        ? exeTrimmed
        : (normLauncherDir ? path.join(normLauncherDir, exeTrimmed) : exeTrimmed);
      if (!fs.existsSync(full) || !fs.statSync(full).isFile()) {
        throw new AppError({
          code: 'ERR_LAUNCHER_NOT_FOUND',
          title: 'Executável do Launcher não encontrado',
          message: `O arquivo "${full}" não foi encontrado.`,
          suggestion: 'Selecione um arquivo .cmd, .bat, .exe ou .lnk válido dentro da pasta do launcher.'
        });
      }
      normLauncherExe = path.isAbsolute(exeTrimmed) && normLauncherDir && isSameOrSubpath(full, normLauncherDir)
        ? path.relative(normLauncherDir, full)
        : exeTrimmed;
      if (!normLauncherDir) {
        normLauncherDir = path.dirname(full);
      }
    } else if (autoDetectExe && normLauncherDir) {
      const detected = findExecutablesInDir(normLauncherDir);
      if (detected.length > 0) {
        normLauncherExe = detected[0].relPath;
      }
    }

    return { launcherDir: normLauncherDir, launcherExe: normLauncherExe, gameSaveDir: normSaveDir };
  }

  createLauncher({
    name,
    description = '',
    color = '',
    gameSaveDir = undefined,
    launcherDir = '',
    launcherExe = '',
    launcherArgs = '',
    disableTrueKeys = false,
    disableAchievements = false,
    selectAfterCreate = true
  } = {}) {
    const cfg = this.store.getConfig();
    const launchers = Array.isArray(cfg.launchers) ? [...cfg.launchers] : [];

    const cleanName = String(name || '').trim();
    if (!cleanName || cleanName.length > 60) {
      throw new AppError({
        code: 'ERR_INVALID_LAUNCHER_NAME',
        title: 'Nome do Launcher inválido',
        message: 'Informe um nome entre 1 e 60 caracteres para identificar esta build/launcher.',
        suggestion: 'Preencha o campo "Nome do Launcher".'
      });
    }

    const dup = launchers.find((l) => l.name.toLowerCase() === cleanName.toLowerCase());
    if (dup) {
      throw new AppError({
        code: 'ERR_DUPLICATE_LAUNCHER',
        title: 'Já existe um launcher com este nome',
        message: `Já existe um launcher chamado "${dup.name}".`,
        suggestion: 'Escolha outro nome para diferenciar suas builds.'
      });
    }

    if (!String(launcherDir || '').trim() && !String(launcherExe || '').trim()) {
      throw new AppError({
        code: 'ERR_INVALID_LAUNCHER_DIR',
        title: 'Pasta ou executável do Launcher obrigatório',
        message: 'Informe a pasta do launcher ou escolha diretamente o arquivo .cmd / .exe.',
        suggestion: 'Clique em "Procurar Pasta" ou "Escolher arquivo" para apontar o launcher.'
      });
    }

    const saveDirInput = gameSaveDir === undefined ? (cfg.gameSaveDir || '') : gameSaveDir;
    const validated = this.validateLauncherPaths({
      launcherDir,
      launcherExe,
      gameSaveDir: saveDirInput,
      autoDetectExe: true
    });

    const normNewSave = normalizeWinPath(validated.gameSaveDir);
    let inheritedActiveProfile = null;
    let inheritedSession = null;
    if (normNewSave) {
      const same = launchers.find((l) => normalizeWinPath(l.gameSaveDir || '') === normNewSave);
      if (same) {
        inheritedActiveProfile = same.activeProfileId || null;
        inheritedSession = same.activeSession || null;
      } else if (normalizeWinPath(cfg.gameSaveDir || '') === normNewSave) {
        inheritedActiveProfile = cfg.activeProfileId || null;
        inheritedSession = cfg.activeSession || null;
      }
    }

    const now = new Date().toISOString();
    const id = `${slugify(cleanName)}-${crypto.randomBytes(3).toString('hex')}`;
    const launcher = {
      id,
      name: cleanName,
      description: String(description || '').trim(),
      color: (color && String(color).trim()) || PROFILE_COLORS[launchers.length % PROFILE_COLORS.length],
      gameSaveDir: validated.gameSaveDir,
      launcherDir: validated.launcherDir,
      launcherExe: validated.launcherExe,
      launcherArgs: String(launcherArgs || '').trim(),
      disableTrueKeys: Boolean(disableTrueKeys),
      disableAchievements: Boolean(disableAchievements),
      activeProfileId: inheritedActiveProfile,
      activeSession: inheritedSession,
      createdAt: now,
      updatedAt: now,
      lastUsedAt: null
    };

    const shouldSelect = selectAfterCreate !== false || launchers.length === 0;
    launchers.push(launcher);
    cfg.launchers = launchers;
    if (shouldSelect) {
      cfg.selectedLauncherId = id;
      this.syncSelectedLauncherToTopLevel(cfg);
    }
    this.store.saveConfig(cfg);
    this.logger.info('LAUNCHER_CREATED', `Launcher "${launcher.name}" criado.`, {
      launcherId: launcher.id,
      launcherDir: launcher.launcherDir,
      launcherExe: launcher.launcherExe,
      gameSaveDir: launcher.gameSaveDir
    });
    return launcher;
  }

  updateLauncher(launcherId, input = {}) {
    const cfg = this.store.getConfig();
    const launchers = Array.isArray(cfg.launchers) ? [...cfg.launchers] : [];
    const idx = launchers.findIndex((l) => l.id === launcherId);
    if (idx === -1) {
      throw new AppError({
        code: 'ERR_LAUNCHER_PROFILE_NOT_FOUND',
        title: 'Launcher não encontrado',
        message: `O perfil de launcher "${launcherId}" não foi encontrado.`,
        statusCode: 404
      });
    }

    const next = { ...launchers[idx] };
    if (input.name !== undefined) {
      const cleanName = String(input.name).trim();
      if (!cleanName || cleanName.length > 60) {
        throw new AppError({
          code: 'ERR_INVALID_LAUNCHER_NAME',
          title: 'Nome do Launcher inválido',
          message: 'O nome deve ter entre 1 e 60 caracteres.'
        });
      }
      const dup = launchers.find((l) => l.id !== launcherId && l.name.toLowerCase() === cleanName.toLowerCase());
      if (dup) {
        throw new AppError({
          code: 'ERR_DUPLICATE_LAUNCHER',
          title: 'Nome já utilizado',
          message: `Outro launcher já se chama "${dup.name}".`
        });
      }
      next.name = cleanName;
    }
    if (input.description !== undefined) {
      next.description = String(input.description || '').trim();
    }
    if (input.color !== undefined && String(input.color).trim()) {
      next.color = String(input.color).trim();
    }
    if (input.launcherArgs !== undefined) {
      next.launcherArgs = String(input.launcherArgs || '').trim();
    }
    if (typeof input.disableTrueKeys === 'boolean') {
      next.disableTrueKeys = input.disableTrueKeys;
    }
    if (typeof input.disableAchievements === 'boolean') {
      next.disableAchievements = input.disableAchievements;
    }

    const dirRaw = input.launcherDir !== undefined ? input.launcherDir : next.launcherDir;
    const exeSent = input.launcherExe !== undefined;
    const exeRaw = exeSent
      ? input.launcherExe
      : (input.launcherDir !== undefined && normalizeWinPath(dirRaw) !== normalizeWinPath(next.launcherDir) ? '' : next.launcherExe);
    const saveRaw = input.gameSaveDir !== undefined ? input.gameSaveDir : next.gameSaveDir;

    const oldSaveNorm = normalizeWinPath(next.gameSaveDir || '');
    const validated = this.validateLauncherPaths({
      launcherDir: dirRaw,
      launcherExe: exeRaw,
      gameSaveDir: saveRaw,
      autoDetectExe: !exeSent
    });

    next.launcherDir = validated.launcherDir;
    next.launcherExe = validated.launcherExe;
    next.gameSaveDir = validated.gameSaveDir;

    const newSaveNorm = normalizeWinPath(next.gameSaveDir || '');
    if (oldSaveNorm !== newSaveNorm) {
      const same = newSaveNorm
        ? launchers.find((l) => l.id !== launcherId && normalizeWinPath(l.gameSaveDir || '') === newSaveNorm)
        : null;
      next.activeProfileId = same ? (same.activeProfileId || null) : null;
      next.activeSession = same ? (same.activeSession || null) : null;
    }

    next.updatedAt = new Date().toISOString();
    launchers[idx] = next;
    cfg.launchers = launchers;
    if (cfg.selectedLauncherId === launcherId) {
      this.syncSelectedLauncherToTopLevel(cfg);
    }
    const saved = this.store.saveConfig(cfg);
    if (cfg.selectedLauncherId === launcherId && typeof input.disableTrueKeys === 'boolean') {
      try {
        this.applyTrueKeysPreference(saved, saved.disableTrueKeys, { ignoreRunningCheck: false, failIfRunning: false });
      } catch { /* ignore */ }
    }
    if (cfg.selectedLauncherId === launcherId && typeof input.disableAchievements === 'boolean') {
      try {
        this.applyAchievementsPreference(saved, saved.disableAchievements, { ignoreRunningCheck: false, failIfRunning: false });
      } catch { /* ignore */ }
    }
    this.logger.info('LAUNCHER_UPDATED', `Launcher "${next.name}" atualizado.`, { launcherId });
    return next;
  }

  duplicateLauncher(launcherId, newName = '') {
    const cfg = this.store.getConfig();
    const launchers = Array.isArray(cfg.launchers) ? cfg.launchers : [];
    const src = launchers.find((l) => l.id === launcherId);
    if (!src) {
      throw new AppError({
        code: 'ERR_LAUNCHER_PROFILE_NOT_FOUND',
        title: 'Launcher não encontrado',
        message: `O perfil de launcher "${launcherId}" não foi encontrado.`,
        statusCode: 404
      });
    }
    let candidate = (newName && String(newName).trim()) || `${src.name} (Cópia)`;
    let suffix = 2;
    while (launchers.some((l) => l.name.toLowerCase() === candidate.toLowerCase())) {
      candidate = `${src.name} (Cópia ${suffix})`;
      suffix += 1;
    }
    return this.createLauncher({
      name: candidate,
      description: src.description,
      gameSaveDir: src.gameSaveDir,
      launcherDir: src.launcherDir,
      launcherExe: src.launcherExe,
      launcherArgs: src.launcherArgs,
      disableTrueKeys: Boolean(src.disableTrueKeys),
      disableAchievements: Boolean(src.disableAchievements),
      selectAfterCreate: false
    });
  }

  selectLauncher(launcherId) {
    const cfg = this.store.getConfig();
    const launchers = Array.isArray(cfg.launchers) ? cfg.launchers : [];
    const found = launchers.find((l) => l.id === launcherId);
    if (!found) {
      throw new AppError({
        code: 'ERR_LAUNCHER_PROFILE_NOT_FOUND',
        title: 'Launcher não encontrado',
        message: `O perfil de launcher "${launcherId}" não foi encontrado.`,
        statusCode: 404
      });
    }
    cfg.selectedLauncherId = found.id;
    this.syncSelectedLauncherToTopLevel(cfg);
    this.store.saveConfig(cfg);
    this.logger.info('LAUNCHER_SELECTED', `Launcher selecionado: "${found.name}".`, {
      launcherId: found.id,
      launcherExe: found.launcherExe,
      gameSaveDir: found.gameSaveDir
    });
    return found;
  }

  deleteLauncher(launcherId) {
    const cfg = this.store.getConfig();
    const launchers = Array.isArray(cfg.launchers) ? [...cfg.launchers] : [];
    const idx = launchers.findIndex((l) => l.id === launcherId);
    if (idx === -1) {
      throw new AppError({
        code: 'ERR_LAUNCHER_PROFILE_NOT_FOUND',
        title: 'Launcher não encontrado',
        message: `O perfil de launcher "${launcherId}" não foi encontrado.`,
        statusCode: 404
      });
    }
    const [removed] = launchers.splice(idx, 1);
    cfg.launchers = launchers;
    if (cfg.selectedLauncherId === launcherId) {
      if (launchers.length > 0) {
        cfg.selectedLauncherId = launchers[0].id;
        this.syncSelectedLauncherToTopLevel(cfg);
      } else {
        cfg.selectedLauncherId = null;
      }
    }
    this.store.saveConfig(cfg);
    this.logger.info('LAUNCHER_DELETED', `Launcher "${removed.name}" excluído.`, { launcherId });
    return removed;
  }

  /**
   * Retorna estado completo do aplicativo para a interface.
   */
  getState() {
    const config = this.store.getConfig();
    if (Array.isArray(config.launchers) && config.launchers.length > 0) {
      this.syncSelectedLauncherToTopLevel(config);
    }
    const rawProfiles = this.store.listProfilesRaw();
    const backups = this.store.listBackupsRaw();

    const gameSaveStatus = this.inspectGameSaveStatus(config, rawProfiles);

    const livePlaytime = this.getLivePlaytimeSnapshot();
    let activePlaytimeName = null;

    const profiles = rawProfiles.map((p) => {
      const saveDir = this.store.getProfileSaveDir(p.id);
      const scan = fs.existsSync(saveDir) ? scanDirectory(saveDir, { ignoreMarker: true }) : {
        exists: false,
        fileCount: 0,
        totalBytes: 0,
        latestMtimeIso: null
      };
      const isLinked = gameSaveStatus.linkedProfileId === p.id;
      const isActive = isLinked || (gameSaveStatus.type !== 'junction' && config.activeProfileId === p.id);
      const isSelected = config.selectedProfileId === p.id;
      const isPlayingNow = livePlaytime.profileId === p.id;
      if (isPlayingNow) activePlaytimeName = p.name;
      const basePlaytimeSecs = Math.max(0, Math.floor(Number(p.playtimeSeconds) || 0));
      const effectivePlaytimeSecs = isPlayingNow
        ? basePlaytimeSecs + livePlaytime.unflushedSecs
        : basePlaytimeSecs;
      const achDir = this.store.getProfileAchievementsDir(p.id);
      let achStats = { unlocked: 0, total: ACHIEVEMENTS_TOTAL };
      if (fs.existsSync(path.join(achDir, ACHIEVEMENTS_PROGRESS_FILE))) {
        achStats = countAchievementsProgress(achDir);
      } else if (isActive) {
        const meritAchDir = resolveMeritlineAchievementsDir();
        const gameAchDir = resolveGameAchievementsDir(config.gameSaveDir);
        if (meritAchDir && fs.existsSync(path.join(meritAchDir, ACHIEVEMENTS_PROGRESS_FILE))) {
          achStats = countAchievementsProgress(meritAchDir);
        } else if (gameAchDir) {
          achStats = countAchievementsProgress(gameAchDir);
        }
      }
      return {
        ...p,
        disableTrueKeys: typeof p.disableTrueKeys === 'boolean' ? p.disableTrueKeys : null,
        disableAchievements: typeof p.disableAchievements === 'boolean' ? p.disableAchievements : null,
        playtimeSeconds: effectivePlaytimeSecs,
        playtimeSessions: Math.max(0, Math.floor(Number(p.playtimeSessions) || 0)),
        lastSessionSeconds: isPlayingNow
          ? livePlaytime.sessionSecs
          : Math.max(0, Math.floor(Number(p.lastSessionSeconds) || 0)),
        isPlayingNow,
        currentSessionSeconds: isPlayingNow ? livePlaytime.sessionSecs : 0,
        achievementsUnlocked: achStats.unlocked,
        achievementsTotal: achStats.total,
        saveDir,
        fileCount: scan.fileCount,
        totalBytes: scan.totalBytes,
        formattedSize: formatBytes(scan.totalBytes),
        latestMtimeIso: scan.latestMtimeIso,
        isLinked,
        isActive,
        isSelected: config.selectedProfileId === p.id
      };
    });

    const launcherExecutables = config.launcherDir && fs.existsSync(config.launcherDir)
      ? findExecutablesInDir(config.launcherDir)
      : [];
    const resolvedLauncherExe = this.resolveLauncherExePath(config);
    const rawLaunchers = Array.isArray(config.launchers) ? config.launchers : [];
    const selectedLauncherObj = rawLaunchers.find((l) => l.id === config.selectedLauncherId) || null;

    const launchers = rawLaunchers.map((l) => {
      const lResolved = this.resolveLauncherExeFromParts(l.launcherDir, l.launcherExe);
      const lSaveConfigured = Boolean(l.gameSaveDir && String(l.gameSaveDir).trim());
      let lSaveExists = false;
      let lSaveType = 'unconfigured';
      let lLinkedProfileName = null;
      if (lSaveConfigured) {
        const info = inspectPath(l.gameSaveDir);
        lSaveExists = info.exists;
        lSaveType = info.type;
        if (info.type === 'junction' && info.target) {
          const normTarget = normalizeWinPath(info.target);
          for (const p of rawProfiles) {
            if (normalizeWinPath(this.store.getProfileSaveDir(p.id)) === normTarget) {
              lLinkedProfileName = p.name;
              break;
            }
          }
        }
      }
      return {
        ...l,
        disableTrueKeys: Boolean(l.disableTrueKeys),
        disableAchievements: Boolean(l.disableAchievements),
        isSelected: config.selectedLauncherId === l.id,
        resolvedExe: lResolved,
        exeExists: Boolean(lResolved && fs.existsSync(lResolved)),
        dirExists: Boolean(l.launcherDir && fs.existsSync(l.launcherDir)),
        gameSaveConfigured: lSaveConfigured,
        gameSaveExists: lSaveExists,
        gameSaveType: lSaveType,
        linkedProfileName: lLinkedProfileName
      };
    });

    return {
      appVersion: APP_VERSION,
      dataDir: this.store.dataDir,
      profilesDir: this.store.profilesDir,
      backupsDir: this.store.backupsDir,
      logsFile: this.logger.logFile,
      config,
      selectedLauncherId: config.selectedLauncherId || null,
      launchers,
      launcherStatus: {
        selectedLauncherId: config.selectedLauncherId || null,
        selectedLauncherName: selectedLauncherObj ? selectedLauncherObj.name : null,
        dirConfigured: Boolean(config.launcherDir),
        dirExists: Boolean(config.launcherDir && fs.existsSync(config.launcherDir)),
        resolvedExe: resolvedLauncherExe,
        exeExists: Boolean(resolvedLauncherExe && fs.existsSync(resolvedLauncherExe)),
        detectedExecutables: launcherExecutables
      },
      trueKeysStatus: inspectTrueKeysInGameDir(
        resolveGameDirForLauncher(config.launcherDir),
        (() => {
          const selProfile = rawProfiles.find((p) => p.id === config.selectedProfileId);
          return typeof selProfile?.disableTrueKeys === 'boolean'
            ? selProfile.disableTrueKeys
            : Boolean(config.disableTrueKeys);
        })()
      ),
      achievementsStatus: (() => {
        const selProfile = rawProfiles.find((p) => p.id === config.selectedProfileId);
        const effDisableAch = typeof selProfile?.disableAchievements === 'boolean'
          ? selProfile.disableAchievements
          : Boolean(config.disableAchievements);
        const selAchDir = selProfile ? this.store.getProfileAchievementsDir(selProfile.id) : null;
        return inspectAchievementsStatus(config.launcherDir, config.gameSaveDir, selAchDir, effDisableAch);
      })(),
      dlcStatus: inspectDlcStatus(config.launcherDir),
      activePlaytime: {
        isPlaying: Boolean(livePlaytime.profileId),
        profileId: livePlaytime.profileId,
        profileName: activePlaytimeName,
        currentSessionSeconds: livePlaytime.sessionSecs
      },
      gameSaveStatus,
      profiles,
      backups: backups.map((b) => ({
        ...b,
        formattedSize: formatBytes(b.totalBytes || 0)
      }))
    };
  }

  /**
   * Analisa o estado atual da pasta de saves do jogo (Junction vs Pasta Real vs Ausente + Diff de timestamps).
   */
  inspectGameSaveStatus(config, profiles = null) {
    const cfg = config || this.store.getConfig();
    const allProfiles = profiles || this.store.listProfilesRaw();

    if (!cfg.gameSaveDir) {
      return {
        configured: false,
        exists: false,
        type: 'unconfigured',
        linkedProfileId: null,
        linkedProfileName: null,
        fileCount: 0,
        totalBytes: 0,
        formattedSize: '0 B',
        latestMtimeIso: null,
        unsyncedChanges: null,
        warning: null
      };
    }

    const pathInfo = inspectPath(cfg.gameSaveDir);
    let linkedProfileId = null;
    let linkedProfileName = null;
    let junctionTarget = pathInfo.target || null;
    let junctionBroken = false;

    if (pathInfo.type === 'junction') {
      junctionBroken = !pathInfo.targetExists;
      if (junctionTarget) {
        const normTarget = normalizeWinPath(junctionTarget);
        for (const p of allProfiles) {
          const pSaveDir = this.store.getProfileSaveDir(p.id);
          if (normalizeWinPath(pSaveDir) === normTarget) {
            linkedProfileId = p.id;
            linkedProfileName = p.name;
            break;
          }
        }
      }
    }

    let scan = { exists: false, fileCount: 0, totalBytes: 0, latestMtimeIso: null, latestMtimeMs: 0 };
    if (pathInfo.exists && (pathInfo.type === 'directory' || (pathInfo.type === 'junction' && !junctionBroken))) {
      scan = scanDirectory(cfg.gameSaveDir, { ignoreMarker: true });
    }

    let marker = null;
    let unsyncedChanges = null;
    let warning = null;

    if (pathInfo.type === 'file') {
      warning = 'O caminho configurado aponta para um arquivo em vez de uma pasta.';
    } else if (pathInfo.type === 'junction' && junctionBroken) {
      warning = 'O Link Simbólico (Junction) da pasta do jogo está quebrado (aponta para uma pasta que não existe mais).';
    } else if (pathInfo.type === 'directory') {
      marker = readJsonSafe(path.join(cfg.gameSaveDir, INTERNAL_MARKER_FILE), null);

      if (cfg.switchMode === 'junction' && scan.fileCount > 0) {
        warning = 'A pasta do jogo atualmente é uma pasta real (não um Junction). Ao dar Play, você poderá importar, sincronizar ou fazer backup antes de ativar o link simbólico.';
      } else if (cfg.switchMode === 'copy' && cfg.activeSession && cfg.activeSession.fingerprint) {
        const currentFp = buildDirectoryFingerprint(cfg.gameSaveDir);
        const diff = diffFingerprints(cfg.activeSession.fingerprint, currentFp);
        if (diff.changed) {
          unsyncedChanges = {
            ...diff,
            lastProfileId: cfg.activeSession.profileId,
            lastProfileName: cfg.activeSession.profileName
          };
        }
      }
    }

    return {
      configured: true,
      path: cfg.gameSaveDir,
      exists: pathInfo.exists,
      type: pathInfo.type,
      junctionTarget,
      junctionBroken,
      linkedProfileId,
      linkedProfileName,
      marker,
      fileCount: scan.fileCount,
      totalBytes: scan.totalBytes,
      formattedSize: formatBytes(scan.totalBytes),
      latestMtimeIso: scan.latestMtimeIso,
      unsyncedChanges,
      warning
    };
  }

  /**
   * Atualiza configurações com validação rigorosa de caminhos.
   */
  updateSettings(input) {
    const current = this.store.getConfig();
    const next = { ...current };

    if (typeof input.gameSaveDir === 'string') {
      const trimmed = input.gameSaveDir.trim();
      if (trimmed) {
        next.gameSaveDir = assertSafeGameSavePath(trimmed, this.store.dataDir);
      } else {
        next.gameSaveDir = '';
      }
    }

    if (typeof input.launcherDir === 'string') {
      const trimmed = input.launcherDir.trim();
      if (trimmed) {
        const resolved = path.resolve(trimmed);
        if (!fs.existsSync(resolved) || !fs.statSync(resolved).isDirectory()) {
          throw new AppError({
            code: 'ERR_INVALID_LAUNCHER_DIR',
            title: 'Pasta do Launcher inválida',
            message: `A pasta "${resolved}" não existe ou não é um diretório válido.`,
            suggestion: 'Use o botão "Procurar Pasta" para escolher a pasta onde o launcher está instalado.'
          });
        }
        next.launcherDir = resolved;
        // Se mudou a pasta e não enviou launcherExe explicitamente, tenta detectar automaticamente
        if (input.launcherExe === undefined) {
          const detected = findExecutablesInDir(resolved);
          if (detected.length > 0) {
            next.launcherExe = detected[0].relPath;
          } else {
            next.launcherExe = '';
          }
        }
      } else {
        next.launcherDir = '';
      }
    }

    if (typeof input.launcherExe === 'string') {
      const trimmed = input.launcherExe.trim();
      if (trimmed) {
        const full = path.isAbsolute(trimmed)
          ? trimmed
          : (next.launcherDir ? path.join(next.launcherDir, trimmed) : trimmed);
        if (!fs.existsSync(full) || !fs.statSync(full).isFile()) {
          throw new AppError({
            code: 'ERR_LAUNCHER_NOT_FOUND',
            title: 'Executável do Launcher não encontrado',
            message: `O executável "${full}" não foi encontrado.`,
            suggestion: 'Selecione um arquivo .exe, .bat ou .lnk válido dentro da pasta do launcher.'
          });
        }
        next.launcherExe = path.isAbsolute(trimmed) && next.launcherDir && isSameOrSubpath(full, next.launcherDir)
          ? path.relative(next.launcherDir, full)
          : trimmed;
        if (!next.launcherDir) {
          next.launcherDir = path.dirname(full);
        }
      } else {
        next.launcherExe = '';
      }
    }

    if (typeof input.launcherArgs === 'string') {
      next.launcherArgs = input.launcherArgs.trim();
    }

    if (input.switchMode === 'junction' || input.switchMode === 'copy') {
      next.switchMode = input.switchMode;
    }

    if (typeof input.autoBackupBeforePlay === 'boolean') {
      next.autoBackupBeforePlay = input.autoBackupBeforePlay;
    }

    if (typeof input.disableAds === 'boolean') {
      next.disableAds = input.disableAds;
    }

    if (typeof input.disableTrueKeys === 'boolean') {
      next.disableTrueKeys = input.disableTrueKeys;
    }
    if (typeof input.disableAchievements === 'boolean') {
      next.disableAchievements = input.disableAchievements;
    }

    if (input.maxAutoBackups !== undefined) {
      const num = Number(input.maxAutoBackups);
      if (!Number.isFinite(num) || num < 3 || num > 200) {
        throw new AppError({
          code: 'ERR_INVALID_CONFIG',
          title: 'Limite de backups inválido',
          message: 'O limite de backups automáticos deve ficar entre 3 e 200.',
          suggestion: 'Informe um número entre 3 e 200 (recomendado: 25).'
        });
      }
      next.maxAutoBackups = Math.floor(num);
    }

    if (input.selectedProfileId !== undefined) {
      if (input.selectedProfileId === null || input.selectedProfileId === '') {
        next.selectedProfileId = null;
      } else {
        this.store.requireProfile(input.selectedProfileId);
        next.selectedProfileId = input.selectedProfileId;
      }
    }

    if (input.selectedLauncherId !== undefined) {
      if (input.selectedLauncherId === null || input.selectedLauncherId === '') {
        next.selectedLauncherId = null;
      } else {
        const launchers = Array.isArray(next.launchers) ? next.launchers : [];
        if (!launchers.some((l) => l.id === input.selectedLauncherId)) {
          throw new AppError({
            code: 'ERR_LAUNCHER_PROFILE_NOT_FOUND',
            title: 'Launcher não encontrado',
            message: `O perfil de launcher "${input.selectedLauncherId}" não foi encontrado.`,
            statusCode: 404
          });
        }
        next.selectedLauncherId = input.selectedLauncherId;
        this.syncSelectedLauncherToTopLevel(next);
      }
    }

    const touchedLauncherFields =
      typeof input.gameSaveDir === 'string' ||
      typeof input.launcherDir === 'string' ||
      typeof input.launcherExe === 'string' ||
      typeof input.launcherArgs === 'string' ||
      typeof input.disableTrueKeys === 'boolean' ||
      typeof input.disableAchievements === 'boolean';

    if (touchedLauncherFields && next.selectedLauncherId && Array.isArray(next.launchers)) {
      const sel = next.launchers.find((l) => l.id === next.selectedLauncherId);
      if (sel) {
        const oldSaveNorm = normalizeWinPath(sel.gameSaveDir || '');
        sel.gameSaveDir = next.gameSaveDir;
        sel.launcherDir = next.launcherDir;
        sel.launcherExe = next.launcherExe;
        sel.launcherArgs = next.launcherArgs;
        sel.disableTrueKeys = Boolean(next.disableTrueKeys);
        sel.disableAchievements = Boolean(next.disableAchievements);
        sel.updatedAt = new Date().toISOString();
        if (oldSaveNorm !== normalizeWinPath(sel.gameSaveDir || '')) {
          sel.activeProfileId = null;
          sel.activeSession = null;
          next.activeProfileId = null;
          next.activeSession = null;
        }
      }
    }

    const saved = this.store.saveConfig(next);
    if (typeof input.disableTrueKeys === 'boolean') {
      try {
        this.applyTrueKeysPreference(saved, saved.disableTrueKeys, { ignoreRunningCheck: false, failIfRunning: false });
      } catch { /* ignore */ }
    }
    if (typeof input.disableAchievements === 'boolean') {
      try {
        this.applyAchievementsPreference(saved, saved.disableAchievements, { ignoreRunningCheck: false, failIfRunning: false });
      } catch { /* ignore */ }
    }
    this.logger.info('SETTINGS_UPDATED', 'Configurações atualizadas com sucesso.', {
      gameSaveDir: saved.gameSaveDir,
      launcherDir: saved.launcherDir,
      launcherExe: saved.launcherExe,
      switchMode: saved.switchMode
    });
    return saved;
  }

  /**
   * Pré-visualiza uma pasta de save antes de importar na criação de perfil.
   */
  previewSaveFolder(folderPath) {
    if (!folderPath || !folderPath.trim()) {
      throw new AppError({
        code: 'ERR_PATH_NOT_FOUND',
        title: 'Caminho não informado',
        message: 'Informe o caminho da pasta onde está o save.',
        suggestion: 'Clique em "Procurar Pasta" para escolher o diretório do save.'
      });
    }
    const resolved = path.resolve(folderPath.trim());
    const info = inspectPath(resolved);
    if (!info.exists || (info.type !== 'directory' && info.type !== 'junction')) {
      throw new AppError({
        code: 'ERR_PATH_NOT_FOUND',
        title: 'Pasta de save não encontrada',
        message: `A pasta "${resolved}" não existe ou não é um diretório.`,
        suggestion: 'Verifique se o caminho está correto.'
      });
    }
    const scan = scanDirectory(resolved, { ignoreMarker: true });
    return {
      path: resolved,
      fileCount: scan.fileCount,
      dirCount: scan.dirCount,
      totalBytes: scan.totalBytes,
      formattedSize: formatBytes(scan.totalBytes),
      latestMtimeIso: scan.latestMtimeIso,
      sampleFiles: scan.files.slice(0, 8).map((f) => f.relPath)
    };
  }

  /**
   * Cria um novo perfil copiando o save selecionado para %APPDATA%\GTAVISaveSwitcher\profiles\<id>\save.
   */
  async createProfile({ name, description = '', color = '', sourceMode = 'import', sourceDir = '', disableTrueKeys = null, disableAchievements = null, playtimeSeconds = 0, playtimeSessions = 0, lastSessionSeconds = 0 }) {
    return this.withLock('criar um novo perfil', async () => {
      const cleanName = String(name || '').trim();
      if (!cleanName) {
        throw new AppError({
          code: 'ERR_INVALID_PROFILE_NAME',
          title: 'Nome do perfil obrigatório',
          message: 'Informe um nome para identificar este perfil (ex: "História 100%", "Save com Mods").',
          suggestion: 'Preencha o campo "Nome do Perfil".'
        });
      }
      if (cleanName.length > 60) {
        throw new AppError({
          code: 'ERR_INVALID_PROFILE_NAME',
          title: 'Nome do perfil muito longo',
          message: 'O nome do perfil deve ter no máximo 60 caracteres.',
          suggestion: 'Use um nome mais curto e coloque os detalhes no campo de notas.'
        });
      }

      const existing = this.store.listProfilesRaw();
      const duplicate = existing.find((p) => p.name.toLowerCase() === cleanName.toLowerCase());
      if (duplicate) {
        throw new AppError({
          code: 'ERR_DUPLICATE_PROFILE',
          title: 'Já existe um perfil com este nome',
          message: `Já existe um perfil chamado "${duplicate.name}".`,
          suggestion: 'Escolha outro nome para evitar confusão entre seus saves.'
        });
      }

      const config = this.store.getConfig();
      let resolvedSource = null;

      if (sourceMode === 'import') {
        if (!sourceDir || !sourceDir.trim()) {
          throw new AppError({
            code: 'ERR_SOURCE_REQUIRED',
            title: 'Pasta do save não informada',
            message: 'Para importar um save existente, informe onde a pasta desse save está localizada.',
            suggestion: 'Clique em "Procurar Pasta" e selecione a pasta com os arquivos do save, ou mude para "Perfil Vazio (Novo Jogo)".'
          });
        }
        resolvedSource = path.resolve(sourceDir.trim());
        const info = inspectPath(resolvedSource);
        if (!info.exists || (info.type !== 'directory' && info.type !== 'junction')) {
          throw new AppError({
            code: 'ERR_PATH_NOT_FOUND',
            title: 'Pasta de origem do save não encontrada',
            message: `Não encontramos a pasta "${resolvedSource}".`,
            suggestion: 'Verifique o caminho e tente selecionar a pasta novamente.'
          });
        }
      } else if (sourceMode === 'current_game') {
        if (!config.gameSaveDir) {
          throw new AppError({
            code: 'ERR_INVALID_CONFIG',
            title: 'Pasta de save do jogo ainda não configurada',
            message: 'Para importar o save atual do jogo, primeiro configure a pasta de saves do GTA VI nas Configurações.',
            suggestion: 'Vá na aba Configurações e aponte a pasta de save do jogo.'
          });
        }
        resolvedSource = path.resolve(config.gameSaveDir);
        if (!fs.existsSync(resolvedSource)) {
          throw new AppError({
            code: 'ERR_PATH_NOT_FOUND',
            title: 'Pasta de save do jogo não encontrada',
            message: `A pasta de save do jogo configurada ("${resolvedSource}") ainda não existe.`,
            suggestion: 'Verifique o caminho nas Configurações ou crie um perfil vazio.'
          });
        }
      } else if (sourceMode !== 'empty') {
        throw new AppError({
          code: 'ERR_INVALID_SOURCE_MODE',
          title: 'Tipo de criação de perfil inválido',
          message: `Modo de origem desconhecido: "${sourceMode}".`,
          suggestion: 'Escolha entre Importar pasta existente, Copiar save atual do jogo ou Perfil vazio.'
        });
      }

      const id = `${slugify(cleanName)}-${crypto.randomBytes(3).toString('hex')}`;
      const profileRoot = this.store.getProfileRoot(id);
      const profileSaveDir = this.store.getProfileSaveDir(id);

      try {
        fs.mkdirSync(profileSaveDir, { recursive: true });

        let copiedScan = { fileCount: 0, totalBytes: 0 };
        if (resolvedSource) {
          if (isSameOrSubpath(profileSaveDir, resolvedSource)) {
            throw new AppError({
              code: 'ERR_DANGEROUS_PATH',
              title: 'Pasta de origem inválida',
              message: 'A pasta de origem selecionada contém a própria pasta de destino no AppData.',
              suggestion: 'Selecione apenas a pasta específica do save.'
            });
          }
          copiedScan = copyDirectoryVerified(resolvedSource, profileSaveDir, {
            ignoreMarker: true,
            context: `copiar o save do perfil "${cleanName}" para o AppData`
          });
        }

        const chosenColor = color || PROFILE_COLORS[existing.length % PROFILE_COLORS.length];
        const now = new Date().toISOString();
        const profile = {
          id,
          name: cleanName,
          description: String(description || '').trim(),
          color: chosenColor,
          sourceMode,
          originalSourceDir: resolvedSource,
          createdAt: now,
          updatedAt: now,
          lastUsedAt: null,
          disableTrueKeys: typeof disableTrueKeys === 'boolean' ? disableTrueKeys : null,
          disableAchievements: typeof disableAchievements === 'boolean' ? disableAchievements : null,
          playtimeSeconds: Math.max(0, Math.floor(Number(playtimeSeconds) || 0)),
          playtimeSessions: Math.max(0, Math.floor(Number(playtimeSessions) || 0)),
          lastSessionSeconds: Math.max(0, Math.floor(Number(lastSessionSeconds) || 0))
        };

        this.store.saveProfileMeta(profile);

        if (!config.selectedProfileId) {
          this.store.updateConfig({ selectedProfileId: id });
        }

        this.logger.info('PROFILE_CREATED', `Perfil "${cleanName}" criado no AppData.`, {
          profileId: id,
          sourceMode,
          originalSourceDir: resolvedSource,
          fileCount: copiedScan.fileCount,
          totalBytes: copiedScan.totalBytes
        });

        return {
          profile,
          copiedFiles: copiedScan.fileCount,
          copiedBytes: copiedScan.totalBytes,
          formattedSize: formatBytes(copiedScan.totalBytes)
        };
      } catch (err) {
        // Limpa pasta parcial se algo falhou na criação
        try {
          if (fs.existsSync(profileRoot)) {
            fs.rmSync(profileRoot, { recursive: true, force: true });
          }
        } catch {
          // ignore cleanup error
        }
        const appErr = translateSystemError(err, `criar o perfil "${cleanName}"`);
        this.logger.error('PROFILE_CREATE_FAILED', appErr.message, appErr.toJSON().error);
        throw appErr;
      }
    });
  }

  /**
   * Atualiza metadados de um perfil existente.
   */
  updateProfile(profileId, { name, description, color, disableTrueKeys, disableAchievements, playtimeSeconds }) {
    const profile = this.store.requireProfile(profileId);
    const next = { ...profile };

    if (name !== undefined) {
      const cleanName = String(name).trim();
      if (!cleanName || cleanName.length > 60) {
        throw new AppError({
          code: 'ERR_INVALID_PROFILE_NAME',
          title: 'Nome do perfil inválido',
          message: 'O nome deve ter entre 1 e 60 caracteres.',
          suggestion: 'Corrija o nome e tente salvar novamente.'
        });
      }
      const conflict = this.store.listProfilesRaw().find(
        (p) => p.id !== profileId && p.name.toLowerCase() === cleanName.toLowerCase()
      );
      if (conflict) {
        throw new AppError({
          code: 'ERR_DUPLICATE_PROFILE',
          title: 'Nome já utilizado',
          message: `Outro perfil já se chama "${conflict.name}".`,
          suggestion: 'Escolha um nome diferente.'
        });
      }
      next.name = cleanName;
    }

    if (description !== undefined) {
      next.description = String(description).trim();
    }
    if (color !== undefined && color) {
      next.color = color;
    }
    let touchedTrueKeys = null;
    if (disableTrueKeys === null) {
      next.disableTrueKeys = null;
    } else if (typeof disableTrueKeys === 'boolean') {
      next.disableTrueKeys = disableTrueKeys;
      touchedTrueKeys = disableTrueKeys;
    }
    let touchedAchievements = null;
    if (disableAchievements === null) {
      next.disableAchievements = null;
    } else if (typeof disableAchievements === 'boolean') {
      next.disableAchievements = disableAchievements;
      touchedAchievements = disableAchievements;
    }
    if (playtimeSeconds !== undefined && playtimeSeconds !== null && Number.isFinite(Number(playtimeSeconds))) {
      next.playtimeSeconds = Math.max(0, Math.floor(Number(playtimeSeconds)));
      if (this.playtimeTracker.trackingProfileId === profileId) {
        this.playtimeTracker.lastFlushedAtMs = Date.now();
      }
    }
    next.updatedAt = new Date().toISOString();

    this.store.saveProfileMeta(next);
    if (touchedTrueKeys !== null || touchedAchievements !== null) {
      const cfg = this.store.getConfig();
      if (Array.isArray(cfg.launchers) && cfg.launchers.length > 0) {
        this.syncSelectedLauncherToTopLevel(cfg);
      }
      if (cfg.selectedProfileId === profileId) {
        if (touchedTrueKeys !== null) {
          try {
            this.applyTrueKeysPreference(cfg, touchedTrueKeys, { ignoreRunningCheck: false, failIfRunning: false });
          } catch { /* ignore */ }
        }
        if (touchedAchievements !== null) {
          try {
            this.applyAchievementsPreference(cfg, touchedAchievements, { ignoreRunningCheck: false, failIfRunning: false });
          } catch { /* ignore */ }
        }
      }
    }
    this.logger.info('PROFILE_UPDATED', `Perfil "${next.name}" atualizado.`, { profileId });
    return next;
  }

  /**
   * Clona um perfil existente (útil para testar mods ou escolhas diferentes).
   */
  async duplicateProfile(profileId, newName) {
    const sourceProfile = this.store.requireProfile(profileId);
    const sourceSaveDir = this.store.getProfileSaveDir(profileId);
    const targetName = (newName && String(newName).trim()) || `${sourceProfile.name} (Cópia)`;
    const created = await this.createProfile({
      name: targetName,
      description: sourceProfile.description ? `Cópia de ${sourceProfile.name} — ${sourceProfile.description}` : `Clonado de ${sourceProfile.name}`,
      sourceMode: 'import',
      sourceDir: sourceSaveDir,
      disableTrueKeys: typeof sourceProfile.disableTrueKeys === 'boolean' ? sourceProfile.disableTrueKeys : null,
      disableAchievements: typeof sourceProfile.disableAchievements === 'boolean' ? sourceProfile.disableAchievements : null,
      playtimeSeconds: Math.max(0, Math.floor(Number(sourceProfile.playtimeSeconds) || 0)),
      playtimeSessions: Math.max(0, Math.floor(Number(sourceProfile.playtimeSessions) || 0)),
      lastSessionSeconds: Math.max(0, Math.floor(Number(sourceProfile.lastSessionSeconds) || 0))
    });
    const srcAch = this.store.getProfileAchievementsDir(profileId);
    if (created?.profile?.id && fs.existsSync(srcAch)) {
      try {
        copyMissingRecursive(srcAch, this.store.getProfileAchievementsDir(created.profile.id));
      } catch { /* ignore */ }
    }
    return created;
  }

  /**
   * Exporta um perfil completo (save + achievements + metadados) em um único arquivo .zip compartilhável.
   */
  async exportProfileZip(profileId, destZipPath) {
    return this.withLock('exportar perfil em .zip', async () => {
      if (!destZipPath || !String(destZipPath).trim()) {
        throw new AppError({
          code: 'ERR_INVALID_DEST_PATH',
          title: 'Caminho de destino inválido',
          message: 'Informe onde salvar o arquivo .zip do perfil.',
          statusCode: 400
        });
      }
      const profile = this.store.requireProfile(profileId);
      const profileSaveDir = this.store.getProfileSaveDir(profile.id);
      const profileAchDir = this.store.getProfileAchievementsDir(profile.id);
      const cfg = this.store.getConfig();
      if (Array.isArray(cfg.launchers) && cfg.launchers.length > 0) {
        this.syncSelectedLauncherToTopLevel(cfg);
      }

      const stagingDir = path.join(
        this.store.dataDir,
        `.tmp-export-${slugify(profile.name)}-${crypto.randomBytes(3).toString('hex')}`
      );
      try {
        const stagingSaveDir = path.join(stagingDir, 'save');
        fs.mkdirSync(stagingSaveDir, { recursive: true });
        let saveScan = { fileCount: 0, totalBytes: 0 };
        if (fs.existsSync(profileSaveDir)) {
          saveScan = copyDirectoryVerified(profileSaveDir, stagingSaveDir, {
            ignoreMarker: true,
            context: `preparar save de "${profile.name}" para exportação`
          });
        }

        // Resolve pasta de achievements (fallback para pasta ativa se necessário)
        let achSourceDir = null;
        if (fs.existsSync(profileAchDir)) {
          achSourceDir = profileAchDir;
        }
        const gameSaveStatus = this.inspectGameSaveStatus(cfg);
        const isActive =
          gameSaveStatus.linkedProfileId === profile.id ||
          (gameSaveStatus.type !== 'junction' && cfg.activeProfileId === profile.id);
        if (isActive && (!achSourceDir || !fs.existsSync(path.join(achSourceDir, ACHIEVEMENTS_PROGRESS_FILE)))) {
          const mdir = resolveMeritlineAchievementsDir();
          const gdir = resolveGameAchievementsDir(cfg.gameSaveDir);
          if (mdir && fs.existsSync(path.join(mdir, ACHIEVEMENTS_PROGRESS_FILE))) {
            achSourceDir = mdir;
          } else if (gdir && fs.existsSync(path.join(gdir, ACHIEVEMENTS_PROGRESS_FILE))) {
            achSourceDir = gdir;
          }
        }

        let achFilesCopied = 0;
        let achStats = { unlocked: 0, total: ACHIEVEMENTS_TOTAL };
        if (achSourceDir) {
          const stagingAchDir = path.join(stagingDir, 'achievements');
          achFilesCopied = copyAchievementsForShare(achSourceDir, stagingAchDir);
          if (achFilesCopied === 0) {
            try { fs.rmSync(stagingAchDir, { recursive: true, force: true }); } catch { /* ignore */ }
          } else {
            achStats = countAchievementsProgress(stagingAchDir);
          }
        }

        const manifest = {
          format: 'gtavi-saveswitcher-profile',
          version: 1,
          exportedAt: new Date().toISOString(),
          appVersion: APP_VERSION,
          profile: {
            name: profile.name,
            description: profile.description || '',
            color: profile.color || PROFILE_COLORS[0],
            disableTrueKeys: typeof profile.disableTrueKeys === 'boolean' ? profile.disableTrueKeys : null,
            disableAchievements: typeof profile.disableAchievements === 'boolean' ? profile.disableAchievements : null,
            playtimeSeconds: Math.max(0, Math.floor(Number(profile.playtimeSeconds) || 0)),
            playtimeSessions: Math.max(0, Math.floor(Number(profile.playtimeSessions) || 0)),
            lastSessionSeconds: Math.max(0, Math.floor(Number(profile.lastSessionSeconds) || 0))
          },
          saveFileCount: saveScan.fileCount,
          saveTotalBytes: saveScan.totalBytes,
          includesAchievements: achFilesCopied > 0,
          achievementsUnlocked: achStats.unlocked,
          achievementsTotal: achStats.total
        };
        writeJsonAtomic(path.join(stagingDir, 'profile.json'), manifest);

        const finalZipPath = createZipFromDir(stagingDir, String(destZipPath).trim());
        const zipSizeBytes = fs.existsSync(finalZipPath) ? fs.statSync(finalZipPath).size : 0;

        this.logger.info('PROFILE_EXPORTED', `Perfil "${profile.name}" exportado em .zip.`, {
          profileId: profile.id,
          zipPath: finalZipPath,
          zipSizeBytes,
          saveFiles: saveScan.fileCount,
          includesAchievements: achFilesCopied > 0
        });

        return {
          zipPath: finalZipPath,
          zipSizeBytes,
          formattedZipSize: formatBytes(zipSizeBytes),
          profileId: profile.id,
          profileName: profile.name,
          saveFiles: saveScan.fileCount,
          includesAchievements: achFilesCopied > 0,
          achievementsUnlocked: achStats.unlocked,
          achievementsTotal: achStats.total
        };
      } finally {
        try {
          if (fs.existsSync(stagingDir)) {
            fs.rmSync(stagingDir, { recursive: true, force: true });
          }
        } catch { /* ignore */ }
      }
    });
  }

  /**
   * Importa um perfil a partir de um arquivo .zip (exportado pelo SaveSwitcher ou save compactado avulso).
   */
  async importProfileZip(zipPath, options = {}) {
    return this.withLock('importar perfil de .zip', async () => {
      if (!zipPath || !String(zipPath).trim()) {
        throw new AppError({
          code: 'ERR_ZIP_NOT_FOUND',
          title: 'Arquivo .zip não informado',
          message: 'Selecione um arquivo .zip válido para importar.',
          statusCode: 400
        });
      }
      const resolvedZip = path.resolve(String(zipPath).trim());
      if (!fs.existsSync(resolvedZip) || !fs.statSync(resolvedZip).isFile()) {
        throw new AppError({
          code: 'ERR_ZIP_NOT_FOUND',
          title: 'Arquivo .zip não encontrado',
          message: `O arquivo "${resolvedZip}" não existe.`,
          statusCode: 404
        });
      }

      const stagingDir = path.join(
        this.store.dataDir,
        `.tmp-import-${crypto.randomBytes(4).toString('hex')}`
      );
      let createdProfileRoot = null;
      try {
        extractZipSafe(resolvedZip, stagingDir);

        // Desembrulha pasta raiz única se alguém recompactou uma pasta
        let contentRoot = stagingDir;
        if (!fs.existsSync(path.join(contentRoot, 'profile.json'))) {
          const topEntries = fs.readdirSync(contentRoot, { withFileTypes: true })
            .filter((e) => !e.name.startsWith('__MACOSX'));
          if (topEntries.length === 1 && topEntries[0].isDirectory()) {
            const inner = path.join(contentRoot, topEntries[0].name);
            if (fs.existsSync(path.join(inner, 'profile.json'))) {
              contentRoot = inner;
            }
          }
        }

        const manifestPath = path.join(contentRoot, 'profile.json');
        const manifest = fs.existsSync(manifestPath) ? readJsonSafe(manifestPath, null) : null;
        const isPackage = Boolean(manifest && manifest.format === 'gtavi-saveswitcher-profile' && manifest.profile);

        const fallbackBase = path.basename(resolvedZip, path.extname(resolvedZip))
          .replace(/-gtavi-profile$/i, '')
          .trim() || 'Perfil Importado';

        let desiredName = String(
          options.name || (isPackage ? manifest.profile.name : fallbackBase) || 'Perfil Importado'
        ).trim().slice(0, 60);
        if (!desiredName) desiredName = 'Perfil Importado';

        const existing = this.store.listProfilesRaw();
        let finalName = desiredName;
        if (existing.some((p) => p.name.toLowerCase() === finalName.toLowerCase())) {
          let idx = 1;
          while (true) {
            const suffix = idx === 1 ? ' (Importado)' : ` (Importado ${idx})`;
            const maxBase = Math.max(1, 60 - suffix.length);
            const cand = `${desiredName.slice(0, maxBase).trim()}${suffix}`;
            if (!existing.some((p) => p.name.toLowerCase() === cand.toLowerCase())) {
              finalName = cand;
              break;
            }
            idx += 1;
          }
        }

        let saveSourceDir = null;
        let achSourceDir = null;
        if (isPackage) {
          const pkgSave = path.join(contentRoot, 'save');
          if (fs.existsSync(pkgSave) && fs.statSync(pkgSave).isDirectory()) {
            saveSourceDir = pkgSave;
          }
          const pkgAch = path.join(contentRoot, 'achievements');
          if (fs.existsSync(pkgAch) && fs.statSync(pkgAch).isDirectory()) {
            achSourceDir = pkgAch;
          }
        } else {
          const unwrapped = (() => {
            const top = fs.readdirSync(contentRoot, { withFileTypes: true })
              .filter((e) => !e.name.startsWith('__MACOSX'));
            if (top.length === 1 && top[0].isDirectory() && top[0].name !== '0009000000000001') {
              return path.join(contentRoot, top[0].name);
            }
            return contentRoot;
          })();
          saveSourceDir = resolveSmartSaveRoot(unwrapped);
          const looseAch = path.join(unwrapped, 'achievements');
          if (fs.existsSync(looseAch) && fs.statSync(looseAch).isDirectory()) {
            achSourceDir = looseAch;
          }
        }

        const id = `${slugify(finalName)}-${crypto.randomBytes(3).toString('hex')}`;
        createdProfileRoot = this.store.getProfileRoot(id);
        const profileSaveDir = this.store.getProfileSaveDir(id);
        fs.mkdirSync(profileSaveDir, { recursive: true });

        let copiedScan = { fileCount: 0, totalBytes: 0 };
        if (saveSourceDir && fs.existsSync(saveSourceDir)) {
          copiedScan = copyDirectoryVerified(saveSourceDir, profileSaveDir, {
            ignoreMarker: true,
            context: `importar save do pacote "${path.basename(resolvedZip)}"`
          });
        }

        let importedAchFiles = 0;
        let achStats = { unlocked: 0, total: ACHIEVEMENTS_TOTAL };
        if (achSourceDir && fs.existsSync(achSourceDir)) {
          const profileAchDir = this.store.getProfileAchievementsDir(id);
          importedAchFiles = copyAchievementsForShare(achSourceDir, profileAchDir);
          if (importedAchFiles > 0) {
            achStats = countAchievementsProgress(profileAchDir);
          }
        }

        const now = new Date().toISOString();
        const profile = {
          id,
          name: finalName,
          description: isPackage
            ? String(manifest.profile.description || '').trim()
            : `Importado de ${path.basename(resolvedZip)}`,
          color: (isPackage && manifest.profile.color) || PROFILE_COLORS[existing.length % PROFILE_COLORS.length],
          sourceMode: 'import_zip',
          originalSourceDir: resolvedZip,
          createdAt: now,
          updatedAt: now,
          lastUsedAt: null,
          disableTrueKeys: isPackage && typeof manifest.profile.disableTrueKeys === 'boolean'
            ? manifest.profile.disableTrueKeys
            : null,
          disableAchievements: isPackage && typeof manifest.profile.disableAchievements === 'boolean'
            ? manifest.profile.disableAchievements
            : null,
          playtimeSeconds: isPackage ? Math.max(0, Math.floor(Number(manifest.profile.playtimeSeconds) || 0)) : 0,
          playtimeSessions: isPackage ? Math.max(0, Math.floor(Number(manifest.profile.playtimeSessions) || 0)) : 0,
          lastSessionSeconds: isPackage ? Math.max(0, Math.floor(Number(manifest.profile.lastSessionSeconds) || 0)) : 0
        };
        this.store.saveProfileMeta(profile);
        this.store.updateConfig({ selectedProfileId: id });
        createdProfileRoot = null; // Sucesso, não limpar

        this.logger.info('PROFILE_IMPORTED', `Perfil "${finalName}" importado de .zip.`, {
          profileId: id,
          zipPath: resolvedZip,
          fileCount: copiedScan.fileCount,
          importedAchievements: importedAchFiles > 0,
          achievementsUnlocked: achStats.unlocked
        });

        return {
          profile,
          copiedFiles: copiedScan.fileCount,
          copiedBytes: copiedScan.totalBytes,
          formattedSize: formatBytes(copiedScan.totalBytes),
          importedAchievements: importedAchFiles > 0,
          achievementsUnlocked: achStats.unlocked,
          achievementsTotal: achStats.total,
          fromPackage: isPackage
        };
      } catch (err) {
        if (createdProfileRoot && fs.existsSync(createdProfileRoot)) {
          try { fs.rmSync(createdProfileRoot, { recursive: true, force: true }); } catch { /* ignore */ }
        }
        throw translateSystemError(err, 'importar perfil de arquivo .zip');
      } finally {
        try {
          if (fs.existsSync(stagingDir)) {
            fs.rmSync(stagingDir, { recursive: true, force: true });
          }
        } catch { /* ignore */ }
      }
    });
  }

  /**
   * Exclui um perfil com segurança: faz backup automático antes e desvincula Junction se estiver ativo.
   */
  async deleteProfile(profileId) {
    return this.withLock('excluir perfil', async () => {
      const profile = this.store.requireProfile(profileId);
      const profileRoot = this.store.getProfileRoot(profileId);
      const profileSaveDir = this.store.getProfileSaveDir(profileId);
      const config = this.store.getConfig();

      // Checa se está bloqueado
      const lockCheck = checkDirectoryWritableAndUnlocked(profileSaveDir);
      if (!lockCheck.ok) {
        throw new AppError({
          code: 'ERR_FILE_LOCKED',
          title: 'Perfil em uso no momento',
          message: `Não é possível excluir "${profile.name}" porque há arquivos travados (${lockCheck.lockedFiles[0].path}).`,
          suggestion: 'Feche o GTA VI e o launcher antes de excluir este perfil.'
        });
      }

      // Sempre cria backup de segurança antes de excluir (se houver arquivos)
      let safetyBackup = null;
      const scan = scanDirectory(profileSaveDir, { ignoreMarker: true });
      if (scan.fileCount > 0) {
        safetyBackup = this.createBackupInternal({
          sourceDir: profileSaveDir,
          reason: 'PRE_DELETE',
          profileId: profile.id,
          profileName: profile.name,
          manual: true,
          note: `Backup automático antes de excluir o perfil "${profile.name}"`
        });
      }

      // Se alguma pasta de save configurada (global ou de qualquer launcher) for um Junction apontando para este perfil, remove APENAS o link primeiro
      const saveDirsToCheck = [];
      if (config.gameSaveDir) saveDirsToCheck.push(config.gameSaveDir);
      for (const l of (config.launchers || [])) {
        if (l.gameSaveDir && !saveDirsToCheck.some((d) => normalizeWinPath(d) === normalizeWinPath(l.gameSaveDir))) {
          saveDirsToCheck.push(l.gameSaveDir);
        }
      }
      const profileAchDir = this.store.getProfileAchievementsDir(profileId);
      for (const dirStr of saveDirsToCheck) {
        const gameInfo = inspectPath(dirStr);
        if (gameInfo.type === 'junction' && gameInfo.target &&
            normalizeWinPath(gameInfo.target) === normalizeWinPath(profileSaveDir)) {
          removeJunctionOnly(dirStr);
        }
        const gameAchDir = resolveGameAchievementsDir(dirStr);
        if (gameAchDir) {
          const achInfo = inspectPath(gameAchDir);
          if (achInfo.type === 'junction' && achInfo.target &&
              normalizeWinPath(achInfo.target) === normalizeWinPath(profileAchDir)) {
            try { removeJunctionOnly(gameAchDir); } catch { /* ignore */ }
          }
        }
      }

      const meritAchDir = resolveMeritlineAchievementsDir();
      if (meritAchDir) {
        const meritInfo = inspectPath(meritAchDir);
        if (meritInfo.type === 'junction' && meritInfo.target &&
            normalizeWinPath(meritInfo.target) === normalizeWinPath(profileAchDir)) {
          try { removeJunctionOnly(meritAchDir); } catch { /* ignore */ }
        }
      }

      removeRealDirectory(profileRoot);

      const nextCfg = this.store.getConfig();
      let changed = false;
      if (nextCfg.activeProfileId === profileId) {
        nextCfg.activeProfileId = null;
        nextCfg.activeSession = null;
        changed = true;
      }
      if (Array.isArray(nextCfg.launchers)) {
        for (const l of nextCfg.launchers) {
          if (l.activeProfileId === profileId) {
            l.activeProfileId = null;
            l.activeSession = null;
            changed = true;
          }
        }
      }
      if (nextCfg.selectedProfileId === profileId) {
        const remaining = this.store.listProfilesRaw();
        nextCfg.selectedProfileId = remaining.length > 0 ? remaining[0].id : null;
        changed = true;
      }
      if (changed) {
        this.store.saveConfig(nextCfg);
      }

      this.logger.info('PROFILE_DELETED', `Perfil "${profile.name}" excluído.`, {
        profileId,
        safetyBackupId: safetyBackup ? safetyBackup.id : null
      });

      return { deletedProfile: profile, safetyBackup };
    });
  }

  /**
   * Cria backup completo de uma pasta de save dentro de %APPDATA%\GTAVISaveSwitcher\backups.
   */
  createBackupInternal({ sourceDir, reason = 'MANUAL', profileId = null, profileName = 'Pasta do Jogo', manual = false, note = '' }) {
    if (!sourceDir || !fs.existsSync(sourceDir)) {
      throw new AppError({
        code: 'ERR_PATH_NOT_FOUND',
        title: 'Pasta para backup não encontrada',
        message: `Não foi possível fazer backup porque "${sourceDir}" não existe.`,
        suggestion: 'Verifique se a pasta de origem está acessível.'
      });
    }

    const scan = scanDirectory(sourceDir, { ignoreMarker: true });
    const now = new Date();
    const stamp = now.toISOString().replace(/[:.]/g, '-').replace('T', '_').slice(0, 19);
    const id = `${stamp}_${reason.toLowerCase()}_${slugify(profileName)}_${crypto.randomBytes(2).toString('hex')}`;
    const backupRoot = this.store.getBackupRoot(id);
    const backupSaveDir = this.store.getBackupSaveDir(id);

    try {
      fs.mkdirSync(backupSaveDir, { recursive: true });
      if (scan.fileCount > 0) {
        copyDirectoryVerified(sourceDir, backupSaveDir, {
          ignoreMarker: true,
          context: `criar backup (${reason}) de "${profileName}"`
        });
      }

      const meta = {
        id,
        createdAt: now.toISOString(),
        reason,
        manual: Boolean(manual),
        profileId,
        profileName,
        note: note || this.describeBackupReason(reason, profileName),
        sourceDir,
        fileCount: scan.fileCount,
        totalBytes: scan.totalBytes,
        latestFileMtimeIso: scan.latestMtimeIso
      };

      writeJsonAtomic(this.store.getBackupMetaPath(id), meta);

      if (!manual) {
        this.pruneAutoBackups();
      }

      this.logger.info('BACKUP_CREATED', `Backup criado: ${meta.note}`, {
        backupId: id,
        fileCount: meta.fileCount,
        totalBytes: meta.totalBytes
      });

      return meta;
    } catch (err) {
      try {
        if (fs.existsSync(backupRoot)) {
          fs.rmSync(backupRoot, { recursive: true, force: true });
        }
      } catch {
        // ignore
      }
      throw translateSystemError(err, `criar backup de "${profileName}"`);
    }
  }

  describeBackupReason(reason, profileName) {
    const map = {
      MANUAL: `Backup manual de "${profileName}"`,
      PRE_PLAY: `Backup automático antes de jogar ("${profileName}")`,
      PRE_SWITCH: `Backup automático antes de trocar de perfil ("${profileName}")`,
      PRE_SYNC: `Backup do estado anterior antes de sincronizar ("${profileName}")`,
      PRE_JUNCTION: `Backup de segurança da pasta real antes de ativar Junction`,
      PRE_DELETE: `Backup de segurança antes de excluir "${profileName}"`,
      PRE_RESTORE: `Backup de segurança antes de restaurar outro backup`,
      POST_SESSION: `Backup pós-sessão de "${profileName}"`
    };
    return map[reason] || `Backup (${reason}) de "${profileName}"`;
  }

  /**
   * Mantém apenas os últimos `maxAutoBackups` backups automáticos (nunca remove backups manuais).
   */
  pruneAutoBackups() {
    const config = this.store.getConfig();
    const maxKeep = Math.max(3, Number(config.maxAutoBackups) || 25);
    const autoBackups = this.store.listBackupsRaw().filter((b) => !b.manual);
    if (autoBackups.length <= maxKeep) return;

    const toDelete = autoBackups.slice(maxKeep);
    for (const old of toDelete) {
      try {
        removeRealDirectory(this.store.getBackupRoot(old.id));
        this.logger.info('BACKUP_PRUNED', `Backup automático antigo removido por retenção: ${old.id}`);
      } catch {
        // Falha ao limpar backup velho não deve interromper o fluxo principal
      }
    }
  }

  /**
   * Cria backup manual sob demanda (de um perfil específico ou da pasta atual do jogo).
   */
  async createManualBackup({ target = 'profile', profileId = null, note = '' }) {
    return this.withLock('criar backup manual', async () => {
      const config = this.store.getConfig();
      if (target === 'game_dir') {
        if (!config.gameSaveDir || !fs.existsSync(config.gameSaveDir)) {
          throw new AppError({
            code: 'ERR_PATH_NOT_FOUND',
            title: 'Pasta do save do jogo indisponível',
            message: 'A pasta de save do jogo não está configurada ou não existe ainda.',
            suggestion: 'Configure a pasta do save do jogo primeiro.'
          });
        }
        return this.createBackupInternal({
          sourceDir: config.gameSaveDir,
          reason: 'MANUAL',
          profileId: config.activeProfileId,
          profileName: 'Pasta Atual do Jogo',
          manual: true,
          note: note || 'Backup manual da pasta atual do jogo'
        });
      }

      const profile = this.store.requireProfile(profileId || config.selectedProfileId);
      return this.createBackupInternal({
        sourceDir: this.store.getProfileSaveDir(profile.id),
        reason: 'MANUAL',
        profileId: profile.id,
        profileName: profile.name,
        manual: true,
        note: note || `Backup manual do perfil "${profile.name}"`
      });
    });
  }

  /**
   * Restaura um backup com segurança (cria backup prévio + staging com rollback).
   */
  async restoreBackup(backupId, { targetMode = 'original_profile', newProfileName = '' } = {}) {
    return this.withLock('restaurar backup', async () => {
      const backup = this.store.requireBackup(backupId);
      const backupSaveDir = this.store.getBackupSaveDir(backupId);
      if (!fs.existsSync(backupSaveDir)) {
        throw new AppError({
          code: 'ERR_BACKUP_CORRUPT',
          title: 'Arquivos do backup ausentes',
          message: `A pasta de arquivos do backup "${backupId}" não foi encontrada.`,
          suggestion: 'Verifique se os arquivos não foram apagados manualmente da pasta backups.'
        });
      }

      if (targetMode === 'new_profile') {
        const name = (newProfileName && newProfileName.trim()) ||
          `Restaurado - ${backup.profileName} (${backup.createdAt.slice(0, 10)})`;
        // Cria diretamente sem reentrar no lock
        const id = `${slugify(name)}-${crypto.randomBytes(3).toString('hex')}`;
        const destSaveDir = this.store.getProfileSaveDir(id);
        fs.mkdirSync(destSaveDir, { recursive: true });
        copyDirectoryVerified(backupSaveDir, destSaveDir, {
          ignoreMarker: true,
          context: `restaurar backup como novo perfil "${name}"`
        });
        const now = new Date().toISOString();
        const profile = {
          id,
          name,
          description: `Restaurado do backup ${backup.id} (${backup.note})`,
          color: PROFILE_COLORS[0],
          sourceMode: 'backup_restore',
          originalSourceDir: backupSaveDir,
          createdAt: now,
          updatedAt: now,
          lastUsedAt: null,
          disableTrueKeys: null
        };
        this.store.saveProfileMeta(profile);
        this.logger.info('BACKUP_RESTORED_NEW_PROFILE', `Backup restaurado como novo perfil "${name}".`, {
          backupId,
          profileId: id
        });
        return { mode: 'new_profile', profile };
      }

      if (targetMode === 'original_profile') {
        const profile = this.store.requireProfile(backup.profileId);
        const destSaveDir = this.store.getProfileSaveDir(profile.id);
        const lockCheck = checkDirectoryWritableAndUnlocked(destSaveDir);
        if (!lockCheck.ok) {
          throw new AppError({
            code: 'ERR_FILE_LOCKED',
            title: 'Perfil em uso no momento',
            message: `Um arquivo do perfil "${profile.name}" está em uso (${lockCheck.lockedFiles[0].path}).`,
            suggestion: 'Feche o GTA VI e o launcher antes de restaurar o backup.'
          });
        }

        let safetyBackup = null;
        if (scanDirectory(destSaveDir, { ignoreMarker: true }).fileCount > 0) {
          safetyBackup = this.createBackupInternal({
            sourceDir: destSaveDir,
            reason: 'PRE_RESTORE',
            profileId: profile.id,
            profileName: profile.name,
            manual: true,
            note: `Backup de segurança de "${profile.name}" antes de restaurar ${backup.id}`
          });
        }

        this.replaceDirectoryWithRollback(backupSaveDir, destSaveDir, {
          context: `restaurar backup para o perfil "${profile.name}"`
        });

        // Se estamos em modo Cópia e esse perfil está ativo, atualiza a sessão caso usuário sincronize
        this.logger.info('BACKUP_RESTORED_PROFILE', `Backup ${backupId} restaurado para "${profile.name}".`, {
          backupId,
          profileId: profile.id,
          safetyBackupId: safetyBackup ? safetyBackup.id : null
        });
        return { mode: 'original_profile', profile, safetyBackup };
      }

      if (targetMode === 'game_dir') {
        const config = this.store.getConfig();
        const gameSaveDir = assertSafeGameSavePath(config.gameSaveDir, this.store.dataDir);
        const info = inspectPath(gameSaveDir);

        // Se for junction, restaura dentro do alvo real do junction (mantendo o junction intacto!)
        const actualTarget = info.type === 'junction' && info.target ? info.target : gameSaveDir;

        const lockCheck = checkDirectoryWritableAndUnlocked(actualTarget);
        if (!lockCheck.ok) {
          throw new AppError({
            code: 'ERR_FILE_LOCKED',
            title: 'Pasta de save do jogo em uso',
            message: `Um arquivo na pasta de save do jogo está bloqueado (${lockCheck.lockedFiles[0].path}).`,
            suggestion: 'Feche o jogo e o launcher antes de restaurar.'
          });
        }

        let safetyBackup = null;
        if (fs.existsSync(actualTarget) && scanDirectory(actualTarget, { ignoreMarker: true }).fileCount > 0) {
          safetyBackup = this.createBackupInternal({
            sourceDir: actualTarget,
            reason: 'PRE_RESTORE',
            profileId: config.activeProfileId,
            profileName: 'Pasta do Jogo',
            manual: true,
            note: `Backup da pasta do jogo antes de restaurar ${backup.id}`
          });
        }

        this.replaceDirectoryWithRollback(backupSaveDir, actualTarget, {
          context: 'restaurar backup diretamente na pasta do jogo'
        });

        this.logger.info('BACKUP_RESTORED_GAME_DIR', `Backup ${backupId} restaurado na pasta do jogo.`, {
          backupId,
          actualTarget,
          safetyBackupId: safetyBackup ? safetyBackup.id : null
        });
        return { mode: 'game_dir', actualTarget, safetyBackup };
      }

      throw new AppError({
        code: 'ERR_INVALID_RESTORE_MODE',
        title: 'Destino de restauração inválido',
        message: `Modo de restauração desconhecido: "${targetMode}".`,
        suggestion: 'Escolha restaurar para o perfil original, como novo perfil ou para a pasta do jogo.'
      });
    });
  }

  deleteBackup(backupId) {
    const backup = this.store.requireBackup(backupId);
    removeRealDirectory(this.store.getBackupRoot(backupId));
    this.logger.info('BACKUP_DELETED', `Backup ${backupId} removido pelo usuário.`);
    return backup;
  }

  /**
   * Substitui o conteúdo de `targetDir` pelo conteúdo de `sourceDir` usando pasta staging
   * e ROLLBACK AUTOMÁTICO caso algo falhe durante a troca!
   */
  replaceDirectoryWithRollback(sourceDir, targetDir, { context = 'substituir arquivos de save', markerData = null } = {}) {
    const resolvedTarget = path.resolve(targetDir);
    const parentDir = path.dirname(resolvedTarget);
    const baseName = path.basename(resolvedTarget);
    const stamp = `${process.pid}_${Date.now()}`;
    const stagingDir = path.join(parentDir, `${baseName}.__staging_${stamp}`);
    const rollbackDir = path.join(parentDir, `${baseName}.__rollback_${stamp}`);

    fs.mkdirSync(parentDir, { recursive: true });

    // 1. Copia verificada para staging (não tocou no destino ainda!)
    try {
      fs.mkdirSync(stagingDir, { recursive: true });
      copyDirectoryVerified(sourceDir, stagingDir, { ignoreMarker: true, context });
      if (markerData) {
        writeJsonAtomic(path.join(stagingDir, INTERNAL_MARKER_FILE), markerData);
      }
    } catch (err) {
      try {
        if (fs.existsSync(stagingDir)) fs.rmSync(stagingDir, { recursive: true, force: true });
      } catch {
        // ignore
      }
      throw err;
    }

    // 2. Troca quase-atômica com rollback garantido
    const targetExists = inspectPath(resolvedTarget).exists;
    let movedOldToRollback = false;

    try {
      if (targetExists) {
        fs.renameSync(resolvedTarget, rollbackDir);
        movedOldToRollback = true;
      }
      fs.renameSync(stagingDir, resolvedTarget);
    } catch (swapErr) {
      // ROLLBACK!
      let rollbackStatus = 'NONE_NEEDED';
      if (movedOldToRollback && fs.existsSync(rollbackDir) && !fs.existsSync(resolvedTarget)) {
        try {
          fs.renameSync(rollbackDir, resolvedTarget);
          rollbackStatus = 'RESTORED';
        } catch (rbErr) {
          rollbackStatus = `FAILED_ROLLBACK_AT:${rollbackDir}`;
          this.logger.error('ROLLBACK_FAILED', 'Falha crítica ao desfazer troca!', {
            rollbackDir,
            error: rbErr.message
          });
        }
      }
      try {
        if (fs.existsSync(stagingDir)) fs.rmSync(stagingDir, { recursive: true, force: true });
      } catch {
        // ignore
      }

      const translated = translateSystemError(swapErr, context, { targetDir: resolvedTarget });
      translated.rollbackStatus = rollbackStatus;
      if (rollbackStatus === 'RESTORED') {
        translated.message += ' Felizmente o rollback automático restaurou sua pasta original intacta.';
      } else if (rollbackStatus.startsWith('FAILED_ROLLBACK_AT:')) {
        translated.message += ` ATENÇÃO: seus arquivos originais ficaram salvos com segurança em "${rollbackDir}".`;
      }
      throw translated;
    }

    // 3. Limpa a pasta temporária de rollback após sucesso confirmado
    if (movedOldToRollback && fs.existsSync(rollbackDir)) {
      try {
        fs.rmSync(rollbackDir, { recursive: true, force: true });
      } catch {
        this.logger.warn('ROLLBACK_CLEANUP_WARN', `Não foi possível remover pasta temporária "${rollbackDir}", mas a troca foi concluída.`);
      }
    }
  }

  /**
   * Analisa se é seguro trocar/aplicar `targetProfileId` diretamente ou se o usuário
   * precisa confirmar alguma ação (ex: pasta real encontrada em modo Junction, ou
   * arquivos modificados na pasta do jogo em modo Cópia).
   */
  analyzePreflight(targetProfileId) {
    const config = this.store.getConfig();
    const targetProfile = this.store.requireProfile(targetProfileId);
    const gameSaveDir = assertSafeGameSavePath(config.gameSaveDir, this.store.dataDir);
    const pathInfo = inspectPath(gameSaveDir);

    if (pathInfo.type === 'file') {
      throw new AppError({
        code: 'ERR_GAME_PATH_IS_FILE',
        title: 'O caminho de save aponta para um arquivo',
        message: `"${gameSaveDir}" é um arquivo, não uma pasta.`,
        suggestion: 'Corrija o caminho da pasta de saves nas Configurações.'
      });
    }

    const lastProfile = config.activeProfileId ? this.store.getProfileRaw(config.activeProfileId) : null;

    // --- MODO JUNCTION ---
    if (config.switchMode === 'junction') {
      if (pathInfo.type === 'directory') {
        const scan = scanDirectory(gameSaveDir, { ignoreMarker: true });
        if (scan.fileCount > 0) {
          const isGameReplaced = Boolean(config.activeSession && config.activeSession.mode === 'junction');
          return {
            requiresConfirmation: true,
            confirmation: {
              reason: isGameReplaced ? 'GAME_REPLACED_JUNCTION' : 'REAL_DIR_IN_JUNCTION_MODE',
              title: isGameReplaced
                ? 'O jogo substituiu o Link Simbólico por uma pasta real!'
                : 'Pasta real com saves encontrada antes de ativar o Link Simbólico',
              description: isGameReplaced
                ? `Detectamos que a pasta de saves do jogo voltou a ser uma pasta comum com ${scan.fileCount} arquivo(s) (${formatBytes(scan.totalBytes)}). Para não perder nada, escolha o que fazer com esses arquivos antes de religar o Junction para "${targetProfile.name}".`
                : `A pasta de saves do jogo já contém ${scan.fileCount} arquivo(s) (${formatBytes(scan.totalBytes)}). Como vamos transformá-la em um Link Simbólico (Junction) apontando para "${targetProfile.name}", escolha como preservar esses arquivos atuais:`,
              gameSaveDir,
              fileCount: scan.fileCount,
              totalBytes: scan.totalBytes,
              formattedSize: formatBytes(scan.totalBytes),
              latestMtimeIso: scan.latestMtimeIso,
              lastProfileId: lastProfile ? lastProfile.id : null,
              lastProfileName: lastProfile ? lastProfile.name : null,
              targetProfileId: targetProfile.id,
              targetProfileName: targetProfile.name,
              options: this.buildConfirmationOptions(lastProfile, targetProfile)
            }
          };
        }
      }
      return { requiresConfirmation: false };
    }

    // --- MODO CÓPIA SEGURA ---
    if (pathInfo.type === 'junction') {
      return {
        requiresConfirmation: true,
        confirmation: {
          reason: 'JUNCTION_IN_COPY_MODE',
          title: 'Converter de Link Simbólico para Modo Cópia',
          description: `A pasta de saves do jogo atualmente é um Link Simbólico (Junction) apontando para "${pathInfo.target || 'outro perfil'}". Vamos remover APENAS o atalho do link (seu perfil original no AppData permanece 100% intacto) e copiar os arquivos de "${targetProfile.name}" para a pasta do jogo.`,
          gameSaveDir,
          targetProfileId: targetProfile.id,
          targetProfileName: targetProfile.name,
          options: [
            {
              id: 'unlink_and_copy',
              label: `Desvincular Junction e copiar "${targetProfile.name}"`,
              description: 'Seguro: não apaga nenhum arquivo do perfil anterior no AppData.',
              recommended: true
            }
          ]
        }
      };
    }

    if (pathInfo.type === 'directory') {
      const currentFp = buildDirectoryFingerprint(gameSaveDir);
      const marker = readJsonSafe(path.join(gameSaveDir, INTERNAL_MARKER_FILE), null);

      if (currentFp.fileCount > 0) {
        // Caso 1: Não existe sessão ativa registrada (save não rastreado na pasta do jogo)
        if (!config.activeSession || !config.activeSession.fingerprint) {
          return {
            requiresConfirmation: true,
            confirmation: {
              reason: 'UNTRACKED_GAME_SAVE',
              title: 'Save existente detectado na pasta do jogo',
              description: `Encontramos ${currentFp.fileCount} arquivo(s) (${formatBytes(currentFp.totalBytes)}) na pasta do jogo que ainda não estavam vinculados a uma sessão do SaveSwitcher. Confirme como deseja preservá-los antes de carregar "${targetProfile.name}":`,
              gameSaveDir,
              fileCount: currentFp.fileCount,
              totalBytes: currentFp.totalBytes,
              formattedSize: formatBytes(currentFp.totalBytes),
              latestMtimeIso: currentFp.latestMtimeIso,
              lastProfileId: null,
              lastProfileName: null,
              targetProfileId: targetProfile.id,
              targetProfileName: targetProfile.name,
              options: this.buildConfirmationOptions(null, targetProfile)
            }
          };
        }

        // Caso 2: Validação de timestamp e integridade contra a última sessão ativa
        const diff = diffFingerprints(config.activeSession.fingerprint, currentFp);
        const markerMismatch = marker && marker.profileId && marker.profileId !== config.activeSession.profileId;
        const switchingToAnother = config.activeSession.profileId !== targetProfile.id;

        if (diff.changed || markerMismatch) {
          const detectedProfile = (marker && marker.profileId && this.store.getProfileRaw(marker.profileId)) || lastProfile;
          return {
            requiresConfirmation: true,
            confirmation: {
              reason: markerMismatch ? 'PROFILE_MARKER_MISMATCH' : 'UNSYNCED_GAME_CHANGES',
              title: markerMismatch
                ? 'Divergência de perfil detectada na pasta do jogo!'
                : 'Alterações detectadas na pasta do jogo (Validação de Timestamp)',
              description: markerMismatch
                ? `O marcador interno da pasta do jogo aponta para "${marker.profileName || marker.profileId}", diferente da última sessão registrada. Confirme para evitar gravar no perfil errado!`
                : switchingToAnother
                  ? `Os arquivos na pasta do jogo foram modificados desde o último Play com "${detectedProfile ? detectedProfile.name : 'perfil anterior'}". Antes de trocar para "${targetProfile.name}", confirme se deseja salvar esse progresso no último perfil utilizado:`
                  : `Os arquivos na pasta do jogo foram modificados desde o último Play com "${detectedProfile ? detectedProfile.name : targetProfile.name}". Deseja atualizar o perfil no AppData com o progresso mais recente antes de continuar?`,
              gameSaveDir,
              diff,
              fileCount: currentFp.fileCount,
              totalBytes: currentFp.totalBytes,
              formattedSize: formatBytes(currentFp.totalBytes),
              latestMtimeIso: currentFp.latestMtimeIso,
              lastProfileId: detectedProfile ? detectedProfile.id : null,
              lastProfileName: detectedProfile ? detectedProfile.name : null,
              targetProfileId: targetProfile.id,
              targetProfileName: targetProfile.name,
              options: this.buildConfirmationOptions(detectedProfile, targetProfile)
            }
          };
        }
      }
    }

    return { requiresConfirmation: false };
  }

  buildConfirmationOptions(lastProfile, targetProfile) {
    const opts = [];
    if (lastProfile) {
      opts.push({
        id: 'sync_to_last_profile',
        label: `Salvar progresso atual no perfil "${lastProfile.name}" (Recomendado)`,
        description: `Faz backup do estado antigo de "${lastProfile.name}", grava os arquivos mais recentes da pasta do jogo nele, e então ativa "${targetProfile.name}".`,
        recommended: true
      });
    }
    opts.push({
      id: 'import_as_new_profile',
      label: 'Salvar pasta atual do jogo como um NOVO perfil',
      description: `Cria um novo perfil no AppData com os arquivos atuais da pasta do jogo e depois ativa "${targetProfile.name}".`,
      recommended: !lastProfile
    });
    opts.push({
      id: 'backup_and_replace',
      label: 'Apenas fazer backup da pasta atual e descartar alterações',
      description: `Cria um backup completo na aba Backups (nada é perdido) e carrega "${targetProfile.name}" sem alterar o perfil anterior.`,
      recommended: false
    });
    return opts;
  }

  /**
   * Verifica e sincroniza a sessão atual ao final da jogatina (com validação de timestamp e confirmação).
   */
  async syncCurrentSession({ confirm = false, targetProfileId = null } = {}) {
    return this.withLock('verificar e sincronizar sessão', async () => {
      const config = this.store.getConfig();
      const gameSaveDir = assertSafeGameSavePath(config.gameSaveDir, this.store.dataDir);
      const pathInfo = inspectPath(gameSaveDir);

      // Se estiver em modo Junction e o link estiver ativo
      if (pathInfo.type === 'junction') {
        const state = this.inspectGameSaveStatus(config);
        const linkedProfile = state.linkedProfileId ? this.store.getProfileRaw(state.linkedProfileId) : null;
        if (!linkedProfile) {
          throw new AppError({
            code: 'ERR_UNKNOWN_JUNCTION_TARGET',
            title: 'Junction aponta para uma pasta desconhecida',
            message: `O link simbólico da pasta do jogo aponta para "${pathInfo.target}", que não pertence a nenhum perfil cadastrado.`,
            suggestion: 'Selecione um perfil e clique em "Aplicar Perfil" ou "Jogar" para corrigir o vínculo.'
          });
        }

        if (!confirm) {
          return {
            mode: 'junction',
            alreadyLive: true,
            needsConfirmation: true,
            profileId: linkedProfile.id,
            profileName: linkedProfile.name,
            fileCount: state.fileCount,
            formattedSize: state.formattedSize,
            latestMtimeIso: state.latestMtimeIso,
            message: `Como você está no modo Link Simbólico (Junction), o progresso já está salvo em tempo real direto no perfil "${linkedProfile.name}" no AppData! Deseja criar um backup pós-sessão agora?`
          };
        }

        const backup = this.createBackupInternal({
          sourceDir: this.store.getProfileSaveDir(linkedProfile.id),
          reason: 'POST_SESSION',
          profileId: linkedProfile.id,
          profileName: linkedProfile.name,
          manual: false
        });
        return {
          mode: 'junction',
          synced: true,
          backup,
          message: `Backup pós-sessão criado para "${linkedProfile.name}" (${backup.fileCount} arquivos).`
        };
      }

      // Modo Cópia (ou pasta real)
      if (!pathInfo.exists || pathInfo.type !== 'directory') {
        throw new AppError({
          code: 'ERR_PATH_NOT_FOUND',
          title: 'Pasta de saves do jogo não encontrada',
          message: `A pasta "${gameSaveDir}" não existe no momento.`,
          suggestion: 'Verifique o caminho nas Configurações.'
        });
      }

      const resolvedProfileId = targetProfileId ||
        (config.activeSession && config.activeSession.profileId) ||
        config.activeProfileId;

      if (!resolvedProfileId) {
        throw new AppError({
          code: 'ERR_NO_ACTIVE_PROFILE',
          title: 'Nenhum perfil ativo para sincronizar',
          message: 'Não sabemos a qual perfil pertencem os arquivos atuais na pasta do jogo.',
          suggestion: 'Use "Novo Perfil -> Copiar da pasta atual do jogo" para salvar esses arquivos com segurança.'
        });
      }

      const profile = this.store.requireProfile(resolvedProfileId);
      const profileSaveDir = this.store.getProfileSaveDir(profile.id);
      const currentFp = buildDirectoryFingerprint(gameSaveDir);
      const profileFp = buildDirectoryFingerprint(profileSaveDir);
      const diff = diffFingerprints(profileFp, currentFp);

      if (!diff.changed) {
        return {
          mode: 'copy',
          synced: false,
          upToDate: true,
          profileId: profile.id,
          profileName: profile.name,
          message: `O perfil "${profile.name}" já está 100% atualizado com a pasta do jogo (nenhuma diferença encontrada).`
        };
      }

      if (!confirm) {
        return {
          mode: 'copy',
          needsConfirmation: true,
          profileId: profile.id,
          profileName: profile.name,
          diff,
          warningOlder: !diff.isNewer && profileFp.latestMtimeMs > currentFp.latestMtimeMs,
          message: `Foram detectadas alterações em ${diff.totalChanged} arquivo(s) na pasta do jogo. Confirma copiar esse progresso para o último perfil utilizado ("${profile.name}")?`
        };
      }

      // Valida locks
      const lockCheck = checkDirectoryWritableAndUnlocked(gameSaveDir);
      if (!lockCheck.ok) {
        throw new AppError({
          code: 'ERR_FILE_LOCKED',
          title: 'Arquivos do save ainda estão em uso',
          message: `O arquivo "${lockCheck.lockedFiles[0].path}" está bloqueado.`,
          suggestion: 'Feche o GTA VI completamente antes de sincronizar.'
        });
      }

      let safetyBackup = null;
      if (profileFp.fileCount > 0) {
        safetyBackup = this.createBackupInternal({
          sourceDir: profileSaveDir,
          reason: 'PRE_SYNC',
          profileId: profile.id,
          profileName: profile.name,
          manual: false
        });
      }

      this.replaceDirectoryWithRollback(gameSaveDir, profileSaveDir, {
        context: `sincronizar progresso da sessão para "${profile.name}"`
      });

      const updatedFp = buildDirectoryFingerprint(gameSaveDir);
      const nextCfg = this.store.getConfig();
      nextCfg.activeSession = {
        profileId: profile.id,
        profileName: profile.name,
        appliedAt: new Date().toISOString(),
        mode: 'copy',
        fingerprint: updatedFp
      };
      this.syncTopLevelSessionToLaunchers(nextCfg);
      this.store.saveConfig(nextCfg);

      this.logger.info('SESSION_SYNCED', `Progresso sincronizado com sucesso para "${profile.name}".`, {
        profileId: profile.id,
        fileCount: updatedFp.fileCount,
        safetyBackupId: safetyBackup ? safetyBackup.id : null
      });

      return {
        mode: 'copy',
        synced: true,
        profileId: profile.id,
        profileName: profile.name,
        fileCount: updatedFp.fileCount,
        safetyBackup,
        message: `Progresso sincronizado para "${profile.name}" com sucesso!`
      };
    });
  }

  applyRequestedLauncherOverride(options = {}) {
    const lid = options && typeof options.launcherId === 'string' ? options.launcherId.trim() : '';
    if (!lid) return;
    const cfg = this.store.getConfig();
    if (cfg.selectedLauncherId !== lid) {
      const launchers = Array.isArray(cfg.launchers) ? cfg.launchers : [];
      if (!launchers.some((l) => l.id === lid)) {
        throw new AppError({
          code: 'ERR_LAUNCHER_PROFILE_NOT_FOUND',
          title: 'Launcher selecionado não encontrado',
          message: `O perfil de launcher "${lid}" não existe mais.`,
          statusCode: 404
        });
      }
      cfg.selectedLauncherId = lid;
      this.syncSelectedLauncherToTopLevel(cfg);
      this.store.saveConfig(cfg);
    }
  }

  /**
   * Troca/aplica o perfil selecionado na pasta de saves do jogo.
   */
  async switchProfile(profileId, options = {}) {
    return this.withLock('trocar o perfil de save', async () => {
      this.applyRequestedLauncherOverride(options);
      return this.switchProfileUnlocked(profileId, options);
    });
  }

  applyTrueKeysPreference(cfg, disableTrueKeys, { ignoreRunningCheck = false, failIfRunning = true, runningProcesses = null } = {}) {
    const gameDir = resolveGameDirForLauncher(cfg.launcherDir);
    if (!gameDir) return null;

    const status = inspectTrueKeysInGameDir(gameDir, disableTrueKeys);
    const mainDll = path.join(gameDir, TRUEKEYS_MAIN_DLL);
    const origDll = path.join(gameDir, TRUEKEYS_ORIG_DLL);
    const stashedDll = path.join(gameDir, TRUEKEYS_STASHED_DLL);

    const resolveRunning = () => {
      if (ignoreRunningCheck) return [];
      if (Array.isArray(runningProcesses)) return runningProcesses;
      const detected = this.processDetector(this.resolveLauncherExePath(cfg));
      return Array.isArray(detected) ? detected : [];
    };

    if (status.state === 'enabled' && disableTrueKeys) {
      const running = resolveRunning();
      if (running.length > 0) {
        if (failIfRunning) {
          throw new AppError({
            code: 'ERR_GAME_RUNNING',
            title: 'Feche o jogo para alternar o TrueKeys',
            message: `Processo(s) em execução: ${running.join(', ')}. Não é possível desabilitar o TrueKeys com o jogo aberto.`,
            suggestion: 'Feche o GTA VI / larp primeiro e tente novamente.',
            statusCode: 409
          });
        }
        return null;
      }
      if (fs.existsSync(stashedDll)) {
        throw new AppError({
          code: 'ERR_TRUEKEYS_STATE',
          title: 'Conflito de arquivos do TrueKeys',
          message: `O arquivo "${stashedDll}" já existe na pasta do jogo.`,
          suggestion: 'Verifique os arquivos amd_fidelityfx_loader_xbox*.dll na pasta do jogo.'
        });
      }
      fs.renameSync(mainDll, stashedDll);
      try {
        fs.renameSync(origDll, mainDll);
      } catch (err) {
        try { fs.renameSync(stashedDll, mainDll); } catch { /* ignore */ }
        throw translateSystemError(err, 'restaurar a DLL original do jogo para desabilitar o TrueKeys', { path: origDll });
      }
      this.logger.info('TRUEKEYS_DISABLED', 'TrueKeys desabilitado para modo Controle (DLL original restaurada temporariamente).', { gameDir });
      return '🎮 TrueKeys desabilitado para iniciar no modo Controle';
    }

    if (status.state === 'disabled' && !disableTrueKeys) {
      const running = resolveRunning();
      if (running.length > 0) {
        if (failIfRunning) {
          throw new AppError({
            code: 'ERR_GAME_RUNNING',
            title: 'Feche o jogo para alternar o TrueKeys',
            message: `Processo(s) em execução: ${running.join(', ')}. Não é possível reativar o TrueKeys com o jogo aberto.`,
            suggestion: 'Feche o GTA VI / larp primeiro e tente novamente.',
            statusCode: 409
          });
        }
        return null;
      }
      if (fs.existsSync(origDll)) {
        throw new AppError({
          code: 'ERR_TRUEKEYS_STATE',
          title: 'Conflito de arquivos do TrueKeys',
          message: `O arquivo "${origDll}" já existe na pasta do jogo.`,
          suggestion: 'Verifique os arquivos amd_fidelityfx_loader_xbox*.dll na pasta do jogo.'
        });
      }
      fs.renameSync(mainDll, origDll);
      try {
        fs.renameSync(stashedDll, mainDll);
      } catch (err) {
        try { fs.renameSync(origDll, mainDll); } catch { /* ignore */ }
        throw translateSystemError(err, 'reativar a DLL do TrueKeys', { path: stashedDll });
      }
      this.logger.info('TRUEKEYS_ENABLED', 'TrueKeys reativado para modo Teclado/Mouse.', { gameDir });
      return '⌨️ TrueKeys ativado (modo Teclado/Mouse)';
    }

    if (status.state === 'disabled' && disableTrueKeys) {
      return '🎮 TrueKeys mantido desabilitado (modo Controle)';
    }
    if (status.state === 'enabled' && !disableTrueKeys) {
      return '⌨️ TrueKeys ativo (modo Teclado/Mouse)';
    }
    if (status.state === 'unknown') {
      this.logger.warn('TRUEKEYS_UNKNOWN_STATE', 'Estado incomum dos arquivos do TrueKeys na pasta do jogo; nenhuma DLL foi alterada.', { gameDir });
    }
    return null;
  }

  openTrueKeysIni() {
    const cfg = this.store.getConfig();
    if (Array.isArray(cfg.launchers) && cfg.launchers.length > 0) {
      this.syncSelectedLauncherToTopLevel(cfg);
    }
    const gameDir = resolveGameDirForLauncher(cfg.launcherDir);
    if (!gameDir) {
      throw new AppError({
        code: 'ERR_TRUEKEYS_INI_NOT_FOUND',
        title: 'Pasta do jogo não encontrada',
        message: 'Não foi possível localizar a pasta do GTA VI a partir do launcher selecionado.',
        suggestion: 'Verifique se o launcher selecionado possui o arquivo game-dir.txt ou options.ini apontando para a pasta do jogo.',
        statusCode: 404
      });
    }
    const iniPath = path.join(gameDir, TRUEKEYS_INI_FILE);
    if (!fs.existsSync(iniPath) || !fs.statSync(iniPath).isFile()) {
      throw new AppError({
        code: 'ERR_TRUEKEYS_INI_NOT_FOUND',
        title: 'Arquivo truekeys.ini não encontrado',
        message: `O arquivo "${iniPath}" não foi encontrado na pasta do jogo.`,
        suggestion: 'Verifique se o TrueKeys está instalado na pasta do jogo.',
        statusCode: 404
      });
    }
    openFileDefault(iniPath);
    this.logger.info('TRUEKEYS_INI_OPENED', 'Arquivo truekeys.ini aberto no editor padrão.', { path: iniPath });
    return iniPath;
  }

  applyAchievementsPreference(cfg, disableAchievements, { ignoreRunningCheck = false, failIfRunning = true, runningProcesses = null } = {}) {
    const modsDir = resolveAchievementsModsDir(cfg.launcherDir);
    if (!modsDir) return null;
    const activeDll = path.join(modsDir, ACHIEVEMENTS_DLL_NAME);
    const disabledDll = path.join(modsDir, ACHIEVEMENTS_DISABLED_DLL_NAME);
    const activeExists = fs.existsSync(activeDll) && fs.statSync(activeDll).isFile();
    const disabledExists = fs.existsSync(disabledDll) && fs.statSync(disabledDll).isFile();
    const resolveRunning = () => {
      if (ignoreRunningCheck) return [];
      if (Array.isArray(runningProcesses)) return runningProcesses;
      return [];
    };

    const provider = activeExists
      ? detectAchievementsProvider(activeDll)
      : (disabledExists ? detectAchievementsProvider(disabledDll) : 'unknown');
    const isMeritline = provider === 'meritline';
    const modLabel = isMeritline ? 'Meritline Achievements' : 'Achievements';
    const shortcutLabel = isMeritline ? 'PS / Guide / Ctrl+Shift+F8' : 'F11 no jogo';

    if (activeExists && disableAchievements) {
      const running = resolveRunning();
      if (running.length > 0) {
        if (failIfRunning) {
          throw new AppError({
            code: 'ERR_GAME_RUNNING',
            title: 'Feche o jogo para alternar o mod de Achievements',
            message: `Processo(s) em execução: ${running.join(', ')}. Não é possível desativar Achievements.dll com o jogo aberto.`,
            suggestion: 'Feche o GTA VI / larp primeiro e tente novamente.',
            statusCode: 409
          });
        }
        return null;
      }
      if (disabledExists) {
        try { fs.unlinkSync(disabledDll); } catch { /* ignore */ }
      }
      fs.renameSync(activeDll, disabledDll);
      this.logger.info('ACHIEVEMENTS_DISABLED', `Mod ${modLabel} desativado temporariamente.`, { modsDir, provider });
      return `🚫 ${modLabel} desativado para esta sessão`;
    }
    if (!activeExists && disabledExists && !disableAchievements) {
      const running = resolveRunning();
      if (running.length > 0) {
        if (failIfRunning) {
          throw new AppError({
            code: 'ERR_GAME_RUNNING',
            title: 'Feche o jogo para alternar o mod de Achievements',
            message: `Processo(s) em execução: ${running.join(', ')}. Não é possível reativar Achievements.dll com o jogo aberto.`,
            suggestion: 'Feche o GTA VI / larp primeiro e tente novamente.',
            statusCode: 409
          });
        }
        return null;
      }
      fs.renameSync(disabledDll, activeDll);
      this.logger.info('ACHIEVEMENTS_ENABLED', `Mod ${modLabel} reativado.`, { modsDir, provider });
      return `🏆 ${modLabel} ativado (${shortcutLabel})`;
    }
    if (!activeExists && disabledExists && disableAchievements) {
      return `🚫 ${modLabel} mantido desativado`;
    }
    if (activeExists && !disableAchievements) {
      return `🏆 ${modLabel} ativo (${shortcutLabel})`;
    }
    return null;
  }

  syncProfileAchievementsDir(cfg, targetProfile, previousProfileId = null) {
    const gameAchDir = resolveGameAchievementsDir(cfg.gameSaveDir);
    const meritAchDir = resolveMeritlineAchievementsDir();
    const achStatus = inspectAchievementsStatus(cfg.launcherDir, cfg.gameSaveDir, null, false);
    const shouldSyncMeritline = Boolean(
      meritAchDir && (
        String(process.env.GTAVI_SWITCHER_MERITLINE_ACH_DIR || '').trim() ||
        achStatus.provider === 'meritline' ||
        inspectPath(meritAchDir).exists
      )
    );

    const targetDirs = [];
    if (shouldSyncMeritline && meritAchDir) {
      targetDirs.push(meritAchDir);
    }
    if (gameAchDir && !targetDirs.some((d) => normalizeWinPath(d) === normalizeWinPath(gameAchDir))) {
      targetDirs.push(gameAchDir);
    }
    if (targetDirs.length === 0) return null;

    const profileAchDir = this.store.getProfileAchievementsDir(targetProfile.id);
    fs.mkdirSync(profileAchDir, { recursive: true });

    if (!fs.existsSync(path.join(profileAchDir, ACHIEVEMENTS_CONFIG_FILE)) && previousProfileId) {
      const prevCfg = path.join(this.store.getProfileAchievementsDir(previousProfileId), ACHIEVEMENTS_CONFIG_FILE);
      if (fs.existsSync(prevCfg)) {
        try { fs.copyFileSync(prevCfg, path.join(profileAchDir, ACHIEVEMENTS_CONFIG_FILE)); } catch { /* ignore */ }
      }
    }

    if (cfg.switchMode === 'junction') {
      let linkedAny = false;
      for (const targetDir of targetDirs) {
        const info = inspectPath(targetDir);
        const alreadyLinked = info.type === 'junction' && info.target &&
          normalizeWinPath(info.target) === normalizeWinPath(profileAchDir);
        if (alreadyLinked) continue;
        if (info.type === 'junction') {
          removeJunctionOnly(targetDir);
        } else if (info.type === 'directory') {
          copyMissingRecursive(targetDir, profileAchDir);
          removeRealDirectory(targetDir);
        }
        fs.mkdirSync(path.dirname(targetDir), { recursive: true });
        createJunction(profileAchDir, targetDir);
        linkedAny = true;
      }
      if (!linkedAny) return null;
      return `🏆 Achievements isolados para "${targetProfile.name}" (Junction)`;
    } else {
      let syncedPrev = false;
      for (const targetDir of targetDirs) {
        const info = inspectPath(targetDir);
        if (info.type === 'directory') {
          if (previousProfileId && previousProfileId !== targetProfile.id) {
            const prevDir = this.store.getProfileAchievementsDir(previousProfileId);
            try {
              if (!syncedPrev) {
                this.replaceDirectoryWithRollback(targetDir, prevDir, { context: 'sincronizar achievements do perfil anterior' });
                syncedPrev = true;
              } else {
                copyMissingRecursive(targetDir, prevDir);
              }
            } catch { /* ignore */ }
          } else {
            copyMissingRecursive(targetDir, profileAchDir);
          }
        } else if (info.type === 'junction') {
          removeJunctionOnly(targetDir);
        }
      }
      for (const targetDir of targetDirs) {
        fs.mkdirSync(path.dirname(targetDir), { recursive: true });
        this.replaceDirectoryWithRollback(profileAchDir, targetDir, { context: `copiar achievements de "${targetProfile.name}"` });
      }
      return `🏆 Achievements sincronizados para "${targetProfile.name}"`;
    }
  }

  openAchievementsConfig() {
    const cfg = this.store.getConfig();
    if (Array.isArray(cfg.launchers) && cfg.launchers.length > 0) {
      this.syncSelectedLauncherToTopLevel(cfg);
    }
    const status = inspectAchievementsStatus(cfg.launcherDir, cfg.gameSaveDir, null, false);
    const targetDir = cfg.selectedProfileId
      ? this.store.getProfileAchievementsDir(cfg.selectedProfileId)
      : (status.provider === 'meritline' ? resolveMeritlineAchievementsDir() : resolveGameAchievementsDir(cfg.gameSaveDir));
    if (!targetDir) {
      throw new AppError({
        code: 'ERR_ACHIEVEMENTS_DIR_NOT_FOUND',
        title: 'Pasta de Achievements não encontrada',
        message: 'Configure primeiro a pasta de saves do jogo ou selecione um perfil.',
        statusCode: 404
      });
    }
    fs.mkdirSync(targetDir, { recursive: true });
    if (status.provider === 'meritline') {
      const themesDir = path.join(targetDir, 'themes');
      fs.mkdirSync(themesDir, { recursive: true });
      openInExplorer(themesDir);
      return themesDir;
    }
    const cfgPath = path.join(targetDir, ACHIEVEMENTS_CONFIG_FILE);
    if (!fs.existsSync(cfgPath)) {
      fs.writeFileSync(cfgPath, 'theme = own\nlanguage = pt-BR\nplace = auto\ntoast_seconds = 5.5\nscale = 1.0\nsound = on\nvolume = 80\nhidden = hide\nkey = F11\npad = LB+RB+Down\n', 'utf8');
    }
    openFileDefault(cfgPath);
    return cfgPath;
  }

  openAchievementsLog() {
    const cfg = this.store.getConfig();
    if (Array.isArray(cfg.launchers) && cfg.launchers.length > 0) {
      this.syncSelectedLauncherToTopLevel(cfg);
    }
    const cands = [];
    if (cfg.selectedProfileId) cands.push(path.join(this.store.getProfileAchievementsDir(cfg.selectedProfileId), ACHIEVEMENTS_LOG_FILE));
    const mdir = resolveMeritlineAchievementsDir();
    if (mdir) cands.push(path.join(mdir, ACHIEVEMENTS_LOG_FILE));
    const gdir = resolveGameAchievementsDir(cfg.gameSaveDir);
    if (gdir) cands.push(path.join(gdir, ACHIEVEMENTS_LOG_FILE));
    const logPath = cands.find((p) => fs.existsSync(p) && fs.statSync(p).isFile());
    if (!logPath) {
      throw new AppError({
        code: 'ERR_ACHIEVEMENTS_LOG_NOT_FOUND',
        title: 'Arquivo achievements.log ainda não existe',
        message: 'Abra o jogo uma vez com o mod Achievements ativo para gerar o arquivo achievements.log.',
        statusCode: 404
      });
    }
    openFileDefault(logPath);
    return logPath;
  }

  getProfileAchievements(profileId) {
    const cfg = this.store.getConfig();
    if (Array.isArray(cfg.launchers) && cfg.launchers.length > 0) {
      this.syncSelectedLauncherToTopLevel(cfg);
    }
    const profile = this.store.requireProfile(profileId);
    const profileAchDir = this.store.getProfileAchievementsDir(profile.id);
    const gameSaveStatus = this.inspectGameSaveStatus(cfg);
    const isActive =
      gameSaveStatus.linkedProfileId === profile.id ||
      (gameSaveStatus.type !== 'junction' && cfg.activeProfileId === profile.id);

    let progressDir = profileAchDir;
    if (!fs.existsSync(path.join(profileAchDir, ACHIEVEMENTS_PROGRESS_FILE)) && isActive) {
      const mdir = resolveMeritlineAchievementsDir();
      const gdir = resolveGameAchievementsDir(cfg.gameSaveDir);
      if (mdir && fs.existsSync(path.join(mdir, ACHIEVEMENTS_PROGRESS_FILE))) {
        progressDir = mdir;
      } else if (gdir && fs.existsSync(path.join(gdir, ACHIEVEMENTS_PROGRESS_FILE))) {
        progressDir = gdir;
      }
    }

    let pinnedDir = profileAchDir;
    if (!fs.existsSync(path.join(profileAchDir, ACHIEVEMENTS_PINNED_FILE)) && isActive) {
      const mdir = resolveMeritlineAchievementsDir();
      if (mdir && fs.existsSync(path.join(mdir, ACHIEVEMENTS_PINNED_FILE))) {
        pinnedDir = mdir;
      }
    }

    const entries = parseAchievementsProgressEntries(progressDir);
    const pinnedIds = readPinnedAchievements(pinnedDir);
    const unlockedCount = entries.filter((e) => e.pct >= 100 || e.unlockedAt > 0).length;

    return {
      profileId: profile.id,
      profileName: profile.name,
      achievementsDir: progressDir,
      total: Math.max(ACHIEVEMENTS_TOTAL, unlockedCount),
      unlocked: unlockedCount,
      entries,
      pinnedIds
    };
  }

  toggleProfileAchievementPin(profileId, achievementId) {
    const profile = this.store.requireProfile(profileId);
    const id = Number.parseInt(String(achievementId), 10);
    if (!Number.isFinite(id) || id < 1 || id > ACHIEVEMENTS_TOTAL + 1) {
      throw new AppError({
        code: 'ERR_INVALID_ACHIEVEMENT_ID',
        title: 'Achievement inválido',
        message: `ID de achievement inválido: "${achievementId}".`,
        statusCode: 400
      });
    }
    const profileAchDir = this.store.getProfileAchievementsDir(profile.id);
    const current = new Set(readPinnedAchievements(profileAchDir));
    let pinned;
    if (current.has(id)) {
      current.delete(id);
      pinned = false;
    } else {
      current.add(id);
      pinned = true;
    }
    const pinnedIds = writePinnedAchievements(profileAchDir, Array.from(current));
    return {
      profileId: profile.id,
      id,
      pinned,
      pinnedIds
    };
  }

  ensureDlcsEnabledForLauncher(launcherDir) {
    const trimmed = String(launcherDir || '').trim();
    if (!trimmed || !fs.existsSync(trimmed) || !fs.statSync(trimmed).isDirectory()) {
      return null;
    }
    const hasOptions = fs.existsSync(path.join(trimmed, 'options.ini'));
    const hasBin = fs.existsSync(path.join(trimmed, 'bin'));
    if (!hasOptions && !hasBin) {
      return null;
    }
    const before = inspectDlcStatus(trimmed);
    if (before.enabled) {
      return null;
    }
    const optionsPath = path.join(trimmed, 'options.ini');
    const extraEnvPath = path.join(trimmed, 'bin', 'extra-env.txt');
    try {
      updateOptionsIniLicenses(optionsPath, true);
      updateExtraEnvOwned(extraEnvPath, true);
      this.logger.info(
        'DLC_ENABLED',
        'DLCs ativadas automaticamente em options.ini (licenses = all) e bin\\extra-env.txt (LARP_OWNED).',
        { launcherDir: trimmed, optionsPath, extraEnvPath }
      );
      return '🎁 DLCs garantidas em options.ini e bin\\extra-env.txt';
    } catch (err) {
      this.logger.warn('DLC_APPLY_FAILED', `Não foi possível aplicar DLCs automaticamente: ${err.message}`);
      return null;
    }
  }

  setDlcEnabled(enabled) {
    const cfg = this.store.getConfig();
    if (Array.isArray(cfg.launchers) && cfg.launchers.length > 0) {
      this.syncSelectedLauncherToTopLevel(cfg);
    }
    const trimmed = String(cfg.launcherDir || '').trim();
    if (!trimmed || !fs.existsSync(trimmed) || !fs.statSync(trimmed).isDirectory()) {
      throw new AppError({
        code: 'ERR_INVALID_LAUNCHER_DIR',
        title: 'Pasta do Launcher não configurada',
        message: 'Selecione ou configure um launcher válido para ativar ou desativar as DLCs.',
        suggestion: 'Configure a pasta do Launcher na aba Launchers ou Configurações.'
      });
    }
    const optionsPath = path.join(trimmed, 'options.ini');
    const extraEnvPath = path.join(trimmed, 'bin', 'extra-env.txt');
    const flag = Boolean(enabled);

    updateOptionsIniLicenses(optionsPath, flag);
    updateExtraEnvOwned(extraEnvPath, flag);

    const status = inspectDlcStatus(trimmed);
    this.logger.info(
      flag ? 'DLC_ENABLED' : 'DLC_DISABLED',
      flag
        ? 'DLCs ativadas em options.ini (licenses = all) e bin\\extra-env.txt (LARP_OWNED).'
        : 'DLCs desativadas em options.ini e bin\\extra-env.txt.',
      { launcherDir: trimmed, optionsPath, extraEnvPath }
    );
    return status;
  }

  /**
   * Troca o perfil selecionado e inicia o Launcher do GTA VI!
   */
  async playProfile(profileId, options = {}) {
    return this.withLock('iniciar o jogo com o perfil selecionado', async () => {
      this.applyRequestedLauncherOverride(options);
      const config = this.store.getConfig();
      const launcherExePath = this.resolveLauncherExePath(config);

      // Falha rápido ANTES de mexer em qualquer arquivo se o launcher não estiver configurado!
      if (!launcherExePath || !fs.existsSync(launcherExePath)) {
        throw new AppError({
          code: 'ERR_LAUNCHER_NOT_FOUND',
          title: 'Launcher não configurado ou não encontrado',
          message: launcherExePath
            ? `O executável do launcher ("${launcherExePath}") não foi encontrado.`
            : 'Você ainda não apontou a pasta/executável do Launcher nas Configurações ou na aba Launchers.',
          suggestion: 'Vá na aba "Launchers" ou "Configurações", selecione a pasta do Launcher e o arquivo .cmd/.exe, salve e clique em Jogar novamente. (Se quiser apenas trocar o save sem abrir o jogo, use o botão "Aplicar Save".)'
        });
      }

      const switchResult = await this.switchProfileUnlocked(profileId, {
        ...options,
        triggerReason: 'PRE_PLAY'
      });

      if (switchResult.requiresConfirmation) {
        return switchResult;
      }

      const freshCfg = this.store.getConfig();
      const targetProfileMeta = this.store.getProfileRaw(profileId);
      const effectiveDisableTrueKeys =
        typeof options.disableTrueKeys === 'boolean'
          ? options.disableTrueKeys
          : typeof targetProfileMeta?.disableTrueKeys === 'boolean'
            ? targetProfileMeta.disableTrueKeys
            : Boolean(freshCfg.disableTrueKeys);
      const runningProcesses = options.ignoreRunningCheck
        ? []
        : await this.processDetector(launcherExePath);
      const tkStep = this.applyTrueKeysPreference(freshCfg, effectiveDisableTrueKeys, {
        ignoreRunningCheck: Boolean(options.ignoreRunningCheck),
        failIfRunning: true,
        runningProcesses
      });
      if (tkStep) {
        switchResult.steps.push(tkStep);
      }

      const effectiveDisableAchievements =
        typeof options.disableAchievements === 'boolean'
          ? options.disableAchievements
          : typeof targetProfileMeta?.disableAchievements === 'boolean'
            ? targetProfileMeta.disableAchievements
            : Boolean(freshCfg.disableAchievements);
      const achStep = this.applyAchievementsPreference(freshCfg, effectiveDisableAchievements, {
        ignoreRunningCheck: Boolean(options.ignoreRunningCheck),
        failIfRunning: true,
        runningProcesses
      });
      if (achStep) {
        switchResult.steps.push(achStep);
      }

      const dlcStep = this.ensureDlcsEnabledForLauncher(freshCfg.launcherDir);
      if (dlcStep) {
        switchResult.steps.push(dlcStep);
      }

      const launched = this.launcherRunner(launcherExePath, freshCfg.launcherDir, freshCfg.launcherArgs || '');
      this.armPlaytimeTracker(profileId);
      let launcherLabel = path.basename(launcherExePath);
      if (freshCfg.selectedLauncherId && Array.isArray(freshCfg.launchers)) {
        const sel = freshCfg.launchers.find((l) => l.id === freshCfg.selectedLauncherId);
        if (sel) {
          sel.lastUsedAt = new Date().toISOString();
          launcherLabel = `${sel.name} (${path.basename(launcherExePath)})`;
          this.store.saveConfig(freshCfg);
        }
      }
      switchResult.steps.push(`Launcher iniciado: ${launcherLabel}`);
      this.logger.info('GAME_LAUNCHED', `Launcher iniciado (${launcherLabel}) com o perfil "${switchResult.profile.name}".`, {
        profileId: switchResult.profile.id,
        executable: launcherExePath,
        pid: launched.pid
      });

      return {
        ...switchResult,
        launched
      };
    });
  }

  /**
   * Implementação interna de troca de perfil (deve ser chamada dentro de `withLock`).
   */
  async switchProfileUnlocked(profileId, options = {}) {
    const {
      resolution = null,
      newProfileName = '',
      ignoreRunningCheck = false,
      triggerReason = 'PRE_SWITCH'
    } = options;

    const config = this.store.getConfig();
    const targetProfile = this.store.requireProfile(profileId);
    const targetSaveDir = this.store.getProfileSaveDir(targetProfile.id);
    const gameSaveDir = assertSafeGameSavePath(config.gameSaveDir, this.store.dataDir);
    const steps = [];
    const createdBackups = [];

    if (!fs.existsSync(targetSaveDir)) {
      fs.mkdirSync(targetSaveDir, { recursive: true });
    }

    // 1. Verifica se o jogo ou launcher está rodando (se for trocar de perfil)
    const currentStatus = this.inspectGameSaveStatus(config);
    const alreadySameActive =
      (config.switchMode === 'junction' && currentStatus.type === 'junction' && currentStatus.linkedProfileId === targetProfile.id) ||
      (config.switchMode === 'copy' && currentStatus.type === 'directory' && config.activeProfileId === targetProfile.id);

    if (!ignoreRunningCheck && !alreadySameActive) {
      const running = await this.processDetector(this.resolveLauncherExePath(config));
      if (running.length > 0) {
        throw new AppError({
          code: 'ERR_GAME_RUNNING',
          title: 'Jogo ou Launcher em execução!',
          message: `Detectamos que ${running.join(', ')} ainda está aberto. Trocar o save com o jogo rodando pode corromper seus arquivos!`,
          suggestion: 'Feche completamente o GTA VI / Launcher (verifique também na bandeja perto do relógio) e tente novamente.',
          statusCode: 409,
          details: { runningProcesses: running }
        });
      }
    }

    // 2. Verifica locks de arquivo na pasta de saves do jogo
    if (currentStatus.exists && currentStatus.type === 'directory') {
      const lockCheck = checkDirectoryWritableAndUnlocked(gameSaveDir);
      if (!lockCheck.ok) {
        throw new AppError({
          code: 'ERR_FILE_LOCKED',
          title: 'Arquivos de save bloqueados por outro processo',
          message: `O arquivo "${lockCheck.lockedFiles[0].path}" está em uso no momento.`,
          suggestion: 'Feche o GTA VI, o launcher e o OneDrive (se a pasta estiver nos Documentos sincronizados) antes de trocar o perfil.',
          statusCode: 409,
          details: { lockedFiles: lockCheck.lockedFiles }
        });
      }
    }

    // 3. Preflight: exige confirmação do usuário se houver risco de perda ou ambiguidade
    const preflight = this.analyzePreflight(targetProfile.id);
    if (preflight.requiresConfirmation && !resolution) {
      return {
        requiresConfirmation: true,
        confirmation: preflight.confirmation
      };
    }

    // 4. Resolve pendência confirmada pelo usuário
    if (preflight.requiresConfirmation && resolution) {
      const conf = preflight.confirmation;

      if (resolution === 'sync_to_last_profile') {
        const lastId = conf.lastProfileId;
        if (!lastId) {
          throw new AppError({
            code: 'ERR_NO_LAST_PROFILE',
            title: 'Perfil anterior não encontrado',
            message: 'Não há um perfil anterior identificado para sincronizar.',
            suggestion: 'Escolha "Salvar como NOVO perfil" ou "Fazer backup e substituir".'
          });
        }
        const lastProfile = this.store.requireProfile(lastId);
        const lastSaveDir = this.store.getProfileSaveDir(lastProfile.id);
        if (scanDirectory(lastSaveDir, { ignoreMarker: true }).fileCount > 0) {
          const b = this.createBackupInternal({
            sourceDir: lastSaveDir,
            reason: 'PRE_SYNC',
            profileId: lastProfile.id,
            profileName: lastProfile.name,
            manual: false
          });
          createdBackups.push(b);
          steps.push(`Backup do estado anterior de "${lastProfile.name}" criado.`);
        }
        this.replaceDirectoryWithRollback(gameSaveDir, lastSaveDir, {
          context: `sincronizar alterações da pasta do jogo para "${lastProfile.name}"`
        });
        steps.push(`Progresso da pasta do jogo salvo em "${lastProfile.name}".`);
      } else if (resolution === 'import_as_new_profile') {
        const safeNewName = (newProfileName && newProfileName.trim()) ||
          `Save Preservado ${new Date().toISOString().slice(0, 16).replace('T', ' ')}`;
        const id = `${slugify(safeNewName)}-${crypto.randomBytes(3).toString('hex')}`;
        const newSaveDir = this.store.getProfileSaveDir(id);
        fs.mkdirSync(newSaveDir, { recursive: true });
        copyDirectoryVerified(gameSaveDir, newSaveDir, {
          ignoreMarker: true,
          context: `importar pasta atual do jogo como novo perfil "${safeNewName}"`
        });
        const now = new Date().toISOString();
        this.store.saveProfileMeta({
          id,
          name: safeNewName,
          description: 'Criado automaticamente a partir dos arquivos que estavam na pasta do jogo.',
          color: PROFILE_COLORS[2],
          sourceMode: 'preserved_game_dir',
          originalSourceDir: gameSaveDir,
          createdAt: now,
          updatedAt: now,
          lastUsedAt: null
        });
        steps.push(`Save atual da pasta do jogo preservado como novo perfil "${safeNewName}".`);
      } else if (resolution === 'backup_and_replace') {
        const b = this.createBackupInternal({
          sourceDir: gameSaveDir,
          reason: config.switchMode === 'junction' ? 'PRE_JUNCTION' : 'PRE_SWITCH',
          profileId: conf.lastProfileId || null,
          profileName: conf.lastProfileName || 'Pasta Real do Jogo',
          manual: true,
          note: 'Backup de segurança completo antes de substituir a pasta do jogo'
        });
        createdBackups.push(b);
        steps.push(`Backup completo da pasta atual criado (${b.fileCount} arquivos).`);
      } else if (resolution === 'unlink_and_copy') {
        removeJunctionOnly(gameSaveDir);
        steps.push('Link simbólico antigo desvinculado (arquivos do perfil anterior preservados no AppData).');
      } else {
        throw new AppError({
          code: 'ERR_INVALID_RESOLUTION',
          title: 'Ação de confirmação inválida',
          message: `Opção "${resolution}" não reconhecida.`,
          suggestion: 'Escolha uma das opções exibidas na janela de confirmação.'
        });
      }
    }

    // 5. Backup automático do perfil alvo antes de jogar/trocar (se configurado e houver arquivos)
    if (config.autoBackupBeforePlay) {
      const targetScan = scanDirectory(targetSaveDir, { ignoreMarker: true });
      if (targetScan.fileCount > 0) {
        const b = this.createBackupInternal({
          sourceDir: targetSaveDir,
          reason: triggerReason,
          profileId: targetProfile.id,
          profileName: targetProfile.name,
          manual: false
        });
        createdBackups.push(b);
        steps.push(`Backup automático de "${targetProfile.name}" salvo (${b.fileCount} arquivos).`);
      }
    }

    // 6. Aplica o perfil na pasta do jogo conforme o modo escolhido
    const previousProfileId = config.activeProfileId || null;
    const nowIso = new Date().toISOString();
    let sessionFingerprint = null;

    if (config.switchMode === 'junction') {
      const postInfo = inspectPath(gameSaveDir);
      const alreadyLinkedToTarget = postInfo.type === 'junction' &&
        postInfo.target &&
        normalizeWinPath(postInfo.target) === normalizeWinPath(targetSaveDir);

      if (!alreadyLinkedToTarget) {
        if (postInfo.type === 'junction') {
          removeJunctionOnly(gameSaveDir);
          steps.push('Link simbólico anterior desvinculado.');
        } else if (postInfo.type === 'directory') {
          // A esta altura o usuário já confirmou e já fizemos sync/import/backup acima!
          removeRealDirectory(gameSaveDir);
        }
        createJunction(targetSaveDir, gameSaveDir);
        steps.push(`Link Simbólico (Junction) ativado apontando para "${targetProfile.name}" no AppData.`);
      } else {
        steps.push(`Link Simbólico (Junction) já está ativo para "${targetProfile.name}".`);
      }
    } else {
      // Modo Cópia Segura
      const markerData = {
        profileId: targetProfile.id,
        profileName: targetProfile.name,
        appliedAt: nowIso
      };
      this.replaceDirectoryWithRollback(targetSaveDir, gameSaveDir, {
        context: `copiar o save do perfil "${targetProfile.name}" para a pasta do jogo`,
        markerData
      });
      sessionFingerprint = buildDirectoryFingerprint(gameSaveDir);
      steps.push(`Save de "${targetProfile.name}" copiado e verificado na pasta do jogo (${sessionFingerprint.fileCount} arquivos).`);
    }

    const achSyncStep = this.syncProfileAchievementsDir(config, targetProfile, previousProfileId);
    if (achSyncStep) {
      steps.push(achSyncStep);
    }

    // 7. Atualiza metadados do perfil e sessão ativa
    targetProfile.lastUsedAt = nowIso;
    targetProfile.updatedAt = nowIso;
    this.store.saveProfileMeta(targetProfile);

    const nextCfg = this.store.getConfig();
    nextCfg.activeProfileId = targetProfile.id;
    nextCfg.selectedProfileId = targetProfile.id;
    nextCfg.activeSession = {
      profileId: targetProfile.id,
      profileName: targetProfile.name,
      appliedAt: nowIso,
      mode: config.switchMode,
      fingerprint: sessionFingerprint
    };
    this.syncTopLevelSessionToLaunchers(nextCfg);
    this.store.saveConfig(nextCfg);

    this.logger.info('PROFILE_SWITCHED', `Perfil "${targetProfile.name}" ativado (${config.switchMode}).`, {
      profileId: targetProfile.id,
      mode: config.switchMode,
      backupsCreated: createdBackups.map((b) => b.id)
    });

    return {
      requiresConfirmation: false,
      profile: targetProfile,
      mode: config.switchMode,
      steps,
      backups: createdBackups
    };
  }
}

module.exports = { SaveSwitcher, PROFILE_COLORS };
