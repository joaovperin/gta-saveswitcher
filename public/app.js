'use strict';

const COLORS = ['#ff2e93', '#00e5ff', '#ff9f1c', '#9b5de5', '#00f5a0', '#ff595e'];

let appState = null;
let selectedProfileId = null;
let selectedLauncherId = null;
let lastErrorPayload = null;
let pendingConfirmAction = null;
let pendingRestoreBackup = null;
let cachedLogs = [];
let achViewingProfileId = null;
let achFilter = 'all';
let achSort = 'game';
let achSearch = '';
let achLang = (() => {
  try { return localStorage.getItem('gtavi_saveswitcher_ach_lang') === 'en' ? 'en' : 'pt'; } catch { return 'pt'; }
})();
let cachedAchievementsData = null;

const ACHIEVEMENTS_CATALOG = [
  { id: 1, score: 5, pt: ['Como no paraíso', 'Conclua a missão “Grande pescaria”.'], en: ['Like paradise', 'Complete the “Big Catch” mission.'] },
  { id: 2, score: 20, pt: ['Paraíso perdido', 'Conclua o capítulo 1.'], en: ['Paradise lost', 'Complete Chapter 1.'] },
  { id: 3, score: 20, pt: ['Sexo, festas e dinheiro sujo', 'Conclua o capítulo 2.'], en: ['Sex, parties and drug money', 'Complete Chapter 2.'] },
  { id: 4, score: 20, pt: ['Vice City, bebê!', 'Conclua o capítulo 3.'], en: ['Vice City, baby!', 'Complete Chapter 3.'] },
  { id: 5, score: 20, pt: ['Estou no topo do mundo, mãe', 'Conclua o capítulo 4.'], en: ['Top of the world, Mom', 'Complete Chapter 4.'] },
  { id: 6, score: 50, pt: ['Saiba a hora de sair', 'Conclua a última missão.'], en: ['Know when to quit', 'Complete the final mission.'] },
  { id: 7, score: 10, pt: ['Você confia em mim?', 'Conclua a missão “Exercício matinal”.'], en: ['Do you trust me?', 'Complete the “Morning Exercise” mission.'] },
  { id: 8, score: 25, pt: ['Quebre a banca', 'Conclua a missão “Assalto ao cartel”.'], en: ['Break the bank', 'Complete the “Cartel Heist” mission.'] },
  { id: 9, score: 15, pt: ['Assuntos de família', 'Conclua a missão “Brincadeiras de adulto”.'], en: ['Family matters', 'Complete the “Adult Games” mission.'] },
  { id: 10, score: 15, pt: ['Mude o disco', 'Conclua a missão “A atração principal”.'], en: ['Change the record', 'Complete the “Main Attraction” mission.'] },
  { id: 11, score: 25, pt: ['Preparação para o voo', 'Conclua a missão de confronto no aeroporto.'], en: ['Preflight preparation', 'Complete the airport confrontation mission.'] },
  { id: 12, score: 25, pt: ['Tempestade de neve', 'Conclua a missão “Operação Fúria Animal”.'], en: ['Snowstorm', 'Complete the “Operation Animal Fury” mission.'] },
  { id: 13, score: 100, pt: ['A longa estrada', 'Conclua 100% do jogo.'], en: ['The long road', 'Complete the game 100%.'] },
  { id: 14, score: 40, pt: ['Loucos por manobras', 'Realize 250 manobras.'], en: ['Stunt enthusiasts', 'Perform 250 stunts.'] },
  { id: 15, score: 20, pt: ['Interesses variados', 'Experimente cada tipo de atividade uma vez.'], en: ['Wide interests', 'Try every type of activity once.'] },
  { id: 16, score: 40, pt: ['Atirador', 'Obtenha ouro em todos os desafios de tiro.'], en: ['Marksman', 'Earn gold in every shooting range challenge.'] },
  { id: 17, score: 15, pt: ['Top Fun', 'Vença todas as corridas Top Fun.'], en: ['Top Fun', 'Win all Top Fun races.'] },
  { id: 18, score: 20, pt: ['Dinheiro, não fama', 'Vença 20 corridas diferentes.'], en: ['Money, not fame', 'Win 20 different races.'] },
  { id: 19, score: 10, pt: ['Pescaria certeira', 'Vença Cal na competição de pesca.'], en: ['Hooked', 'Beat Cal in the fishing competition.'] },
  { id: 20, score: 10, pt: ['Mãos habilidosas', 'Conclua um jogo de fliperama.'], en: ['Skilled hands', 'Complete an arcade game.'] },
  { id: 21, score: 15, pt: ['Caminho da reabilitação', 'Conclua a última missão de Andy.'], en: ['Road to rehabilitation', "Complete Andy's final mission."] },
  { id: 22, score: 15, pt: ['Precisaremos de um barco maior', 'Conclua a última missão de Kenton.'], en: ['We need a bigger boat', "Complete Kenton's final mission."] },
  { id: 23, score: 15, pt: ['Cavaleiro solitário', 'Conclua a última missão de Billy.'], en: ['Lone rider', "Complete Billy's final mission."] },
  { id: 24, score: 30, pt: ['Estranhos e excêntricos', 'Conclua 8 sequências de missões de moradores de Leonida.'], en: ['Strangers and eccentrics', 'Complete 8 mission chains for Leonida residents.'] },
  { id: 25, score: 20, pt: ['Oferta e demanda', 'Conclua a última missão de Randy.'], en: ['Supply and demand', "Complete Randy's final mission."] },
  { id: 26, score: 15, pt: ['Girando sem parar', 'Conclua a última missão de Tyrone.'], en: ['Round and round', "Complete Tyrone's final mission."] },
  { id: 27, score: 10, pt: ['Mais positividade', 'Medite em todos os locais de Leonida.'], en: ['More positivity', 'Meditate at every meditation spot in Leonida.'] },
  { id: 28, score: 15, pt: ['Jogo limpo', 'Cace um animal único a pedido de Bret.'], en: ['Fair game', 'Hunt a unique animal for Bret.'] },
  { id: 29, score: 30, pt: ['Não mexa no baralho', 'Colete 3 conjuntos de cartas colecionáveis.'], en: ['Hands off the deck', 'Collect 3 sets of collectible cards.'] },
  { id: 30, score: 30, pt: ['Sondagem', 'Use o aplicativo WAiNK em 100 locais.'], en: ['Probing', 'Use the WAiNK app at 100 locations.'] },
  { id: 31, score: 5, pt: ['Por último', 'Conclua 50 desafios.'], en: ['Last but not least', 'Complete 50 challenges.'] },
  { id: 32, score: 20, pt: ['Casal quente', 'Escape de uma perseguição com 4 estrelas junto do parceiro.'], en: ['Hot couple', 'Escape a four-star wanted level with your partner.'] },
  { id: 33, score: 20, pt: ['Terapia de compras', 'Roube 3 lojas seguidas com o parceiro sem perder o nível de procurado.'], en: ['Retail therapy', 'Rob 3 stores in a row with your partner without losing your wanted level.'] },
  { id: 34, score: 20, pt: ['Olho treinado', 'Encontre 100 veículos.'], en: ['Sharp eye', 'Find 100 vehicles.'] },
  { id: 35, score: 10, pt: ['Gatilho rápido', 'Elimine 5 inimigos durante uma única concentração de combate.'], en: ['Quick draw', 'Take down 5 enemies during one use of combat focus.'] },
  { id: 36, score: 10, pt: ['Prenda-me se puder', 'Faça uma decolagem não planejada do aeroporto.'], en: ['Catch me if you can', 'Make an unplanned takeoff from the airport.'] },
  { id: 37, score: 10, pt: ['Amigo dos tanques', 'Está quente dentro desses Rhinos.'], en: ['Tank expert', "It's hot inside those Rhinos."] },
  { id: 38, score: 10, pt: ['Invisível', 'Roube uma joalheria sem ser detectado.'], en: ['Invisible', 'Rob a jewelry store without being detected.'] },
  { id: 39, score: 40, pt: ['Saque máximo', 'Roube 5 cofres de bancos e escape.'], en: ['Maximum withdrawal', 'Rob 5 bank vaults and escape.'] },
  { id: 40, score: 10, pt: ['Ataque relâmpago', 'Roube um carro-forte e escape.'], en: ['Classic blitz', 'Rob an armored van and escape.'] },
  { id: 41, score: 20, pt: ['Estado de boas vibrações', 'Visite todos os cantos de Leonida.'], en: ['State of good vibes', 'Visit every corner of Leonida.'] },
  { id: 42, score: 20, pt: ['Controle de pragas', 'Roube o esconderijo de cada gangue.'], en: ['Pest control', "Rob every gang's hideout."] },
  { id: 43, score: 5, pt: ['No começo…', 'Beba um coquetel com vista para Ocean Beach.'], en: ['In the beginning…', 'Drink a cocktail overlooking Ocean Beach.'] },
  { id: 44, score: 5, pt: ['Reforma completa', 'Saia de uma concessionária quebrando a vitrine.'], en: ['Major renovation', 'Drive out of a dealership through its window.'] },
  { id: 45, score: 5, pt: ['Vamos jogar boliche', 'Limpe o clube de boliche dos Colts.'], en: ["Let's go bowling", "Clear the Colts' bowling club."] },
  { id: 46, score: 5, pt: ['Recorde pessoal', 'Conjunto para dois.'], en: ['Personal best', 'A set for two.'] },
  { id: 47, score: 5, pt: ['Julgue pelas ações', 'Decisões tomadas (boas e ruins).'], en: ['Judge by actions', 'Decisions made (good and bad).'] },
  { id: 48, score: 5, pt: ['Foi só azar', 'Tentativa número dois.'], en: ['Just unlucky', 'Attempt number two.'] },
  { id: 49, score: 5, pt: ['A verdade está por aí', 'O que foi isso?'], en: ['The truth is out there', 'What was that?'] },
  { id: 50, score: 5, pt: ['Pinos de boliche', 'Atinja pedestres enquanto passa de veículo.'], en: ['Bowling pins', 'Hit pedestrians while driving past.'] },
  { id: 51, score: 20, pt: ['Cada centavo conta', 'Ganhe $250.000 lavando notas marcadas com contatos.'], en: ['Every penny counts', 'Earn $250,000 laundering marked bills through contacts.'] },
  { id: 52, score: 15, pt: ['Gastador', 'Gaste $100.000 em lojas.'], en: ['Big spender', 'Spend $100,000 in stores.'] },
  { id: 53, score: 15, pt: ['Caixinhas', 'Compre todas as garagens à venda.'], en: ['Little boxes', 'Buy every garage for sale.'] },
  { id: 54, score: 15, pt: ['Estou chegando', 'Registre 10 veículos no aplicativo Scooter Bros.'], en: ["I'll be there soon", 'Register 10 vehicles using the Scooter Bros app.'] }
];

// ========================
// API & ERROR HANDLING
// ========================
async function api(url, options = {}) {
  const { method = 'GET', body = null, loadingMsg = null } = options;
  if (loadingMsg) showLoading(loadingMsg);
  try {
    const res = await fetch(url, {
      method,
      headers: body ? { 'Content-Type': 'application/json' } : undefined,
      body: body ? JSON.stringify(body) : undefined
    });
    const data = await res.json().catch(() => ({
      ok: false,
      error: {
        code: 'ERR_INVALID_RESPONSE',
        title: 'Resposta inesperada do servidor local',
        message: `O servidor respondeu com status HTTP ${res.status}.`,
        suggestion: 'Recarregue a janela (F5) ou reinicie o GTA VI SaveSwitcher.'
      }
    }));

    if (!res.ok || !data.ok) {
      showErrorModal(data.error || {
        code: 'ERR_REQUEST_FAILED',
        title: 'Falha na operação',
        message: 'Não foi possível concluir a ação solicitada.'
      });
      return null;
    }

    if (data.state) {
      appState = data.state;
      renderAll();
    }
    return data;
  } catch (err) {
    showErrorModal({
      code: 'ERR_CONNECTION_LOST',
      title: 'Conexão perdida com o serviço local',
      message: 'Não foi possível comunicar com o servidor local do GTA VI SaveSwitcher.',
      suggestion: 'Feche esta janela e abra novamente pelo atalho "GTA VI SaveSwitcher".',
      details: { originalMessage: err.message }
    });
    return null;
  } finally {
    if (loadingMsg) hideLoading();
  }
}

function showErrorModal(err) {
  lastErrorPayload = err;
  document.getElementById('emTitle').textContent = err.title || 'Erro na operação';
  document.getElementById('emCode').textContent = err.code || 'ERR_UNKNOWN';
  document.getElementById('emMessage').textContent = err.message || 'Algo deu errado.';

  const rbEl = document.getElementById('emRollback');
  if (err.rollbackStatus === 'RESTORED') {
    rbEl.textContent = '✓ Rollback automático concluído: seus arquivos originais foram restaurados intactos.';
    rbEl.classList.remove('hidden');
  } else if (err.rollbackStatus && err.rollbackStatus.startsWith('FAILED_ROLLBACK_AT:')) {
    rbEl.textContent = `⚠️ Atenção: seus arquivos originais ficaram salvos em ${err.rollbackStatus.replace('FAILED_ROLLBACK_AT:', '')}`;
    rbEl.classList.remove('hidden');
  } else {
    rbEl.classList.add('hidden');
  }

  const sugWrap = document.getElementById('emSuggestionWrap');
  if (err.suggestion) {
    document.getElementById('emSuggestion').textContent = err.suggestion;
    sugWrap.classList.remove('hidden');
  } else {
    sugWrap.classList.add('hidden');
  }

  document.getElementById('emTechDetails').textContent = JSON.stringify(err, null, 2);
  openModal('errorModal');
}

function showToast(title, message = '', type = 'success') {
  const container = document.getElementById('toastContainer');
  const el = document.createElement('div');
  el.className = `toast ${type === 'warn' ? 'toast-warn' : ''}`;
  el.innerHTML = `<strong>${escapeHtml(title)}</strong>${message ? `<p>${escapeHtml(message)}</p>` : ''}`;
  container.appendChild(el);
  setTimeout(() => {
    el.style.opacity = '0';
    el.style.transform = 'translateY(8px)';
    el.style.transition = 'all 0.25s ease';
    setTimeout(() => el.remove(), 260);
  }, 5200);
}

function showLoading(text = 'Processando...') {
  document.getElementById('loadingText').textContent = text;
  document.getElementById('loadingOverlay').classList.remove('hidden');
}

function hideLoading() {
  document.getElementById('loadingOverlay').classList.add('hidden');
}

function openModal(id) {
  document.getElementById(id).classList.remove('hidden');
}

function closeModal(id) {
  document.getElementById(id).classList.add('hidden');
}

