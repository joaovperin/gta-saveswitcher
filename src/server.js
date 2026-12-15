'use strict';

const http = require('http');
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const { version: APP_VERSION } = require('../package.json');
const { SaveSwitcher } = require('./switcher');
const { AppError, translateSystemError } = require('./errors');
const {
  pickFolderDialog,
  pickFileDialog,
  pickZipFileDialog,
  saveZipFileDialog,
  openInExplorer,
  findExecutablesInDir
} = require('./windows-dialogs');
const { slugify } = require('./fs-utils');

const PUBLIC_DIR = path.join(__dirname, '..', 'public');
const PREFERRED_PORT = Number(process.env.PORT) || 38460;

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'application/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon'
};

function readJsonBody(req) {
  return new Promise((resolve, reject) => {
    let raw = '';
    req.on('data', (chunk) => {
      raw += chunk;
      if (raw.length > 1024 * 1024) {
        reject(new AppError({
          code: 'ERR_PAYLOAD_TOO_LARGE',
          title: 'Requisição muito grande',
          message: 'Os dados enviados excederam o limite permitido.',
          statusCode: 413
        }));
      }
    });
    req.on('end', () => {
      if (!raw.trim()) return resolve({});
      try {
        resolve(JSON.parse(raw));
      } catch {
        reject(new AppError({
          code: 'ERR_INVALID_JSON',
          title: 'Dados inválidos',
          message: 'O corpo da requisição não está em formato JSON válido.',
          statusCode: 400
        }));
      }
    });
    req.on('error', reject);
  });
}

function sendJson(res, statusCode, payload) {
  const body = JSON.stringify(payload);
  res.writeHead(statusCode, {
    'Content-Type': 'application/json; charset=utf-8',
    'Cache-Control': 'no-store'
  });
  res.end(body);
}

function serveStaticFile(reqPath, res) {
  const cleanPath = reqPath === '/' ? '/index.html' : reqPath;
  const safePath = path.normalize(cleanPath).replace(/^(\.\.[/\\])+/, '');
  const fullPath = path.join(PUBLIC_DIR, safePath);

  if (!fullPath.startsWith(PUBLIC_DIR) || !fs.existsSync(fullPath) || fs.statSync(fullPath).isDirectory()) {
    res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
    res.end('Arquivo não encontrado');
    return;
  }

  const ext = path.extname(fullPath).toLowerCase();
  res.writeHead(200, {
    'Content-Type': MIME_TYPES[ext] || 'application/octet-stream',
    'Cache-Control': 'no-store'
  });
  fs.createReadStream(fullPath).pipe(res);
}

/**
 * Abre a interface em janela dedicada estilo aplicativo desktop (Edge/Chrome --app)
 * com fallback para o navegador padrão.
 */
function openDesktopAppWindow(url) {
  const browserCandidates = [
    path.join(process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)', 'Microsoft\\Edge\\Application\\msedge.exe'),
    path.join(process.env.ProgramFiles || 'C:\\Program Files', 'Microsoft\\Edge\\Application\\msedge.exe'),
    path.join(process.env.ProgramFiles || 'C:\\Program Files', 'Google\\Chrome\\Application\\chrome.exe'),
    path.join(process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)', 'Google\\Chrome\\Application\\chrome.exe'),
    path.join(process.env.LOCALAPPDATA || '', 'Google\\Chrome\\Application\\chrome.exe')
  ];

  const foundBrowser = browserCandidates.find((p) => p && fs.existsSync(p));
  if (foundBrowser) {
    try {
      const child = spawn(
        foundBrowser,
        [`--app=${url}`, '--window-size=1200,800', '--disable-extensions'],
        { detached: true, stdio: 'ignore', windowsHide: false }
      );
      child.unref();
      return { browser: path.basename(foundBrowser), mode: 'app-window' };
    } catch {
      // fallback abaixo
    }
  }

  // Fallback para navegador padrão do Windows
  const fallback = spawn('cmd.exe', ['/c', 'start', '""', url], {
    detached: true,
    stdio: 'ignore',
    windowsHide: true
  });
  fallback.unref();
  return { browser: 'default', mode: 'browser-tab' };
}

