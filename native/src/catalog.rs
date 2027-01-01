//! Catálogo de mods: junta o que o GitHub e os sites de mods publicam pra ser lido por programas
//! (busca do GitHub, catálogo em JSON, feed RSS/Atom, sitemap). Página comum não é raspada: vira um atalho que
//! abre no navegador. Antes de ler um site, o robots.txt dele é respeitado.
//!
//! O catálogo só mostra. Quem instala é o caminho de sempre, pelo repositório do autor.

use crate::mod_updates::{curl, parse_repo};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// A tela relê as fontes ao abrir e de tempos em tempos. Nenhuma é lida mais de uma vez por minuto:
// a busca do GitHub só aceita 10 consultas por minuto, e cada leitura dela são 4.
const PAUSE: u64 = 55;
/// Um sitemap repartido são megabytes: a cada leitura só vem a primeira parte, a das novidades.
const WHOLE: u64 = 12 * 3600;
const ROBOTS: u64 = 3600;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub url: String,
    /// github, catalog, feed, sitemap, ou site (só um atalho pro navegador).
    pub kind: String,
    #[serde(default = "yes")]
    pub enabled: bool,
}
fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub title: String,
    pub summary: String,
    pub author: String,
    pub picture: String,
    pub stars: u64,
    pub downloads: u64,
    /// Milissegundos; 0 se a fonte não diz.
    pub updated: i64,
    pub page: String,
    /// Como em parse_repo. Vazio: só dá pra abrir a página.
    pub repo: String,
    /// O único launcher onde ele roda, se foi feito só pra um. Não dá pra instalar daqui.
    pub only: String,
    /// O nome sem enfeite, pra reconhecer o mesmo mod em outra fonte e na biblioteca.
    pub plain: String,
    /// As páginas dele nas outras fontes.
    pub others: Vec<String>,
    pub sources: Vec<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Kept {
    at: u64,
    /// Quando o sitemap foi lido inteiro.
    #[serde(default)]
    whole: u64,
    items: Vec<Item>,
}

/// As fontes de quem ainda não mexeu nelas.
pub fn defaults() -> Vec<Source> {
    let s = |id: &str, name: &str, url: &str, kind: &str| Source { id: id.into(), name: name.into(), url: url.into(), kind: kind.into(), enabled: true };
    vec![
        s("github", "GitHub", "https://github.com/topics/gta6-mods", "github"),
        s("viper", "VIper", "https://viper-mods.com/mods.json", "catalog"),
        s("sixmods", "SIXMODS", "https://sixmods.app/catalog.json", "catalog"),
        s("gta6repo", "GTA6Repo", "https://gta6repo.com/rss.xml", "feed"),
        s("gta6-mods", "GTA6-Mods.fr", "https://gta6-mods.fr/mods-sitemap1.xml", "sitemap"),
        s("libertycity", "LibertyCity", "https://libertycity.net/files/gta-6/mods/", "site"),
    ]
}

// ---------------------------------------------------------------- fontes guardadas

fn sources_file(data: &Path) -> PathBuf {
    data.join("fontes-de-mods.json")
}
fn cache_file(data: &Path, id: &str) -> PathBuf {
    data.join("catalogo").join(format!("{id}.json"))
}

pub fn sources(data: &Path) -> Result<Vec<Source>, String> {
    match fs::read(sources_file(data)) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("Não entendi o arquivo fontes-de-mods.json: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(defaults()),
        Err(e) => Err(e.to_string()),
    }
}

fn write(path: &Path, text: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, text).and_then(|_| fs::rename(&tmp, path)).map_err(|e| e.to_string())
}
fn save(data: &Path, list: &[Source]) -> Result<(), String> {
    write(&sources_file(data), &serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?)
}

pub fn enable(data: &Path, id: &str, on: bool) -> Result<(), String> {
    let mut list = sources(data)?;
    list.iter_mut().find(|s| s.id == id).ok_or("Essa fonte não existe mais.")?.enabled = on;
    save(data, &list)
}

pub fn remove(data: &Path, id: &str) -> Result<(), String> {
    let mut list = sources(data)?;
    list.retain(|s| s.id != id);
    save(data, &list)?;
    let _ = fs::remove_file(cache_file(data, id));
    Ok(())
}

/// Traz de volta as fontes que vieram com o YAGL e foram tiradas.
pub fn restore(data: &Path) -> Result<(), String> {
    let mut list = sources(data)?;
    for d in defaults() {
        if !list.iter().any(|s| s.id == d.id) {
            list.push(d);
        }
    }
    save(data, &list)
}

// ---------------------------------------------------------------- endereços

