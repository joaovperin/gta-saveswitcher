'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');
const os = require('os');
const http = require('http');

const { SaveSwitcher } = require('../src/switcher');
const { createServer } = require('../src/server');
const { inspectPath, scanDirectory } = require('../src/fs-utils');
const { findExecutablesInDir, launchExecutable } = require('../src/windows-dialogs');

function makeTempSandbox() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'gtavi-switcher-test-'));
  const dataDir = path.join(root, 'appdata-switcher');
  const gameSaveDir = path.join(root, 'game-saves');
  const launcherDir = path.join(root, 'launcher');
  const importA = path.join(root, 'import-profile-a');
  const importB = path.join(root, 'import-profile-b');
  const meritlineAchDir = path.join(root, 'local-victory', 'Achievements');
  const prevMeritEnv = process.env.GTAVI_SWITCHER_MERITLINE_ACH_DIR;
  process.env.GTAVI_SWITCHER_MERITLINE_ACH_DIR = meritlineAchDir;

  fs.mkdirSync(launcherDir, { recursive: true });
  fs.writeFileSync(path.join(launcherDir, 'RockstarLauncher.exe'), 'mock-exe', 'utf8');

  fs.mkdirSync(path.join(importA, 'slot1'), { recursive: true });
  fs.writeFileSync(path.join(importA, 'SGTA60000'), 'save-A-main-progress', 'utf8');
  fs.writeFileSync(path.join(importA, 'slot1', 'meta.bin'), 'meta-A', 'utf8');

  fs.mkdirSync(importB, { recursive: true });
  fs.writeFileSync(path.join(importB, 'SGTA60000'), 'save-B-modded-progress-longer', 'utf8');

  return {
    root,
    dataDir,
    gameSaveDir,
    launcherDir,
    importA,
    importB,
    meritlineAchDir,
    cleanup() {
      if (prevMeritEnv === undefined) {
        delete process.env.GTAVI_SWITCHER_MERITLINE_ACH_DIR;
      } else {
        process.env.GTAVI_SWITCHER_MERITLINE_ACH_DIR = prevMeritEnv;
      }
      // Remove junctions primeiro se existirem para evitar qualquer problema no rmSync
      for (const maybeLink of [gameSaveDir, meritlineAchDir]) {
        try {
          const info = inspectPath(maybeLink);
          if (info.type === 'junction') {
            fs.rmdirSync(maybeLink);
          }
        } catch {
          // ignore
        }
      }
      fs.rmSync(root, { recursive: true, force: true, maxRetries: 6, retryDelay: 120 });
    }
  };
}

test('Bloqueia caminhos perigosos do sistema com mensagem clara', () => {
  const sb = makeTempSandbox();
  try {
    const switcher = new SaveSwitcher({ dataDir: sb.dataDir });

    assert.throws(
      () => switcher.updateSettings({ gameSaveDir: 'C:\\' }),
      (err) => err.code === 'ERR_DANGEROUS_PATH' && /raiz de um disco/i.test(err.message)
    );

    assert.throws(
      () => switcher.updateSettings({ gameSaveDir: 'C:\\Windows\\System32' }),
      (err) => err.code === 'ERR_DANGEROUS_PATH'
    );

    assert.throws(
      () => switcher.updateSettings({ gameSaveDir: path.join(sb.dataDir, 'subpasta') }),
      (err) => err.code === 'ERR_DANGEROUS_PATH' && /conflita/i.test(err.message)
    );
  } finally {
    sb.cleanup();
  }
});

test('Cria perfis copiando arquivos para o AppData e valida duplicados', async () => {
  const sb = makeTempSandbox();
  try {
    const switcher = new SaveSwitcher({ dataDir: sb.dataDir });

    const resA = await switcher.createProfile({
      name: 'História Principal',
      description: 'Save limpo',
      sourceMode: 'import',
      sourceDir: sb.importA
    });

    assert.equal(resA.copiedFiles, 2);
    const savedFile = path.join(switcher.store.getProfileSaveDir(resA.profile.id), 'SGTA60000');
    assert.equal(fs.readFileSync(savedFile, 'utf8'), 'save-A-main-progress');

    // Rejeita nome duplicado
    await assert.rejects(
      () => switcher.createProfile({ name: 'história principal', sourceMode: 'empty' }),
      (err) => err.code === 'ERR_DUPLICATE_PROFILE'
    );

    // Perfil vazio
    const resEmpty = await switcher.createProfile({
      name: 'Novo Jogo Zero',
      sourceMode: 'empty'
    });
    assert.equal(resEmpty.copiedFiles, 0);
  } finally {
    sb.cleanup();
  }
});