// ========================
// FORMATTING HELPERS
// ========================
function escapeHtml(str) {
  return String(str || '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function formatDate(iso) {
  if (!iso) return '—';
  try {
    return new Date(iso).toLocaleString('pt-BR', {
      day: '2-digit',
      month: '2-digit',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit'
    });
  } catch {
    return iso;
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

function formatPlaytime(seconds) {
  const s = Math.max(0, Math.floor(Number(seconds) || 0));
  if (s === 0) return '0m';
  if (s < 60) return '< 1m';
  const totalMins = Math.floor(s / 60);
  const hours = Math.floor(totalMins / 60);
  const mins = totalMins % 60;
  if (hours === 0) return `${mins}m`;
  return `${hours}h ${String(mins).padStart(2, '0')}m`;
}

// ========================
// RENDERING
// ========================
function renderAll() {
  if (!appState) return;
  const { config, profiles, backups, launchers = [], gameSaveStatus, launcherStatus } = appState;

  if (!selectedProfileId || !profiles.some((p) => p.id === selectedProfileId)) {
    selectedProfileId = config.selectedProfileId || (profiles[0] ? profiles[0].id : null);
  }

  selectedLauncherId = appState.selectedLauncherId || config.selectedLauncherId || (launchers[0] ? launchers[0].id : null);

  // Versão do SaveSwitcher
  if (appState.appVersion) {
    const versionTag = `v${appState.appVersion}`;
    const sidebarVer = document.getElementById('sidebarAppVersion');
    if (sidebarVer) sidebarVer.textContent = versionTag;
    const secretSummary = document.getElementById('secretSettingsSummary');
    if (secretSummary) secretSummary.textContent = `${versionTag} • Opções internas`;
    document.title = `GTA VI SaveSwitcher ${versionTag}`;
  }

  // Sidebar counters & mode
  document.getElementById('navProfileCount').textContent = profiles.length;
  document.getElementById('navLauncherCount').textContent = launchers.length;
  document.getElementById('navBackupCount').textContent = backups.length;
  const selProfileForNav = profiles.find((p) => p.id === selectedProfileId) || profiles[0];
  const navAchEl = document.getElementById('navAchievementsCount');
  if (navAchEl) {
    const u = Number(selProfileForNav?.achievementsUnlocked) || 0;
    const t = Number(selProfileForNav?.achievementsTotal) || 54;
    navAchEl.textContent = `${u}/${t}`;
  }
  document.getElementById('sidebarModeValue').textContent =
    config.switchMode === 'junction' ? '🔗 Junction NTFS' : '📦 Cópia Segura';

  const needsSetup = !gameSaveStatus.configured || !launcherStatus.exeExists;
  document.getElementById('navSettingsAlert').classList.toggle('hidden', !needsSetup);

  renderSetupAndStatusBanners();
  renderStatusStrip();
  renderHero();
  renderHeroLauncherPicker();
  renderHeroTrueKeysToggle();
  renderHeroAchievementsToggle();
  renderProfilesGrid();
  renderLaunchersGrid();
  renderBackups();
  renderSettingsForm();
  syncAchievementsProfilePicker();
  if (document.getElementById('tab-achievements')?.classList.contains('active')) {
    loadAchievementsTab(achViewingProfileId || selectedProfileId);
  }
}

function renderSetupAndStatusBanners() {
  const { gameSaveStatus, launcherStatus } = appState;
  const setupBanner = document.getElementById('setupBanner');
  const missing = [];
  if (!gameSaveStatus.configured) missing.push('a pasta do save do jogo');
  if (!launcherStatus.exeExists) missing.push('a pasta/executável do launcher');

  if (missing.length > 0) {
    document.getElementById('setupBannerText').textContent =
      `Configure ${missing.join(' e ')} nas Configurações para usar o botão Play.`;
    setupBanner.classList.remove('hidden');
  } else {
    setupBanner.classList.add('hidden');
  }

  const gBanner = document.getElementById('gameStatusBanner');
  const btnSync = document.getElementById('btnBannerSync');
  if (gameSaveStatus.unsyncedChanges) {
    const diff = gameSaveStatus.unsyncedChanges;
    document.getElementById('gameStatusBannerTitle').textContent =
      `Progresso novo detectado na pasta do jogo (${diff.totalChanged} arquivo(s) alterado(s))`;
    document.getElementById('gameStatusBannerText').textContent =
      `Último perfil usado: "${diff.lastProfileName}". Última modificação: ${formatDate(diff.afterLatestMtimeIso)}. Sincronize antes de trocar de perfil.`;
    btnSync.classList.remove('hidden');
    gBanner.classList.remove('hidden');
  } else if (gameSaveStatus.warning) {
    document.getElementById('gameStatusBannerTitle').textContent = 'Aviso sobre a pasta de saves do jogo';
    document.getElementById('gameStatusBannerText').textContent = gameSaveStatus.warning;
    btnSync.classList.add('hidden');
    gBanner.classList.remove('hidden');
  } else {
    gBanner.classList.add('hidden');
  }
}

function renderStatusStrip() {
  const { gameSaveStatus, launcherStatus, profiles, backups } = appState;
  let typeLabel = 'Não configurada';
  if (gameSaveStatus.configured) {
    if (gameSaveStatus.type === 'junction') {
      typeLabel = gameSaveStatus.junctionBroken ? '⚠️ Junction quebrado' : '🔗 Link Simbólico (Junction)';
    } else if (gameSaveStatus.type === 'directory') {
      typeLabel = `📁 Pasta Real (${gameSaveStatus.fileCount} arq.)`;
    } else if (gameSaveStatus.type === 'missing') {
      typeLabel = '📭 Ainda não criada (será criada ao ativar)';
    } else {
      typeLabel = '⚠️ Inválida';
    }
  }
  document.getElementById('statusGameType').textContent = typeLabel;

  const activeProfile = profiles.find((p) => p.isActive);
  document.getElementById('statusActiveProfile').textContent = activeProfile
    ? `${activeProfile.isLinked ? '🔗 ' : '✓ '}${activeProfile.name}`
    : 'Nenhum ativado ainda';

  const exeBase = launcherStatus.resolvedExe
    ? launcherStatus.resolvedExe.split(/[\\/]/).pop()
    : '';
  if (launcherStatus.selectedLauncherName) {
    document.getElementById('statusLauncher').textContent = launcherStatus.exeExists
      ? `✓ ${launcherStatus.selectedLauncherName} (${exeBase})`
      : `⚠️ ${launcherStatus.selectedLauncherName} (exe ausente)`;
  } else {
    document.getElementById('statusLauncher').textContent = launcherStatus.exeExists
      ? `✓ ${exeBase}`
      : '⚠️ Não configurado';
  }

  document.getElementById('statusLastBackup').textContent = backups.length > 0
    ? formatDate(backups[0].createdAt)
    : 'Nenhum ainda';
}

function renderHero() {
  const profile = appState.profiles.find((p) => p.id === selectedProfileId);
  const heroEmpty = document.getElementById('heroEmpty');
  const heroContent = document.getElementById('heroContent');

  if (!profile) {
    heroEmpty.classList.remove('hidden');
    heroContent.classList.add('hidden');
    return;
  }

  heroEmpty.classList.add('hidden');
  heroContent.classList.remove('hidden');

  document.getElementById('heroColorBar').style.background = profile.color || COLORS[0];
  document.getElementById('heroName').textContent = profile.name;
  document.getElementById('heroDescription').textContent =
    profile.description || 'Sem observações cadastradas.';
  document.getElementById('heroFiles').textContent = `${profile.fileCount} arquivo(s)`;
  document.getElementById('heroSize').textContent = profile.formattedSize;
  const heroPtEl = document.getElementById('heroPlaytime');
  if (heroPtEl) {
    const ptText = formatPlaytime(profile.playtimeSeconds);
    const sessions = Number(profile.playtimeSessions) || 0;
    heroPtEl.textContent = `⏱️ ${ptText}`;
    heroPtEl.title = sessions > 0
      ? `Playtime estimado: ${ptText} (${sessions} sessão(ões) rastreada(s))`
      : `Playtime estimado: ${ptText} (edite no botão Editar do perfil)`;
  }
  document.getElementById('heroLastModified').textContent = profile.latestMtimeIso
    ? `Save modificado: ${formatDate(profile.latestMtimeIso)}`
    : 'Save vazio';
  document.getElementById('heroLastUsed').textContent = profile.lastUsedAt
    ? `Último Play: ${formatDate(profile.lastUsedAt)}`
    : 'Nunca jogado';

  const badges = [];
  if (profile.isPlayingNow) {
    badges.push(`<span class="badge badge-live">🟢 Jogando agora • ${escapeHtml(formatPlaytime(profile.currentSessionSeconds))}</span>`);
  }
  if (profile.isLinked) {
    badges.push('<span class="badge badge-success">🔗 Linkado agora na pasta do jogo</span>');
  } else if (profile.isActive) {
    badges.push('<span class="badge badge-cyan">✓ Ativo na pasta do jogo</span>');
  } else {
    badges.push('<span class="badge badge-neutral">Pronto para ativar</span>');
  }
  const achTotal = Number(profile.achievementsTotal) || 54;
  const achUnlocked = Number(profile.achievementsUnlocked) || 0;
  if (appState?.achievementsStatus?.installed || achUnlocked > 0) {
    badges.push(`<span class="badge badge-gold badge-clickable" data-open-achievements="${escapeHtml(profile.id)}" title="Ver lista de achievements deste perfil">🏆 ${achUnlocked}/${achTotal}</span>`);
  }
  document.getElementById('heroBadges').innerHTML = badges.join('');
}

function renderHeroLauncherPicker() {
  const select = document.getElementById('heroLauncherSelect');
  if (!select || !appState) return;
  const launchers = appState.launchers || [];
  if (launchers.length === 0) {
    const fallbackExe = appState.launcherStatus?.exeExists
      ? appState.launcherStatus.resolvedExe.split(/[\\/]/).pop()
      : 'Nenhum launcher configurado';
    select.innerHTML = `<option value="">${escapeHtml(fallbackExe)}</option>`;
    select.disabled = true;
    return;
  }
  select.disabled = false;
  select.innerHTML = launchers.map((l) => {
    const exeName = l.resolvedExe ? l.resolvedExe.split(/[\\/]/).pop() : (l.launcherExe || 'sem exe');
    const warn = l.exeExists ? '' : '⚠️ ';
    return `<option value="${escapeHtml(l.id)}" ${l.id === selectedLauncherId ? 'selected' : ''}>${warn}${escapeHtml(l.name)} — ${escapeHtml(exeName)}</option>`;
  }).join('');
}

function renderHeroTrueKeysToggle() {
  const row = document.getElementById('heroTrueKeysRow');
  const wrap = document.getElementById('heroTrueKeysToggle');
  const input = document.getElementById('heroEnableTrueKeys');
  const label = document.getElementById('heroTrueKeysLabel');
  const hint = document.getElementById('heroTrueKeysHint');
  const iniBtn = document.getElementById('btnHeroOpenTrueKeysIni');
  if (!row || !wrap || !input || !appState) return;

  const tk = appState.trueKeysStatus || { installed: false, state: 'not_installed', disableOnPlay: false, iniExists: false };
  const selectedProfile = (appState.profiles || []).find((p) => p.id === selectedProfileId);
  const disableOnPlay = typeof selectedProfile?.disableTrueKeys === 'boolean'
    ? selectedProfile.disableTrueKeys
    : Boolean(appState.config?.disableTrueKeys);
  const shouldShow = Boolean(tk.installed || tk.iniExists || disableOnPlay);
  row.classList.toggle('hidden', !shouldShow);
  if (!shouldShow) return;

  if (iniBtn) {
    iniBtn.classList.toggle('hidden', !tk.iniExists);
  }

  const enabled = !disableOnPlay;
  input.checked = enabled;
  wrap.classList.toggle('is-disabled-mode', !enabled);
  if (enabled) {
    label.textContent = '⌨️ TrueKeys: ATIVO';
    hint.textContent = tk.state === 'disabled'
      ? 'Será reativado ao clicar em Jogar'
      : 'Salvo neste perfil (desligue p/ controle)';
  } else {
    label.textContent = '🎮 TrueKeys: DESATIVADO';
    hint.textContent = tk.state === 'enabled'
      ? 'Será desativado ao clicar em Jogar'
      : 'Salvo neste perfil (Modo Controle)';
  }
}

function renderHeroAchievementsToggle() {
  const row = document.getElementById('heroAchievementsRow');
  const wrap = document.getElementById('heroAchievementsToggle');
  const input = document.getElementById('heroEnableAchievements');
  const label = document.getElementById('heroAchievementsLabel');
  const hint = document.getElementById('heroAchievementsHint');
  const cfgBtn = document.getElementById('btnHeroOpenAchievementsConfig');
  const logBtn = document.getElementById('btnHeroOpenAchievementsLog');
  if (!row || !wrap || !input || !appState) return;

  const ach = appState.achievementsStatus || { installed: false, state: 'not_installed', provider: 'unknown', disableOnPlay: false, configExists: false, logExists: false };
  const selectedProfile = (appState.profiles || []).find((p) => p.id === selectedProfileId);
  const disableOnPlay = typeof selectedProfile?.disableAchievements === 'boolean'
    ? selectedProfile.disableAchievements
    : Boolean(appState.config?.disableAchievements);
  const shouldShow = Boolean(ach.installed || ach.configExists || disableOnPlay);
  row.classList.toggle('hidden', !shouldShow);
  if (!shouldShow) return;

  const isMeritline = ach.provider === 'meritline';
  const modTitle = isMeritline ? 'Meritline' : 'Achievements';
  const shortcutHint = isMeritline ? 'PS / Guide / Ctrl+Shift+F8' : 'F11 no jogo';
  wrap.title = isMeritline
    ? 'Liga ou desliga o Meritline Achievements (PS / Xbox Guide / Ctrl+Shift+F8) para este perfil'
    : 'Liga ou desliga o mod Achievements (F11 no jogo) para este perfil';

  if (cfgBtn) {
    cfgBtn.classList.toggle('hidden', !(ach.installed || ach.configExists));
    cfgBtn.textContent = isMeritline ? '🎨 temas' : '📝 .ini';
    cfgBtn.title = isMeritline
      ? 'Abrir pasta de temas do Meritline (settings ficam no overlay: PS / Guide / Ctrl+Shift+F8)'
      : 'Abrir config.ini do mod Achievements';
  }
  if (logBtn) {
    logBtn.classList.toggle('hidden', !ach.logExists);
  }

  const enabled = !disableOnPlay;
  input.checked = enabled;
  wrap.classList.toggle('is-disabled-mode', !enabled);
  const unlocked = Number(selectedProfile?.achievementsUnlocked) || 0;
  const total = Number(selectedProfile?.achievementsTotal) || 54;
  if (enabled) {
    label.textContent = `🏆 ${modTitle}: ATIVO (${unlocked}/${total})`;
    hint.textContent = ach.state === 'disabled'
      ? `Será reativado ao clicar em Jogar (${shortcutHint})`
      : `${shortcutHint} • progresso isolado por perfil`;
  } else {
    label.textContent = `🚫 ${modTitle}: DESATIVADO`;
    hint.textContent = ach.state === 'enabled'
      ? 'Será pausado ao clicar em Jogar'
      : `Salvo neste perfil (${modTitle} pausado)`;
  }
}

function renderLaunchersGrid() {
  const grid = document.getElementById('launchersGrid');
  if (!grid || !appState) return;
  const launchers = appState.launchers || [];

  if (launchers.length === 0) {
    grid.innerHTML = `
      <div class="empty-state" style="grid-column: 1 / -1;">
        Nenhum perfil de launcher cadastrado ainda. Clique em <strong>"＋ Novo Launcher"</strong> para cadastrar diferentes builds (ex: Gizzmo v4, Larp Original) e alternar rapidamente!
      </div>
    `;
    return;
  }

  grid.innerHTML = launchers.map((l) => {
    const isSelected = l.id === selectedLauncherId;
    const statusBadges = [];
    if (isSelected) {
      statusBadges.push('<span class="badge badge-cyan">✓ Ativo</span>');
    }
    if (l.exeExists) {
      statusBadges.push('<span class="badge badge-success">Pronto</span>');
    } else {
      statusBadges.push('<span class="badge badge-warning">⚠️ Exe ausente</span>');
    }
    if (l.disableTrueKeys) {
      statusBadges.push('<span class="badge badge-warning">🎮 Sem TrueKeys</span>');
    }
    if (l.disableAchievements) {
      statusBadges.push('<span class="badge badge-warning">🚫 Sem Ach.</span>');
    }

    let saveStateText = 'Não configurada';
    if (l.gameSaveConfigured) {
      if (l.gameSaveType === 'junction') {
        saveStateText = l.linkedProfileName ? `🔗 ${l.linkedProfileName}` : '🔗 Junction';
      } else if (l.gameSaveType === 'directory') {
        saveStateText = '📁 Pasta real';
      } else if (l.gameSaveType === 'missing') {
        saveStateText = '📭 A criar';
      } else {
        saveStateText = '⚠️ Inválida';
      }
    }

    return `
      <div class="launcher-card ${isSelected ? 'selected' : ''}" data-launcher-id="${escapeHtml(l.id)}" style="--card-accent: ${escapeHtml(l.color || COLORS[1])}">
        <div class="profile-card-top">
          <div class="profile-card-title">${escapeHtml(l.name)}</div>
          <div style="display:flex;gap:6px;flex-wrap:wrap;">${statusBadges.join('')}</div>
        </div>
        <div class="profile-card-desc">${escapeHtml(l.description || 'Sem notas')}</div>
        <div class="launcher-card-paths">
          <div class="launcher-path-row">
            <span class="launcher-path-label">🚀 Script/Exe:</span>
            <span class="launcher-path-val" title="${escapeHtml(l.resolvedExe || l.launcherExe)}">${escapeHtml(l.launcherExe || '—')}</span>
          </div>
          <div class="launcher-path-row">
            <span class="launcher-path-label">📂 Pasta:</span>
            <span class="launcher-path-val" title="${escapeHtml(l.launcherDir)}">${escapeHtml(l.launcherDir || '—')}</span>
          </div>
          <div class="launcher-path-row">
            <span class="launcher-path-label">💾 Saves:</span>
            <span class="launcher-path-val" title="${escapeHtml(l.gameSaveDir)}">${escapeHtml(l.gameSaveDir || 'Não configurada')}</span>
          </div>
          ${l.launcherArgs ? `
            <div class="launcher-path-row">
              <span class="launcher-path-label">⚙️ Args:</span>
              <span class="launcher-path-val" title="${escapeHtml(l.launcherArgs)}">${escapeHtml(l.launcherArgs)}</span>
            </div>
          ` : ''}
        </div>
        <div class="profile-card-stats">
          <span>${escapeHtml(saveStateText)}</span>
          <span>🕒 ${l.lastUsedAt ? `Usado: ${formatDate(l.lastUsedAt)}` : 'Nunca iniciado'}</span>
        </div>
        <div class="profile-card-actions">
          <button class="icon-btn" data-launcher-action="edit" data-id="${escapeHtml(l.id)}" title="Editar launcher">✏️ Editar</button>
          <button class="icon-btn" data-launcher-action="clone" data-id="${escapeHtml(l.id)}" title="Clonar launcher">🧬 Clonar</button>
          <button class="icon-btn" data-launcher-action="open" data-id="${escapeHtml(l.id)}" title="Abrir pasta do launcher no Explorer">📂</button>
          <button class="icon-btn danger" data-launcher-action="delete" data-id="${escapeHtml(l.id)}" title="Excluir launcher" style="margin-left:auto;">🗑️</button>
        </div>
      </div>
    `;
  }).join('');
}

function renderProfilesGrid() {
  const grid = document.getElementById('profilesGrid');
  const { profiles } = appState;

  if (profiles.length === 0) {
    grid.innerHTML = `
      <div class="empty-state" style="grid-column: 1 / -1;">
        Nenhum perfil criado ainda. Clique em <strong>"＋ Novo Perfil"</strong> para importar seu save pro AppData!
      </div>
    `;
    return;
  }

  grid.innerHTML = profiles.map((p) => {
    const isSelected = p.id === selectedProfileId;
    const statusBadge = p.isLinked
      ? '<span class="badge badge-success">🔗 Linkado</span>'
      : p.isActive
        ? '<span class="badge badge-cyan">✓ Ativo</span>'
        : '';
    const tkBadge = p.disableTrueKeys === true
      ? '<span class="badge badge-warning">🎮 Controle</span>'
      : p.disableTrueKeys === false
        ? '<span class="badge badge-neutral">⌨️ TrueKeys</span>'
        : '';
    const achTotal = Number(p.achievementsTotal) || 54;
    const achUnlocked = Number(p.achievementsUnlocked) || 0;
    const achBadge = (appState?.achievementsStatus?.installed || achUnlocked > 0)
      ? `<span class="badge badge-gold badge-clickable" data-open-achievements="${escapeHtml(p.id)}" title="Ver achievements deste perfil">🏆 ${achUnlocked}/${achTotal}</span>`
      : '';
    const achOffBadge = p.disableAchievements === true
      ? '<span class="badge badge-warning">🚫 Sem Ach.</span>'
      : '';

    const playingBadge = p.isPlayingNow
      ? '<span class="badge badge-live">🟢 Jogando</span>'
      : '';

    return `
      <div class="profile-card ${isSelected ? 'selected' : ''}" data-profile-id="${escapeHtml(p.id)}" style="--card-accent: ${escapeHtml(p.color || COLORS[0])}">
        <div class="profile-card-top">
          <div class="profile-card-title">${escapeHtml(p.name)}</div>
          <div style="display:flex;gap:6px;flex-wrap:wrap;">${playingBadge}${statusBadge}${achBadge}${tkBadge}${achOffBadge}</div>
        </div>
        <div class="profile-card-desc">${escapeHtml(p.description || 'Sem notas')}</div>
        <div class="profile-card-stats">
          <span>📄 ${p.fileCount} arq.</span>
          <span>💾 ${escapeHtml(p.formattedSize)}</span>
          <span title="Playtime estimado">⏱️ ${escapeHtml(formatPlaytime(p.playtimeSeconds))}</span>
          <span>🕒 ${p.latestMtimeIso ? formatDate(p.latestMtimeIso) : 'Vazio'}</span>
        </div>
        <div class="profile-card-actions">
          <button class="icon-btn" data-action="edit" data-id="${escapeHtml(p.id)}" title="Editar perfil">✏️ Editar</button>
          <button class="icon-btn" data-action="clone" data-id="${escapeHtml(p.id)}" title="Clonar perfil">🧬 Clonar</button>
          <button class="icon-btn" data-action="export" data-id="${escapeHtml(p.id)}" title="Exportar perfil como .zip (save + achievements)">📤</button>
          <button class="icon-btn" data-action="open" data-id="${escapeHtml(p.id)}" title="Abrir pasta no Explorer">📂</button>
          <button class="icon-btn danger" data-action="delete" data-id="${escapeHtml(p.id)}" title="Excluir perfil (cria backup antes)" style="margin-left:auto;">🗑️</button>
        </div>
      </div>
    `;
  }).join('');
}

function renderBackups() {
  const { backups, config } = appState;
  const totalBytes = backups.reduce((acc, b) => acc + (b.totalBytes || 0), 0);

  document.getElementById('backupTotalCount').textContent = backups.length;
  document.getElementById('backupTotalSize').textContent = formatBytes(totalBytes);
  document.getElementById('backupRetentionLabel').textContent = `Últimos ${config.maxAutoBackups} automáticos`;

  const list = document.getElementById('backupsList');
  if (backups.length === 0) {
    list.innerHTML = `
      <div class="empty-state">
        Nenhum backup criado ainda. Backups automáticos são gerados sempre que você troca de perfil ou clica em Jogar!
      </div>
    `;
    return;
  }

  list.innerHTML = backups.map((b) => {
    const typeBadge = b.manual
      ? '<span class="badge badge-cyan">Manual / Protegido</span>'
      : '<span class="badge badge-neutral">Automático</span>';
    return `
      <div class="backup-item">
        <div class="backup-info">
          <div class="backup-title-row">
            <strong>${escapeHtml(b.note || b.profileName)}</strong>
            ${typeBadge}
            <span class="badge">${escapeHtml(b.reason)}</span>
          </div>
          <div class="backup-meta">
            📅 ${formatDate(b.createdAt)} • 👤 ${escapeHtml(b.profileName || 'Jogo')} • 📄 ${b.fileCount} arq. • 💾 ${escapeHtml(b.formattedSize)}
          </div>
        </div>
        <div class="backup-actions">
          <button class="btn btn-secondary btn-sm" data-restore-backup="${escapeHtml(b.id)}">♻️ Restaurar</button>
          <button class="btn btn-danger btn-sm" data-delete-backup="${escapeHtml(b.id)}">🗑️</button>
        </div>
      </div>
    `;
  }).join('');
}

function renderSettingsForm() {
  const { config, gameSaveStatus, launcherStatus, dataDir } = appState;

  document.getElementById('cfgGameSaveDir').value = config.gameSaveDir || '';
  document.getElementById('cfgLauncherDir').value = config.launcherDir || '';
  document.getElementById('cfgLauncherExe').value = config.launcherExe || '';
  document.getElementById('cfgLauncherArgs').value = config.launcherArgs || '';
  const cfgDisableTrueKeysEl = document.getElementById('cfgDisableTrueKeys');
  if (cfgDisableTrueKeysEl) {
    cfgDisableTrueKeysEl.checked = Boolean(config.disableTrueKeys);
  }
  const cfgOpenIniBtn = document.getElementById('btnSettingsOpenTrueKeysIni');
  if (cfgOpenIniBtn) {
    cfgOpenIniBtn.classList.toggle('hidden', !appState.trueKeysStatus?.iniExists);
  }
  const cfgDisableAchEl = document.getElementById('cfgDisableAchievements');
  if (cfgDisableAchEl) {
    cfgDisableAchEl.checked = Boolean(config.disableAchievements);
  }
  const cfgOpenAchCfgBtn = document.getElementById('btnSettingsOpenAchievementsConfig');
  if (cfgOpenAchCfgBtn) {
    const isMeritline = appState.achievementsStatus?.provider === 'meritline';
    cfgOpenAchCfgBtn.classList.toggle('hidden', !(appState.achievementsStatus?.installed || appState.achievementsStatus?.configExists));
    cfgOpenAchCfgBtn.textContent = isMeritline ? '🎨 temas' : '📝 config.ini';
    cfgOpenAchCfgBtn.title = isMeritline
      ? 'Abrir pasta de temas do Meritline'
      : 'Abrir config.ini de Achievements';
  }
  const cfgOpenAchLogBtn = document.getElementById('btnSettingsOpenAchievementsLog');
  if (cfgOpenAchLogBtn) {
    cfgOpenAchLogBtn.classList.toggle('hidden', !appState.achievementsStatus?.logExists);
  }
  document.getElementById('cfgAutoBackup').checked = Boolean(config.autoBackupBeforePlay);
  document.getElementById('cfgMaxBackups').value = config.maxAutoBackups || 25;
  document.getElementById('cfgDataDir').textContent = dataDir;
  const disableAdsEl = document.getElementById('cfgDisableAds');
  if (disableAdsEl) {
    disableAdsEl.checked = Boolean(config.disableAds);
  }
  setAdsVisibility(Boolean(config.disableAds));

  const modeRadio = document.querySelector(`input[name="switchMode"][value="${config.switchMode}"]`);
  if (modeRadio) modeRadio.checked = true;

  // Badges de validação
  const gsBadge = document.getElementById('cfgGameSaveBadge');
  if (!gameSaveStatus.configured) {
    gsBadge.className = 'badge badge-warning';
    gsBadge.textContent = 'Pendente';
    document.getElementById('cfgGameSaveHint').textContent = '';
  } else if (gameSaveStatus.type === 'junction') {
    gsBadge.className = 'badge badge-success';
    gsBadge.textContent = '🔗 Junction Ativo';
    document.getElementById('cfgGameSaveHint').textContent =
      `Apontando para: ${gameSaveStatus.junctionTarget || '—'}`;
  } else {
    gsBadge.className = 'badge badge-cyan';
    gsBadge.textContent = gameSaveStatus.exists ? '✓ Pasta Encontrada' : 'Será criada ao jogar';
    document.getElementById('cfgGameSaveHint').textContent = gameSaveStatus.exists
      ? `${gameSaveStatus.fileCount} arquivo(s) (${gameSaveStatus.formattedSize})`
      : 'A pasta ainda não existe — será criada/linkada automaticamente no primeiro Play.';
  }

  const lBadge = document.getElementById('cfgLauncherBadge');
  if (launcherStatus.exeExists) {
    lBadge.className = 'badge badge-success';
    lBadge.textContent = '✓ Pronto';
  } else if (launcherStatus.dirConfigured) {
    lBadge.className = 'badge badge-warning';
    lBadge.textContent = 'Selecione o .exe';
  } else {
    lBadge.className = 'badge badge-warning';
    lBadge.textContent = 'Pendente';
  }

  const settingsBanner = document.getElementById('settingsLauncherBanner');
  if (settingsBanner) {
    if (launcherStatus.selectedLauncherName) {
      document.getElementById('settingsLauncherBannerTitle').textContent =
        `Editando o launcher selecionado: ${launcherStatus.selectedLauncherName}`;
      settingsBanner.classList.remove('hidden');
    } else {
      settingsBanner.classList.add('hidden');
    }
  }

  populateLauncherDropdown(launcherStatus.detectedExecutables || [], config.launcherExe);
}

function populateLauncherDropdown(executables, currentValue = '') {
  const select = document.getElementById('cfgLauncherExeSelect');
  if (!executables || executables.length === 0) {
    select.classList.add('hidden');
    select.innerHTML = '';
    return;
  }
  select.classList.remove('hidden');
  select.innerHTML = '<option value="">— Detectados na pasta —</option>' +
    executables.map((e) => `<option value="${escapeHtml(e.relPath)}" ${e.relPath === currentValue ? 'selected' : ''}>${escapeHtml(e.relPath)}</option>`).join('');
}

function foldText(str) {
  return String(str || '')
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '');
}

function getTrophyTier(score) {
  if (score >= 40) return { key: 'gold', icon: '🥇', label: achLang === 'en' ? 'Gold' : 'Ouro' };
  if (score >= 20) return { key: 'silver', icon: '🥈', label: achLang === 'en' ? 'Silver' : 'Prata' };
  return { key: 'bronze', icon: '🥉', label: 'Bronze' };
}

function formatUnixSeconds(ts) {
  if (!ts || ts <= 1) return '';
  try {
    return new Date(ts * 1000).toLocaleString('pt-BR', {
      day: '2-digit',
      month: '2-digit',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit'
    });
  } catch {
    return '';
  }
}

function syncAchievementsProfilePicker() {
  const select = document.getElementById('achProfileSelect');
  if (!select || !appState) return;
  const profiles = appState.profiles || [];
  if (profiles.length === 0) {
    achViewingProfileId = null;
    select.innerHTML = '<option value="">Nenhum perfil criado</option>';
    select.disabled = true;
    return;
  }
  if (!achViewingProfileId || !profiles.some((p) => p.id === achViewingProfileId)) {
    achViewingProfileId = selectedProfileId || profiles[0].id;
  }
  select.disabled = false;
  select.innerHTML = profiles.map((p) => {
    const u = Number(p.achievementsUnlocked) || 0;
    const t = Number(p.achievementsTotal) || 54;
    return `<option value="${escapeHtml(p.id)}" ${p.id === achViewingProfileId ? 'selected' : ''}>${escapeHtml(p.name)} (${u}/${t})</option>`;
  }).join('');
}

async function loadAchievementsTab(profileId = null) {
  syncAchievementsProfilePicker();
  const targetId = profileId || achViewingProfileId || selectedProfileId || appState?.profiles?.[0]?.id;
  if (!targetId) {
    cachedAchievementsData = null;
    renderAchievementsTab();
    return;
  }
  achViewingProfileId = targetId;
  const select = document.getElementById('achProfileSelect');
  if (select && select.value !== targetId) select.value = targetId;

  const res = await api(`/api/profiles/${encodeURIComponent(targetId)}/achievements`);
  if (res) {
    cachedAchievementsData = res;
    renderAchievementsTab();
  }
}

function openAchievementsForProfile(profileId) {
  if (profileId) {
    achViewingProfileId = profileId;
  }
  switchTab('achievements');
}

function renderAchievementsTab() {
  const listEl = document.getElementById('achList');
  if (!listEl) return;

  const langBtn = document.getElementById('btnAchToggleLang');
  if (langBtn) {
    langBtn.textContent = achLang === 'en' ? '🌐 EN' : '🌐 PT-BR';
  }

  if (!cachedAchievementsData) {
    document.getElementById('achStatUnlocked').textContent = '0 / 54';
    document.getElementById('achStatScore').textContent = '0 / 1000 G';
    document.getElementById('achStatPercent').textContent = '0%';
    document.getElementById('achStatTrophies').textContent = '🥇 0 • 🥈 0 • 🥉 0';
    const achPtEmpty = document.getElementById('achStatPlaytime');
    if (achPtEmpty) achPtEmpty.textContent = '⏱️ 0m';
    document.getElementById('achProgressFill').style.width = '0%';
    document.getElementById('achPlatinumBadge')?.classList.add('hidden');
    listEl.innerHTML = '<div class="empty-state" style="grid-column: 1 / -1;">Crie ou selecione um perfil para visualizar as conquistas.</div>';
    return;
  }

  const entryMap = new Map();
  for (const e of (cachedAchievementsData.entries || [])) {
    entryMap.set(Number(e.id), e);
  }
  const pinnedSet = new Set((cachedAchievementsData.pinnedIds || []).map(Number));

  let unlockedCount = 0;
  let earnedScore = 0;
  let goldCount = 0;
  let silverCount = 0;
  let bronzeCount = 0;
  let lockedCount = 0;
  let pinnedCount = 0;

  const rows = ACHIEVEMENTS_CATALOG.map((item) => {
    const entry = entryMap.get(item.id) || { id: item.id, pct: 0, unlockedAt: 0 };
    const unlocked = entry.pct >= 100 || entry.unlockedAt > 0;
    const pinned = pinnedSet.has(item.id);
    const tier = getTrophyTier(item.score);
    const [title, desc] = achLang === 'en' ? item.en : item.pt;
    if (unlocked) {
      unlockedCount += 1;
      earnedScore += item.score;
      if (tier.key === 'gold') goldCount += 1;
      else if (tier.key === 'silver') silverCount += 1;
      else bronzeCount += 1;
    } else {
      lockedCount += 1;
    }
    if (pinned) pinnedCount += 1;
    return {
      ...item,
      title,
      desc,
      tier,
      pct: unlocked ? 100 : (Number(entry.pct) || 0),
      unlockedAt: Number(entry.unlockedAt) || 0,
      unlocked,
      pinned
    };
  });

  const totalCount = ACHIEVEMENTS_CATALOG.length;
  const pctTotal = Math.round((unlockedCount / totalCount) * 100);
  document.getElementById('achStatUnlocked').textContent = `${unlockedCount} / ${totalCount}`;
  document.getElementById('achStatScore').textContent = `${earnedScore} / 1000 G`;
  document.getElementById('achStatPercent').textContent = `${pctTotal}%`;
  document.getElementById('achStatTrophies').textContent = `🥇 ${goldCount} • 🥈 ${silverCount} • 🥉 ${bronzeCount}`;
  const achPtEl = document.getElementById('achStatPlaytime');
  if (achPtEl) {
    const viewingProfile = (appState?.profiles || []).find((p) => p.id === achViewingProfileId);
    achPtEl.textContent = `⏱️ ${formatPlaytime(viewingProfile?.playtimeSeconds || 0)}`;
  }
  document.getElementById('achProgressFill').style.width = `${pctTotal}%`;
  document.getElementById('achPlatinumBadge')?.classList.toggle('hidden', unlockedCount < totalCount);

  // Atualiza contadores nas pílulas de filtro
  const filterCounts = { all: totalCount, unlocked: unlockedCount, locked: lockedCount, pinned: pinnedCount };
  const filterLabels = { all: 'Todos', unlocked: 'Desbloqueados', locked: 'Bloqueados', pinned: '📌 Fixados' };
  document.querySelectorAll('#achFilterGroup .ach-filter-btn').forEach((btn) => {
    const f = btn.dataset.achFilter;
    btn.classList.toggle('active', f === achFilter);
    btn.textContent = `${filterLabels[f]} (${filterCounts[f] ?? 0})`;
  });

  const q = foldText(achSearch.trim());
  let filtered = rows.filter((r) => {
    if (achFilter === 'unlocked' && !r.unlocked) return false;
    if (achFilter === 'locked' && r.unlocked) return false;
    if (achFilter === 'pinned' && !r.pinned) return false;
    if (q) {
      const hay = foldText(`${r.pt[0]} ${r.pt[1]} ${r.en[0]} ${r.en[1]} #${r.id}`);
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  if (achSort === 'unlocked') {
    filtered.sort((a, b) => Number(b.unlocked) - Number(a.unlocked) || (b.unlockedAt - a.unlockedAt) || (b.pct - a.pct) || (a.id - b.id));
  } else if (achSort === 'score') {
    filtered.sort((a, b) => (b.score - a.score) || (a.id - b.id));
  } else if (achSort === 'name') {
    filtered.sort((a, b) => a.title.localeCompare(b.title, achLang === 'en' ? 'en' : 'pt-BR'));
  } else {
    filtered.sort((a, b) => a.id - b.id);
  }

  if (filtered.length === 0) {
    listEl.innerHTML = `<div class="empty-state" style="grid-column: 1 / -1;">Nenhuma conquista encontrada para o filtro atual.</div>`;
    return;
  }

  listEl.innerHTML = filtered.map((r) => {
    const dateStr = r.unlocked ? formatUnixSeconds(r.unlockedAt) : '';
    const partialBar = (!r.unlocked && r.pct > 0)
      ? `<div class="ach-partial-wrap"><div class="ach-partial-track"><div class="ach-partial-fill" style="width:${r.pct}%"></div></div><span class="ach-partial-pct">${r.pct}%</span></div>`
      : '';
    return `
      <div class="ach-card ${r.unlocked ? 'is-unlocked' : 'is-locked'} tier-${r.tier.key}">
        <div class="ach-icon-box" title="${escapeHtml(r.tier.label)}">${r.unlocked ? r.tier.icon : '🔒'}</div>
        <div class="ach-body">
          <div class="ach-top-row">
            <div class="ach-title">${escapeHtml(r.title)}</div>
            <div class="ach-right-pills">
              <span class="ach-score-pill">${r.score} G</span>
              <button type="button" class="ach-pin-btn ${r.pinned ? 'is-pinned' : ''}" data-ach-pin="${r.id}" title="${r.pinned ? 'Desafixar conquista' : 'Fixar conquista (sincroniza com o Meritline)'}">📌</button>
            </div>
          </div>
          <div class="ach-desc">${escapeHtml(r.desc)}</div>
          ${partialBar}
          <div class="ach-meta-row">
            <span>#${r.id} • ${escapeHtml(r.tier.label)}</span>
            ${r.unlocked
              ? `<span class="ach-unlocked-date">✓ Desbloqueado${dateStr ? ` em ${escapeHtml(dateStr)}` : ''}</span>`
              : '<span>Bloqueado</span>'}
          </div>
        </div>
      </div>
    `;
  }).join('');
}

async function loadLogs() {
  const data = await api('/api/logs?limit=200');
  if (!data) return;
  cachedLogs = data.logs || [];
  renderLogs();
}

function renderLogs() {
  const filter = document.getElementById('logFilter').value;
  const container = document.getElementById('logsContainer');
  const filtered = filter === 'ALL' ? cachedLogs : cachedLogs.filter((l) => l.level === filter);

  if (filtered.length === 0) {
    container.innerHTML = '<div class="empty-state">Nenhum registro encontrado para este filtro.</div>';
    return;
  }

  container.innerHTML = filtered.map((l) => `
    <div class="log-row">
      <span class="log-time">${escapeHtml(formatDate(l.timestamp))}</span>
      <span class="log-level ${escapeHtml(l.level)}">${escapeHtml(l.level)}</span>
      <div class="log-msg">
        <span class="log-event">[${escapeHtml(l.event)}]</span>
        <span>${escapeHtml(l.message)}</span>
      </div>
    </div>
  `).join('');
}

// ========================
// LAUNCHER MODAL
// ========================
function renderLauncherColorPicker(activeColor) {
  const wrap = document.getElementById('lmColorPicker');
  wrap.innerHTML = COLORS.map((c) => `
    <button type="button" class="color-swatch ${c === activeColor ? 'active' : ''}" data-color="${c}" style="background:${c}"></button>
  `).join('');
}

function populateLmLauncherDropdown(executables, currentValue = '') {
  const select = document.getElementById('lmLauncherExeSelect');
  if (!executables || executables.length === 0) {
    select.classList.add('hidden');
    select.innerHTML = '';
    return;
  }
  select.classList.remove('hidden');
  select.innerHTML = '<option value="">— Detectados na pasta —</option>' +
    executables.map((e) => `<option value="${escapeHtml(e.relPath)}" ${e.relPath === currentValue ? 'selected' : ''}>${escapeHtml(e.relPath)}</option>`).join('');
}

function openCreateLauncherModal() {
  document.getElementById('launcherModalTitle').textContent = 'Novo Launcher / Build';
  document.getElementById('lmLauncherId').value = '';
  document.getElementById('lmName').value = '';
  document.getElementById('lmDescription').value = '';
  document.getElementById('lmLauncherDir').value = '';
  document.getElementById('lmLauncherExe').value = '';
  document.getElementById('lmLauncherArgs').value = '';
  const lmTkNew = document.getElementById('lmDisableTrueKeys');
  if (lmTkNew) lmTkNew.checked = false;
  const lmAchNew = document.getElementById('lmDisableAchievements');
  if (lmAchNew) lmAchNew.checked = false;
  document.getElementById('lmGameSaveDir').value = appState?.config?.gameSaveDir || '';
  populateLmLauncherDropdown([], '');
  document.getElementById('lmSubmitBtn').textContent = 'Criar e Selecionar Launcher';
  renderLauncherColorPicker(COLORS[((appState?.launchers?.length || 0) + 1) % COLORS.length]);
  openModal('launcherModal');
}

async function openEditLauncherModal(launcherId) {
  const launcher = (appState?.launchers || []).find((l) => l.id === launcherId);
  if (!launcher) return;
  document.getElementById('launcherModalTitle').textContent = `Editar Launcher — ${launcher.name}`;
  document.getElementById('lmLauncherId').value = launcher.id;
  document.getElementById('lmName').value = launcher.name;
  document.getElementById('lmDescription').value = launcher.description || '';
  document.getElementById('lmLauncherDir').value = launcher.launcherDir || '';
  document.getElementById('lmLauncherExe').value = launcher.launcherExe || '';
  document.getElementById('lmLauncherArgs').value = launcher.launcherArgs || '';
  const lmTkEdit = document.getElementById('lmDisableTrueKeys');
  if (lmTkEdit) lmTkEdit.checked = Boolean(launcher.disableTrueKeys);
  const lmAchEdit = document.getElementById('lmDisableAchievements');
  if (lmAchEdit) lmAchEdit.checked = Boolean(launcher.disableAchievements);
  document.getElementById('lmGameSaveDir').value = launcher.gameSaveDir || '';
  document.getElementById('lmSubmitBtn').textContent = 'Salvar Alterações';
  renderLauncherColorPicker(launcher.color || COLORS[1]);
  populateLmLauncherDropdown([], launcher.launcherExe || '');
  openModal('launcherModal');

  if (launcher.launcherDir) {
    const scan = await api('/api/scan-launcher', { method: 'POST', body: { dir: launcher.launcherDir } });
    if (scan && scan.executables) {
      populateLmLauncherDropdown(scan.executables, launcher.launcherExe || '');
    }
  }
}

// ========================
// PROFILE MODAL
// ========================
function renderColorPicker(activeColor) {
  const wrap = document.getElementById('pmColorPicker');
  wrap.innerHTML = COLORS.map((c) => `
    <button type="button" class="color-swatch ${c === activeColor ? 'active' : ''}" data-color="${c}" style="background:${c}"></button>
  `).join('');
}

function openCreateProfileModal() {
  document.getElementById('profileModalTitle').textContent = 'Novo Perfil de Save';
  document.getElementById('pmProfileId').value = '';
  document.getElementById('pmName').value = '';
  document.getElementById('pmDescription').value = '';
  const pmTkNew = document.getElementById('pmDisableTrueKeys');
  if (pmTkNew) pmTkNew.checked = Boolean(appState?.config?.disableTrueKeys);
  const pmAchNew = document.getElementById('pmDisableAchievements');
  if (pmAchNew) pmAchNew.checked = Boolean(appState?.config?.disableAchievements);
  const pmPtHNew = document.getElementById('pmPlaytimeHours');
  const pmPtMNew = document.getElementById('pmPlaytimeMinutes');
  if (pmPtHNew) { pmPtHNew.value = '0'; pmPtHNew.dataset.initialH = '0'; }
  if (pmPtMNew) { pmPtMNew.value = '0'; pmPtMNew.dataset.initialM = '0'; }
  document.getElementById('pmSourceDir').value = '';
  document.getElementById('pmSourcePreview').classList.add('hidden');
  document.getElementById('pmSourceSection').classList.remove('hidden');
  document.querySelector('input[name="pmSourceMode"][value="import"]').checked = true;
  document.getElementById('pmImportDirGroup').classList.remove('hidden');
  document.getElementById('pmSubmitBtn').textContent = 'Criar Perfil e Copiar pro AppData';
  renderColorPicker(COLORS[(appState?.profiles?.length || 0) % COLORS.length]);
  openModal('profileModal');
}

function openEditProfileModal(profileId) {
  const profile = appState.profiles.find((p) => p.id === profileId);
  if (!profile) return;
  document.getElementById('profileModalTitle').textContent = `Editar Perfil — ${profile.name}`;
  document.getElementById('pmProfileId').value = profile.id;
  document.getElementById('pmName').value = profile.name;
  document.getElementById('pmDescription').value = profile.description || '';
  const pmTkEdit = document.getElementById('pmDisableTrueKeys');
  if (pmTkEdit) {
    pmTkEdit.checked = typeof profile.disableTrueKeys === 'boolean'
      ? profile.disableTrueKeys
      : Boolean(appState?.config?.disableTrueKeys);
  }
  const pmAchEdit = document.getElementById('pmDisableAchievements');
  if (pmAchEdit) {
    pmAchEdit.checked = typeof profile.disableAchievements === 'boolean'
      ? profile.disableAchievements
      : Boolean(appState?.config?.disableAchievements);
  }
  const totalMins = Math.floor((Number(profile.playtimeSeconds) || 0) / 60);
  const initH = String(Math.floor(totalMins / 60));
  const initM = String(totalMins % 60);
  const pmPtHEdit = document.getElementById('pmPlaytimeHours');
  const pmPtMEdit = document.getElementById('pmPlaytimeMinutes');
  if (pmPtHEdit) { pmPtHEdit.value = initH; pmPtHEdit.dataset.initialH = initH; }
  if (pmPtMEdit) { pmPtMEdit.value = initM; pmPtMEdit.dataset.initialM = initM; }
  document.getElementById('pmSourceSection').classList.add('hidden');
  document.getElementById('pmSubmitBtn').textContent = 'Salvar Alterações';
  renderColorPicker(profile.color || COLORS[0]);
  openModal('profileModal');
}

async function previewProfileSourceDir(dirPath) {
  const previewEl = document.getElementById('pmSourcePreview');
  if (!dirPath || !dirPath.trim()) {
    previewEl.classList.add('hidden');
    return;
  }
  const res = await api('/api/preview-folder', {
    method: 'POST',
    body: { path: dirPath }
  });
  if (!res || !res.preview) {
    previewEl.classList.add('hidden');
    return;
  }
  const p = res.preview;
  previewEl.innerHTML = `
    <strong>✓ Pasta válida encontrada!</strong>
    ${p.autoDetectedSubdir ? `<br/><span style="color:#00e5ff;">🔍 Pasta real de saves detectada automaticamente em: <code>${escapeHtml(p.path)}</code></span>` : ''}
    <br/>Serão copiados <strong>${p.fileCount} arquivo(s)</strong> (${escapeHtml(p.formattedSize)}) para o AppData.
    ${p.latestMtimeIso ? `<br/>Última modificação: ${formatDate(p.latestMtimeIso)}` : ''}
    ${p.fileCount === 0 ? '<br/><span style="color:#ffb703;">Atenção: esta pasta está vazia no momento.</span>' : ''}
  `;
  previewEl.classList.remove('hidden');
}

// ========================
// PLAY / SWITCH / CONFIRM FLOW
// ========================
async function triggerProfileAction(mode, profileId, extraBody = {}) {
  const endpoint = mode === 'play'
    ? `/api/profiles/${encodeURIComponent(profileId)}/play`
    : `/api/profiles/${encodeURIComponent(profileId)}/switch`;

  const payload = { ...extraBody };
  if (selectedLauncherId && !payload.launcherId) {
    payload.launcherId = selectedLauncherId;
  }

  const loadingMsg = mode === 'play'
    ? 'Validando saves, criando backup e iniciando o Launcher...'
    : 'Aplicando perfil e criando backup de segurança...';

  const res = await api(endpoint, { method: 'POST', body: payload, loadingMsg });
  if (!res) return;

  if (res.requiresConfirmation) {
    openConfirmationModal(res.confirmation, (resolution, newProfileName) => {
      triggerProfileAction(mode, profileId, { resolution, newProfileName });
    });
    return;
  }

  const summary = (res.steps || []).join(' • ');
  showToast(
    mode === 'play' ? `🎮 GTA VI iniciado com "${res.profile.name}"!` : `✓ Perfil "${res.profile.name}" ativado!`,
    summary
  );
}

function openConfirmationModal(conf, onConfirm) {
  pendingConfirmAction = onConfirm;
  document.getElementById('cmTitle').textContent = conf.title || 'Confirmação necessária';
  document.getElementById('cmDescription').textContent = conf.description || '';

  const detailsEl = document.getElementById('cmDetails');
  const detailLines = [];
  if (conf.lastProfileName) detailLines.push(`<div><strong>Último perfil usado:</strong> ${escapeHtml(conf.lastProfileName)}</div>`);
  if (conf.targetProfileName) detailLines.push(`<div><strong>Perfil selecionado:</strong> ${escapeHtml(conf.targetProfileName)}</div>`);
  if (conf.fileCount !== undefined) detailLines.push(`<div><strong>Pasta do jogo agora:</strong> ${conf.fileCount} arquivo(s) (${escapeHtml(conf.formattedSize || '')})</div>`);
  if (conf.latestMtimeIso) detailLines.push(`<div><strong>Timestamp mais recente:</strong> ${formatDate(conf.latestMtimeIso)}</div>`);
  if (conf.diff) {
    detailLines.push(`<div><strong>Alterações detectadas:</strong> +${conf.diff.addedCount} novo(s), ~${conf.diff.modifiedCount} modificado(s), -${conf.diff.removedCount} removido(s)</div>`);
    if (conf.diff.sampleChanged && conf.diff.sampleChanged.length > 0) {
      detailLines.push(`<div><strong>Arquivos:</strong> <code>${escapeHtml(conf.diff.sampleChanged.join(', '))}</code></div>`);
    }
  }

  if (detailLines.length > 0) {
    detailsEl.innerHTML = detailLines.join('');
    detailsEl.classList.remove('hidden');
  } else {
    detailsEl.classList.add('hidden');
  }

  const optsWrap = document.getElementById('cmOptions');
  const options = conf.options || [];
  optsWrap.innerHTML = options.map((opt, i) => `
    <label class="cm-option">
      <input type="radio" name="cmOption" value="${escapeHtml(opt.id)}" ${opt.recommended || i === 0 ? 'checked' : ''} />
      <div>
        <strong>${escapeHtml(opt.label)}</strong>
        <span>${escapeHtml(opt.description || '')}</span>
      </div>
    </label>
  `).join('');

  const newNameWrap = document.getElementById('cmNewProfileNameWrap');
  const newNameInput = document.getElementById('cmNewProfileName');
  newNameInput.value = `Save Preservado ${new Date().toLocaleDateString('pt-BR').replace(/\//g, '-')}`;

  const toggleNewName = () => {
    const chosen = document.querySelector('input[name="cmOption"]:checked')?.value;
    newNameWrap.classList.toggle('hidden', chosen !== 'import_as_new_profile');
  };
  optsWrap.querySelectorAll('input[name="cmOption"]').forEach((r) => r.addEventListener('change', toggleNewName));
  toggleNewName();

  openModal('confirmModal');
}

async function handleSyncSession() {
  const res = await api('/api/sync-session', {
    method: 'POST',
    body: { confirm: false },
    loadingMsg: 'Verificando timestamps da pasta de saves...'
  });
  if (!res) return;

  if (res.upToDate) {
    showToast('Tudo sincronizado!', res.message);
    return;
  }

  if (res.needsConfirmation) {
    const conf = {
      title: res.mode === 'junction'
        ? 'Sessão em Modo Link Simbólico (Junction)'
        : 'Confirmar Sincronização da Sessão (Validação de Timestamp)',
      description: res.message + (res.warningOlder ? ' ⚠️ ATENÇÃO: Os arquivos da pasta do jogo parecem MAIS ANTIGOS do que o perfil no AppData!' : ''),
      lastProfileName: res.profileName,
      diff: res.diff || null,
      latestMtimeIso: res.latestMtimeIso || res.diff?.afterLatestMtimeIso,
      options: [
        {
          id: 'confirm_sync',
          label: res.mode === 'junction'
            ? `Criar backup pós-sessão de "${res.profileName}" agora`
            : `Confirmar: copiar progresso para "${res.profileName}" (com backup prévio)`,
          description: res.mode === 'junction'
            ? 'Salva um snapshot de segurança na aba Backups.'
            : 'Faz backup do estado antigo do perfil antes de atualizar com os arquivos mais recentes.',
          recommended: true
        }
      ]
    };

    openConfirmationModal(conf, async () => {
      const done = await api('/api/sync-session', {
        method: 'POST',
        body: { confirm: true, targetProfileId: res.profileId },
        loadingMsg: 'Sincronizando e criando backup de segurança...'
      });
      if (done) {
        showToast('Sessão verificada com sucesso!', done.message);
      }
    });
  }
}

// ========================
// RESTORE BACKUP MODAL
// ========================
function openRestoreBackupModal(backupId) {
  const backup = appState.backups.find((b) => b.id === backupId);
  if (!backup) return;
  pendingRestoreBackup = backup;

  document.getElementById('rmSummary').textContent =
    `Backup de "${backup.profileName}" criado em ${formatDate(backup.createdAt)} (${backup.fileCount} arquivo(s), ${backup.formattedSize}). Escolha onde restaurar:`;

  const origExists = appState.profiles.some((p) => p.id === backup.profileId);
  const options = [];
  if (origExists) {
    options.push({
      id: 'original_profile',
      label: `Restaurar no perfil original ("${backup.profileName}")`,
      description: 'Substitui os arquivos do perfil no AppData por este backup (após criar backup de segurança).',
      recommended: true
    });
  }
  options.push({
    id: 'new_profile',
    label: 'Restaurar como um NOVO perfil',
    description: 'Cria um perfil separado no AppData sem mexer nos perfis existentes.',
    recommended: !origExists
  });
  if (appState.gameSaveStatus.configured) {
    options.push({
      id: 'game_dir',
      label: 'Restaurar diretamente na pasta do jogo',
      description: 'Coloca os arquivos deste backup direto na pasta de saves do GTA VI.',
      recommended: false
    });
  }

  const wrap = document.getElementById('rmOptions');
  wrap.innerHTML = options.map((opt, idx) => `
    <label class="cm-option">
      <input type="radio" name="rmOption" value="${opt.id}" ${opt.recommended || idx === 0 ? 'checked' : ''} />
      <div>
        <strong>${escapeHtml(opt.label)}</strong>
        <span>${escapeHtml(opt.description)}</span>
      </div>
    </label>
  `).join('');

  const newNameWrap = document.getElementById('rmNewNameWrap');
  const newNameInput = document.getElementById('rmNewProfileName');
  newNameInput.value = `${backup.profileName} (Restaurado)`;

  const toggle = () => {
    const v = document.querySelector('input[name="rmOption"]:checked')?.value;
    newNameWrap.classList.toggle('hidden', v !== 'new_profile');
  };
  wrap.querySelectorAll('input[name="rmOption"]').forEach((r) => r.addEventListener('change', toggle));
  toggle();

  openModal('restoreModal');
}

// ========================
// EVENT LISTENERS
// ========================
function switchTab(tabName) {
  document.querySelectorAll('.nav-item').forEach((b) => b.classList.toggle('active', b.dataset.tab === tabName));
  document.querySelectorAll('.tab-panel').forEach((p) => p.classList.toggle('active', p.id === `tab-${tabName}`));
  if (tabName === 'logs') loadLogs();
  if (tabName === 'achievements') loadAchievementsTab(achViewingProfileId || selectedProfileId);
}

function wireEvents() {
  // Navegação
  document.querySelectorAll('.nav-item').forEach((btn) => {
    btn.addEventListener('click', () => switchTab(btn.dataset.tab));
  });

  document.getElementById('btnGoToSettings').addEventListener('click', () => switchTab('settings'));
  document.getElementById('btnSettingsGoLaunchers').addEventListener('click', () => switchTab('launchers'));

  // Launchers / Builds
  document.getElementById('btnNewLauncher').addEventListener('click', openCreateLauncherModal);
  document.getElementById('btnHeroManageLaunchers').addEventListener('click', () => switchTab('launchers'));

  document.getElementById('heroLauncherSelect').addEventListener('change', async (e) => {
    const id = e.target.value;
    if (!id) return;
    const res = await api(`/api/launchers/${encodeURIComponent(id)}/select`, {
      method: 'POST',
      body: {},
      loadingMsg: 'Alternando launcher ativo...'
    });
    if (res && res.launcher) {
      showToast(`🚀 Launcher ativo: ${res.launcher.name}`, res.launcher.launcherExe || res.launcher.launcherDir);
    }
  });

  document.getElementById('heroEnableTrueKeys')?.addEventListener('change', async (e) => {
    const enabled = Boolean(e.target.checked);
    const disableTrueKeys = !enabled;
    const selectedProfile = (appState?.profiles || []).find((p) => p.id === selectedProfileId);
    const res = selectedProfile
      ? await api(`/api/profiles/${encodeURIComponent(selectedProfile.id)}`, {
          method: 'PUT',
          body: { disableTrueKeys }
        })
      : await api('/api/settings', {
          method: 'POST',
          body: { disableTrueKeys }
        });
    if (res) {
      const tkState = res.state?.trueKeysStatus?.state;
      const scopeLabel = selectedProfile ? `Salvo no perfil "${selectedProfile.name}". ` : '';
      if (disableTrueKeys) {
        showToast(
          '🎮 TrueKeys desativado (Modo Controle)',
          scopeLabel + (tkState === 'disabled'
            ? 'DLL original restaurada. Pode jogar com o controle normalmente.'
            : 'Será aplicado automaticamente ao clicar em Jogar (feche o jogo se estiver aberto).')
        );
      } else {
        showToast(
          '⌨️ TrueKeys ativado (Teclado/Mouse)',
          scopeLabel + (tkState === 'enabled'
            ? 'TrueKeys pronto para iniciar com o jogo.'
            : 'Será reativado automaticamente ao clicar em Jogar.')
        );
      }
    }
  });

  const openTrueKeysIni = async () => {
    const res = await api('/api/open-truekeys-ini', { method: 'POST', body: {} });
    if (res && res.path) {
      showToast('📝 truekeys.ini aberto', res.path);
    }
  };
  document.getElementById('btnHeroOpenTrueKeysIni')?.addEventListener('click', openTrueKeysIni);
  document.getElementById('btnSettingsOpenTrueKeysIni')?.addEventListener('click', openTrueKeysIni);

  document.getElementById('heroEnableAchievements')?.addEventListener('change', async (e) => {
    const enabled = Boolean(e.target.checked);
    const disableAchievements = !enabled;
    const selectedProfile = (appState?.profiles || []).find((p) => p.id === selectedProfileId);
    const res = selectedProfile
      ? await api(`/api/profiles/${encodeURIComponent(selectedProfile.id)}`, {
          method: 'PUT',
          body: { disableAchievements }
        })
      : await api('/api/settings', {
          method: 'POST',
          body: { disableAchievements }
        });
    if (res) {
      const achState = res.state?.achievementsStatus?.state;
      const isMeritline = res.state?.achievementsStatus?.provider === 'meritline';
      const shortcutText = isMeritline ? 'PS / Guide / Ctrl+Shift+F8' : 'F11';
      const scopeLabel = selectedProfile ? `Salvo no perfil "${selectedProfile.name}". ` : '';
      if (disableAchievements) {
        showToast(
          '🚫 Achievements desativado',
          scopeLabel + (achState === 'disabled'
            ? 'Achievements.dll pausada para esta build.'
            : 'Será pausado automaticamente ao clicar em Jogar.')
        );
      } else {
        showToast(
          isMeritline ? '🏆 Meritline Achievements ativado' : '🏆 Achievements ativado',
          scopeLabel + (achState === 'enabled'
            ? `Achievements.dll pronta (atalho: ${shortcutText}).`
            : 'Será reativado automaticamente ao clicar em Jogar.')
        );
      }
    }
  });

  const openAchievementsConfig = async () => {
    const res = await api('/api/open-achievements-config', { method: 'POST', body: {} });
    if (res && res.path) {
      const isMeritline = appState?.achievementsStatus?.provider === 'meritline';
      showToast(
        isMeritline ? '🎨 Pasta de temas do Meritline aberta' : '📝 config.ini de Achievements aberto',
        res.path
      );
    }
  };
  const openAchievementsLog = async () => {
    const res = await api('/api/open-achievements-log', { method: 'POST', body: {} });
    if (res && res.path) {
      showToast('📄 achievements.log aberto', res.path);
    }
  };
  document.getElementById('btnHeroOpenAchievementsConfig')?.addEventListener('click', openAchievementsConfig);
  document.getElementById('btnSettingsOpenAchievementsConfig')?.addEventListener('click', openAchievementsConfig);
  document.getElementById('btnHeroOpenAchievementsLog')?.addEventListener('click', openAchievementsLog);
  document.getElementById('btnSettingsOpenAchievementsLog')?.addEventListener('click', openAchievementsLog);

  // Badges clicáveis 🏆 X/54 -> abrem a aba Achievements direto no perfil
  document.addEventListener('click', (e) => {
    const achBadge = e.target.closest('[data-open-achievements]');
    if (!achBadge) return;
    e.stopPropagation();
    openAchievementsForProfile(achBadge.dataset.openAchievements);
  });

  // Aba Achievements
  document.getElementById('achProfileSelect')?.addEventListener('change', (e) => {
    if (e.target.value) loadAchievementsTab(e.target.value);
  });
  document.getElementById('btnRefreshAchievements')?.addEventListener('click', async () => {
    await api('/api/state');
    await loadAchievementsTab(achViewingProfileId || selectedProfileId);
    showToast('🏆 Achievements atualizados');
  });
  document.getElementById('btnAchToggleLang')?.addEventListener('click', () => {
    achLang = achLang === 'pt' ? 'en' : 'pt';
    try { localStorage.setItem('gtavi_saveswitcher_ach_lang', achLang); } catch { /* ignore */ }
    renderAchievementsTab();
  });
  document.getElementById('achFilterGroup')?.addEventListener('click', (e) => {
    const btn = e.target.closest('[data-ach-filter]');
    if (!btn) return;
    achFilter = btn.dataset.achFilter;
    renderAchievementsTab();
  });
  document.getElementById('achSearchInput')?.addEventListener('input', (e) => {
    achSearch = e.target.value || '';
    renderAchievementsTab();
  });
  document.getElementById('achSortSelect')?.addEventListener('change', (e) => {
    achSort = e.target.value || 'game';
    renderAchievementsTab();
  });
  document.getElementById('achList')?.addEventListener('click', async (e) => {
    const pinBtn = e.target.closest('[data-ach-pin]');
    if (!pinBtn || !achViewingProfileId) return;
    const id = Number.parseInt(pinBtn.dataset.achPin, 10);
    if (!Number.isFinite(id)) return;
    const res = await api(`/api/profiles/${encodeURIComponent(achViewingProfileId)}/achievements/pin`, {
      method: 'POST',
      body: { id }
    });
    if (res && cachedAchievementsData) {
      cachedAchievementsData.pinnedIds = res.pinnedIds || [];
      renderAchievementsTab();
    }
  });

  document.getElementById('lmColorPicker').addEventListener('click', (e) => {
    const btn = e.target.closest('.color-swatch');
    if (!btn) return;
    document.querySelectorAll('#lmColorPicker .color-swatch').forEach((s) => s.classList.remove('active'));
    btn.classList.add('active');
  });

  document.getElementById('btnPickLmLauncherDir').addEventListener('click', async () => {
    const res = await api('/api/pick-folder', {
      method: 'POST',
      body: {
        title: 'Selecione a pasta do Launcher / Build',
        initialDir: document.getElementById('lmLauncherDir').value || appState?.config?.launcherDir || ''
      }
    });
    if (res && res.path) {
      document.getElementById('lmLauncherDir').value = res.path;
      const scan = await api('/api/scan-launcher', { method: 'POST', body: { dir: res.path } });
      if (scan && scan.executables) {
        populateLmLauncherDropdown(scan.executables, scan.executables[0]?.relPath || '');
        if (scan.executables.length > 0) {
          document.getElementById('lmLauncherExe').value = scan.executables[0].relPath;
        }
      }
    }
  });

  document.getElementById('lmLauncherExeSelect').addEventListener('change', (e) => {
    if (e.target.value) {
      document.getElementById('lmLauncherExe').value = e.target.value;
    }
  });

  document.getElementById('btnPickLmLauncherFile').addEventListener('click', async () => {
    const res = await api('/api/pick-file', {
      method: 'POST',
      body: {
        title: 'Selecione o executável ou script do Launcher (.cmd / .exe)',
        initialDir: document.getElementById('lmLauncherDir').value || appState?.config?.launcherDir || ''
      }
    });
    if (res && res.path) {
      document.getElementById('lmLauncherExe').value = res.path;
      if (!document.getElementById('lmLauncherDir').value.trim()) {
        const idx = Math.max(res.path.lastIndexOf('\\'), res.path.lastIndexOf('/'));
        if (idx > 0) document.getElementById('lmLauncherDir').value = res.path.slice(0, idx);
      }
    }
  });

  document.getElementById('btnPickLmGameSaveDir').addEventListener('click', async () => {
    const res = await api('/api/pick-folder', {
      method: 'POST',
      body: {
        title: 'Selecione a pasta de saves desta Build',
        initialDir: document.getElementById('lmGameSaveDir').value || appState?.config?.gameSaveDir || ''
      }
    });
    if (res && res.path) {
      document.getElementById('lmGameSaveDir').value = res.path;
    }
  });

  document.getElementById('launcherForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const editId = document.getElementById('lmLauncherId').value;
    const payload = {
      name: document.getElementById('lmName').value.trim(),
      description: document.getElementById('lmDescription').value.trim(),
      color: document.querySelector('#lmColorPicker .color-swatch.active')?.dataset.color || COLORS[1],
      launcherDir: document.getElementById('lmLauncherDir').value.trim(),
      launcherExe: document.getElementById('lmLauncherExe').value.trim(),
      launcherArgs: document.getElementById('lmLauncherArgs').value.trim(),
      disableTrueKeys: Boolean(document.getElementById('lmDisableTrueKeys')?.checked),
      disableAchievements: Boolean(document.getElementById('lmDisableAchievements')?.checked),
      gameSaveDir: document.getElementById('lmGameSaveDir').value.trim()
    };

    if (editId) {
      const res = await api(`/api/launchers/${encodeURIComponent(editId)}`, {
        method: 'PUT',
        body: payload,
        loadingMsg: 'Salvando launcher...'
      });
      if (res) {
        closeModal('launcherModal');
        showToast('Launcher atualizado!', `"${res.launcher.name}" salvo com sucesso.`);
      }
      return;
    }

    const res = await api('/api/launchers', {
      method: 'POST',
      body: { ...payload, selectAfterCreate: true },
      loadingMsg: 'Validando e criando launcher...'
    });
    if (res) {
      closeModal('launcherModal');
      showToast(`🚀 Launcher "${res.launcher.name}" criado!`, 'Selecionado como launcher ativo.');
    }
  });

  document.getElementById('launchersGrid').addEventListener('click', async (e) => {
    const actionBtn = e.target.closest('[data-launcher-action]');
    if (actionBtn) {
      e.stopPropagation();
      const action = actionBtn.dataset.launcherAction;
      const id = actionBtn.dataset.id;
      const launcher = (appState?.launchers || []).find((l) => l.id === id);
      if (!launcher) return;

      if (action === 'edit') {
        openEditLauncherModal(id);
      } else if (action === 'clone') {
        const res = await api(`/api/launchers/${encodeURIComponent(id)}/duplicate`, {
          method: 'POST',
          body: {},
          loadingMsg: `Clonando "${launcher.name}"...`
        });
        if (res) {
          showToast('Launcher clonado!', `Criado "${res.launcher.name}".`);
        }
      } else if (action === 'export') {
        await exportProfileById(id);
      } else if (action === 'open') {
        if (launcher.launcherDir) {
          api('/api/open-explorer', { method: 'POST', body: { path: launcher.launcherDir } });
        }
      } else if (action === 'delete') {
        openConfirmationModal({
          title: `Excluir o launcher "${launcher.name}"?`,
          description: 'Isso remove apenas o atalho/configuração deste launcher do SaveSwitcher. Nenhum arquivo da build ou save será apagado do computador.',
          options: [
            {
              id: 'confirm_delete_launcher',
              label: `Sim, remover "${launcher.name}" da lista`,
              description: 'Seus arquivos da build e seus perfis de save continuam intactos.',
              recommended: true
            }
          ]
        }, async () => {
          const res = await api(`/api/launchers/${encodeURIComponent(id)}`, {
            method: 'DELETE',
            loadingMsg: `Removendo "${launcher.name}"...`
          });
          if (res) {
            showToast('Launcher removido', `"${launcher.name}" foi removido da lista.`);
          }
        });
      }
      return;
    }

    const card = e.target.closest('.launcher-card');
    if (card) {
      const id = card.dataset.launcherId;
      if (id === selectedLauncherId) return;
      const res = await api(`/api/launchers/${encodeURIComponent(id)}/select`, {
        method: 'POST',
        body: {},
        loadingMsg: 'Alternando launcher ativo...'
      });
      if (res && res.launcher) {
        showToast(`🚀 Launcher ativo: ${res.launcher.name}`, res.launcher.launcherExe || res.launcher.launcherDir);
      }
    }
  });

  // Fechar modais
  document.querySelectorAll('[data-close-modal]').forEach((btn) => {
    btn.addEventListener('click', () => closeModal(btn.dataset.closeModal));
  });

  // Abrir pastas no Explorer
  document.getElementById('btnOpenAppData').addEventListener('click', () => {
    if (appState) api('/api/open-explorer', { method: 'POST', body: { path: appState.dataDir } });
  });
  document.getElementById('btnSettingsOpenAppData').addEventListener('click', () => {
    if (appState) api('/api/open-explorer', { method: 'POST', body: { path: appState.dataDir } });
  });
  document.getElementById('btnOpenBackupsFolder').addEventListener('click', () => {
    if (appState) api('/api/open-explorer', { method: 'POST', body: { path: appState.backupsDir } });
  });

  // Criar / Importar perfil
  document.getElementById('btnNewProfile').addEventListener('click', openCreateProfileModal);
  document.getElementById('btnHeroCreateProfile').addEventListener('click', openCreateProfileModal);

  const exportProfileById = async (profileId) => {
    const profile = (appState?.profiles || []).find((p) => p.id === profileId);
    const label = profile ? `"${profile.name}"` : 'perfil';
    const res = await api(`/api/profiles/${encodeURIComponent(profileId)}/export`, {
      method: 'POST',
      body: {},
      loadingMsg: `Compactando ${label} em .zip...`
    });
    if (res && !res.cancelled) {
      const achInfo = res.includesAchievements
        ? ` + 🏆 ${res.achievementsUnlocked}/${res.achievementsTotal || 54} achievements`
        : '';
      showToast(
        `📤 Perfil "${res.profileName}" exportado!`,
        `${res.formattedZipSize} (${res.saveFiles} arq. de save${achInfo}) salvo em ${res.zipPath}`
      );
    }
  };

  const importProfileFromZip = async () => {
    const res = await api('/api/profiles/import-zip', {
      method: 'POST',
      body: {},
      loadingMsg: 'Extraindo e importando perfil (.zip)...'
    });
    if (res && !res.cancelled && res.profile) {
      selectedProfileId = res.profile.id;
      const achInfo = res.importedAchievements
        ? ` + 🏆 ${res.achievementsUnlocked}/${res.achievementsTotal || 54} achievements`
        : '';
      showToast(
        `📥 Perfil "${res.profile.name}" importado!`,
        `${res.copiedFiles} arquivo(s) (${res.formattedSize})${achInfo} prontos para jogar.`
      );
    }
  };

  document.getElementById('btnImportProfileZip')?.addEventListener('click', importProfileFromZip);
  document.getElementById('btnHeroImportProfileZip')?.addEventListener('click', importProfileFromZip);

  document.getElementById('pmColorPicker').addEventListener('click', (e) => {
    const btn = e.target.closest('.color-swatch');
    if (!btn) return;
    document.querySelectorAll('#pmColorPicker .color-swatch').forEach((s) => s.classList.remove('active'));
    btn.classList.add('active');
  });

  document.querySelectorAll('input[name="pmSourceMode"]').forEach((radio) => {
    radio.addEventListener('change', () => {
      const mode = document.querySelector('input[name="pmSourceMode"]:checked').value;
      document.getElementById('pmImportDirGroup').classList.toggle('hidden', mode !== 'import');
    });
  });

  document.getElementById('btnPickProfileSource').addEventListener('click', async () => {
    const res = await api('/api/pick-folder', {
      method: 'POST',
      body: {
        title: 'Selecione a pasta onde está o save deste perfil',
        initialDir: document.getElementById('pmSourceDir').value || appState?.config?.gameSaveDir || ''
      }
    });
    if (res && res.path) {
      document.getElementById('pmSourceDir').value = res.path;
      previewProfileSourceDir(res.path);
    }
  });

  document.getElementById('pmSourceDir').addEventListener('blur', (e) => {
    if (e.target.value.trim()) previewProfileSourceDir(e.target.value.trim());
  });

  document.getElementById('profileForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const editId = document.getElementById('pmProfileId').value;
    const name = document.getElementById('pmName').value.trim();
    const description = document.getElementById('pmDescription').value.trim();
    const color = document.querySelector('#pmColorPicker .color-swatch.active')?.dataset.color || COLORS[0];
    const disableTrueKeys = Boolean(document.getElementById('pmDisableTrueKeys')?.checked);
    const disableAchievements = Boolean(document.getElementById('pmDisableAchievements')?.checked);
    const pmPtH = document.getElementById('pmPlaytimeHours');
    const pmPtM = document.getElementById('pmPlaytimeMinutes');
    const hoursVal = Math.max(0, Math.floor(Number(pmPtH?.value) || 0));
    const minsVal = Math.max(0, Math.min(59, Math.floor(Number(pmPtM?.value) || 0)));
    const computedPlaytimeSeconds = hoursVal * 3600 + minsVal * 60;
    const playtimeChanged = !pmPtH || String(hoursVal) !== pmPtH.dataset.initialH || String(minsVal) !== pmPtM?.dataset.initialM;

    if (editId) {
      const updateBody = { name, description, color, disableTrueKeys, disableAchievements };
      if (playtimeChanged) {
        updateBody.playtimeSeconds = computedPlaytimeSeconds;
      }
      const res = await api(`/api/profiles/${encodeURIComponent(editId)}`, {
        method: 'PUT',
        body: updateBody,
        loadingMsg: 'Salvando perfil...'
      });
      if (res) {
        closeModal('profileModal');
        showToast('Perfil atualizado!', `"${name}" salvo com sucesso.`);
      }
      return;
    }

    const sourceMode = document.querySelector('input[name="pmSourceMode"]:checked').value;
    const sourceDir = document.getElementById('pmSourceDir').value.trim();

    const res = await api('/api/profiles', {
      method: 'POST',
      body: { name, description, color, sourceMode, sourceDir, disableTrueKeys, disableAchievements, playtimeSeconds: computedPlaytimeSeconds },
      loadingMsg: 'Copiando arquivos de save para o AppData...'
    });
    if (res) {
      selectedProfileId = res.profile.id;
      closeModal('profileModal');
      showToast(
        `Perfil "${res.profile.name}" criado!`,
        `${res.copiedFiles} arquivo(s) (${res.formattedSize}) copiados para o AppData.`
      );
    }
  });

  // Grid de Perfis (seleção + ações)
  document.getElementById('profilesGrid').addEventListener('click', async (e) => {
    const actionBtn = e.target.closest('[data-action]');
    if (actionBtn) {
      e.stopPropagation();
      const action = actionBtn.dataset.action;
      const id = actionBtn.dataset.id;
      const profile = appState.profiles.find((p) => p.id === id);
      if (!profile) return;

      if (action === 'edit') {
        openEditProfileModal(id);
      } else if (action === 'clone') {
        const res = await api(`/api/profiles/${encodeURIComponent(id)}/duplicate`, {
          method: 'POST',
          body: {},
          loadingMsg: `Clonando "${profile.name}"...`
        });
        if (res) {
          selectedProfileId = res.profile.id;
          showToast('Perfil clonado!', `Criado "${res.profile.name}" com ${res.copiedFiles} arquivo(s).`);
        }
      } else if (action === 'export') {
        await exportProfileById(id);
      } else if (action === 'open') {
        api('/api/open-explorer', { method: 'POST', body: { path: profile.saveDir } });
      } else if (action === 'delete') {
        openConfirmationModal({
          title: `Excluir o perfil "${profile.name}"?`,
          description: `Tem certeza que deseja excluir este perfil? Por segurança, faremos um backup automático completo dele antes de apagar (você poderá restaurá-lo na aba Backups se mudar de ideia).`,
          options: [
            {
              id: 'confirm_delete',
              label: `Sim, fazer backup de segurança e excluir "${profile.name}"`,
              description: 'Se o perfil estiver linkado via Junction, apenas o link será desfeito antes.',
              recommended: true
            }
          ]
        }, async () => {
          const res = await api(`/api/profiles/${encodeURIComponent(id)}`, {
            method: 'DELETE',
            loadingMsg: `Criando backup e excluindo "${profile.name}"...`
          });
          if (res) {
            showToast('Perfil excluído com segurança', res.safetyBackup ? 'Backup de segurança salvo na aba Backups.' : '');
          }
        });
      }
      return;
    }

    const card = e.target.closest('.profile-card');
    if (card) {
      selectedProfileId = card.dataset.profileId;
      renderHero();
      renderHeroTrueKeysToggle();
      renderHeroAchievementsToggle();
      renderProfilesGrid();
      api('/api/settings', { method: 'POST', body: { selectedProfileId } });
    }
  });

  // Botões Hero: Play, Aplicar, Backup Rápido, Sincronizar
  document.getElementById('btnPlaySelected').addEventListener('click', () => {
    if (selectedProfileId) triggerProfileAction('play', selectedProfileId);
  });
  document.getElementById('btnSwitchOnly').addEventListener('click', () => {
    if (selectedProfileId) triggerProfileAction('switch', selectedProfileId);
  });
  document.getElementById('btnQuickBackup').addEventListener('click', async () => {
    if (!selectedProfileId) return;
    const res = await api('/api/backups', {
      method: 'POST',
      body: { target: 'profile', profileId: selectedProfileId },
      loadingMsg: 'Criando backup manual...'
    });
    if (res) showToast('Backup manual criado!', `${res.backup.fileCount} arquivo(s) protegidos.`);
  });
  document.getElementById('btnHeroExportProfile')?.addEventListener('click', () => {
    if (selectedProfileId) exportProfileById(selectedProfileId);
  });
  document.getElementById('btnSyncSession').addEventListener('click', handleSyncSession);
  document.getElementById('btnBannerSync').addEventListener('click', handleSyncSession);

  // Confirmar modal de confirmação
  document.getElementById('cmConfirmBtn').addEventListener('click', () => {
    const chosen = document.querySelector('input[name="cmOption"]:checked')?.value;
    const newName = document.getElementById('cmNewProfileName').value.trim();
    const fn = pendingConfirmAction;
    pendingConfirmAction = null;
    closeModal('confirmModal');
    if (fn) fn(chosen, newName);
  });

  // Backups
  document.getElementById('btnBackupSelectedProfile').addEventListener('click', async () => {
    if (!selectedProfileId) {
      showToast('Selecione um perfil primeiro', 'Vá na aba Perfis ou crie um novo perfil.', 'warn');
      return;
    }
    const res = await api('/api/backups', {
      method: 'POST',
      body: { target: 'profile', profileId: selectedProfileId },
      loadingMsg: 'Criando backup manual do perfil...'
    });
    if (res) showToast('Backup criado!', res.backup.note);
  });

  document.getElementById('btnBackupGameDir').addEventListener('click', async () => {
    const res = await api('/api/backups', {
      method: 'POST',
      body: { target: 'game_dir' },
      loadingMsg: 'Fazendo backup da pasta atual do jogo...'
    });
    if (res) showToast('Backup da pasta do jogo criado!', `${res.backup.fileCount} arquivo(s) salvos.`);
  });

  document.getElementById('backupsList').addEventListener('click', (e) => {
    const restoreBtn = e.target.closest('[data-restore-backup]');
    if (restoreBtn) {
      openRestoreBackupModal(restoreBtn.dataset.restoreBackup);
      return;
    }
    const delBtn = e.target.closest('[data-delete-backup]');
    if (delBtn) {
      const id = delBtn.dataset.deleteBackup;
      openConfirmationModal({
        title: 'Remover este backup permanentemente?',
        description: 'Esta ação remove apenas este snapshot de backup para liberar espaço em disco.',
        options: [{ id: 'del', label: 'Sim, apagar este backup', recommended: true }]
      }, async () => {
        const res = await api(`/api/backups/${encodeURIComponent(id)}`, {
          method: 'DELETE',
          loadingMsg: 'Removendo backup...'
        });
        if (res) showToast('Backup removido');
      });
    }
  });

  document.getElementById('rmConfirmBtn').addEventListener('click', async () => {
    if (!pendingRestoreBackup) return;
    const targetMode = document.querySelector('input[name="rmOption"]:checked')?.value;
    const newProfileName = document.getElementById('rmNewProfileName').value.trim();
    const backupId = pendingRestoreBackup.id;
    pendingRestoreBackup = null;
    closeModal('restoreModal');

    const res = await api(`/api/backups/${encodeURIComponent(backupId)}/restore`, {
      method: 'POST',
      body: { targetMode, newProfileName },
      loadingMsg: 'Criando backup de segurança e restaurando arquivos...'
    });
    if (res) {
      showToast('Backup restaurado com sucesso!', 'Um backup de segurança do estado anterior também foi guardado.');
    }
  });

  // Configurações
  document.getElementById('btnPickGameSaveDir').addEventListener('click', async () => {
    const res = await api('/api/pick-folder', {
      method: 'POST',
      body: {
        title: 'Selecione a pasta de saves do GTA VI',
        initialDir: document.getElementById('cfgGameSaveDir').value
      }
    });
    if (res && res.path) {
      document.getElementById('cfgGameSaveDir').value = res.path;
    }
  });

  document.getElementById('btnPickLauncherDir').addEventListener('click', async () => {
    const res = await api('/api/pick-folder', {
      method: 'POST',
      body: {
        title: 'Selecione a pasta onde o Launcher está instalado',
        initialDir: document.getElementById('cfgLauncherDir').value
      }
    });
    if (res && res.path) {
      document.getElementById('cfgLauncherDir').value = res.path;
      const scan = await api('/api/scan-launcher', { method: 'POST', body: { dir: res.path } });
      if (scan && scan.executables) {
        populateLauncherDropdown(scan.executables, scan.executables[0]?.relPath || '');
        if (scan.executables.length > 0) {
          document.getElementById('cfgLauncherExe').value = scan.executables[0].relPath;
        }
      }
    }
  });

  document.getElementById('cfgLauncherExeSelect').addEventListener('change', (e) => {
    if (e.target.value) {
      document.getElementById('cfgLauncherExe').value = e.target.value;
    }
  });

  document.getElementById('btnPickLauncherFile').addEventListener('click', async () => {
    const res = await api('/api/pick-file', {
      method: 'POST',
      body: {
        title: 'Selecione o executável do Launcher (.exe)',
        initialDir: document.getElementById('cfgLauncherDir').value
      }
    });
    if (res && res.path) {
      document.getElementById('cfgLauncherExe').value = res.path;
      if (!document.getElementById('cfgLauncherDir').value.trim()) {
        const idx = Math.max(res.path.lastIndexOf('\\'), res.path.lastIndexOf('/'));
        if (idx > 0) document.getElementById('cfgLauncherDir').value = res.path.slice(0, idx);
      }
    }
  });

  document.getElementById('btnSaveSettings').addEventListener('click', async () => {
    const payload = {
      gameSaveDir: document.getElementById('cfgGameSaveDir').value.trim(),
      launcherDir: document.getElementById('cfgLauncherDir').value.trim(),
      launcherExe: document.getElementById('cfgLauncherExe').value.trim(),
      launcherArgs: document.getElementById('cfgLauncherArgs').value.trim(),
      disableTrueKeys: Boolean(document.getElementById('cfgDisableTrueKeys')?.checked),
      disableAchievements: Boolean(document.getElementById('cfgDisableAchievements')?.checked),
      switchMode: document.querySelector('input[name="switchMode"]:checked')?.value || 'junction',
      autoBackupBeforePlay: document.getElementById('cfgAutoBackup').checked,
      maxAutoBackups: Number(document.getElementById('cfgMaxBackups').value) || 25,
      disableAds: Boolean(document.getElementById('cfgDisableAds')?.checked)
    };
    const res = await api('/api/settings', {
      method: 'POST',
      body: payload,
      loadingMsg: 'Validando e salvando configurações...'
    });
    if (res) {
      showToast('Configurações salvas!', 'Todas as pastas e preferências foram validadas.');
    }
  });

  // Logs
  document.getElementById('logFilter').addEventListener('change', renderLogs);
  document.getElementById('btnRefreshLogs').addEventListener('click', loadLogs);
  document.getElementById('btnClearLogs').addEventListener('click', async () => {
    const res = await api('/api/logs/clear', { method: 'POST' });
    if (res) {
      cachedLogs = res.logs || [];
      renderLogs();
      showToast('Logs limpos');
    }
  });

  // Copiar erro técnico
  document.getElementById('emCopyBtn').addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(JSON.stringify(lastErrorPayload, null, 2));
      showToast('Detalhes copiados!', 'Cole onde precisar para diagnóstico.');
    } catch {
      showToast('Não foi possível copiar automaticamente', 'Selecione o texto em "Detalhes técnicos".', 'warn');
    }
  });
}