/// Só https, só nomes públicos, e nada que o Explorer ou o curl possam ler como outra coisa.
pub fn clean_url(text: &str) -> Result<String, String> {
    let bad = || "Use um endereço completo, tipo https://site.com/mods.json".to_string();
    let t = text.trim();
    let t = t.strip_prefix("http://").or_else(|| t.strip_prefix("https://")).unwrap_or(t);
    if t.is_empty() || t.len() > 500 || t.contains("://") || t.chars().any(|c| c.is_whitespace() || c.is_control() || "\"'<>\\^`{}|@".contains(c)) {
        return Err(bad());
    }
    let host = host_of(t);
    let last = host.rsplit('.').next().unwrap_or("");
    if !host.contains('.') || !last.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) || ["local", "localhost", "internal", "lan"].contains(&last)
        || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    {
        return Err(bad());
    }
    Ok(format!("https://{t}"))
}
fn host_of(url: &str) -> String {
    let t = url.strip_prefix("https://").unwrap_or(url);
    t.split(['/', '?', '#']).next().unwrap_or("").to_lowercase()
}
fn path_of(url: &str) -> &str {
    let t = url.strip_prefix("https://").unwrap_or(url);
    t.find(['/', '?']).map(|i| t[i..].split('#').next().unwrap_or("/")).unwrap_or("/")
}
fn join(base: &str, href: &str) -> Option<String> {
    let full = if href.starts_with("https://") || href.starts_with("http://") {
        href.to_string()
    } else if let Some(rest) = href.strip_prefix("//") {
        rest.to_string()
    } else if href.starts_with('/') {
        format!("{}{href}", host_of(base))
    } else {
        return None;
    };
    clean_url(&full).ok()
}

/// O robots.txt deixa um programa qualquer ler este caminho? Vale a regra mais comprida que bate.
fn allowed(robots: &str, path: &str) -> bool {
    let (mut ours, mut in_rules) = (false, false);
    let mut best: (usize, bool) = (0, true);
    for line in robots.lines() {
        let line = line.split('#').next().unwrap_or("");
        let Some((k, v)) = line.split_once(':') else { continue };
        let (k, v) = (k.trim().to_lowercase(), v.trim());
        match k.as_str() {
            "user-agent" => {
                if in_rules {
                    ours = false;
                    in_rules = false;
                }
                ours |= v == "*" || v.eq_ignore_ascii_case("yagl");
            }
            "allow" | "disallow" => {
                in_rules = true;
                let allow = k == "allow";
                if ours && !v.is_empty() && rule_hits(v, path) && (v.len() > best.0 || (v.len() == best.0 && allow)) {
                    best = (v.len(), allow);
                }
            }
            _ => {}
        }
    }
    best.1
}
fn rule_hits(rule: &str, path: &str) -> bool {
    let (rule, whole) = rule.strip_suffix('$').map_or((rule, false), |r| (r, true));
    let parts: Vec<&str> = rule.split('*').collect();
    let Some(mut rest) = path.strip_prefix(parts[0]) else { return false };
    for (i, p) in parts.iter().enumerate().skip(1) {
        if whole && i == parts.len() - 1 {
            return rest.ends_with(p);
        }
        match rest.find(p) {
            Some(at) => rest = &rest[at + p.len()..],
            None => return false,
        }
    }
    !whole || rest.is_empty()
}

// ---------------------------------------------------------------- rede

fn get(url: &str) -> Result<Vec<u8>, String> {
    curl(&["--max-time", "25", "--max-filesize", "60000000", "--compressed", "--", url]).map_err(|e| if e.starts_with("Não achei") { "Não achei nada nesse endereço.".into() } else { e })
}
fn may_read(url: &str) -> Result<(), String> {
    static SEEN: Mutex<Option<HashMap<String, (u64, String)>>> = Mutex::new(None);
    let host = host_of(url);
    let seen = SEEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|m| m.get(&host).cloned());
    let rules = match seen.filter(|(at, _)| now().saturating_sub(*at) < ROBOTS) {
        Some((_, rules)) => rules,
        None => {
            let rules = match get(&format!("https://{host}/robots.txt")) {
                Ok(b) => String::from_utf8_lossy(&b).into_owned(),
                Err(e) if e.starts_with("Não achei") => String::new(), // sem robots.txt
                Err(e) => return Err(e),
            };
            SEEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(host, (now(), rules.clone()));
            rules
        }
    };
    if allowed(&rules, path_of(url)) { Ok(()) } else { Err("O site pede pra programas não lerem esse endereço.".into()) }
}

/// O que perguntar à busca do GitHub: um assunto (topics/x) ou tudo de uma pessoa.
fn github_queries(s: &Source) -> Result<Vec<String>, String> {
    let path = path_of(&s.url).trim_matches('/').split('?').next().unwrap_or("").to_string();
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let ok = |p: &str| p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    match parts[..] {
        _ if s.id == "github" => Ok(["topic:gta6-mods", "topic:gta6-mod", "topic:vise+gta", "topic:vicehook"].map(String::from).to_vec()),
        ["topics", t] if ok(t) => Ok(vec![format!("topic:{t}")]),
        [who] if ok(who) => Ok(vec![format!("user:{who}")]),
        [_, _] => Err("Isso é um mod só. Use \"Adicionar mod\" pra ele.".into()),
        _ => Err("Do GitHub, use github.com/topics/assunto ou a página de uma pessoa.".into()),
    }
}

