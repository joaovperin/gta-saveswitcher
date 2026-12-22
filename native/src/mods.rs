//! Biblioteca de mods.
//!
//! Cada mod fica guardado uma vez só em `<dados>\mods\<id>\`: um `mod.json` e a pasta `files\`,
//! com os arquivos do jeito que ficam dentro da pasta `mods` ou `plugins` de uma build.
//!
//! `apply` deixa uma build com os mods que o perfil quer:
//! - ligado: copia pra build o que falta ou mudou. A DLL/ASI da biblioteca é a que vale.
//!   Um .ini ou outro arquivo que o mod gravou na build e ficou mais novo volta pra biblioteca,
//!   então a config vale pra todas as builds.
//! - desligado: tira só a DLL/ASI. Configs e pastas ficam; sem a DLL o jogo não carrega o mod.
//!
//! Nada é apagado se não for cópia exata do que está na biblioteca: o diferente vai para
//! `.saveswitcher-mods-backup\<data>\` dentro da build.

use crate::fs_utils::{random_hex, slugify};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const BACKUP_DIR: &str = ".saveswitcher-mods-backup";
const OLD_DIR: &str = ".antigos";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModMeta {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// "mods" ou "plugins": em qual pasta da build ele mora.
    pub slot: String,
    /// "<slot>:<nome do arquivo sem extensão>", pra achar o mesmo mod em outra build.
    pub key: String,
    #[serde(default = "yes")]
    pub default_on: bool,
    #[serde(default)]
    pub source: String,
    /// "dono/nome" no GitHub, ou "https://site/dono/nome". None: a pessoa não disse; vazio: disse que não tem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    /// Ids das builds em que ele pode entrar. None: em todas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builds: Option<Vec<String>>,
    #[serde(default)]
    pub added_at: String,
    #[serde(default)]
    pub updated_at: String,
}

impl ModMeta {
    pub fn goes_to(&self, build: &str) -> bool {
        self.builds.as_ref().map_or(true, |b| b.iter().any(|id| id == build))
    }
}

fn yes() -> bool {
    true
}

/// Um mod achado numa pasta (de uma build, de um download), ainda fora da biblioteca.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub key: String,
    pub slot: String,
    pub name: String,
    /// A pasta mods/plugins onde ele está.
    pub dir: String,
    pub entries: Vec<String>,
    pub binaries: Vec<String>,
    pub size_bytes: u64,
    pub newest_ms: i64,
    /// Resumo do conteúdo das DLL/ASI: igual em duas builds quer dizer mesma versão.
    pub fingerprint: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyReport {
    pub on: Vec<String>,
    pub off: Vec<String>,
    pub copied: usize,
    pub pulled: usize,
    pub removed: usize,
    pub kept_aside: usize,
}

fn err(what: &str, p: &Path, e: std::io::Error) -> String {
    format!("Não deu pra {} \"{}\": {}", what, p.display(), e)
}

pub fn library_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("mods")
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn mod_dir(data_dir: &Path, id: &str) -> PathBuf {
    library_dir(data_dir).join(id)
}

pub fn files_dir(data_dir: &Path, id: &str) -> PathBuf {
    mod_dir(data_dir, id).join("files")
}

pub fn list(data_dir: &Path) -> Vec<ModMeta> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(library_dir(data_dir)) else {
        return out;
    };
    for e in rd.flatten() {
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if let Ok(text) = fs::read_to_string(e.path().join("mod.json")) {
            if let Ok(m) = serde_json::from_str::<ModMeta>(&text) {
                if valid_id(&m.id) {
                    out.push(m);
                }
            }
        }
    }
    out.sort_by_key(|m| m.name.to_lowercase());
    out
}

pub fn get(data_dir: &Path, id: &str) -> Option<ModMeta> {
    if !valid_id(id) {
        return None;
    }
    list(data_dir).into_iter().find(|m| m.id == id)
}

