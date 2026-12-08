'use strict';

const fs = require('fs');
const path = require('path');
const os = require('os');
const crypto = require('crypto');
const { AppError, translateSystemError } = require('./errors');

const INTERNAL_MARKER_FILE = '.gtavi-saveswitcher-marker.json';

/**
 * Normaliza caminho no Windows para comparações seguras (case-insensitive).
 */
function normalizeWinPath(p) {
  if (!p || typeof p !== 'string') return '';
  return path.resolve(p.trim()).replace(/[\\/]+$/, '').toLowerCase();
}

/**
 * Verifica se `child` é igual ou está dentro de `parent`.
 */
function isSameOrSubpath(child, parent) {
  const c = normalizeWinPath(child);
  const p = normalizeWinPath(parent);
  if (!c || !p) return false;
  return c === p || c.startsWith(p + path.sep);
}

/**
 * Bloqueia caminhos perigosos que jamais deveriam ser usados como pasta de save
 * (evita o risco de apagar ou linkar pastas críticas do Windows ou do usuário).
 * @param {string} targetPath
 * @param {string} appDataDir Pasta interna do SaveSwitcher
 */
function assertSafeGameSavePath(targetPath, appDataDir) {
  if (!targetPath || !targetPath.trim()) {
    throw new AppError({
      code: 'ERR_INVALID_CONFIG',
      title: 'Pasta do save do jogo não informada',
      message: 'Você precisa informar o caminho da pasta onde o GTA VI guarda os saves.',
      suggestion: 'Vá em Configurações e selecione a pasta de saves do jogo.'
    });
  }

  const resolved = path.resolve(targetPath.trim());
  const norm = normalizeWinPath(resolved);

  // Bloqueia raiz de qualquer unidade (ex: C:\, D:\)
  if (/^[a-z]:$/i.test(norm) || /^[a-z]:\\$/i.test(resolved)) {
    throw new AppError({
      code: 'ERR_DANGEROUS_PATH',
      title: 'Caminho perigoso bloqueado por segurança',
      message: `A pasta "${resolved}" é a raiz de um disco e não pode ser usada como pasta de save.`,
      suggestion: 'Selecione especificamente a subpasta de saves do GTA VI (por exemplo, dentro de Documentos\\Rockstar Games\\... ou AppData).'
    });
  }

  // Lista de pastas críticas do sistema e do usuário
  const home = os.homedir();
  const forbiddenExact = [
    process.env.SystemRoot || 'C:\\Windows',
    process.env.ProgramFiles || 'C:\\Program Files',
    process.env['ProgramFiles(x86)'] || 'C:\\Program Files (x86)',
    process.env.USERPROFILE || home,
    process.env.APPDATA || path.join(home, 'AppData', 'Roaming'),
    process.env.LOCALAPPDATA || path.join(home, 'AppData', 'Local'),
    path.join(home, 'Documents'),
    path.join(home, 'Desktop'),
    path.join(home, 'Downloads'),
    'C:\\Users',
    'C:\\ProgramData'
  ].filter(Boolean);

  for (const forbidden of forbiddenExact) {
    if (norm === normalizeWinPath(forbidden)) {
      throw new AppError({
        code: 'ERR_DANGEROUS_PATH',
        title: 'Pasta do sistema protegida',
        message: `A pasta "${resolved}" é uma pasta raiz importante do Windows/Usuário e foi bloqueada por segurança.`,
        suggestion: 'Aponte uma subpasta específica dedicada aos saves do GTA VI, nunca a pasta inteira de Documentos, AppData ou do Usuário.'
      });
    }
  }

  // Bloqueia qualquer subpasta de C:\Windows
  const winDir = process.env.SystemRoot || 'C:\\Windows';
  if (isSameOrSubpath(resolved, winDir)) {
    throw new AppError({
      code: 'ERR_DANGEROUS_PATH',
      title: 'Pasta do Windows bloqueada',
      message: `Não é permitido usar pastas dentro do diretório do Windows ("${resolved}").`,
      suggestion: 'Selecione a pasta correta onde o GTA VI armazena os arquivos de save.'
    });
  }

  // Bloqueia sobreposição com a própria pasta de dados do SaveSwitcher
  if (appDataDir && (isSameOrSubpath(resolved, appDataDir) || isSameOrSubpath(appDataDir, resolved))) {
    throw new AppError({
      code: 'ERR_DANGEROUS_PATH',
      title: 'Conflito com a pasta interna do SaveSwitcher',
      message: `A pasta do save do jogo ("${resolved}") conflita com a pasta interna do GTA VI SaveSwitcher ("${appDataDir}").`,
      suggestion: 'Escolha a pasta real de saves do GTA VI, fora da pasta GTAVISaveSwitcher no AppData.'
    });
  }

  return resolved;
}

