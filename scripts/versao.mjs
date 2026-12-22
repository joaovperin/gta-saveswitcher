// Troca o número da versão em todos os lugares:  node scripts/versao.mjs 1.2.3
// Só confere se estão iguais e mostra qual é:    node scripts/versao.mjs --check
import { readFileSync, writeFileSync } from 'node:fs';

const root = new URL('../', import.meta.url);
const places = [
  ['package.json', /("version": ")([^"]+)(")/],
  ['native/Cargo.toml', /(^version = ")([^"]+)(")/m],
  ['native/Cargo.lock', /(name = "gta6-saveswitcher"\r?\nversion = ")([^"]+)(")/]
];
const read = (f) => readFileSync(new URL(f, root), 'utf8');
const current = places.map(([f, re]) => {
  const m = re.exec(read(f));
  if (!m) throw new Error(`Não achei a versão em ${f}`);
  return m[2];
});

const arg = process.argv[2];
if (arg === '--check') {
  if (new Set(current).size > 1) {
    console.error(`Versões diferentes: ${places.map(([f], i) => `${f} ${current[i]}`).join(', ')}`);
    process.exit(1);
  }
  console.log(current[0]);
} else if (/^\d+\.\d+\.\d+$/.test(arg || '')) {
  for (const [f, re] of places) writeFileSync(new URL(f, root), read(f).replace(re, `$1${arg}$3`));
  console.log(`${current[0]} -> ${arg}`);
} else {
  console.error('Use: node scripts/versao.mjs 1.2.3   ou   node scripts/versao.mjs --check');
  process.exit(1);
}