test('Modo Junction NTFS: protege pasta real existente, cria link, grava ao vivo e alterna perfis sem perda', async () => {
  const sb = makeTempSandbox();
  try {
    const launchedCalls = [];
    const switcher = new SaveSwitcher({
      dataDir: sb.dataDir,
      processDetector: async () => [],
      launcherRunner: (exe, dir, args) => {
        launchedCalls.push({ exe, dir, args });
        return { pid: 9999, executable: exe, cwd: dir };
      }
    });

    // Pasta real já existe no jogo com um save prévio
    fs.mkdirSync(sb.gameSaveDir, { recursive: true });
    fs.writeFileSync(path.join(sb.gameSaveDir, 'OLD_GAME_SAVE.dat'), 'old-save-content', 'utf8');

    switcher.updateSettings({
      gameSaveDir: sb.gameSaveDir,
      launcherDir: sb.launcherDir,
      switchMode: 'junction'
    });

    const pA = (await switcher.createProfile({ name: 'Perfil A', sourceMode: 'import', sourceDir: sb.importA })).profile;
    const pB = (await switcher.createProfile({ name: 'Perfil B', sourceMode: 'import', sourceDir: sb.importB })).profile;

    // 1. Primeira tentativa de Play deve PARAR e pedir confirmação porque gameSaveDir é uma pasta real com arquivos!
    const firstTry = await switcher.playProfile(pA.id);
    assert.equal(firstTry.requiresConfirmation, true);
    assert.equal(firstTry.confirmation.reason, 'REAL_DIR_IN_JUNCTION_MODE');
    assert.equal(launchedCalls.length, 0);

    // 2. Confirmando backup_and_replace: faz backup da pasta antiga, ativa Junction para Perfil A e abre o launcher
    const confirmed = await switcher.playProfile(pA.id, { resolution: 'backup_and_replace' });
    assert.equal(confirmed.requiresConfirmation, false);
    assert.equal(launchedCalls.length, 1);
    assert.equal(path.basename(launchedCalls[0].exe), 'RockstarLauncher.exe');

    const linkInfo = inspectPath(sb.gameSaveDir);
    assert.equal(linkInfo.type, 'junction');
    assert.equal(fs.readFileSync(path.join(sb.gameSaveDir, 'SGTA60000'), 'utf8'), 'save-A-main-progress');

    // 3. Simula o GTA VI salvando novo progresso na pasta do jogo -> vai direto pro AppData do Perfil A!
    fs.writeFileSync(path.join(sb.gameSaveDir, 'SGTA60000'), 'save-A-updated-live-by-game', 'utf8');
    assert.equal(
      fs.readFileSync(path.join(switcher.store.getProfileSaveDir(pA.id), 'SGTA60000'), 'utf8'),
      'save-A-updated-live-by-game'
    );

    // 4. Troca para Perfil B: remove apenas o ponteiro do Junction e aponta para Perfil B; Perfil A permanece intacto!
    const switchedB = await switcher.playProfile(pB.id);
    assert.equal(switchedB.requiresConfirmation, false);
    assert.equal(inspectPath(sb.gameSaveDir).type, 'junction');
    assert.equal(fs.readFileSync(path.join(sb.gameSaveDir, 'SGTA60000'), 'utf8'), 'save-B-modded-progress-longer');
    assert.equal(
      fs.readFileSync(path.join(switcher.store.getProfileSaveDir(pA.id), 'SGTA60000'), 'utf8'),
      'save-A-updated-live-by-game'
    );

    // 5. Simula jogo substituindo Junction por uma pasta real -> detectado com confirmação!
    fs.rmdirSync(sb.gameSaveDir);
    fs.mkdirSync(sb.gameSaveDir, { recursive: true });
    fs.writeFileSync(path.join(sb.gameSaveDir, 'SGTA60000'), 'recreated-by-game', 'utf8');

    const detectReplaced = await switcher.switchProfile(pA.id);
    assert.equal(detectReplaced.requiresConfirmation, true);
    assert.equal(detectReplaced.confirmation.reason, 'GAME_REPLACED_JUNCTION');

    // Verifica se backups foram criados (PRE_JUNCTION + PRE_PLAYs)
    const state = switcher.getState();
    assert.ok(state.backups.length >= 3);
  } finally {
    sb.cleanup();
  }
});

test('Modo Cópia Segura: detecta alterações por timestamp, exige confirmação e sincroniza para o perfil correto', async () => {
  const sb = makeTempSandbox();
  try {
    const switcher = new SaveSwitcher({
      dataDir: sb.dataDir,
      processDetector: async () => []
    });

    switcher.updateSettings({
      gameSaveDir: sb.gameSaveDir,
      launcherDir: sb.launcherDir,
      switchMode: 'copy'
    });

    const pA = (await switcher.createProfile({ name: 'Campanha A', sourceMode: 'import', sourceDir: sb.importA })).profile;
    const pB = (await switcher.createProfile({ name: 'Campanha B', sourceMode: 'import', sourceDir: sb.importB })).profile;

    // Aplica Perfil A (gameSaveDir ainda não existia -> aplica direto)
    const applyA = await switcher.switchProfile(pA.id);
    assert.equal(applyA.requiresConfirmation, false);
    assert.equal(inspectPath(sb.gameSaveDir).type, 'directory');
    assert.equal(fs.readFileSync(path.join(sb.gameSaveDir, 'SGTA60000'), 'utf8'), 'save-A-main-progress');

    // Simula jogador avançando no jogo (altera arquivo e timestamp)
    const gameFile = path.join(sb.gameSaveDir, 'SGTA60000');
    fs.writeFileSync(gameFile, 'save-A-chapter-5-completed', 'utf8');
    const future = new Date(Date.now() + 5000);
    fs.utimesSync(gameFile, future, future);

    // Ao tentar trocar para Perfil B, DEVE parar e pedir confirmação mostrando diff e último perfil usado!
    const tryB = await switcher.switchProfile(pB.id);
    assert.equal(tryB.requiresConfirmation, true);
    assert.equal(tryB.confirmation.reason, 'UNSYNCED_GAME_CHANGES');
    assert.equal(tryB.confirmation.lastProfileId, pA.id);
    assert.equal(tryB.confirmation.diff.modifiedCount, 1);

    // Confirmando sync_to_last_profile: grava o progresso em Campanha A (com backup) e coloca Campanha B no jogo!
    const confirmB = await switcher.switchProfile(pB.id, { resolution: 'sync_to_last_profile' });
    assert.equal(confirmB.requiresConfirmation, false);

    assert.equal(
      fs.readFileSync(path.join(switcher.store.getProfileSaveDir(pA.id), 'SGTA60000'), 'utf8'),
      'save-A-chapter-5-completed'
    );
    assert.equal(
      fs.readFileSync(path.join(sb.gameSaveDir, 'SGTA60000'), 'utf8'),
      'save-B-modded-progress-longer'
    );

    // Teste do botão "Verificar Sessão" ao final da jogatina com Campanha B
    fs.writeFileSync(path.join(sb.gameSaveDir, 'NEW_AUTOSAVE.dat'), 'autosave-B', 'utf8');
    const checkSync = await switcher.syncCurrentSession({ confirm: false });
    assert.equal(checkSync.needsConfirmation, true);
    assert.equal(checkSync.profileId, pB.id);

    const doSync = await switcher.syncCurrentSession({ confirm: true, targetProfileId: pB.id });
    assert.equal(doSync.synced, true);
    assert.equal(
      fs.readFileSync(path.join(switcher.store.getProfileSaveDir(pB.id), 'NEW_AUTOSAVE.dat'), 'utf8'),
      'autosave-B'
    );
  } finally {
    sb.cleanup();
  }
});