pub fn save(data_dir: &Path, m: &ModMeta) -> Result<(), String> {
    let dir = mod_dir(data_dir, &m.id);
    fs::create_dir_all(&dir).map_err(|e| err("criar a pasta", &dir, e))?;
    let text = serde_json::to_string_pretty(m).map_err(|e| e.to_string())?;
    let tmp = dir.join("mod.json.tmp");
    fs::write(&tmp, text).map_err(|e| err("gravar", &tmp, e))?;
    let dst = dir.join("mod.json");
    fs::rename(&tmp, &dst).map_err(|e| err("gravar", &dst, e))
}

pub fn is_binary(rel: &Path) -> bool {
    matches!(
        rel.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(),
        Some("dll") | Some("asi")
    )
}

/// Nomes que nunca entram num mod: logs, cópias velhas, e o que o SaveSwitcher já cuida sozinho
/// (o mod de conquistas tem o seu próprio liga e desliga).
/// Um arquivo de configuração: o da pessoa vale mais que o que vem no pacote.
pub fn is_config(p: &Path) -> bool {
    p.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .is_some_and(|e| matches!(e.as_str(), "ini" | "json" | "toml" | "cfg" | "yaml" | "yml"))
}

fn skipped(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with('.')
        || n.ends_with(".log")
        || n.contains(".antigo")
        || n.ends_with(".off")
        || n.ends_with(".disabled")
        || n.ends_with(".bak")
        || n.ends_with(".tmp")
        || n.starts_with("local_achievements")
        || n == "local-interactives"
        || n.starts_with("achievements.dll")
}

fn stem_of(name: &str) -> String {
    name.to_lowercase().split('.').next().unwrap_or("").to_string()
}

fn common_prefix(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count()
}

/// A pasta da build onde fica um mod desse tipo.
/// Os .asi são carregados pelo VISE, da pasta `plugins_dir` (padrão "plugins") ao lado do
/// vise.ini / vise_core.dll: na raiz na VODKA, em bin no LARP more better. Uma pasta
/// plugins solta na raiz de uma build com VISE em bin não é lida por ninguém.
pub fn slot_dir(build: &Path, slot: &str) -> PathBuf {
    if slot != "plugins" {
        return build.join("mods");
    }
    for home in [build.join("bin"), build.to_path_buf()] {
        if home.join("vise_core.dll").is_file() || home.join("vise.ini").is_file() {
            return home.join(vise_plugins_dir(&home.join("vise.ini")));
        }
    }
    let root = build.join("plugins");
    let bin = build.join("bin").join("plugins");
    if !root.is_dir() && bin.is_dir() {
        return bin;
    }
    root
}

/// O `plugins_dir` do vise.ini, se for um caminho relativo simples; senão "plugins".
fn vise_plugins_dir(ini: &Path) -> String {
    let text = fs::read_to_string(ini).unwrap_or_default();
    for line in text.lines() {
        let line = line.trim();
        if let Some((k, v)) = line.split_once('=') {
            if k.trim().eq_ignore_ascii_case("plugins_dir") {
                let v = v.trim().trim_matches(|c| c == '"' || c == '\'');
                if !v.is_empty() && !v.contains(':') && !v.starts_with(['\\', '/']) && !v.contains("..") {
                    return v.to_string();
                }
            }
        }
    }
    "plugins".into()
}