/**
 * Inspeciona um caminho sem seguir symlinks/junctions (usa lstat).
 */
function inspectPath(targetPath) {
  if (!targetPath) {
    return { exists: false, type: 'missing', target: null };
  }
  try {
    const lstat = fs.lstatSync(targetPath);
    if (lstat.isSymbolicLink()) {
      let linkTarget = null;
      let targetExists = false;
      try {
        linkTarget = fs.readlinkSync(targetPath);
        targetExists = fs.existsSync(targetPath);
      } catch {
        targetExists = false;
      }
      return {
        exists: true,
        type: 'junction',
        isSymbolicLink: true,
        target: linkTarget ? path.resolve(path.dirname(targetPath), linkTarget) : null,
        targetExists
      };
    }
    if (lstat.isDirectory()) {
      return { exists: true, type: 'directory', isSymbolicLink: false, target: null };
    }
    if (lstat.isFile()) {
      return { exists: true, type: 'file', isSymbolicLink: false, target: null };
    }
    return { exists: true, type: 'other', isSymbolicLink: false, target: null };
  } catch (err) {
    if (err && err.code === 'ENOENT') {
      return { exists: false, type: 'missing', isSymbolicLink: false, target: null };
    }
    throw translateSystemError(err, 'inspecionar a pasta', { path: targetPath });
  }
}

/**
 * Lista recursivamente todos os arquivos de uma pasta (ignorando o marcador interno por padrão)
 * e calcula resumo de tamanho, contagem e timestamp mais recente.
 */
function scanDirectory(dirPath, options = {}) {
  const { includeHash = false, ignoreMarker = true } = options;
  const result = {
    exists: false,
    fileCount: 0,
    dirCount: 0,
    totalBytes: 0,
    latestMtimeMs: 0,
    latestMtimeIso: null,
    files: []
  };

  if (!dirPath || !fs.existsSync(dirPath)) {
    return result;
  }

  result.exists = true;

  function walk(currentDir, relBase) {
    const entries = fs.readdirSync(currentDir, { withFileTypes: true });
    for (const entry of entries) {
      if (ignoreMarker && relBase === '' && entry.name === INTERNAL_MARKER_FILE) {
        continue;
      }
      const fullPath = path.join(currentDir, entry.name);
      const relPath = relBase ? path.join(relBase, entry.name) : entry.name;

      if (entry.isDirectory()) {
        result.dirCount += 1;
        walk(fullPath, relPath);
      } else if (entry.isFile()) {
        const stat = fs.statSync(fullPath);
        result.fileCount += 1;
        result.totalBytes += stat.size;
        if (stat.mtimeMs > result.latestMtimeMs) {
          result.latestMtimeMs = stat.mtimeMs;
        }
        const fileInfo = {
          relPath: relPath.replace(/\\/g, '/'),
          size: stat.size,
          mtimeMs: Math.round(stat.mtimeMs)
        };
        if (includeHash) {
          fileInfo.sha256 = hashFile(fullPath);
        }
        result.files.push(fileInfo);
      }
    }
  }

  try {
    walk(dirPath, '');
  } catch (err) {
    throw translateSystemError(err, 'ler os arquivos da pasta', { path: dirPath });
  }

  result.files.sort((a, b) => a.relPath.localeCompare(b.relPath));
  result.latestMtimeIso = result.latestMtimeMs ? new Date(result.latestMtimeMs).toISOString() : null;
  return result;
}

/**
 * Calcula hash SHA-256 de um arquivo em streaming (suporta arquivos grandes sem estourar memória).
 */
function hashFile(filePath) {
  const hash = crypto.createHash('sha256');
  const fd = fs.openSync(filePath, 'r');
  try {
    const buf = Buffer.allocUnsafe(64 * 1024);
    let bytesRead = 0;
    while ((bytesRead = fs.readSync(fd, buf, 0, buf.length, null)) > 0) {
      hash.update(bytesRead === buf.length ? buf : buf.subarray(0, bytesRead));
    }
  } finally {
    fs.closeSync(fd);
  }
  return hash.digest('hex');
}

