'use strict';
// YAGL — Yet Another GTA VI Launcher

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

// ===========================================================================
// Estado
// ===========================================================================
const COLORS = ['#ff3d7f', '#00d9ff', '#ff9f1c', '#9b5de5', '#3ddc97', '#ff595e', '#7cfc00', '#ffd23f'];
const $ = (id) => document.getElementById(id);

let S = null;                 // estado vindo do app (/api/state)
let selectedProfileId = null;
let modsProfileId = null;
let achProfileId = null;
let currentTab = 'play';
let stateStamp = 0;           // quando o estado chegou (pro relógio do "em jogo")
let lastErr = null;
let confirmCb = null;
let restoreBackup = null;
let scanData = null;
let buildsScanCache = null;
let achData = null;
let achFilter = 'all';
let achSort = 'game';
let achSearch = '';
let achLang = localStorage.getItem('yagl_ach_lang') === 'en' ? 'en' : 'pt';
let logsCache = [];

// ===========================================================================
// Utilidades
// ===========================================================================
function esc(s) {
  return String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}
function fold(s) {
  return String(s || '').toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
}
function playtime(sec) {
  const s = Math.max(0, Math.floor(Number(sec) || 0));
  if (s < 60) return s === 0 ? '0m' : '< 1m';
  const m = Math.floor(s / 60), h = Math.floor(m / 60);
  return h ? `${h}h ${String(m % 60).padStart(2, '0')}m` : `${m}m`;
}
function clock(sec) {
  const s = Math.max(0, Math.floor(sec));
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60), r = s % 60;
  return `${h}:${String(m).padStart(2, '0')}:${String(r).padStart(2, '0')}`;
}
function hhmm(d) {
  return d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
}
function dayKey(d) {
  return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
}
function relDate(iso) {
  if (!iso) return '—';
  const d = new Date(iso);
  if (isNaN(d)) return '—';
  const now = new Date();
  const y = new Date(now); y.setDate(now.getDate() - 1);
  if (dayKey(d) === dayKey(now)) return `hoje, ${hhmm(d)}`;
  if (dayKey(d) === dayKey(y)) return `ontem, ${hhmm(d)}`;
  const opts = { day: '2-digit', month: '2-digit' };
  if (d.getFullYear() !== now.getFullYear()) opts.year = 'numeric';
  return `${d.toLocaleDateString('pt-BR', opts)}, ${hhmm(d)}`;
}
function dayLabel(d) {
  const now = new Date();
  const y = new Date(now); y.setDate(now.getDate() - 1);
  if (dayKey(d) === dayKey(now)) return 'Hoje';
  if (dayKey(d) === dayKey(y)) return 'Ontem';
  return d.toLocaleDateString('pt-BR', { weekday: 'long', day: '2-digit', month: 'long' });
}
function bytes(n) {
  if (!n) return '0 B';
  const u = ['B', 'KB', 'MB', 'GB'];
  let i = 0, v = n;
  while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
  return `${v.toFixed(i ? (v < 10 ? 1 : 0) : 0).replace('.', ',')} ${u[i]}`;
}
function initials(name) {
  const w = String(name || '?').replace(/[^\p{L}\p{N} ]/gu, ' ').trim().split(/\s+/).filter(Boolean);
  if (!w.length) return '?';
  if (w.length === 1) return w[0].slice(0, 2).toUpperCase();
  return (w[0][0] + w[1][0]).toUpperCase();
}
function hueColor(text) {
  let h = 0;
  for (const c of String(text)) h = (h * 31 + c.charCodeAt(0)) % 360;
  return `hsl(${h} 85% 62%)`;
}
function ringOffset(frac) {
  return String(113.1 * (1 - Math.max(0, Math.min(1, frac))));
}
const icon = (name) => `<svg><use href="#i-${name}"/></svg>`;
const profiles = () => S?.profiles || [];
const builds = () => S?.launchers || [];
const mods = () => S?.mods || [];
const profileById = (id) => profiles().find((p) => p.id === id);
const selectedProfile = () => profileById(selectedProfileId);
const gameOpen = () => (S?.gameRunning || []).length > 0 || Boolean(S?.activePlaytime?.isPlaying);

// ===========================================================================
// Janela parada
// Uma animação sem fim faz o WebView2 redesenhar a janela na taxa do monitor:
// a 165 Hz isso dá um núcleo inteiro, mesmo atrás do jogo. Sem ninguém usando a
// janela, ou com o jogo aberto, a classe .calm para as animações (styles.css).
// ===========================================================================
let windowActive = document.hasFocus();
let activeChanges = 0;
let calm = false;
function updateCalm() {
  calm = document.hidden || !windowActive || gameOpen();
  document.documentElement.classList.toggle('calm', calm);
}
function setWindowActive(on) {
  if (on === windowActive) return;
  windowActive = on;
  activeChanges++;
  updateCalm();
  window.dispatchEvent(new Event('windowactive'));
}
// A página pode achar que tem foco sem a janela estar na frente (aberta em segundo plano, por exemplo). Quem sabe é o app.
async function checkWindow() {
  const asked = activeChanges;
  try {
    const r = await (await fetch('/api/heartbeat', { method: 'POST' })).json();
    // Mudou enquanto a resposta vinha: ela já é velha.
    if (typeof r.active === 'boolean' && asked === activeChanges) setWindowActive(r.active);
  } catch { /* o app pode estar ocupado */ }
}
window.addEventListener('blur', () => setWindowActive(false));
for (const t of ['focus', 'pointerdown', 'keydown']) window.addEventListener(t, () => setWindowActive(true));
document.addEventListener('visibilitychange', updateCalm);

// ===========================================================================
// Conversa com o app
// ===========================================================================
async function api(url, { method = 'GET', body = null, busy = null, quiet = false, onError = showError } = {}) {
  if (busy) showBusy(busy);
  try {
    const res = await fetch(url, {
      method,
      headers: body ? { 'Content-Type': 'application/json' } : undefined,
      body: body ? JSON.stringify(body) : undefined
    });
    const data = await res.json().catch(() => ({ ok: false, error: { code: 'ERR_INVALID_RESPONSE', title: 'Resposta estranha do app', message: `HTTP ${res.status}` } }));
    if (!res.ok || !data.ok) {
      if (!quiet) onError(data.error || { code: 'ERR', title: 'Não deu certo', message: 'A ação não foi concluída.' });
      return null;
    }
    if (data.state) setState(data.state);
    return data;
  } catch (e) {
    if (!quiet) onError({ code: 'ERR_CONNECTION_LOST', title: 'Perdi a conexão com o app', message: 'Feche esta janela e abra o YAGL de novo.', details: { message: e.message } });
    return null;
  } finally {
    if (busy) hideBusy();
  }
}

function setState(st) {
  S = st;
  stateStamp = performance.now();
  updateCalm();
  renderAll();
}

function showBusy(text) { $('busyText').textContent = text; $('busy').classList.remove('hidden'); }
function hideBusy() { $('busy').classList.add('hidden'); }
function openModal(id) { $(id).classList.remove('hidden'); }
function closeModal(id) { $(id).classList.add('hidden'); }

function toast(title, msg = '', kind = 'ok') {
  const el = document.createElement('div');
  el.className = `toast ${kind === 'warn' ? 'warn' : ''}`;
  el.innerHTML = `<b>${esc(title)}</b>${msg ? `<p>${esc(msg)}</p>` : ''}`;
  $('toasts').appendChild(el);
  setTimeout(() => { el.style.opacity = '0'; el.style.transform = 'translateX(16px)'; setTimeout(() => el.remove(), 320); }, 4800);
}

function showError(err) {
  lastErr = err;
  $('emTitle').textContent = err.title || 'Algo deu errado';
  $('emMessage').textContent = err.message || '';
  $('emCode').textContent = err.code || '';
  const rb = $('emRollback');
  if (err.rollbackStatus === 'RESTORED') { rb.textContent = 'Voltei tudo como estava: seus arquivos estão intactos.'; rb.classList.remove('hidden'); }
  else if (err.rollbackStatus?.startsWith('FAILED_ROLLBACK_AT:')) { rb.textContent = `Seus arquivos originais ficaram em ${err.rollbackStatus.slice(19)}`; rb.classList.remove('hidden'); }
  else rb.classList.add('hidden');
  $('emTip').textContent = err.suggestion || '';
  $('emTip').classList.toggle('hidden', !err.suggestion);
  $('emDetails').textContent = JSON.stringify(err, null, 2);
  openModal('errorModal');
}

// ===========================================================================
// Desenho geral
// ===========================================================================
function renderAll() {
  if (!S) return;
  if (!profileById(selectedProfileId)) selectedProfileId = S.config.selectedProfileId || profiles()[0]?.id || null;
  if (!profileById(selectedProfileId) && profiles()[0]) selectedProfileId = profiles()[0].id;
  if (!profileById(modsProfileId)) modsProfileId = selectedProfileId;
  if (!profileById(achProfileId)) achProfileId = selectedProfileId;

  const p = selectedProfile();
  document.documentElement.style.setProperty('--accent', p?.color || COLORS[0]);
  document.title = 'YAGL';
  $('appVersion').textContent = `Yet Another GTA VI Launcher · v${S.appVersion}`;
  $('tabModsCount').textContent = mods().length || '';
  $('tabBuildsCount').textContent = builds().length || '';
  $('tabBackupsCount').textContent = (S.backups || []).length || '';

  renderStage();
  renderLaunch();
  renderShelf();
  renderMods();
  renderBuilds();
  renderBackups();
  renderSettings();
  renderAchChips();
  renderPhotos();
  renderLive();
  renderNotices();
  if (currentTab === 'achievements' && !achData) loadAch();
  moveInk();
}

function moveInk() {
  const t = document.querySelector(`.tab[data-tab="${currentTab}"]`);
  const ink = $('tabInk');
  if (!t || !ink) return;
  const nav = $('tabs').getBoundingClientRect();
  const r = t.getBoundingClientRect();
  ink.style.left = `${r.left - nav.left + 12}px`;
  ink.style.width = `${Math.max(10, r.width - 24)}px`;
}

function switchTab(name) {
  if (!document.getElementById(`view-${name}`)) return;
  currentTab = name;
  document.querySelectorAll('.tab').forEach((t) => t.classList.toggle('active', t.dataset.tab === name));
  document.querySelectorAll('.view').forEach((v) => v.classList.toggle('active', v.id === `view-${name}`));
  moveInk();
  if (name === 'achievements') loadAch();
  if (name === 'settings') loadLogs();
  watchCloud(name === 'settings');
  renderNotices();
}

// ===========================================================================
// JOGAR
// ===========================================================================
function renderStage() {
  const p = selectedProfile();
  $('stageEmpty').classList.toggle('hidden', Boolean(p));
  $('stageInfo').classList.toggle('hidden', !p);
  $('launchPanel').classList.toggle('hidden', !p);
  if (!p) return;

  const name = $('stageName');
  if (name.textContent !== p.name) {
    name.textContent = p.name;
    name.style.animation = 'none'; void name.offsetWidth; name.style.animation = '';
  }
  $('stageDesc').textContent = p.description || '';
  const flag = $('stageFlag');
  if (p.isPlayingNow) { flag.textContent = 'Jogando agora'; flag.classList.remove('hidden'); }
  else if (p.isLinked || p.isActive) { flag.textContent = 'É o save que está no jogo'; flag.classList.remove('hidden'); }
  else flag.classList.add('hidden');
  $('stageEyebrow').textContent = 'Perfil';

  const u = Number(p.achievementsUnlocked) || 0, t = Number(p.achievementsTotal) || 54;
  $('statAchValue').textContent = `${u}/${t}`;
  $('statAchRing').style.strokeDashoffset = ringOffset(u / t);
  $('statTime').textContent = playtime(p.playtimeSeconds);
  $('statTimeLabel').textContent = 'jogadas';
  $('statLast').textContent = p.lastUsedAt ? relDate(p.lastUsedAt) : 'nunca';
  $('statSave').textContent = p.formattedSize || '—';
  $('statSaveLabel').textContent = `${p.fileCount || 0} arquivos · ${p.latestMtimeIso ? relDate(p.latestMtimeIso) : 'vazio'}`;

  // um aviso só, o mais importante
  const gs = S.gameSaveStatus || {}, ls = S.launcherStatus || {};
  let alert = null;
  if (!builds().length) alert = { t: 'Nenhuma build cadastrada', x: 'Cadastre a pasta do jogo pra poder jogar.', b: 'Cadastrar build', go: () => openBuildModal() };
  else if (!ls.exeExists) alert = { t: 'O que abre esta build sumiu', x: ls.resolvedExe || 'Confira a build.', b: 'Ver builds', go: () => switchTab('builds') };
  else if (!gs.configured) alert = { t: 'Falta a pasta de saves desta build', x: 'Sem ela o YAGL não sabe onde pôr o save.', b: 'Editar build', go: () => openBuildModal(S.selectedLauncherId) };
  else if (gs.unsyncedChanges) alert = { t: 'Tem progresso novo na pasta do jogo', x: `De "${gs.unsyncedChanges.lastProfileName}", ${relDate(gs.unsyncedChanges.afterLatestMtimeIso)}. Guarde antes de trocar.`, b: 'Verificar', go: syncSession };
  else if (gs.junctionBroken) alert = { t: 'O link do save está quebrado', x: 'Dê Jogar ou Só aplicar pra refazer.', b: null };
  else if (gs.warning) alert = { t: 'Aviso sobre a pasta de saves', x: gs.warning, b: null };
  const box = $('stageAlert');
  box.classList.toggle('hidden', !alert);
  if (alert) {
    $('stageAlertTitle').textContent = alert.t;
    $('stageAlertText').textContent = alert.x;
    const btn = $('stageAlertBtn');
    btn.classList.toggle('hidden', !alert.b);
    btn.textContent = alert.b || '';
    btn.onclick = alert.go || null;
  }
}

const DLSS_MODES = { native: 'DLAA', 'ultra quality': 'Ultra qualidade', quality: 'Qualidade', balanced: 'Equilibrado', performance: 'Desempenho', 'ultra performance': 'Ultra desempenho' };
function deckLabel() {
  const c = S.config || {};
  const mode = c.steamDeckUpscalerMode ?? 'balanced';
  // A resolução que esta build aceita de verdade; sem ela, o YAGL não sabe mudar esta build.
  const res = builds().find((b) => b.id === S.selectedLauncherId)?.deckResolution;
  return res ? res + (mode ? ` · DLSS ${DLSS_MODES[mode] || mode}` : '') : '';
}

const buildMenuOpen = () => !$('buildPickMenu').classList.contains('hidden');
function openBuildMenu(on) {
  const show = Boolean(on) && builds().length > 0;
  $('buildPickMenu').classList.toggle('hidden', !show);
  $('buildPick').classList.toggle('open', show);
  $('buildPickBtn').setAttribute('aria-expanded', String(show));
}

function renderLaunch() {
  const p = selectedProfile();
  if (!p) return;
  const sel = S.selectedLauncherId;
  const cur = builds().find((b) => b.id === sel);
  const buildHint = (b) => (b.exeExists ? b.description || b.launcherDir : 'Não achei o programa desta build');
  $('buildPickName').textContent = cur?.name || (builds().length ? 'Escolha a build' : 'Nenhuma build ainda');
  $('buildPickHint').textContent = cur ? buildHint(cur) : 'Cadastre na aba Builds';
  $('buildPickBtn').style.setProperty('--c', cur?.color || COLORS[1]);
  $('buildPickBtn').classList.toggle('warn', Boolean(cur && !cur.exeExists));
  $('buildPickMenu').innerHTML = builds().map((b) => `
    <button class="pick-item ${b.id === sel ? 'active' : ''} ${b.exeExists ? '' : 'warn'}" role="option" aria-selected="${b.id === sel}" data-build-pick="${esc(b.id)}" data-k="bp-${esc(b.id)}" style="--c:${esc(b.color || COLORS[1])}">
      <i></i><div><b>${esc(b.name)}</b><small>${esc(buildHint(b))}</small></div>${b.id === sel ? '<em>Em uso</em>' : ''}
    </button>`).join('');

  const deck = Boolean(S.config.steamDeck);
  $('tglDeck').checked = deck;
  $('deckHint').textContent = !deck ? 'Resolução normal' : deckLabel() ? `Abre em ${deckLabel()}` : 'Não muda a resolução desta build';

  const ach = S.achievementsStatus || {};
  const achOff = typeof p.disableAchievements === 'boolean' ? p.disableAchievements : Boolean(S.config.disableAchievements);
  $('rowAch').classList.toggle('hidden', !(ach.installed || ach.configExists || achOff));
  $('tglAch').checked = !achOff;
  const key = ach.provider === 'meritline' ? 'PS / Guide' : (ach.shortcut || 'F12');
  $('achHint').textContent = achOff ? 'Desligadas neste perfil' : `${key} no jogo`;

  const tk = S.trueKeysStatus || {};
  const tkOff = typeof p.disableTrueKeys === 'boolean' ? p.disableTrueKeys : Boolean(S.config.disableTrueKeys);
  $('rowTk').classList.toggle('hidden', !(tk.installed || tk.iniExists || tkOff));
  $('tglTk').checked = !tkOff;
  $('tkHint').textContent = tkOff ? 'Desligado: modo controle' : 'Teclado e mouse';

  const lib = mods();
  const on = lib.filter((m) => p.mods?.[m.id] ?? m.defaultOn);
  $('modsHint').textContent = lib.length ? `${on.length} de ${lib.length} ligados` : 'Biblioteca vazia';
  $('modsDots').innerHTML = lib.slice(0, 12).map((m) => `<i class="${(p.mods?.[m.id] ?? m.defaultOn) ? 'on' : ''}"></i>`).join('');

  const open = gameOpen();
  const play = $('btnPlay');
  play.classList.toggle('running', open);
  $('playLabel').textContent = open ? 'EM JOGO' : 'JOGAR';
  $('btnCloseGame').classList.toggle('hidden', !(S.gameRunning || []).length);
  $('btnApplyOnly').classList.toggle('hidden', open);
}

