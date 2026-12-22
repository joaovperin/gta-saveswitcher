//! Atualizações dos mods do VISE que têm página no GitHub.
//!
//! A versão instalada é lida do próprio .asi; a mais nova, da última release do GitHub.
//! Atualizar copia só os arquivos do mod pra pasta do VISE. O que vem junto no pacote e pisaria
//! no VISE (ViceHook.dll, xinput1_4.dll, o atualizador do Kerosene) fica de fora, e o que é
//! trocado vai antes para `.saveswitcher-mods-backup\<data>\` dentro da build.

use crate::mods;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Source {
    pub id: &'static str,
    pub name: &'static str,
    pub repo: &'static str,
    pub binary: &'static str,
    /// O texto antes e depois da versão, dentro do .asi.
    marker: (&'static str, &'static str),
    asset: (&'static str, &'static str),
    /// Caminho no pacote -> caminho na pasta do VISE. Terminado em '/' vale pra pasta toda.
    files: &'static [(&'static str, &'static str)],
    skip: &'static [&'static str],
}

pub const SOURCES: &[Source] = &[
    Source {
        id: "kerosene",
        name: "Kerosene",
        repo: "ACDevkit/Kerosene",
        binary: "Kerosene.asi",
        marker: ("KEROSENE-VERSION:", ":"),
        asset: ("Kerosene-", "-larp.zip"),
        files: &[("mods/Kerosene.asi", "plugins/Kerosene.asi"), ("mods/Kerosene/", "plugins/Kerosene/")],
        skip: &["mods/Kerosene/update.bat", "mods/Kerosene/update.sh", "mods/Kerosene/updater/"],
    },
    Source {
        id: "mirror-styles",
        name: "Mirror Styles",
        repo: "Vausito/mirror-styles",
        binary: "mirror.asi",
        marker: ("Mirror Styles ", " loaded"),
        asset: ("Mirror-Styles-", ".zip"),
        files: &[
            ("plugins/mirror", "plugins/mirror"),
            ("scripts/mirror_tracker.luau", "scripts/mirror_tracker.luau"),
            ("scripts/lib/mirror_candidates.luau", "scripts/lib/mirror_candidates.luau"),
        ],
        skip: &[],
    },
];

pub fn source(id: &str) -> Option<&'static Source> {
    SOURCES.iter().find(|s| s.id == id)
}

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

impl Release {
    pub fn version(&self) -> &str {
        self.tag_name.trim_start_matches(['v', 'V'])
    }
}

// ---------------------------------------------------------------- versões

fn find(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    hay.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|i| i + from)
}

fn version_in(bytes: &[u8], (before, after): (&str, &str)) -> Option<String> {
    let mut at = 0;
    while let Some(i) = find(bytes, before.as_bytes(), at) {
        let start = i + before.len();
        let len = bytes[start..]
            .iter()
            .take(40)
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'+'))
            .count();
        let v = &bytes[start..start + len];
        if v.first().is_some_and(|b| b.is_ascii_digit()) && bytes[start + len..].starts_with(after.as_bytes()) {
            return Some(String::from_utf8_lossy(v).to_string());
        }
        at = start;
    }
    None
}

fn binary_path(build: &Path, s: &Source) -> PathBuf {
    mods::slot_dir(build, "plugins").join(s.binary)
}

/// None: não está nessa build. Some(None): está, mas não deu pra ler a versão.
pub fn installed(build: &Path, s: &Source) -> Option<Option<String>> {
    let p = binary_path(build, s);
    if !p.is_file() {
        return None;
    }
    Some(fs::read(p).ok().and_then(|b| version_in(&b, s.marker)))
}

fn parse(v: &str) -> (Vec<u64>, &str) {
    let v = v.split('+').next().unwrap_or("");
    let (core, pre) = v.split_once('-').unwrap_or((v, ""));
    let mut n: Vec<u64> = core.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    n.resize(n.len().max(4), 0);
    (n, pre)
}

/// 0.14.5-alpha < 0.14.5 < 0.15.0
pub fn compare(a: &str, b: &str) -> Ordering {
    let ((na, pa), (nb, pb)) = (parse(a), parse(b));
    na.cmp(&nb).then_with(|| match (pa.is_empty(), pb.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => pa.cmp(pb),
    })
}

// ---------------------------------------------------------------- rede (curl.exe do Windows)

fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let exe = std::env::var_os("SystemRoot")
        .map(|r| PathBuf::from(r).join("System32").join("curl.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("curl.exe"));
    let mut cmd = Command::new(exe);
    cmd.args(["-q", "-sS", "-f", "-L", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "10", "-A", "YAGL"])
        .args(args)
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = cmd.output().map_err(|e| format!("Não deu pra abrir o curl do Windows: {e}"))?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if msg.contains("403") || msg.contains("429") {
        return Err("O GitHub limitou as consultas por agora. Tente de novo mais tarde.".into());
    }
    Err(format!("O GitHub não respondeu: {msg}"))
}

pub fn latest(s: &Source) -> Result<Release, String> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", s.repo);
    let body = curl(&["--max-time", "20", &url])?;
    serde_json::from_slice(&body).map_err(|e| format!("Não entendi a resposta do GitHub: {e}"))
}

fn pick_asset<'a>(s: &Source, r: &'a Release) -> Result<(&'a Asset, String), String> {
    let a = r
        .assets
        .iter()
        .find(|a| a.name.starts_with(s.asset.0) && a.name.ends_with(s.asset.1))
        .ok_or_else(|| format!("A versão {} não tem o arquivo .zip que eu conheço.", r.version()))?;
    if !a.browser_download_url.starts_with(&format!("https://github.com/{}/releases/download/", s.repo)) {
        return Err("O endereço do download não é o da página do mod.".into());
    }
    let sha = a
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .ok_or("O GitHub não informou o SHA-256 do arquivo, então não dá pra conferir o download.")?;
    Ok((a, sha.to_lowercase()))
}

/// Baixa o .zip da release e confere com o SHA-256 que o GitHub publica.
pub fn download(s: &Source, r: &Release, dir: &Path) -> Result<PathBuf, String> {
    let (asset, want) = pick_asset(s, r)?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let zip = dir.join("pacote.zip");
    curl(&["--max-time", "300", "-o", &zip.to_string_lossy(), &asset.browser_download_url])?;
    let bytes = fs::read(&zip).map_err(|e| e.to_string())?;
    let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if got != want {
        return Err("O arquivo baixado não bate com o SHA-256 do GitHub. Nada foi instalado.".into());
    }
    Ok(zip)
}

// ---------------------------------------------------------------- pacote -> pasta do VISE

/// Onde um arquivo do pacote vai parar na pasta do VISE; None é pra ficar de fora.
fn target(s: &Source, rel: &str) -> Option<String> {
    if s.skip.iter().any(|x| rel == *x || (x.ends_with('/') && rel.starts_with(x))) {
        return None;
    }
    s.files.iter().find_map(|(from, to)| {
        if rel == *from {
            return Some(to.to_string());
        }
        if from.ends_with('/') {
            return rel.strip_prefix(from).map(|rest| format!("{to}{rest}"));
        }
        // "plugins/mirror" pega plugins/mirror.asi, plugins/mirror.txt...
        rel.strip_prefix(from)
            .filter(|rest| rest.starts_with('.') && !rest.contains('/'))
            .map(|rest| format!("{to}{rest}"))
    })
}

fn all_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            match e.file_type() {
                Ok(t) if t.is_dir() => todo.push(e.path()),
                Ok(t) if t.is_file() => out.push(e.path()),
                _ => {}
            }
        }
    }
    out.sort();
    out
}

/// (arquivo no pacote, caminho relativo à pasta do VISE). O pacote pode vir dentro de uma pasta só.
fn plan(s: &Source, unpacked: &Path) -> Vec<(PathBuf, String)> {
    let files = all_files(unpacked);
    let main = s
        .files
        .iter()
        .find_map(|(from, _)| files.iter().find(|p| {
            let rel = rel_of(unpacked, p);
            let tail = rel.split_once('/').map(|(_, t)| t).unwrap_or("");
            let named = p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(s.binary));
            named && (rel.starts_with(from) || tail.starts_with(from))
        }));
    let Some(main) = main else { return vec![] };
    // .../mods/X.asi ou .../plugins/X.asi: a raiz é duas pastas acima do .asi.
    let Some(root) = main.parent().and_then(Path::parent) else { return vec![] };
    files
        .iter()
        .filter(|p| p.starts_with(root))
        .filter_map(|p| target(s, &rel_of(root, p)).map(|t| (p.clone(), t)))
        .collect()
}