/**
 * Gera um snapshot leve (relPath, size, mtimeMs) para detectar mudanças entre sessões.
 */
function buildDirectoryFingerprint(dirPath) {
  const scan = scanDirectory(dirPath, { includeHash: false, ignoreMarker: true });
  const hash = crypto.createHash('sha256');
  for (const f of scan.files) {
    hash.update(`${f.relPath}|${f.size}|${f.mtimeMs}\n`);
  }
  return {
    fileCount: scan.fileCount,
    totalBytes: scan.totalBytes,
    latestMtimeMs: scan.latestMtimeMs,
    latestMtimeIso: scan.latestMtimeIso,
    digest: hash.digest('hex'),
    files: scan.files
  };
}

/**
 * Compara dois fingerprints e retorna um resumo legível das diferenças.
 */
function diffFingerprints(beforeFp, afterFp) {
  const beforeMap = new Map((beforeFp?.files || []).map((f) => [f.relPath, f]));
  const afterMap = new Map((afterFp?.files || []).map((f) => [f.relPath, f]));

  const added = [];
  const modified = [];
  const removed = [];

  for (const [relPath, afterFile] of afterMap.entries()) {
    const beforeFile = beforeMap.get(relPath);
    if (!beforeFile) {
      added.push(relPath);
    } else if (beforeFile.size !== afterFile.size || Math.abs(beforeFile.mtimeMs - afterFile.mtimeMs) > 1500) {
      modified.push(relPath);
    }
  }

  for (const relPath of beforeMap.keys()) {
    if (!afterMap.has(relPath)) {
      removed.push(relPath);
    }
  }

  const changed = added.length > 0 || modified.length > 0 || removed.length > 0;
  return {
    changed,
    addedCount: added.length,
    modifiedCount: modified.length,
    removedCount: removed.length,
    totalChanged: added.length + modified.length + removed.length,
    sampleChanged: [...modified, ...added, ...removed].slice(0, 8),
    beforeLatestMtimeIso: beforeFp?.latestMtimeIso || null,
    afterLatestMtimeIso: afterFp?.latestMtimeIso || null,
    isNewer: (afterFp?.latestMtimeMs || 0) > (beforeFp?.latestMtimeMs || 0)
  };
}

/**
 * Verifica espaço livre em disco no caminho informado (Node 18.15+ fs.statfsSync).
 */
function checkDiskSpace(targetPath, requiredBytes) {
  try {
    if (typeof fs.statfsSync !== 'function') {
      return { supported: false, availableBytes: null, enough: true };
    }
    let probePath = path.resolve(targetPath);
    while (!fs.existsSync(probePath)) {
      const parent = path.dirname(probePath);
      if (parent === probePath) break;
      probePath = parent;
    }
    const stats = fs.statfsSync(probePath);
    const availableBytes = Number(stats.bavail) * Number(stats.bsize);
    // Margem de segurança de 10% + 5 MB
    const neededWithMargin = Math.ceil(requiredBytes * 1.1) + 5 * 1024 * 1024;
    return {
      supported: true,
      availableBytes,
      requiredBytes: neededWithMargin,
      enough: availableBytes >= neededWithMargin
    };
  } catch {
    return { supported: false, availableBytes: null, enough: true };
  }
}

/**
 * Testa se algum arquivo dentro da pasta está travado (em uso pelo jogo/outro processo).
 */
function checkDirectoryWritableAndUnlocked(dirPath) {
  if (!dirPath || !fs.existsSync(dirPath)) {
    return { ok: true, lockedFiles: [] };
  }
  const lockedFiles = [];
  function walk(current) {
    let entries;
    try {
      entries = fs.readdirSync(current, { withFileTypes: true });
    } catch (err) {
      lockedFiles.push({ path: current, code: err.code || 'ERR', message: err.message });
      return;
    }
    for (const entry of entries) {
      const fullPath = path.join(current, entry.name);
      if (entry.isDirectory()) {
        walk(fullPath);
      } else if (entry.isFile()) {
        try {
          const fd = fs.openSync(fullPath, 'r+');
          fs.closeSync(fd);
        } catch (err) {
          if (err && (err.code === 'EBUSY' || err.code === 'EPERM' || err.code === 'EACCES')) {
            lockedFiles.push({ path: fullPath, code: err.code, message: err.message });
          }
        }
      }
    }
  }
  walk(dirPath);
  return { ok: lockedFiles.length === 0, lockedFiles };
}