// ========================
// PARODY ADS (MAGALU, HAVAN & VICE CITY / LEONIDA)
// ========================
const PARODY_ADS = [
  {
    id: 'magalu-lu',
    tag: 'PATROCINADO • MAGALU',
    icon: '💙',
    brand: 'MAGALU',
    slogan: 'Tem no Magalu — agora em Leonida!',
    copy: 'TV 85" 4K, Air Fryer e SSD pro GTA VI com entrega expressa até em Ocean Beach.',
    cta: 'CHAMAR A LU',
    accent: '#0086ff',
    accent2: '#00e5ff',
    toastTitle: '💙 Lu do Magalu respondeu:',
    toastMsg: '"Oi! Seu pedido de SSD 4TB pros saves do GTA VI já está pronto pra retirada na loja de Vice Beach!"'
  },
  {
    id: 'havan-vice',
    tag: 'PATROCINADO • HAVAN',
    icon: '🗽',
    brand: 'HAVAN VICE BEACH',
    slogan: 'A Estátua da Liberdade chegou em Leonida!',
    copy: 'Tudo em 10x sem entrada no Cartão Havan e estacionamento VIP pra sua Oppressor.',
    cta: 'VER OFERTAS',
    accent: '#1a75ff',
    accent2: '#ffd60a',
    toastTitle: '🗽 Havan — Filial Leonida:',
    toastMsg: 'Atenção: a Estátua da Liberdade de 40 metros acabou de acionar 5 estrelas da polícia de Vice City!'
  },
  {
    id: 'magalu-saldao',
    tag: 'OFERTA • MAGALU',
    icon: '🛍️',
    brand: 'SALDÃO MAGALU',
    slogan: 'Frete grátis retirando em Vice City',
    copy: 'Cadeira gamer, controle pro e nobreak pra você nunca perder um save na queda de luz.',
    cta: 'CONFERIR',
    accent: '#0096ff',
    accent2: '#ff2e93',
    toastTitle: '🛍️ Cupom MAGALUVI ativado!',
    toastMsg: 'Você ganhou 99,9% de desconto fictício em nobreaks e backups automáticos de Leonida.'
  },
  {
    id: 'havan-feirao',
    tag: 'MEGA FEIRÃO • HAVAN',
    icon: '🏬',
    brand: 'MEGA LOJA HAVAN',
    slogan: 'Mais de 350 mil itens de departamento',
    copy: 'Jogo de panelas, ventilador turbo e ar-condicionado pra aguentar o calor de Vice Beach.',
    cta: 'APROVEITAR',
    accent: '#0066ff',
    accent2: '#ffbe0b',
    toastTitle: '🏬 Mega Loja Havan:',
    toastMsg: 'Cafézinho grátis no corredor 4! Só hoje: 12x sem juros no crediário de Vice City.'
  },
  {
    id: 'pisswasser',
    tag: 'AD • VICE NETWORK',
    icon: '🍺',
    brand: 'PIßWASSER',
    slogan: 'Cheap German Lager — For Export Only',
    copy: 'Beba até esquecer em qual perfil você salvou sua campanha principal.',
    cta: 'BRINDAR',
    accent: '#ffb703',
    accent2: '#ff7b54',
    toastTitle: '🍺 Pißwasser:',
    toastMsg: 'Lembrete amigo: não troque de perfil nem delete backups depois de 6 latas de Pißwasser.'
  },
  {
    id: 'sprunk',
    tag: 'AD • LEONIDA',
    icon: '🥤',
    brand: 'SPRUNK',
    slogan: 'The Essence of Life™',
    copy: 'Sabor radioativo de limão de Leonida. Zero culpa, 100% açúcar e energia pura.',
    cta: 'BEBER JÁ',
    accent: '#00f5a0',
    accent2: '#00e5ff',
    toastTitle: '🥤 Sprunk:',
    toastMsg: 'Glug glug! +100% de stamina para testar mais 14 builds diferentes do launcher hoje.'
  },
  {
    id: 'ammunation',
    tag: 'AD • LEONIDA',
    icon: '🔫',
    brand: 'AMMU-NATION',
    slogan: 'Protecting Your Rights Since 1963',
    copy: 'Promoção em Vice City: compre 2, leve 3 (não aceitamos trocas nem reembolso).',
    cta: 'VISITAR',
    accent: '#ff4d6d',
    accent2: '#ff9f1c',
    toastTitle: '🔫 Ammu-Nation:',
    toastMsg: 'Estoque esgotado temporariamente por causa de um pequeno incidente na praia de Vice.'
  },
  {
    id: 'mors-mutual',
    tag: 'AD • VICE NETWORK',
    icon: '🚗',
    brand: 'MORS MUTUAL',
    slogan: 'We Expect the Unexpected',
    copy: 'Afogou o esportivo no pântano de Leonida? A gente cobre (com taxa administrativa).',
    cta: 'ACIONAR',
    accent: '#00e5ff',
    accent2: '#9b5de5',
    toastTitle: '📞 Mors Mutual Insurance:',
    toastMsg: '"Nenhum veículo destruído encontrado no seu save atual... pelo menos por enquanto."'
  },
  {
    id: 'cluckin-bell',
    tag: 'AD • LEONIDA',
    icon: '🍗',
    brand: "CLUCKIN' BELL",
    slogan: 'Cluckin\' Huge Meal por apenas $10',
    copy: 'Crocante, duvidoso e aprovado em 2 de cada 10 inspeções sanitárias de Vice City.',
    cta: 'PEDIR',
    accent: '#ffbe0b',
    accent2: '#ff595e',
    toastTitle: "🍗 Cluckin' Bell:",
    toastMsg: 'Cock-a-doodle-doo! Seu combo gigante está esperando no drive-thru mais próximo.'
  },
  {
    id: 'malibu-club',
    tag: 'AD • VICE BEACH',
    icon: '🌴',
    brand: 'MALIBU CLUB',
    slogan: "Vice Beach's Hottest Nightlife",
    copy: 'Clássicos dos anos 80 a noite inteira. Dress code obrigatório: camisa floral neon.',
    cta: 'LISTA VIP',
    accent: '#ff2e93',
    accent2: '#ff9f1c',
    toastTitle: '🌴 Malibu Club:',
    toastMsg: 'Seu nome foi colocado na lista VIP! Traga seu melhor carro e zero estrelas de procurado.'
  }
];