test('Bloqueia troca se o jogo estiver rodando ou launcher ausente, e restaura backups com segurança', async () => {
  const sb = makeTempSandbox();
  try {
    let fakeRunning = ['GTA6.exe'];
    const switcher = new SaveSwitcher({
      dataDir: sb.dataDir,
      processDetector: async () => fakeRunning
    });

    switcher.updateSettings({ gameSaveDir: sb.gameSaveDir, switchMode: 'junction' });
    const pA = (await switcher.createProfile({ name: 'Save Original', sourceMode: 'import', sourceDir: sb.importA })).profile;

    // 1. Launcher ausente deve falhar ANTES de tocar na pasta do jogo
    await assert.rejects(
      () => switcher.playProfile(pA.id),
      (err) => err.code === 'ERR_LAUNCHER_NOT_FOUND'
    );
    assert.equal(fs.existsSync(sb.gameSaveDir), false);

    // 2. Jogo rodando deve bloquear troca com ERR_GAME_RUNNING
    await assert.rejects(
      () => switcher.switchProfile(pA.id),
      (err) => err.code === 'ERR_GAME_RUNNING' && /GTA6\.exe/.test(err.message)
    );

    // 3. Fecha o jogo, cria backup manual, modifica o perfil e restaura o backup!
    fakeRunning = [];
    const manualBackup = await switcher.createManualBackup({ target: 'profile', profileId: pA.id, note: 'Antes do mod' });
    fs.writeFileSync(path.join(switcher.store.getProfileSaveDir(pA.id), 'SGTA60000'), 'corrupted-by-mod', 'utf8');

    const restored = await switcher.restoreBackup(manualBackup.id, { targetMode: 'original_profile' });
    assert.ok(restored.safetyBackup);
    assert.equal(
      fs.readFileSync(path.join(switcher.store.getProfileSaveDir(pA.id), 'SGTA60000'), 'utf8'),
      'save-A-main-progress'
    );

    // 4. Excluir perfil linkado via Junction desfaz o link primeiro e cria backup PRE_DELETE
    await switcher.switchProfile(pA.id);
    assert.equal(inspectPath(sb.gameSaveDir).type, 'junction');
    const delRes = await switcher.deleteProfile(pA.id);
    assert.ok(delRes.safetyBackup);
    assert.equal(inspectPath(sb.gameSaveDir).exists, false);
    assert.equal(scanDirectory(switcher.store.getBackupSaveDir(delRes.safetyBackup.id)).fileCount, 2);
  } finally {
    sb.cleanup();
  }
});

test('Servidor HTTP responde corretamente a /api/ping, /api/state e erros estruturados', async () => {
  const sb = makeTempSandbox();
  const switcher = new SaveSwitcher({ dataDir: sb.dataDir });
  const server = createServer(switcher, { autoShutdown: false });

  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const port = server.address().port;

  const request = (method, urlPath, body = null) => new Promise((resolve, reject) => {
    const req = http.request({
      hostname: '127.0.0.1',
      port,
      path: urlPath,
      method,
      headers: body ? { 'Content-Type': 'application/json' } : {}
    }, (res) => {
      let data = '';
      res.on('data', (c) => { data += c; });
      res.on('end', () => resolve({ status: res.statusCode, body: JSON.parse(data) }));
    });
    req.on('error', reject);
    if (body) req.write(JSON.stringify(body));
    req.end();
  });

  try {
    const pkgVersion = require('../package.json').version;
    const ping = await request('GET', '/api/ping');
    assert.equal(ping.status, 200);
    assert.equal(ping.body.app, 'gta6-saveswitcher');
    assert.equal(ping.body.version, pkgVersion);

    const state = await request('GET', '/api/state');
    assert.equal(state.status, 200);
    assert.equal(state.body.ok, true);
    assert.equal(state.body.state.appVersion, pkgVersion);
    assert.equal(state.body.state.dataDir, sb.dataDir);

    // Erro estruturado ao enviar pasta perigosa
    const badSettings = await request('POST', '/api/settings', { gameSaveDir: 'C:\\Windows' });
    assert.equal(badSettings.status, 400);
    assert.equal(badSettings.body.ok, false);
    assert.equal(badSettings.body.error.code, 'ERR_DANGEROUS_PATH');
    assert.ok(badSettings.body.error.suggestion);
  } finally {
    await new Promise((resolve) => server.close(resolve));
    sb.cleanup();
  }
});

