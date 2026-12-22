//! Atualizações dos mods que têm página no GitHub.
//!
//! O repositório de cada mod vem do cadastro na biblioteca ou, se a pessoa não disse nada, de
//! KNOWN_REPOS. A versão instalada é lida da própria DLL/ASI: a release mais nova cujo número
//! aparece nela. Se nenhum aparece (versão modificada, por exemplo), só avisamos qual é a última.
//!
//! O Kerosene e o Mirror Styles (SOURCES) têm receita própria, porque o pacote deles traz
//! arquivos fora da pasta do mod. Os outros usam prepare_any.
//!
//! Atualizar copia só os arquivos do mod pra pasta do VISE. O que vem junto no pacote e pisaria
//! no VISE (ViceHook.dll, xinput1_4.dll, o atualizador do Kerosene) fica de fora, e o que é
//! trocado vai antes para `.saveswitcher-mods-backup\<data>\` dentro da build.

use crate::mods;
use serde::{Deserialize, Serialize};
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

#[cfg(test)]
fn source(id: &str) -> Option<&'static Source> {
    SOURCES.iter().find(|s| s.id == id)
}

/// A receita própria de um mod, se o repositório é o que ela conhece.
pub fn recipe(key: &str, repo: &str) -> Option<&'static Source> {
    SOURCES.iter().find(|s| {
        let stem = s.binary.split('.').next().unwrap_or("").to_lowercase();
        key == format!("plugins:{stem}") && s.repo.eq_ignore_ascii_case(repo)
    })
}

const KNOWN_REPOS: &[(&str, &str)] = &[
    ("plugins:kerosene", "ACDevkit/Kerosene"),
    ("plugins:mirror", "Vausito/mirror-styles"),
    ("plugins:vicegaragepics", "vicegarage/ViceGaragePics"),
    ("plugins:gyro-aim", "caitlynfyre/GyroVI"),
    ("mods:menyoodx12", "joeplenty/menyoo-dx12"),
    ("mods:variableweather", "Adstar123/VarIable-Weather-Everywhere"),
];

/// O repositório de um mod: o que a pessoa cadastrou (vazio = nenhum) ou o que já conhecemos.
pub fn repo_of(key: &str, chosen: Option<&str>) -> String {
    chosen
        .or_else(|| KNOWN_REPOS.iter().find(|(k, _)| *k == key).map(|(_, r)| *r))
        .unwrap_or("")
        .to_string()
}