const ADS_HIDDEN_KEY = 'gtavi_saveswitcher_ads_hidden';
let sidebarAdIndex = 0; // Começa no Magalu
let mainAdIndex = 1;    // Começa na Havan
let adHoverPaused = false;
let adRotationTimer = null;

function applyAdToSidebar(ad, animate = false) {
  const card = document.getElementById('sidebarAdCard');
  if (!card || !ad) return;
  const update = () => {
    card.style.setProperty('--ad-accent', ad.accent);
    card.style.setProperty('--ad-accent-2', ad.accent2);
    const tagEl = card.querySelector('.ad-tag');
    if (tagEl) tagEl.textContent = ad.tag;
    document.getElementById('sidebarAdIcon').textContent = ad.icon;
    document.getElementById('sidebarAdBrand').textContent = ad.brand;
    document.getElementById('sidebarAdSlogan').textContent = ad.slogan;
    document.getElementById('sidebarAdCopy').textContent = ad.copy;
    document.getElementById('sidebarAdCta').textContent = `${ad.cta} →`;
  };
  if (animate) {
    card.classList.add('ad-switching');
    setTimeout(() => {
      update();
      card.classList.remove('ad-switching');
    }, 150);
  } else {
    update();
  }
}

function applyAdToMain(ad, animate = false) {
  const banner = document.getElementById('mainAdBanner');
  if (!banner || !ad) return;
  const update = () => {
    banner.style.setProperty('--ad-accent', ad.accent);
    banner.style.setProperty('--ad-accent-2', ad.accent2);
    const tagEl = banner.querySelector('.ad-tag');
    if (tagEl) tagEl.textContent = ad.tag;
    document.getElementById('mainAdIcon').textContent = ad.icon;
    document.getElementById('mainAdBrand').textContent = ad.brand;
    document.getElementById('mainAdSlogan').textContent = `— ${ad.slogan}`;
    document.getElementById('mainAdCopy').textContent = ad.copy;
    document.getElementById('mainAdCtaBtn').textContent = ad.cta;
  };
  if (animate) {
    banner.classList.add('ad-switching');
    setTimeout(() => {
      update();
      banner.classList.remove('ad-switching');
    }, 150);
  } else {
    update();
  }
}