test('Detecta series-x.cmd com prioridade e executa .cmd em caminho com espaços preservando cwd', async () => {
  const sb = makeTempSandbox();
  try {
    const spacedDir = path.join(sb.root, 'GTA 6 GTA VI', 'larp');
    fs.mkdirSync(spacedDir, { recursive: true });
    const markerOut = path.join(spacedDir, 'ran-ok.txt');

    fs.writeFileSync(path.join(spacedDir, 'configure.cmd'), '@echo off\r\n', 'utf8');
    fs.writeFileSync(
      path.join(spacedDir, 'series-x.cmd'),
      `@echo off\r\necho %CD%> "${markerOut}"\r\nexit /b 0\r\n`,
      'utf8'
    );

    const detected = findExecutablesInDir(spacedDir);
    assert.equal(detected[0].name, 'series-x.cmd');

    launchExecutable(path.join(spacedDir, 'series-x.cmd'), spacedDir, '');

    // Aguarda até 3s pelo arquivo criado pelo .cmd
    const deadline = Date.now() + 3000;
    while (!fs.existsSync(markerOut) && Date.now() < deadline) {
      await new Promise((r) => setTimeout(r, 80));
    }
    assert.equal(fs.existsSync(markerOut), true, 'series-x.cmd deveria ter executado mesmo com espaços no caminho');
    assert.equal(fs.readFileSync(markerOut, 'utf8').trim().toLowerCase(), spacedDir.toLowerCase());
    await new Promise((r) => setTimeout(r, 150));
  } finally {
    sb.cleanup();
  }
});

test('Gerencia múltiplos launchers/builds, alterna pastas de save e inicia o executável selecionado', async () => {
  const sb = makeTempSandbox();
  try {
    const buildADir = path.join(sb.root, 'GimzzyLarpV4');
    const buildBDir = path.join(sb.root, 'MarteLarp');
    const saveDirA = path.join(sb.root, 'saves-gizzmo');
    const saveDirB = path.join(sb.root, 'saves-marte');
    fs.mkdirSync(buildADir, { recursive: true });
    fs.mkdirSync(buildBDir, { recursive: true });
    fs.writeFileSync(path.join(buildADir, 'play.cmd'), '@echo off\r\n', 'utf8');
    fs.writeFileSync(path.join(buildBDir, 'series-x.cmd'), '@echo off\r\n', 'utf8');

    const launchedCalls = [];
    const switcher = new SaveSwitcher({
      dataDir: sb.dataDir,
      processDetector: async () => [],
      launcherRunner: (exe, dir, args) => {
        launchedCalls.push({ exe, dir, args });
        return { pid: 4242, executable: exe, cwd: dir };
      }
    });

    switcher.updateSettings({ switchMode: 'copy' });
    const profile = (await switcher.createProfile({
      name: 'Pacheco',
      sourceMode: 'import',
      sourceDir: sb.importA
    })).profile;

    // Cria launcher Gizzmo v4 (auto-detecta play.cmd e seleciona automaticamente)
    const gizzmo = switcher.createLauncher({
      name: 'Gizzmo v4',
      description: 'Build GimzzyLarp V4',
      launcherDir: buildADir,
      gameSaveDir: saveDirA
    });
    assert.equal(gizzmo.launcherExe, 'play.cmd');
    assert.equal(switcher.getState().selectedLauncherId, gizzmo.id);

    // Rejeita nome duplicado (case-insensitive)
    assert.throws(
      () => switcher.createLauncher({ name: 'gizzmo v4', launcherDir: buildADir }),
      (err) => err.code === 'ERR_DUPLICATE_LAUNCHER'
    );

    // Cria segundo launcher com pasta de save própria e argumentos
    const marte = switcher.createLauncher({
      name: 'Marte Larp',
      launcherDir: buildBDir,
      launcherArgs: '-Intro',
      gameSaveDir: saveDirB,
      selectAfterCreate: false
    });
    assert.equal(marte.launcherExe, 'series-x.cmd');
    assert.equal(switcher.getState().selectedLauncherId, gizzmo.id);

    // Joga com Gizzmo v4 -> aplica save em saveDirA e chama play.cmd
    const playGizzmo = await switcher.playProfile(profile.id);
    assert.equal(playGizzmo.requiresConfirmation, false);
    assert.equal(launchedCalls.length, 1);
    assert.equal(path.basename(launchedCalls[0].exe), 'play.cmd');
    assert.equal(fs.readFileSync(path.join(saveDirA, 'SGTA60000'), 'utf8'), 'save-A-main-progress');
    assert.equal(fs.existsSync(saveDirB), false);

    // Joga passando launcherId=marte.id -> alterna launcher, aplica save em saveDirB e chama series-x.cmd com -Intro
    const playMarte = await switcher.playProfile(profile.id, { launcherId: marte.id });
    assert.equal(playMarte.requiresConfirmation, false);
    assert.equal(launchedCalls.length, 2);
    assert.equal(path.basename(launchedCalls[1].exe), 'series-x.cmd');
    assert.equal(launchedCalls[1].args, '-Intro');
    assert.equal(fs.readFileSync(path.join(saveDirB, 'SGTA60000'), 'utf8'), 'save-A-main-progress');
    assert.equal(switcher.getState().selectedLauncherId, marte.id);

    // Clonar e editar launcher
    const cloned = switcher.duplicateLauncher(marte.id);
    assert.equal(cloned.name, 'Marte Larp (Cópia)');
    const updated = switcher.updateLauncher(cloned.id, { name: 'Marte Beta', launcherArgs: '-Dev' });
    assert.equal(updated.name, 'Marte Beta');
    assert.equal(updated.launcherArgs, '-Dev');

    // Excluir launcher selecionado faz fallback para o primeiro restante
    switcher.deleteLauncher(marte.id);
    const afterDel = switcher.getState();
    assert.equal(afterDel.launchers.length, 2);
    assert.equal(afterDel.selectedLauncherId, gizzmo.id);
    assert.equal(afterDel.launcherStatus.selectedLauncherName, 'Gizzmo v4');
  } finally {
    sb.cleanup();
  }
});

