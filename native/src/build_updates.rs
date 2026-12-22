//! Atualizações das builds: o repositório e a versão que a própria build informa.
//!
//! Só avisa. Trocar os arquivos de uma build fica com a pessoa, porque cada port tem o seu jeito.

use crate::mod_updates as upd;
use crate::store::LauncherProfile;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn read_json(build: &Path, name: &str) -> Option<Value> {
    ["", "bin"].iter().find_map(|sub| {
        let text = fs::read_to_string(build.join(sub).join(name)).ok()?;
        serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
    })
}

/// O repositório que a build informa, ou vazio.
pub fn detected_repo(build: &Path) -> String {
    let named = read_json(build, "recomplauncher.json").and_then(|v| v["repo"].as_str().map(str::to_string));
    let from_api = || {
        let v = read_json(build, "version.json")?;
        let urls: Vec<&str> = ["release_api", "fallback_release_api"].iter().filter_map(|k| v[*k].as_str()).collect();
        let two = |path: &str| path.split('/').take(2).collect::<Vec<_>>().join("/");
        // Se a build informa os dois, o GitHub vem primeiro.
        let github = urls.iter().find_map(|u| u.strip_prefix("https://api.github.com/repos/")).map(two);
        github.or_else(|| {
            let (site, path) = urls.iter().find_map(|u| u.split_once("/api/v1/repos/"))?;
            Some(format!("{site}/{}", two(path)))
        })
    };
    named
        .and_then(|r| upd::parse_repo(&r).ok())
        .filter(|r| !r.is_empty())
        .or_else(|| from_api().and_then(|r| upd::parse_repo(&r).ok()))
        .unwrap_or_default()
}

/// A versão que a build informa, em version.json ou BUILD.txt.
pub fn installed_version(build: &Path) -> Option<String> {
    let clean = |v: &str| {
        let v = v.trim().trim_start_matches(['v', 'V']);
        v.starts_with(|c: char| c.is_ascii_digit()).then(|| v.to_string())
    };
    read_json(build, "version.json").and_then(|v| clean(v["version"].as_str()?)).or_else(|| {
        ["", "bin"].iter().find_map(|sub| {
            let text = fs::read_to_string(build.join(sub).join("BUILD.txt")).ok()?;
            text.lines().find_map(|l| clean(l.trim().strip_prefix("version=")?))
        })
    })
}