function renderShelf() {
  const list = profiles();
  $('shelfCount').textContent = list.length ? list.length : '';
  $('profileShelf').innerHTML = list.map((p) => {
    const u = Number(p.achievementsUnlocked) || 0, t = Number(p.achievementsTotal) || 54;
    const tag = p.isPlayingNow ? 'jogando' : (p.isLinked || p.isActive) ? 'no jogo' : '';
    return `
      <div class="ptile ${p.id === selectedProfileId ? 'selected' : ''}" data-profile-id="${esc(p.id)}" data-k="pt-${esc(p.id)}" tabindex="0" role="button" style="--c:${esc(p.color || COLORS[0])}">
        <div class="ptile-top">
          <div class="avatar">
            <svg class="ring" viewBox="0 0 44 44"><circle class="ring-bg" cx="22" cy="22" r="18"/><circle class="ring-fg" cx="22" cy="22" r="18" style="stroke-dashoffset:${ringOffset(u / t)}"/></svg>
            <span>${esc(initials(p.name))}</span>
          </div>
        </div>
        ${tag ? `<span class="ptile-tag">${tag}</span>` : ''}
        <button class="ptile-more" data-profile-menu="${esc(p.id)}" data-k="pm-${esc(p.id)}" tabindex="-1" title="Opções">${icon('more')}</button>
        <div class="ptile-name">${esc(p.name)}</div>
        <div class="ptile-meta">${playtime(p.playtimeSeconds)} · ${u}/${t} · ${p.lastUsedAt ? relDate(p.lastUsedAt) : 'nunca jogado'}</div>
      </div>`;
  }).join('') + `<button class="ptile add" id="tileNewProfile">${icon('plus')}Novo perfil</button>`;
}

async function selectProfile(id) {
  if (!profileById(id) || id === selectedProfileId) return;
  selectedProfileId = id;
  modsProfileId = id;
  renderAll();
  api('/api/settings', { method: 'POST', body: { selectedProfileId: id }, quiet: true });
}

function renderLive() {
  const pill = $('livePill');
  const pt = S?.activePlaytime;
  if (pt?.isPlaying) {
    const secs = (Number(pt.currentSessionSeconds) || 0) + (performance.now() - stateStamp) / 1000;
    $('liveText').textContent = `${pt.profileName || 'Em jogo'} · ${clock(secs)}`;
    pill.classList.remove('hidden');
  } else if ((S?.gameRunning || []).length) {
    $('liveText').textContent = 'Jogo aberto';
    pill.classList.remove('hidden');
  } else pill.classList.add('hidden');
}

// Fotos de fundo: o que estiver em <dados>\imagens e as capturas do jogo.
let photoTimer = null, photoIdx = 0, photoList = '';
function renderPhotos() {
  const list = S.photos || [];
  const key = list.join('|');
  $('app').classList.toggle('has-photo', list.length > 0);
  if (!list.length) peek(false);
  if (key === photoList) return;
  photoList = key;
  const order = [...list].sort(() => Math.random() - 0.5);
  $('stagePhotos').innerHTML = order.map((n) => `<div class="photo"><img alt="" src="/img/${encodeURIComponent(n)}" loading="lazy" /></div>`).join('');
  $('stagePhotos').querySelectorAll('img').forEach((im) => im.addEventListener('load', () => fillAround(im)));
  requestAnimationFrame(() => showPhoto(0));
}

/** A foto aparece inteira. Se a janela tem outra forma, a mesma foto borrada preenche a sobra. */
function fillAround(im) {
  const off = Math.abs((im.naturalWidth / im.naturalHeight) / (innerWidth / innerHeight) - 1) > 0.005;
  const fill = im.parentElement.querySelector('.fill');
  if (off && !fill) im.insertAdjacentHTML('beforebegin', `<img class="fill" alt="" src="${im.src}" />`);
  else if (!off && fill) fill.remove();
}

function showPhoto(i) {
  const all = [...$('stagePhotos').children];
  clearInterval(photoTimer);
  if (!all.length) return;
  photoIdx = (i + all.length) % all.length;
  all.forEach((el, n) => el.classList.toggle('on', n === photoIdx));
  $('peekCount').textContent = `${photoIdx + 1} de ${all.length}`;
  if (all.length > 1) photoTimer = setInterval(() => { if (!calm) showPhoto(photoIdx + 1); }, 12000);
}

/** Esconde a tela e deixa só a foto. */
const peeking = () => document.body.classList.contains('peek');
function peek(on) {
  document.body.classList.toggle('peek', on && currentTab === 'play' && (S.photos || []).length > 0);
}

// Jogar / Só aplicar, com a tela de "preparando".
async function runProfile(mode, id, extra = {}) {
  const p = profileById(id);
  if (!p) return;
  if (mode === 'play' && gameOpen()) { toast('O jogo já está aberto', 'Feche o jogo antes de abrir de novo.', 'warn'); return; }
  const payload = { ...extra };
  if (S.selectedLauncherId && !payload.launcherId) payload.launcherId = S.selectedLauncherId;
  const ln = $('launching');
  const build = builds().find((b) => b.id === S.selectedLauncherId);
  ln.classList.remove('done');
  $('lnEyebrow').textContent = mode === 'play' ? `Preparando · ${build?.name || ''}` : 'Aplicando';
  $('lnTitle').textContent = p.name;
  $('lnSteps').innerHTML = '';
  $('lnFoot').textContent = 'Backup, save, mods e build…';
  ln.classList.remove('hidden');
  const t0 = performance.now();
  const res = await api(`/api/profiles/${encodeURIComponent(id)}/${mode === 'play' ? 'play' : 'switch'}`, { method: 'POST', body: payload });
  const wait = Math.max(0, 700 - (performance.now() - t0));
  await new Promise((r) => setTimeout(r, wait));
  if (!res) { ln.classList.add('hidden'); return; }
  if (res.requiresConfirmation) {
    ln.classList.add('hidden');
    openPreflight(res.confirmation, (choice, newName) => runProfile(mode, id, { resolution: choice, newProfileName: newName }));
    return;
  }
  ln.classList.add('done');
  $('lnEyebrow').textContent = mode === 'play' ? 'Bom jogo' : 'Pronto';
  const steps = res.steps || [];
  steps.forEach((s, i) => setTimeout(() => {
    $('lnSteps').insertAdjacentHTML('beforeend', `<li>${icon('check')}<span>${esc(s)}</span></li>`);
  }, i * 140));
  $('lnFoot').textContent = mode === 'play' ? 'O jogo está abrindo. Pode fechar esta tela.' : 'Save e mods no lugar.';
  const close = () => { ln.classList.add('hidden'); ln.onclick = null; };
  ln.onclick = close;
  setTimeout(close, 2600 + steps.length * 140);
}

function openPreflight(conf, cb) {
  const details = [];
  if (conf.lastProfileName) details.push(['Último perfil', conf.lastProfileName]);
  if (conf.targetProfileName) details.push(['Perfil escolhido', conf.targetProfileName]);
  if (conf.fileCount !== undefined) details.push(['Pasta do jogo', `${conf.fileCount} arquivo(s), ${conf.formattedSize || ''}`]);
  if (conf.latestMtimeIso) details.push(['Mais recente', relDate(conf.latestMtimeIso)]);
  if (conf.diff) details.push(['Mudanças', `+${conf.diff.addedCount} novos, ~${conf.diff.modifiedCount} mudados, -${conf.diff.removedCount} sumidos`]);
  openConfirm({
    title: conf.title || 'Confirme antes',
    text: conf.description || '',
    details,
    options: conf.options || [],
    nameFor: 'import_as_new_profile'
  }, cb);
}

async function closeGame() {
  openConfirm({
    title: 'Fechar o jogo?',
    text: 'É como clicar no X da janela. O que não foi salvo dentro do jogo se perde.',
    okLabel: 'Fechar jogo',
    danger: true
  }, async () => {
    const res = await api('/api/game/close', { method: 'POST', body: {} });
    if (!res) return;
    toast(res.closed?.length ? 'Pedi pro jogo fechar' : 'O jogo já estava fechado', (res.closed || []).join(', '));
    setTimeout(refresh, 2500);
    setTimeout(refresh, 7000);
  });
}

function profileMenu(id) {
  const p = profileById(id);
  if (!p) return;
  openMenu(p.name, [
    { icon: 'play', label: 'Jogar com este perfil', go: async () => { await selectProfile(id); runProfile('play', id); } },
    { icon: 'edit', label: 'Editar', hint: 'Nome, cor, descrição, horas', go: () => openProfileModal(id) },
    { icon: 'mods', label: 'Mods deste perfil', go: () => { modsProfileId = id; switchTab('mods'); renderMods(); } },
    { icon: 'trophy', label: 'Conquistas', go: () => { achProfileId = id; achData = null; switchTab('achievements'); } },
    { icon: 'shield', label: 'Fazer backup agora', go: () => backupProfile(id) },
    { icon: 'copy', label: 'Clonar', go: async () => {
      const r = await api(`/api/profiles/${encodeURIComponent(id)}/duplicate`, { method: 'POST', body: {}, busy: `Clonando "${p.name}"…` });
      if (r) toast('Perfil clonado', `"${r.profile.name}" com ${r.copiedFiles} arquivo(s).`);
    } },
    { icon: 'out', label: 'Exportar .zip', hint: 'Save + conquistas num arquivo', go: () => exportProfile(id) },
    { icon: 'edit', label: 'Renomear pasta no disco', hint: `Pasta atual: ${p.id}`, go: () => openRenameFolderModal('profile', id) },
    { icon: 'folder', label: 'Abrir a pasta do save', go: () => api('/api/open-explorer', { method: 'POST', body: { path: p.saveDir } }) },
    { icon: 'trash', label: 'Excluir', danger: true, go: () => deleteProfile(id) }
  ]);
}

async function backupProfile(id) {
  const r = await api('/api/backups', { method: 'POST', body: { target: 'profile', profileId: id }, busy: 'Fazendo backup…' });
  if (r) toast('Backup feito', `${r.backup.fileCount} arquivo(s) guardados.`);
}

async function exportProfile(id) {
  const r = await api(`/api/profiles/${encodeURIComponent(id)}/export`, { method: 'POST', body: {}, busy: 'Compactando…' });
  if (r && !r.cancelled) toast(`"${r.profileName}" exportado`, `${r.formattedZipSize} em ${r.zipPath}`);
}

async function importZip() {
  const r = await api('/api/profiles/import-zip', { method: 'POST', body: {}, busy: 'Importando…' });
  if (r && !r.cancelled && r.profile) { selectProfile(r.profile.id); toast(`"${r.profile.name}" importado`, `${r.copiedFiles} arquivo(s), ${r.formattedSize}.`); }
}

function deleteProfile(id) {
  const p = profileById(id);
  openConfirm({
    title: `Excluir "${p.name}"?`,
    text: 'Antes de apagar eu faço um backup completo dele. Dá pra trazer de volta na aba Backups.',
    okLabel: 'Excluir', danger: true
  }, async () => {
    const r = await api(`/api/profiles/${encodeURIComponent(id)}`, { method: 'DELETE', busy: 'Fazendo backup e excluindo…' });
    if (r) toast('Perfil excluído', 'O backup dele está na aba Backups.');
  });
}

async function syncSession() {
  const res = await api('/api/sync-session', { method: 'POST', body: { confirm: false }, busy: 'Conferindo a pasta do jogo…' });
  if (!res) return;
  if (res.upToDate) { toast('Tudo em dia', res.message); return; }
  if (!res.needsConfirmation) return;
  openConfirm({
    title: res.mode === 'junction' ? 'Guardar uma cópia da sessão?' : 'Levar o progresso pro perfil?',
    text: res.message + (res.warningOlder ? ' Cuidado: os arquivos do jogo parecem mais velhos que os do perfil.' : ''),
    okLabel: res.mode === 'junction' ? 'Fazer backup' : 'Copiar pro perfil'
  }, async () => {
    const done = await api('/api/sync-session', { method: 'POST', body: { confirm: true, targetProfileId: res.profileId }, busy: 'Guardando…' });
    if (done) toast('Sessão conferida', done.message);
  });
}

// ===========================================================================
// Janelas genéricas
// ===========================================================================
function openMenu(title, items) {
  $('menuTitle').textContent = title;
  $('menuList').innerHTML = items.map((it, i) => `
    <button class="menu-item ${it.danger ? 'danger' : ''}" data-menu="${i}" data-k="menu-${i}">
      ${icon(it.icon)}<div>${esc(it.label)}${it.hint ? `<small>${esc(it.hint)}</small>` : ''}</div>
    </button>`).join('');
  $('menuList').onclick = (e) => {
    const b = e.target.closest('[data-menu]');
    if (!b) return;
    closeModal('menuSheet');
    items[Number(b.dataset.menu)].go();
  };
  openModal('menuSheet');
}

function openConfirm({ title, text = '', details = [], options = [], nameFor = null, okLabel = 'Confirmar', danger = false }, cb) {
  confirmCb = cb;
  $('cmTitle').textContent = title;
  $('cmText').textContent = text;
  $('cmText').classList.toggle('hidden', !text);
  $('cmDetails').innerHTML = details.map(([k, v]) => `<span>${esc(k)}</span><em>${esc(v)}</em>`).join('');
  $('cmDetails').classList.toggle('hidden', !details.length);
  $('cmOptions').innerHTML = options.map((o, i) => `
    <label class="choice-item"><input type="radio" name="cmOpt" value="${esc(o.id)}" ${(o.recommended || i === 0) ? 'checked' : ''} /><div><b>${esc(o.label)}</b>${o.description ? `<span>${esc(o.description)}</span>` : ''}</div></label>`).join('');
  $('cmOptions').classList.toggle('hidden', options.length < 2);
  $('cmName').value = `Save guardado ${new Date().toLocaleDateString('pt-BR').replace(/\//g, '-')}`;
  const syncName = () => {
    const v = document.querySelector('input[name="cmOpt"]:checked')?.value;
    $('cmNameField').classList.toggle('hidden', !(nameFor && v === nameFor));
  };
  $('cmOptions').onchange = syncName;
  syncName();
  $('cmOk').textContent = okLabel;
  $('cmOk').classList.toggle('danger-fill', danger);
  openModal('confirmModal');
}

// ===========================================================================
// MODS
// ===========================================================================
const SLOT_LABEL = { mods: 'pasta mods', plugins: 'plugins (.asi)', vise: 'pasta do VISE (plugins e scripts)' };
const modOn = (p, m) => Boolean(p.mods?.[m.id] ?? m.defaultOn);
const buildName = (id) => builds().find((b) => b.id === id)?.name || id;
const updateOf = (key) => (modUpdates || []).find((u) => u.key === key);
const names = (list) => (list.length < 2 ? list.join('') : `${list.slice(0, -1).join(', ')} e ${list[list.length - 1]}`);

// A versão de um mod e o que dá pra fazer com ela. Uma vez por mod, na biblioteca ou fora dela.
function versionCell(u, key) {
  const pill = (kind, text, title = '') => `<span class="pill ${kind}" title="${esc(title)}"><i></i>${esc(text)}</span>`;
  if (!u) return modUpdatesBusy ? pill('', 'Conferindo…') : '<span></span>';
  if (u.status === 'update') {
    return `<span class="ver" title="Saiu ${esc(relDate(u.publishedAt))}">${esc(u.installed || '?')} → <b>${esc(u.latest)}</b></span>
      <button class="btn small" data-mod-update="${esc(key)}" data-k="mu-${esc(key)}">Atualizar</button>`;
  }
  if (u.status === 'current') return pill('on', `${u.installed} · em dia`);
  if (u.status === 'unknown') return pill('', `Modificado · a última é ${u.latest}`, 'A versão instalada não é nenhuma das publicadas, então eu só aviso: atualizar apagaria a mudança.');
  if (u.status === 'error') return pill('', 'Não deu pra conferir', u.error);
  return '<span></span>';
}

function repoLink(repo, key, id) {
  if (repo) return `<button class="link repo" data-mod-page="${esc(repo)}" data-k="mp-${esc(key)}" title="Abrir a página">${esc(repo.replace('https://', ''))}</button>`;
  return id ? `<button class="link repo add" data-mod-repo="${esc(id)}" data-k="mr-${esc(key)}">Apontar repositório</button>` : '<span>Sem repositório</span>';
}

function modWhere(m) {
  const present = m.presentIn || [];
  let t = present.length ? `Em ${names(present.map(buildName))}` : 'Em nenhuma build agora';
  if (m.builds && m.builds.join() !== present.join()) t += ` · só pode entrar em ${names(m.builds.map(buildName))}`;
  if (m.inBuild === 'differs') t += ` · em ${buildName(S.selectedLauncherId)} está outra versão, e ao jogar vale a daqui`;
  return t;
}

function renderMods() {
  const list = $('modsList');
  if (!S) return;
  $('modsProfileChips').innerHTML = profiles().map((p) => `
    <button class="chip ${p.id === modsProfileId ? 'active' : ''}" data-mods-profile="${esc(p.id)}" data-k="mp-${esc(p.id)}" style="--c:${esc(p.color || COLORS[0])}"><i></i><span>${esc(p.name)}</span></button>`).join('');
  const p = profileById(modsProfileId);
  const lib = mods();
  const build = builds().find((b) => b.id === S.selectedLauncherId);
  const bulk = lib.length > 0 && p;
  $('btnModsAllOn').classList.toggle('hidden', !bulk);
  $('btnModsAllOff').classList.toggle('hidden', !bulk);
  $('btnModUpdates').disabled = modUpdatesBusy;
  renderLooseMods();
  if (cat && !$('modsCatalog').classList.contains('hidden')) renderCatalog();

  if (!lib.length) {
    const found = looseMods().length;
    list.innerHTML = `
      <div class="empty">
        <h3>A biblioteca ainda está vazia</h3>
        <p>${found
          ? `Achei <b>${found} mods</b> soltos nas suas builds. Cadastre pra guardar cada um uma vez só e ligar e desligar por perfil.`
          : 'Cole o link do repositório de um mod, ou traga um de uma pasta ou de um .zip.'}</p>
        <div class="row gap-s" style="justify-content:center">
          ${found ? `<button class="btn primary" id="btnEmptyScan">${icon('search')}Cadastrar os ${found} mods</button>` : ''}
          <button class="btn ${found ? 'ghost' : 'primary'}" id="btnEmptyAdd">${icon('plus')}Adicionar mod</button>
        </div>
      </div>`;
    $('modsFoot').textContent = '';
    return;
  }

  list.innerHTML = lib.map((m) => {
    const on = p ? modOn(p, m) : m.defaultOn;
    const about = [m.description, modWhere(m)].filter(Boolean).join(' · ');
    return `
      <div class="mod-row ${on ? '' : 'off'}" data-mod-id="${esc(m.id)}">
        <div class="glyph" style="--g:${hueColor(m.key)}">${esc(initials(m.name))}</div>
        <div class="mod-main"><div class="mod-name"><b>${esc(m.name)}</b>${repoLink(m.repo, m.key, m.id)}</div><small title="${esc(about)}">${esc(about)}</small></div>
        <div class="mod-ver">${versionCell(updateOf(m.key), m.key)}</div>
        <button class="link" data-mod-open="${esc(m.id)}" data-k="mo-${esc(m.id)}">Editar</button>
        <input type="checkbox" class="switch" data-mod-toggle="${esc(m.id)}" data-k="mt-${esc(m.id)}" ${on ? 'checked' : ''} ${p ? '' : 'disabled'} title="${on ? 'Ligado' : 'Desligado'} em ${esc(p?.name || '')}" />
      </div>`;
  }).join('');
  const onCount = p ? lib.filter((m) => modOn(p, m)).length : 0;
  $('modsFoot').textContent = p
    ? `${onCount} de ${lib.length} ligados em "${p.name}". ` + (modsProfileId === selectedProfileId
      ? `Com o jogo fechado, a build ${build ? `"${build.name}"` : 'ativa'} já muda na hora. Nas outras muda quando você joga nelas.`
      : 'Entra na build quando você jogar com este perfil.')
    : '';
}