/// O endereço colado vira "dono/nome" no GitHub e "https://site/dono/nome" em outro site (Gitea,
/// Forgejo ou GitLab). Vazio continua vazio.
pub fn parse_repo(text: &str) -> Result<String, String> {
    let bad = || "Use o endereço do repositório, tipo https://github.com/dono/nome. Outros sites (Gitea, Forgejo, GitLab) também servem.".to_string();
    let t = text.trim();
    if t.is_empty() {
        return Ok(String::new());
    }
    let bare = t.strip_prefix("https://").or_else(|| t.strip_prefix("http://"));
    let t = bare.unwrap_or(t);
    let t = t.strip_prefix("www.").unwrap_or(t);
    let path = t.split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
    let parts: Vec<&str> = path.split('/').collect();
    let ok = |s: &str| {
        !s.is_empty() && s.len() <= 100 && s != "." && s != ".." && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if bare.is_none() && parts.len() == 2 && !parts[0].eq_ignore_ascii_case("github.com") {
        let name = parts[1].trim_end_matches(".git");
        return if ok(parts[0]) && ok(name) { Ok(format!("{}/{name}", parts[0])) } else { Err(bad()) };
    }
    let host = parts[0].to_lowercase();
    let (name, port) = host.split_once(':').unwrap_or((&host, "443"));
    if !ok(name) || !name.contains('.') || port.parse::<u16>().is_err() {
        return Err(bad());
    }
    // No GitLab um projeto pode ficar dentro de grupos: o endereço dele vai até o "/-/".
    let end = parts.iter().position(|p| *p == "-").unwrap_or(if is_gitlab(&host) { parts.len() } else { parts.len().min(3) });
    let mut names: Vec<&str> = parts[1..end].to_vec();
    if let Some(last) = names.last_mut() {
        *last = last.trim_end_matches(".git");
    }
    if names.len() < 2 || !names.iter().all(|n| ok(n)) {
        return Err(bad());
    }
    let names = names.join("/");
    Ok(if host == "github.com" { names } else { format!("https://{host}/{names}") })
}

fn is_gitlab(host: &str) -> bool {
    host.split('.').any(|p| p == "gitlab")
}

/// Fora do GitHub, o site e o caminho do repositório.
fn elsewhere(repo: &str) -> Option<(&str, &str)> {
    repo.strip_prefix("https://")?.split_once('/')
}

/// O endereço da página de um repositório.
pub fn repo_url(repo: &str) -> String {
    match elsewhere(repo) {
        Some(_) => repo.to_string(),
        None => format!("https://github.com/{repo}"),
    }
}

/// A página de versões de um repositório.
pub fn releases_url(repo: &str) -> String {
    let gitlab = elsewhere(repo).is_some_and(|(host, _)| is_gitlab(host));
    format!("{}{}", repo_url(repo), if gitlab { "/-/releases" } else { "/releases" })
}

fn gitlab_api(host: &str, path: &str) -> String {
    format!("https://{host}/api/v4/projects/{}/releases?per_page=60", path.replace('/', "%2F"))
}

/// Onde perguntar as versões, na ordem em que vale tentar.
fn api_urls(repo: &str) -> Vec<String> {
    let Some((host, path)) = elsewhere(repo) else {
        return vec![format!("https://api.github.com/repos/{repo}/releases?per_page=60")];
    };
    if is_gitlab(host) {
        return vec![gitlab_api(host, path)];
    }
    // Pelo endereço não dá pra saber: a maioria é Gitea ou Forgejo, mas pode ser um GitLab.
    vec![format!("https://{host}/api/v1/repos/{path}/releases?limit=50"), gitlab_api(host, path)]
}

/// A lista de versões do GitHub, do Gitea e do Forgejo é igual; a do GitLab tem outro formato.
fn read_releases(body: &[u8]) -> Result<Vec<Release>, String> {
    let bad = |e: serde_json::Error| format!("Não entendi a resposta do site: {e}");
    let v: serde_json::Value = serde_json::from_slice(body).map_err(bad)?;
    let gitlab = v.get(0).is_some_and(|r| r.get("released_at").is_some());
    if !gitlab {
        return serde_json::from_value(v).map_err(bad);
    }
    let text = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
    Ok(v.as_array()
        .into_iter()
        .flatten()
        .map(|r| Release {
            tag_name: text(&r["tag_name"]),
            published_at: text(&r["released_at"]),
            draft: r["upcoming_release"].as_bool().unwrap_or(false),
            // O GitLab não marca prévia: vale o que o número diz (1.0-rc.1).
            prerelease: text(&r["tag_name"]).contains('-'),
            assets: r["assets"]["links"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| Asset { name: text(&a["name"]), browser_download_url: text(&a["direct_asset_url"]), digest: None })
                .collect(),
        })
        .collect())
}

/// O SHA-256 de um arquivo numa lista tipo SHA256SUMS ("<hash>  nome" ou "<hash> *nome").
fn sum_of(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (hash, file) = l.trim().split_once(char::is_whitespace)?;
        let file = file.trim().trim_start_matches('*').trim_start_matches("./");
        (file == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then(|| format!("sha256:{}", hash.to_lowercase()))
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub published_at: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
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

/// O número está escrito no arquivo, sozinho? "0.4.2-meu", "0.4.21" e "lib-0.4.2\src" não contam.
fn names_version(bytes: &[u8], v: &str) -> bool {
    let mut at = 0;
    while let Some(i) = find(bytes, v.as_bytes(), at) {
        let end = i + v.len();
        let before = match i.checked_sub(1).map(|p| bytes[p]) {
            None | Some(b'v' | b'V') => true,
            Some(b) => !(b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'/' | b'\\')),
        };
        let after = match bytes.get(end) {
            None => true,
            Some(b'.') => !bytes.get(end + 1).is_some_and(|b| b.is_ascii_alphanumeric()),
            Some(b) => !(b.is_ascii_alphanumeric() || matches!(b, b'-' | b'+' | b'_' | b'/' | b'\\')),
        };
        if before && after {
            return true;
        }
        at = i + 1;
    }
    false
}

/// A release mais nova cujo número aparece na DLL/ASI.
pub fn version_among(bytes: &[u8], releases: &[Release]) -> Option<String> {
    let mut numbers: Vec<&str> = releases
        .iter()
        .map(|r| r.version())
        .filter(|v| v.contains('.') && v.starts_with(|c: char| c.is_ascii_digit()))
        .collect();
    // Da mais nova pra mais antiga: um mod em dia é resolvido na primeira leitura.
    numbers.sort_by(|a, b| compare(b, a));
    numbers.into_iter().find(|v| names_version(bytes, v)).map(str::to_string)
}

/// A última versão publicada; prévia só se não houver outra.
pub fn newest(releases: &[Release]) -> Option<&Release> {
    let best = |pre: bool| {
        releases
            .iter()
            .filter(|r| !r.draft && r.prerelease == pre)
            .max_by(|a, b| compare(a.version(), b.version()).then_with(|| a.published_at.cmp(&b.published_at)))
    };
    best(false).or_else(|| best(true))
}

#[cfg(test)]
fn binary_path(build: &Path, s: &Source) -> PathBuf {
    mods::slot_dir(build, "plugins").join(s.binary)
}

/// None: não está nessa build. Some(None): está, mas não deu pra ler a versão.
#[cfg(test)]
fn installed(build: &Path, s: &Source) -> Option<Option<String>> {
    let p = binary_path(build, s);
    if !p.is_file() {
        return None;
    }
    Some(fs::read(p).ok().and_then(|b| version_in(&b, s.marker)))
}

/// A versão da DLL/ASI numa pasta, pela receita ou pelos números das releases.
pub fn version_of(dir: &Path, binary: &str, recipe: Option<&Source>, releases: &[Release]) -> Option<String> {
    let bytes = fs::read(dir.join(binary)).ok()?;
    match recipe {
        Some(s) => version_in(&bytes, s.marker),
        None => version_among(&bytes, releases),
    }
}

/// "update", "current" ou "unknown" (modificado ou sem número: não dá pra comparar nem trocar).
pub fn state_of(have: Option<&str>, newest: &Release, has_recipe: bool) -> &'static str {
    match have {
        Some(v) if compare(v, newest.version()).is_ge() => "current",
        None if !has_recipe => "unknown",
        _ => "update",
    }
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

pub fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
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
    Err(curl_error(String::from_utf8_lossy(&out.stderr).trim()))
}

const LIMITED: &str = "O site limitou as consultas por agora. Tente de novo mais tarde.";

fn curl_error(msg: &str) -> String {
    if msg.contains("403") || msg.contains("429") {
        return LIMITED.into();
    }
    if msg.contains("451") {
        return "O site tirou esse repositório do ar.".into();
    }
    if msg.contains("404") {
        return "Não achei esse repositório (ou ele é privado).".into();
    }
    format!("O site não respondeu: {msg}")
}

pub fn is_limited(error: &str) -> bool {
    error == LIMITED
}

// A lista de versões vem da API, que sem login só aceita 60 consultas por hora. A página
// "releases/latest" não tem esse limite e diz qual é a última: a lista só é pedida de novo
// quando a última muda, e fica guardada em `releases\` na pasta de dados.

/// ".../releases/tag/v1.2" -> "v1.2". Quem não publicou nada cai em ".../releases".
fn tag_in(url: &str) -> Option<String> {
    url.split_once("/releases/tag/").map(|(_, t)| t.to_string()).filter(|t| !t.is_empty())
}

pub fn latest_tag(repo: &str) -> Result<Option<String>, String> {
    let url = format!("https://github.com/{repo}/releases/latest");
    let end = curl(&["--max-time", "20", "-I", "-o", "NUL", "-w", "%{url_effective}", &url])?;
    Ok(tag_in(String::from_utf8_lossy(&end).trim()))
}

#[derive(Serialize, Deserialize)]
struct Kept {
    tag: String,
    releases: Vec<Release>,
}

fn kept(file: &Path) -> Option<Kept> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

fn cache_file(data_dir: &Path, repo: &str) -> PathBuf {
    data_dir.join("releases").join(format!("{}.json", repo.trim_start_matches("https://").replace(['/', ':'], "__").to_lowercase()))
}

fn cached(file: &Path, tag: Option<&str>, ask: impl FnOnce() -> Result<Vec<Release>, String>) -> Result<Vec<Release>, String> {
    if let Some(k) = kept(file).filter(|k| Some(k.tag.as_str()) == tag) {
        return Ok(k.releases);
    }
    let list = ask()?;
    if let Some(tag) = tag.filter(|t| list.iter().any(|r| r.tag_name == *t)) {
        let k = Kept { tag: tag.into(), releases: list.clone() };
        // Sem conseguir guardar, só pergunta de novo na próxima.
        let _ = file.parent().map(fs::create_dir_all);
        let _ = serde_json::to_vec(&k).map(|b| fs::write(file, b));
    }
    Ok(list)
}

/// As versões de um repositório cuja última já se sabe qual é.
pub fn releases_at(data_dir: &Path, repo: &str, tag: Option<&str>) -> Result<Vec<Release>, String> {
    cached(&cache_file(data_dir, repo), tag, || releases(repo))
}

pub struct Known {
    pub releases: Vec<Release>,
    /// Por que a lista não veio inteira. Aí ela tem a última versão e as que já se conhecia, e só
    /// serve pra quem sabe dizer a própria versão.
    pub missing: Option<String>,
}

fn known(file: &Path, tag: Option<&str>, ask: impl FnOnce() -> Result<Vec<Release>, String>) -> Result<Known, String> {
    let error = match cached(file, tag, ask) {
        Ok(releases) => return Ok(Known { releases, missing: None }),
        Err(e) => e,
    };
    let Some(tag) = tag else { return Err(error) };
    let last = Release { tag_name: tag.into(), published_at: String::new(), draft: false, prerelease: false, assets: Vec::new() };
    let before = kept(file).map(|k| k.releases).unwrap_or_default();
    Ok(Known { releases: std::iter::once(last).chain(before).collect(), missing: Some(error) })
}

/// As versões de um repositório, pra conferir.
pub fn known_releases(data_dir: &Path, repo: &str) -> Result<Known, String> {
    if elsewhere(repo).is_some() {
        return releases(repo).map(|releases| Known { releases, missing: None });
    }
    known(&cache_file(data_dir, repo), latest_tag(repo)?.as_deref(), || releases(repo))
}

/// As versões de um repositório, pra baixar: pergunta de novo, porque um arquivo pode ter sido
/// trocado na mesma versão. Se o GitHub não responde, vale a lista da última conferência.
pub fn fresh_releases(data_dir: &Path, repo: &str) -> Result<Vec<Release>, String> {
    if elsewhere(repo).is_some() {
        let mut list = releases(repo)?;
        add_sums(&mut list);
        return Ok(list);
    }
    releases(repo).or_else(|e| kept(&cache_file(data_dir, repo)).map(|k| k.releases).ok_or(e))
}

/// Fora do GitHub o site não informa o SHA-256; muitos projetos publicam uma lista junto da versão.
fn add_sums(list: &mut [Release]) {
    let Some(tag) = newest(list).map(|r| r.tag_name.clone()) else { return };
    let Some(r) = list.iter_mut().find(|r| r.tag_name == tag) else { return };
    let Some(url) = r.assets.iter().find(|a| a.name.to_lowercase().contains("sha256")).map(|a| a.browser_download_url.clone()) else { return };
    let Ok(sums) = curl(&["--max-time", "20", "--max-filesize", "1000000", &url]) else { return };
    let sums = String::from_utf8_lossy(&sums);
    for a in r.assets.iter_mut().filter(|a| a.digest.is_none()) {
        a.digest = sum_of(&sums, &a.name);
    }
}

fn releases(repo: &str) -> Result<Vec<Release>, String> {
    let mut first = None;
    for url in api_urls(repo) {
        match curl(&["--max-time", "20", &url]).and_then(|b| read_releases(&b)) {
            Ok(list) if newest(&list).is_none() => return Err("Esse repositório não publica versões (releases).".into()),
            Ok(list) => return Ok(list),
            Err(e) => first = first.or(Some(e)),
        }
    }
    Err(first.unwrap_or_default())
}

fn pick_asset<'a>(s: &Source, r: &'a Release) -> Result<(&'a Asset, String), String> {
    let a = r
        .assets
        .iter()
        .find(|a| a.name.starts_with(s.asset.0) && a.name.ends_with(s.asset.1))
        .ok_or_else(|| format!("A versão {} não tem o arquivo .zip que eu conheço.", r.version()))?;
    checked(s.repo, a)
}