/// "whole": um sitemap repartido vem inteiro, e não só a primeira parte.
fn read(s: &Source, whole: bool) -> Result<Vec<Item>, String> {
    if s.kind == "github" {
        let mut all = Vec::new();
        for q in github_queries(s)? {
            all.extend(parse_github(&get(&format!("https://api.github.com/search/repositories?q={q}+archived:false&sort=stars&per_page=100"))?)?);
        }
        return Ok(all);
    }
    may_read(&s.url)?;
    if s.kind == "sitemap" {
        return read_sitemap(&s.url, whole);
    }
    let body = get(&s.url)?;
    if s.kind == "catalog" {
        return parse_catalog(&body, &s.url);
    }
    let mut items = parse_feed(&String::from_utf8_lossy(&body))?;
    if s.id == "gta6repo" {
        items.retain(|i| i.page.contains("/mods/")); // os guias não são mods
        // O feed só tem as novidades, com capa e resumo. O resto sai do sitemap.
        let map = "https://gta6repo.com/sitemap-mods.xml";
        if let Ok(more) = may_read(map).and_then(|_| read_sitemap(map, false)) {
            items = join_lists(items, more);
        }
    }
    Ok(items)
}

/// Um sitemap grande vem repartido: "...sitemap1.xml", "...sitemap2.xml" e assim por diante.
fn read_sitemap(url: &str, whole: bool) -> Result<Vec<Item>, String> {
    let mut all = parse_sitemap(&String::from_utf8_lossy(&get(url)?), url)?;
    if let Some(stem) = url.strip_suffix("sitemap1.xml").filter(|_| whole) {
        for n in 2..=20 {
            let at = format!("{stem}sitemap{n}.xml");
            match get(&at).and_then(|b| parse_sitemap(&String::from_utf8_lossy(&b), &at)) {
                Ok(more) => all.extend(more),
                Err(_) => break, // acabou, ou o site cansou: fica o que já veio
            }
        }
    }
    Ok(all)
}

/// Descobre o que há num endereço e guarda como fonte. O texto que volta explica quando só deu um atalho.
pub fn add(data: &Path, url: &str, name: &str) -> Result<(Source, String), String> {
    let mut url = clean_url(url)?;
    let mut list = sources(data)?;
    let same = |a: &str, b: &str| a.trim_end_matches('/').eq_ignore_ascii_case(b.trim_end_matches('/'));
    if list.iter().any(|s| same(&s.url, &url)) {
        return Err("Essa fonte já está na lista.".into());
    }
    let host = host_of(&url).trim_start_matches("www.").to_string();
    let (kind, items, why) = if host == "github.com" {
        let s = Source { id: String::new(), name: String::new(), url: url.clone(), kind: "github".into(), enabled: true };
        ("github", read(&s, true)?, String::new())
    } else {
        match look(&url) {
            Ok((kind, at, items)) => {
                url = at;
                (kind, items, String::new())
            }
            Err(e) => ("site", Vec::new(), e),
        }
    };
    if list.iter().any(|s| same(&s.url, &url)) {
        return Err("Essa fonte já está na lista.".into());
    }
    let stem: String = host.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let id = (1..).map(|n| format!("{stem}-{n}")).find(|id| !list.iter().any(|s| s.id == *id)).unwrap_or(stem);
    let name: String = name.trim().chars().take(40).collect();
    let name = if !name.is_empty() { name } else if kind == "github" { format!("GitHub {}", path_of(&url).trim_matches('/').trim_start_matches("topics/")) } else { host };
    let s = Source { id, name, url, kind: kind.into(), enabled: true };
    if kind != "site" {
        keep(data, &s.id, &items)?;
    }
    list.push(s.clone());
    save(data, &list)?;
    Ok((s, why))
}

fn look(url: &str) -> Result<(&'static str, String, Vec<Item>), String> {
    may_read(url)?;
    let body = get(url)?;
    let text = String::from_utf8_lossy(&body);
    let start = text.trim_start_matches('\u{feff}').trim_start();
    if start.starts_with(['{', '[']) {
        return Ok(("catalog", url.into(), parse_catalog(&body, url)?));
    }
    if is_feed(start) {
        return Ok(("feed", url.into(), parse_feed(&text)?));
    }
    if start.chars().take(1500).collect::<String>().contains("<urlset") {
        return Ok(("sitemap", url.into(), read_sitemap(url, true)?));
    }
    let feed = blocks(&text, "link")
        .into_iter()
        .filter(|l| attr(l, "type").is_some_and(|t| t.contains("rss+xml") || t.contains("atom+xml")))
        .find_map(|l| attr(l, "href").and_then(|h| join(url, &h)));
    let at = feed.ok_or("Esse site não publica uma lista que programas possam ler.")?;
    may_read(&at)?;
    let items = parse_feed(&String::from_utf8_lossy(&get(&at)?))?;
    Ok(("feed", at, items))
}

// ---------------------------------------------------------------- leitura dos formatos

fn short(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max { flat } else { flat.chars().take(max - 1).collect::<String>().trim_end().to_string() + "…" }
}
fn when(text: &str) -> i64 {
    let t = text.trim();
    chrono::DateTime::parse_from_rfc3339(t)
        .or_else(|_| chrono::DateTime::parse_from_rfc2822(t))
        .map(|d| d.timestamp_millis())
        .or_else(|_| chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d").map(|d| d.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc().timestamp_millis()))
        .unwrap_or(0)
}

fn parse_github(body: &[u8]) -> Result<Vec<Item>, String> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "Não entendi a resposta do GitHub.")?;
    let list = v["items"].as_array().ok_or("Não entendi a resposta do GitHub.")?;
    Ok(list
        .iter()
        .filter(|r| r["fork"] != json!(true))
        .filter_map(|r| {
            let full = r["full_name"].as_str()?;
            let repo = parse_repo(full).ok()?;
            Some(Item {
                title: short(r["name"].as_str()?, 80),
                summary: short(r["description"].as_str().unwrap_or(""), 280),
                author: r["owner"]["login"].as_str().unwrap_or("").into(),
                picture: format!("https://opengraph.githubassets.com/1/{repo}"),
                stars: r["stargazers_count"].as_u64().unwrap_or(0),
                updated: when(r["pushed_at"].as_str().unwrap_or("")),
                page: format!("https://github.com/{repo}"),
                repo,
                ..Default::default()
            })
        })
        .collect())
}