function nextDistinctAdIndex(currentIdx, otherIdx) {
  let next = (currentIdx + 1) % PARODY_ADS.length;
  if (next === otherIdx) {
    next = (next + 1) % PARODY_ADS.length;
  }
  return next;
}

function setAdsVisibility(hidden) {
  const sidebarCard = document.getElementById('sidebarAdCard');
  const footerWrap = document.getElementById('adFooterWrap');
  if (sidebarCard) sidebarCard.classList.toggle('hidden', hidden);
  if (footerWrap) footerWrap.classList.toggle('hidden', hidden);
  try {
    localStorage.setItem(ADS_HIDDEN_KEY, hidden ? '1' : '0');
  } catch {
    // ignore storage errors
  }
}

function initParodyAds() {
  applyAdToSidebar(PARODY_ADS[sidebarAdIndex], false);
  applyAdToMain(PARODY_ADS[mainAdIndex], false);

  let hidden = false;
  try {
    hidden = localStorage.getItem(ADS_HIDDEN_KEY) === '1';
  } catch {
    hidden = false;
  }
  setAdsVisibility(hidden);

  const sidebarCard = document.getElementById('sidebarAdCard');
  const mainBanner = document.getElementById('mainAdBanner');

  [sidebarCard, mainBanner].forEach((el) => {
    if (!el) return;
    el.addEventListener('mouseenter', () => { adHoverPaused = true; });
    el.addEventListener('mouseleave', () => { adHoverPaused = false; });
  });

  document.getElementById('btnNextSidebarAd')?.addEventListener('click', (e) => {
    e.stopPropagation();
    sidebarAdIndex = nextDistinctAdIndex(sidebarAdIndex, mainAdIndex);
    applyAdToSidebar(PARODY_ADS[sidebarAdIndex], true);
  });

  document.getElementById('btnNextMainAd')?.addEventListener('click', (e) => {
    e.stopPropagation();
    mainAdIndex = nextDistinctAdIndex(mainAdIndex, sidebarAdIndex);
    applyAdToMain(PARODY_ADS[mainAdIndex], true);
  });

  document.getElementById('sidebarAdBody')?.addEventListener('click', () => {
    const ad = PARODY_ADS[sidebarAdIndex];
    if (ad) showToast(ad.toastTitle, ad.toastMsg);
  });

  document.getElementById('mainAdCtaBtn')?.addEventListener('click', () => {
    const ad = PARODY_ADS[mainAdIndex];
    if (ad) showToast(ad.toastTitle, ad.toastMsg);
  });

  document.getElementById('btnHideAds')?.addEventListener('click', () => {
    showToast(
      '🔒 Plano Havan & Magalu Premium',
      'Não dá pra fechar tão fácil assim! 😉 Dica: procure nas opções internas lá embaixo das Configurações.',
      'warn'
    );
  });

  document.getElementById('cfgDisableAds')?.addEventListener('change', async (e) => {
    const disabled = Boolean(e.target.checked);
    setAdsVisibility(disabled);
    const res = await api('/api/settings', {
      method: 'POST',
      body: { disableAds: disabled }
    });
    if (res) {
      showToast(
        disabled ? '🕶️ AdBlock Leonida ativado!' : '📺 Anúncios de Leonida reativados!',
        disabled
          ? 'A Lu do Magalu e a Estátua da Havan foram colocadas no modo silencioso.'
          : 'Magalu, Havan e a Vice Network voltaram à programação normal.'
      );
    }
  });

  if (adRotationTimer) clearInterval(adRotationTimer);
  adRotationTimer = setInterval(() => {
    if (adHoverPaused) return;
    if (document.getElementById('sidebarAdCard')?.classList.contains('hidden')) return;
    sidebarAdIndex = nextDistinctAdIndex(sidebarAdIndex, mainAdIndex);
    applyAdToSidebar(PARODY_ADS[sidebarAdIndex], true);
    setTimeout(() => {
      if (adHoverPaused) return;
      mainAdIndex = nextDistinctAdIndex(mainAdIndex, sidebarAdIndex);
      applyAdToMain(PARODY_ADS[mainAdIndex], true);
    }, 6500);
  }, 13000);
}