fn rel_of(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// Troca os arquivos do mod na build. Se algo falhar no meio, volta tudo como estava.
/// Devolve (versão instalada, quantos arquivos mudaram).
pub fn install(s: &Source, unpacked: &Path, build: &Path) -> Result<(String, usize), String> {
    let plugins = mods::slot_dir(build, "plugins");
    let home = plugins.parent().ok_or("Não achei a pasta do VISE nesta build.")?.to_path_buf();
    if !home.join("vise_core.dll").is_file() {
        return Err("Não achei o VISE (vise_core.dll) nesta build.".into());
    }
    let files = plan(s, unpacked);
    let new_asi = files
        .iter()
        .find(|(p, _)| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(s.binary)))
        .ok_or_else(|| format!("O pacote não tem o {} onde eu esperava.", s.binary))?;
    let bytes = fs::read(&new_asi.0).map_err(|e| e.to_string())?;
    let version = version_in(&bytes, s.marker).ok_or_else(|| format!("Não consegui ler a versão do {} novo.", s.binary))?;
    if let Ok(bridge) = fs::read(home.join("ViceHook.dll")) {
        let missing = missing_functions(&bytes, &bridge);
        if !missing.is_empty() {
            return Err(format!(
                "A versão {version} precisa de um VISE mais novo (falta {} no ViceHook.dll dele). Atualize o VISE primeiro.",
                missing.join(", ")
            ));
        }
    }

    let aside = build
        .join(mods::BACKUP_DIR)
        .join(format!("{}-{}", chrono::Utc::now().format("%Y%m%d-%H%M%S"), s.id));
    let mut done: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let result = (|| -> std::io::Result<()> {
        for (src, rel) in &files {
            let dst = match rel.strip_prefix("plugins/") {
                Some(r) => plugins.join(r),
                None => home.join(rel),
            };
            let old = fs::read(&dst).ok();
            if old.is_some() && old == fs::read(src).ok() {
                continue;
            }
            let kept = if dst.exists() {
                let k = aside.join(rel);
                fs::create_dir_all(k.parent().unwrap_or(&aside))?;
                fs::copy(&dst, &k)?;
                Some(k)
            } else {
                fs::create_dir_all(dst.parent().unwrap_or(&home))?;
                None
            };
            done.push((dst.clone(), kept));
            fs::copy(src, &dst)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        let mut stuck = 0;
        for (dst, kept) in done.iter().rev() {
            let back = match kept {
                Some(k) => fs::copy(k, dst).map(|_| ()),
                None if dst.exists() => fs::remove_file(dst),
                None => Ok(()),
            };
            stuck += back.is_err() as usize;
        }
        return Err(if stuck == 0 {
            format!("Não deu pra copiar os arquivos ({e}). Voltei tudo como estava.")
        } else {
            format!("Não deu pra copiar os arquivos ({e}), e {stuck} não voltaram. Os originais estão em {}", aside.display())
        });
    }
    Ok((version, done.len()))
}

// ---------------------------------------------------------------- o .asi novo combina com o ViceHook.dll do VISE?

struct Pe<'a> {
    d: &'a [u8],
    dirs: usize,
    sections: Vec<(usize, usize, usize)>,
}

impl<'a> Pe<'a> {
    fn new(d: &'a [u8]) -> Option<Self> {
        let pe = u32_at(d, 60)?;
        if d.get(pe..pe + 4)? != b"PE\0\0" || u16_at(d, pe + 24)? != 0x20b {
            return None;
        }
        let table = pe + 24 + u16_at(d, pe + 20)?;
        let sections = (0..u16_at(d, pe + 6)?)
            .map(|i| {
                let s = table + 40 * i;
                Some((u32_at(d, s + 12)?, u32_at(d, s + 8)?.max(u32_at(d, s + 16)?), u32_at(d, s + 20)?))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Pe { d, dirs: pe + 24 + 112, sections })
    }
    fn off(&self, rva: usize) -> Option<usize> {
        self.sections.iter().find(|(va, len, _)| rva >= *va && rva < va + len).map(|(va, _, raw)| rva - va + raw)
    }
    fn dir(&self, i: usize) -> Option<usize> {
        self.off(u32_at(self.d, self.dirs + 8 * i).filter(|r| *r != 0)?)
    }
    fn name(&self, rva: usize) -> Option<String> {
        let s = self.d.get(self.off(rva)?..)?;
        Some(String::from_utf8_lossy(&s[..s.iter().position(|b| *b == 0)?]).to_string())
    }
    fn exports(&self) -> Option<HashSet<String>> {
        let e = self.dir(0)?;
        let names = self.off(u32_at(self.d, e + 32)?)?;
        (0..u32_at(self.d, e + 24)?).map(|i| self.name(u32_at(self.d, names + 4 * i)?)).collect()
    }
    fn imports_from(&self, dll: &str) -> Option<Vec<String>> {
        let mut out = Vec::new();
        let mut at = self.dir(1)?;
        loop {
            let name = u32_at(self.d, at + 12)?;
            if name == 0 {
                return Some(out);
            }
            if self.name(name)?.eq_ignore_ascii_case(dll) {
                let thunks = u32_at(self.d, at).filter(|t| *t != 0).or_else(|| u32_at(self.d, at + 16))?;
                let mut t = self.off(thunks)?;
                loop {
                    let v = u64::from_le_bytes(self.d.get(t..t + 8)?.try_into().ok()?);
                    if v == 0 {
                        break;
                    }
                    if v >> 63 == 0 {
                        out.push(self.name(v as usize + 2)?);
                    }
                    t += 8;
                }
            }
            at += 20;
        }
    }
}

fn u16_at(d: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(i..i + 2)?.try_into().ok()?) as usize)
}
fn u32_at(d: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize)
}