/// Um catálogo em JSON: uma lista, ou um objeto com "mods" (ou "items"). Os nomes dos campos variam.
fn parse_catalog(body: &[u8], from: &str) -> Result<Vec<Item>, String> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "Esse JSON está com defeito.")?;
    let list = v.as_array().or_else(|| v["mods"].as_array()).or_else(|| v["items"].as_array()).ok_or("Esse JSON não tem uma lista de mods.")?;
    let viper = host_of(from) == "viper-mods.com";
    let text = |m: &Value, names: &[&str]| -> String {
        names
            .iter()
            .find_map(|n| {
                let x = &m[*n];
                x.as_str().or_else(|| x["name"].as_str()).or_else(|| x[0].as_str()).map(str::trim).filter(|s| !s.is_empty()).map(String::from)
            })
            .unwrap_or_default()
    };
    let out: Vec<Item> = list
        .iter()
        .filter_map(|m| {
            let title = short(&text(m, &["name", "title"]), 80);
            let link = |names: &[&str]| join(from, &text(m, names)).unwrap_or_default();
            let repo = ["source", "repo", "repository", "github", "externalUrl", "homepage", "url", "download_url"].iter().find_map(|n| repo_in(&text(m, &[n]))).unwrap_or_default();
            let mut page = if viper { format!("https://viper-mods.com/mods/{}", text(m, &["id"])) } else { link(&["pageUrl", "page", "link", "externalUrl", "homepage", "url"]) };
            let file = [".dll", ".asi", ".zip", ".7z", ".rar", ".exe"].iter().any(|e| path_of(&page).split('?').next().unwrap_or("").to_lowercase().ends_with(e));
            if file || clean_url(&page).is_err() {
                page = if repo.is_empty() { return None } else { crate::mod_updates::repo_url(&repo) };
            }
            let stamp = ["updatedAt", "updated_at", "updated", "date", "releasedAt", "addedAt"].iter().map(|n| m[*n].as_i64().map_or_else(|| when(m[*n].as_str().unwrap_or("")), |t| if t < 100_000_000_000 { t * 1000 } else { t })).find(|t| *t > 0);
            // Os mods feitos pro próprio VIper (sem "framework") não rodam em outro lugar.
            let only = if viper && !["vise", "external"].contains(&m["framework"].as_str().unwrap_or("")) { "VIper" } else { "" };
            (!title.is_empty()).then(|| Item {
                title,
                only: only.into(),
                summary: short(&text(m, &["summary", "description"]), 280),
                author: short(&text(m, &["author", "authors"]), 60),
                picture: link(&["thumbnailUrl", "thumbnails", "thumbnail", "image", "picture", "icon"]),
                downloads: m["downloads"].as_u64().unwrap_or(0),
                updated: stamp.unwrap_or(0),
                page,
                repo,
                ..Default::default()
            })
        })
        .collect();
    if out.is_empty() { Err("Não achei mods nesse JSON.".into()) } else { Ok(out) }
}

/// Um link que é mesmo de um repositório: no GitHub, GitLab ou parecidos.
fn repo_in(url: &str) -> Option<String> {
    let host = host_of(url.trim_start_matches("http://"));
    let host = host.trim_start_matches("www.");
    if !url.starts_with("http") || !(host == "github.com" || host.starts_with("gitlab.") || host.starts_with("gitea.") || host == "codeberg.org" || host == "codefloe.com") {
        return None;
    }
    parse_repo(url).ok().filter(|r| !r.is_empty())
}

fn is_feed(text: &str) -> bool {
    let head: String = text.chars().take(1500).collect();
    head.contains("<rss") || head.contains("<feed") || head.contains("<rdf:RDF")
}

fn parse_feed(text: &str) -> Result<Vec<Item>, String> {
    if !is_feed(text.trim_start_matches('\u{feff}').trim_start()) {
        return Err("Não entendi esse feed.".into());
    }
    let mut entries = blocks(text, "item");
    if entries.is_empty() {
        entries = blocks(text, "entry");
    }
    let out: Vec<Item> = entries
        .into_iter()
        .filter_map(|e| {
            let field = |names: &[&str]| names.iter().find_map(|n| inner(e, n)).unwrap_or_default();
            let link = inner(e, "link").filter(|l| !l.is_empty()).or_else(|| {
                let links = blocks(e, "link");
                links.iter().find(|l| attr(l, "rel").map_or(true, |r| r == "alternate")).and_then(|l| attr(l, "href"))
            })?;
            let body = field(&["description", "summary", "content:encoded", "content"]);
            let picture = ["media:content", "media:thumbnail", "enclosure"]
                .iter()
                .flat_map(|t| blocks(e, t))
                .find_map(|t| attr(t, "url"))
                .and_then(|u| clean_url(&u).ok())
                .unwrap_or_default();
            let author = inner(e, "dc:creator").or_else(|| inner(e, "author").map(|a| inner(&a, "name").unwrap_or(a))).unwrap_or_default();
            let title = short(&plain(&field(&["title"])), 80);
            (!title.is_empty()).then_some(())?;
            Some(Item {
                title,
                summary: short(&plain(&body), 280),
                author: short(&plain(&author), 60),
                picture,
                updated: when(&field(&["pubDate", "updated", "published", "dc:date"])),
                repo: repo_in(&link).unwrap_or_default(),
                page: clean_url(&link).ok()?,
                ..Default::default()
            })
        })
        .collect();
    if out.is_empty() { Err("Esse feed está vazio.".into()) } else { Ok(out) }
}