// Mods que estão numa build e ninguém cadastrou. Os plugins que vêm com o VISE não contam.
const looseMods = () => (buildsScanCache || []).filter((c) => !c.fromVise && !mods().some((m) => m.key === c.key));

function renderLooseMods() {
  const loose = looseMods();
  $('modsLoose').classList.toggle('hidden', !loose.length || !mods().length);
  $('btnLooseAll').classList.toggle('hidden', loose.length < 2);
  $('modsLooseList').innerHTML = loose.map((c) => {
    const u = updateOf(c.key);
    return `
      <div class="mod-row loose">
        <div class="glyph" style="--g:${hueColor(c.key)}">${esc(initials(c.name))}</div>
        <div class="mod-main"><div class="mod-name"><b>${esc(u?.name || c.name)}</b>${repoLink(c.repo, c.key, '')}</div><small>Em ${esc(names(c.places.map((pl) => pl.launcherName)))}</small></div>
        <div class="mod-ver">${versionCell(u, c.key)}</div>
        <button class="btn small ghost" data-mod-add="${esc(c.key)}" data-k="ma-${esc(c.key)}">Cadastrar</button>
      </div>`;
  }).join('');
}

// ---------------------------------------------------------------- versões novas: mods e YAGL
let modUpdates = null;
let modUpdatesBusy = false;
let appUpdate = null;
let noticesHtml = '';
const noticesClosed = new Set();
let buildUpdates = null;
let buildUpdatesBusy = false;
// Do GitHub o YAGL guarda só "dono/nome"; de outro site, o endereço inteiro.
const repoUrl = (r) => (r.startsWith('https://') ? r : `https://github.com/${r}`);
const freshBuilds = () => (buildUpdates || []).filter((u) => u.status === 'update');
const freshMods = () => (modUpdates || []).filter((u) => u.status === 'update');

function renderNotices() {
  const fresh = freshMods();
  $('tabModsCount').classList.toggle('has-update', fresh.length > 0);
  $('tabModsCount').title = fresh.length ? `${fresh.length} com versão nova` : '';
  const newer = freshBuilds();
  $('tabBuildsCount').classList.toggle('has-update', newer.length > 0);
  $('tabBuildsCount').title = newer.length ? `${newer.length} com versão nova` : '';
  $('tabSettingsDot').classList.toggle('hidden', appUpdate?.status !== 'update');
  const list = [];
  if (appUpdate?.status === 'update') {
    list.push({ id: 'app', t: `YAGL ${appUpdate.latest} disponível`, x: `Você está na ${appUpdate.current}. Baixa, troca e abre de novo sozinho.`, b: 'Atualizar e reabrir', l: 'Novidades' });
  }
  if (fresh.length) {
    list.push({
      id: 'mods',
      t: fresh.length === 1 ? 'Um mod tem versão nova' : `${fresh.length} mods têm versão nova`,
      x: names(fresh.map((u) => `${u.name} ${u.latest}`)),
      b: fresh.length === 1 ? 'Atualizar' : 'Atualizar todos', l: currentTab === 'mods' ? '' : 'Ver mods'
    });
  }
  if (newer.length) {
    list.push({
      id: 'builds',
      t: newer.length === 1 ? 'Uma build tem versão nova' : `${newer.length} builds têm versão nova`,
      x: names(newer.map((u) => `${u.name} ${u.latest}`)),
      b: newer.length === 1 ? 'Abrir a página' : 'Ver builds', l: newer.length === 1 && currentTab !== 'builds' ? 'Ver builds' : ''
    });
  }
  if (appUpdate?.limited || (buildUpdates || []).some((u) => u.limited) || (modUpdates || []).some((u) => u.limited)) {
    list.push({ id: 'limit', t: 'Não deu pra conferir se há versão nova', x: 'O site limita as consultas por hora. Tente de novo daqui a pouco.', b: 'Tentar de novo' });
  }
  const html = list.filter((n) => !noticesClosed.has(n.id)).map((n) => `
    <div class="notice" role="status">
      ${icon('refresh')}
      <div><b>${esc(n.t)}</b><span title="${esc(n.x)}">${esc(n.x)}</span></div>
      ${n.l ? `<button class="link" data-notice-more="${n.id}" data-k="nm-${n.id}">${n.l}</button>` : ''}
      <button class="btn small primary" data-notice-go="${n.id}" data-k="ng-${n.id}">${n.b}</button>
      <button class="modal-close" data-notice-close="${n.id}" data-k="nc-${n.id}" title="Esconder até abrir o YAGL de novo">${icon('x')}</button>
    </div>`).join('');
  if (html === noticesHtml) return; // a tela se refaz a cada poucos segundos; o aviso não precisa piscar
  noticesHtml = html;
  $('notices').innerHTML = html;
}

async function checkBuildUpdates(manual) {
  if (buildUpdatesBusy) return;
  buildUpdatesBusy = true;
  renderBuilds();
  const r = await api('/api/build-updates', { quiet: !manual, busy: manual ? 'Procurando versão nova…' : null });
  buildUpdatesBusy = false;
  if (r) buildUpdates = r.items || [];
  if (manual) noticesClosed.delete('builds');
  renderBuilds();
  renderNotices();
  if (!r || !manual || freshBuilds().length) return;
  const bad = buildUpdates.find((u) => u.status === 'error');
  const blind = buildUpdates.filter((u) => u.status === 'norepo' || u.status === 'unknown').map((u) => u.name);
  if (bad) toast('Não deu pra conferir tudo', `${bad.name}: ${bad.error}`, 'warn');
  else toast('Nenhuma atualização', blind.length ? `Estas não dá pra comparar: ${names(blind)}.` : 'Todas as builds estão em dia.');
}

const openRepoPage = (repo) => api('/api/mod-updates/open', { method: 'POST', body: { repo } });

async function checkModUpdates(manual) {
  if (modUpdatesBusy) return;
  modUpdatesBusy = true;
  renderMods();
  const r = await api('/api/mod-updates', { quiet: !manual, busy: manual ? 'Procurando versão nova…' : null });
  modUpdatesBusy = false;
  if (r) modUpdates = r.items || [];
  if (manual) noticesClosed.delete('mods');
  renderMods();
  renderNotices();
  if (!r || !manual || freshMods().length) return;
  const of = (st) => modUpdates.filter((u) => u.status === st);
  if (!modUpdates.length) toast('Nada pra conferir', 'Não achei mods na biblioteca nem nas builds.', 'warn');
  else if (of('error').length) toast('Não deu pra conferir tudo', `${of('error')[0].name}: ${of('error')[0].error}`, 'warn');
  else {
    const blind = [...of('norepo'), ...of('unknown')].map((u) => u.name);
    toast('Nenhuma atualização', blind.length ? `Estes não dá pra comparar: ${names(blind)}.` : 'Todos os mods estão em dia.');
  }
}

async function updateMods(list) {
  const done = [];
  let stop = false;
  for (const [i, u] of list.entries()) {
    if (stop) break;
    const r = await api('/api/mod-updates/install', {
      method: 'POST', body: { key: u.key },
      busy: `Atualizando ${u.name}${list.length > 1 ? ` (${i + 1} de ${list.length})` : ''}…`,
      onError: (e) => { showError({ ...e, title: e.code === 'ERR_GAME_RUNNING' ? e.title : `${u.name}: ${e.title}` }); stop = true; }
    });
    if (!r) continue;
    const { to, failed } = r.updated;
    Object.assign(u, { installed: to, latest: to, status: 'current' });
    done.push(`${u.name} ${to}`);
    if (failed.length) toast(`${u.name} não entrou em ${failed[0].launcherName}`, failed[0].error, 'warn');
  }
  renderMods();
  renderNotices();
  if (done.length) toast(done.length === 1 ? 'Mod atualizado' : `${done.length} mods atualizados`, `${names(done)}. O que foi trocado ficou guardado na build.`);
}

function renderAppUpdate() {
  const u = appUpdate;
  $('btnAppUpdate').classList.toggle('hidden', u?.status !== 'update');
  $('appUpdateText').textContent = !u ? 'Conferindo…'
    : u.status === 'update' ? `Você está na ${u.current}. A ${u.latest} ${u.publishedAt ? `saiu ${relDate(u.publishedAt)}` : 'já saiu'}.`
      : u.status === 'current' ? `Você está na ${u.current}, a última.`
        : `Você está na ${u.current}. Não deu pra ver se há versão nova: ${u.error}`;
}

async function checkAppUpdate(manual) {
  const r = await api('/api/app-update', { quiet: !manual, busy: manual ? 'Procurando versão nova…' : null });
  if (r) appUpdate = r.app;
  if (manual) noticesClosed.delete('app');
  renderAppUpdate();
  renderNotices();
}

async function installAppUpdate() {
  const r = await api('/api/app-update/install', { method: 'POST', body: {}, busy: 'Baixando o YAGL novo…' });
  if (!r) return;
  showBusy(`YAGL ${r.updated.to} pronto. Abrindo de novo…`);
  fetch('/api/window/restart', { method: 'POST' }).catch(() => {});
}

// Os botões de versão e de repositório de uma linha. Diz se o clique era num deles.
function modVersionClick(e) {
  const d = e.target.closest('button')?.dataset;
  if (d?.modPage) api('/api/mod-updates/open', { method: 'POST', body: { repo: d.modPage } });
  else if (d?.modUpdate) { const u = updateOf(d.modUpdate); if (u) updateMods([u]); }
  else if (d?.modRepo) { openModModal(d.modRepo); $('mmRepo').focus(); }
  else return false;
  return true;
}

async function toggleMod(modId, enabled) {
  const p = profileById(modsProfileId);
  if (!p) return;
  const res = await api(`/api/profiles/${encodeURIComponent(p.id)}/mods`, { method: 'POST', body: { modId, enabled } });
  if (res?.applied && /Fica pro|não mexidos/.test(res.applied)) toast('Fica pro próximo Jogar', res.applied, 'warn');
}

async function setAllMods(all) {
  const p = profileById(modsProfileId);
  if (!p) return;
  await api(`/api/profiles/${encodeURIComponent(p.id)}/mods`, { method: 'POST', body: { all }, busy: all ? 'Ligando todos…' : 'Desligando todos…' });
}

async function scanBuildsQuietly() {
  const r = await api('/api/mods/scan', { method: 'POST', body: {}, quiet: true });
  if (!r) return;
  buildsScanCache = r.candidates || [];
  renderMods();
}

function openAddModal() {
  const loose = looseMods().length;
  const items = [
    { icon: 'folder', label: 'De uma pasta', hint: 'A pasta com a DLL/ASI, ou com as pastas mods e plugins', go: () => scanMods({ pick: 'folder' }, 'Mods da pasta') },
    { icon: 'in', label: 'De um .zip', hint: 'Do jeito que veio do download', go: () => scanMods({ pick: 'zip' }, 'Mods do .zip') },
    { icon: 'search', label: 'Das builds', hint: loose ? `${loose} ainda fora da biblioteca` : 'O que já está instalado nelas', go: () => scanMods({}, 'Mods nas suas builds') }
  ];
  $('addList').innerHTML = items.map((it, i) => `
    <button class="menu-item" data-add="${i}" data-k="add-${i}">${icon(it.icon)}<div>${esc(it.label)}<small>${esc(it.hint)}</small></div></button>`).join('');
  $('addList').onclick = (e) => {
    const b = e.target.closest('[data-add]');
    if (!b) return;
    closeModal('addModal');
    items[Number(b.dataset.add)].go();
  };
  $('addRepo').value = '';
  openModal('addModal');
  $('addRepo').focus();
}

// ===========================================================================
// Catálogo: os mods que as fontes publicam
// ===========================================================================
let cat = null;        // { sources, items, canRestore }
let catHtml = '', catBusy = false, catSource = '', catShown = 60;
const catLists = (s) => s.enabled && s.kind !== 'site';
const nf = (n) => Number(n).toLocaleString('pt-BR');

function showModsView(view) {
  const c = view === 'catalog';
  document.querySelectorAll('[data-mods-view]').forEach((b) => b.classList.toggle('active', b.dataset.modsView === view));
  $('modsMine').classList.toggle('hidden', c);
  $('modsCatalog').classList.toggle('hidden', !c);
  if (c) loadCatalog();
}

const catOpen = () => currentTab === 'mods' && !$('modsCatalog').classList.contains('hidden');

/** Mostra na hora o que já estava guardado e lê as fontes de novo. */
async function loadCatalog(quiet = false) {
  if (catBusy) return;
  catBusy = true;
  const take = (r) => { if (r) cat = r; renderCatalog(); renderSources(); };
  if (!cat) take(await api('/api/catalog', { quiet: true }));
  else renderCatalog();
  const before = cat?.items.length ? new Set(cat.items.map((i) => i.page)) : null;
  const r = await api('/api/catalog?live=1', { quiet });
  catBusy = false;
  take(r);
  const fresh = r && before ? r.items.filter((i) => !before.has(i.page) && i.updated > Date.now() - 3 * 864e5) : [];
  if (fresh.length) toast(fresh.length === 1 ? 'Mod novo no catálogo' : `${nf(fresh.length)} mods novos no catálogo`, names(fresh.slice(0, 3).map((i) => i.title)));
}
// Em tempo real enquanto o catálogo está na tela, e só com alguém usando a janela.
setInterval(() => { if (catOpen() && windowActive && !gameOpen()) loadCatalog(true); }, 60000);

/** O mod da biblioteca que é este do catálogo: pelo repositório, ou pelo nome quando um dos dois não tem um. */
const plainName = (t) => String(t || '').toLowerCase().replace(/\[[^\]]*\]|\([^)]*\)/g, ' ').replace(/(^|\s)v?\d+\.\S*/g, ' ').replace(/[^\p{L}\p{N}]/gu, '');
function owned(i) {
  const repo = i.repo.toLowerCase();
  const all = repo ? mods().filter((m) => m.repo && m.repo.toLowerCase() === repo) : [];
  const same = (m) => [m.name, m.key.split(':').pop()].map(plainName).some((n) => n === i.plain
    || (n.length >= 12 && i.sources.join() === 'gta6repo' && i.plain.startsWith(n))); // ele emenda a descrição no nome
  return all.length ? all : i.plain.length > 3 ? mods().filter((m) => (!repo || !m.repo) && same(m)) : [];
}
function ownedCell(list) {
  const up = list.find((m) => updateOf(m.key)?.status === 'update');
  return up ? versionCell(updateOf(up.key), up.key) : `<span class="cat-have">${icon('check')}Na biblioteca</span>`;
}
/** Um mod que está em várias fontes tem uma página em cada. */
function openPages(i) {
  const all = [i.page, ...i.others];
  if (all.length === 1) return openPage(i.page);
  openMenu(i.title, all.map((u) => ({ icon: 'link', label: new URL(u).hostname.replace(/^www\./, ''), go: () => openPage(u) })));
}

function catFound() {
  const q = fold($('catSearch').value).split(/\s+/).filter(Boolean);
  const list = (cat?.items || []).filter((i) => (!catSource || (catSource === '*' ? owned(i).length : i.sources.includes(catSource)))
    && q.every((w) => fold(`${i.title} ${i.author} ${i.summary}`).includes(w)));
  const by = { new: (a, b) => b.updated - a.updated, name: (a, b) => a.title.localeCompare(b.title, 'pt-BR') }[$('catSort').value]
    || ((a, b) => (b.stars * 5 + b.downloads) - (a.stars * 5 + a.downloads) || b.updated - a.updated);
  return list.sort(by);
}

function renderCatalog() {
  const srcs = cat?.sources || [];
  if (catSource && catSource !== '*' && !srcs.some((s) => s.id === catSource && catLists(s))) catSource = '';
  const chip = (id, name) => `<button class="chip ${catSource === id ? 'active' : ''}" data-cat-source="${esc(id)}" data-k="cs-${esc(id || 'all')}"><span>${esc(name)}</span></button>`;
  $('catSources').innerHTML = chip('', 'Todos') + (mods().length ? chip('*', 'Já tenho') : '') + srcs.filter(catLists).map((s) => chip(s.id, s.name)).join('')
    + srcs.filter((s) => s.enabled && s.kind === 'site').map((s) => `<button class="chip" data-cat-open="${esc(s.url)}" data-k="co-${esc(s.id)}" title="Abre no navegador">${icon('link')}<span>${esc(s.name)}</span></button>`).join('');
  const found = catFound();
  const bad = srcs.filter((s) => s.error).map((s) => s.name);
  const at = Math.max(0, ...srcs.map((s) => s.at || 0));
  $('catNote').textContent = !cat?.items.length ? (catBusy ? 'Lendo as fontes…' : 'Nenhum mod por aqui. Veja as fontes.')
    : `${nf(found.length)} mods · ${catBusy ? 'atualizando…' : `atualizado às ${new Date(at).toLocaleTimeString('pt-BR')}`}${bad.length ? `. Sem resposta agora: ${names(bad)}. O motivo está em Fontes.` : ''}`;
  const by = (i) => i.sources.map((id) => srcs.find((s) => s.id === id)?.name).filter(Boolean).join(', ');
  const html = found.slice(0, catShown).map((i) => {
    const facts = [i.stars ? `★ ${nf(i.stars)}` : '', i.downloads ? `${nf(i.downloads)} downloads` : '', i.updated ? relDate(i.updated).split(',')[0] : ''].filter(Boolean).join(' · ');
    const own = owned(i);
    return `
      <div class="cat-card">
        <div class="cat-pic" style="--g:${hueColor(i.title)}"><span>${esc(initials(i.title))}</span>${i.picture ? `<img src="${esc(i.picture)}" alt="" loading="lazy" referrerpolicy="no-referrer" />` : ''}${i.only ? `<em title="Não roda nas outras builds sem ser adaptado">Só no ${esc(i.only)}</em>` : ''}</div>
        <div class="cat-text"><b title="${esc(i.title)}">${esc(i.title)}</b><small>${esc([i.author, by(i)].filter(Boolean).join(' · '))}</small><p>${esc(i.summary)}</p><small>${esc(facts)}</small></div>
        <div class="cat-foot">
          ${own.length ? ownedCell(own) : i.only ? (i.repo ? `<button class="btn ghost" data-cat-open="${esc(repoUrl(i.repo))}" data-k="cc-${esc(i.page)}">${icon('link')}Ver código</button>` : '') : i.repo ? `<button class="btn" data-cat-add="${esc(i.repo)}" data-k="ca-${esc(i.repo)}">${icon('in')}Instalar</button>` : ''}
          <button class="link" data-cat-pages="${esc(i.page)}" data-k="cp-${esc(i.page)}">Abrir página</button>
        </div>
      </div>`;
  }).join('');
  // Só redesenha se mudou: as capas não piscam e o foco do controle fica onde estava.
  if (html !== catHtml) {
    const k = document.activeElement?.closest?.('#catGrid') && document.activeElement.dataset.k;
    $('catGrid').innerHTML = catHtml = html;
    $('catGrid').querySelectorAll('img').forEach((im) => { im.onerror = () => im.remove(); });
    if (k) $('catGrid').querySelector(`[data-k="${CSS.escape(k)}"]`)?.focus({ preventScroll: true });
  }
  $('btnCatMore').classList.toggle('hidden', found.length <= catShown);
}

