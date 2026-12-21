'use strict';

const fs = require('fs');
const path = require('path');
const { execFile, execFileSync, spawn } = require('child_process');
const { AppError } = require('./errors');

/**
 * Abre o seletor nativo de pastas do Windows (sempre em primeiro plano).
 * @param {string} title
 * @param {string} [initialDir]
 * @returns {Promise<string|null>}
 */
function pickFolderDialog(title = 'Selecione uma pasta', initialDir = '') {
  return new Promise((resolve, reject) => {
    const safeTitle = String(title).replace(/'/g, "''");
    const validInit = initialDir && fs.existsSync(initialDir) ? path.resolve(initialDir) : '';
    const safeInit = validInit.replace(/'/g, "''");

    const script = [
      'Add-Type -AssemblyName System.Windows.Forms',
      '$owner = New-Object System.Windows.Forms.Form',
      '$owner.TopMost = $true',
      '$owner.StartPosition = [System.Windows.Forms.FormStartPosition]::CenterScreen',
      '$owner.ShowInTaskbar = $false',
      '$owner.Opacity = 0',
      '$owner.Width = 1',
      '$owner.Height = 1',
      '$owner.Show()',
      '$owner.Activate()',
      '$dialog = New-Object System.Windows.Forms.FolderBrowserDialog',
      `$dialog.Description = '${safeTitle}'`,
      '$dialog.UseDescriptionForTitle = $true',
      '$dialog.ShowNewFolderButton = $true',
      safeInit ? `$dialog.SelectedPath = '${safeInit}'` : '',
      '$result = $dialog.ShowDialog($owner)',
      '$owner.Close()',
      '$owner.Dispose()',
      'if ($result -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Write-Output $dialog.SelectedPath }'
    ].filter(Boolean).join('; ');

    execFile(
      'powershell.exe',
      ['-NoProfile', '-STA', '-WindowStyle', 'Hidden', '-Command', script],
      { encoding: 'utf8', windowsHide: true },
      (err, stdout) => {
        if (err) {
          return reject(new AppError({
            code: 'ERR_DIALOG_FAILED',
            title: 'Não foi possível abrir o seletor de pastas',
            message: 'O seletor nativo de pastas do Windows falhou ao abrir.',
            suggestion: 'Você pode colar o caminho da pasta diretamente no campo de texto.',
            details: { originalMessage: err.message }
          }));
        }
        const selected = (stdout || '').trim();
        resolve(selected || null);
      }
    );
  });
}

/**
 * Abre o seletor nativo de arquivo executável (.exe / .lnk / .bat) do Windows.
 */
function pickFileDialog(title = 'Selecione o executável do Launcher', initialDir = '') {
  return new Promise((resolve, reject) => {
    const safeTitle = String(title).replace(/'/g, "''");
    const validInit = initialDir && fs.existsSync(initialDir) ? path.resolve(initialDir) : '';
    const safeInit = validInit.replace(/'/g, "''");

    const script = [
      'Add-Type -AssemblyName System.Windows.Forms',
      '$owner = New-Object System.Windows.Forms.Form',
      '$owner.TopMost = $true',
      '$owner.StartPosition = [System.Windows.Forms.FormStartPosition]::CenterScreen',
      '$owner.ShowInTaskbar = $false',
      '$owner.Opacity = 0',
      '$owner.Width = 1',
      '$owner.Height = 1',
      '$owner.Show()',
      '$owner.Activate()',
      '$dialog = New-Object System.Windows.Forms.OpenFileDialog',
      `$dialog.Title = '${safeTitle}'`,
      "$dialog.Filter = 'Executáveis e Scripts (*.exe;*.bat;*.cmd;*.ps1;*.lnk)|*.exe;*.bat;*.cmd;*.ps1;*.lnk|Todos os arquivos (*.*)|*.*'",
      safeInit ? `$dialog.InitialDirectory = '${safeInit}'` : '',
      '$result = $dialog.ShowDialog($owner)',
      '$owner.Close()',
      '$owner.Dispose()',
      'if ($result -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Write-Output $dialog.FileName }'
    ].filter(Boolean).join('; ');

    execFile(
      'powershell.exe',
      ['-NoProfile', '-STA', '-WindowStyle', 'Hidden', '-Command', script],
      { encoding: 'utf8', windowsHide: true },
      (err, stdout) => {
        if (err) {
          return reject(new AppError({
            code: 'ERR_DIALOG_FAILED',
            title: 'Não foi possível abrir o seletor de arquivos',
            message: 'O seletor nativo de arquivos do Windows falhou ao abrir.',
            suggestion: 'Você pode digitar ou colar o caminho diretamente no campo.',
            details: { originalMessage: err.message }
          }));
        }
        const selected = (stdout || '').trim();
        resolve(selected || null);
      }
    );
  });
}

/**
 * Abre uma pasta no Windows Explorer.
 */
function openInExplorer(targetPath) {
  if (!targetPath || !fs.existsSync(targetPath)) {
    throw new AppError({
      code: 'ERR_PATH_NOT_FOUND',
      title: 'Pasta não encontrada',
      message: `A pasta "${targetPath}" não existe no computador.`,
      suggestion: 'Verifique se o caminho está configurado corretamente.'
    });
  }
  const child = spawn('explorer.exe', [path.resolve(targetPath)], {
    detached: true,
    stdio: 'ignore',
    windowsHide: false
  });
  child.unref();
}

/**
 * Abre um arquivo com o aplicativo padrão do Windows (ex.: truekeys.ini).
 */
function openFileDefault(targetPath) {
  if (!targetPath || !fs.existsSync(targetPath) || !fs.statSync(targetPath).isFile()) {
    throw new AppError({
      code: 'ERR_FILE_NOT_FOUND',
      title: 'Arquivo não encontrado',
      message: `O arquivo "${targetPath}" não existe no computador.`,
      suggestion: 'Verifique se o arquivo existe no local esperado.',
      statusCode: 404
    });
  }
  const safePath = path.resolve(targetPath).replace(/"/g, '');
  const child = spawn('cmd.exe', ['/c', `start "" "${safePath}"`], {
    detached: true,
    stdio: 'ignore',
    windowsHide: true,
    windowsVerbatimArguments: true
  });
  child.unref();
}

/**
 * Verifica se processos potencialmente conflitantes (ex: GTA VI ou o próprio executável do launcher)
 * estão rodando no momento.
 * @param {string} [launcherExePath]
 * @returns {Promise<string[]>} Lista de nomes de processos encontrados
 */
function detectRunningGameProcesses(launcherExePath = '') {
  return new Promise((resolve) => {
    const candidates = new Set([
      'gta6.exe',
      'gtavi.exe',
      'playgtavi.exe',
      'playgta6.exe',
      'larp.exe',
      'vodka.exe',
      'game_scarlett_master.exe'
    ]);
    if (launcherExePath) {
      const base = path.basename(launcherExePath).toLowerCase();
      if (base.endsWith('.exe')) {
        candidates.add(base);
      }
    }

    execFile('tasklist.exe', ['/FO', 'CSV', '/NH'], { encoding: 'utf8', windowsHide: true, timeout: 4000 }, (err, stdout) => {
      if (err || !stdout) {
        return resolve([]);
      }
      const running = new Set();
      const lines = stdout.split(/\r?\n/);
      for (const line of lines) {
        const match = line.match(/^"([^"]+)"/);
        if (!match) continue;
        const procName = match[1].toLowerCase();
        if (candidates.has(procName)) {
          running.add(match[1]);
        }
      }
      resolve(Array.from(running));
    });
  });
}

/**
 * Lista executáveis dentro de uma pasta (nível raiz + 1 subnível) para facilitar
 * apontar apenas a pasta do launcher.
 */
function findExecutablesInDir(dirPath) {
  if (!dirPath || !fs.existsSync(dirPath)) {
    return [];
  }
  const results = [];
  const exts = new Set(['.exe', '.bat', '.cmd', '.ps1', '.lnk']);

  function scan(current, depth) {
    let entries = [];
    try {
      entries = fs.readdirSync(current, { withFileTypes: true });
    } catch {
      return;
    }
    for (const entry of entries) {
      const full = path.join(current, entry.name);
      if (entry.isFile()) {
        const ext = path.extname(entry.name).toLowerCase();
        if (exts.has(ext)) {
          const rel = path.relative(dirPath, full);
          results.push({ name: entry.name, relPath: rel, fullPath: full });
        }
      } else if (entry.isDirectory() && depth < 1) {
        scan(full, depth + 1);
      }
    }
  }

  scan(dirPath, 0);

  // Prioriza nomes que parecem launcher / GTA / scripts de inicialização (series-x.cmd etc.)
  const priorityScore = (item) => {
    const lower = item.name.toLowerCase();
    let score = 0;
    if (lower === 'series-x.cmd' || lower === 'series-s.cmd' || lower === 'play.cmd' || lower === 'launch.ps1') score += 65;
    if (lower.includes('launcher')) score += 50;
    if (lower.includes('gta')) score += 40;
    if (lower.includes('rockstar')) score += 35;
    if (lower.includes('play')) score += 25;
    if (lower.includes('configure') || lower.includes('unins') || lower.includes('crash') || lower.includes('redist') || lower.includes('setup')) score -= 60;
    if (!item.relPath.includes(path.sep)) score += 10;
    return score;
  };

  results.sort((a, b) => priorityScore(b) - priorityScore(a) || a.relPath.localeCompare(b.relPath));
  return results;
}

/**
 * Executa o launcher configurado em processo separado (desacoplado).
 */
function launchExecutable(launcherExePath, launcherDir, argsString = '') {
  if (!launcherExePath || !fs.existsSync(launcherExePath)) {
    throw new AppError({
      code: 'ERR_LAUNCHER_NOT_FOUND',
      title: 'Executável do Launcher não encontrado',
      message: `O arquivo do launcher "${launcherExePath || '(não configurado)'}" não foi encontrado.`,
      suggestion: 'Vá em Configurações, aponte a pasta do launcher e selecione o executável (.exe) correto.'
    });
  }

  const ext = path.extname(launcherExePath).toLowerCase();
  const cwd = launcherDir && fs.existsSync(launcherDir) ? launcherDir : path.dirname(launcherExePath);
  const parsedArgs = parseArgs(argsString);

  try {
    let child;
    if (ext === '.bat' || ext === '.cmd') {
      // Abre em nova janela de console visível preservando caminhos com espaços e working directory (/D),
      // e fecha a janela automaticamente quando o script encerrar (evita ficar preso no prompt cmd /k).
      const quotedCwd = `"${cwd.replace(/"/g, '')}"`;
      const quotedExe = `"${path.resolve(launcherExePath).replace(/"/g, '')}"`;
      const extraArgs = argsString && argsString.trim() ? ` ${argsString.trim()}` : '';
      const cmdLine = `start "" /D ${quotedCwd} cmd.exe /c "${quotedExe}${extraArgs}"`;

      child = spawn('cmd.exe', ['/c', cmdLine], {
        cwd,
        detached: true,
        stdio: 'ignore',
        windowsHide: true,
        windowsVerbatimArguments: true
      });
    } else if (ext === '.ps1') {
      const quotedCwd = `"${cwd.replace(/"/g, '')}"`;
      const quotedExe = `"${path.resolve(launcherExePath).replace(/"/g, '')}"`;
      const extraArgs = argsString && argsString.trim() ? ` ${argsString.trim()}` : '';
      const cmdLine = `start "" /D ${quotedCwd} powershell.exe -NoProfile -ExecutionPolicy Bypass -File ${quotedExe}${extraArgs}`;

      child = spawn('cmd.exe', ['/c', cmdLine], {
        cwd,
        detached: true,
        stdio: 'ignore',
        windowsHide: true,
        windowsVerbatimArguments: true
      });
    } else if (ext === '.lnk') {
      const quotedCwd = `"${cwd.replace(/"/g, '')}"`;
      const quotedExe = `"${path.resolve(launcherExePath).replace(/"/g, '')}"`;
      const cmdLine = `start "" /D ${quotedCwd} ${quotedExe}`;

      child = spawn('cmd.exe', ['/c', cmdLine], {
        cwd,
        detached: true,
        stdio: 'ignore',
        windowsHide: true,
        windowsVerbatimArguments: true
      });
    } else {
      child = spawn(launcherExePath, parsedArgs, {
        cwd,
        detached: true,
        stdio: 'ignore',
        windowsHide: false
      });
    }

    child.on('error', () => {
      // Erro assíncrono raro após spawn
    });
    child.unref();
    return { pid: child.pid || null, executable: launcherExePath, cwd };
  } catch (err) {
    throw new AppError({
      code: 'ERR_LAUNCHER_FAILED',
      title: 'Falha ao iniciar o Launcher',
      message: `Não foi possível executar "${launcherExePath}": ${err.message}`,
      suggestion: 'Verifique se o executável não está corrompido ou bloqueado pelo antivírus e se você tem permissão para abri-lo.',
      statusCode: 500,
      details: { launcherExePath, cwd },
      cause: err
    });
  }
}

function parseArgs(str) {
  if (!str || !str.trim()) return [];
  const matches = str.match(/(?:[^\s"]+|"[^"]*")+/g) || [];
  return matches.map((m) => m.replace(/^"(.*)"$/, '$1'));
}

/**
 * Abre o seletor nativo para escolher um arquivo .zip de perfil para importar.
 */
function pickZipFileDialog(title = 'Selecione o arquivo .zip do perfil', initialDir = '') {
  return new Promise((resolve, reject) => {
    const safeTitle = String(title).replace(/'/g, "''");
    const validInit = initialDir && fs.existsSync(initialDir) ? path.resolve(initialDir) : '';
    const safeInit = validInit.replace(/'/g, "''");

    const script = [
      'Add-Type -AssemblyName System.Windows.Forms',
      '$owner = New-Object System.Windows.Forms.Form',
      '$owner.TopMost = $true',
      '$owner.StartPosition = [System.Windows.Forms.FormStartPosition]::CenterScreen',
      '$owner.ShowInTaskbar = $false',
      '$owner.Opacity = 0',
      '$owner.Width = 1',
      '$owner.Height = 1',
      '$owner.Show()',
      '$owner.Activate()',
      '$dialog = New-Object System.Windows.Forms.OpenFileDialog',
      `$dialog.Title = '${safeTitle}'`,
      "$dialog.Filter = 'Pacote de Perfil GTA VI (*.zip)|*.zip|Todos os arquivos (*.*)|*.*'",
      safeInit ? `$dialog.InitialDirectory = '${safeInit}'` : '',
      '$result = $dialog.ShowDialog($owner)',
      '$owner.Close()',
      '$owner.Dispose()',
      'if ($result -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Write-Output $dialog.FileName }'
    ].filter(Boolean).join('; ');

    execFile(
      'powershell.exe',
      ['-NoProfile', '-STA', '-WindowStyle', 'Hidden', '-Command', script],
      { encoding: 'utf8', windowsHide: true },
      (err, stdout) => {
        if (err) {
          return reject(new AppError({
            code: 'ERR_DIALOG_FAILED',
            title: 'Não foi possível abrir o seletor de arquivo .zip',
            message: 'O seletor nativo de arquivos do Windows falhou ao abrir.',
            details: { originalMessage: err.message }
          }));
        }
        const selected = (stdout || '').trim();
        resolve(selected || null);
      }
    );
  });
}

/**
 * Abre o diálogo nativo Salvar Como (.zip) para exportar um perfil.
 */
function saveZipFileDialog(title = 'Exportar Perfil como .zip', defaultFileName = 'perfil-gtavi.zip', initialDir = '') {
  return new Promise((resolve, reject) => {
    const safeTitle = String(title).replace(/'/g, "''");
    const safeFile = String(defaultFileName || 'perfil-gtavi.zip').replace(/'/g, "''");
    const validInit = initialDir && fs.existsSync(initialDir) ? path.resolve(initialDir) : '';
    const safeInit = validInit.replace(/'/g, "''");

    const script = [
      'Add-Type -AssemblyName System.Windows.Forms',
      '$owner = New-Object System.Windows.Forms.Form',
      '$owner.TopMost = $true',
      '$owner.StartPosition = [System.Windows.Forms.FormStartPosition]::CenterScreen',
      '$owner.ShowInTaskbar = $false',
      '$owner.Opacity = 0',
      '$owner.Width = 1',
      '$owner.Height = 1',
      '$owner.Show()',
      '$owner.Activate()',
      '$dialog = New-Object System.Windows.Forms.SaveFileDialog',
      `$dialog.Title = '${safeTitle}'`,
      `$dialog.FileName = '${safeFile}'`,
      "$dialog.Filter = 'Pacote de Perfil GTA VI (*.zip)|*.zip'",
      "$dialog.DefaultExt = 'zip'",
      '$dialog.AddExtension = $true',
      '$dialog.OverwritePrompt = $true',
      safeInit ? `$dialog.InitialDirectory = '${safeInit}'` : '',
      '$result = $dialog.ShowDialog($owner)',
      '$owner.Close()',
      '$owner.Dispose()',
      'if ($result -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Write-Output $dialog.FileName }'
    ].filter(Boolean).join('; ');

    execFile(
      'powershell.exe',
      ['-NoProfile', '-STA', '-WindowStyle', 'Hidden', '-Command', script],
      { encoding: 'utf8', windowsHide: true },
      (err, stdout) => {
        if (err) {
          return reject(new AppError({
            code: 'ERR_DIALOG_FAILED',
            title: 'Não foi possível abrir o diálogo Salvar Como',
            message: 'O seletor nativo de salvamento do Windows falhou ao abrir.',
            details: { originalMessage: err.message }
          }));
        }
        const selected = (stdout || '').trim();
        resolve(selected || null);
      }
    );
  });
}

/**
 * Compacta o conteúdo de `sourceDir` em `destZipPath` usando .NET ZipFile.
 */
function createZipFromDir(sourceDir, destZipPath) {
  const src = path.resolve(sourceDir);
  let dst = path.resolve(destZipPath);
  if (!dst.toLowerCase().endsWith('.zip')) {
    dst += '.zip';
  }
  fs.mkdirSync(path.dirname(dst), { recursive: true });
  const tmpDst = `${dst}.tmp-${Date.now()}`;
  const script = [
    '$ErrorActionPreference = "Stop"',
    'Add-Type -AssemblyName System.IO.Compression',
    'Add-Type -AssemblyName System.IO.Compression.FileSystem',
    'if (Test-Path -LiteralPath $env:GTAVI_ZIP_DST) { Remove-Item -LiteralPath $env:GTAVI_ZIP_DST -Force }',
    '[System.IO.Compression.ZipFile]::CreateFromDirectory($env:GTAVI_ZIP_SRC, $env:GTAVI_ZIP_DST, [System.IO.Compression.CompressionLevel]::Optimal, $false)'
  ].join('; ');
  try {
    execFileSync(
      'powershell.exe',
      ['-NoProfile', '-WindowStyle', 'Hidden', '-Command', script],
      {
        encoding: 'utf8',
        windowsHide: true,
        env: { ...process.env, GTAVI_ZIP_SRC: src, GTAVI_ZIP_DST: tmpDst }
      }
    );
    if (fs.existsSync(dst)) {
      fs.unlinkSync(dst);
    }
    fs.renameSync(tmpDst, dst);
    return dst;
  } catch (err) {
    try { if (fs.existsSync(tmpDst)) fs.unlinkSync(tmpDst); } catch { /* ignore */ }
    throw new AppError({
      code: 'ERR_ZIP_CREATE_FAILED',
      title: 'Falha ao gerar arquivo .zip',
      message: `Não foi possível compactar o perfil em "${dst}": ${err.stderr || err.message}`,
      suggestion: 'Verifique se há espaço livre no disco e permissão de escrita na pasta escolhida.',
      details: { sourceDir: src, destZipPath: dst }
    });
  }
}

/**
 * Extrai um arquivo .zip para `destDir` com validação rigorosa contra Zip Slip.
 */
function extractZipSafe(zipPath, destDir) {
  const src = path.resolve(zipPath);
  const dst = path.resolve(destDir);
  if (!fs.existsSync(src) || !fs.statSync(src).isFile()) {
    throw new AppError({
      code: 'ERR_ZIP_NOT_FOUND',
      title: 'Arquivo .zip não encontrado',
      message: `O arquivo "${src}" não existe.`,
      statusCode: 404
    });
  }
  fs.mkdirSync(dst, { recursive: true });
  const script = [
    '$ErrorActionPreference = "Stop"',
    'Add-Type -AssemblyName System.IO.Compression',
    'Add-Type -AssemblyName System.IO.Compression.FileSystem',
    '$destFull = [System.IO.Path]::GetFullPath($env:GTAVI_ZIP_DST)',
    'if (-not $destFull.EndsWith([System.IO.Path]::DirectorySeparatorChar)) { $destFull += [System.IO.Path]::DirectorySeparatorChar }',
    '$archive = [System.IO.Compression.ZipFile]::OpenRead($env:GTAVI_ZIP_SRC)',
    'try {',
    '  foreach ($entry in $archive.Entries) {',
    '    $rel = $entry.FullName -replace "/", "\\"',
    '    if ([System.IO.Path]::IsPathRooted($rel)) { throw "Caminho absoluto bloqueado no ZIP: $($entry.FullName)" }',
    '    $targetPath = [System.IO.Path]::GetFullPath([System.IO.Path]::Combine($destFull, $rel))',
    '    if (-not $targetPath.StartsWith($destFull, [System.StringComparison]::OrdinalIgnoreCase)) { throw "Caminho inseguro (Zip Slip) bloqueado: $($entry.FullName)" }',
    '    if ([string]::IsNullOrEmpty($entry.Name)) {',
    '      [System.IO.Directory]::CreateDirectory($targetPath) | Out-Null',
    '    } else {',
    '      [System.IO.Directory]::CreateDirectory([System.IO.Path]::GetDirectoryName($targetPath)) | Out-Null',
    '      [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $targetPath, $true)',
    '    }',
    '  }',
    '} finally { $archive.Dispose() }'
  ].join('\n');
  try {
    execFileSync(
      'powershell.exe',
      ['-NoProfile', '-WindowStyle', 'Hidden', '-Command', script],
      {
        encoding: 'utf8',
        windowsHide: true,
        env: { ...process.env, GTAVI_ZIP_SRC: src, GTAVI_ZIP_DST: dst }
      }
    );
  } catch (err) {
    throw new AppError({
      code: 'ERR_ZIP_EXTRACT_FAILED',
      title: 'Falha ao extrair arquivo .zip',
      message: `Não foi possível ler ou extrair "${path.basename(src)}": ${(err.stderr || err.message || '').trim()}`,
      suggestion: 'Verifique se o arquivo é um .zip válido e não está corrompido.',
      statusCode: 400
    });
  }
}

module.exports = {
  pickFolderDialog,
  pickFileDialog,
  pickZipFileDialog,
  saveZipFileDialog,
  createZipFromDir,
  extractZipSafe,
  openInExplorer,
  openFileDefault,
  detectRunningGameProcesses,
  findExecutablesInDir,
  launchExecutable
};