/**
 * Verifica se já há uma instância do GTA VI SaveSwitcher rodando na porta padrão.
 */
function checkExistingInstance(port) {
  return new Promise((resolve) => {
    const req = http.get(`http://127.0.0.1:${port}/api/ping`, { timeout: 600 }, (res) => {
      let data = '';
      res.on('data', (c) => { data += c; });
      res.on('end', () => {
        try {
          const parsed = JSON.parse(data);
          resolve(parsed && parsed.app === 'gta6-saveswitcher');
        } catch {
          resolve(false);
        }
      });
    });
    req.on('error', () => resolve(false));
    req.on('timeout', () => { req.destroy(); resolve(false); });
  });
}

function createServer(switcher, options = {}) {
  const { autoShutdown = true, trackPlaytime = autoShutdown } = options;
  let lastHeartbeat = Date.now();
  let hadClient = false;
  let closeTimer = null;
  let playtimeTimer = null;
  if (trackPlaytime) {
    playtimeTimer = setInterval(() => {
      switcher.tickPlaytimeTracker().catch(() => {});
    }, 10000);
    if (typeof playtimeTimer.unref === 'function') playtimeTimer.unref();
  }

  const server = http.createServer(async (req, res) => {
    const parsedUrl = new URL(req.url, 'http://127.0.0.1');
    const pathname = parsedUrl.pathname;
    const method = req.method.toUpperCase();

    if (!pathname.startsWith('/api/')) {
      return serveStaticFile(pathname, res);
    }

    try {
      // --- Heartbeat & Ping ---
      if (method === 'GET' && pathname === '/api/ping') {
        return sendJson(res, 200, { ok: true, app: 'gta6-saveswitcher', version: APP_VERSION });
      }

      if (method === 'POST' && pathname === '/api/heartbeat') {
        hadClient = true;
        lastHeartbeat = Date.now();
        if (closeTimer) {
          clearTimeout(closeTimer);
          closeTimer = null;
        }
        return sendJson(res, 200, { ok: true });
      }

      if (method === 'POST' && pathname === '/api/window-closed') {
        if (autoShutdown) {
          if (closeTimer) clearTimeout(closeTimer);
          closeTimer = setTimeout(() => {
            if (Date.now() - lastHeartbeat > 3200) {
              server.close(() => process.exit(0));
            }
          }, 3500);
        }
        return sendJson(res, 200, { ok: true });
      }

      // --- State & Settings ---
      if (method === 'GET' && pathname === '/api/state') {
        hadClient = true;
        lastHeartbeat = Date.now();
        return sendJson(res, 200, { ok: true, state: switcher.getState() });
      }

      if (method === 'POST' && pathname === '/api/settings') {
        const body = await readJsonBody(req);
        const config = switcher.updateSettings(body);
        return sendJson(res, 200, { ok: true, config, state: switcher.getState() });
      }

      // --- Native Windows Pickers & Helpers ---
      if (method === 'POST' && pathname === '/api/pick-folder') {
        const body = await readJsonBody(req);
        const selected = await pickFolderDialog(body.title || 'Selecione uma pasta', body.initialDir || '');
        return sendJson(res, 200, { ok: true, path: selected });
      }

      if (method === 'POST' && pathname === '/api/pick-file') {
        const body = await readJsonBody(req);
        const selected = await pickFileDialog(body.title || 'Selecione o executável do Launcher', body.initialDir || '');
        return sendJson(res, 200, { ok: true, path: selected });
      }

      if (method === 'POST' && pathname === '/api/open-explorer') {
        const body = await readJsonBody(req);
        openInExplorer(body.path);
        return sendJson(res, 200, { ok: true });
      }

      if (method === 'POST' && pathname === '/api/open-truekeys-ini') {
        const iniPath = switcher.openTrueKeysIni();
        return sendJson(res, 200, { ok: true, path: iniPath });
      }

      if (method === 'POST' && pathname === '/api/open-achievements-config') {
        const cfgPath = switcher.openAchievementsConfig();
        return sendJson(res, 200, { ok: true, path: cfgPath });
      }

      if (method === 'POST' && pathname === '/api/open-achievements-log') {
        const logPath = switcher.openAchievementsLog();
        return sendJson(res, 200, { ok: true, path: logPath });
      }

      if (method === 'POST' && pathname === '/api/dlc') {
        const body = await readJsonBody(req);
        const dlcStatus = switcher.setDlcEnabled(Boolean(body.enabled));
        return sendJson(res, 200, { ok: true, dlcStatus, state: switcher.getState() });
      }

      if (method === 'POST' && pathname === '/api/preview-folder') {
        const body = await readJsonBody(req);
        const preview = switcher.previewSaveFolder(body.path);
        return sendJson(res, 200, { ok: true, preview });
      }

      if (method === 'POST' && pathname === '/api/scan-launcher') {
        const body = await readJsonBody(req);
        const executables = findExecutablesInDir(body.dir || '');
        return sendJson(res, 200, { ok: true, executables });
      }

      // --- Profiles ---
      if (method === 'POST' && pathname === '/api/profiles') {
        const body = await readJsonBody(req);
        const result = await switcher.createProfile(body);
        return sendJson(res, 201, { ok: true, ...result, state: switcher.getState() });
      }

      if (method === 'POST' && pathname === '/api/profiles/import-zip') {
        const body = await readJsonBody(req);
        let zipPath = typeof body.zipPath === 'string' ? body.zipPath.trim() : '';
        if (!zipPath) {
          zipPath = (await pickZipFileDialog('Importar Perfil (.zip)', '')) || '';
          if (!zipPath) {
            return sendJson(res, 200, { ok: true, cancelled: true });
          }
        }
        const result = await switcher.importProfileZip(zipPath, body);
        return sendJson(res, 201, { ok: true, cancelled: false, ...result, state: switcher.getState() });
      }

      const profileExportMatch = pathname.match(/^\/api\/profiles\/([^/]+)\/export$/);
      if (profileExportMatch && method === 'POST') {
        const profileId = decodeURIComponent(profileExportMatch[1]);
        const body = await readJsonBody(req);
        const profile = switcher.store.requireProfile(profileId);
        let destPath = typeof body.destPath === 'string' ? body.destPath.trim() : '';
        if (!destPath) {
          const defaultFile = `${slugify(profile.name)}-gtavi-profile.zip`;
          destPath = (await saveZipFileDialog(`Exportar "${profile.name}" como .zip`, defaultFile, '')) || '';
          if (!destPath) {
            return sendJson(res, 200, { ok: true, cancelled: true });
          }
        }
        const result = await switcher.exportProfileZip(profileId, destPath);
        return sendJson(res, 200, { ok: true, cancelled: false, ...result });
      }

      const profileMatch = pathname.match(/^\/api\/profiles\/([^/]+)$/);
      if (profileMatch) {
        const profileId = decodeURIComponent(profileMatch[1]);
        if (method === 'PUT') {
          const body = await readJsonBody(req);
          const profile = switcher.updateProfile(profileId, body);
          return sendJson(res, 200, { ok: true, profile, state: switcher.getState() });
        }
        if (method === 'DELETE') {
          const result = await switcher.deleteProfile(profileId);
          return sendJson(res, 200, { ok: true, ...result, state: switcher.getState() });
        }
      }

      const profileAchMatch = pathname.match(/^\/api\/profiles\/([^/]+)\/achievements$/);
      if (profileAchMatch && method === 'GET') {
        const profileId = decodeURIComponent(profileAchMatch[1]);
        const data = switcher.getProfileAchievements(profileId);
        return sendJson(res, 200, { ok: true, ...data });
      }

      const profileAchPinMatch = pathname.match(/^\/api\/profiles\/([^/]+)\/achievements\/pin$/);
      if (profileAchPinMatch && method === 'POST') {
        const profileId = decodeURIComponent(profileAchPinMatch[1]);
        const body = await readJsonBody(req);
        const result = switcher.toggleProfileAchievementPin(profileId, body.id);
        return sendJson(res, 200, { ok: true, ...result });
      }

      const profileActionMatch = pathname.match(/^\/api\/profiles\/([^/]+)\/(duplicate|switch|play)$/);
      if (profileActionMatch && method === 'POST') {
        const profileId = decodeURIComponent(profileActionMatch[1]);
        const action = profileActionMatch[2];
        const body = await readJsonBody(req);

        if (action === 'duplicate') {
          const result = await switcher.duplicateProfile(profileId, body.name);
          return sendJson(res, 201, { ok: true, ...result, state: switcher.getState() });
        }
        if (action === 'switch') {
          const result = await switcher.switchProfile(profileId, body);
          return sendJson(res, 200, { ok: true, ...result, state: switcher.getState() });
        }
        if (action === 'play') {
          const result = await switcher.playProfile(profileId, body);
          return sendJson(res, 200, { ok: true, ...result, state: switcher.getState() });
        }
      }

      // --- Launchers ---
      if (method === 'POST' && pathname === '/api/launchers') {
        const body = await readJsonBody(req);
        const launcher = switcher.createLauncher(body);
        return sendJson(res, 201, { ok: true, launcher, state: switcher.getState() });
      }

      const launcherMatch = pathname.match(/^\/api\/launchers\/([^/]+)$/);
      if (launcherMatch) {
        const launcherId = decodeURIComponent(launcherMatch[1]);
        if (method === 'PUT') {
          const body = await readJsonBody(req);
          const launcher = switcher.updateLauncher(launcherId, body);
          return sendJson(res, 200, { ok: true, launcher, state: switcher.getState() });
        }
        if (method === 'DELETE') {
          const deletedLauncher = switcher.deleteLauncher(launcherId);
          return sendJson(res, 200, { ok: true, deletedLauncher, state: switcher.getState() });
        }
      }

      const launcherActionMatch = pathname.match(/^\/api\/launchers\/([^/]+)\/(select|duplicate)$/);
      if (launcherActionMatch && method === 'POST') {
        const launcherId = decodeURIComponent(launcherActionMatch[1]);
        const action = launcherActionMatch[2];
        const body = await readJsonBody(req);
        if (action === 'select') {
          const launcher = switcher.selectLauncher(launcherId);
          return sendJson(res, 200, { ok: true, launcher, state: switcher.getState() });
        }
        if (action === 'duplicate') {
          const launcher = switcher.duplicateLauncher(launcherId, body.name);
          return sendJson(res, 201, { ok: true, launcher, state: switcher.getState() });
        }
      }

      // --- Session Sync ---
      if (method === 'POST' && pathname === '/api/sync-session') {
        const body = await readJsonBody(req);
        const result = await switcher.syncCurrentSession(body);
        return sendJson(res, 200, { ok: true, ...result, state: switcher.getState() });
      }

      // --- Backups ---
      if (method === 'POST' && pathname === '/api/backups') {
        const body = await readJsonBody(req);
        const backup = await switcher.createManualBackup(body);
        return sendJson(res, 201, { ok: true, backup, state: switcher.getState() });
      }

      const backupRestoreMatch = pathname.match(/^\/api\/backups\/([^/]+)\/restore$/);
      if (backupRestoreMatch && method === 'POST') {
        const backupId = decodeURIComponent(backupRestoreMatch[1]);
        const body = await readJsonBody(req);
        const result = await switcher.restoreBackup(backupId, body);
        return sendJson(res, 200, { ok: true, ...result, state: switcher.getState() });
      }

      const backupDeleteMatch = pathname.match(/^\/api\/backups\/([^/]+)$/);
      if (backupDeleteMatch && method === 'DELETE') {
        const backupId = decodeURIComponent(backupDeleteMatch[1]);
        const deleted = switcher.deleteBackup(backupId);
        return sendJson(res, 200, { ok: true, deleted, state: switcher.getState() });
      }

      // --- Logs ---
      if (method === 'GET' && pathname === '/api/logs') {
        const limit = Number(parsedUrl.searchParams.get('limit')) || 150;
        return sendJson(res, 200, { ok: true, logs: switcher.logger.readRecent(limit) });
      }

      if (method === 'POST' && pathname === '/api/logs/clear') {
        switcher.logger.clear();
        return sendJson(res, 200, { ok: true, logs: switcher.logger.readRecent(150) });
      }

      return sendJson(res, 404, new AppError({
        code: 'ERR_NOT_FOUND',
        title: 'Rota não encontrada',
        message: `Endpoint "${method} ${pathname}" não existe.`,
        statusCode: 404
      }).toJSON());
    } catch (err) {
      const appErr = err instanceof AppError ? err : translateSystemError(err, 'processar sua solicitação');
      switcher.logger.error(appErr.code, appErr.message, appErr.toJSON().error);
      return sendJson(res, appErr.statusCode || 500, appErr.toJSON());
    }
  });

  // Guarda de inatividade: encerra o processo se a janela fechou sem disparar sendBeacon (ex: crash do navegador)
  if (autoShutdown) {
    const watchdog = setInterval(() => {
      if (hadClient && Date.now() - lastHeartbeat > 18000) {
        clearInterval(watchdog);
        server.close(() => process.exit(0));
      }
    }, 5000);
    watchdog.unref();
  }

  server.on('close', () => {
    if (playtimeTimer) {
      clearInterval(playtimeTimer);
      playtimeTimer = null;
    }
    try { switcher.flushPlaytimeOnExit(); } catch { /* ignore */ }
  });

  return server;
}