function renderSources() {
  const about = (s) => s.kind === 'site' ? 'Atalho: abre no navegador'
    : s.error ? s.error : s.count != null ? `${nf(s.count)} mods · lido ${relDate(s.at)}` : s.enabled ? 'Ainda não li' : 'Desligada';
  $('srcList').innerHTML = (cat?.sources || []).map((s) => `
    <div class="src-row">
      <div><b>${esc(s.name)}</b><small class="${s.error ? 'bad' : ''}" title="${esc(s.url)}">${esc(about(s))}</small></div>
      <button class="link" data-src-remove="${esc(s.id)}" data-k="srm-${esc(s.id)}">Tirar</button>
      <input type="checkbox" class="switch" data-src-on="${esc(s.id)}" data-k="son-${esc(s.id)}" ${s.enabled ? 'checked' : ''} title="Ligar ou desligar" />
    </div>`).join('') || '<p class="hint">Nenhuma fonte. Cadastre uma aqui embaixo.</p>';
  $('btnSrcRestore').classList.toggle('hidden', !cat?.canRestore);
}

async function changeSource(body, busy) {
  const r = await api('/api/catalog/sources', { method: 'POST', body, busy });
  await loadCatalog();
  return r;
}

async function addSource(url) {
  const r = await changeSource({ do: 'add', url }, 'Vendo o que esse site tem…');
  if (!r) return;
  $('srcUrl').value = '';
  const n = cat?.sources.find((s) => s.id === r.source.id)?.count;
  if (r.source.kind === 'site') toast(`${r.source.name} virou um atalho`, r.message, 'warn');
  else toast(`${r.source.name} cadastrada`, n != null ? `${nf(n)} mods no catálogo.` : '');
}

const openPage = (url) => api('/api/catalog/open', { method: 'POST', body: { url } });

async function addFromRepo(repo, asset) {
  const r = await api('/api/mods/scan', { method: 'POST', body: { repo, asset }, busy: 'Baixando…' });
  if (!r) return;
  closeModal('addModal');
  if (r.choose) {
    openMenu('Qual arquivo é o seu?', r.choose.map((n) => ({ icon: 'in', label: n, go: () => addFromRepo(repo, n) })));
    return;
  }
  openFound(r.candidates || [], 'Mod do repositório');
}

async function scanMods(body, title, only = null) {
  const r = await api('/api/mods/scan', { method: 'POST', body, busy: 'Procurando mods…' });
  if (!r || r.cancelled) return;
  openFound((r.candidates || []).filter((c) => !only || only.includes(c.key)), title);
}

function openFound(list, title) {
  if (!list.length) { toast('Não achei nenhum mod ali', 'Procuro arquivos .dll, .asi e .luau (e o que vem junto com eles).', 'warn'); return; }
  const same = (c) => c.libraryId && c.places.every((pl) => pl.fingerprint === c.libraryFingerprint);
  const known = list.filter(same).map((c) => c.name);
  // Entra só onde já está. Um mod que veio de fora vai pra build em uso, até a pessoa abrir pras outras.
  const home = (c) => {
    const at = c.places.map((pl) => pl.launcherId).filter(Boolean);
    const ids = at.length ? at : [S.selectedLauncherId].filter(Boolean);
    return ids.length === builds().length ? null : ids;
  };
  scanData = list.filter((c) => !same(c)).map((c) => ({
    ...c, pick: 0, on: !c.libraryId && !c.fromVise, isNew: !c.libraryId,
    builds: c.libraryId ? c.builds : home(c),
    repo: c.repo ? repoUrl(c.repo) : ''
  }));
  if (!scanData.length) { toast('Nada novo por aqui', `Já na biblioteca: ${names(known)}. Pra mudar o repositório ou as builds, use Editar.`); return; }
  if (scanData.length === 1) scanData[0].on = true;
  $('smTitle').textContent = title;
  $('smIntro').textContent = known.length ? `Já na biblioteca, sem mudança: ${names(known)}.` : '';
  $('smIntro').classList.toggle('hidden', !known.length);
  renderScan();
  openModal('scanModal');
}

// As builds onde um mod pode entrar. null = todas, inclusive as que você cadastrar depois.
function buildChips(chosen, k) {
  const chip = (id, name, on, color) => `<button type="button" class="chip small ${on ? 'active' : ''}" data-build-chip="${esc(id)}" data-k="${esc(k)}-${esc(id || 'all')}" style="--c:${esc(color)}"><span>${esc(name)}</span></button>`;
  return chip('', 'Todas', !chosen, 'var(--accent)') + builds().map((b) => chip(b.id, b.name, Boolean(chosen?.includes(b.id)), b.color || 'var(--accent)')).join('');
}
function flipBuild(chosen, id) {
  if (!id) return null;
  const next = chosen?.includes(id) ? chosen.filter((x) => x !== id) : [...(chosen || []), id];
  return next.length ? builds().map((b) => b.id).filter((x) => next.includes(x)) : null;
}

function renderScan() {
  $('smList').innerHTML = scanData.map((c, i) => {
    const place = c.places[c.pick];
    const picker = c.places.length > 1 && c.versions > 1
      ? `<select data-scan-pick="${i}" data-k="sp-${i}">${c.places.map((pl, j) => `<option value="${j}" ${j === c.pick ? 'selected' : ''}>Versão de ${esc(pl.launcherName)}</option>`).join('')}</select>`
      : '<span></span>';
    const note = !c.isNew ? 'Já está na biblioteca, mas esta versão é diferente. Marque pra trocar.'
      : c.fromVise ? 'Este vem junto com o VISE' : `${(c.slot === 'vise' ? place.binaries.map((b) => b.split('\\').pop()) : place.entries).slice(0, 6).join(', ')} · ${place.formattedSize}`;
    return `
      <div class="scan-item ${c.on ? 'on' : ''}">
        <label class="scan-top">
          <input type="checkbox" data-scan="${i}" data-k="sc-${i}" ${c.on ? 'checked' : ''} />
          <div class="glyph" style="--g:${hueColor(c.key)}">${esc(initials(c.name))}</div>
          <div><b>${esc(c.name)}</b><small>${esc(note)}<br/>de ${esc(names([...new Set(c.places.map((pl) => pl.launcherName))]))}</small></div>
          ${picker}
        </label>
        ${c.on ? `<div class="scan-more">
          <span>Repositório</span><input type="text" data-scan-repo="${i}" data-k="sr-${i}" value="${esc(c.repo)}" placeholder="https://github.com/dono/nome (pra avisar de atualização)" maxlength="200" spellcheck="false" autocomplete="off" />
          <span>Entra em</span><div class="chips" data-scan-builds="${i}">${buildChips(c.builds, `sb-${i}`)}</div>
        </div>` : ''}
      </div>`;
  }).join('');
  const n = scanData.filter((c) => c.on).length;
  $('smImport').textContent = n > 1 ? `Adicionar ${n}` : 'Adicionar';
  $('smImport').disabled = !n;
}

async function importScanned() {
  const picks = scanData.filter((c) => c.on);
  if (!picks.length) return;
  closeModal('scanModal');
  const done = [];
  let failed = null;
  for (const [i, c] of picks.entries()) {
    const place = c.places[c.pick];
    const r = await api('/api/mods/import', {
      method: 'POST',
      body: { dir: place.dir, key: c.key, sourceLabel: place.launcherName, version: c.version, asset: c.asset, repo: c.repo, builds: c.builds },
      busy: `Guardando ${c.name} (${i + 1} de ${picks.length})…`,
      onError: (e) => { failed = e; }
    });
    if (!r) break;
    done.push(c);
  }
  if (done.length) {
    scanBuildsQuietly();
    checkModUpdates(false);
    toast(done.length === 1 ? `${done[0].name} na biblioteca` : `${done.length} mods na biblioteca`, 'Ligue ou desligue em cada perfil. Entra na build quando você jogar.');
  }
  // O que faltou volta pra tela, pra corrigir (um repositório digitado errado, por exemplo).
  if (failed) {
    scanData = scanData.filter((c) => !done.includes(c));
    renderScan();
    openModal('scanModal');
    showError(failed);
  }
}

let editing = null; // { id, on: {perfil: ligado}, builds }

function openModModal(id) {
  const m = mods().find((x) => x.id === id);
  if (!m) return;
  editing = { id, on: Object.fromEntries(profiles().map((p) => [p.id, modOn(p, m)])), builds: m.builds || null };
  $('mmId').value = m.id;
  $('mmTitle').textContent = m.name;
  $('mmName').value = m.name;
  $('mmDesc').value = m.description || '';
  $('mmRepo').value = m.repo ? repoUrl(m.repo) : '';
  $('mmDefaultOn').checked = Boolean(m.defaultOn);
  $('mmOpenConfig').classList.toggle('hidden', !m.configFile);
  const u = updateOf(m.key);
  $('mmVersion').textContent = !u || u.status === 'norepo' ? 'Com o endereço aqui, eu aviso quando sair versão nova.'
    : u.status === 'update' ? `Você tem a ${u.installed || '?'}. A ${u.latest} saiu ${relDate(u.publishedAt)}.`
      : u.status === 'current' ? `Você tem a ${u.installed}, a última.`
        : u.status === 'unknown' ? `A sua é modificada, então eu só aviso. A última é a ${u.latest}, de ${relDate(u.publishedAt)}.` : u.error;
  $('mmFacts').innerHTML = [
    ['Arquivos', `${(m.binaries || []).join(', ')} (${m.fileCount} no total, ${m.formattedSize})`],
    ['Vai para', SLOT_LABEL[m.slot] || m.slot],
    ['Está em', (m.presentIn || []).map((b) => { const v = u?.places?.find((x) => x.launcherId === b)?.version; return buildName(b) + (v ? ` (${v})` : ''); }).join(', ') || 'nenhuma build agora'],
    ['Veio de', m.source || '—'],
    ['Guardado em', m.folder],
    ['Mudou', relDate(m.updatedAt)]
  ].map(([k, v]) => `<span>${esc(k)}</span><em>${esc(v)}</em>`).join('');
  renderModChips();
  openModal('modModal');
}

function renderModChips() {
  $('mmProfiles').innerHTML = profiles().map((p) => `
    <button type="button" class="chip small ${editing.on[p.id] ? 'active' : ''}" data-profile-chip="${esc(p.id)}" data-k="mmp-${esc(p.id)}" style="--c:${esc(p.color || COLORS[0])}"><i></i><span>${esc(p.name)}</span></button>`).join('') || '<span class="hint">Nenhum perfil ainda</span>';
  $('mmBuilds').innerHTML = buildChips(editing.builds, 'mmb');
}

async function saveMod() {
  const { id, on, builds: where } = editing;
  const body = { name: $('mmName').value.trim(), description: $('mmDesc').value.trim(), defaultOn: $('mmDefaultOn').checked, repo: $('mmRepo').value.trim(), builds: where };
  const oldRepo = mods().find((x) => x.id === id)?.repo;
  if (!(await api(`/api/mods/${encodeURIComponent(id)}`, { method: 'PUT', body, busy: 'Salvando…' }))) return;
  // Depois do mod: "ligado em perfis novos" também vale pra perfil que nunca escolheu.
  for (const p of profiles()) {
    const m = mods().find((x) => x.id === id);
    if (!m || !(p.id in on) || modOn(p, m) === on[p.id]) continue;
    if (!(await api(`/api/profiles/${encodeURIComponent(p.id)}/mods`, { method: 'POST', body: { modId: id, enabled: on[p.id] } }))) return;
  }
  closeModal('modModal');
  toast('Mod salvo');
  if (mods().find((x) => x.id === id)?.repo !== oldRepo) checkModUpdates(false);
}

// ===========================================================================
// BUILDS
// ===========================================================================
function buildVersion(b) {
  const u = (buildUpdates || []).find((x) => x.launcherId === b.id);
  if (!u) return buildUpdatesBusy ? 'conferindo…' : '—';
  const have = u.installed || 'não informada';
  const page = (text) => `<button class="link" data-build-act="page" data-id="${esc(b.id)}" data-k="bv-${esc(b.id)}" title="${esc(u.repo)}">${esc(text)}</button>`;
  if (u.status === 'update') return `${esc(have)} ${page(`${u.latest} disponível`)}`;
  if (u.status === 'current') return `${esc(have)} · em dia`;
  if (u.status === 'unknown') return `${esc(have)} ${page(`última: ${u.latest}`)}`;
  if (u.status === 'error') return `<span title="${esc(u.error)}">${esc(have)} · não deu pra conferir</span>`;
  return `${esc(have)} · sem repositório`;
}

function renderBuilds() {
  $('btnBuildUpdates').disabled = buildUpdatesBusy;
  const grid = $('buildsGrid');
  const list = builds();
  if (!list.length) {
    grid.innerHTML = `<div class="empty" style="grid-column:1/-1"><h3>Nenhuma build</h3><p>Cadastre a pasta de cada port do jogo: o que abre e onde fica o save.</p><div class="row gap-s" style="justify-content:center"><button class="btn primary" id="btnEmptyBuild">${icon('plus')}Nova build</button><button class="btn ghost" id="btnEmptyRestoreBuild">${icon('in')}Restaurar de .zip</button></div></div>`;
    return;
  }
  grid.innerHTML = list.map((b) => {
    const active = b.id === S.selectedLauncherId;
    const exe = (b.resolvedExe || b.launcherExe || '').split(/[\\/]/).pop() || '—';
    const launchHow = b.launchMode === 'direct'
      ? (b.directLaunch?.exeExists ? 'direto no jogo' : 'launcher, até eu aprender')
      : 'abre o launcher';
    const saveType = b.gameSaveType === 'junction' ? 'link' : b.gameSaveType === 'directory' ? 'pasta real' : b.gameSaveConfigured ? 'criada ao jogar' : 'não configurada';
    return `
      <div class="bcard ${active ? 'active' : ''}" style="--c:${esc(b.color || COLORS[1])}" data-launcher-id="${esc(b.id)}">
        <div class="bcard-head"><b>${esc(b.name)}</b>${active ? '<span class="pill on"><i></i>Em uso</span>' : ''}</div>
        ${b.description ? `<p>${esc(b.description)}</p>` : ''}
        <div class="kv">
          <span>Abre</span><code class="${b.exeExists ? '' : 'bad'}" title="${esc(b.resolvedExe)}">${esc(exe)}</code>
          <span>Versão</span><code class="kv-text">${buildVersion(b)}</code>
          <span>Pasta</span><code class="${b.dirExists ? '' : 'bad'}" title="${esc(b.launcherDir)}">${esc(b.launcherDir || '—')}</code>
          <span>Saves</span><code title="${esc(b.gameSaveDir)}">${esc(saveType)}</code>
          <span>Jogar</span><code>${esc(launchHow)}</code>
          <span>Mods</span><code title="${esc(b.modsDir)}">${esc(b.modsDir || '—')}</code>
          <span>Plugins</span><code title="${esc(b.pluginsDir)}">${esc(b.pluginsDir || '—')}</code>
        </div>
        <div class="bcard-foot">
          ${active ? `<span class="hint">${b.lastUsedAt ? `Usada ${relDate(b.lastUsedAt)}` : 'Nunca aberta'}</span><span style="margin-right:auto"></span>`
            : `<button class="btn small" data-build-act="use" data-id="${esc(b.id)}" data-k="bu-${esc(b.id)}">Usar esta</button>`}
          <button class="link" data-build-act="edit" data-id="${esc(b.id)}" data-k="be-${esc(b.id)}">Editar</button>
          <button class="link" data-build-act="clone" data-id="${esc(b.id)}" data-k="bc-${esc(b.id)}">Clonar</button>
          <button class="link" data-build-act="rename-folder" data-id="${esc(b.id)}" data-k="br-${esc(b.id)}">Renomear pasta</button>
          <button class="link" data-build-act="open" data-id="${esc(b.id)}" data-k="bo-${esc(b.id)}">Pasta</button>
          <button class="link danger" data-build-act="delete" data-id="${esc(b.id)}" data-k="bd-${esc(b.id)}">Excluir</button>
        </div>
      </div>`;
  }).join('');
}

async function useBuild(id) {
  if (id === S.selectedLauncherId) return;
  const r = await api(`/api/launchers/${encodeURIComponent(id)}/select`, { method: 'POST', body: {} });
  if (r?.launcher) toast(`Build: ${r.launcher.name}`, 'O próximo Jogar abre esta.');
}

function swatches(boxId, active) {
  $(boxId).innerHTML = COLORS.map((c) => `<button type="button" class="swatch ${c.toLowerCase() === String(active).toLowerCase() ? 'active' : ''}" data-color="${c}" style="--c:${c}"></button>`).join('');
}
function pickedColor(boxId, fallback) {
  return $(boxId).querySelector('.swatch.active')?.dataset.color || fallback;
}

async function fillExeSelect(dir, current) {
  const sel = $('bmExeSelect');
  sel.innerHTML = '<option value="">Achados na pasta…</option>';
  if (!dir) return;
  const r = await api('/api/scan-launcher', { method: 'POST', body: { dir }, quiet: true });
  const exes = r?.executables || [];
  sel.innerHTML = '<option value="">Achados na pasta…</option>' + exes.map((e) => `<option value="${esc(e.relPath)}" ${e.relPath === current ? 'selected' : ''}>${esc(e.relPath)}</option>`).join('');
  return exes;
}