/// A versão nas propriedades do exe. O launcher pode ter um número só dele, então só vale um que
/// seja o de uma versão publicada.
fn exe_version(exe: &Path, list: &[upd::Release]) -> Option<String> {
    let bytes = fs::read(exe).ok()?;
    let key: Vec<u8> = "ProductVersion".encode_utf16().flat_map(u16::to_le_bytes).collect();
    // O nome do campo também pode aparecer solto no código do exe: tenta cada um.
    bytes.windows(key.len()).enumerate().filter(|(_, w)| *w == key).find_map(|(i, _)| {
        let text: String = bytes[i + key.len()..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .skip_while(|c| *c == 0)
            .take(40)
            .take_while(|c| *c != 0)
            .filter_map(|c| char::from_u32(c.into()))
            .collect();
        let v = text.trim().trim_start_matches(['v', 'V']);
        list.iter().map(|r| r.version()).find(|r| *r == v).map(str::to_string)
    })
}

/// O repositório escolhido (vazio = nenhum) ou, se a pessoa não mexeu, o que a build informa.
pub fn repo_of(l: &LauncherProfile) -> String {
    match (&l.repo, l.launcher_dir.trim()) {
        (Some(r), _) => r.clone(),
        (None, "") => String::new(),
        (None, dir) => detected_repo(Path::new(dir)),
    }
}

/// O que a tela mostra de uma build, dada a resposta do GitHub sobre o repositório dela.
pub fn report(l: &LauncherProfile, answer: Option<&Result<upd::Known, String>>) -> Value {
    let dir = l.launcher_dir.trim();
    let list: &[upd::Release] = match answer {
        Some(Ok(k)) => &k.releases,
        _ => &[],
    };
    let have = if dir.is_empty() { None } else { installed_version(Path::new(dir)).or_else(|| exe_version(&Path::new(dir).join(&l.launcher_exe), list)) };
    let newest = upd::newest(list);
    let (status, error) = match (answer, newest) {
        (None, _) => ("norepo", None),
        (Some(Err(e)), _) => ("error", Some(e.clone())),
        (_, Some(r)) => (upd::state_of(have.as_deref(), r, false), None),
        (_, None) => ("error", Some("Não achei nenhuma versão publicada.".to_string())),
    };
    json!({
        "launcherId": l.id,
        "name": l.name,
        "repo": repo_of(l),
        "installed": have,
        "latest": newest.map(|r| r.version()),
        "publishedAt": newest.map(|r| r.published_at.clone()),
        "status": status,
        "limited": error.as_deref().is_some_and(upd::is_limited),
        "error": error
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::switcher::SaveSwitcher;
    use std::path::PathBuf;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn temp() -> Temp {
        let p = std::env::temp_dir().join(format!("yagl-build-{}", crate::fs_utils::random_hex(6)));
        fs::create_dir_all(p.join("build/bin")).unwrap();
        Temp(p)
    }
    fn put(p: PathBuf, text: &str) {
        fs::write(p, text).unwrap();
    }
    fn known(tag: &str) -> Result<upd::Known, String> {
        let r = serde_json::from_value(json!({ "tag_name": tag, "published_at": "2026-12-21T08:29:51Z" })).unwrap();
        Ok(upd::Known { releases: vec![r], missing: None })
    }
    fn ok<T>(r: Result<T, crate::errors::AppError>) -> T {
        r.unwrap_or_else(|e| panic!("{e:?}"))
    }

    #[test]
    fn reads_the_repository_and_the_version_from_the_build() {
        let t = temp();
        let b = t.0.join("build");
        assert_eq!(detected_repo(&b), "");
        assert_eq!(installed_version(&b), None);

        put(b.join("bin/version.json"), r#"{"version":"0.8.1","release_api":"https://git.example/api/v1/repos/a/b/releases/latest","fallback_release_api":"https://api.github.com/repos/dono/port/releases/latest"}"#);
        assert_eq!(detected_repo(&b), "dono/port");
        assert_eq!(installed_version(&b).as_deref(), Some("0.8.1"));

        put(b.join("bin/version.json"), r#"{"version":"0.8.1","release_api":"https://git.example.org/api/v1/repos/a/b/releases/latest"}"#);
        assert_eq!(detected_repo(&b), "https://git.example.org/a/b");
        put(b.join("bin/version.json"), r#"{"version":"0.8.1","fallback_release_api":"https://api.github.com/repos/dono/port/releases/latest"}"#);
        put(b.join("recomplauncher.json"), "\u{feff}{\"repo\":\"outro/port\"}");
        assert_eq!(detected_repo(&b), "outro/port");
        put(b.join("recomplauncher.json"), r#"{"repo":"../../x"}"#);
        assert_eq!(detected_repo(&b), "dono/port");
    }

    #[test]
    fn falls_back_to_the_version_in_build_txt() {
        let t = temp();
        put(t.0.join("build/bin/BUILD.txt"), "Port 0.8.0 for Windows\r\nversion=v0.8.0\r\nconfig_schema=1\r\n");
        assert_eq!(installed_version(&t.0.join("build")).as_deref(), Some("0.8.0"));
    }

    #[test]
    fn the_person_can_change_or_clear_the_repository() {
        let t = temp();
        let b = t.0.join("build");
        put(b.join("launcher.exe"), "x");
        put(b.join("recomplauncher.json"), r#"{"repo":"dono/port"}"#);
        let s = ok(SaveSwitcher::new(Some(t.0.join("data"))));
        let l = ok(s.create_launcher(&json!({ "name": "Port", "launcherDir": b, "launcherExe": "launcher.exe", "gameSaveDir": "", "repo": "https://github.com/dono/port" })));
        assert_eq!(l.repo, None, "igual ao da build: continua acompanhando a build");
        assert_eq!(repo_of(&l), "dono/port");

        let l = ok(s.update_launcher(&l.id, &json!({ "repo": "https://github.com/eu/meu-port/releases" })));
        assert_eq!(repo_of(&l), "eu/meu-port");
        let l = ok(s.update_launcher(&l.id, &json!({ "description": "oi" })));
        assert_eq!(repo_of(&l), "eu/meu-port", "sem o campo, nada muda");
        assert_eq!(ok(s.get_state())["launchers"][0]["repo"], "eu/meu-port");
        assert_eq!(repo_of(&ok(s.duplicate_launcher(&l.id, None))), "eu/meu-port", "clonar leva o repositório");
        assert!(s.update_launcher(&l.id, &json!({ "repo": "isso nao e um repo" })).is_err());

        let l = ok(s.update_launcher(&l.id, &json!({ "repo": "" })));
        assert_eq!(repo_of(&l), "");
        assert_eq!(report(&l, None)["status"], "norepo");
    }

    #[test]
    fn says_when_there_is_a_newer_version() {
        let t = temp();
        let b = t.0.join("build");
        put(b.join("launcher.exe"), "x");
        put(b.join("recomplauncher.json"), r#"{"repo":"dono/port"}"#);
        let s = ok(SaveSwitcher::new(Some(t.0.join("data"))));
        let l = ok(s.create_launcher(&json!({ "name": "Port", "launcherDir": b, "launcherExe": "launcher.exe", "gameSaveDir": "" })));

        let r = report(&l, Some(&known("v0.8.1")));
        assert_eq!((r["status"].as_str(), r["latest"].as_str()), (Some("unknown"), Some("0.8.1")));
        put(b.join("bin/version.json"), r#"{"version":"0.8.0"}"#);
        let r = report(&l, Some(&known("v0.8.1")));
        assert_eq!((r["status"].as_str(), r["installed"].as_str(), r["launcherId"].as_str()), (Some("update"), Some("0.8.0"), Some(l.id.as_str())));
        assert_eq!(report(&l, Some(&known("v0.8.0")))["status"], "current");
        let r = report(&l, Some(&Err("sem rede".into())));
        assert_eq!((r["status"].as_str(), r["error"].as_str()), (Some("error"), Some("sem rede")));
    }

    #[test]
    fn reads_the_version_from_the_properties_of_the_exe() {
        let t = temp();
        let b = t.0.join("build");
        let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        let exe = [b"MZ.".to_vec(), wide("ProductVersion\0\0"), b"texto solto do instalador".to_vec(), wide("ProductVersion\0\0"), wide("0.9.0-rc.4\0"), b"resto".to_vec()].concat();
        fs::write(b.join("launcher.exe"), &exe).unwrap();
        let s = ok(SaveSwitcher::new(Some(t.0.join("data"))));
        let l = ok(s.create_launcher(&json!({ "name": "Port", "launcherDir": b, "launcherExe": "launcher.exe", "gameSaveDir": "", "repo": "https://git.site.com/dono/port" })));
        assert_eq!(repo_of(&l), "https://git.site.com/dono/port");
        assert_eq!(report(&l, Some(&known("v0.9.0")))["status"], "unknown", "um número que o projeto nunca publicou não vale");
        let mut both = known("v0.9.0").unwrap();
        both.releases.extend(known("v0.9.0-rc.4").unwrap().releases);
        let r = report(&l, Some(&Ok(both)));
        assert_eq!((r["installed"].as_str(), r["status"].as_str()), (Some("0.9.0-rc.4"), Some("update")));
        // O arquivo da própria build vale mais que o exe.
        put(b.join("bin/version.json"), r#"{"version":"0.9.0"}"#);
        assert_eq!(report(&l, Some(&known("v0.9.0")))["status"], "current");
    }
}