/// Só vale arquivo da página do próprio mod. No GitHub o SHA-256 é obrigatório; em outro site ele
/// vem vazio quando o projeto não publica.
pub fn checked<'a>(repo: &str, a: &'a Asset) -> Result<(&'a Asset, String), String> {
    let other = elsewhere(repo).is_some();
    let base = repo_url(repo).to_lowercase();
    let url = a.browser_download_url.to_lowercase();
    let own = |p: &str| url.starts_with(&format!("{base}{p}"));
    if !own("/releases/download/") && !(other && own("/-/")) {
        return Err("O endereço do download não é o da página do mod.".into());
    }
    match a.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")) {
        Some(sha) => Ok((a, sha.to_lowercase())),
        None if other => Ok((a, String::new())),
        None => Err("O GitHub não informou o SHA-256 do arquivo, então não dá pra conferir o download.".into()),
    }
}

/// O arquivo de um mod sem receita: o único .zip; se há vários (um por port, por exemplo), a
/// DLL/ASI solta; sem ela, o único .zip que começa com o nome do mod.
fn pick_any<'a>(repo: &str, binary: &str, r: &'a Release) -> Result<(&'a Asset, String), String> {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let stem = plain(binary.rsplit_once('.').map(|(s, _)| s).unwrap_or(binary));
    let zips: Vec<&Asset> = r.assets.iter().filter(|a| a.name.to_lowercase().ends_with(".zip")).collect();
    let named: Vec<&Asset> = zips.iter().copied().filter(|a| plain(&a.name).starts_with(&stem)).collect();
    let one = |v: &[&'a Asset]| if v.len() == 1 { Some(v[0]) } else { None };
    let loose = r.assets.iter().find(|a| a.name.eq_ignore_ascii_case(binary));
    let a = one(&zips)
        .or(loose)
        .or_else(|| one(&named))
        .ok_or_else(|| format!("A versão {} não tem um arquivo que eu saiba escolher sozinho. Baixe pela página do mod.", r.version()))?;
    checked(repo, a)
}

pub enum Pick<'a> {
    One(&'a Asset, String),
    /// Mais de um serve: os nomes, pra pessoa escolher.
    Many(Vec<String>),
}

/// O arquivo de um mod que ainda não está na biblioteca.
pub fn pick_new<'a>(repo: &str, r: &'a Release, wanted: Option<&str>) -> Result<Pick<'a>, String> {
    if let Some(s) = SOURCES.iter().find(|s| s.repo.eq_ignore_ascii_case(repo)) {
        return pick_asset(s, r).map(|(a, sha)| Pick::One(a, sha));
    }
    let usable: Vec<&Asset> = r
        .assets
        .iter()
        .filter(|a| [".zip", ".dll", ".asi"].iter().any(|e| a.name.to_lowercase().ends_with(e)))
        .filter(|a| wanted.map_or(true, |w| a.name == w))
        .collect();
    match usable[..] {
        [] => Err(format!("A versão {} não tem um .zip, .dll ou .asi pra baixar. Veja na página do mod.", r.version())),
        [a] => checked(repo, a).map(|(a, sha)| Pick::One(a, sha)),
        _ => Ok(Pick::Many(usable.iter().map(|a| a.name.clone()).collect())),
    }
}