function openBuildModal(id = null) {
  const b = builds().find((x) => x.id === id);
  $('bmId').value = b?.id || '';
  $('bmTitle').textContent = b ? `Editar ${b.name}` : 'Nova build';
  $('bmName').value = b?.name || '';
  $('bmDesc').value = b?.description || '';
  $('bmDir').value = b?.launcherDir || '';
  $('bmExe').value = b?.launcherExe || '';
  $('bmRepo').value = b?.repo ? repoUrl(b.repo) : '';
  $('bmRepo').dataset.init = $('bmRepo').value;
  $('bmArgs').value = b?.launcherArgs || '';
  $('bmSaveDir').value = b?.gameSaveDir || '';
  $('bmLaunchMode').value = b?.launchMode === 'direct' ? 'direct' : 'launcher';
  $('bmLaunchHint').textContent = b?.directLaunch
    ? `Copiei como o launcher abre esta build ${relDate(b.directLaunch.capturedAt)} (${b.directLaunch.vars} configurações). O modo direto repete essa cópia e ignora o que você mudar depois no launcher; o padrão é abrir o launcher, que usa a config da própria build.`
    : 'O padrão é abrir o launcher, que usa a config da própria build. O modo direto só funciona depois que você abrir o jogo uma vez pelo launcher.';
  swatches('bmColors', b?.color || COLORS[builds().length % COLORS.length]);
  $('bmRenameFolderBtn').classList.toggle('hidden', !b);
  fillExeSelect(b?.launcherDir, b?.launcherExe);
  openModal('buildModal');
}

// ===========================================================================
// CLONAR BUILD & RENOMEAR PASTA (com checagens)
// ===========================================================================
let cbCheckTimer = null, cbCheckSeq = 0;
let rfCheckTimer = null, rfCheckSeq = 0;

function renderPreflight(box, data, loading = false) {
  if (loading) {
    box.className = 'preflight-box';
    box.innerHTML = '<div class="pf-head muted">Conferindo pasta, links e permissões…</div>';
    return;
  }
  if (!data) {
    box.className = 'preflight-box bad';
    box.innerHTML = '<div class="pf-head bad">Não foi possível verificar agora.</div>';
    return;
  }
  const ok = Boolean(data.canProceed);
  box.className = `preflight-box ${ok ? 'ok' : 'bad'}`;
  const head = ok ? 'Tudo certo para prosseguir' : 'Ajuste os pontos abaixo antes de continuar';
  const items = [];
  for (const b of (data.blockers || [])) items.push(`<li class="pf-item bad">⛔ ${esc(b)}</li>`);
  for (const w of (data.warnings || [])) items.push(`<li class="pf-item warn">⚠️ ${esc(w)}</li>`);
  for (const c of (data.changes || [])) items.push(`<li class="pf-item ok">✓ ${esc(c)}</li>`);
  let meta = '';
  if (data.destDir && $('cbDupFolder')?.checked && box.id === 'cbCheckBox') {
    const avail = data.formattedAvailable ? ` · livre no disco: ${data.formattedAvailable}` : '';
    meta = `<div class="pf-meta">Destino: ${esc(data.destDir)} (${data.fileCount || 0} arquivo(s), ${esc(data.formattedSize || '0 B')}${esc(avail)})</div>`;
  } else if (data.newPath && box.id === 'rfCheckBox' && data.newPath !== data.currentPath) {
    meta = `<div class="pf-meta">Novo caminho: ${esc(data.newPath)}</div>`;
  }
  box.innerHTML = `
    <div class="pf-head ${ok ? 'ok' : 'bad'}">${esc(head)}</div>
    ${meta}
    ${items.length ? `<ul class="pf-list">${items.join('')}</ul>` : ''}`;
}

async function openCloneBuildModal(id) {
  const b = builds().find((x) => x.id === id);
  if (!b) return;
  $('cbId').value = b.id;
  $('cbTitle').textContent = `Clonar ${b.name}`;
  $('cbName').value = '';
  $('cbDupFolder').checked = false;
  $('cbFolderOpts').classList.add('hidden');
  $('cbFolderName').value = '';
  $('cbIncMods').checked = true;
  $('cbIncData').checked = true;
  $('cbIncLogs').checked = false;
  $('cbSubmit').textContent = 'Clonar entrada';
  $('cbSubmit').disabled = true;
  renderPreflight($('cbCheckBox'), null, true);
  openModal('cloneBuildModal');
  const first = await api(`/api/launchers/${encodeURIComponent(b.id)}/duplicate/check`, {
    method: 'POST', body: { duplicateFolder: false }, quiet: true
  });
  if (first) {
    $('cbName').value = first.suggestedName || `${b.name} (Cópia)`;
    $('cbFolderName').value = first.suggestedFolderName || '';
    renderPreflight($('cbCheckBox'), first);
    $('cbSubmit').disabled = !first.canProceed;
  }
  setTimeout(() => $('cbName').focus(), 40);
}

function scheduleCloneBuildCheck(immediate = false) {
  clearTimeout(cbCheckTimer);
  const run = async () => {
    const id = $('cbId').value;
    if (!id) return;
    const seq = ++cbCheckSeq;
    const dup = $('cbDupFolder').checked;
    $('cbFolderOpts').classList.toggle('hidden', !dup);
    $('cbSubmit').textContent = dup ? 'Duplicar pasta e clonar' : 'Clonar entrada';
    $('cbSubmit').disabled = true;
    renderPreflight($('cbCheckBox'), null, true);
    const r = await api(`/api/launchers/${encodeURIComponent(id)}/duplicate/check`, {
      method: 'POST',
      body: {
        name: $('cbName').value.trim(),
        duplicateFolder: dup,
        folderName: $('cbFolderName').value.trim(),
        includeMods: $('cbIncMods').checked,
        includeData: $('cbIncData').checked,
        includeLogs: $('cbIncLogs').checked
      },
      quiet: true
    });
    if (seq !== cbCheckSeq) return;
    renderPreflight($('cbCheckBox'), r);
    $('cbSubmit').disabled = !r?.canProceed;
  };
  if (immediate) run();
  else cbCheckTimer = setTimeout(run, 260);
}

async function openRenameFolderModal(kind, id) {
  $('rfKind').value = kind;
  $('rfId').value = id;
  $('rfSubmit').disabled = true;
  $('rfSuggestBtn').classList.add('hidden');
  renderPreflight($('rfCheckBox'), null, true);

  let title = 'Renomear pasta';
  let currentName = '';
  let currentPath = '';
  if (kind === 'profile') {
    const p = profileById(id);
    if (!p) return;
    title = `Renomear pasta de "${p.name}"`;
    currentName = p.id;
    currentPath = p.saveDir ? p.saveDir.replace(/[\\/]save$/i, '') : p.id;
    $('rfHint').textContent = 'Use apenas letras sem acento, números, hífen (-) ou underline (_). O YAGL reaponta automaticamente todos os links (saves, conquistas e Local-interactives) e backups.';
  } else {
    const b = builds().find((x) => x.id === id);
    if (!b) return;
    title = `Renomear pasta de "${b.name}"`;
    currentPath = b.launcherDir || '';
    currentName = currentPath.split(/[\\/]/).filter(Boolean).pop() || '';
    $('rfHint').textContent = 'Renomeia a pasta real no disco e atualiza automaticamente o caminho (e pasta de saves interna) de todas as builds que apontam para ela.';
  }

  $('rfTitle').textContent = title;
  $('rfCurrentFacts').innerHTML = [
    ['Pasta atual', currentName || '—'],
    ['Caminho', currentPath || '—']
  ].map(([k, v]) => `<span>${esc(k)}</span><code>${esc(v)}</code>`).join('');
  $('rfNewName').value = currentName;
  openModal('renameFolderModal');

  const url = kind === 'profile'
    ? `/api/profiles/${encodeURIComponent(id)}/rename-folder/check`
    : `/api/launchers/${encodeURIComponent(id)}/rename-folder/check`;
  const probe = await api(url, { method: 'POST', body: { folderName: currentName }, quiet: true });
  if (probe) {
    const sug = probe.suggestedFolderName || '';
    if (kind === 'profile' && sug && sug !== currentName) {
      $('rfSuggestBtn').textContent = `Usar "${sug}"`;
      $('rfSuggestBtn').dataset.val = sug;
      $('rfSuggestBtn').classList.remove('hidden');
      $('rfNewName').value = sug;
      scheduleRenameFolderCheck(true);
    } else {
      renderPreflight($('rfCheckBox'), probe);
      $('rfSubmit').disabled = !probe.canProceed;
    }
  }
  setTimeout(() => { $('rfNewName').focus(); $('rfNewName').select(); }, 40);
}

function scheduleRenameFolderCheck(immediate = false) {
  clearTimeout(rfCheckTimer);
  const run = async () => {
    const kind = $('rfKind').value;
    const id = $('rfId').value;
    if (!kind || !id) return;
    const seq = ++rfCheckSeq;
    $('rfSubmit').disabled = true;
    renderPreflight($('rfCheckBox'), null, true);
    const url = kind === 'profile'
      ? `/api/profiles/${encodeURIComponent(id)}/rename-folder/check`
      : `/api/launchers/${encodeURIComponent(id)}/rename-folder/check`;
    const r = await api(url, {
      method: 'POST',
      body: { folderName: $('rfNewName').value.trim() },
      quiet: true
    });
    if (seq !== rfCheckSeq) return;
    renderPreflight($('rfCheckBox'), r);
    $('rfSubmit').disabled = !r?.canProceed;
  };
  if (immediate) run();
  else rfCheckTimer = setTimeout(run, 220);
}

// ===========================================================================
// EXCLUIR BUILD (seletivo + backup .zip) & RESTAURAR DE .ZIP
// ===========================================================================
let dbCheckSeq = 0, rbCheckTimer = null, rbCheckSeq = 0;
let lastDeletedBackupZip = '', lastDeletedBackupDir = '';

async function openDeleteBuildModal(id) {
  const b = builds().find((x) => x.id === id);
  if (!b) return;
  $('dbId').value = b.id;
  $('dbTitle').textContent = `Excluir "${b.name}"`;
  $('dbDelFolder').checked = false;
  $('dbDelSaves').checked = false;
  $('dbDelAch').checked = false;
  $('dbBackup').checked = true;
  $('dbDelAchRow').classList.add('hidden');
  $('dbSubmit').disabled = true;
  renderPreflight($('dbCheckBox'), null, true);
  openModal('deleteBuildModal');
  await runDeleteBuildCheck();
}

async function runDeleteBuildCheck() {
  const id = $('dbId').value;
  if (!id) return;
  const seq = ++dbCheckSeq;
  $('dbSubmit').disabled = true;
  renderPreflight($('dbCheckBox'), null, true);
  const r = await api(`/api/launchers/${encodeURIComponent(id)}/delete/check`, {
    method: 'POST',
    body: {
      deleteFolder: $('dbDelFolder').checked,
      deleteSaves: $('dbDelSaves').checked,
      deleteAchievements: $('dbDelAch').checked,
      createBackup: $('dbBackup').checked
    },
    quiet: true
  });
  if (seq !== dbCheckSeq) return;
  if (r) {
    $('dbDelFolder').disabled = !r.folderExists;
    $('dbDelFolderHint').textContent = !r.folderExists
      ? 'A pasta não existe no disco.'
      : (r.sharedFolderWith || []).length
        ? `Compartilhada com: ${r.sharedFolderWith.join(', ')} (${r.launcherDir})`
        : `${r.launcherDir} (${r.folderFileCount} arquivo(s), ${r.formattedFolderSize})`;

    $('dbDelSaves').disabled = !r.saveExists;
    $('dbDelSavesHint').textContent = !r.saveExists
      ? 'Nenhuma pasta ou link de saves encontrado nesta build.'
      : r.saveKind === 'junction'
        ? `Link (Junction) em ${r.gameSaveDir} — só desfaz o link; o save do perfil no AppData continua intacto.`
        : `Pasta real em ${r.gameSaveDir} (${r.formattedSaveSize}).`;

    $('dbDelAchRow').classList.toggle('hidden', !r.achExists);
    if (r.achExists) {
      $('dbDelAchHint').textContent = r.achKind === 'junction'
        ? `Link (Junction) em ${r.achDir} — só desfaz o link; o perfil no AppData continua intacto.`
        : `Pasta real em ${r.achDir} (${r.formattedAchSize}).`;
    }

    $('dbBackupHint').textContent = `Salva um .zip em ${r.backupDir} com a configuração e tudo o que for excluído.`;
    const delDisk = $('dbDelFolder').checked || $('dbDelSaves').checked || $('dbDelAch').checked;
    $('dbSubmit').textContent = $('dbBackup').checked
      ? (delDisk ? 'Fazer backup e excluir' : 'Salvar backup e tirar da lista')
      : (delDisk ? 'Excluir sem backup' : 'Tirar da lista');
  }
  renderPreflight($('dbCheckBox'), r);
  $('dbSubmit').disabled = !r?.canProceed;
}

async function openRestoreBuildModal(autoPick = true) {
  $('rbZipPath').value = '';
  $('rbName').value = '';
  $('rbDir').value = '';
  $('rbDetails').classList.add('hidden');
  $('rbCheckBox').classList.add('hidden');
  $('rbSubmit').disabled = true;
  openModal('restoreBuildModal');
  if (autoPick) {
    const picked = await api('/api/launchers/restore-zip/pick', { method: 'POST', body: {}, quiet: true });
    if (picked && !picked.cancelled && picked.zipPath) {
      $('rbZipPath').value = picked.zipPath;
      await checkRestoreBuildZip(true);
    }
  }
}

function scheduleRestoreBuildCheck(immediate = false) {
  clearTimeout(rbCheckTimer);
  if (immediate) checkRestoreBuildZip(false);
  else rbCheckTimer = setTimeout(() => checkRestoreBuildZip(false), 260);
}

async function checkRestoreBuildZip(fillDefaults = false) {
  const zipPath = $('rbZipPath').value.trim();
  if (!zipPath) {
    $('rbDetails').classList.add('hidden');
    $('rbCheckBox').classList.add('hidden');
    $('rbSubmit').disabled = true;
    return;
  }
  const seq = ++rbCheckSeq;
  $('rbSubmit').disabled = true;
  $('rbCheckBox').classList.remove('hidden');
  renderPreflight($('rbCheckBox'), null, true);
  const body = fillDefaults
    ? { zipPath }
    : {
      zipPath,
      name: $('rbName').value.trim(),
      destDir: $('rbDir').value.trim(),
      restoreFolder: $('rbRestoreFolder').checked,
      restoreSaves: $('rbRestoreSaves').checked
    };
  const r = await api('/api/launchers/restore-zip/check', { method: 'POST', body, quiet: true });
  if (seq !== rbCheckSeq) return;
  if (!r) {
    $('rbDetails').classList.add('hidden');
    $('rbCheckBox').className = 'preflight-box bad';
    $('rbCheckBox').innerHTML = '<div class="pf-head bad">Arquivo .zip inválido ou não é um backup de build do YAGL.</div>';
    return;
  }
  $('rbDetails').classList.remove('hidden');
  if (fillDefaults) {
    $('rbName').value = r.suggestedName || r.originalName || '';
    $('rbDir').value = r.destDir || r.originalDir || '';
    $('rbRestoreFolder').checked = Boolean(r.includesFolder);
    $('rbRestoreSaves').checked = Boolean(r.includesSaves);
  }
  $('rbFolderOpt').classList.toggle('hidden', !r.includesFolder);
  $('rbSavesOpt').classList.toggle('hidden', !r.includesSaves);
  $('rbDirField').classList.toggle('hidden', !r.includesFolder && !r.originalDir);
  const contents = ['build.json'];
  if (r.includesFolder) contents.push('pasta da build');
  if (r.includesSaves) contents.push('saves reais');
  if (r.includesAchievements) contents.push('conquistas reais');
  $('rbFacts').innerHTML = [
    ['Build original', r.originalName || '—'],
    ['Backup em', r.backedUpAt ? relDate(r.backedUpAt) : '—'],
    ['Conteúdo', `${contents.join(' + ')} (${r.formattedZipSize})`],
    ['Pasta original', r.originalDir || '—']
  ].map(([k, v]) => `<span>${esc(k)}</span><code>${esc(v)}</code>`).join('');
  renderPreflight($('rbCheckBox'), r);
  $('rbSubmit').disabled = !r.canProceed;
}

// ===========================================================================
// PERFIL (janela)
// ===========================================================================
function openProfileModal(id = null) {
  const p = profileById(id);
  $('pmId').value = p?.id || '';
  $('pmTitle').textContent = p ? `Editar ${p.name}` : 'Novo perfil';
  $('pmName').value = p?.name || '';
  $('pmDesc').value = p?.description || '';
  const mins = Math.floor((Number(p?.playtimeSeconds) || 0) / 60);
  $('pmHours').value = Math.floor(mins / 60);
  $('pmMins').value = mins % 60;
  $('pmHours').dataset.init = $('pmHours').value;
  $('pmMins').dataset.init = $('pmMins').value;
  swatches('pmColors', p?.color || COLORS[profiles().length % COLORS.length]);
  $('pmFolderRow').classList.toggle('hidden', !p);
  if (p) $('pmFolderName').textContent = p.id;
  $('pmSource').classList.toggle('hidden', Boolean(p));
  $('pmDir').value = '';
  $('pmPreview').classList.add('hidden');
  document.querySelector('input[name="pmSourceMode"][value="import"]').checked = true;
  $('pmDirField').classList.remove('hidden');
  $('pmSubmit').textContent = p ? 'Salvar' : 'Criar';
  openModal('profileModal');
  setTimeout(() => $('pmName').focus(), 50);
}

async function previewDir(path) {
  const el = $('pmPreview');
  if (!path) { el.classList.add('hidden'); return; }
  const r = await api('/api/preview-folder', { method: 'POST', body: { path }, quiet: true });
  if (!r?.preview) { el.textContent = 'Não achei essa pasta.'; el.classList.remove('hidden'); return; }
  const pv = r.preview;
  el.textContent = `${pv.fileCount} arquivo(s), ${pv.formattedSize}${pv.autoDetectedSubdir ? ` · achei os saves em ${pv.path}` : ''}${pv.latestMtimeIso ? ` · mexido ${relDate(pv.latestMtimeIso)}` : ''}`;
  el.classList.remove('hidden');
}

// ===========================================================================
// CONQUISTAS
// ===========================================================================
function tier(score) {
  if (score >= 40) return { key: 'gold', label: achLang === 'en' ? 'Gold' : 'Ouro' };
  if (score >= 20) return { key: 'silver', label: achLang === 'en' ? 'Silver' : 'Prata' };
  return { key: 'bronze', label: 'Bronze' };
}

function renderAchChips() {
  $('achProfileChips').innerHTML = profiles().map((p) => `
    <button class="chip ${p.id === achProfileId ? 'active' : ''}" data-ach-profile="${esc(p.id)}" data-k="ap-${esc(p.id)}" style="--c:${esc(p.color || COLORS[0])}"><i></i><span>${esc(p.name)} · ${Number(p.achievementsUnlocked) || 0}</span></button>`).join('');
  $('btnAchLang').textContent = achLang === 'en' ? 'EN' : 'PT-BR';
}

async function loadAch() {
  if (!achProfileId) { achData = null; renderAch(); return; }
  const r = await api(`/api/profiles/${encodeURIComponent(achProfileId)}/achievements`, { quiet: true });
  achData = r || { entries: [], pinnedIds: [] };
  renderAch();
}