/// Todos os arquivos dentro de `root`, em caminho relativo, sem logs nem links.
pub fn walk(root: &Path) -> Vec<PathBuf> {
    fn go(base: &Path, cur: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = fs::read_dir(cur) else { return };
        for e in rd.flatten() {
            if skipped(&e.file_name().to_string_lossy()) {
                continue;
            }
            let p = e.path();
            match e.file_type() {
                Ok(t) if t.is_dir() => go(base, &p, out),
                Ok(t) if t.is_file() => {
                    if let Ok(r) = p.strip_prefix(base) {
                        out.push(r.to_path_buf());
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    go(root, root, &mut out);
    out.sort();
    out
}

fn mtime(p: &Path) -> Option<SystemTime> {
    fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn same_content(a: &Path, b: &Path) -> bool {
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(x), Ok(y)) if x.len() == y.len() => {}
        _ => return false,
    }
    matches!((fs::read(a), fs::read(b)), (Ok(x), Ok(y)) if x == y)
}

fn copy_file(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| err("criar a pasta", parent, e))?;
    }
    fs::copy(src, dst).map_err(|e| err("copiar", src, e))?;
    if let Some(t) = mtime(src) {
        if let Ok(f) = fs::OpenOptions::new().write(true).open(dst) {
            let _ = f.set_modified(t);
        }
    }
    Ok(())
}

pub fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    if src.is_dir() {
        for rel in walk(src) {
            copy_file(&src.join(&rel), &dst.join(&rel))?;
        }
        fs::create_dir_all(dst).map_err(|e| err("criar a pasta", dst, e))
    } else {
        copy_file(src, dst)
    }
}

fn measure(dir: &Path, entries: &[String]) -> (u64, i64) {
    let mut size = 0u64;
    let mut newest = 0i64;
    let mut note = |p: &Path| {
        if let Ok(m) = fs::metadata(p) {
            size += m.len();
            if let Ok(t) = m.modified() {
                if let Ok(d) = t.duration_since(SystemTime::UNIX_EPOCH) {
                    newest = newest.max(d.as_millis() as i64);
                }
            }
        }
    };
    for entry in entries {
        let p = dir.join(entry);
        if p.is_dir() {
            for rel in walk(&p) {
                note(&p.join(rel));
            }
        } else {
            note(&p);
        }
    }
    (size, newest)
}

fn fingerprint(dir: &Path, binaries: &[String]) -> String {
    let mut h = Sha256::new();
    let mut sorted: Vec<&String> = binaries.iter().collect();
    sorted.sort_by_key(|s| s.to_lowercase());
    for b in sorted {
        h.update(b.to_lowercase().as_bytes());
        if let Ok(bytes) = fs::read(dir.join(b)) {
            h.update(&bytes);
        }
    }
    h.finalize().iter().take(8).map(|b| format!("{:02x}", b)).collect()
}

/// O resumo das DLL/ASI de um mod da biblioteca, pra comparar com o que está nas builds.
pub fn library_fingerprint(data_dir: &Path, m: &ModMeta) -> String {
    let dir = files_dir(data_dir, &m.id);
    let binaries: Vec<String> = walk(&dir)
        .into_iter()
        .filter(|r| is_binary(r) && r.components().count() == 1)
        .map(|r| r.to_string_lossy().to_string())
        .collect();
    fingerprint(&dir, &binaries)
}

/// Os mods soltos dentro de uma pasta mods/plugins: cada DLL/ASI com o que tem o mesmo nome
/// (o .ini, a pasta) e as pastas de nome parecido (MenyooDX12.dll + menyooStuff).
pub fn scan_slot(dir: &Path, slot: &str) -> Vec<Candidate> {
    let Ok(rd) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut dirs: Vec<String> = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if skipped(&name) {
            continue;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => dirs.push(name),
            Ok(t) if t.is_file() => groups.entry(stem_of(&name)).or_default().push(name),
            _ => {}
        }
    }
    groups.retain(|_, names| names.iter().any(|n| is_binary(Path::new(n))));
    for d in dirs {
        let dl = d.to_lowercase();
        let best = groups
            .keys()
            .map(|k| (common_prefix(k, &dl), k.clone()))
            .filter(|(n, _)| *n >= 4)
            .max_by_key(|(n, _)| *n);
        if let Some((_, k)) = best {
            if let Some(v) = groups.get_mut(&k) {
                v.push(d);
            }
        }
    }
    groups
        .into_iter()
        .map(|(stem, mut entries)| {
            entries.sort_by_key(|s| s.to_lowercase());
            let binaries: Vec<String> = entries
                .iter()
                .filter(|n| is_binary(Path::new(n.as_str())) && dir.join(n.as_str()).is_file())
                .cloned()
                .collect();
            let name = binaries
                .first()
                .and_then(|b| b.rsplit_once('.').map(|(s, _)| s.to_string()))
                .unwrap_or_else(|| stem.clone());
            let (size_bytes, newest_ms) = measure(dir, &entries);
            let fingerprint = fingerprint(dir, &binaries);
            Candidate {
                key: format!("{}:{}", slot, stem),
                slot: slot.to_string(),
                name,
                dir: dir.to_string_lossy().to_string(),
                entries,
                binaries,
                size_bytes,
                newest_ms,
                fingerprint,
            }
        })
        .collect()
}