async function start() {
  const args = new Set(process.argv.slice(2));
  const noOpen = args.has('--no-open');
  const noAutoShutdown = args.has('--no-autoshutdown');

  if (!noOpen) {
    const alreadyRunning = await checkExistingInstance(PREFERRED_PORT);
    if (alreadyRunning) {
      const url = `http://127.0.0.1:${PREFERRED_PORT}`;
      console.log(`GTA VI SaveSwitcher já está rodando em ${url}. Abrindo janela...`);
      openDesktopAppWindow(url);
      process.exit(0);
    }
  }

  const switcher = new SaveSwitcher();
  const server = createServer(switcher, { autoShutdown: !noAutoShutdown });

  const listenOn = (port) => new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(port, '127.0.0.1', () => {
      server.removeListener('error', reject);
      resolve(server.address().port);
    });
  });

  let actualPort;
  try {
    actualPort = await listenOn(PREFERRED_PORT);
  } catch (err) {
    if (err && err.code === 'EADDRINUSE') {
      actualPort = await listenOn(0);
    } else {
      throw err;
    }
  }

  const url = `http://127.0.0.1:${actualPort}`;
  switcher.logger.info('SERVER_STARTED', `GTA VI SaveSwitcher iniciado em ${url}`, {
    dataDir: switcher.store.dataDir
  });
  console.log(`GTA VI SaveSwitcher rodando em ${url}`);
  console.log(`Dados salvos em: ${switcher.store.dataDir}`);

  if (!noOpen) {
    openDesktopAppWindow(url);
  }
}

if (require.main === module) {
  start().catch((err) => {
    console.error('Erro fatal ao iniciar o GTA VI SaveSwitcher:', err);
    process.exit(1);
  });
}

module.exports = { createServer };