function renderAch() {
  const entries = new Map((achData?.entries || []).map((e) => [Number(e.id), e]));
  const pinned = new Set((achData?.pinnedIds || []).map(Number));
  let un = 0, score = 0;
  const medals = { gold: 0, silver: 0, bronze: 0 };
  const rows = ACHIEVEMENTS_CATALOG.map((a) => {
    const e = entries.get(a.id) || { pct: 0, unlockedAt: 0 };
    const done = e.pct >= 100 || e.unlockedAt > 0;
    const t = tier(a.score);
    const [title, desc] = achLang === 'en' ? a.en : a.pt;
    if (done) { un++; score += a.score; medals[t.key]++; }
    return { ...a, title, desc, t, done, pct: done ? 100 : Number(e.pct) || 0, at: Number(e.unlockedAt) || 0, pin: pinned.has(a.id) };
  });
  const total = ACHIEVEMENTS_CATALOG.length;
  $('achPct').textContent = `${Math.round((un / total) * 100)}%`;
  $('achCount').textContent = `${un} de ${total}`;
  $('achRing').style.strokeDashoffset = ringOffset(un / total);
  $('achScore').textContent = `${score} / 1000 G`;
  $('achGold').textContent = medals.gold;
  $('achSilver').textContent = medals.silver;
  $('achBronze').textContent = medals.bronze;
  $('achTime').textContent = playtime(profileById(achProfileId)?.playtimeSeconds);
  const counts = { all: total, unlocked: un, locked: total - un, pinned: rows.filter((r) => r.pin).length };
  document.querySelectorAll('#achFilters [data-ach-filter]').forEach((b) => {
    const f = b.dataset.achFilter;
    b.classList.toggle('active', f === achFilter);
    b.innerHTML = `${({ all: 'Todas', unlocked: 'Feitas', locked: 'Faltam', pinned: 'Fixadas' })[f]}<em>${counts[f]}</em>`;
  });
  const q = fold(achSearch.trim());
  let list = rows.filter((r) => {
    if (achFilter === 'unlocked' && !r.done) return false;
    if (achFilter === 'locked' && r.done) return false;
    if (achFilter === 'pinned' && !r.pin) return false;
    return !q || fold(`${r.pt.join(' ')} ${r.en.join(' ')} #${r.id}`).includes(q);
  });
  if (achSort === 'unlocked') list.sort((a, b) => b.done - a.done || b.at - a.at || b.pct - a.pct || a.id - b.id);
  else if (achSort === 'score') list.sort((a, b) => b.score - a.score || a.id - b.id);
  else if (achSort === 'name') list.sort((a, b) => a.title.localeCompare(b.title, 'pt-BR'));
  $('achList').innerHTML = list.length ? list.map((r) => `
    <div class="ach ${r.done ? '' : 'locked'}">
      <div class="ach-medal" title="${esc(r.t.label)}"><i class="medal ${r.t.key}"></i></div>
      <div>
        <div class="ach-top"><b>${esc(r.title)}</b><span class="ach-score">${r.score} G</span><button class="pin ${r.pin ? 'on' : ''}" data-ach-pin="${r.id}" data-k="pin-${r.id}" title="${r.pin ? 'Desafixar' : 'Fixar'}">✦</button></div>
        <p>${esc(r.desc)}</p>
        ${!r.done && r.pct > 0 ? `<div class="ach-bar"><i style="width:${r.pct}%"></i></div>` : ''}
        <div class="ach-meta"><span>#${r.id} · ${esc(r.t.label)}</span>${r.done ? `<span class="done">Feita ${r.at > 1 ? relDate(new Date(r.at * 1000).toISOString()) : ''}</span>` : `<span>${r.pct > 0 ? `${r.pct}%` : 'Falta'}</span>`}</div>
      </div>
    </div>`).join('') : '<div class="empty" style="grid-column:1/-1"><p>Nada com esse filtro.</p></div>';
}

// ===========================================================================
// BACKUPS
// ===========================================================================
const REASONS = {
  PRE_PLAY: 'Antes de jogar', PRE_SWITCH: 'Antes de trocar', PRE_SYNC: 'Antes de sincronizar', MANUAL: 'Feito por você',
  POST_SESSION: 'Depois da sessão', PRE_DELETE: 'Antes de excluir', PRE_RESTORE: 'Antes de restaurar', PRE_JUNCTION: 'Antes de virar link'
};

function renderBackups() {
  const list = S.backups || [];
  const total = list.reduce((s, b) => s + (b.totalBytes || 0), 0);
  $('backupsSummary').textContent = list.length
    ? `${list.length} backups, ${bytes(total)}. Os automáticos guardam os ${S.config.maxAutoBackups} mais novos.`
    : 'Feitos sozinhos antes de cada troca, e quando você pedir.';
  if (!list.length) {
    $('backupsList').innerHTML = '<div class="empty"><h3>Nenhum backup ainda</h3><p>O primeiro aparece sozinho na próxima vez que você jogar ou trocar de perfil.</p></div>';
    return;
  }
  let html = '', lastDay = '';
  for (const b of list) {
    const d = new Date(b.createdAt);
    const k = dayKey(d);
    if (k !== lastDay) { html += `<div class="day">${esc(dayLabel(d))}</div>`; lastDay = k; }
    const color = profileById(b.profileId)?.color || '#6b6879';
    html += `
      <div class="brow" style="--c:${esc(color)}">
        <time>${hhmm(d)}</time><i></i>
        <div><b>${esc(b.profileName || 'Pasta do jogo')}</b><small>${esc(REASONS[b.reason] || b.reason || 'Backup')} · ${b.fileCount} arquivo(s) · ${esc(b.formattedSize)}${b.note ? ` · ${esc(b.note)}` : ''}</small></div>
        <div class="acts">
          <button class="link" data-restore="${esc(b.id)}" data-k="br-${esc(b.id)}">${icon('restore')}Restaurar</button>
          <button class="link danger" data-del-backup="${esc(b.id)}" data-k="bx-${esc(b.id)}">Apagar</button>
        </div>
        <span></span>
      </div>`;
  }
  $('backupsList').innerHTML = html;
}

function openRestore(id) {
  const b = (S.backups || []).find((x) => x.id === id);
  if (!b) return;
  restoreBackup = b;
  $('rmText').textContent = `Backup de "${b.profileName}" de ${relDate(b.createdAt)} (${b.fileCount} arquivo(s), ${b.formattedSize}). Antes de restaurar eu guardo o estado atual.`;
  const has = profiles().some((p) => p.id === b.profileId);
  const opts = [];
  if (has) opts.push({ id: 'original_profile', label: `No perfil "${b.profileName}"`, d: 'Troca os arquivos do perfil por estes.' });
  opts.push({ id: 'new_profile', label: 'Como um perfil novo', d: 'Não mexe em nenhum perfil que já existe.' });
  if (S.gameSaveStatus?.configured) opts.push({ id: 'game_dir', label: 'Direto na pasta do jogo', d: 'Põe os arquivos na pasta de saves da build ativa.' });
  $('rmOptions').innerHTML = opts.map((o, i) => `<label class="choice-item"><input type="radio" name="rmOpt" value="${o.id}" ${i === 0 ? 'checked' : ''}/><div><b>${esc(o.label)}</b><span>${esc(o.d)}</span></div></label>`).join('');
  $('rmName').value = `${b.profileName} (restaurado)`;
  const sync = () => $('rmNameField').classList.toggle('hidden', document.querySelector('input[name="rmOpt"]:checked')?.value !== 'new_profile');
  $('rmOptions').onchange = sync;
  sync();
  openModal('restoreModal');
}

// ===========================================================================
// AJUSTES
// ===========================================================================
function renderSettings() {
  const c = S.config;
  document.querySelectorAll('input[name="switchMode"]').forEach((r) => { r.checked = r.value === c.switchMode; });
  $('setAutoBackup').checked = Boolean(c.autoBackupBeforePlay);
  if (document.activeElement !== $('setMaxBackups')) $('setMaxBackups').value = c.maxAutoBackups;
  $('setAds').checked = !c.disableAds;
  if (document.activeElement !== $('setDeckRes')) $('setDeckRes').value = c.steamDeckResolution || '1280x800';
  $('setDeckMode').value = c.steamDeckUpscalerMode ?? 'balanced';
  $('dataPath').textContent = S.dataDir;
  $('ticker').classList.toggle('hidden', Boolean(c.disableAds));
}

// --- Nuvem (Ludusavi) ---
let cloudTimer = null;
function cloudText(cl) {
  if (!cl.ludusaviFound) return 'Ludusavi não encontrado';
  if (!cl.remoteConfigured) return 'O Ludusavi ainda não tem nuvem configurada';
  if (cl.running) return 'Enviando…';
  const last = cl.last;
  if (!last) return 'Nada enviado ainda';
  const o = last.outcome || {};
  switch (o.kind) {
    case 'uploaded': return `Enviado ${relDate(last.at)}`;
    case 'noChanges': return `Nada novo desde o último envio (${relDate(last.at)})`;
    case 'uploadFailed': return `Falhou: ${o.message}`;
    case 'conflict': return 'Conflito na nuvem: abra o Ludusavi';
    case 'gameUnknown': return 'YAGL não cadastrado no Ludusavi';
    case 'noRemote': return 'O Ludusavi ainda não tem nuvem configurada';
    default: return `Falhou: ${o.message || 'erro desconhecido'}`;
  }
}
async function loadCloud() {
  const r = await api('/api/cloud/status', { quiet: true });
  if (!r?.cloud) return;
  $('setCloud').checked = Boolean(r.cloud.enabled);
  $('cloudStatus').textContent = cloudText(r.cloud);
  $('btnCloudUpload').disabled = !r.cloud.ludusaviFound || r.cloud.running;
  $('btnCloudOpen').disabled = !r.cloud.ludusaviFound;
}
function watchCloud(on) {
  clearInterval(cloudTimer);
  cloudTimer = on ? setInterval(() => { if (currentTab === 'settings' && !document.hidden) loadCloud(); }, 5000) : null;
  if (on) loadCloud();
}

async function loadLogs() {
  const r = await api('/api/logs?limit=200', { quiet: true });
  logsCache = r?.logs || [];
  renderLogs();
}
function renderLogs() {
  const f = $('logFilter').value;
  const list = f === 'ALL' ? logsCache : logsCache.filter((l) => l.level === f);
  $('logsList').innerHTML = list.length ? list.map((l) => {
    const d = new Date(l.timestamp || l.time || l.ts || Date.now());
    return `<div class="log"><time>${esc(relDate(d.toISOString()))}</time><b class="lv ${esc(l.level)}">${esc(l.level)}</b><span>${esc(l.message)}</span></div>`;
  }).join('') : '<div class="log"><span>Nada aqui.</span></div>';
}

// ===========================================================================
// Vice Network (a faixa de anúncios)
// ===========================================================================
function renderTicker() {
  const order = [...PARODY_ADS.keys()].sort(() => Math.random() - 0.5);
  const run = `<span>${order.map((i) => `<button data-ad="${i}" tabindex="-1" style="--ad:${PARODY_ADS[i].accent2}"><b>${esc(PARODY_ADS[i].brand)}</b>${esc(PARODY_ADS[i].slogan)}</button>`).join('')}</span>`;
  $('tickerTrack').innerHTML = run + run.replace('<span>', '<span aria-hidden="true">');
}