pub fn download(s: &Source, r: &Release, dir: &Path) -> Result<PathBuf, String> {
    let (asset, want) = pick_asset(s, r)?;
    fetch(asset, &want, dir)
}

pub fn download_any(repo: &str, binary: &str, r: &Release, dir: &Path) -> Result<PathBuf, String> {
    let (asset, want) = pick_any(repo, binary, r)?;
    fetch(asset, &want, dir)
}

/// Baixa o arquivo da release e confere com o SHA-256 publicado, se houver um.
pub fn fetch(asset: &Asset, want: &str, dir: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let zip = dir.join(if asset.name.to_lowercase().ends_with(".zip") { "pacote.zip" } else { "pacote.bin" });
    curl(&["--max-time", "300", "-o", &zip.to_string_lossy(), &asset.browser_download_url])?;
    let bytes = fs::read(&zip).map_err(|e| e.to_string())?;
    let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if !want.is_empty() && got != want {
        return Err("O arquivo baixado não bate com o SHA-256 publicado. Nada foi instalado.".into());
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

/// Uma troca já conferida, que ainda não mexeu em nada.
#[derive(Debug)]
pub struct Ready {
    build: PathBuf,
    label: String,
    files: Vec<(PathBuf, PathBuf, String)>,
    pub version: String,
}

impl Ready {
    /// Troca os arquivos. Se algo falhar no meio, volta tudo como estava.
    /// Devolve quantos arquivos mudaram.
    pub fn commit(&self) -> Result<usize, String> {
        swap(&self.build, &self.label, &self.files)
    }
}

/// Separa e confere os arquivos de um mod com receita pra uma build.
pub fn prepare(s: &Source, unpacked: &Path, build: &Path) -> Result<Ready, String> {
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
    fits_vise(&bytes, &home, &version)?;
    let moves: Vec<_> = files
        .into_iter()
        .map(|(src, rel)| {
            let dst = match rel.strip_prefix("plugins/") {
                Some(r) => plugins.join(r),
                None => home.join(&rel),
            };
            (src, dst, rel)
        })
        .collect();
    Ok(Ready { build: build.to_path_buf(), label: s.id.into(), files: moves, version })
}

fn fits_vise(plugin: &[u8], home: &Path, version: &str) -> Result<(), String> {
    let Ok(bridge) = fs::read(home.join("ViceHook.dll")) else { return Ok(()) };
    let missing = missing_functions(plugin, &bridge);
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "A versão {version} precisa de um VISE mais novo (falta {} no ViceHook.dll dele). Atualize o VISE primeiro.",
        missing.join(", ")
    ))
}

/// A pasta de uma DLL/ASI do pacote vem junto com scripts do VISE?
fn brings_scripts(from: &Path, unpacked: &Path) -> bool {
    let beside = [Some(from), from.parent().filter(|p| p.starts_with(unpacked))];
    beside.into_iter().flatten().any(|d| !all_files(&d.join("scripts")).is_empty())
}