/// Um sitemap só diz o endereço e a data: o nome do mod sai do próprio endereço. Ficam de fora
/// as traduções (/en/mod/) e a página da lista.
fn parse_sitemap(text: &str, from: &str) -> Result<Vec<Item>, String> {
    let host = host_of(from);
    let apart = text.contains(&format!("<loc>https://{host}/mods/")) && text.matches(&format!("<loc>https://{host}/mods/")).count() > 1;
    let out: Vec<Item> = text
        .split("<url>")
        .skip(1)
        .filter_map(|u| {
            let page = clean_url(&inner(u, "loc")?).ok()?;
            let path = path_of(&page).trim_matches('/');
            let slug = path.strip_prefix("mods/").unwrap_or(path);
            if host_of(&page) != host || apart && slug.len() == path.len() || slug.is_empty() || slug == "mods" || slug.contains(['/', '%', '?', '.']) {
                return None;
            }
            let name = slug.replace(['-', '_'], " ");
            let mut c = name.chars();
            let title = c.next()?.to_uppercase().collect::<String>() + c.as_str();
            Some(Item { title: short(&title, 80), updated: when(&inner(u, "lastmod").unwrap_or_default()), page, ..Default::default() })
        })
        .collect();
    if out.is_empty() { Err("Não achei mods nesse sitemap.".into()) } else { Ok(out) }
}

/// Cada `<tag ...>...</tag>` (ou `<tag .../>`) do texto, com a própria marca.
fn blocks<'a>(text: &'a str, tag: &str) -> Vec<&'a str> {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = text[at..].find(&open).map(|i| i + at) {
        let after = i + open.len();
        at = after;
        if !text[after..].starts_with([' ', '>', '/', '\n', '\r', '\t']) {
            continue;
        }
        let Some(gt) = text[after..].find('>').map(|g| g + after) else { break };
        let end = if text[..gt].ends_with('/') { gt + 1 } else { text[gt..].find(&close).map_or(gt + 1, |c| gt + c + close.len()) };
        out.push(&text[i..end]);
        at = end;
    }
    out
}
fn inner(text: &str, tag: &str) -> Option<String> {
    let b = *blocks(text, tag).first()?;
    let close = format!("</{tag}>");
    let body = b.strip_suffix(close.as_str())?;
    let body = body[body.find('>')? + 1..].trim();
    Some(match body.strip_prefix("<![CDATA[").and_then(|c| c.strip_suffix("]]>")) {
        Some(raw) => raw.trim().to_string(),
        None => unescape(body),
    })
}
fn attr(block: &str, name: &str) -> Option<String> {
    let head = &block[..block.find('>')?];
    ['"', '\''].iter().find_map(|q| {
        let key = format!(" {name}={q}");
        let from = head.find(&key)? + key.len();
        Some(unescape(&head[from..from + head[from..].find(*q)?]))
    })
}
fn unescape(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(10).find(|(_, c)| *c == ';').map(|(j, _)| j);
        let c = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        });
        match (c, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}
fn plain(html: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => {
                tag = false;
                out.push(' ');
            }
            _ if !tag => out.push(c),
            _ => {}
        }
    }
    unescape(&out)
}

// ---------------------------------------------------------------- lista pronta

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs()
}
fn keep(data: &Path, id: &str, items: &[Item]) -> Result<(), String> {
    store(data, id, &Kept { at: now(), whole: now(), items: items.to_vec() })
}
fn store(data: &Path, id: &str, kept: &Kept) -> Result<(), String> {
    write(&cache_file(data, id), &serde_json::to_vec(kept).map_err(|e| e.to_string())?)
}

/// O que acabou de chegar, e depois o que já se sabia e não veio de novo.
fn join_lists(new: Vec<Item>, old: Vec<Item>) -> Vec<Item> {
    let seen: HashSet<String> = new.iter().map(|i| i.page.to_lowercase()).collect();
    new.into_iter().chain(old.into_iter().filter(|i| !seen.contains(&i.page.to_lowercase()))).collect()
}