// ===========================================================================
// Eventos
// ===========================================================================
function wire() {
  document.querySelectorAll('.tab[data-tab]').forEach((t) => t.addEventListener('click', () => switchTab(t.dataset.tab)));
  window.addEventListener('resize', moveInk);
  document.querySelectorAll('[data-close-modal]').forEach((b) => b.addEventListener('click', () => closeModal(b.dataset.closeModal)));
  $('btnPeek').addEventListener('click', () => peek(true));
  $('peekPrev').addEventListener('click', () => showPhoto(photoIdx - 1));
  $('peekNext').addEventListener('click', () => showPhoto(photoIdx + 1));
  $('peekClose').addEventListener('click', () => peek(false));
  $('stagePhotos').addEventListener('click', () => peek(false));
  window.addEventListener('resize', () => $('stagePhotos').querySelectorAll('img:not(.fill)').forEach((im) => { if (im.naturalWidth) fillAround(im); }));
  document.addEventListener('keydown', (e) => {
    if (peeking() && e.key !== 'F11') {
      if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') showPhoto(photoIdx + (e.key === 'ArrowLeft' ? -1 : 1));
      else peek(false);
      e.preventDefault();
      return;
    }
    if (e.key === 'Escape') {
      const open = [...document.querySelectorAll('.modal-backdrop:not(.hidden)')].pop();
      if (open) closeModal(open.id);
      else if (buildMenuOpen()) { openBuildMenu(false); $('buildPickBtn').focus(); }
      else if (!$('launching').classList.contains('hidden')) $('launching').classList.add('hidden');
    }
    if (e.key === 'F11') {
      e.preventDefault();
      fetch('/api/window/fullscreen', { method: 'POST' }).catch(() => {});
    }
    if (e.ctrlKey && /^[1-6]$/.test(e.key)) {
      const tabs = [...document.querySelectorAll('.tab[data-tab]')];
      tabs[Number(e.key) - 1]?.click();
    }
  });

  // Jogar
  $('btnPlay').addEventListener('click', () => selectedProfileId && runProfile('play', selectedProfileId));
  $('btnApplyOnly').addEventListener('click', () => selectedProfileId && runProfile('switch', selectedProfileId));
  $('btnCloseGame').addEventListener('click', closeGame);
  $('statAch').addEventListener('click', () => { achProfileId = selectedProfileId; achData = null; switchTab('achievements'); });
  $('rowMods').addEventListener('click', () => { modsProfileId = selectedProfileId; switchTab('mods'); renderMods(); });
  $('buildPickBtn').addEventListener('click', () => (builds().length ? openBuildMenu(!buildMenuOpen()) : switchTab('builds')));
  $('buildPickMenu').addEventListener('click', (e) => {
    const b = e.target.closest('[data-build-pick]');
    if (!b) return;
    openBuildMenu(false);
    useBuild(b.dataset.buildPick);
  });
  document.addEventListener('mousedown', (e) => { if (buildMenuOpen() && !e.target.closest('#buildPick')) openBuildMenu(false); });
  $('tglDeck').addEventListener('change', async (e) => {
    const on = e.target.checked;
    if (await api('/api/settings', { method: 'POST', body: { steamDeck: on } })) toast(on ? 'Steam Deck ligado' : 'Steam Deck desligado', !on ? 'O Jogar volta a resolução de antes.' : deckLabel() ? `O Jogar abre em ${deckLabel()}.` : 'Não sei mudar a resolução desta build: ela abre como está.');
  });
  $('tglAch').addEventListener('change', async (e) => {
    const p = selectedProfile();
    if (p) await api(`/api/profiles/${encodeURIComponent(p.id)}`, { method: 'PUT', body: { disableAchievements: !e.target.checked } });
  });
  $('tglTk').addEventListener('change', async (e) => {
    const p = selectedProfile();
    if (p) await api(`/api/profiles/${encodeURIComponent(p.id)}`, { method: 'PUT', body: { disableTrueKeys: !e.target.checked } });
  });
  $('profileShelf').addEventListener('click', (e) => {
    const more = e.target.closest('[data-profile-menu]');
    if (more) { e.stopPropagation(); profileMenu(more.dataset.profileMenu); return; }
    if (e.target.closest('#tileNewProfile')) { openProfileModal(); return; }
    const t = e.target.closest('[data-profile-id]');
    if (t) selectProfile(t.dataset.profileId);
  });
  $('profileShelf').addEventListener('keydown', (e) => {
    const t = e.target.closest('[data-profile-id]');
    if (t && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); selectProfile(t.dataset.profileId); }
  });
  $('profileShelf').addEventListener('dblclick', (e) => {
    const t = e.target.closest('[data-profile-id]');
    if (t && !e.target.closest('[data-profile-menu]')) runProfile('play', t.dataset.profileId);
  });
  $('profileShelf').addEventListener('contextmenu', (e) => {
    const t = e.target.closest('[data-profile-id]');
    if (t) { e.preventDefault(); profileMenu(t.dataset.profileId); }
  });
  ['btnNewProfile', 'btnEmptyNewProfile'].forEach((id) => $(id).addEventListener('click', () => openProfileModal()));
  ['btnImportZip', 'btnEmptyImport'].forEach((id) => $(id).addEventListener('click', importZip));

  // Perfil (janela)
  $('pmColors').addEventListener('click', (e) => { const s = e.target.closest('.swatch'); if (!s) return; $('pmColors').querySelectorAll('.swatch').forEach((x) => x.classList.toggle('active', x === s)); });
  document.querySelectorAll('input[name="pmSourceMode"]').forEach((r) => r.addEventListener('change', () => $('pmDirField').classList.toggle('hidden', r.value !== 'import' || !r.checked)));
  $('pmPickDir').addEventListener('click', async () => {
    const r = await api('/api/pick-folder', { method: 'POST', body: { title: 'Pasta do save', initialDir: $('pmDir').value || S.config.gameSaveDir || '' } });
    if (r?.path) { $('pmDir').value = r.path; previewDir(r.path); }
  });
  $('pmDir').addEventListener('change', () => previewDir($('pmDir').value.trim()));
  $('pmRenameFolderBtn').addEventListener('click', () => {
    const id = $('pmId').value;
    if (!id) return;
    closeModal('profileModal');
    openRenameFolderModal('profile', id);
  });
  $('profileForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const id = $('pmId').value;
    const h = Math.max(0, Math.floor(Number($('pmHours').value) || 0));
    const m = Math.max(0, Math.min(59, Math.floor(Number($('pmMins').value) || 0)));
    const body = { name: $('pmName').value.trim(), description: $('pmDesc').value.trim(), color: pickedColor('pmColors', COLORS[0]) };
    if (id) {
      if (String(h) !== $('pmHours').dataset.init || String(m) !== $('pmMins').dataset.init) body.playtimeSeconds = h * 3600 + m * 60;
      if (await api(`/api/profiles/${encodeURIComponent(id)}`, { method: 'PUT', body, busy: 'Salvando…' })) { closeModal('profileModal'); toast('Perfil salvo'); }
      return;
    }
    const mode = document.querySelector('input[name="pmSourceMode"]:checked').value;
    const r = await api('/api/profiles', { method: 'POST', body: { ...body, sourceMode: mode, sourceDir: $('pmDir').value.trim(), playtimeSeconds: h * 3600 + m * 60 }, busy: 'Copiando o save…' });
    if (r) { closeModal('profileModal'); selectProfile(r.profile.id); toast(`"${r.profile.name}" criado`, `${r.copiedFiles} arquivo(s), ${r.formattedSize}.`); }
  });

  // Mods
  $('modsProfileChips').addEventListener('click', (e) => { const c = e.target.closest('[data-mods-profile]'); if (c) { modsProfileId = c.dataset.modsProfile; renderMods(); } });
  $('modsList').addEventListener('change', (e) => { const t = e.target.closest('[data-mod-toggle]'); if (t) toggleMod(t.dataset.modToggle, t.checked); });
  $('modsList').addEventListener('click', (e) => {
    if (e.target.closest('#btnEmptyScan')) { scanMods({}, 'Mods nas suas builds'); return; }
    if (e.target.closest('#btnEmptyAdd')) { openAddModal(); return; }
    if (e.target.closest('[data-mod-toggle]') || modVersionClick(e)) return;
    const row = e.target.closest('[data-mod-id]');
    if (row) openModModal(row.dataset.modId);
  });
  $('btnModUpdates').addEventListener('click', () => { if (catOpen()) loadCatalog(); scanBuildsQuietly(); checkModUpdates(true); });
  $('modsLooseList').addEventListener('click', (e) => {
    if (modVersionClick(e)) return;
    const b = e.target.closest('[data-mod-add]');
    if (b) scanMods({}, 'Cadastrar mod', [b.dataset.modAdd]);
  });
  $('btnLooseAll').addEventListener('click', () => scanMods({}, 'Cadastrar mods', looseMods().map((c) => c.key)));
  $('btnAddMod').addEventListener('click', openAddModal);
  $('modsSeg').addEventListener('click', (e) => { const b = e.target.closest('[data-mods-view]'); if (b) showModsView(b.dataset.modsView); });
  $('modsCatalog').addEventListener('click', (e) => {
    const b = e.target.closest('button');
    if (!b || modVersionClick(e)) return;
    if (b.dataset.catSource !== undefined) { catSource = b.dataset.catSource; catShown = 60; renderCatalog(); }
    else if (b.dataset.catPages) openPages(cat.items.find((i) => i.page === b.dataset.catPages));
    else if (b.dataset.catOpen) openPage(b.dataset.catOpen);
    else if (b.dataset.catAdd) addFromRepo(b.dataset.catAdd);
  });
  $('catSearch').addEventListener('input', () => { catShown = 60; renderCatalog(); });
  $('catSort').addEventListener('change', () => { catShown = 60; renderCatalog(); });
  $('btnCatMore').addEventListener('click', () => { catShown += 60; renderCatalog(); });
  $('btnCatSources').addEventListener('click', () => { renderSources(); openModal('sourcesModal'); });
  $('srcForm').addEventListener('submit', (e) => { e.preventDefault(); if ($('srcUrl').value.trim()) addSource($('srcUrl').value); });
  $('srcList').addEventListener('change', (e) => { const id = e.target.dataset.srcOn; if (id) changeSource({ do: 'enable', id, enabled: e.target.checked }); });
  $('srcList').addEventListener('click', (e) => {
    const b = e.target.closest('[data-src-remove]');
    if (b) changeSource({ do: 'remove', id: b.dataset.srcRemove });
  });
  $('btnSrcRestore').addEventListener('click', () => changeSource({ do: 'restore' }));
  $('addRepoForm').addEventListener('submit', (e) => { e.preventDefault(); const r = $('addRepo').value.trim(); if (r) addFromRepo(r); });
  $('smList').addEventListener('change', (e) => {
    const d = e.target.dataset;
    if (d.scan) scanData[Number(d.scan)].on = e.target.checked;
    else if (d.scanPick) scanData[Number(d.scanPick)].pick = Number(e.target.value);
    else return;
    renderScan();
  });
  $('smList').addEventListener('input', (e) => { const i = e.target.dataset.scanRepo; if (i) scanData[Number(i)].repo = e.target.value.trim(); });
  $('smList').addEventListener('click', (e) => {
    const chip = e.target.closest('[data-build-chip]');
    if (!chip) return;
    const c = scanData[Number(chip.closest('[data-scan-builds]').dataset.scanBuilds)];
    c.builds = flipBuild(c.builds, chip.dataset.buildChip);
    renderScan();
  });
  $('notices').addEventListener('click', (e) => {
    const d = e.target.closest('button')?.dataset;
    if (!d) return;
    if (d.noticeClose) { noticesClosed.add(d.noticeClose); renderNotices(); }
    else if (d.noticeGo === 'mods') updateMods(freshMods());
    else if (d.noticeGo === 'app') installAppUpdate();
    else if (d.noticeGo === 'builds') { const [u, more] = freshBuilds(); if (u && !more) openRepoPage(u.repo); else switchTab('builds'); }
    else if (d.noticeGo === 'limit') checkAppUpdate(true).then(() => checkModUpdates(true)).then(() => checkBuildUpdates(true));
    else if (d.noticeMore === 'mods') switchTab('mods');
    else if (d.noticeMore === 'builds') switchTab('builds');
    else if (d.noticeMore === 'app') api('/api/app-update/open', { method: 'POST', body: {} });
  });
  $('btnAppUpdate').addEventListener('click', installAppUpdate);
  $('btnAppCheck').addEventListener('click', () => checkAppUpdate(true));
  $('btnAppPage').addEventListener('click', () => api('/api/app-update/open', { method: 'POST', body: {} }));
  $('btnModsAllOn').addEventListener('click', () => setAllMods(true));
  $('btnModsAllOff').addEventListener('click', () => setAllMods(false));
  $('smImport').addEventListener('click', importScanned);
  $('modForm').addEventListener('submit', (e) => { e.preventDefault(); saveMod(); });
  $('modForm').addEventListener('click', (e) => {
    const p = e.target.closest('[data-profile-chip]');
    const b = e.target.closest('[data-build-chip]');
    if (p) editing.on[p.dataset.profileChip] = !editing.on[p.dataset.profileChip];
    else if (b) editing.builds = flipBuild(editing.builds, b.dataset.buildChip);
    else return;
    renderModChips();
  });
  $('mmPage').addEventListener('click', () => api('/api/mod-updates/open', { method: 'POST', body: { repo: $('mmRepo').value.trim() } }));
  $('mmOpenFolder').addEventListener('click', () => api(`/api/mods/${encodeURIComponent($('mmId').value)}/open`, { method: 'POST', body: { what: 'folder' } }));
  $('mmOpenConfig').addEventListener('click', () => api(`/api/mods/${encodeURIComponent($('mmId').value)}/open`, { method: 'POST', body: { what: 'config' } }));
  $('mmDelete').addEventListener('click', () => {
    const m = mods().find((x) => x.id === $('mmId').value);
    if (!m) return;
    closeModal('modModal');
    openConfirm({
      title: `Tirar "${m.name}" da biblioteca?`,
      text: 'Ele sai de todas as builds (só a DLL/ASI; as configs ficam) e os arquivos da biblioteca vão pra mods\\.antigos. Nada é apagado de vez.',
      okLabel: 'Tirar', danger: true
    }, async () => {
      const r = await api(`/api/mods/${encodeURIComponent(m.id)}`, { method: 'DELETE', busy: 'Tirando…' });
      if (r) { scanBuildsQuietly(); toast(`"${m.name}" saiu`, r.removed.builds ? `Saiu de ${r.removed.builds} build(s).` : ''); }
    });
  });

  // Builds
  $('btnNewBuild').addEventListener('click', () => openBuildModal());
  $('btnBuildUpdates').addEventListener('click', () => checkBuildUpdates(true));
  $('btnRestoreBuildZip').addEventListener('click', () => openRestoreBuildModal(true));
  $('buildsGrid').addEventListener('click', async (e) => {
    if (e.target.closest('#btnEmptyBuild')) { openBuildModal(); return; }
    if (e.target.closest('#btnEmptyRestoreBuild')) { openRestoreBuildModal(true); return; }
    const a = e.target.closest('[data-build-act]');
    if (!a) return;
    const b = builds().find((x) => x.id === a.dataset.id);
    if (!b) return;
    const act = a.dataset.buildAct;
    if (act === 'use') useBuild(b.id);
    if (act === 'page') openRepoPage((buildUpdates || []).find((u) => u.launcherId === b.id)?.repo || b.repo);
    if (act === 'edit') openBuildModal(b.id);
    if (act === 'open') api('/api/open-explorer', { method: 'POST', body: { path: b.launcherDir } });
    if (act === 'clone') openCloneBuildModal(b.id);
    if (act === 'rename-folder') openRenameFolderModal('launcher', b.id);
    if (act === 'delete') openDeleteBuildModal(b.id);
  });
  $('bmColors').addEventListener('click', (e) => { const s = e.target.closest('.swatch'); if (!s) return; $('bmColors').querySelectorAll('.swatch').forEach((x) => x.classList.toggle('active', x === s)); });
  $('bmPickDir').addEventListener('click', async () => {
    const r = await api('/api/pick-folder', { method: 'POST', body: { title: 'Pasta da build', initialDir: $('bmDir').value } });
    if (!r?.path) return;
    $('bmDir').value = r.path;
    const exes = await fillExeSelect(r.path, '');
    if (exes?.length && !$('bmExe').value) { $('bmExe').value = exes[0].relPath; $('bmExeSelect').value = exes[0].relPath; }
    if (!$('bmName').value) $('bmName').value = r.path.split(/[\\/]/).pop();
  });
  $('bmExeSelect').addEventListener('change', (e) => { if (e.target.value) $('bmExe').value = e.target.value; });
  $('bmPickExe').addEventListener('click', async () => {
    const r = await api('/api/pick-file', { method: 'POST', body: { title: 'O que abrir no Jogar', initialDir: $('bmDir').value } });
    if (r?.path) { $('bmExe').value = r.path; if (!$('bmDir').value) $('bmDir').value = r.path.replace(/[\\/][^\\/]+$/, ''); }
  });
  $('bmPickSave').addEventListener('click', async () => {
    const r = await api('/api/pick-folder', { method: 'POST', body: { title: 'Pasta de saves desta build', initialDir: $('bmSaveDir').value || $('bmDir').value } });
    if (r?.path) $('bmSaveDir').value = r.path;
  });
  $('bmRenameFolderBtn').addEventListener('click', () => {
    const id = $('bmId').value;
    if (!id) return;
    closeModal('buildModal');
    openRenameFolderModal('launcher', id);
  });

  // Clonar Build (modal)
  $('cbName').addEventListener('input', () => scheduleCloneBuildCheck(false));
  $('cbFolderName').addEventListener('input', () => scheduleCloneBuildCheck(false));
  ['cbDupFolder', 'cbIncMods', 'cbIncData', 'cbIncLogs'].forEach((id) =>
    $(id).addEventListener('change', () => scheduleCloneBuildCheck(true))
  );
  $('cloneBuildForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const id = $('cbId').value;
    const dup = $('cbDupFolder').checked;
    const r = await api(`/api/launchers/${encodeURIComponent(id)}/duplicate`, {
      method: 'POST',
      body: {
        name: $('cbName').value.trim(),
        duplicateFolder: dup,
        folderName: $('cbFolderName').value.trim(),
        includeMods: $('cbIncMods').checked,
        includeData: $('cbIncData').checked,
        includeLogs: $('cbIncLogs').checked
      },
      busy: dup ? 'Duplicando pasta da build (pode levar alguns segundos)…' : 'Clonando build…'
    });
    if (r) {
      closeModal('cloneBuildModal');
      const detail = r.duplicatedFolder
        ? `"${r.launcher.name}" em ${r.destDir} (${r.copiedFiles} arquivo(s), ${r.formattedSize}).`
        : `"${r.launcher.name}" (mesma pasta).`;
      toast('Build clonada', detail);
    }
  });

  // Renomear Pasta (modal)
  $('rfNewName').addEventListener('input', () => scheduleRenameFolderCheck(false));
  $('rfSuggestBtn').addEventListener('click', () => {
    const v = $('rfSuggestBtn').dataset.val;
    if (!v) return;
    $('rfNewName').value = v;
    scheduleRenameFolderCheck(true);
  });
  $('renameFolderForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const kind = $('rfKind').value;
    const id = $('rfId').value;
    const folderName = $('rfNewName').value.trim();
    const url = kind === 'profile'
      ? `/api/profiles/${encodeURIComponent(id)}/rename-folder`
      : `/api/launchers/${encodeURIComponent(id)}/rename-folder`;
    const r = await api(url, {
      method: 'POST',
      body: { folderName },
      busy: 'Renomeando pasta e atualizando vínculos…'
    });
    if (r) {
      closeModal('renameFolderModal');
      if (kind === 'profile') {
        if (selectedProfileId === id) selectedProfileId = r.newId;
        if (modsProfileId === id) modsProfileId = r.newId;
        if (achProfileId === id) achProfileId = r.newId;
        renderAll();
        const extra = [];
        if ((r.relinkedJunctions || []).length) extra.push(`${r.relinkedJunctions.length} link(s) reapontado(s)`);
        if (r.updatedBackups) extra.push(`${r.updatedBackups} backup(s) atualizado(s)`);
        toast('Pasta do perfil renomeada', `Agora é "${r.newId}"${extra.length ? ' · ' + extra.join(', ') : ''}.`);
      } else {
        const n = (r.updatedLaunchers || []).length;
        toast('Pasta da build renomeada', `${r.newPath}${n > 1 ? ` (${n} builds atualizadas)` : ''}.`);
      }
    }
  });

  // Excluir Build (modal)
  ['dbDelFolder', 'dbDelSaves', 'dbDelAch', 'dbBackup'].forEach((id) =>
    $(id).addEventListener('change', () => runDeleteBuildCheck())
  );
  $('deleteBuildForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const id = $('dbId').value;
    const backup = $('dbBackup').checked;
    const delDisk = $('dbDelFolder').checked || $('dbDelSaves').checked || $('dbDelAch').checked;
    const r = await api(`/api/launchers/${encodeURIComponent(id)}/delete`, {
      method: 'POST',
      body: {
        deleteFolder: $('dbDelFolder').checked,
        deleteSaves: $('dbDelSaves').checked,
        deleteAchievements: $('dbDelAch').checked,
        createBackup: backup
      },
      busy: backup ? 'Compactando backup .zip e excluindo…' : (delDisk ? 'Excluindo build e arquivos…' : 'Removendo build…')
    });
    if (r) {
      closeModal('deleteBuildModal');
      if (r.backupZipPath) {
        lastDeletedBackupZip = r.backupZipPath;
        lastDeletedBackupDir = r.backupZipDir || r.backupZipPath.replace(/[\\/][^\\/]+$/, '');
        const removedParts = ['entrada do YAGL'];
        if (r.deletedFolder) removedParts.push('pasta no disco');
        if (r.deletedSaves) removedParts.push('saves/link');
        if (r.deletedAchievements) removedParts.push('conquistas/link');
        $('dbdSummary').textContent = `"${r.deletedLauncher.name}" foi removida (${removedParts.join(', ')}). O backup .zip foi salvo com segurança:`;
        $('dbdFacts').innerHTML = [
          ['Arquivo .zip', r.backupZipPath],
          ['Tamanho', r.formattedBackupSize || '—']
        ].map(([k, v]) => `<span>${esc(k)}</span><code>${esc(v)}</code>`).join('');
        openModal('deleteBuildDoneModal');
      } else {
        toast('Build excluída', r.deletedFolder ? `"${r.deletedLauncher.name}" e pasta removidas.` : `"${r.deletedLauncher.name}" tirada da lista.`);
      }
    }
  });
  $('dbdOpenDir').addEventListener('click', () => {
    if (lastDeletedBackupDir) api('/api/open-explorer', { method: 'POST', body: { path: lastDeletedBackupDir } });
  });
  $('dbdCopyPath').addEventListener('click', () => {
    if (lastDeletedBackupZip) {
      navigator.clipboard?.writeText(lastDeletedBackupZip);
      toast('Caminho copiado', lastDeletedBackupZip);
    }
  });

  // Restaurar Build de .zip (modal)
  $('rbPickZip').addEventListener('click', async () => {
    const r = await api('/api/launchers/restore-zip/pick', { method: 'POST', body: {}, quiet: true });
    if (r && !r.cancelled && r.zipPath) {
      $('rbZipPath').value = r.zipPath;
      await checkRestoreBuildZip(true);
    }
  });
  $('rbZipPath').addEventListener('change', () => checkRestoreBuildZip(true));
  $('rbName').addEventListener('input', () => scheduleRestoreBuildCheck(false));
  $('rbDir').addEventListener('input', () => scheduleRestoreBuildCheck(false));
  $('rbPickDir').addEventListener('click', async () => {
    const r = await api('/api/pick-folder', { method: 'POST', body: { title: 'Pasta pai ou destino da restauração', initialDir: $('rbDir').value } });
    if (r?.path) { $('rbDir').value = r.path; scheduleRestoreBuildCheck(true); }
  });
  ['rbRestoreFolder', 'rbRestoreSaves'].forEach((id) =>
    $(id).addEventListener('change', () => scheduleRestoreBuildCheck(true))
  );
  $('restoreBuildForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const r = await api('/api/launchers/restore-zip', {
      method: 'POST',
      body: {
        zipPath: $('rbZipPath').value.trim(),
        name: $('rbName').value.trim(),
        destDir: $('rbDir').value.trim(),
        restoreFolder: $('rbRestoreFolder').checked,
        restoreSaves: $('rbRestoreSaves').checked,
        selectAfterRestore: true
      },
      busy: 'Extraindo .zip e restaurando build…'
    });
    if (r) {
      closeModal('restoreBuildModal');
      toast('Build restaurada', `"${r.launcher.name}" pronta${r.restoredFolder ? ` em ${r.destDir}` : ''}.`);
    }
  });
  $('buildForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const id = $('bmId').value;
    const old = builds().find((x) => x.id === id);
    const body = {
      name: $('bmName').value.trim(), description: $('bmDesc').value.trim(), color: pickedColor('bmColors', COLORS[1]),
      launcherDir: $('bmDir').value.trim(), launcherExe: $('bmExe').value.trim(), launcherArgs: $('bmArgs').value.trim(),
      gameSaveDir: $('bmSaveDir').value.trim(),
      launchMode: $('bmLaunchMode').value,
      // Sem mexer no campo, vale o que a build informa.
      ...($('bmRepo').value.trim() !== $('bmRepo').dataset.init ? { repo: $('bmRepo').value.trim() } : {}),
      disableTrueKeys: Boolean(old?.disableTrueKeys), disableAchievements: Boolean(old?.disableAchievements)
    };
    const r = id
      ? await api(`/api/launchers/${encodeURIComponent(id)}`, { method: 'PUT', body, busy: 'Salvando…' })
      : await api('/api/launchers', { method: 'POST', body: { ...body, selectAfterCreate: true }, busy: 'Conferindo e salvando…' });
    if (r) { closeModal('buildModal'); checkBuildUpdates(false); toast(id ? 'Build salva' : `"${r.launcher.name}" cadastrada`, id ? '' : 'Já é a build em uso.'); }
  });

  // Conquistas
  $('achProfileChips').addEventListener('click', (e) => { const c = e.target.closest('[data-ach-profile]'); if (c) { achProfileId = c.dataset.achProfile; renderAchChips(); loadAch(); } });
  $('achFilters').addEventListener('click', (e) => { const b = e.target.closest('[data-ach-filter]'); if (b) { achFilter = b.dataset.achFilter; renderAch(); } });
  $('achSearch').addEventListener('input', (e) => { achSearch = e.target.value; renderAch(); });
  $('achSort').addEventListener('change', (e) => { achSort = e.target.value; renderAch(); });
  $('btnAchLang').addEventListener('click', () => { achLang = achLang === 'pt' ? 'en' : 'pt'; localStorage.setItem('yagl_ach_lang', achLang); renderAchChips(); renderAch(); });
  $('btnAchRefresh').addEventListener('click', async () => { await refresh(); await loadAch(); toast('Conquistas atualizadas'); });
  $('achList').addEventListener('click', async (e) => {
    const b = e.target.closest('[data-ach-pin]');
    if (!b || !achProfileId) return;
    const r = await api(`/api/profiles/${encodeURIComponent(achProfileId)}/achievements/pin`, { method: 'POST', body: { id: Number(b.dataset.achPin) } });
    if (r && achData) { achData.pinnedIds = r.pinnedIds || []; renderAch(); }
  });

  // Backups
  $('btnBackupProfile').addEventListener('click', () => selectedProfileId ? backupProfile(selectedProfileId) : toast('Escolha um perfil primeiro', '', 'warn'));
  $('btnBackupGameDir').addEventListener('click', async () => {
    const r = await api('/api/backups', { method: 'POST', body: { target: 'game_dir' }, busy: 'Copiando a pasta do jogo…' });
    if (r) toast('Backup da pasta do jogo feito', `${r.backup.fileCount} arquivo(s).`);
  });
  $('btnSyncSession').addEventListener('click', syncSession);
  $('backupsList').addEventListener('click', (e) => {
    const r = e.target.closest('[data-restore]');
    if (r) { openRestore(r.dataset.restore); return; }
    const d = e.target.closest('[data-del-backup]');
    if (d) openConfirm({ title: 'Apagar este backup?', text: 'Só este. Os outros ficam.', okLabel: 'Apagar', danger: true }, async () => {
      if (await api(`/api/backups/${encodeURIComponent(d.dataset.delBackup)}`, { method: 'DELETE' })) toast('Backup apagado');
    });
  });
  $('rmOk').addEventListener('click', async () => {
    if (!restoreBackup) return;
    const targetMode = document.querySelector('input[name="rmOpt"]:checked')?.value;
    const id = restoreBackup.id;
    restoreBackup = null;
    closeModal('restoreModal');
    if (await api(`/api/backups/${encodeURIComponent(id)}/restore`, { method: 'POST', body: { targetMode, newProfileName: $('rmName').value.trim() }, busy: 'Guardando o atual e restaurando…' })) toast('Restaurado', 'O estado de antes também ficou guardado.');
  });

  // Confirmação
  $('cmOk').addEventListener('click', () => {
    const choice = document.querySelector('input[name="cmOpt"]:checked')?.value;
    const name = $('cmName').value.trim();
    const cb = confirmCb;
    confirmCb = null;
    closeModal('confirmModal');
    if (cb) cb(choice, name);
  });
  $('emCopy').addEventListener('click', async () => {
    try { await navigator.clipboard.writeText(JSON.stringify(lastErr, null, 2)); toast('Copiado'); } catch { toast('Não consegui copiar', 'Selecione o texto em Detalhes.', 'warn'); }
  });

  // Ajustes
  document.querySelectorAll('input[name="switchMode"]').forEach((r) => r.addEventListener('change', async () => {
    if (r.checked && await api('/api/settings', { method: 'POST', body: { switchMode: r.value }, busy: 'Salvando…' })) toast(r.value === 'junction' ? 'Troca por link' : 'Troca por cópia');
  }));
  $('setAutoBackup').addEventListener('change', (e) => api('/api/settings', { method: 'POST', body: { autoBackupBeforePlay: e.target.checked } }));
  $('setMaxBackups').addEventListener('change', (e) => api('/api/settings', { method: 'POST', body: { maxAutoBackups: Math.max(1, Number(e.target.value) || 25) } }));
  $('setAds').addEventListener('change', (e) => api('/api/settings', { method: 'POST', body: { disableAds: !e.target.checked } }));
  $('setCloud').addEventListener('change', async (e) => {
    if (await api('/api/settings', { method: 'POST', body: { cloudSyncEnabled: e.target.checked } })) toast('Nuvem', e.target.checked ? 'Os perfis sobem quando o jogo fecha' : 'Envio automático desligado');
    loadCloud();
  });
  $('btnCloudUpload').addEventListener('click', async () => {
    const r = await api('/api/cloud/upload', { method: 'POST' });
    if (r?.busy) toast('Nuvem', 'Já tem um envio em andamento');
    else if (r?.started) toast('Nuvem', 'Enviando… o status aparece aqui embaixo');
    loadCloud();
  });
  $('btnCloudOpen').addEventListener('click', () => api('/api/cloud/open-ludusavi', { method: 'POST' }));
  $('setDeckRes').addEventListener('change', async (e) => {
    const v = e.target.value.trim() || '1280x800';
    if (await api('/api/settings', { method: 'POST', body: { steamDeckResolution: v } })) toast('Steam Deck', `Resolução: ${S.config.steamDeckResolution}`);
    else e.target.value = S.config.steamDeckResolution || '1280x800';
  });
  $('setDeckMode').addEventListener('change', async (e) => {
    if (await api('/api/settings', { method: 'POST', body: { steamDeckUpscalerMode: e.target.value } })) toast('Steam Deck', e.target.value ? `DLSS: ${DLSS_MODES[e.target.value]}` : 'O modo do DLSS fica como está');
  });
  $('btnOpenData').addEventListener('click', () => api('/api/open-explorer', { method: 'POST', body: { path: S.dataDir } }));
  $('btnOpenBackups').addEventListener('click', () => api('/api/open-explorer', { method: 'POST', body: { path: S.backupsDir } }));
  $('btnOpenModsLib').addEventListener('click', () => api('/api/open-explorer', { method: 'POST', body: { path: `${S.dataDir}\\mods` } }));
  $('logFilter').addEventListener('change', renderLogs);
  $('btnLogsRefresh').addEventListener('click', loadLogs);
  $('btnLogsClear').addEventListener('click', async () => { const r = await api('/api/logs/clear', { method: 'POST' }); if (r) { logsCache = r.logs || []; renderLogs(); } });

  $('tickerTrack').addEventListener('click', (e) => {
    const b = e.target.closest('[data-ad]');
    if (b) { const a = PARODY_ADS[Number(b.dataset.ad)]; toast(a.toastTitle.replace(/^\S+\s/, ''), a.toastMsg); }
  });
}