/**
 * Copia recursivamente um diretório preservando timestamps e verifica integridade
 * (contagem de arquivos e soma de bytes).
 */
function copyDirectoryVerified(srcDir, destDir, options = {}) {
  const { ignoreMarker = true, context = 'copiar os arquivos de save' } = options;

  if (!fs.existsSync(srcDir)) {
    throw new AppError({
      code: 'ERR_PATH_NOT_FOUND',
      title: 'Pasta de origem não encontrada',
      message: `A pasta de origem "${srcDir}" não existe.`,
      suggestion: 'Verifique se o caminho informado está correto e acessível.'
    });
  }

  const srcScan = scanDirectory(srcDir, { includeHash: false, ignoreMarker });

  // Checar espaço em disco antes de começar
  const space = checkDiskSpace(destDir, srcScan.totalBytes);
  if (space.supported && !space.enough) {
    throw new AppError({
      code: 'ERR_DISK_FULL',
      title: 'Espaço insuficiente em disco',
      message: `Falta espaço no disco de destino para ${context}. Necessário ~${formatBytes(space.requiredBytes)}, disponível ${formatBytes(space.availableBytes)}.`,
      suggestion: 'Libere espaço em disco ou remova backups antigos na aba "Backups".',
      statusCode: 507,
      details: { srcDir, destDir, availableBytes: space.availableBytes, requiredBytes: space.requiredBytes }
    });
  }

  try {
    fs.mkdirSync(destDir, { recursive: true });

    function copyRecursive(currentSrc, currentDest, relBase) {
      const entries = fs.readdirSync(currentSrc, { withFileTypes: true });
      for (const entry of entries) {
        if (ignoreMarker && relBase === '' && entry.name === INTERNAL_MARKER_FILE) {
          continue;
        }
        const from = path.join(currentSrc, entry.name);
        const to = path.join(currentDest, entry.name);
        const rel = relBase ? path.join(relBase, entry.name) : entry.name;

        if (entry.isDirectory()) {
          fs.mkdirSync(to, { recursive: true });
          copyRecursive(from, to, rel);
        } else if (entry.isFile()) {
          fs.copyFileSync(from, to);
          const stat = fs.statSync(from);
          try {
            fs.utimesSync(to, stat.atime, stat.mtime);
          } catch {
            // Preservar timestamp é best-effort
          }
        }
      }
    }

    copyRecursive(srcDir, destDir, '');
  } catch (err) {
    throw translateSystemError(err, context, { srcDir, destDir });
  }

  // Verificação de integridade pós-cópia
  const destScan = scanDirectory(destDir, { includeHash: false, ignoreMarker });
  if (destScan.fileCount !== srcScan.fileCount || destScan.totalBytes !== srcScan.totalBytes) {
    throw new AppError({
      code: 'ERR_COPY_VERIFICATION_FAILED',
      title: 'Falha na verificação de integridade da cópia',
      message: `Os arquivos copiados não bateram com a origem (origem: ${srcScan.fileCount} arquivos / ${formatBytes(srcScan.totalBytes)}; destino: ${destScan.fileCount} arquivos / ${formatBytes(destScan.totalBytes)}).`,
      suggestion: 'Verifique se o jogo estava gravando arquivos durante a cópia ou se o antivírus colocou algum arquivo em quarentena.',
      statusCode: 500,
      details: {
        srcDir,
        destDir,
        expectedFiles: srcScan.fileCount,
        actualFiles: destScan.fileCount,
        expectedBytes: srcScan.totalBytes,
        actualBytes: destScan.totalBytes
      }
    });
  }

  return destScan;
}

/**
 * Remove APENAS o ponteiro de Junction/Symlink (NUNCA apaga o conteúdo da pasta alvo!).
 */
