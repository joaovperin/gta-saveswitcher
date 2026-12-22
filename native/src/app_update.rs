//! Atualização do próprio YAGL, pelas releases do GitHub.
//!
//! O exe novo é baixado da página do projeto e conferido com o SHA-256 que o GitHub publica.
//! O exe em uso vira `<nome>.anterior.exe` na mesma pasta e o novo entra no lugar dele; quem
//! reabre o programa é a janela (main.rs).

use crate::mod_updates::{self as upd, Release};
use std::fs;
use std::path::{Path, PathBuf};

/// De onde vêm as versões do YAGL. Precisa ser público: a consulta é sem login.
pub const REPO: &str = "joaovperin/gta-saveswitcher";
pub const ASSET: &str = "YAGL.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A última release, se for mais nova que a versão em uso.
pub fn newer<'a>(current: &str, releases: &'a [Release]) -> Option<&'a Release> {
    upd::newest(releases).filter(|r| upd::compare(r.version(), current).is_gt())
}

/// A versão de uma tag, se for mais nova que a em uso.
pub fn newer_tag<'a>(current: &str, tag: &'a str) -> Option<&'a str> {
    let v = tag.trim_start_matches(['v', 'V']);
    upd::compare(v, current).is_gt().then_some(v)
}

/// Baixa o exe da release, já conferido, para dentro de `dir`.
pub fn download(r: &Release, dir: &Path) -> Result<PathBuf, String> {
    let asset = r
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(ASSET))
        .ok_or_else(|| format!("A versão {} saiu sem o {ASSET}.", r.version()))?;
    let (asset, sha) = upd::checked(REPO, asset)?;
    upd::fetch(asset, &sha, dir)
}

/// Põe o exe novo no lugar do que está em uso (o Windows deixa renomear um exe aberto).
pub fn swap_exe(exe: &Path, fresh: &Path) -> Result<(), String> {
    if !fs::read(fresh).is_ok_and(|b| b.starts_with(b"MZ")) {
        return Err("O arquivo baixado não é um programa do Windows.".into());
    }
    // Copia antes para a mesma pasta: daí em diante são só trocas de nome.
    let staged = exe.with_extension("novo.exe");
    fs::copy(fresh, &staged).map_err(|e| format!("Não deu pra gravar em \"{}\": {e}", staged.display()))?;
    let old = exe.with_extension("anterior.exe");
    let result = (|| {
        if old.exists() {
            fs::remove_file(&old).map_err(|e| format!("Não deu pra trocar \"{}\": {e}", old.display()))?;
        }
        fs::rename(exe, &old).map_err(|e| format!("Não deu pra guardar a versão atual: {e}"))?;
        fs::rename(&staged, exe).map_err(|e| {
            let back = fs::rename(&old, exe);
            match back {
                Ok(_) => format!("Não deu pra pôr a versão nova no lugar: {e}"),
                Err(_) => format!("Não deu pra pôr a versão nova no lugar ({e}). A anterior ficou em \"{}\".", old.display()),
            }
        })
    })();
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mod_updates::Release;
    use std::fs;
    use std::path::PathBuf;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn temp() -> Temp {
        let p = std::env::temp_dir().join(format!("yagl-app-{}", crate::fs_utils::random_hex(6)));
        fs::create_dir_all(&p).unwrap();
        Temp(p)
    }
    fn release(tag: &str) -> Release {
        serde_json::from_value(serde_json::json!({ "tag_name": tag })).unwrap()
    }

    #[test]
    fn only_a_newer_release_counts() {
        let list = [release("v1.0.9"), release("v1.0.17"), release("v1.0.16")];
        assert_eq!(newer("1.0.16", &list).unwrap().version(), "1.0.17");
        assert!(newer("1.0.17", &list).is_none());
        assert!(newer("1.1.0", &list).is_none());
        assert!(newer("1.0.0", &[]).is_none());
    }

    #[test]
    fn the_tag_alone_tells_if_there_is_a_newer_version() {
        assert_eq!(newer_tag("1.0.18", "v1.0.19"), Some("1.0.19"));
        assert_eq!(newer_tag("1.0.19", "v1.0.19"), None);
        assert_eq!(newer_tag("1.0.20", "v1.0.19"), None);
    }

    #[test]
    fn the_new_exe_takes_the_place_and_the_old_one_stays_beside() {
        let t = temp();
        let exe = t.0.join("YAGL.exe");
        let fresh = t.0.join("baixado.bin");
        fs::write(&exe, "MZ velho").unwrap();
        fs::write(t.0.join("YAGL.anterior.exe"), "MZ mais velho").unwrap();
        fs::write(&fresh, "MZ novo").unwrap();
        swap_exe(&exe, &fresh).unwrap();
        assert_eq!(fs::read_to_string(&exe).unwrap(), "MZ novo");
        assert_eq!(fs::read_to_string(t.0.join("YAGL.anterior.exe")).unwrap(), "MZ velho");
    }

    #[test]
    fn what_is_not_a_program_never_replaces_the_exe() {
        let t = temp();
        let exe = t.0.join("YAGL.exe");
        let fresh = t.0.join("baixado.bin");
        fs::write(&exe, "MZ velho").unwrap();
        fs::write(&fresh, "<html>").unwrap();
        assert!(swap_exe(&exe, &fresh).is_err());
        assert!(swap_exe(&exe, &t.0.join("nada.bin")).is_err());
        assert_eq!(fs::read_to_string(&exe).unwrap(), "MZ velho");
        assert!(!t.0.join("YAGL.anterior.exe").exists());
    }
}