test('Executa script .ps1 em caminho com espaços passando parâmetros corretamente', async () => {
  const sb = makeTempSandbox();
  try {
    const spacedRoot = path.join(sb.root, 'GTA 6 GTA VI', 'GimzzyLarpV4.04');
    const binDir = path.join(spacedRoot, 'bin');
    fs.mkdirSync(binDir, { recursive: true });
    const markerOut = path.join(spacedRoot, 'ps1-args.txt');
    const ps1Path = path.join(binDir, 'launch.ps1');

    fs.writeFileSync(
      ps1Path,
      `param([switch]$SeriesS, [string]$Resolution)\r\nSet-Content -LiteralPath '${markerOut}' -Value "SeriesS=$SeriesS;Resolution=$Resolution;CWD=$PWD"\r\n`,
      'utf8'
    );

    const detected = findExecutablesInDir(spacedRoot);
    assert.ok(detected.some((e) => e.relPath === path.join('bin', 'launch.ps1')));

    launchExecutable(ps1Path, spacedRoot, '-Resolution 2560x1440');

    const deadline = Date.now() + 5000;
    while (!fs.existsSync(markerOut) && Date.now() < deadline) {
      await new Promise((r) => setTimeout(r, 80));
    }
    assert.equal(fs.existsSync(markerOut), true, 'launch.ps1 deveria ter executado com parâmetros');
    const out = fs.readFileSync(markerOut, 'utf8').trim();
    assert.match(out, /SeriesS=False/);
    assert.match(out, /Resolution=2560x1440/);
    assert.ok(out.toLowerCase().includes(spacedRoot.toLowerCase()));
  } finally {
    sb.cleanup();
  }
});

test('TrueKeys: detecta via game-dir.txt, desabilita para modo Controle e reativa no Play sem corromper DLLs', async () => {
  const sb = makeTempSandbox();
  try {
    const gameDir = path.join(sb.root, 'GTA6.Xbox');
    const launcherDir = path.join(sb.root, 'GimzzyLarpV4.8');
    fs.mkdirSync(gameDir, { recursive: true });
    fs.mkdirSync(launcherDir, { recursive: true });

    const origBytes = Buffer.from('ORIGINAL_FFX_LOADER_BINARY');
    const tkBytes = Buffer.from('FAKE_PE_HEADER_truekeys_dll_main_PAYLOAD');
    const mainDll = path.join(gameDir, 'amd_fidelityfx_loader_xbox.dll');
    const origDll = path.join(gameDir, 'amd_fidelityfx_loader_xbox_original.dll');
    const stashedDll = path.join(gameDir, 'amd_fidelityfx_loader_xbox_truekeys.dll');

    fs.writeFileSync(path.join(gameDir, 'game_scarlett_master.exe'), 'exe');
    fs.writeFileSync(mainDll, tkBytes);
    fs.writeFileSync(origDll, origBytes);
    fs.writeFileSync(path.join(launcherDir, 'game-dir.txt'), `${gameDir}\r\n`, 'utf8');
    fs.writeFileSync(path.join(launcherDir, 'play.cmd'), '@echo off\r\n', 'utf8');

    const launchedCalls = [];
    const switcher = new SaveSwitcher({
      dataDir: sb.dataDir,
      processDetector: async () => [],
      launcherRunner: (exe, dir, args) => {
        launchedCalls.push({ exe, dir, args });
        return { pid: 7777, executable: exe, cwd: dir };
      }
    });

    switcher.updateSettings({ switchMode: 'copy' });
    const profile = (await switcher.createProfile({
      name: 'ControleTest',
      sourceMode: 'import',
      sourceDir: sb.importA
    })).profile;

    const launcherMnk = switcher.createLauncher({
      name: 'Gizzmo Teclado',
      launcherDir,
      gameSaveDir: sb.gameSaveDir,
      disableTrueKeys: false
    });
    const launcherPad = switcher.createLauncher({
      name: 'Gizzmo Controle',
      launcherDir,
      gameSaveDir: sb.gameSaveDir,
      disableTrueKeys: true,
      selectAfterCreate: false
    });

    // Estado inicial: TrueKeys instalado e ativo
    let state = switcher.getState();
    assert.equal(state.trueKeysStatus.installed, true);
    assert.equal(state.trueKeysStatus.state, 'enabled');
    assert.equal(state.trueKeysStatus.disableOnPlay, false);

    // Dar Play com launcherPad (disableTrueKeys: true) -> restaura DLL original e guarda TrueKeys
    const resPad = await switcher.playProfile(profile.id, { launcherId: launcherPad.id });
    assert.equal(resPad.requiresConfirmation, false);
    assert.equal(fs.readFileSync(mainDll).equals(origBytes), true);
    assert.equal(fs.existsSync(origDll), false);
    assert.equal(fs.readFileSync(stashedDll).equals(tkBytes), true);
    assert.ok(resPad.steps.some((s) => s.includes('TrueKeys desabilitado')));

    state = switcher.getState();
    assert.equal(state.trueKeysStatus.installed, true);
    assert.equal(state.trueKeysStatus.state, 'disabled');
    assert.equal(state.trueKeysStatus.disableOnPlay, true);

    // Dar Play com launcherMnk (disableTrueKeys: false) -> reativa TrueKeys e restaura _original
    const resMnk = await switcher.playProfile(profile.id, { launcherId: launcherMnk.id });
    assert.equal(resMnk.requiresConfirmation, false);
    assert.equal(fs.readFileSync(mainDll).equals(tkBytes), true);
    assert.equal(fs.readFileSync(origDll).equals(origBytes), true);
    assert.equal(fs.existsSync(stashedDll), false);
    assert.ok(resMnk.steps.some((s) => s.includes('TrueKeys ativado')));

    state = switcher.getState();
    assert.equal(state.trueKeysStatus.state, 'enabled');
    assert.equal(state.trueKeysStatus.disableOnPlay, false);

    // Alternar via updateSettings aplica imediatamente quando o jogo não está rodando
    switcher.updateSettings({ disableTrueKeys: true });
    assert.equal(switcher.getState().trueKeysStatus.state, 'disabled');
    assert.equal(fs.readFileSync(mainDll).equals(origBytes), true);
    switcher.updateSettings({ disableTrueKeys: false });
    assert.equal(switcher.getState().trueKeysStatus.state, 'enabled');
    assert.equal(fs.readFileSync(mainDll).equals(tkBytes), true);

    // Salvar preferência de TrueKeys por perfil tem precedência sobre o launcher
    const profilePad = (await switcher.createProfile({
      name: 'Perfil Controle',
      sourceMode: 'import',
      sourceDir: sb.importB,
      disableTrueKeys: true
    })).profile;
    switcher.updateProfile(profile.id, { disableTrueKeys: false });

    // Mesmo usando launcherMnk (disableTrueKeys: false), profilePad desabilita TrueKeys!
    await switcher.playProfile(profilePad.id, { launcherId: launcherMnk.id });
    assert.equal(switcher.getState().trueKeysStatus.state, 'disabled');
    assert.equal(fs.readFileSync(mainDll).equals(origBytes), true);

    // E usando profile (disableTrueKeys: false) mesmo no launcherPad, reativa TrueKeys!
    await switcher.playProfile(profile.id, { launcherId: launcherPad.id });
    assert.equal(switcher.getState().trueKeysStatus.state, 'enabled');
    assert.equal(fs.readFileSync(mainDll).equals(tkBytes), true);

    // Clonar perfil preserva disableTrueKeys
    const clonedPad = (await switcher.duplicateProfile(profilePad.id)).profile;
    assert.equal(clonedPad.disableTrueKeys, true);
  } finally {
    sb.cleanup();
  }
});

