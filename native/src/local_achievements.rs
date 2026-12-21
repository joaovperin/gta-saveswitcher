//! Suporte ao mod Local Achievements (Kindeeer): `mods\local_achievements.dll`.
//!
//! O mod guarda tudo em `mods\Local-interactives\local_achievements.txt`, um arquivo com partes
//! `[[achievements.ini]]` (preferências), `[[achievements.txt]]` (progresso) e `[[checklist.txt]]`.
//! Cada perfil tem a sua pasta, e a do mod vira um Junction (ou uma cópia, no modo Cópia Segura).

use crate::errors::AppError;
use crate::fs_utils::{
    create_junction, inspect_path, normalize_win_path, remove_junction_only, remove_real_directory,
};
use chrono::Utc;
use std::fs;
use std::path::{Path, PathBuf};

pub const DLL_NAME: &str = "local_achievements.dll";
pub const DISABLED_DLL_NAME: &str = "local_achievements.dll.disabled";
pub const HOME: &str = "Local-interactives";
pub const DATA_FILE: &str = "local_achievements.txt";
pub const LOG_FILE: &str = "local_achievements.log";
const PACK_FILE: &str = "local_achievements.pak";
const SETTINGS_PART: &str = "achievements.ini";
const PROGRESS_PART: &str = "achievements.txt";
const DEFAULT_KEY: &str = "F7";

pub fn is_installed(mods_dir: &Path) -> bool {
    mods_dir.join(DLL_NAME).is_file() || mods_dir.join(DISABLED_DLL_NAME).is_file()
}

/// O arquivo do mod dentro de uma pasta de perfil ou da pasta `mods`.
pub fn data_file(dir: &Path) -> PathBuf {
    dir.join(HOME).join(DATA_FILE)
}

fn io_err(e: std::io::Error, what: &str, path: &Path) -> AppError {
    AppError::from_io(e, what, Some(&path.to_string_lossy()))
}

fn part(text: &str, name: &str) -> Option<String> {
    let mut found: Option<String> = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let header = line.trim().strip_prefix("[[").and_then(|r| r.strip_suffix("]]"));
        match (header, found.as_mut()) {
            (Some(_), Some(_)) => break,
            (Some(n), None) if n == name => found = Some(String::new()),
            (None, Some(out)) => {
                out.push_str(line);
                out.push('\n');
            }
            _ => {}
        }
    }
    found
}

fn read(path: &Path) -> Option<String> {
    fs::read(path).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// As linhas `<id> <percentual> <desbloqueado em>`; None quando não há progresso guardado.
pub fn progress_text(dir: &Path) -> Option<String> {
    part(&read(&data_file(dir))?, PROGRESS_PART)
}

/// A tecla que abre a lista no jogo, como está nas preferências do mod.
pub fn shortcut(dir: &Path) -> String {
    read(&data_file(dir))
        .and_then(|t| part(&t, SETTINGS_PART))
        .and_then(|ini| {
            ini.lines()
                .map(|l| l.split(';').next().unwrap_or(""))
                .filter_map(|l| l.split_once('='))
                .find(|(k, _)| k.trim() == "key")
                .map(|(_, v)| v.trim().to_string())
        })
        .filter(|k| !k.is_empty() && !k.eq_ignore_ascii_case("off"))
        .unwrap_or_else(|| DEFAULT_KEY.into())
}

/// Um perfil sem progresso começa do zero, mas com as mesmas preferências (tecla, idioma, estilo).
fn settings_only(text: &str) -> String {
    let mut out = String::from(
        "; Local Achievements: your progress, settings and ticks, kept on this PC only.\n; Delete this file to start anew.\n",
    );
    if let Some(ini) = part(text, SETTINGS_PART) {
        out.push_str(&format!("\n[[{}]]\n{}", SETTINGS_PART, ini));
    }
    out
}

fn put(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| io_err(e, "criar pasta do Local Achievements", dir))?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes).map_err(|e| io_err(e, "gravar o progresso do Local Achievements", &tmp))?;
    fs::rename(&tmp, path).map_err(|e| io_err(e, "gravar o progresso do Local Achievements", path))
}