pub fn scan_build(build: &Path) -> Vec<Candidate> {
    let mut out = scan_slot(&build.join("mods"), "mods");
    out.extend(scan_slot(&slot_dir(build, "plugins"), "plugins"));
    out
}

/// Mods dentro de uma pasta qualquer, como um download descompactado.
pub fn scan_source(path: &Path) -> Vec<Candidate> {
    let mut base = path.to_path_buf();
    for _ in 0..3 {
        let entries: Vec<fs::DirEntry> = fs::read_dir(&base)
            .map(|rd| rd.flatten().collect())
            .unwrap_or_default();
        if entries.len() != 1 || !entries[0].path().is_dir() {
            break;
        }
        let n = entries[0].file_name().to_string_lossy().to_lowercase();
        if n == "mods" || n == "plugins" || n == "bin" {
            break;
        }
        base = entries[0].path();
    }
    if base.join("mods").is_dir() || base.join("plugins").is_dir() || base.join("bin").join("plugins").is_dir() {
        return scan_build(&base);
    }
    let has_asi = fs::read_dir(&base)
        .map(|rd| {
            rd.flatten()
                .any(|e| e.file_name().to_string_lossy().to_lowercase().ends_with(".asi"))
        })
        .unwrap_or(false);
    scan_slot(&base, if has_asi { "plugins" } else { "mods" })
}

fn stamp() -> String {
    Utc::now().format("%Y%m%d-%H%M%S").to_string()
}

/// Uma pasta nova em `mods\.antigos`, mesmo pra duas trocas no mesmo segundo.
fn old_place(data_dir: &Path, id: &str) -> PathBuf {
    let base = library_dir(data_dir).join(OLD_DIR);
    let name = format!("{}-{}", id, stamp());
    let mut p = base.join(&name);
    let mut n = 2;
    while p.exists() {
        p = base.join(format!("{name}-{n}"));
        n += 1;
    }
    p
}

/// Põe um mod na biblioteca. Se já tem um com a mesma chave, ele é atualizado e a versão
/// anterior fica guardada em `mods\.antigos`. `settings` é o mesmo mod já em uso: as configs
/// dele valem mais que as que vêm em `cand`.
pub fn import(data_dir: &Path, cand: &Candidate, name: Option<&str>, source: &str, settings: Option<&Candidate>) -> Result<ModMeta, String> {
    let src = Path::new(&cand.dir);
    let now = Utc::now().to_rfc3339();
    let mut meta = match list(data_dir).into_iter().find(|m| m.key == cand.key) {
        Some(m) => m,
        None => {
            let base = slugify(&cand.name);
            let base = if base.is_empty() { "mod".to_string() } else { base };
            ModMeta {
                id: format!("{}-{}", base, random_hex(4)),
                name: cand.name.clone(),
                description: String::new(),
                slot: cand.slot.clone(),
                key: cand.key.clone(),
                default_on: true,
                source: String::new(),
                repo: None,
                builds: None,
                added_at: now.clone(),
                updated_at: now.clone(),
            }
        }
    };
    if let Some(n) = name.map(str::trim).filter(|n| !n.is_empty()) {
        meta.name = n.chars().take(60).collect();
    }
    meta.source = source.to_string();
    meta.updated_at = now;

    let dir = mod_dir(data_dir, &meta.id);
    let staging = dir.join("files.novo");
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|e| err("limpar", &staging, e))?;
    }
    fs::create_dir_all(&staging).map_err(|e| err("criar a pasta", &staging, e))?;
    for entry in &cand.entries {
        copy_tree(&src.join(entry), &staging.join(entry))?;
    }
    if let Some(s) = settings {
        let from = Path::new(&s.dir);
        for entry in &s.entries {
            let p = from.join(entry);
            let files = if p.is_dir() { walk(&p).into_iter().map(|r| Path::new(entry).join(r)).collect() } else { vec![PathBuf::from(entry)] };
            for rel in files.iter().filter(|r| is_config(r)) {
                copy_file(&from.join(rel), &staging.join(rel))?;
            }
        }
    }
    let files = dir.join("files");
    if files.exists() {
        let old = old_place(data_dir, &meta.id);
        fs::create_dir_all(old.parent().unwrap_or(&dir)).map_err(|e| err("criar a pasta", &old, e))?;
        fs::rename(&files, &old).map_err(|e| err("guardar a versão anterior de", &files, e))?;
    }
    fs::rename(&staging, &files).map_err(|e| err("terminar de guardar", &files, e))?;
    save(data_dir, &meta)?;
    Ok(meta)
}