test('DLCs: aplica automaticamente licenses = all no options.ini e LARP_OWNED no bin\\extra-env.txt ao dar Play', async () => {
  const sb = makeTempSandbox();
  try {
    const launcherDir = path.join(sb.root, 'GimzzyLarpV4.8');
    const binDir = path.join(launcherDir, 'bin');
    fs.mkdirSync(binDir, { recursive: true });
    fs.writeFileSync(path.join(launcherDir, 'play.cmd'), '@echo off\r\n', 'utf8');
    fs.writeFileSync(
      path.join(launcherDir, 'options.ini'),
      '; Header comment\r\nframe_rate = 60\r\nkeyboard = on\r\n',
      'utf8'
    );
    fs.writeFileSync(
      path.join(binDir, 'extra-env.txt'),
      '# Extra switches\r\nLARP_SLFG_MATRICES=1\r\n',
      'utf8'
    );

    const switcher = new SaveSwitcher({
      dataDir: sb.dataDir,
      processDetector: async () => [],
      launcherRunner: (exe, dir) => ({ pid: 9999, executable: exe, cwd: dir })
    });
    switcher.updateSettings({ switchMode: 'copy' });
    const profile = (await switcher.createProfile({
      name: 'DlcTest',
      sourceMode: 'import',
      sourceDir: sb.importA
    })).profile;
    switcher.createLauncher({
      name: 'Gizzmo v4.8',
      launcherDir,
      gameSaveDir: sb.gameSaveDir
    });

    // Inicialmente ausente nos dois arquivos
    let state = switcher.getState();
    assert.equal(state.dlcStatus.available, true);
    assert.equal(state.dlcStatus.enabled, false);

    // Dar Play aplica fixo automaticamente sem perder linhas existentes
    const playRes = await switcher.playProfile(profile.id);
    assert.equal(playRes.requiresConfirmation, false);
    assert.ok(playRes.steps.some((s) => s.includes('DLCs garantidas')));

    state = switcher.getState();
    assert.equal(state.dlcStatus.enabled, true);
    assert.equal(state.dlcStatus.hasOptionsLicense, true);
    assert.equal(state.dlcStatus.hasExtraEnvOwned, true);

    const optAfterOn = fs.readFileSync(path.join(launcherDir, 'options.ini'), 'utf8');
    const envAfterOn = fs.readFileSync(path.join(binDir, 'extra-env.txt'), 'utf8');
    assert.match(optAfterOn, /frame_rate = 60/);
    assert.match(optAfterOn, /licenses = all/);
    assert.match(envAfterOn, /LARP_SLFG_MATRICES=1/);
    assert.match(envAfterOn, /LARP_OWNED=9PN4LLBR8RCH,9PLVSSH8849X/);
  } finally {
    sb.cleanup();
  }
});