/// Guarda o arquivo que está na pasta do mod no perfil dono dele. Um arquivo diferente que o
/// perfil já tenha nunca é perdido: o que sai de uso fica ao lado, com a data no nome.
fn keep_in_profile(current: &Path, owner_file: &Path, current_is_newer: bool) -> Result<(), AppError> {
    if !current.is_file() {
        return Ok(());
    }
    let bytes = fs::read(current).map_err(|e| io_err(e, "ler o progresso do Local Achievements", current))?;
    if !owner_file.is_file() {
        return put(owner_file, &bytes);
    }
    let own = fs::read(owner_file).map_err(|e| io_err(e, "ler o progresso do perfil", owner_file))?;
    if own == bytes {
        return Ok(());
    }
    if current_is_newer {
        return put(owner_file, &bytes);
    }
    let aside = owner_file.with_file_name(format!(
        "local_achievements.antes-{}.txt",
        Utc::now().format("%Y%m%d-%H%M%S%3f")
    ));
    put(&aside, &bytes)
}

pub fn is_linked(mods_dir: &Path, profile_ach_dir: &Path) -> bool {
    let want = normalize_win_path(&profile_ach_dir.join(HOME).to_string_lossy());
    inspect_path(&mods_dir.join(HOME))
        .map(|i| i.kind == "junction" && i.target.as_deref().is_some_and(|t| normalize_win_path(t) == want))
        .unwrap_or(false)
}

/// Deixa a pasta do mod com o progresso de `target`. `previous` é a pasta do perfil que estava
/// ativo: é dele o progresso encontrado numa pasta real. Devolve se algo mudou.
pub fn activate(
    mods_dir: &Path,
    target: &Path,
    previous: Option<&Path>,
    junction_mode: bool,
) -> Result<bool, AppError> {
    if !is_installed(mods_dir) || (junction_mode && is_linked(mods_dir, target)) {
        return Ok(false);
    }
    let home = mods_dir.join(HOME);
    let live = home.join(DATA_FILE);
    let target_file = data_file(target);
    let live_text = read(&live).unwrap_or_default();
    let kind = inspect_path(&home)?.kind;

    if kind == "directory" {
        let owner = previous.unwrap_or(target);
        // O pacote de fotos (650 MB) também pode ficar nesta pasta; ao lado da DLL vale para todos.
        let pack = home.join(PACK_FILE);
        let shared_pack = mods_dir.join(PACK_FILE);
        if pack.is_file() && !shared_pack.exists() {
            fs::rename(&pack, &shared_pack)
                .map_err(|e| io_err(e, "mover o pacote de fotos do Local Achievements", &pack))?;
        }
        // No modo cópia a pasta do mod é a que o jogo usou por último, então é a mais nova.
        keep_in_profile(&live, &data_file(owner), !junction_mode && previous.is_some())?;
        let log = home.join(LOG_FILE);
        let kept_log = owner.join(HOME).join(LOG_FILE);
        if log.is_file() && !kept_log.exists() {
            let _ = fs::copy(&log, &kept_log);
        }
    }
    if !target_file.is_file() {
        put(&target_file, settings_only(&live_text).as_bytes())?;
    }

    if kind == "junction" {
        remove_junction_only(&home)?;
    }
    if junction_mode {
        if kind == "directory" {
            remove_real_directory(&home)?;
        }
        create_junction(&target.join(HOME), &home)?;
    } else {
        let bytes = fs::read(&target_file).map_err(|e| io_err(e, "ler o progresso do perfil", &target_file))?;
        put(&live, &bytes)?;
    }
    Ok(true)
}