function removeJunctionOnly(junctionPath) {
  const info = inspectPath(junctionPath);
  if (!info.exists) return;
  if (info.type !== 'junction') {
    throw new AppError({
      code: 'ERR_NOT_A_JUNCTION',
      title: 'Operação abortada por segurança',
      message: `O caminho "${junctionPath}" é uma pasta real, não um Link Simbólico (Junction). A remoção direta foi bloqueada para proteger seus arquivos.`,
      suggestion: 'Faça backup ou confirme a conversão para Junction antes de continuar.'
    });
  }
  try {
    // No Windows, unlinkSync ou rmdirSync remove apenas o reparse point do junction
    try {
      fs.rmdirSync(junctionPath);
    } catch {
      fs.unlinkSync(junctionPath);
    }
  } catch (err) {
    throw translateSystemError(err, 'remover o link simbólico (Junction) antigo', { path: junctionPath });
  }
}

/**
 * Cria um NTFS Directory Junction (não precisa de permissão de Administrador no Windows!).
 */
function createJunction(targetRealDir, junctionPath) {
  const parentDir = path.dirname(junctionPath);
  try {
    fs.mkdirSync(parentDir, { recursive: true });
    fs.mkdirSync(targetRealDir, { recursive: true });
    fs.symlinkSync(path.resolve(targetRealDir), path.resolve(junctionPath), 'junction');
  } catch (err) {
    const code = err && err.code;
    if (code === 'ENOTSUP' || code === 'EINVAL' || code === 'EPERM' || code === 'EXDEV') {
      throw new AppError({
        code: 'ERR_JUNCTION_UNSUPPORTED',
        title: 'Não foi possível criar o Link Simbólico (Junction)',
        message: `O Windows não permitiu criar um Junction em "${junctionPath}" apontando para "${targetRealDir}".`,
        suggestion: 'Verifique se a pasta de saves do jogo está em um disco NTFS (discos FAT32/exFAT ou pastas de rede não suportam Junction) e se o jogo/OneDrive não está travando a pasta. Se preferir, mude para o modo "Cópia Segura" nas Configurações.',
        statusCode: 422,
        details: { targetRealDir, junctionPath },
        cause: err
      });
    }
    throw translateSystemError(err, 'criar o Link Simbólico (Junction)', { targetRealDir, junctionPath });
  }
}

/**
 * Remove um diretório real de forma segura (nunca atravessa symlinks).
 */
function removeRealDirectory(dirPath) {
  const info = inspectPath(dirPath);
  if (!info.exists) return;
  if (info.type === 'junction') {
    removeJunctionOnly(dirPath);
    return;
  }
  try {
    fs.rmSync(dirPath, { recursive: true, force: false, maxRetries: 3, retryDelay: 200 });
  } catch (err) {
    throw translateSystemError(err, 'limpar a pasta de destino', { path: dirPath });
  }
}

/**
 * Grava arquivo JSON de forma atômica (escreve em .tmp e renomeia) para evitar config corrompido.
 */
function writeJsonAtomic(filePath, data) {
  const dir = path.dirname(filePath);
  fs.mkdirSync(dir, { recursive: true });
  const tmpPath = `${filePath}.${process.pid}.${Date.now()}.tmp`;
  try {
    fs.writeFileSync(tmpPath, JSON.stringify(data, null, 2), 'utf8');
    fs.renameSync(tmpPath, filePath);
  } catch (err) {
    try {
      if (fs.existsSync(tmpPath)) fs.unlinkSync(tmpPath);
    } catch {
      // ignore
    }
    throw translateSystemError(err, 'salvar arquivo de configuração', { path: filePath });
  }
}

function readJsonSafe(filePath, fallback = null) {
  try {
    if (!fs.existsSync(filePath)) return fallback;
    const raw = fs.readFileSync(filePath, 'utf8');
    return JSON.parse(raw);
  } catch {
    return fallback;
  }
}

function formatBytes(bytes) {
  if (!bytes || bytes <= 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  let idx = 0;
  let val = bytes;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx += 1;
  }
  return `${val.toFixed(idx === 0 ? 0 : 2)} ${units[idx]}`;
}

function slugify(str) {
  return String(str || 'item')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 32) || 'perfil';
}

module.exports = {
  INTERNAL_MARKER_FILE,
  normalizeWinPath,
  isSameOrSubpath,
  assertSafeGameSavePath,
  inspectPath,
  scanDirectory,
  hashFile,
  buildDirectoryFingerprint,
  diffFingerprints,
  checkDiskSpace,
  checkDirectoryWritableAndUnlocked,
  copyDirectoryVerified,
  removeJunctionOnly,
  createJunction,
  removeRealDirectory,
  writeJsonAtomic,
  readJsonSafe,
  formatBytes,
  slugify
};