// ===========================================================================
// Atualização e início
// ===========================================================================
async function refresh() {
  try {
    const r = await fetch('/api/state');
    const d = await r.json();
    if (d?.ok && d.state) setState(d.state);
  } catch { /* o app pode estar ocupado */ }
}

function startLoops() {
  checkWindow();
  setInterval(checkWindow, 3000);
  let last = 0;
  const every = () => (gameOpen() && windowActive ? 5000 : 15000);
  setInterval(() => {
    if (document.hidden || document.querySelector('.modal-backdrop:not(.hidden)') || !$('busy').classList.contains('hidden')) return;
    if (performance.now() - last < every()) return;
    last = performance.now();
    refresh();
  }, 1000);
  // Voltou pra janela: atualiza logo, mas não no meio do clique que a trouxe pra frente (redesenhar ali perde o clique).
  window.addEventListener('windowactive', () => { if (windowActive) last = performance.now() - every() + 1000; });
  setInterval(renderLive, 1000);
  window.addEventListener('beforeunload', () => navigator.sendBeacon?.('/api/window-closed', ''));
}

function tabFromHash() {
  const m = /tab=(\w+)/.exec(location.hash || '');
  if (m) switchTab(m[1]);
}
window.addEventListener('hashchange', tabFromHash);

async function boot() {
  wire();
  renderTicker();
  startLoops();
  const d = await api('/api/state');
  if (d?.state) {
    setState(d.state);
    tabFromHash();
    scanBuildsQuietly();
    checkModUpdates(false);
    checkBuildUpdates(false);
    checkAppUpdate(false);
  }
}
boot();

// ===========================================================================
// Controle (DualSense / Xbox / controle virtual do Apollo)
// Direcional ou analógico anda, A aperta, B volta, Y abre as opções do perfil,
// L1/R1 trocam de aba (o direcional não passa por elas), X joga, R2 mostra só as fotos, analógico direito rola.
// O Start fica livre: Start + Select + L1 + R1 é o atalho de sair do Moonlight, e abria o jogo sem querer.
// ===========================================================================
(function gamepad() {
  const FOCUSABLE = 'button:not([tabindex="-1"]), a[href], input:not([type=hidden]), select, textarea, [tabindex="0"]';
  let current = null, currentKey = null;
  let usingPad = false, lastScope = document, keyBefore = null, padKind = '';
  const held = {}, nextRepeat = {};

  const box = (el) => {
    let r = el.getBoundingClientRect();
    if ((r.width === 0 || r.height === 0) && el.closest('label')) r = el.closest('label').getBoundingClientRect();
    return r;
  };
  const visible = (el) => {
    if (el.disabled) return false;
    const r = box(el);
    if (!r.width || !r.height) return false;
    if (getComputedStyle(el).visibility === 'hidden') return false;
    if (el.closest('.hidden, .view:not(.active)')) return false;
    return true;
  };
  const scope = () => {
    if (!$('launching').classList.contains('hidden')) return $('launching');
    const open = [...document.querySelectorAll('.modal-backdrop:not(.hidden)')];
    if (open.length) return open[open.length - 1];
    return buildMenuOpen() ? $('buildPickMenu') : document;
  };
  const candidates = () => [...scope().querySelectorAll(FOCUSABLE)].filter((el) => !el.closest('#tabs') && visible(el));

  /** Onde o controle começa: Jogar na primeira aba, o item em uso na lista, ou a primeira coisa da tela. */
  function focusStart() {
    const m = scope();
    const list = candidates();
    const inside = m === document ? list.filter((el) => el.closest('.view.active')) : list.filter((el) => !el.closest('.modal-close'));
    const play = $('btnPlay');
    setFocus((list.includes(play) && play) || inside.find((el) => el.matches('.pick-item.active')) || inside[0] || list[0] || null);
  }

  /** Abriu ou fechou uma janela ou lista: o foco vai junto, e volta pra onde estava. */
  function followScope() {
    const m = scope();
    if (m === lastScope) return;
    if (lastScope === document) keyBefore = currentKey;
    lastScope = m;
    if (!usingPad) return;
    const before = m === document && keyBefore ? document.querySelector(keyBefore) : null;
    if (before && visible(before)) setFocus(before);
    else focusStart();
  }

  /** Os nomes dos botões do controle que está ligado. */
  function nameButtons(pad) {
    const kind = /054c|dualsense|dualshock|playstation|wireless controller/i.test(pad.id) ? 'ps' : 'xbox';
    if (kind === padKind) return;
    padKind = kind;
    const names = kind === 'ps' ? { a: '✕', b: '○', y: '△', x: '□' } : { a: 'A', b: 'B', y: 'Y', x: 'X' };
    document.querySelectorAll('[data-pad]').forEach((k) => { if (names[k.dataset.pad]) k.textContent = names[k.dataset.pad]; });
  }
  const keyOf = (el) => (el.id ? `#${CSS.escape(el.id)}` : el.dataset.k ? `[data-k="${CSS.escape(el.dataset.k)}"]` : null);
  const clearShown = () => document.querySelectorAll('.gp-focus').forEach((e) => e.classList.remove('gp-focus'));

  function setFocus(el) {
    clearShown();
    current = el;
    if (!el) return;
    currentKey = keyOf(el);
    const shown = (el.matches('input[type=checkbox], input[type=radio]') && !el.classList.contains('switch') && el.closest('label')) || el;
    shown.classList.add('gp-focus');
    try { el.focus({ preventScroll: true }); } catch (_) {}
    shown.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }

  function move(dx, dy) {
    const list = candidates();
    if (!list.length) return;
    if (!current || !list.includes(current)) return focusStart();
    const a = box(current);
    const ax = a.left + a.width / 2, ay = a.top + a.height / 2;
    let best = null, bestScore = Infinity, far = null, farScore = Infinity;
    for (const el of list) {
      if (el === current) continue;
      const b = box(el);
      if (b.left === a.left && b.top === a.top && b.width === a.width) continue;
      const bx = b.left + b.width / 2, by = b.top + b.height / 2;
      if ((bx - ax) * dx + (by - ay) * dy <= 4) continue;
      const gap = dx > 0 ? b.left - a.right : dx < 0 ? a.left - b.right : dy > 0 ? b.top - a.bottom : a.top - b.bottom;
      const along = Math.max(0, gap);
      const overlap = dx !== 0 ? Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) : Math.min(a.right, b.right) - Math.max(a.left, b.left);
      let score;
      if (overlap > 0) score = along;
      else {
        const across = dx !== 0 ? Math.abs(by - ay) : Math.abs(bx - ax);
        // Longe pro lado: só serve pra subir ou descer, e só se não houver nada mais reto.
        if (dy && along + across * 0.2 < farScore) { farScore = along + across * 0.2; far = el; }
        if (across > Math.abs(dx !== 0 ? bx - ax : by - ay) * 0.5) continue;
        score = 100000 + along + across * 2;
      }
      if (score < bestScore) { bestScore = score; best = el; }
    }
    if (best || far) setFocus(best || far);
  }

  function press() {
    if (scope() === $('launching')) { $('launching').click(); return; }
    if (!current || !document.contains(current)) return move(0, 1);
    if (current.tagName === 'SELECT') {
      current.selectedIndex = (current.selectedIndex + 1) % Math.max(1, current.options.length);
      current.dispatchEvent(new Event('change', { bubbles: true }));
      return;
    }
    if (current.matches('input[type=text], input[type=number], textarea')) { current.focus(); return; }
    current.click();
  }

  function back() {
    const m = scope();
    if (m === $('launching')) { m.classList.add('hidden'); return; }
    if (m === $('buildPickMenu')) { openBuildMenu(false); return; }
    if (m === document) { if (currentTab !== 'play') { switchTab('play'); focusStart(); } return; }
    closeModal(m.id);
  }

  function more() {
    if (scope() !== document || !current) return;
    const tile = current.closest('[data-profile-id]');
    if (tile) profileMenu(tile.dataset.profileId);
    const row = current.closest('[data-mod-id]');
    if (row) openModModal(row.dataset.modId);
  }

  function tab(step) {
    openBuildMenu(false);
    if (scope() !== document) return;
    lastScope = document;
    const key = document.querySelector(`#tabs [data-pad="${step < 0 ? 'l1' : 'r1'}"]`);
    key?.classList.add('hit');
    setTimeout(() => key?.classList.remove('hit'), 140);
    const tabs = [...document.querySelectorAll('.tab[data-tab]')];
    const at = Math.max(0, tabs.findIndex((t) => t.classList.contains('active')));
    tabs[(at + step + tabs.length) % tabs.length].click();
    focusStart();
  }

  function scroll(y) {
    const m = scope();
    const area = m === document ? document.querySelector('.view.active') : (m.querySelector('.modal-body') || m);
    area?.scrollBy(0, y * 18);
  }

  function edge(name, down, now, action, repeat) {
    if (down && !held[name]) { held[name] = true; usingPad = true; nextRepeat[name] = now + 380; action(); }
    else if (down && repeat && now >= nextRepeat[name]) { nextRepeat[name] = now + 110; action(); }
    else if (!down) held[name] = false;
  }

  function loop() {
    const now = performance.now();
    followScope();
    if (current && !document.contains(current) && currentKey) {
      const again = scope().querySelector(currentKey);
      if (again && visible(again)) setFocus(again);
    }
    const pads = navigator.getGamepads ? [...navigator.getGamepads()].filter(Boolean) : [];
    if (pads.length && !document.body.classList.contains('has-gamepad')) document.body.classList.add('has-gamepad');
    if (pads.length) nameButtons(pads[0]);
    if (!pads.length || !document.hasFocus()) return;
    const b = (i) => pads.some((p) => p.buttons[i]?.pressed);
    const ax = (i) => pads.reduce((v, p) => (Math.abs(p.axes[i] || 0) > Math.abs(v) ? p.axes[i] : v), 0);
    const lx = ax(0), ly = ax(1), ry = ax(3);
    if (peeking()) { // só a foto na tela: os lados trocam, o resto volta
      edge('left', b(14) || lx < -0.6, now, () => showPhoto(photoIdx - 1), true);
      edge('right', b(15) || lx > 0.6, now, () => showPhoto(photoIdx + 1), true);
      [['a', 0], ['b', 1], ['x', 2], ['y', 3], ['lb', 4], ['rb', 5], ['r2', 7]].forEach(([name, i]) => edge(name, b(i), now, () => peek(false), false));
      return;
    }
    edge('r2', b(7), now, () => { if (scope() === document) peek(true); }, false);
    edge('up', b(12) || ly < -0.6, now, () => move(0, -1), true);
    edge('down', b(13) || ly > 0.6, now, () => move(0, 1), true);
    edge('left', b(14) || lx < -0.6, now, () => move(-1, 0), true);
    edge('right', b(15) || lx > 0.6, now, () => move(1, 0), true);
    edge('a', b(0), now, press, false);
    edge('b', b(1), now, back, false);
    edge('y', b(3), now, more, false);
    edge('lb', b(4), now, () => tab(-1), true);
    edge('rb', b(5), now, () => tab(1), true);
    edge('x', b(2), now, () => { if (scope() === document) $('btnPlay').click(); }, false);
    if (Math.abs(ry) > 0.25) scroll(ry);
  }

  // Enquanto a página escuta ou pergunta por controles, o WebView2 procura por eles sem parar (uns 5% de um núcleo).
  // Então só com a janela em uso.
  const onPad = () => document.body.classList.add('has-gamepad');
  const offPad = () => { if (![...(navigator.getGamepads?.() || [])].some(Boolean)) document.body.classList.remove('has-gamepad'); };
  let timer = null;
  function listen() {
    if (windowActive === Boolean(timer)) return;
    const change = windowActive ? 'addEventListener' : 'removeEventListener';
    window[change]('gamepadconnected', onPad);
    window[change]('gamepaddisconnected', offPad);
    if (windowActive) timer = setInterval(loop, 16);
    else { clearInterval(timer); timer = null; }
  }
  window.addEventListener('windowactive', listen);
  listen();
  window.addEventListener('mousedown', () => { usingPad = false; clearShown(); current = null; });
})();