/// Tira o mod da biblioteca. A pasta vai para `mods\.antigos`, não some.
pub fn remove(data_dir: &Path, id: &str) -> Result<(), String> {
    if !valid_id(id) {
        return Err(format!("Mod \"{}\" inválido", id));
    }
    let dir = mod_dir(data_dir, id);
    if !dir.exists() {
        return Ok(());
    }
    let old = old_place(data_dir, id);
    fs::create_dir_all(old.parent().unwrap_or(&dir)).map_err(|e| err("criar a pasta", &old, e))?;
    fs::rename(&dir, &old).map_err(|e| err("tirar da biblioteca", &dir, e))
}

/// Arquivos novos que o mod criou dentro das pastas dele na build (um preset do Menyoo, por
/// exemplo) vão pra biblioteca. Retorna quantos.
fn pull_new_files(lib: &Path, slot: &Path) -> Result<usize, String> {
    let mut n = 0;
    let Ok(rd) = fs::read_dir(lib) else { return Ok(0) };
    for e in rd.flatten() {
        if !e.path().is_dir() {
            continue;
        }
        let name = e.file_name();
        for rel in walk(&slot.join(&name)) {
            let in_lib = lib.join(&name).join(&rel);
            if !in_lib.exists() && !is_binary(&rel) {
                copy_file(&slot.join(&name).join(&rel), &in_lib)?;
                n += 1;
            }
        }
    }
    Ok(n)
}

/// Deixa a build com cada mod ligado ou desligado.
pub fn apply(data_dir: &Path, build: &Path, wanted: &[(ModMeta, bool)]) -> Result<ApplyReport, String> {
    let aside_root = build.join(BACKUP_DIR).join(stamp());
    let mut r = ApplyReport::default();
    for (m, on) in wanted {
        let lib = files_dir(data_dir, &m.id);
        if !lib.is_dir() {
            continue;
        }
        let slot = slot_dir(build, &m.slot);
        let files = walk(&lib);
        let aside = |rel: &Path| aside_root.join(&m.slot).join(rel);
        if *on {
            for rel in &files {
                let src = lib.join(rel);
                let dst = slot.join(rel);
                if !dst.exists() {
                    copy_file(&src, &dst)?;
                    r.copied += 1;
                } else if same_content(&src, &dst) {
                    continue;
                } else if is_binary(rel) {
                    copy_file(&dst, &aside(rel))?;
                    r.kept_aside += 1;
                    copy_file(&src, &dst)?;
                    r.copied += 1;
                } else if mtime(&dst) > mtime(&src) {
                    copy_file(&dst, &src)?;
                    r.pulled += 1;
                } else {
                    copy_file(&src, &dst)?;
                    r.copied += 1;
                }
            }
            r.pulled += pull_new_files(&lib, &slot)?;
            r.on.push(m.name.clone());
        } else {
            let mut touched = false;
            for rel in files.iter().filter(|r| is_binary(r)) {
                let src = lib.join(rel);
                let dst = slot.join(rel);
                if !dst.is_file() {
                    continue;
                }
                if !same_content(&src, &dst) {
                    copy_file(&dst, &aside(rel))?;
                    r.kept_aside += 1;
                }
                fs::remove_file(&dst).map_err(|e| err("tirar", &dst, e))?;
                r.removed += 1;
                touched = true;
            }
            if touched {
                for rel in files.iter().filter(|r| !is_binary(r)) {
                    let src = lib.join(rel);
                    let dst = slot.join(rel);
                    if dst.is_file() && !same_content(&src, &dst) && mtime(&dst) > mtime(&src) {
                        copy_file(&dst, &src)?;
                        r.pulled += 1;
                    }
                }
                r.pulled += pull_new_files(&lib, &slot)?;
            }
            r.off.push(m.name.clone());
        }
    }
    Ok(r)
}