// ========================
// HEARTBEAT & BOOT
// ========================
function startHeartbeat() {
  setInterval(() => {
    fetch('/api/heartbeat', { method: 'POST' }).catch(() => {});
  }, 3000);

  // Atualiza playtime ao vivo silenciosamente quando a aba está visível
  setInterval(async () => {
    if (document.hidden) return;
    if (!document.querySelector('.modal-backdrop:not(.hidden)')) {
      try {
        const res = await fetch('/api/state');
        if (!res.ok) return;
        const data = await res.json();
        if (data && data.ok && data.state) {
          const prevPlaying = Boolean(appState?.activePlaytime?.isPlaying);
          const nextPlaying = Boolean(data.state.activePlaytime?.isPlaying);
          const prevPt = (appState?.profiles || []).map((p) => `${p.id}:${p.playtimeSeconds}`).join(',');
          const nextPt = (data.state.profiles || []).map((p) => `${p.id}:${p.playtimeSeconds}`).join(',');
          if (prevPlaying !== nextPlaying || prevPt !== nextPt) {
            appState = data.state;
            renderHero();
            renderProfilesGrid();
            if (document.getElementById('tab-achievements')?.classList.contains('active')) {
              const achPtEl = document.getElementById('achStatPlaytime');
              const viewing = (appState.profiles || []).find((p) => p.id === achViewingProfileId);
              if (achPtEl && viewing) achPtEl.textContent = `⏱️ ${formatPlaytime(viewing.playtimeSeconds)}`;
            }
          }
        }
      } catch { /* ignore */ }
    }
  }, 15000);

  window.addEventListener('beforeunload', () => {
    if (navigator.sendBeacon) {
      navigator.sendBeacon('/api/window-closed', '');
    }
  });
}

async function boot() {
  wireEvents();
  initParodyAds();
  startHeartbeat();
  const data = await api('/api/state', { loadingMsg: 'Carregando perfis do AppData...' });
  if (data && data.state) {
    appState = data.state;
    renderAll();
  }
}

boot();