test('Achievements: detecta Meritline, isola progresso por perfil (game + Meritline dir) e alterna Achievements.dll por perfil', async () => {
  const sb = makeTempSandbox();
  try {
    const larpDataDir = path.join(sb.root, 'GimzzyData');
    const gameSaveDir = path.join(larpDataDir, '7952987A', 'saves');
    const launcherDir = path.join(sb.root, 'LauncherAch');
    const modsDir = path.join(launcherDir, 'mods');
    const launcherExe = path.join(launcherDir, 'launcher.cmd');
    fs.mkdirSync(modsDir, { recursive: true });
    fs.writeFileSync(launcherExe, '@echo off\r\n');
    const activeDll = path.join(modsDir, 'Achievements.dll');
    const disabledDll = path.join(modsDir, 'Achievements.dll.disabled');
    fs.writeFileSync(activeDll, 'FAKE_PE_meritline.invalid_HOST');

    const switcher = new SaveSwitcher({
      dataDir: sb.dataDir,
      processDetector: async () => [],
      launcherRunner: () => ({ pid: 7777, executable: launcherExe, cwd: launcherDir })
    });
    switcher.updateSettings({
      gameSaveDir,
      launcherDir,
      launcherExe: 'launcher.cmd',
      switchMode: 'junction',
      autoBackupBeforePlay: false
    });

    const { profile: pA } = await switcher.createProfile({ name: 'Perfil A', sourceMode: 'empty' });
    const { profile: pB } = await switcher.createProfile({ name: 'Perfil B', sourceMode: 'empty', disableAchievements: true });

    // Escreve progresso diferente em cada perfil
    const achA = switcher.store.getProfileAchievementsDir(pA.id);
    const achB = switcher.store.getProfileAchievementsDir(pB.id);
    fs.mkdirSync(achA, { recursive: true });
    fs.mkdirSync(achB, { recursive: true });
    fs.writeFileSync(path.join(achA, 'progress.txt'), '# id pct at\n1 100 1765000001\n2 100 1765000002\n3 50 0\n');
    fs.writeFileSync(path.join(achB, 'progress.txt'), '# id pct at\n1 100 1765000001\n');

    let state = switcher.getState();
    assert.equal(state.achievementsStatus.installed, true);
    assert.equal(state.achievementsStatus.state, 'enabled');
    assert.equal(state.achievementsStatus.provider, 'meritline');
    const stA = state.profiles.find((p) => p.id === pA.id);
    const stB = state.profiles.find((p) => p.id === pB.id);
    assert.equal(stA.achievementsUnlocked, 2);
    assert.equal(stA.achievementsTotal, 54);
    assert.equal(stB.achievementsUnlocked, 1);

    // Ativa Perfil A: tanto data/achievements quanto Meritline (%LOCALAPPDATA%\victory\Achievements) viram junction para Perfil A
    await switcher.playProfile(pA.id);
    const gameAchDir = path.join(larpDataDir, 'achievements');
    assert.equal(fs.existsSync(activeDll), true);
    assert.equal(fs.existsSync(disabledDll), false);
    assert.equal(inspectPath(gameAchDir).type, 'junction');
    assert.equal(inspectPath(sb.meritlineAchDir).type, 'junction');
    assert.match(fs.readFileSync(path.join(gameAchDir, 'progress.txt'), 'utf8'), /2 100 1765000002/);
    assert.match(fs.readFileSync(path.join(sb.meritlineAchDir, 'progress.txt'), 'utf8'), /2 100 1765000002/);

    // Ativa Perfil B (disableAchievements: true): junctions mudam para Perfil B e DLL é pausada
    await switcher.playProfile(pB.id);
    assert.equal(fs.existsSync(activeDll), false);
    assert.equal(fs.existsSync(disabledDll), true);
    const progB = fs.readFileSync(path.join(sb.meritlineAchDir, 'progress.txt'), 'utf8');
    assert.doesNotMatch(progB, /2 100 1765000002/);
    assert.match(progB, /1 100 1765000001/);

    // Volta pro Perfil A: DLL é reativada automaticamente
    await switcher.playProfile(pA.id);
    assert.equal(fs.existsSync(activeDll), true);
    assert.equal(fs.existsSync(disabledDll), false);
    assert.match(fs.readFileSync(path.join(sb.meritlineAchDir, 'progress.txt'), 'utf8'), /2 100 1765000002/);

    // Leitura detalhada de conquistas e pin/unpin (compatível com pinned-achievements.txt do Meritline)
    const pinOn = switcher.toggleProfileAchievementPin(pA.id, 14);
    assert.equal(pinOn.pinned, true);
    assert.deepEqual(pinOn.pinnedIds, [14]);
    const detailA = switcher.getProfileAchievements(pA.id);
    assert.equal(detailA.unlocked, 2);
    assert.equal(detailA.total, 54);
    assert.deepEqual(detailA.pinnedIds, [14]);
    assert.equal(detailA.entries.length, 3);
    assert.equal(detailA.entries.find((e) => e.id === 3)?.pct, 50);
    const pinOff = switcher.toggleProfileAchievementPin(pA.id, 14);
    assert.equal(pinOff.pinned, false);
    assert.deepEqual(pinOff.pinnedIds, []);
  } finally {
    sb.cleanup();
  }
});