/// Como o mod está numa build: "on" (igual à biblioteca), "differs" (tem, mas outra versão)
/// ou "off" (não tem a DLL/ASI).
pub fn status_in(data_dir: &Path, build: &Path, m: &ModMeta) -> &'static str {
    let lib = files_dir(data_dir, &m.id);
    let slot = slot_dir(build, &m.slot);
    let bins: Vec<PathBuf> = walk(&lib).into_iter().filter(|r| is_binary(r)).collect();
    if bins.is_empty() {
        return "off";
    }
    let present: Vec<&PathBuf> = bins.iter().filter(|r| slot.join(r).is_file()).collect();
    if present.is_empty() {
        "off"
    } else if present.len() == bins.len() && bins.iter().all(|r| same_content(&lib.join(r), &slot.join(r))) {
        "on"
    } else {
        "differs"
    }
}

/// O primeiro arquivo de configuração do mod, se tiver.
pub fn config_file(data_dir: &Path, m: &ModMeta) -> Option<PathBuf> {
    let lib = files_dir(data_dir, &m.id);
    walk(&lib)
        .into_iter()
        .filter(|r| r.components().count() == 1)
        .find(|r| is_config(r))
        .map(|r| lib.join(r))
}

pub fn size_of(data_dir: &Path, m: &ModMeta) -> (usize, u64) {
    let lib = files_dir(data_dir, &m.id);
    let files = walk(&lib);
    let bytes = files.iter().filter_map(|r| fs::metadata(lib.join(r)).ok()).map(|m| m.len()).sum();
    (files.len(), bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn temp(name: &str) -> Temp {
        let p = std::env::temp_dir().join(format!("ss-mods-{}-{}", name, random_hex(6)));
        fs::create_dir_all(&p).unwrap();
        Temp(p)
    }
    fn put(p: &Path, text: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    fn age(p: &Path, secs: u64) {
        let t = SystemTime::now() - Duration::from_secs(secs);
        fs::OpenOptions::new().write(true).open(p).unwrap().set_modified(t).unwrap();
    }
    fn read(p: &Path) -> String {
        fs::read_to_string(p).unwrap()
    }

    fn vodka_build(root: &Path) -> PathBuf {
        let b = root.join("vodka");
        put(&b.join("mods/VarIableWeather.dll"), "weather v1");
        put(&b.join("mods/VarIableWeather.ini"), "rain=1");
        put(&b.join("mods/VarIableWeather.log"), "log");
        put(&b.join("mods/dualsense-map.antigo-0145"), "old");
        put(&b.join("mods/MenyooDX12.dll"), "menyoo");
        put(&b.join("mods/menyooStuff/Spooner/a.xml"), "<a/>");
        put(&b.join("mods/local_achievements.dll"), "ach");
        put(&b.join("mods/Local-interactives/x.txt"), "x");
        put(&b.join("mods/readme.txt"), "solto");
        put(&b.join("plugins/gyro-aim.asi"), "gyro");
        put(&b.join("plugins/gyro-aim.ini"), "sens=2");
        put(&b.join("plugins/gyro-aim/curve.bin"), "c");
        b
    }

    #[test]
    fn scanning_groups_each_dll_with_its_files_and_skips_what_is_not_a_mod() {
        let t = temp("scan");
        let b = vodka_build(&t.0);
        let found = scan_build(&b);
        let keys: Vec<&str> = found.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, vec!["mods:menyoodx12", "mods:variableweather", "plugins:gyro-aim"]);
        let weather = &found[1];
        assert_eq!(weather.entries, vec!["VarIableWeather.dll", "VarIableWeather.ini"]);
        assert_eq!(found[0].entries, vec!["MenyooDX12.dll", "menyooStuff"]);
        assert_eq!(found[2].entries, vec!["gyro-aim", "gyro-aim.asi", "gyro-aim.ini"]);
        assert_eq!(weather.name, "VarIableWeather");
    }

    #[test]
    fn larp_keeps_plugins_in_bin() {
        let t = temp("larp");
        let b = t.0.join("lmb");
        put(&b.join("bin/plugins/dualsense-gps.asi"), "gps");
        assert_eq!(slot_dir(&b, "plugins"), b.join("bin").join("plugins"));
        let found = scan_build(&b);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].slot, "plugins");
        assert_eq!(Path::new(&found[0].dir), b.join("bin").join("plugins"));
    }

    #[test]
    fn plugins_go_where_vise_reads_them() {
        let t = temp("vise");
        // LMB: VISE in bin, and a stray plugins folder at the root that nothing loads.
        let lmb = t.0.join("lmb");
        put(&lmb.join("bin/vise_core.dll"), "vise");
        put(&lmb.join("plugins/old.asi"), "old");
        assert_eq!(slot_dir(&lmb, "plugins"), lmb.join("bin").join("plugins"));
        // VODKA: VISE at the root.
        let vodka = t.0.join("vodka");
        put(&vodka.join("vise_core.dll"), "vise");
        assert_eq!(slot_dir(&vodka, "plugins"), vodka.join("plugins"));
        // plugins_dir from vise.ini, relative only.
        put(&vodka.join("vise.ini"), "[vise]\nplugins_dir = asi\n");
        assert_eq!(slot_dir(&vodka, "plugins"), vodka.join("asi"));
        put(&vodka.join("vise.ini"), "[vise]\nplugins_dir = C:\\elsewhere\n");
        assert_eq!(slot_dir(&vodka, "plugins"), vodka.join("plugins"));
    }

    #[test]
    fn turning_off_takes_only_the_dll_and_turning_on_puts_it_back() {
        let t = temp("toggle");
        let data = t.0.join("data");
        let b = vodka_build(&t.0);
        let weather = scan_build(&b).into_iter().find(|c| c.key == "mods:variableweather").unwrap();
        let m = import(&data, &weather, None, "vodka", None).unwrap();

        let r = apply(&data, &b, &[(m.clone(), false)]).unwrap();
        assert_eq!(r.removed, 1);
        assert_eq!(r.kept_aside, 0);
        assert!(!b.join("mods/VarIableWeather.dll").exists());
        assert_eq!(read(&b.join("mods/VarIableWeather.ini")), "rain=1");
        assert_eq!(status_in(&data, &b, &m), "off");

        apply(&data, &b, &[(m.clone(), true)]).unwrap();
        assert_eq!(read(&b.join("mods/VarIableWeather.dll")), "weather v1");
        assert_eq!(status_in(&data, &b, &m), "on");
    }

    #[test]
    fn a_different_dll_in_the_build_is_kept_aside_never_deleted() {
        let t = temp("aside");
        let data = t.0.join("data");
        let b = vodka_build(&t.0);
        let other = t.0.join("other");
        put(&other.join("mods/VarIableWeather.dll"), "weather v0");
        let weather = scan_build(&b).into_iter().find(|c| c.key == "mods:variableweather").unwrap();
        let m = import(&data, &weather, None, "vodka", None).unwrap();

        let r = apply(&data, &other, &[(m.clone(), false)]).unwrap();
        assert_eq!(r.kept_aside, 1);
        assert!(!other.join("mods/VarIableWeather.dll").exists());
        let aside: Vec<PathBuf> = walk(&other.join(BACKUP_DIR));
        assert_eq!(aside.len(), 1);
        assert_eq!(read(&other.join(BACKUP_DIR).join(&aside[0])), "weather v0");

        put(&other.join("mods/VarIableWeather.dll"), "weather v0");
        assert_eq!(status_in(&data, &other, &m), "differs");
        apply(&data, &other, &[(m.clone(), true)]).unwrap();
        assert_eq!(read(&other.join("mods/VarIableWeather.dll")), "weather v1");
    }

    #[test]
    fn a_config_edited_in_one_build_reaches_the_others() {
        let t = temp("config");
        let data = t.0.join("data");
        let a = vodka_build(&t.0);
        let b = t.0.join("lmb");
        fs::create_dir_all(b.join("mods")).unwrap();
        let weather = scan_build(&a).into_iter().find(|c| c.key == "mods:variableweather").unwrap();
        let m = import(&data, &weather, None, "vodka", None).unwrap();
        age(&files_dir(&data, &m.id).join("VarIableWeather.ini"), 600);

        put(&a.join("mods/VarIableWeather.ini"), "rain=9");
        let r = apply(&data, &a, &[(m.clone(), true)]).unwrap();
        assert_eq!(r.pulled, 1);
        assert_eq!(read(&files_dir(&data, &m.id).join("VarIableWeather.ini")), "rain=9");

        apply(&data, &b, &[(m.clone(), true)]).unwrap();
        assert_eq!(read(&b.join("mods/VarIableWeather.ini")), "rain=9");
        assert_eq!(read(&b.join("mods/VarIableWeather.dll")), "weather v1");
    }

    #[test]
    fn files_the_mod_creates_in_its_folder_go_to_the_library() {
        let t = temp("menyoo");
        let data = t.0.join("data");
        let b = vodka_build(&t.0);
        let menyoo = scan_build(&b).into_iter().find(|c| c.key == "mods:menyoodx12").unwrap();
        let m = import(&data, &menyoo, Some("Menyoo"), "vodka", None).unwrap();
        assert_eq!(m.name, "Menyoo");
        put(&b.join("mods/menyooStuff/Spooner/new.xml"), "<new/>");
        apply(&data, &b, &[(m.clone(), true)]).unwrap();
        assert_eq!(read(&files_dir(&data, &m.id).join("menyooStuff/Spooner/new.xml")), "<new/>");
    }

    #[test]
    fn importing_the_same_mod_again_updates_it_and_keeps_the_old_version() {
        let t = temp("update");
        let data = t.0.join("data");
        let b = vodka_build(&t.0);
        let first = import(&data, &scan_build(&b)[1], None, "vodka", None).unwrap();
        put(&b.join("mods/VarIableWeather.dll"), "weather v2");
        let again = import(&data, &scan_build(&b)[1], None, "vodka", None).unwrap();
        assert_eq!(first.id, again.id);
        assert_eq!(list(&data).len(), 1);
        assert_eq!(read(&files_dir(&data, &again.id).join("VarIableWeather.dll")), "weather v2");
        let old = library_dir(&data).join(OLD_DIR);
        assert_eq!(fs::read_dir(old).unwrap().count(), 1);
    }

    #[test]
    fn a_download_folder_is_read_whatever_its_shape() {
        let t = temp("download");
        let a = t.0.join("a/SomeMod-v2");
        put(&a.join("plugins/thing.asi"), "x");
        assert_eq!(scan_source(&t.0.join("a"))[0].key, "plugins:thing");
        let b = t.0.join("b");
        put(&b.join("cool.asi"), "x");
        put(&b.join("cool.ini"), "y");
        assert_eq!(scan_source(&b)[0].key, "plugins:cool");
        let c = t.0.join("c");
        put(&c.join("other.dll"), "x");
        assert_eq!(scan_source(&c)[0].key, "mods:other");
    }

    #[test]
    fn a_mod_can_be_kept_to_some_builds() {
        let text = r#"{"id":"a-1","name":"A","slot":"mods","key":"mods:a"}"#;
        let mut m: ModMeta = serde_json::from_str(text).unwrap();
        assert!(m.goes_to("lmb") && m.goes_to("vodka"), "a mod saved before this existed goes everywhere");
        assert!(!serde_json::to_string(&m).unwrap().contains("builds"));
        m.builds = Some(vec!["lmb".into()]);
        assert!(m.goes_to("lmb"));
        assert!(!m.goes_to("vodka"));
        let back: ModMeta = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert_eq!(back.builds, m.builds);
    }

    #[test]
    fn removing_keeps_the_files_aside() {
        let t = temp("remove");
        let data = t.0.join("data");
        let b = vodka_build(&t.0);
        let m = import(&data, &scan_build(&b)[1], None, "vodka", None).unwrap();
        remove(&data, &m.id).unwrap();
        assert!(list(&data).is_empty());
        assert_eq!(fs::read_dir(library_dir(&data).join(OLD_DIR)).unwrap().count(), 1);
        assert!(remove(&data, "../x").is_err());
    }
}