/// As funções do ViceHook que o plugin usa e o ViceHook.dll da build não tem. Sem elas o Windows
/// nem carrega o plugin.
fn missing_functions(plugin: &[u8], bridge: &[u8]) -> Vec<String> {
    let need = Pe::new(plugin).and_then(|p| p.imports_from("ViceHook.dll")).unwrap_or_default();
    let Some(have) = Pe::new(bridge).and_then(|p| p.exports()) else { return vec![] };
    need.into_iter().filter(|f| !have.contains(f)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn temp(name: &str) -> Temp {
        let p = std::env::temp_dir().join(format!("yagl-upd-{}-{}", name, crate::fs_utils::random_hex(6)));
        fs::create_dir_all(&p).unwrap();
        Temp(p)
    }
    fn put(p: &Path, text: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    fn read(p: PathBuf) -> String {
        fs::read_to_string(p).unwrap()
    }
    fn lmb(t: &Temp) -> PathBuf {
        let b = t.0.join("lmb");
        put(&b.join("bin/vise_core.dll"), "vise");
        put(&b.join("bin/ViceHook.dll"), "vise bridge");
        put(&b.join("bin/xinput1_4.dll"), "vise proxy");
        put(&b.join("bin/plugins/Kerosene.asi"), "..KEROSENE-VERSION:0.14.2-alpha:..");
        put(&b.join("bin/plugins/Kerosene/settings.ini"), "clean_key=none");
        put(&b.join("bin/plugins/Kerosene/items.txt"), "old items");
        b
    }
    fn kerosene_zip(root: &Path) {
        put(&root.join("bin/xinput1_4.dll"), "their proxy");
        put(&root.join("mods/ViceHook.dll"), "their hook");
        put(&root.join("mods/Kerosene.asi"), "..KEROSENE-VERSION:0.14.5-alpha:..");
        put(&root.join("mods/Kerosene/items.txt"), "new items");
        put(&root.join("mods/Kerosene/update.bat"), "bat");
        put(&root.join("mods/Kerosene/updater/install.bat"), "bat");
    }

    #[test]
    fn versions_are_ordered() {
        assert_eq!(compare("0.14.5-alpha", "0.14.2-alpha"), Ordering::Greater);
        assert_eq!(compare("0.14.10-alpha", "0.14.9-alpha"), Ordering::Greater);
        assert_eq!(compare("1.0.1", "1.0.1"), Ordering::Equal);
        assert_eq!(compare("1.0", "1.0.0"), Ordering::Equal);
        assert_eq!(compare("0.15.0-alpha", "0.15.0"), Ordering::Less);
    }

    #[test]
    fn version_comes_from_the_marker_not_from_other_text() {
        let k = source("kerosene").unwrap();
        assert_eq!(version_in(b"needs 0.14.1 KEROSENE-VERSION:%s: KEROSENE-VERSION:0.14.5-alpha:", k.marker).as_deref(), Some("0.14.5-alpha"));
        let m = source("mirror-styles").unwrap();
        assert_eq!(version_in(b"Mirror Styles tracker\0Mirror Styles 1.0.1 loaded\0", m.marker).as_deref(), Some("1.0.1"));
        assert_eq!(version_in(b"nothing", m.marker), None);
    }

    #[test]
    fn kerosene_update_leaves_vise_and_settings_alone() {
        let t = temp("kero");
        let b = lmb(&t);
        let z = t.0.join("zip");
        kerosene_zip(&z);
        let k = source("kerosene").unwrap();
        assert_eq!(installed(&b, k), Some(Some("0.14.2-alpha".into())));
        assert_eq!(install(k, &z, &b).unwrap(), ("0.14.5-alpha".into(), 2));
        assert_eq!(installed(&b, k), Some(Some("0.14.5-alpha".into())));
        assert_eq!(read(b.join("bin/ViceHook.dll")), "vise bridge");
        assert_eq!(read(b.join("bin/xinput1_4.dll")), "vise proxy");
        assert_eq!(read(b.join("bin/plugins/Kerosene/settings.ini")), "clean_key=none");
        assert_eq!(read(b.join("bin/plugins/Kerosene/items.txt")), "new items");
        assert!(!b.join("bin/plugins/Kerosene/update.bat").exists());
        assert!(!b.join("bin/plugins/Kerosene/updater").exists());
        assert!(!b.join("bin/plugins/ViceHook.dll").exists());
        let kept = all_files(&b.join(mods::BACKUP_DIR));
        assert_eq!(kept.len(), 2);
        assert!(kept.iter().any(|p| fs::read_to_string(p).unwrap().contains("0.14.2")));
    }

    #[test]
    fn mirror_package_inside_a_folder_reaches_plugins_and_scripts() {
        let t = temp("mirror");
        let b = lmb(&t);
        put(&b.join("bin/plugins/mirror.asi"), "Mirror Styles 1.0.1 loaded");
        let z = t.0.join("zip/Mirror-Styles");
        put(&z.join("plugins/mirror.asi"), "Mirror Styles 1.0.2 loaded");
        put(&z.join("plugins/mirror.txt"), "data");
        put(&z.join("scripts/mirror_tracker.luau"), "t");
        put(&z.join("scripts/lib/mirror_candidates.luau"), "c");
        put(&z.join("scripts/lib/vise_helpers.luau"), "not theirs");
        put(&z.join("source/mirror.cpp"), "src");
        let m = source("mirror-styles").unwrap();
        assert_eq!(install(m, &t.0.join("zip"), &b).unwrap(), ("1.0.2".into(), 4));
        assert_eq!(read(b.join("bin/scripts/lib/mirror_candidates.luau")), "c");
        assert!(!b.join("bin/scripts/lib/vise_helpers.luau").exists());
        assert!(!b.join("bin/source").exists());
    }

    #[test]
    fn a_failure_halfway_puts_everything_back() {
        let t = temp("rollback");
        let b = lmb(&t);
        let z = t.0.join("zip");
        kerosene_zip(&z);
        // A folder where a file has to go: the copy fails after Kerosene.asi was replaced.
        put(&z.join("mods/Kerosene/zz.txt"), "x");
        fs::create_dir_all(b.join("bin/plugins/Kerosene/zz.txt")).unwrap();
        let k = source("kerosene").unwrap();
        assert!(install(k, &z, &b).unwrap_err().contains("Voltei tudo"));
        assert_eq!(installed(&b, k), Some(Some("0.14.2-alpha".into())));
        assert_eq!(read(b.join("bin/plugins/Kerosene/items.txt")), "old items");
    }

    #[test]
    fn only_a_hashed_file_from_the_mods_own_page_is_accepted() {
        let k = source("kerosene").unwrap();
        let rel = |url: &str, digest: Option<&str>| Release {
            tag_name: "v0.14.5-alpha".into(),
            published_at: String::new(),
            assets: vec![
                Asset { name: "Kerosene-0.14.5-alpha-victory-darner.zip".into(), browser_download_url: "x".into(), digest: None },
                Asset { name: "Kerosene-0.14.5-alpha-larp.zip".into(), browser_download_url: url.into(), digest: digest.map(Into::into) },
            ],
        };
        let good = "https://github.com/ACDevkit/Kerosene/releases/download/v0.14.5-alpha/Kerosene-0.14.5-alpha-larp.zip";
        assert_eq!(pick_asset(k, &rel(good, Some("sha256:AB"))).unwrap().1, "ab");
        assert!(pick_asset(k, &rel(good, None)).is_err());
        assert!(pick_asset(k, &rel("https://example.com/a.zip", Some("sha256:ab"))).is_err());
    }
}