/// Antes de excluir um perfil: solta o link e deixa só as preferências na pasta do mod.
pub fn detach(mods_dir: &Path, profile_ach_dir: &Path) -> Result<(), AppError> {
    if !is_linked(mods_dir, profile_ach_dir) {
        return Ok(());
    }
    let settings = settings_only(&read(&data_file(profile_ach_dir)).unwrap_or_default());
    remove_junction_only(&mods_dir.join(HOME))?;
    put(&data_file(mods_dir), settings.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::switcher::SaveSwitcher;
    use serde_json::{json, Value};

    const A: &str = "; about\n\n[[achievements.ini]]\n; The key\nkey = F12\nlanguage = pt\n\n[[achievements.txt]]\n# progress\n1\t100\t1797367463\n34\t78\t0\n\n[[achievements.backup-20261215-175645.txt]]\n2\t100\t5\n\n[[checklist.txt]]\nwaink\t3\n";

    // A pasta do Meritline vem de uma variável de ambiente, que é do processo todo: um teste por vez.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct Temp(PathBuf, #[allow(dead_code)] std::sync::MutexGuard<'static, ()>);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn ok<T>(r: Result<T, AppError>) -> T {
        r.unwrap_or_else(|e| panic!("{}", e.to_response_json()))
    }
    fn id(v: Value) -> String {
        v["profile"]["id"].as_str().unwrap().into()
    }
    fn setup(name: &str, mode: &str) -> (Temp, SaveSwitcher, PathBuf, String, String) {
        let one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("ss-local-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&root);
        // Nunca tocar na pasta real do Meritline deste PC.
        std::env::set_var("GTAVI_SWITCHER_MERITLINE_ACH_DIR", root.join("meritline"));
        let saves = root.join(r"data\7952987A\saves");
        let mods = root.join(r"run\mods");
        fs::create_dir_all(saves.join("0009000000000001")).unwrap();
        fs::write(saves.join(r"0009000000000001\s"), "save").unwrap();
        fs::create_dir_all(&mods).unwrap();
        fs::write(root.join(r"run\launch.cmd"), "").unwrap();
        fs::write(mods.join(DLL_NAME), "dll").unwrap();
        ok(put(&data_file(&mods), A.as_bytes()));
        let s = ok(SaveSwitcher::new(Some(root.join("app"))));
        ok(s.create_launcher(&json!({
            "name": "V", "launcherDir": root.join("run"), "launcherExe": "launch.cmd", "gameSaveDir": saves
        })));
        ok(s.update_settings(&json!({ "switchMode": mode })));
        let a = id(ok(s.create_profile(&json!({ "name": "A", "sourceMode": "current_game" }))));
        let b = id(ok(s.create_profile(&json!({ "name": "B", "sourceMode": "empty" }))));
        (Temp(root, one), s, mods, a, b)
    }
    fn go(s: &SaveSwitcher, id: &str) {
        let mut v = ok(s.switch_profile(id, &json!({})));
        if v["requiresConfirmation"] == true {
            v = ok(s.switch_profile(id, &json!({ "resolution": "backup_and_replace" })));
        }
        assert_eq!(v["requiresConfirmation"], false);
    }
    fn unlocked(s: &SaveSwitcher, id: &str) -> u64 {
        ok(s.get_profile_achievements(id))["unlocked"].as_u64().unwrap()
    }
    fn live(mods: &Path) -> String {
        fs::read_to_string(data_file(mods)).unwrap()
    }

    #[test]
    fn reads_only_the_current_progress_and_the_key() {
        let (_t, s, mods, a, _) = setup("read", "junction");
        assert!(!progress_text(&mods).unwrap().contains("2\t100\t5"));
        go(&s, &a);
        let v = ok(s.get_profile_achievements(&a));
        assert_eq!(
            v["entries"],
            json!([{"id":1,"pct":100,"unlockedAt":1797367463u64},{"id":34,"pct":78,"unlockedAt":0}])
        );
        let st = ok(s.get_state());
        assert_eq!(st["achievementsStatus"]["provider"], "local");
        assert_eq!(st["achievementsStatus"]["shortcut"], "F12");
        assert_eq!(st["achievementsStatus"]["installed"], true);
    }

    fn isolates(mode: &str) {
        let (_t, s, mods, a, b) = setup(&format!("iso-{mode}"), mode);
        go(&s, &a);
        assert_eq!(live(&mods), A);
        go(&s, &b);
        // B começa do zero, com as preferências de A.
        assert_eq!((unlocked(&s, &a), unlocked(&s, &b)), (1, 0));
        assert_eq!(shortcut(&mods), "F12");
        assert!(progress_text(&mods).is_none());
        // O mod grava em B.
        let played = format!("{}\n[[achievements.txt]]\n5\t100\t9\n6\t100\t9\n", settings_only(A));
        fs::write(data_file(&mods), played).unwrap();
        go(&s, &a);
        assert_eq!(live(&mods), A);
        assert_eq!((unlocked(&s, &a), unlocked(&s, &b)), (1, 2));
    }
    #[test]
    fn isolates_by_junction() {
        isolates("junction");
    }
    #[test]
    fn isolates_by_copy() {
        isolates("copy");
    }

    #[test]
    fn copy_mode_keeps_new_progress_when_the_same_profile_plays_again() {
        let (_t, s, mods, a, _) = setup("again", "copy");
        go(&s, &a);
        let newer = A.replace("34\t78\t0", "34\t100\t7");
        fs::write(data_file(&mods), &newer).unwrap();
        go(&s, &a);
        assert_eq!(live(&mods), newer);
        assert_eq!(unlocked(&s, &a), 2);
    }

    #[test]
    fn first_switch_gives_the_progress_to_the_profile_that_was_active() {
        let (_t, s, mods, a, b) = setup("first", "junction");
        go(&s, &a);
        // Como numa versão anterior do app: A ativo, pasta do mod ainda real.
        ok(remove_junction_only(&mods.join(HOME)));
        fs::remove_dir_all(s.store.get_profile_achievements_dir(&a).join(HOME)).unwrap();
        ok(put(&data_file(&mods), A.as_bytes()));
        fs::write(mods.join(HOME).join(PACK_FILE), "fotos").unwrap();
        assert_eq!((unlocked(&s, &a), unlocked(&s, &b)), (1, 0));
        go(&s, &b);
        assert_eq!((unlocked(&s, &a), unlocked(&s, &b)), (1, 0));
        assert!(mods.join(PACK_FILE).is_file());
    }

    #[test]
    fn a_folder_the_mod_recreated_is_kept_aside() {
        let (_t, s, mods, a, _) = setup("aside", "junction");
        go(&s, &a);
        ok(remove_junction_only(&mods.join(HOME)));
        ok(put(&data_file(&mods), b"[[achievements.txt]]\n9 100 1\n"));
        go(&s, &a);
        assert_eq!(live(&mods), A);
        assert!(fs::read_dir(mods.join(HOME))
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("local_achievements.antes-")));
    }

    #[test]
    fn toggling_renames_the_dll_and_deleting_keeps_the_settings() {
        let (_t, s, mods, a, _) = setup("toggle", "junction");
        go(&s, &a);
        ok(s.update_profile(&a, &json!({ "disableAchievements": true })));
        assert!(mods.join(DISABLED_DLL_NAME).is_file() && !mods.join(DLL_NAME).exists());
        ok(s.update_profile(&a, &json!({ "disableAchievements": false })));
        assert!(mods.join(DLL_NAME).is_file());
        ok(s.delete_profile(&a));
        assert_eq!(ok(inspect_path(&mods.join(HOME))).kind, "directory");
        assert_eq!(shortcut(&mods), "F12");
        assert!(progress_text(&mods).is_none());
    }
}