/// Põe em `out` o que a biblioteca pode guardar de um pacote baixado: pastas mods/plugins.
pub fn library_layout(repo: &str, unpacked: &Path, out: &Path) -> Result<(), String> {
    let refuse = || "Esse mod também traz scripts do VISE, que a biblioteca não guarda. Instale na build pela página do mod.".to_string();
    if let Some(s) = SOURCES.iter().find(|s| s.repo.eq_ignore_ascii_case(repo)) {
        let files = plan(s, unpacked);
        if files.is_empty() {
            return Err(format!("O pacote não tem o {} onde eu esperava.", s.binary));
        }
        if files.iter().any(|(_, rel)| !rel.starts_with("plugins/")) {
            return Err(refuse());
        }
        return files.iter().try_for_each(|(src, rel)| mods::copy_tree(src, &out.join(rel)));
    }
    let asi = all_files(unpacked).into_iter().find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("asi")));
    if asi.is_some_and(|p| brings_scripts(p.parent().unwrap_or(unpacked), unpacked)) {
        return Err(refuse());
    }
    mods::copy_tree(unpacked, out)
}

/// Separa e confere os arquivos de um mod sem receita: a DLL/ASI e o que mora com ela na mesma
/// pasta do pacote. Config que já existe na build fica de fora.
pub fn prepare_any(key: &str, binary: &str, version: &str, unpacked: &Path, build: &Path) -> Result<Ready, String> {
    let slot = key.split(':').next().unwrap_or("mods");
    let new = all_files(unpacked)
        .into_iter()
        .filter(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(binary)))
        .min_by_key(|p| {
            let in_slot = p.parent().and_then(Path::file_name).is_some_and(|n| n.eq_ignore_ascii_case(slot));
            (!in_slot, p.components().count())
        })
        .ok_or_else(|| format!("O pacote da versão {version} não tem o {binary}."))?;
    let bytes = fs::read(&new).map_err(|e| e.to_string())?;
    if !names_version(&bytes, version) {
        return Err(format!("O {binary} do pacote não diz que é a versão {version}, então não instalei."));
    }
    let from = new.parent().unwrap_or(unpacked);
    if slot == "plugins" && brings_scripts(from, unpacked) {
        return Err(format!("A versão {version} também traz scripts do VISE, que eu não sei instalar sozinho. Baixe pela página do mod."));
    }
    let to = mods::slot_dir(build, slot);
    if slot == "plugins" {
        fits_vise(&bytes, to.parent().unwrap_or(build), version)?;
    }
    let cand = mods::scan_slot(from, slot)
        .into_iter()
        .find(|c| c.key == key)
        .ok_or_else(|| format!("O pacote da versão {version} não tem o {binary}."))?;
    let mut moves = Vec::new();
    for entry in &cand.entries {
        let p = from.join(entry);
        let files = if p.is_dir() { all_files(&p) } else { vec![p] };
        for src in files {
            let rel = rel_of(from, &src);
            let dst = to.join(&rel);
            if !(mods::is_config(&src) && dst.exists()) {
                moves.push((src, dst, format!("{slot}/{rel}")));
            }
        }
    }
    Ok(Ready { build: build.to_path_buf(), label: key.replace(':', "-"), files: moves, version: version.to_string() })
}