/// "Glock-17 [VISE] (v1.0.0)" -> "glock17".
pub fn plain_name(title: &str) -> String {
    let mut depth = 0;
    let bare: String = title
        .chars()
        .map(|c| match c {
            '[' | '(' => {
                depth += 1;
                ' '
            }
            ']' | ')' => {
                depth = (depth - 1).max(0);
                ' '
            }
            _ if depth > 0 => ' ',
            '-' | '_' => ' ',
            c => c,
        })
        .collect();
    let version = |w: &str| {
        let n = w.strip_prefix(['v', 'V']).unwrap_or(w);
        n.contains('.') && n.starts_with(|c: char| c.is_ascii_digit())
    };
    bare.split_whitespace().filter(|w| !version(w)).flat_map(|w| w.chars()).filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// Junta em "o" o que "i" sabe a mais do mesmo mod.
fn absorb(o: &mut Item, i: Item) {
    o.stars = o.stars.max(i.stars);
    o.downloads = o.downloads.max(i.downloads);
    o.updated = o.updated.max(i.updated);
    if o.summary.is_empty() {
        o.summary = i.summary;
    }
    if o.only.is_empty() {
        o.only = i.only;
    }
    if !i.picture.is_empty() && (o.picture.is_empty() || o.picture.starts_with("https://opengraph.")) {
        o.picture = i.picture;
    }
    for p in std::iter::once(i.page).chain(i.others) {
        if p != o.page && !o.others.contains(&p) {
            o.others.push(p);
        }
    }
    for s in i.sources {
        if !o.sources.contains(&s) {
            o.sources.push(s);
        }
    }
}

/// Várias fontes só dão o nome e a página, sem o repositório. O nome igual basta pra juntar, a
/// não ser que dois repositórios diferentes tenham esse nome: aí não há como saber de qual é.
fn merge_by_name(items: Vec<Item>) -> Vec<Item> {
    let mut named: HashMap<String, Option<usize>> = HashMap::new();
    let (mut out, mut loose): (Vec<Item>, Vec<Item>) = items.into_iter().partition(|i| !i.repo.is_empty());
    for (at, i) in out.iter().enumerate() {
        named.entry(i.plain.clone()).and_modify(|v| *v = None).or_insert(Some(at));
    }
    // O GTA6Repo emenda a descrição no nome ("mirror styles safehouse mirror hairstyles"): fica
    // por último, pra ser comparado com todos os nomes limpos.
    let wordy = |i: &Item| i.sources == ["gta6repo"];
    loose.sort_by_key(wordy);
    let mut long: Vec<(String, usize)> = Vec::new();
    for i in loose {
        if wordy(&i) && long.is_empty() {
            long = named.iter().filter(|(k, _)| k.len() >= 12).filter_map(|(k, v)| v.map(|at| (k.clone(), at))).collect();
            long.sort_by_key(|(k, _)| std::cmp::Reverse(k.len()));
        }
        let same = match named.get(&i.plain) {
            _ if i.plain.len() < 4 => None,
            Some(at) => *at,
            None if wordy(&i) => long.iter().find(|(k, _)| i.plain.starts_with(k)).map(|(_, at)| *at),
            None => None,
        };
        match same {
            Some(at) => absorb(&mut out[at], i),
            None => {
                named.entry(i.plain.clone()).or_insert(Some(out.len()));
                out.push(i);
            }
        }
    }
    out
}

/// O mesmo mod em duas fontes vira um só, com o melhor de cada.
fn merge(lists: Vec<(String, Vec<Item>)>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (source, items) in lists {
        // Um repositório com vários mods não diz qual é qual: cada um fica com a própria página.
        let mut pages: HashMap<String, HashSet<String>> = HashMap::new();
        for i in items.iter().filter(|i| !i.repo.is_empty()) {
            pages.entry(i.repo.to_lowercase()).or_default().insert(i.page.to_lowercase());
        }
        for mut i in items {
            i.sources = vec![source.clone()];
            i.plain = plain_name(&i.title);
            let key = if i.repo.is_empty() || pages.get(&i.repo.to_lowercase()).is_some_and(|p| p.len() > 1) { i.page.to_lowercase() } else { i.repo.to_lowercase() };
            if let Some(&at) = seen.get(&key) {
                absorb(&mut out[at], i);
                continue;
            }
            seen.insert(key, out.len());
            out.push(i);
        }
    }
    merge_by_name(out)
}

/// Tudo das fontes ligadas. Sem "live", só o que já está guardado, na hora. Com "live", lê cada
/// fonte de novo; uma que não responde mostra o que já tinha e diz o motivo.
pub fn list(data: &Path, live: bool) -> Result<Value, String> {
    let all = sources(data)?;
    let read_one = |s: &Source| -> (Option<Kept>, Option<String>) {
        if s.kind == "site" || !s.enabled {
            return (None, None);
        }
        let kept: Option<Kept> = fs::read(cache_file(data, &s.id)).ok().and_then(|b| serde_json::from_slice(&b).ok());
        if !live || kept.as_ref().is_some_and(|k| now().saturating_sub(k.at) < PAUSE) {
            return (kept, None);
        }
        let known = kept.as_ref().filter(|k| s.kind == "sitemap" && now().saturating_sub(k.whole) < WHOLE);
        match read(s, known.is_none()) {
            Ok(items) => {
                let fresh = match known {
                    Some(k) => Kept { at: now(), whole: k.whole, items: join_lists(items, k.items.clone()) },
                    None => Kept { at: now(), whole: now(), items },
                };
                let error = store(data, &s.id, &fresh).err();
                (Some(fresh), error)
            }
            Err(e) => (kept, Some(e)),
        }
    };
    let got: Vec<_> = std::thread::scope(|t| {
        let jobs: Vec<_> = all.iter().map(|s| t.spawn(|| read_one(s))).collect();
        jobs.into_iter().map(|j| j.join().unwrap_or((None, Some("A leitura falhou.".into())))).collect()
    });
    let mut lists = Vec::new();
    let mut about = Vec::new();
    for (s, (kept, error)) in all.iter().zip(got) {
        let mut v = json!(s);
        v["count"] = json!(kept.as_ref().map(|k| k.items.len()));
        v["at"] = json!(kept.as_ref().map(|k| k.at * 1000));
        v["error"] = json!(error);
        about.push(v);
        if let Some(k) = kept {
            lists.push((s.id.clone(), k.items));
        }
    }
    let missing = defaults().iter().any(|d| !all.iter().any(|s| s.id == d.id));
    Ok(json!({ "sources": about, "items": merge(lists), "canRestore": missing }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn robots_rules_are_followed() {
        let r = "User-agent: GPTBot\nDisallow: /\n\nUser-agent: *\nAllow: /\nDisallow: /api/\nDisallow: /upload$\nDisallow: /mods/*/download/ # x\n";
        assert!(allowed(r, "/mods.json"));
        assert!(!allowed(r, "/api/v1/mods"));
        assert!(!allowed(r, "/upload") && allowed(r, "/uploads/a.jpg"));
        assert!(!allowed(r, "/mods/abc/download/1") && allowed(r, "/mods/abc"));
        assert!(!allowed("User-agent: a\nUser-agent: *\nDisallow: /", "/x"));
        assert!(allowed("", "/x") && allowed("User-agent: *\nDisallow:", "/x"));
    }

    #[test]
    fn only_public_https_addresses() {
        assert_eq!(clean_url(" http://Site.com/a?b=1 ").unwrap(), "https://Site.com/a?b=1");
        for bad in ["", "localhost/x", "127.0.0.1/x", "192.168.0.1", "nas.local/x", "file:///c:/x", "https://a.com/\" /c calc", "https://u@a.com", "a.com:8080/x", "--help"] {
            assert!(clean_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn reads_rss_and_atom() {
        let rss = r#"<?xml version="1.0"?><rss version="2.0"><channel><title>S</title><link>https://s.com</link><item><title>Glock &amp; co</title><link>https://s.com/mods/g</link><pubDate>Fri, 01 Jan 2027 22:40:58 GMT</pubDate><description><![CDATA[<p>The game&#039;s <b>gun</b></p>]]></description><media:content url="https://s.com/g.jpg" medium="image"/></item></channel></rss>"#;
        let i = &parse_feed(rss).unwrap()[0];
        assert_eq!((i.title.as_str(), i.summary.as_str(), i.page.as_str(), i.picture.as_str()), ("Glock & co", "The game's gun", "https://s.com/mods/g", "https://s.com/g.jpg"));
        assert!(i.updated > 1_790_000_000_000 && i.repo.is_empty());
        let atom = r#"<feed xmlns="x"><entry><title>A</title><link rel="self" href="https://s.com/1.xml"/><link rel="alternate" href="https://github.com/o/r"/><author><name>Zé</name></author><updated>2027-01-01T00:00:00Z</updated></entry></feed>"#;
        let i = &parse_feed(atom).unwrap()[0];
        assert_eq!((i.repo.as_str(), i.author.as_str()), ("o/r", "Zé"));
        assert!(parse_feed("<html></html>").is_err());
    }

    #[test]
    fn reads_json_catalogs_and_marks_viper_only_mods() {
        let j = br#"{"mods":[{"id":"a","name":"A","framework":"vise","source":"https://github.com/o/a","author":{"name":"X"},"downloads":5,"thumbnailUrl":"/t.jpg"},{"id":"b","name":"B","abi":2,"url":"https://viper-mods.com/mods/b.dll"},{"id":"c","name":"C","framework":"external","externalUrl":"https://gitlab.com/o/c"}]}"#;
        let v = parse_catalog(j, "https://viper-mods.com/mods.json").unwrap();
        assert_eq!(v.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["A", "B", "C"]);
        assert_eq!(v.iter().map(|i| i.only.as_str()).collect::<Vec<_>>(), ["", "VIper", ""]);
        assert_eq!((v[0].repo.as_str(), v[0].author.as_str(), v[0].picture.as_str(), v[0].page.as_str()), ("o/a", "X", "https://viper-mods.com/t.jpg", "https://viper-mods.com/mods/a"));
        assert_eq!(parse_catalog(j, "https://other.com/mods.json").unwrap().len(), 2, "sem repositório nem página pública, fica o que dá pra abrir");
        assert!(parse_catalog(b"{}", "https://a.com").is_err());
    }

    #[test]
    fn reads_sitemaps_without_the_translations() {
        let x = "<urlset><url><loc>https://s.fr/mods/</loc></url><url><loc>https://s.fr/nv2-sounds/</loc><lastmod>2027-01-01T14:06:54+00:00</lastmod></url><url><loc>https://s.fr/en/nv2-sounds/</loc></url></urlset>";
        let v = parse_sitemap(x, "https://s.fr/mods-sitemap1.xml").unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].title.as_str(), v[0].page.as_str()), ("Nv2 sounds", "https://s.fr/nv2-sounds/"));
        assert!(v[0].updated > 0);
        let x = "<urlset><url><loc>https://s.com/login</loc></url><url><loc>https://s.com/mods/a-b</loc></url><url><loc>https://s.com/mods/c</loc></url></urlset>";
        let v = parse_sitemap(x, "https://s.com/sitemap.xml").unwrap();
        assert_eq!(v.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["A b", "C"], "com uma pasta de mods, só ela conta");
    }

    #[test]
    fn a_new_reading_goes_over_the_old_one() {
        let i = |p: &str, t: &str| Item { page: p.into(), title: t.into(), ..Default::default() };
        let v = join_lists(vec![i("p1", "novo"), i("p3", "c")], vec![i("P1", "velho"), i("p2", "b")]);
        assert_eq!(v.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["novo", "c", "b"]);
    }

    #[test]
    fn the_repository_can_come_from_the_download() {
        let j = br#"{"mods":[{"title":"K","homepage":"https://sixmods.app/mods/k/","thumbnails":["https://sixmods.app/k.webp"],"updated_at":"2026-12-20","download_url":"https://github.com/o/k/releases/download/v1/k.zip"}]}"#;
        let v = &parse_catalog(j, "https://sixmods.app/catalog.json").unwrap()[0];
        assert_eq!((v.repo.as_str(), v.page.as_str(), v.picture.as_str()), ("o/k", "https://sixmods.app/mods/k/", "https://sixmods.app/k.webp"));
        assert!(v.updated > 0);
    }

    #[test]
    fn the_same_mod_from_two_sources_is_one() {
        let a = Item { title: "A".into(), repo: "O/a".into(), stars: 3, picture: "https://opengraph.githubassets.com/1/O/a".into(), ..Default::default() };
        let b = Item { title: "A mod".into(), repo: "o/A".into(), downloads: 9, picture: "https://s.com/a.jpg".into(), ..Default::default() };
        let m = merge(vec![("github".into(), vec![a]), ("viper".into(), vec![b])]);
        let many = ["p1", "p2"].map(|p| Item { title: p.into(), repo: "o/a".into(), page: p.into(), ..Default::default() }).to_vec();
        assert_eq!(merge(vec![("viper".into(), many)]).len(), 2, "dois mods no mesmo repositório");
        assert_eq!(m.len(), 1);
        assert_eq!((m[0].stars, m[0].downloads, m[0].picture.as_str(), m[0].sources.len()), (3, 9, "https://s.com/a.jpg", 2));
    }

    #[test]
    fn the_same_name_is_the_same_mod_unless_it_is_unclear() {
        assert_eq!(plain_name("Glock-17 [VISE] (v1.0.0)"), "glock17");
        assert_eq!(plain_name("Cop scanner_subtitles v1.2"), "copscannersubtitles");
        let repo = |t: &str, r: &str| Item { title: t.into(), repo: r.into(), page: format!("https://github.com/{r}"), ..Default::default() };
        let page = |t: &str, p: &str| Item { title: t.into(), page: p.into(), ..Default::default() };
        let m = merge(vec![
            ("github".into(), vec![repo("Kerosene", "a/Kerosene"), repo("kerosene-addons", "x/kerosene-addons"), repo("mirror-styles", "v/mirror-styles"), repo("ViMenu", "a/vimenu"), repo("vi-menu", "b/vi-menu")]),
            ("gta6-mods".into(), vec![page("Kerosene", "f/k"), page("Kerosene fov", "f/fov"), page("Vi menu", "f/vi"), page("Só aqui", "f/s")]),
            ("gta6repo".into(), vec![page("Mirror styles safehouse hair", "r/m"), page("Só aqui", "r/s")]),
        ]);
        let at = |t: &str| m.iter().find(|i| i.title == t).unwrap();
        assert_eq!((m.len(), at("Kerosene").others.as_slice()), (8, ["f/k".to_string()].as_slice()));
        assert_eq!(at("mirror-styles").sources, ["github", "gta6repo"]);
        assert!(at("ViMenu").others.is_empty() && at("Vi menu").repo.is_empty(), "com dois donos, não chuta");
        assert_eq!(at("Só aqui").others, ["r/s"]);
    }

    #[test]
    fn github_addresses_become_searches() {
        let s = |u: &str| Source { id: "x".into(), name: String::new(), url: u.into(), kind: "github".into(), enabled: true };
        assert_eq!(github_queries(&s("https://github.com/topics/vise")).unwrap(), ["topic:vise"]);
        assert_eq!(github_queries(&s("https://github.com/Vausito/")).unwrap(), ["user:Vausito"]);
        assert!(github_queries(&s("https://github.com/a/b")).is_err());
    }

    #[test]
    fn sources_are_kept_and_can_come_back() {
        let d = std::env::temp_dir().join(format!("yagl-catalogo-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        assert_eq!(sources(&d).unwrap(), defaults());
        enable(&d, "viper", false).unwrap();
        remove(&d, "libertycity").unwrap();
        let l = sources(&d).unwrap();
        assert!(l.len() == 5 && !l.iter().find(|s| s.id == "viper").unwrap().enabled);
        restore(&d).unwrap();
        assert_eq!(sources(&d).unwrap().len(), 6);
        fs::write(sources_file(&d), "{").unwrap();
        assert!(sources(&d).is_err(), "um arquivo com defeito não é trocado pelo padrão");
        let _ = fs::remove_dir_all(&d);
    }
}