test('Exportar e Importar Perfil (.zip): empacota save + achievements + metadados e importa preservando tudo', async () => {
  const sb = makeTempSandbox();
  try {
    const switcher = new SaveSwitcher({
      dataDir: sb.dataDir,
      processDetector: async () => []
    });

    const created = await switcher.createProfile({
      name: 'Campanha Pacheco',
      description: 'Save 100% compartilhado',
      color: '#00e5ff',
      sourceMode: 'import',
      sourceDir: sb.importA,
      disableTrueKeys: true,
      disableAchievements: false
    });
    const orig = created.profile;

    // Adiciona achievements + pin + log (log não deve ser incluído no zip)
    const origAchDir = switcher.store.getProfileAchievementsDir(orig.id);
    fs.mkdirSync(origAchDir, { recursive: true });
    fs.writeFileSync(path.join(origAchDir, 'progress.txt'), '# id pct at\n1 100 1765000001\n6 100 1765000006\n', 'utf8');
    fs.writeFileSync(path.join(origAchDir, 'pinned-achievements.txt'), '14\n', 'utf8');
    fs.writeFileSync(path.join(origAchDir, 'achievements.log'), 'debug-only-log\n', 'utf8');

    const zipOut = path.join(sb.root, 'exports', 'campanha-pacheco.zip');
    const exp = await switcher.exportProfileZip(orig.id, zipOut);
    assert.equal(fs.existsSync(exp.zipPath), true);
    assert.equal(exp.saveFiles, 2);
    assert.equal(exp.includesAchievements, true);
    assert.equal(exp.achievementsUnlocked, 2);
    assert.ok(exp.zipSizeBytes > 0);

    // Importa de volta no mesmo app -> deve resolver conflito de nome automaticamente e restaurar save + achievements + metadados
    const imp = await switcher.importProfileZip(exp.zipPath);
    assert.equal(imp.fromPackage, true);
    assert.equal(imp.profile.name, 'Campanha Pacheco (Importado)');
    assert.equal(imp.profile.description, 'Save 100% compartilhado');
    assert.equal(imp.profile.color, '#00e5ff');
    assert.equal(imp.profile.disableTrueKeys, true);
    assert.equal(imp.profile.disableAchievements, false);
    assert.equal(imp.copiedFiles, 2);
    assert.equal(imp.importedAchievements, true);
    assert.equal(imp.achievementsUnlocked, 2);

    const impSaveDir = switcher.store.getProfileSaveDir(imp.profile.id);
    assert.equal(fs.readFileSync(path.join(impSaveDir, 'SGTA60000'), 'utf8'), 'save-A-main-progress');
    assert.equal(fs.readFileSync(path.join(impSaveDir, 'slot1', 'meta.bin'), 'utf8'), 'meta-A');

    const impAch = switcher.getProfileAchievements(imp.profile.id);
    assert.equal(impAch.unlocked, 2);
    assert.deepEqual(impAch.pinnedIds, [14]);
    assert.equal(fs.existsSync(path.join(switcher.store.getProfileAchievementsDir(imp.profile.id), 'achievements.log')), false);
  } finally {
    sb.cleanup();
  }
});

test('Playtime estimado por perfil: soma sessões automaticamente, permite edição manual e preserva no .zip', async () => {
  const sb = makeTempSandbox();
  try {
    let running = [];
    const switcher = new SaveSwitcher({
      dataDir: sb.dataDir,
      processDetector: async () => running,
      launcherRunner: (exe, dir) => ({ pid: 5555, executable: exe, cwd: dir })
    });
    switcher.updateSettings({
      gameSaveDir: sb.gameSaveDir,
      launcherDir: sb.launcherDir,
      switchMode: 'copy',
      autoBackupBeforePlay: false
    });

    const { profile: pA } = await switcher.createProfile({
      name: 'Campanha Principal',
      sourceMode: 'import',
      sourceDir: sb.importA,
      playtimeSeconds: 3600 // 1h inicial manual
    });

    // Inicia jogo -> arma tracker
    await switcher.playProfile(pA.id);
    const t0 = 1_700_000_000_000;
    switcher.armPlaytimeTracker(pA.id, t0);

    // Jogo abriu em t0 + 2s
    running = ['larp.exe'];
    await switcher.tickPlaytimeTracker(t0 + 2000);

    // Após 45s de jogo -> flush automático (>30s) soma +45s e conta 1 sessão
    await switcher.tickPlaytimeTracker(t0 + 47000);
    let stored = switcher.store.getProfileRaw(pA.id);
    assert.equal(stored.playtimeSeconds, 3645);
    assert.equal(stored.playtimeSessions, 1);

    // Jogo fechou após mais 15s (sessão total de 60s) -> soma +15s finais
    running = [];
    await switcher.tickPlaytimeTracker(t0 + 62000);
    stored = switcher.store.getProfileRaw(pA.id);
    assert.equal(stored.playtimeSeconds, 3660);
    assert.equal(stored.playtimeSessions, 1);
    assert.equal(stored.lastSessionSeconds, 60);

    // Edição manual por perfil (ex: ajustar para 5h 30m = 19800s)
    switcher.updateProfile(pA.id, { playtimeSeconds: 19800 });
    assert.equal(switcher.store.getProfileRaw(pA.id).playtimeSeconds, 19800);

    // Clonar e Exportar/Importar .zip preservam o playtime
    const { profile: cloned } = await switcher.duplicateProfile(pA.id);
    assert.equal(cloned.playtimeSeconds, 19800);

    const zipOut = path.join(sb.root, 'pt-share.zip');
    await switcher.exportProfileZip(pA.id, zipOut);
    const imp = await switcher.importProfileZip(zipOut);
    assert.equal(imp.profile.playtimeSeconds, 19800);
  } finally {
    sb.cleanup();
  }
});