/// Copia (origem, destino, nome no backup). O que é trocado vai antes pro backup da build e, se
/// algo falhar no meio, tudo volta. Devolve quantos arquivos mudaram.
fn swap(build: &Path, label: &str, files: &[(PathBuf, PathBuf, String)]) -> Result<usize, String> {
    let aside = build
        .join(mods::BACKUP_DIR)
        .join(format!("{}-{}", chrono::Utc::now().format("%Y%m%d-%H%M%S"), label));
    let mut done: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let result = (|| -> std::io::Result<()> {
        for (src, dst, rel) in files {
            let old = fs::read(dst).ok();
            if old.is_some() && old == fs::read(src).ok() {
                continue;
            }
            let kept = if dst.exists() {
                let k = aside.join(rel);
                fs::create_dir_all(k.parent().unwrap_or(&aside))?;
                fs::copy(dst, &k)?;
                Some(k)
            } else {
                fs::create_dir_all(dst.parent().unwrap_or(build))?;
                None
            };
            done.push((dst.clone(), kept));
            fs::copy(src, dst)?;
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
    Ok(done.len())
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
    fn rel(tag: &str) -> Release {
        serde_json::from_value(serde_json::json!({ "tag_name": tag, "published_at": "2026-12-22T00:00:00Z" })).unwrap()
    }

    #[test]
    fn the_latest_tag_comes_from_where_the_page_ends_up() {
        let at = |u: &str| tag_in(u);
        assert_eq!(at("https://github.com/a/b/releases/tag/v1.0.18").as_deref(), Some("v1.0.18"));
        assert_eq!(at("https://github.com/novo-dono/b/releases/tag/0.14.5-alpha").as_deref(), Some("0.14.5-alpha"));
        // Sem release publicada (ou só prévias) a página cai na lista.
        assert_eq!(at("https://github.com/a/b/releases"), None);
        assert_eq!(at("https://github.com/a/b/releases/tag/"), None);
    }

    #[test]
    fn the_list_is_asked_again_only_when_the_tag_changes() {
        let t = temp("cache");
        let f = t.0.join("releases/a__b.json");
        let asked = std::cell::Cell::new(0);
        let ask = |tags: &[&str]| {
            asked.set(asked.get() + 1);
            Ok(tags.iter().map(|x| rel(x)).collect::<Vec<_>>())
        };
        assert_eq!(cached(&f, Some("v1"), || ask(&["v1"])).unwrap().len(), 1);
        let again = cached(&f, Some("v1"), || ask(&["v1"])).unwrap();
        assert_eq!((asked.get(), again[0].version(), again[0].published_at.as_str()), (1, "1", "2026-12-22T00:00:00Z"));
        assert_eq!(cached(&f, Some("v2"), || ask(&["v2", "v1"])).unwrap().len(), 2);
        assert_eq!(asked.get(), 2);
        // Sem saber a última, pergunta sempre.
        cached(&f, None, || ask(&["v2"])).unwrap();
        assert_eq!(asked.get(), 3);
    }

    #[test]
    fn a_bad_answer_is_not_kept() {
        let t = temp("cache-ruim");
        let f = t.0.join("a__b.json");
        assert!(cached(&f, Some("v1"), || Err("caiu".into())).is_err());
        // A lista ainda não tem a versão que a página mostra: vale agora, mas não fica guardada.
        assert_eq!(cached(&f, Some("v2"), || Ok(vec![rel("v1")])).unwrap()[0].version(), "1");
        assert_eq!(cached(&f, Some("v2"), || Ok(vec![rel("v2")])).unwrap()[0].version(), "2");
        fs::write(&f, "lixo").unwrap();
        assert_eq!(cached(&f, Some("v2"), || Ok(vec![rel("v2")])).unwrap()[0].version(), "2");
    }

    #[test]
    fn without_the_list_the_latest_tag_still_helps() {
        let t = temp("sem-lista");
        let f = t.0.join("a__b.json");
        let no = || Err(LIMITED.to_string());
        // Nunca viu a lista: só sabe a última.
        let k = known(&f, Some("v2"), no).unwrap();
        assert_eq!(newest(&k.releases).unwrap().version(), "2");
        assert_eq!(k.missing.as_deref(), Some(LIMITED));
        // Já viu a lista de antes: ela continua valendo, com a última por cima.
        cached(&f, Some("v1"), || Ok(vec![rel("v1")])).unwrap();
        let k = known(&f, Some("v2"), no).unwrap();
        assert_eq!(k.releases.iter().map(|r| r.version()).collect::<Vec<_>>(), ["2", "1"]);
        // Com a lista, nada falta. Sem a última e sem lista, é erro.
        assert!(known(&f, Some("v1"), no).unwrap().missing.is_none());
        assert!(known(&f, None, no).is_err());
    }

    #[test]
    fn a_limited_answer_is_told_apart() {
        assert!(is_limited(&curl_error("curl: (22) The requested URL returned error: 403")));
        assert!(is_limited(&curl_error("curl: (22) The requested URL returned error: 429")));
        assert!(!is_limited(&curl_error("curl: (22) The requested URL returned error: 404")));
        assert!(!is_limited(&curl_error("curl: (6) Could not resolve host: github.com")));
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
            draft: false,
            prerelease: false,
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

    fn install(s: &Source, unpacked: &Path, build: &Path) -> Result<(String, usize), String> {
        let r = prepare(s, unpacked, build)?;
        r.commit().map(|n| (r.version.clone(), n))
    }
    fn install_any(key: &str, binary: &str, version: &str, unpacked: &Path, build: &Path) -> Result<usize, String> {
        prepare_any(key, binary, version, unpacked, build)?.commit()
    }

    // ---- qualquer mod com repositório

    fn release(repo: &str, tag: &str, assets: &[&str]) -> Release {
        Release {
            tag_name: tag.into(),
            published_at: String::new(),
            draft: false,
            prerelease: false,
            assets: assets
                .iter()
                .map(|n| Asset {
                    name: n.to_string(),
                    browser_download_url: format!("https://github.com/{repo}/releases/download/{tag}/{n}"),
                    digest: Some("sha256:AB".into()),
                })
                .collect(),
        }
    }

    #[test]
    fn a_repository_can_be_pasted_in_any_usual_form() {
        for t in ["Vausito/mirror-styles", "https://github.com/Vausito/mirror-styles", " github.com/Vausito/mirror-styles.git ", "https://www.github.com/Vausito/mirror-styles/releases/tag/v1?x=1#y"] {
            assert_eq!(parse_repo(t).unwrap(), "Vausito/mirror-styles", "{t}");
        }
        assert_eq!(parse_repo("  ").unwrap(), "");
        for t in ["mirror", "a/..", "a b/c", "https://github.com/a", "github.com/a"] {
            assert!(parse_repo(t).is_err(), "{t}");
        }
    }

    #[test]
    fn what_the_user_typed_wins_over_the_known_repository() {
        assert_eq!(repo_of("mods:menyoodx12", None), "joeplenty/menyoo-dx12");
        assert_eq!(repo_of("mods:menyoodx12", Some("me/fork")), "me/fork");
        assert_eq!(repo_of("mods:menyoodx12", Some("")), "");
        assert_eq!(repo_of("mods:whatever", None), "");
    }

    #[test]
    fn installed_version_is_the_newest_release_named_in_the_file() {
        let r: Vec<_> = ["v0.4.10", "v0.4.2", "v0.4.1"].iter().map(|t| release("a/b", t, &[])).collect();
        assert_eq!(version_among(b"x\0" as &[u8], &r), None);
        assert_eq!(version_among(b"\0old 0.4.1\0GyroVI 0.4.2\0", &r).as_deref(), Some("0.4.2"));
        assert_eq!(version_among(b"Attachv4.3.1 Universal", &[release("a/b", "v4.3.1", &[])]).as_deref(), Some("4.3.1"));
        // A changed build, a longer number and a library's folder are not that release.
        assert_eq!(version_among(b"GyroVI 0.4.2-phone.8, \x000.4.21\x001.0.4.2\0lib-0.4.1\\src\0", &r), None);
    }

    #[test]
    fn newest_release_skips_drafts_and_previews() {
        let mut a = release("a/b", "v2.0.0", &[]);
        a.prerelease = true;
        let mut b = release("a/b", "v3.0.0", &[]);
        b.draft = true;
        let list = vec![b, a.clone(), release("a/b", "v1.9.0", &[]), release("a/b", "v1.10.0", &[])];
        assert_eq!(newest(&list).unwrap().version(), "1.10.0");
        assert_eq!(newest(&[a]).unwrap().version(), "2.0.0");
        assert!(newest(&[]).is_none());
    }

    #[test]
    fn the_right_file_is_picked_among_many() {
        let pick = |bin: &str, names: &[&str]| pick_any("a/b", bin, &release("a/b", "v1", names)).map(|(a, _)| a.name.clone());
        assert_eq!(pick("ViceGaragePics.asi", &["ViceGaragePics-0.3.1.zip"]).unwrap(), "ViceGaragePics-0.3.1.zip");
        assert_eq!(pick("MenyooDX12.dll", &["Menyoo-Online-v4.zip", "Menyoo-DX12-v4.zip", "server.tar.gz"]).unwrap(), "Menyoo-DX12-v4.zip");
        // Two packages for different ports: the loose DLL is the one that is surely right.
        assert_eq!(
            pick("VarIableWeather.dll", &["VarIable-Weather-Everywhere-0.2.3.zip", "VarIableWeather-v0.2.3-pengvin.zip", "VarIableWeather.dll"]).unwrap(),
            "VarIableWeather.dll"
        );
        assert!(pick("x.dll", &["a.zip", "b.zip"]).is_err());
        assert!(pick("x.dll", &[]).is_err());
        assert!(pick_any("other/repo", "x.dll", &release("a/b", "v1", &["x.zip"])).is_err());
    }

    #[test]
    fn any_mod_updates_and_keeps_its_settings() {
        let t = temp("any");
        let b = t.0.join("vodka");
        put(&b.join("mods/Rain.dll"), "Rain 1.0.0\0");
        put(&b.join("mods/Rain.ini"), "mine");
        let z = t.0.join("zip/Rain-1.1");
        put(&z.join("README.md"), "read");
        put(&z.join("mods/rain.dll"), "Rain 1.1.0\0");
        put(&z.join("mods/Rain.ini"), "default");
        put(&z.join("mods/RainStuff/a.txt"), "a");
        put(&z.join("mods/Other.dll"), "not asked for");
        assert_eq!(install_any("mods:rain", "Rain.dll", "1.1.0", &t.0.join("zip"), &b).unwrap(), 2);
        assert_eq!(read(b.join("mods/Rain.dll")), "Rain 1.1.0\0");
        assert_eq!(read(b.join("mods/Rain.ini")), "mine");
        assert_eq!(read(b.join("mods/RainStuff/a.txt")), "a");
        assert!(!b.join("mods/Other.dll").exists());
        assert!(!b.join("mods/README.md").exists());
        let kept = all_files(&b.join(mods::BACKUP_DIR));
        assert_eq!(kept.len(), 1);
        assert_eq!(fs::read_to_string(&kept[0]).unwrap(), "Rain 1.0.0\0");
    }

    #[test]
    fn a_mod_is_only_behind_when_we_know_its_version() {
        let r = release("a/b", "v1.2.0", &[]);
        assert_eq!(state_of(Some("1.2.0"), &r, false), "current");
        assert_eq!(state_of(Some("1.3.0"), &r, false), "current");
        assert_eq!(state_of(Some("1.1.9"), &r, false), "update");
        assert_eq!(state_of(None, &r, false), "unknown");
        // Com receita própria dá pra atualizar mesmo sem ler a versão.
        assert_eq!(state_of(None, &r, true), "update");
    }

    #[test]
    fn a_package_that_does_not_fit_changes_nothing_until_committed() {
        let t = temp("ready");
        let b = t.0.join("vodka");
        put(&b.join("mods/Rain.dll"), "Rain 1.0.0\0");
        put(&t.0.join("zip/mods/Rain.dll"), "Rain 1.1.0\0");
        let ready = prepare_any("mods:rain", "Rain.dll", "1.1.0", &t.0.join("zip"), &b).unwrap();
        assert_eq!(read(b.join("mods/Rain.dll")), "Rain 1.0.0\0");
        assert_eq!(ready.commit().unwrap(), 1);
        assert_eq!(read(b.join("mods/Rain.dll")), "Rain 1.1.0\0");
    }

    #[test]
    fn adding_from_github_asks_when_there_is_more_than_one_file() {
        let pick = |names: &[&str], wanted: Option<&str>| match pick_new("a/b", &release("a/b", "v1", names), wanted) {
            Ok(Pick::One(a, _)) => a.name.clone(),
            Ok(Pick::Many(v)) => format!("? {}", v.join(" ")),
            Err(e) => format!("! {e}"),
        };
        assert_eq!(pick(&["Rain-1.zip", "source.tar.gz", "Rain.pdb"], None), "Rain-1.zip");
        assert_eq!(pick(&["Rain.dll"], None), "Rain.dll");
        assert_eq!(pick(&["a.zip", "b.ASI", "c.txt"], None), "? a.zip b.ASI");
        assert_eq!(pick(&["a.zip", "b.ASI"], Some("b.ASI")), "b.ASI");
        assert!(pick(&["a.zip"], Some("c.zip")).starts_with('!'));
        assert!(pick(&["a.7z"], None).starts_with('!'));
    }

    #[test]
    fn a_known_package_is_sorted_out_before_going_to_the_library() {
        let t = temp("tolib");
        kerosene_zip(&t.0.join("zip"));
        let k = source("kerosene").unwrap();
        library_layout("ACDevkit/Kerosene", &t.0.join("zip"), &t.0.join("out")).unwrap();
        let found = mods::scan_source(&t.0.join("out"));
        assert_eq!(found.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["plugins:kerosene"]);
        assert!(!t.0.join("out/plugins/Kerosene/update.bat").exists());
        assert_eq!(version_of(Path::new(&found[0].dir), k.binary, Some(k), &[]).as_deref(), Some("0.14.5-alpha"));

        // Um pacote com scripts do VISE não cabe na biblioteca, que só guarda mods e plugins.
        put(&t.0.join("m/plugins/mirror.asi"), "Mirror Styles 1.0.2 loaded");
        put(&t.0.join("m/scripts/mirror_tracker.luau"), "s");
        assert!(library_layout("Vausito/mirror-styles", &t.0.join("m"), &t.0.join("o2")).unwrap_err().contains("scripts"));
        assert!(library_layout("quem/sabe", &t.0.join("m"), &t.0.join("o3")).unwrap_err().contains("scripts"));
        put(&t.0.join("n/Rain.dll"), "x");
        library_layout("quem/sabe", &t.0.join("n"), &t.0.join("o4")).unwrap();
        assert_eq!(mods::scan_source(&t.0.join("o4"))[0].key, "mods:rain");
    }

    #[test]
    fn a_package_that_needs_more_than_the_mods_folder_is_refused() {
        let t = temp("refuse");
        let b = lmb(&t);
        put(&b.join("bin/plugins/gyro.asi"), "gyro 1.0.0\0");
        let z = t.0.join("zip");
        put(&z.join("bin/plugins/gyro.asi"), "gyro 1.1.0\0");
        assert!(install_any("plugins:gyro", "gyro.asi", "1.2.0", &z, &b).unwrap_err().contains("1.2.0"));
        assert!(install_any("plugins:nope", "nope.asi", "1.1.0", &z, &b).unwrap_err().contains("nope.asi"));
        put(&z.join("bin/scripts/gyro/main.luau"), "s");
        assert!(install_any("plugins:gyro", "gyro.asi", "1.1.0", &z, &b).unwrap_err().contains("scripts"));
        assert_eq!(read(b.join("bin/plugins/gyro.asi")), "gyro 1.0.0\0");
        assert!(!b.join(mods::BACKUP_DIR).exists());
    }

    #[test]
    fn a_repository_can_live_outside_github() {
        for t in ["https://git.vodka.build/skuza/vodka", " https://git.vodka.build/skuza/vodka/releases/tag/v0.9.0 ", "http://git.vodka.build/skuza/vodka.git", "git.vodka.build/skuza/vodka/"] {
            assert_eq!(parse_repo(t).unwrap(), "https://git.vodka.build/skuza/vodka", "{t}");
        }
        for t in ["https://gitlab.com/grupo/sub/nome", "https://gitlab.com/grupo/sub/nome/-/releases/v1", "gitlab.com/grupo/sub/nome.git"] {
            assert_eq!(parse_repo(t).unwrap(), "https://gitlab.com/grupo/sub/nome", "{t}");
        }
        assert_eq!(parse_repo("https://git.site.com:3000/a/b").unwrap(), "https://git.site.com:3000/a/b");
        for t in ["https://git.site.com/so-um", "https://site.com:x/a/b", "https://eu@site.com/a/b", "https://si te.com/a/b", "https://site.com/a/..", "file:///c/a/b"] {
            assert!(parse_repo(t).is_err(), "{t}");
        }
        let r = parse_repo("https://git.site.com:3000/a/b").unwrap();
        assert_eq!(parse_repo(&r).unwrap(), r, "o que foi guardado volta igual");
    }

    #[test]
    fn asks_each_site_in_its_own_way() {
        assert_eq!(releases_url("dono/port"), "https://github.com/dono/port/releases");
        assert_eq!(releases_url("https://git.site.com/dono/port"), "https://git.site.com/dono/port/releases");
        assert_eq!(releases_url("https://gitlab.com/g/s/p"), "https://gitlab.com/g/s/p/-/releases");
        assert_eq!(api_urls("dono/port"), ["https://api.github.com/repos/dono/port/releases?per_page=60"]);
        assert_eq!(api_urls("https://gitlab.com/g/s/p"), ["https://gitlab.com/api/v4/projects/g%2Fs%2Fp/releases?per_page=60"]);
        assert_eq!(api_urls("https://git.site.com/dono/port")[0], "https://git.site.com/api/v1/repos/dono/port/releases?limit=50");
        let name = |r: &str| cache_file(Path::new("d"), r).file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(name("Dono/port"), "dono__port.json");
        assert_eq!(name("https://git.site.com:3000/dono/port"), "git.site.com__3000__dono__port.json");
    }

    #[test]
    fn reads_the_gitlab_list_too() {
        let l = read_releases(br#"[{"tag_name":"v2.0-rc.1","released_at":"2026-02-01","upcoming_release":false,"assets":{"links":[]}},{"tag_name":"v1.9","released_at":"2026-01-01","assets":{"links":[{"name":"mod.zip","direct_asset_url":"https://gitlab.com/g/p/-/releases/v1.9/downloads/mod.zip"}]}}]"#).unwrap();
        let r = newest(&l).unwrap();
        assert_eq!((r.version(), r.published_at.as_str(), r.assets[0].name.as_str()), ("1.9", "2026-01-01", "mod.zip"));
        assert!(checked("https://gitlab.com/g/p", &r.assets[0]).is_ok());
        assert_eq!(read_releases(br#"[{"tag_name":"v1","published_at":"x"}]"#).unwrap()[0].published_at, "x");
        assert!(read_releases(b"<html>").is_err());
    }

    #[test]
    fn a_download_outside_github_must_still_come_from_the_repository() {
        let repo = "https://git.site.com/dono/mod";
        let a = |url: &str, digest: Option<String>| Asset { name: "mod.zip".into(), browser_download_url: url.into(), digest };
        let good = "https://git.site.com/dono/mod/releases/download/v1/mod.zip";
        assert_eq!(checked(repo, &a(good, None)).unwrap().1, "", "sem SHA-256 publicado");
        for bad in ["https://evil.com/mod.zip", "http://git.site.com/dono/mod/releases/download/v1/mod.zip", "https://git.site.com/outro/mod/releases/download/v1/mod.zip"] {
            assert!(checked(repo, &a(bad, None)).is_err(), "{bad}");
        }
        let h = "AB".repeat(32);
        let sums = format!("{h}  outro.zip\n{h} *mod.zip\n");
        assert_eq!(checked(repo, &a(good, sum_of(&sums, "mod.zip"))).unwrap().1, h.to_lowercase());
        assert_eq!(sum_of(&sums, "nada.zip"), None);
        assert_eq!(sum_of("curto mod.zip", "mod.zip"), None);
    }
}
