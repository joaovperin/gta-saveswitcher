use crate::errors::AppError;
use crate::fs_utils::*;
use crate::local_achievements;
use crate::logger::Logger;
use crate::store::*;
use crate::windows_ops::*;
use chrono::Utc;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

const PROFILE_COLORS: [&str; 6] = [
    "#ff2e93", "#00e5ff", "#ff9f1c", "#9b5de5", "#00f5a0", "#ff595e",
];

const TRUEKEYS_MAIN_DLL: &str = "amd_fidelityfx_loader_xbox.dll";
const TRUEKEYS_ORIG_DLL: &str = "amd_fidelityfx_loader_xbox_original.dll";
const TRUEKEYS_STASHED_DLL: &str = "amd_fidelityfx_loader_xbox_truekeys.dll";
const TRUEKEYS_INI_FILE: &str = "truekeys.ini";
const TRUEKEYS_EXPORT_MARKER: &[u8] = b"truekeys_dll_main";
const DLC_OWNED_VALUE: &str = "9PN4LLBR8RCH,9PLVSSH8849X";
const DLC_REQUIRED_IDS: [&str; 2] = ["9PN4LLBR8RCH", "9PLVSSH8849X"];
const ACHIEVEMENTS_DLL_NAME: &str = "Achievements.dll";
const ACHIEVEMENTS_DISABLED_DLL_NAME: &str = "Achievements.dll.disabled";
const ACHIEVEMENTS_CONFIG_FILE: &str = "config.ini";
const ACHIEVEMENTS_LOG_FILE: &str = "achievements.log";
const ACHIEVEMENTS_PROGRESS_FILE: &str = "progress.txt";
const ACHIEVEMENTS_PINNED_FILE: &str = "pinned-achievements.txt";
const ACHIEVEMENTS_TOTAL: usize = 54;
const MERITLINE_MARKER: &[u8] = b"meritline.invalid";

fn contains_subslice(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    let first = needle[0];
    let limit = haystack.len() - needle.len();
    let mut i = 0;
    while i <= limit {
        if let Some(pos) = haystack[i..=limit].iter().position(|&b| b == first) {
            let idx = i + pos;
            if &haystack[idx..idx + needle.len()] == needle {
                return true;
            }
            i = idx + 1;
        } else {
            break;
        }
    }
    false
}

fn is_truekeys_dll(path: &Path) -> bool {
    match fs::read(path) {
        Ok(bytes) => contains_subslice(&bytes, TRUEKEYS_EXPORT_MARKER),
        Err(_) => false,
    }
}

fn resolve_game_dir_for_launcher(launcher_dir: &str) -> Option<PathBuf> {
    let trimmed = launcher_dir.trim();
    if trimmed.is_empty() {
        return None;
    }
    let base = Path::new(trimmed);
    if !base.is_dir() {
        return None;
    }

    // 1) GimzzyLarp: game-dir.txt
    let game_dir_txt = base.join("game-dir.txt");
    if let Ok(content) = fs::read_to_string(&game_dir_txt) {
        if let Some(first_line) = content
            .trim_start_matches('\u{feff}')
            .lines()
            .map(|l| l.trim().trim_matches('"'))
            .find(|l| !l.is_empty())
        {
            let p = PathBuf::from(first_line);
            if p.is_dir() {
                return Some(p);
            }
        }
    }

    // 2) CNF larp: options.ini (game_dir = ...)
    let options_ini = base.join("options.ini");
    if let Ok(content) = fs::read_to_string(&options_ini) {
        for raw_line in content.trim_start_matches('\u{feff}').lines() {
            let clean = raw_line.split([';', '#']).next().unwrap_or("").trim();
            if let Some((k, v)) = clean.split_once('=') {
                if k.trim().eq_ignore_ascii_case("game_dir") {
                    let val = v.trim().trim_matches('"');
                    if !val.is_empty() {
                        let p = PathBuf::from(val);
                        if p.is_dir() {
                            return Some(p);
                        }
                    }
                }
            }
        }
    }

    // 3) Launcher dir itself is the game dir
    if base.join("game_scarlett_master.exe").is_file() || base.join(TRUEKEYS_MAIN_DLL).is_file() {
        return Some(base.to_path_buf());
    }

    // 4) Fallback: immediate sibling directory containing game_scarlett_master.exe
    if let Some(parent) = base.parent() {
        if let Ok(entries) = fs::read_dir(parent) {
            for entry in entries.flatten() {
                let candidate = entry.path();
                if candidate.is_dir() && candidate.join("game_scarlett_master.exe").is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    None
}

fn inspect_truekeys_in_game_dir(game_dir: Option<&Path>, disable_on_play: bool) -> Value {
    let Some(dir) = game_dir else {
        return json!({
            "gameDir": Value::Null,
            "installed": false,
            "state": "not_installed",
            "disableOnPlay": disable_on_play,
            "iniPath": Value::Null,
            "iniExists": false
        });
    };

    let main_dll = dir.join(TRUEKEYS_MAIN_DLL);
    let orig_dll = dir.join(TRUEKEYS_ORIG_DLL);
    let stashed_dll = dir.join(TRUEKEYS_STASHED_DLL);
    let ini_path = dir.join(TRUEKEYS_INI_FILE);
    let ini_exists = ini_path.is_file();

    let main_exists = main_dll.is_file();
    let orig_exists = orig_dll.is_file();
    let stashed_exists = stashed_dll.is_file();

    let main_is_tk = main_exists && is_truekeys_dll(&main_dll);
    let orig_is_tk = orig_exists && is_truekeys_dll(&orig_dll);
    let stashed_is_tk = stashed_exists && is_truekeys_dll(&stashed_dll);

    let (state, installed) = if main_is_tk && orig_exists && !orig_is_tk {
        ("enabled", true)
    } else if main_exists && !main_is_tk && stashed_is_tk {
        ("disabled", true)
    } else if !main_is_tk && !orig_exists && !stashed_exists {
        ("not_installed", false)
    } else {
        ("unknown", main_is_tk || stashed_is_tk)
    };

    json!({
        "gameDir": dir.to_string_lossy(),
        "installed": installed,
        "state": state,
        "disableOnPlay": disable_on_play,
        "iniPath": ini_path.to_string_lossy(),
        "iniExists": ini_exists
    })
}

fn resolve_game_achievements_dir(game_save_dir: &str) -> Option<PathBuf> {
    let trimmed = game_save_dir.trim();
    if trimmed.is_empty() {
        return None;
    }
    let save_path = Path::new(trimmed);
    let title_dir = save_path.parent()?;
    let data_dir = title_dir.parent()?;
    Some(data_dir.join("achievements"))
}

fn resolve_meritline_achievements_dir() -> Option<PathBuf> {
    if let Ok(ov) = std::env::var("GTAVI_SWITCHER_MERITLINE_ACH_DIR") {
        let trimmed = ov.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    if let Ok(env_dir) = std::env::var("VICTORY_ACH_DIR") {
        let trimmed = env_dir.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    let local_app_data = std::env::var("LOCALAPPDATA").ok()?;
    let trimmed = local_app_data.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(PathBuf::from(trimmed).join("victory").join("Achievements"))
}

fn detect_achievements_provider(dll_path: Option<&Path>) -> &'static str {
    let Some(p) = dll_path else {
        return "unknown";
    };
    if !p.is_file() {
        return "unknown";
    }
    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if name.starts_with(local_achievements::DLL_NAME) {
        return "local";
    }
    match fs::read(p) {
        Ok(bytes) => {
            if contains_subslice(&bytes, MERITLINE_MARKER) {
                "meritline"
            } else {
                "sumonoir"
            }
        }
        Err(_) => "unknown",
    }
}

fn resolve_achievements_mods_dir(launcher_dir: &str) -> Option<PathBuf> {
    let trimmed = launcher_dir.trim();
    if trimmed.is_empty() {
        return None;
    }
    let base = Path::new(trimmed);
    if !base.is_dir() {
        return None;
    }
    let root_mods = base.join("mods");
    let bin_mods = base.join("bin").join("mods");
    for candidate in [&root_mods, &bin_mods] {
        if candidate.join(ACHIEVEMENTS_DLL_NAME).is_file()
            || candidate.join(ACHIEVEMENTS_DISABLED_DLL_NAME).is_file()
            || local_achievements::is_installed(candidate)
        {
            return Some(candidate.clone());
        }
    }
    if root_mods.is_dir() {
        return Some(root_mods);
    }
    if bin_mods.is_dir() {
        return Some(bin_mods);
    }
    Some(root_mods)
}

/// A DLL de achievements da pasta `mods` e o nome dela quando pausada.
fn achievements_dll_paths(mods_dir: &Path) -> (PathBuf, PathBuf) {
    let active = mods_dir.join(ACHIEVEMENTS_DLL_NAME);
    let disabled = mods_dir.join(ACHIEVEMENTS_DISABLED_DLL_NAME);
    if !active.is_file() && !disabled.is_file() && local_achievements::is_installed(mods_dir) {
        return (
            mods_dir.join(local_achievements::DLL_NAME),
            mods_dir.join(local_achievements::DISABLED_DLL_NAME),
        );
    }
    (active, disabled)
}

fn has_achievements_progress(dir: &Path) -> bool {
    dir.join(ACHIEVEMENTS_PROGRESS_FILE).is_file() || local_achievements::data_file(dir).is_file()
}

/// Onde está o progresso do perfil ativo enquanto a pasta do mod ainda não foi ligada a ele.
fn live_achievements_dir(launcher_dir: &str, game_save_dir: &str) -> Option<PathBuf> {
    resolve_meritline_achievements_dir()
        .filter(|d| has_achievements_progress(d))
        .or_else(|| resolve_game_achievements_dir(game_save_dir).filter(|d| has_achievements_progress(d)))
        .or_else(|| {
            resolve_achievements_mods_dir(launcher_dir)
                .filter(|d| local_achievements::is_installed(d) && has_achievements_progress(d))
        })
}

fn read_text_maybe_utf16(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    if bytes.starts_with(&[0xff, 0xfe]) {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&units).ok();
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn parse_achievements_progress_entries(dir: &Path) -> Vec<(u32, u8, u64)> {
    let path = dir.join(ACHIEVEMENTS_PROGRESS_FILE);
    let mut text = read_text_maybe_utf16(&path).unwrap_or_default();
    if let Some(local) = local_achievements::progress_text(dir) {
        text.push('\n');
        text.push_str(&local);
    }
    let mut by_id: std::collections::BTreeMap<u32, (u8, u64)> = std::collections::BTreeMap::new();
    for line in text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let nums: Vec<u64> = line
            .split_whitespace()
            .filter_map(|x| x.parse::<u64>().ok())
            .collect();
        let (id, pct, at) = match nums.as_slice() {
            [id, pct, at] => (*id, *pct, *at),
            [id, pct] => (*id, *pct, 0),
            _ => continue,
        };
        if id == 0 || id > 4096 {
            continue;
        }
        let id32 = id as u32;
        let pct8 = pct.min(100) as u8;
        by_id
            .entry(id32)
            .and_modify(|(prev_pct, prev_at)| {
                *prev_pct = (*prev_pct).max(pct8);
                if at > 0 {
                    *prev_at = if *prev_at > 0 { (*prev_at).min(at) } else { at };
                }
            })
            .or_insert((pct8, at));
    }
    by_id
        .into_iter()
        .map(|(id, (pct, at))| (id, pct, at))
        .collect()
}

fn read_pinned_achievements(dir: &Path) -> Vec<u32> {
    let path = dir.join(ACHIEVEMENTS_PINNED_FILE);
    let Some(text) = read_text_maybe_utf16(&path) else {
        return Vec::new();
    };
    let mut set = std::collections::BTreeSet::new();
    for raw in text.trim_start_matches('\u{feff}').lines() {
        if let Ok(id) = raw.trim().parse::<u32>() {
            if id >= 1 && (id as usize) <= ACHIEVEMENTS_TOTAL + 1 {
                set.insert(id);
            }
        }
    }
    set.into_iter().collect()
}

fn write_pinned_achievements(dir: &Path, ids: &[u32]) -> Result<Vec<u32>, AppError> {
    fs::create_dir_all(dir).map_err(|e| {
        AppError::from_io(e, "garantir pasta de achievements do perfil", Some(&dir.to_string_lossy()))
    })?;
    let mut set = std::collections::BTreeSet::new();
    for &id in ids {
        if id >= 1 && (id as usize) <= ACHIEVEMENTS_TOTAL + 1 {
            set.insert(id);
        }
    }
    let sorted: Vec<u32> = set.into_iter().collect();
    let content: String = sorted.iter().map(|id| format!("{}\n", id)).collect();
    let target = dir.join(ACHIEVEMENTS_PINNED_FILE);
    let tmp = dir.join(format!("{}.tmp", ACHIEVEMENTS_PINNED_FILE));
    fs::write(&tmp, content).map_err(|e| {
        AppError::from_io(e, "gravar pinned-achievements.txt temporário", Some(&tmp.to_string_lossy()))
    })?;
    fs::rename(&tmp, &target).map_err(|e| {
        AppError::from_io(e, "atualizar pinned-achievements.txt", Some(&target.to_string_lossy()))
    })?;
    Ok(sorted)
}

fn count_achievements_progress(dir: &Path) -> (usize, usize) {
    let entries = parse_achievements_progress_entries(dir);
    let count = entries
        .iter()
        .filter(|(_, pct, at)| *pct >= 100 || *at > 0)
        .count();
    (count, ACHIEVEMENTS_TOTAL.max(count))
}

fn inspect_achievements_status(
    launcher_dir: &str,
    game_save_dir: &str,
    profile_ach_dir: Option<&Path>,
    disable_on_play: bool,
) -> Value {
    let mods_dir = resolve_achievements_mods_dir(launcher_dir);
    let game_ach_dir = resolve_game_achievements_dir(game_save_dir);
    let meritline_ach_dir = resolve_meritline_achievements_dir();

    let (installed, state, dll_path) = if let Some(ref mdir) = mods_dir {
        let (active, disabled) = achievements_dll_paths(mdir);
        if active.is_file() {
            (true, "enabled", Some(active))
        } else if disabled.is_file() {
            (true, "disabled", Some(disabled))
        } else {
            (false, "not_installed", Some(active))
        }
    } else {
        (false, "not_installed", None)
    };

    let provider = if installed {
        detect_achievements_provider(dll_path.as_deref())
    } else {
        "unknown"
    };

    let config_path = profile_ach_dir
        .map(|d| d.join(ACHIEVEMENTS_CONFIG_FILE))
        .filter(|p| p.is_file())
        .or_else(|| {
            game_ach_dir
                .as_ref()
                .map(|d| d.join(ACHIEVEMENTS_CONFIG_FILE))
                .filter(|p| p.is_file())
        })
        .or_else(|| profile_ach_dir.map(|d| d.join(ACHIEVEMENTS_CONFIG_FILE)))
        .or_else(|| game_ach_dir.as_ref().map(|d| d.join(ACHIEVEMENTS_CONFIG_FILE)));

    let log_path = profile_ach_dir
        .map(|d| d.join(ACHIEVEMENTS_LOG_FILE))
        .filter(|p| p.is_file())
        .or_else(|| {
            meritline_ach_dir
                .as_ref()
                .map(|d| d.join(ACHIEVEMENTS_LOG_FILE))
                .filter(|p| p.is_file())
        })
        .or_else(|| {
            game_ach_dir
                .as_ref()
                .map(|d| d.join(ACHIEVEMENTS_LOG_FILE))
                .filter(|p| p.is_file())
        })
        .or_else(|| profile_ach_dir.map(|d| d.join(ACHIEVEMENTS_LOG_FILE)))
        .or_else(|| meritline_ach_dir.as_ref().map(|d| d.join(ACHIEVEMENTS_LOG_FILE)))
        .or_else(|| game_ach_dir.as_ref().map(|d| d.join(ACHIEVEMENTS_LOG_FILE)));

    let themes_dir = profile_ach_dir
        .map(|d| d.join("themes"))
        .or_else(|| meritline_ach_dir.as_ref().map(|d| d.join("themes")));

    // Do mod Local Achievements: a pasta do perfil ou, antes do primeiro Play, a de mods.
    let local_dir = profile_ach_dir
        .filter(|d| local_achievements::data_file(d).is_file())
        .or(mods_dir.as_deref())
        .filter(|_| provider == "local");
    let shortcut = local_dir.map(local_achievements::shortcut);
    let (config_path, log_path, themes_dir) = match local_dir {
        Some(d) => (
            Some(local_achievements::data_file(d)),
            Some(d.join(local_achievements::HOME).join(local_achievements::LOG_FILE)),
            None,
        ),
        None => (config_path, log_path, themes_dir),
    };

    let config_exists = config_path.as_ref().is_some_and(|p| p.is_file());
    let log_exists = log_path.as_ref().is_some_and(|p| p.is_file());

    json!({
        "installed": installed,
        "state": state,
        "provider": provider,
        "shortcut": shortcut,
        "disableOnPlay": disable_on_play,
        "modsDir": mods_dir.map(|p| p.to_string_lossy().to_string()),
        "dllPath": dll_path.map(|p| p.to_string_lossy().to_string()),
        "gameAchievementsDir": game_ach_dir.map(|p| p.to_string_lossy().to_string()),
        "meritlineAchievementsDir": meritline_ach_dir.map(|p| p.to_string_lossy().to_string()),
        "themesDir": themes_dir.map(|p| p.to_string_lossy().to_string()),
        "configPath": config_path.map(|p| p.to_string_lossy().to_string()),
        "configExists": config_exists,
        "logPath": log_path.map(|p| p.to_string_lossy().to_string()),
        "logExists": log_exists
    })
}

fn copy_achievements_for_share(src: &Path, dst: &Path) -> Result<usize, AppError> {
    if !src.is_dir() {
        return Ok(0);
    }
    fs::create_dir_all(dst).map_err(|e| {
        AppError::from_io(e, "criar pasta de achievements no pacote", Some(&dst.to_string_lossy()))
    })?;
    let mut copied = 0usize;
    let entries = fs::read_dir(src).map_err(|e| {
        AppError::from_io(e, "ler pasta de achievements", Some(&src.to_string_lossy()))
    })?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name == ACHIEVEMENTS_LOG_FILE
            || name == local_achievements::LOG_FILE
            || name.ends_with(".tmp")
            || name.ends_with(".pak")
        {
            continue;
        }
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copied += copy_achievements_for_share(&from, &to)?;
        } else if from.is_file() {
            fs::copy(&from, &to).map_err(|e| {
                AppError::from_io(e, "copiar arquivo de achievements", Some(&from.to_string_lossy()))
            })?;
            copied += 1;
        }
    }
    Ok(copied)
}

fn copy_missing_recursive(src: &Path, dst: &Path) -> Result<(), AppError> {
    if !src.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dst).map_err(|e| {
        AppError::from_io(e, "criar pasta de achievements do perfil", Some(&dst.to_string_lossy()))
    })?;
    let entries = fs::read_dir(src).map_err(|e| {
        AppError::from_io(e, "ler pasta de achievements existente", Some(&src.to_string_lossy()))
    })?;
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_missing_recursive(&from, &to)?;
        } else if from.is_file() && !to.exists() {
            let _ = fs::copy(&from, &to);
        }
    }
    Ok(())
}

fn inspect_dlc_status(launcher_dir: &str) -> Value {
    let trimmed = launcher_dir.trim();
    if trimmed.is_empty() || !Path::new(trimmed).is_dir() {
        return json!({
            "available": false,
            "enabled": false,
            "partial": false,
            "hasOptionsLicense": false,
            "hasExtraEnvOwned": false,
            "optionsPath": Value::Null,
            "extraEnvPath": Value::Null
        });
    }

    let base = Path::new(trimmed);
    let options_path = base.join("options.ini");
    let extra_env_path = base.join("bin").join("extra-env.txt");

    let mut has_options_license = false;
    if let Ok(content) = fs::read_to_string(&options_path) {
        for raw_line in content.trim_start_matches('\u{feff}').lines() {
            let clean = raw_line.split([';', '#']).next().unwrap_or("").trim();
            if let Some((k, v)) = clean.split_once('=') {
                if k.trim().eq_ignore_ascii_case("licenses") {
                    has_options_license = v.trim().eq_ignore_ascii_case("all");
                }
            }
        }
    }

    let mut has_extra_env_owned = false;
    if let Ok(content) = fs::read_to_string(&extra_env_path) {
        for raw_line in content.trim_start_matches('\u{feff}').lines() {
            let trimmed_line = raw_line.trim();
            if trimmed_line.is_empty() || trimmed_line.starts_with('#') || trimmed_line.starts_with(';') {
                continue;
            }
            if let Some((k, v)) = trimmed_line.split_once('=') {
                if k.trim() == "LARP_OWNED" {
                    let upper = v.trim().to_ascii_uppercase();
                    has_extra_env_owned = DLC_REQUIRED_IDS.iter().all(|id| upper.contains(id));
                }
            }
        }
    }

    let enabled = has_options_license && has_extra_env_owned;
    let partial = has_options_license != has_extra_env_owned;

    json!({
        "available": true,
        "enabled": enabled,
        "partial": partial,
        "hasOptionsLicense": has_options_license,
        "hasExtraEnvOwned": has_extra_env_owned,
        "optionsPath": options_path.to_string_lossy(),
        "extraEnvPath": extra_env_path.to_string_lossy()
    })
}

fn update_options_ini_licenses(options_path: &Path, enabled: bool) -> Result<(), AppError> {
    if !enabled && !options_path.is_file() {
        return Ok(());
    }
    let existing = if options_path.is_file() {
        fs::read_to_string(options_path).map_err(|e| {
            AppError::from_io(e, "ler options.ini do launcher", Some(&options_path.to_string_lossy()))
        })?
    } else {
        String::new()
    };

    let eol = if existing.contains("\r\n") || existing.is_empty() {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines: Vec<String> = if existing.is_empty() {
        Vec::new()
    } else {
        existing.lines().map(|l| l.to_string()).collect()
    };

    let target_line = if enabled {
        "licenses = all"
    } else {
        "licenses = none"
    };

    let mut replaced = false;
    let mut out_lines: Vec<String> = Vec::with_capacity(lines.len() + 1);
    for line in lines.drain(..) {
        let clean = line
            .trim_start_matches('\u{feff}')
            .split([';', '#'])
            .next()
            .unwrap_or("")
            .trim();
        let is_licenses_key = clean
            .split_once('=')
            .map(|(k, _)| k.trim().eq_ignore_ascii_case("licenses"))
            .unwrap_or(false);
        if is_licenses_key {
            if !replaced {
                out_lines.push(target_line.to_string());
                replaced = true;
            }
        } else {
            out_lines.push(line);
        }
    }

    if enabled && !replaced {
        out_lines.push(target_line.to_string());
    }

    let mut final_text = out_lines.join(eol);
    if !final_text.is_empty() {
        final_text.push_str(eol);
    }
    fs::write(options_path, final_text).map_err(|e| {
        AppError::from_io(e, "salvar options.ini do launcher", Some(&options_path.to_string_lossy()))
    })
}

fn update_extra_env_owned(extra_env_path: &Path, enabled: bool) -> Result<(), AppError> {
    if !enabled && !extra_env_path.is_file() {
        return Ok(());
    }
    if enabled {
        if let Some(parent) = extra_env_path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                AppError::from_io(e, "garantir pasta bin do launcher", Some(&parent.to_string_lossy()))
            })?;
        }
    }
    let existing = if extra_env_path.is_file() {
        fs::read_to_string(extra_env_path).map_err(|e| {
            AppError::from_io(e, "ler bin\\extra-env.txt do launcher", Some(&extra_env_path.to_string_lossy()))
        })?
    } else {
        String::new()
    };

    let eol = if existing.contains("\r\n") || existing.is_empty() {
        "\r\n"
    } else {
        "\n"
    };
    let lines: Vec<String> = if existing.is_empty() {
        Vec::new()
    } else {
        existing.lines().map(|l| l.to_string()).collect()
    };

    let target_line = format!("LARP_OWNED={}", DLC_OWNED_VALUE);
    let mut replaced = false;
    let mut out_lines: Vec<String> = Vec::with_capacity(lines.len() + 1);
    for line in lines {
        let trimmed = line.trim_start_matches('\u{feff}').trim();
        let is_owned_key = !trimmed.starts_with('#')
            && !trimmed.starts_with(';')
            && trimmed
                .split_once('=')
                .map(|(k, _)| k.trim() == "LARP_OWNED")
                .unwrap_or(false);
        if is_owned_key {
            if enabled && !replaced {
                out_lines.push(target_line.clone());
                replaced = true;
            }
        } else {
            out_lines.push(line);
        }
    }

    if enabled && !replaced {
        out_lines.push(target_line);
    }

    let mut final_text = out_lines.join(eol);
    if !final_text.is_empty() {
        final_text.push_str(eol);
    }
    fs::write(extra_env_path, final_text).map_err(|e| {
        AppError::from_io(e, "salvar bin\\extra-env.txt do launcher", Some(&extra_env_path.to_string_lossy()))
    })
}

#[derive(Default)]
struct PlaytimeTracker {
    pending_profile_id: Option<String>,
    pending_armed_at: Option<Instant>,
    tracking_profile_id: Option<String>,
    session_started_at: Option<Instant>,
    last_flushed_at: Option<Instant>,
    session_counted: bool,
}

pub struct SaveSwitcher {
    pub store: AppStore,
    pub logger: Logger,
    op_lock: Mutex<()>,
    playtime_tracker: Mutex<PlaytimeTracker>,
    /// pids de jogo já olhados, e quando foi a última olhada.
    recipe_watch: Mutex<(Option<Instant>, std::collections::HashSet<u32>)>,
    cloud_gate: crate::cloud::UploadGate,
    cloud_was_running: std::sync::atomic::AtomicBool,
    cloud_exit_pending: Mutex<Option<Instant>>,
}

impl SaveSwitcher {
    pub fn new(custom_data_dir: Option<PathBuf>) -> Result<Self, AppError> {
        let store = AppStore::new(custom_data_dir)?;
        let logger = Logger::new(store.logs_dir.clone());
        Ok(Self {
            store,
            logger,
            op_lock: Mutex::new(()),
            playtime_tracker: Mutex::new(PlaytimeTracker::default()),
            recipe_watch: Mutex::new((None, Default::default())),
            cloud_gate: crate::cloud::UploadGate::default(),
            cloud_was_running: std::sync::atomic::AtomicBool::new(false),
            cloud_exit_pending: Mutex::new(None),
        })
    }

    fn ludusavi_exe(&self, cfg: &AppConfig) -> Option<PathBuf> {
        crate::cloud::locate_ludusavi(&cfg.ludusavi_path, &crate::cloud::default_candidates())
    }

    pub fn cloud_status(&self) -> Value {
        let cfg = self.store.get_config();
        let exe = self.ludusavi_exe(&cfg);
        let remote = crate::cloud::ludusavi_config_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|t| crate::cloud::remote_configured(&t))
            .unwrap_or(false);
        json!({
            "enabled": cfg.cloud_sync_enabled,
            "ludusaviFound": exe.is_some(),
            "ludusaviPath": exe.map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
            "remoteConfigured": remote,
            "running": self.cloud_gate.is_busy(),
            "last": cfg.last_cloud_sync,
        })
    }

    /// Dispara backup + upload numa thread e volta na hora. O progresso aparece em `cloud_status`.
    pub fn start_cloud_upload(self: &std::sync::Arc<Self>, reason: &str) -> Result<Value, AppError> {
        let cfg = self.store.get_config();
        let Some(exe) = self.ludusavi_exe(&cfg) else {
            return Err(AppError::new(
                "ERR_LUDUSAVI_NOT_FOUND",
                "Ludusavi não encontrado",
                "O YAGL não achou o ludusavi.exe.",
            )
            .with_suggestion("Instale com: winget install mtkennerly.ludusavi"));
        };
        if !self.cloud_gate.try_begin() {
            return Ok(json!({ "ok": true, "busy": true, "started": false }));
        }
        let sw = std::sync::Arc::clone(self);
        let reason = reason.to_string();
        std::thread::spawn(move || {
            let _gate = sw.cloud_gate.guard();
            sw.run_cloud_upload(&exe, &reason);
        });
        Ok(json!({ "ok": true, "busy": false, "started": true }))
    }

    /// Corpo do envio (bloqueante). Só chamar com o gate tomado.
    fn run_cloud_upload(&self, exe: &Path, reason: &str) {
        let remote = crate::cloud::ludusavi_config_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .map(|t| crate::cloud::remote_configured(&t))
            .unwrap_or(false);
        let outcome = if remote {
            crate::cloud::run_backup(exe, std::time::Duration::from_secs(300))
        } else {
            crate::cloud::CloudOutcome::NoRemote
        };

        let last = LastCloudSync { at: Utc::now().to_rfc3339(), outcome: outcome.clone() };
        {
            let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
            let mut next = self.store.get_config();
            next.last_cloud_sync = Some(last);
            if let Err(e) = self.store.save_config(&next) {
                self.logger.warn("CLOUD_SYNC_FAILED", &e.payload.message, None);
            }
        }
        let meta = Some(json!({ "reason": reason, "outcome": outcome }));
        match outcome {
            crate::cloud::CloudOutcome::Uploaded | crate::cloud::CloudOutcome::NoChanges => {
                self.logger.info("CLOUD_SYNC", "Perfis enviados pra nuvem (Ludusavi).", meta)
            }
            _ => self.logger.warn("CLOUD_SYNC_FAILED", "Envio pra nuvem não concluído.", meta),
        }
    }

    /// Chamado pelo monitor de jogo (não bloqueia): só anota quando o jogo fechou.
    fn cloud_tick(&self, is_running: bool, cfg: &AppConfig) {
        use std::sync::atomic::Ordering;
        let was = self.cloud_was_running.swap(is_running, Ordering::AcqRel);
        let mut pending = self.cloud_exit_pending.lock().unwrap_or_else(|e| e.into_inner());
        if is_running {
            *pending = None;
        } else if cfg.cloud_sync_enabled && crate::cloud::game_exit_edge(was, is_running) {
            *pending = Some(Instant::now());
        }
    }

    /// Depois do tick: se o jogo está fechado há 10 s+ e segue fechado, envia.
    pub fn cloud_poll(self: &std::sync::Arc<Self>) {
        use std::sync::atomic::Ordering;
        let is_running = self.cloud_was_running.load(Ordering::Acquire);
        let due = {
            let mut pending = self.cloud_exit_pending.lock().unwrap_or_else(|e| e.into_inner());
            let due = crate::cloud::exit_upload_due(pending.map(|t| t.elapsed()), is_running);
            if due {
                *pending = None;
            }
            due
        };
        if due {
            if let Err(e) = self.start_cloud_upload("game-exit") {
                self.logger.warn("CLOUD_SYNC_FAILED", &e.payload.message, None);
            }
        }
    }

    pub fn arm_playtime_tracker(&self, profile_id: &str) {
        let mut tracker = self.playtime_tracker.lock().unwrap_or_else(|e| e.into_inner());
        tracker.pending_profile_id = Some(profile_id.to_string());
        tracker.pending_armed_at = Some(Instant::now());
    }

    fn persist_playtime_delta(&self, profile_id: &str, delta_secs: u64, session_secs: u64, count_session: bool) {
        if delta_secs == 0 && !count_session {
            return;
        }
        if let Some(mut profile) = self.store.get_profile_raw(profile_id) {
            profile.playtime_seconds = profile.playtime_seconds.saturating_add(delta_secs);
            if count_session {
                profile.playtime_sessions = profile.playtime_sessions.saturating_add(1);
            }
            if session_secs > 0 {
                profile.last_session_seconds = session_secs;
            }
            let _ = self.store.save_profile_meta(&profile);
        }
    }

    pub fn tick_playtime_tracker(&self) {
        let mut cfg = self.store.get_config();
        if !cfg.launchers.is_empty() {
            Self::sync_selected_launcher_to_top_level(&mut cfg);
        }
        let launcher_exe = self.resolve_launcher_exe(&cfg);
        let running = detect_running_game_processes(&launcher_exe);
        let is_running = !running.is_empty();
        let now = Instant::now();

        let mut flush_action: Option<(String, u64, u64, bool, bool)> = None;
        {
            let mut tracker = self.playtime_tracker.lock().unwrap_or_else(|e| e.into_inner());
            if is_running {
                if tracker.tracking_profile_id.is_none() {
                    let pending = tracker
                        .pending_profile_id
                        .as_ref()
                        .filter(|_| {
                            tracker
                                .pending_armed_at
                                .map(|t| now.duration_since(t).as_secs() <= 180)
                                .unwrap_or(false)
                        })
                        .cloned();

                    let resolved_id = pending.or_else(|| {
                        let raw_profiles = self.store.list_profiles_raw().ok()?;
                        if let Ok(gs) = self.inspect_game_save_status(&cfg, &raw_profiles) {
                            if let Some(lid) = gs.get("linkedProfileId").and_then(|v| v.as_str()) {
                                return Some(lid.to_string());
                            }
                        }
                        cfg.active_profile_id.clone()
                    });

                    if let Some(pid) = resolved_id {
                        tracker.tracking_profile_id = Some(pid);
                        tracker.session_started_at = Some(now);
                        tracker.last_flushed_at = Some(now);
                        tracker.session_counted = false;
                        tracker.pending_profile_id = None;
                        tracker.pending_armed_at = None;
                    }
                } else if let (Some(pid), Some(started), Some(last_flush)) = (
                    tracker.tracking_profile_id.clone(),
                    tracker.session_started_at,
                    tracker.last_flushed_at,
                ) {
                    let delta = now.duration_since(last_flush).as_secs();
                    let total_session = now.duration_since(started).as_secs();
                    if delta >= 30 {
                        let should_count = !tracker.session_counted && total_session >= 15;
                        if should_count {
                            tracker.session_counted = true;
                        }
                        tracker.last_flushed_at = Some(now);
                        flush_action = Some((pid, delta, total_session, should_count, false));
                    }
                }
            } else if let (Some(pid), Some(started), Some(last_flush)) = (
                tracker.tracking_profile_id.take(),
                tracker.session_started_at.take(),
                tracker.last_flushed_at.take(),
            ) {
                let delta = now.duration_since(last_flush).as_secs();
                let total_session = now.duration_since(started).as_secs();
                let should_count = !tracker.session_counted && total_session >= 15;
                tracker.session_counted = false;
                flush_action = Some((pid, delta, total_session, should_count, true));
            }
        }

        if let Some((pid, delta, total_session, should_count, ended)) = flush_action {
            self.persist_playtime_delta(&pid, delta, total_session, should_count);
            if ended && total_session >= 15 {
                let pname = self
                    .store
                    .get_profile_raw(&pid)
                    .map(|p| p.name)
                    .unwrap_or_else(|| pid.clone());
                self.logger.info(
                    "PLAYTIME_SESSION_ENDED",
                    &format!("Sessão de jogo encerrada em \"{}\" (+{}s).", pname, total_session),
                    Some(json!({ "profileId": pid, "sessionSeconds": total_session })),
                );
            }
        }

        // depois do playtime, pra o meta.json já ir atualizado
        self.cloud_tick(is_running, &cfg);
    }

    pub fn flush_playtime_on_exit(&self) {
        let now = Instant::now();
        let flush_action = {
            let mut tracker = self.playtime_tracker.lock().unwrap_or_else(|e| e.into_inner());
            if let (Some(pid), Some(started), Some(last_flush)) = (
                tracker.tracking_profile_id.take(),
                tracker.session_started_at.take(),
                tracker.last_flushed_at.take(),
            ) {
                let delta = now.duration_since(last_flush).as_secs();
                let total_session = now.duration_since(started).as_secs();
                let should_count = !tracker.session_counted && total_session >= 15;
                tracker.session_counted = false;
                Some((pid, delta, total_session, should_count))
            } else {
                None
            }
        };
        if let Some((pid, delta, total_session, should_count)) = flush_action {
            self.persist_playtime_delta(&pid, delta, total_session, should_count);
        }
    }

    fn live_playtime_snapshot(&self) -> (Option<String>, u64, u64) {
        let tracker = self.playtime_tracker.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        match (
            tracker.tracking_profile_id.as_ref(),
            tracker.session_started_at,
            tracker.last_flushed_at,
        ) {
            (Some(pid), Some(started), Some(last_flush)) => (
                Some(pid.clone()),
                now.duration_since(last_flush).as_secs(),
                now.duration_since(started).as_secs(),
            ),
            _ => (None, 0, 0),
        }
    }

    fn resolve_launcher_exe_from_parts(launcher_dir: &str, launcher_exe: &str) -> String {
        if !launcher_exe.trim().is_empty() {
            let p = Path::new(launcher_exe);
            if p.is_absolute() {
                return launcher_exe.to_string();
            }
            if !launcher_dir.trim().is_empty() {
                return Path::new(launcher_dir)
                    .join(launcher_exe)
                    .to_string_lossy()
                    .to_string();
            }
        }
        if !launcher_dir.trim().is_empty() && Path::new(launcher_dir).exists() {
            let found = find_executables_in_dir(launcher_dir);
            if found.len() == 1 {
                return found[0].full_path.clone();
            }
        }
        String::new()
    }

    pub fn resolve_launcher_exe(&self, cfg: &AppConfig) -> String {
        Self::resolve_launcher_exe_from_parts(&cfg.launcher_dir, &cfg.launcher_exe)
    }

    fn sync_selected_launcher_to_top_level(cfg: &mut AppConfig) {
        if cfg.launchers.is_empty() {
            cfg.selected_launcher_id = None;
            return;
        }
        let idx = cfg
            .selected_launcher_id
            .as_deref()
            .and_then(|id| cfg.launchers.iter().position(|l| l.id == id))
            .unwrap_or(0);
        let selected = cfg.launchers[idx].clone();
        cfg.selected_launcher_id = Some(selected.id.clone());
        cfg.game_save_dir = selected.game_save_dir;
        cfg.launcher_dir = selected.launcher_dir;
        cfg.launcher_exe = selected.launcher_exe;
        cfg.launcher_args = selected.launcher_args;
        cfg.disable_true_keys = selected.disable_true_keys;
        cfg.disable_achievements = selected.disable_achievements;
        cfg.active_profile_id = selected.active_profile_id;
        cfg.active_session = selected.active_session;
    }

    fn sync_top_level_session_to_launchers(cfg: &mut AppConfig) {
        if cfg.launchers.is_empty() {
            return;
        }
        let norm_game_dir = normalize_win_path(&cfg.game_save_dir);
        let selected_id = cfg.selected_launcher_id.clone();
        for l in &mut cfg.launchers {
            let is_sel = selected_id.as_deref() == Some(l.id.as_str());
            let same_dir = !norm_game_dir.is_empty() && normalize_win_path(&l.game_save_dir) == norm_game_dir;
            if is_sel || same_dir {
                l.active_profile_id = cfg.active_profile_id.clone();
                l.active_session = cfg.active_session.clone();
            }
        }
    }

    fn validate_launcher_paths(
        &self,
        launcher_dir_raw: &str,
        launcher_exe_raw: &str,
        game_save_dir_raw: &str,
        auto_detect_exe: bool,
    ) -> Result<(String, String, String), AppError> {
        let mut norm_save_dir = String::new();
        if !game_save_dir_raw.trim().is_empty() {
            norm_save_dir = assert_safe_game_save_path(game_save_dir_raw, &self.store.data_dir)?;
        }

        let mut norm_launcher_dir = String::new();
        if !launcher_dir_raw.trim().is_empty() {
            let resolved = resolve_path(launcher_dir_raw);
            if !resolved.is_dir() {
                return Err(AppError::new(
                    "ERR_INVALID_LAUNCHER_DIR",
                    "Pasta do Launcher inválida",
                    format!(
                        "A pasta \"{}\" não existe ou não é um diretório válido.",
                        resolved.to_string_lossy()
                    ),
                )
                .with_suggestion(
                    "Use o botão \"Procurar Pasta\" para escolher a pasta onde o launcher está instalado.",
                ));
            }
            norm_launcher_dir = resolved.to_string_lossy().to_string();
        }

        let mut norm_launcher_exe = String::new();
        let exe_trimmed = launcher_exe_raw.trim();
        if !exe_trimmed.is_empty() {
            let full = if Path::new(exe_trimmed).is_absolute() {
                PathBuf::from(exe_trimmed)
            } else if !norm_launcher_dir.is_empty() {
                Path::new(&norm_launcher_dir).join(exe_trimmed)
            } else {
                PathBuf::from(exe_trimmed)
            };
            if !full.is_file() {
                return Err(AppError::new(
                    "ERR_LAUNCHER_NOT_FOUND",
                    "Executável do Launcher não encontrado",
                    format!("O arquivo \"{}\" não foi encontrado.", full.to_string_lossy()),
                )
                .with_suggestion(
                    "Selecione um arquivo .cmd, .bat, .exe ou .lnk válido dentro da pasta do launcher.",
                ));
            }
            if Path::new(exe_trimmed).is_absolute()
                && !norm_launcher_dir.is_empty()
                && is_same_or_subpath(&full.to_string_lossy(), &norm_launcher_dir)
            {
                norm_launcher_exe = full
                    .strip_prefix(&norm_launcher_dir)
                    .unwrap_or(&full)
                    .to_string_lossy()
                    .to_string();
            } else {
                norm_launcher_exe = exe_trimmed.to_string();
            }
            if norm_launcher_dir.is_empty() {
                if let Some(parent) = full.parent() {
                    norm_launcher_dir = parent.to_string_lossy().to_string();
                }
            }
        } else if auto_detect_exe && !norm_launcher_dir.is_empty() {
            let found = find_executables_in_dir(&norm_launcher_dir);
            if let Some(first) = found.first() {
                norm_launcher_exe = first.rel_path.clone();
            }
        }

        Ok((norm_launcher_dir, norm_launcher_exe, norm_save_dir))
    }

    pub fn create_launcher(&self, input: &Value) -> Result<LauncherProfile, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut cfg = self.store.get_config();

        let name = input
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if name.is_empty() || name.len() > 60 {
            return Err(AppError::new(
                "ERR_INVALID_LAUNCHER_NAME",
                "Nome do Launcher inválido",
                "Informe um nome entre 1 e 60 caracteres para identificar esta build/launcher.",
            ));
        }

        if let Some(dup) = cfg
            .launchers
            .iter()
            .find(|l| l.name.to_lowercase() == name.to_lowercase())
        {
            return Err(AppError::new(
                "ERR_DUPLICATE_LAUNCHER",
                "Já existe um launcher com este nome",
                format!("Já existe um launcher chamado \"{}\".", dup.name),
            )
            .with_suggestion("Escolha outro nome para diferenciar suas builds."));
        }

        let description = input
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let color = input
            .get("color")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(PROFILE_COLORS[cfg.launchers.len() % PROFILE_COLORS.len()])
            .to_string();
        let launcher_dir_raw = input
            .get("launcherDir")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let launcher_exe_raw = input
            .get("launcherExe")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let launcher_args = input
            .get("launcherArgs")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let disable_true_keys = input
            .get("disableTrueKeys")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let disable_achievements = input
            .get("disableAchievements")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let game_save_dir_raw = match input.get("gameSaveDir").and_then(|v| v.as_str()) {
            Some(s) => s.to_string(),
            None => cfg.game_save_dir.clone(),
        };

        if launcher_dir_raw.trim().is_empty() && launcher_exe_raw.trim().is_empty() {
            return Err(AppError::new(
                "ERR_INVALID_LAUNCHER_DIR",
                "Pasta ou executável do Launcher obrigatório",
                "Informe a pasta do launcher ou escolha diretamente o arquivo .cmd / .exe.",
            )
            .with_suggestion("Clique em \"Procurar Pasta\" ou \"Escolher arquivo\" para apontar o launcher."));
        }

        let (norm_dir, norm_exe, norm_save_dir) = self.validate_launcher_paths(
            launcher_dir_raw,
            launcher_exe_raw,
            &game_save_dir_raw,
            true,
        )?;

        let norm_new_save = normalize_win_path(&norm_save_dir);
        let mut inherited_active_profile = None;
        let mut inherited_session = None;
        if !norm_new_save.is_empty() {
            if let Some(same) = cfg
                .launchers
                .iter()
                .find(|l| normalize_win_path(&l.game_save_dir) == norm_new_save)
            {
                inherited_active_profile = same.active_profile_id.clone();
                inherited_session = same.active_session.clone();
            } else if normalize_win_path(&cfg.game_save_dir) == norm_new_save {
                inherited_active_profile = cfg.active_profile_id.clone();
                inherited_session = cfg.active_session.clone();
            }
        }

        let now = Utc::now().to_rfc3339();
        let id = format!("{}-{}", slugify(name), random_hex(6));
        let launcher = LauncherProfile {
            id: id.clone(),
            name: name.to_string(),
            description,
            color,
            game_save_dir: norm_save_dir,
            launcher_dir: norm_dir,
            launcher_exe: norm_exe,
            launcher_args,
            disable_true_keys,
            disable_achievements,
            active_profile_id: inherited_active_profile,
            active_session: inherited_session,
            created_at: now.clone(),
            updated_at: now,
            last_used_at: None,
            direct_launch: None,
            launch_mode: String::new(),
            repo: None,
        };
        let launcher = Self::with_build_repo(launcher, Self::repo_input(input)?);

        let select_after = input
            .get("selectAfterCreate")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let should_select = select_after || cfg.launchers.is_empty();
        cfg.launchers.push(launcher.clone());
        if should_select {
            cfg.selected_launcher_id = Some(id.clone());
            Self::sync_selected_launcher_to_top_level(&mut cfg);
        }
        self.store.save_config(&cfg)?;

        self.logger.info(
            "LAUNCHER_CREATED",
            &format!("Launcher \"{}\" criado.", launcher.name),
            Some(json!({
                "launcherId": launcher.id,
                "launcherDir": launcher.launcher_dir,
                "launcherExe": launcher.launcher_exe,
                "gameSaveDir": launcher.game_save_dir
            })),
        );
        Ok(launcher)
    }

    pub fn update_launcher(&self, launcher_id: &str, input: &Value) -> Result<LauncherProfile, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut cfg = self.store.get_config();
        let idx = cfg
            .launchers
            .iter()
            .position(|l| l.id == launcher_id)
            .ok_or_else(|| {
                AppError::new(
                    "ERR_LAUNCHER_PROFILE_NOT_FOUND",
                    "Launcher não encontrado",
                    format!("O perfil de launcher \"{}\" não foi encontrado.", launcher_id),
                )
                .with_status(404)
            })?;

        let mut next = cfg.launchers[idx].clone();
        if let Some(name) = input.get("name").and_then(|v| v.as_str()) {
            let clean = name.trim();
            if clean.is_empty() || clean.len() > 60 {
                return Err(AppError::new(
                    "ERR_INVALID_LAUNCHER_NAME",
                    "Nome do Launcher inválido",
                    "O nome deve ter entre 1 e 60 caracteres.",
                ));
            }
            if let Some(dup) = cfg
                .launchers
                .iter()
                .find(|l| l.id != launcher_id && l.name.to_lowercase() == clean.to_lowercase())
            {
                return Err(AppError::new(
                    "ERR_DUPLICATE_LAUNCHER",
                    "Nome já utilizado",
                    format!("Outro launcher já se chama \"{}\".", dup.name),
                ));
            }
            next.name = clean.to_string();
        }
        if let Some(desc) = input.get("description").and_then(|v| v.as_str()) {
            next.description = desc.trim().to_string();
        }
        if let Some(col) = input.get("color").and_then(|v| v.as_str()) {
            if !col.trim().is_empty() {
                next.color = col.trim().to_string();
            }
        }
        if let Some(args) = input.get("launcherArgs").and_then(|v| v.as_str()) {
            next.launcher_args = args.trim().to_string();
        }
        if let Some(mode) = input.get("launchMode").and_then(|v| v.as_str()) {
            next.launch_mode = if mode == "direct" { "direct".into() } else { String::new() };
        }
        if let Some(dtk) = input.get("disableTrueKeys").and_then(|v| v.as_bool()) {
            next.disable_true_keys = dtk;
        }
        if let Some(dach) = input.get("disableAchievements").and_then(|v| v.as_bool()) {
            next.disable_achievements = dach;
        }

        let new_dir_raw = input
            .get("launcherDir")
            .and_then(|v| v.as_str())
            .unwrap_or(&next.launcher_dir);
        let exe_sent = input.get("launcherExe").and_then(|v| v.as_str());
        let new_exe_raw = match exe_sent {
            Some(s) => s,
            None => {
                if input.get("launcherDir").is_some()
                    && normalize_win_path(new_dir_raw) != normalize_win_path(&next.launcher_dir)
                {
                    ""
                } else {
                    &next.launcher_exe
                }
            }
        };
        let new_save_raw = input
            .get("gameSaveDir")
            .and_then(|v| v.as_str())
            .unwrap_or(&next.game_save_dir);

        let old_save_norm = normalize_win_path(&next.game_save_dir);
        let (norm_dir, norm_exe, norm_save) = self.validate_launcher_paths(
            new_dir_raw,
            new_exe_raw,
            new_save_raw,
            exe_sent.is_none(),
        )?;
        next.launcher_dir = norm_dir;
        next.launcher_exe = norm_exe;
        next.game_save_dir = norm_save;
        next = Self::with_build_repo(next, Self::repo_input(input)?);

        let new_save_norm = normalize_win_path(&next.game_save_dir);
        if old_save_norm != new_save_norm {
            if let Some(same) = cfg
                .launchers
                .iter()
                .find(|l| l.id != launcher_id && !new_save_norm.is_empty() && normalize_win_path(&l.game_save_dir) == new_save_norm)
            {
                next.active_profile_id = same.active_profile_id.clone();
                next.active_session = same.active_session.clone();
            } else {
                next.active_profile_id = None;
                next.active_session = None;
            }
        }

        next.updated_at = Utc::now().to_rfc3339();
        cfg.launchers[idx] = next.clone();
        if cfg.selected_launcher_id.as_deref() == Some(launcher_id) {
            Self::sync_selected_launcher_to_top_level(&mut cfg);
        }
        let saved = self.store.save_config(&cfg)?;
        if cfg.selected_launcher_id.as_deref() == Some(launcher_id) && input.get("disableTrueKeys").is_some() {
            let _ = self.apply_truekeys_preference(&saved, saved.disable_true_keys, false, false);
        }
        if cfg.selected_launcher_id.as_deref() == Some(launcher_id) && input.get("disableAchievements").is_some() {
            let _ = self.apply_achievements_preference(&saved, saved.disable_achievements, false, false);
        }
        self.logger.info(
            "LAUNCHER_UPDATED",
            &format!("Launcher \"{}\" atualizado.", next.name),
            None,
        );
        Ok(next)
    }

    fn detect_any_running_game(&self, cfg: &AppConfig) -> Vec<String> {
        let mut seen = std::collections::BTreeSet::new();
        let top_exe = self.resolve_launcher_exe(cfg);
        for p in detect_running_game_processes(&top_exe) {
            seen.insert(p);
        }
        for l in &cfg.launchers {
            let exe = Self::resolve_launcher_exe_from_parts(&l.launcher_dir, &l.launcher_exe);
            for p in detect_running_game_processes(&exe) {
                seen.insert(p);
            }
        }
        seen.into_iter().collect()
    }

    fn suggest_unique_launcher_name(cfg: &AppConfig, base_name: &str, custom: Option<&str>) -> String {
        let mut candidate = custom
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("{} (Cópia)", base_name));
        let mut suffix = 2usize;
        while cfg
            .launchers
            .iter()
            .any(|l| l.name.to_lowercase() == candidate.to_lowercase())
        {
            candidate = format!("{} (Cópia {})", base_name, suffix);
            suffix += 1;
        }
        candidate
    }

    fn suggest_unique_sibling_folder(src_dir: &Path) -> String {
        let base = src_dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "build".into());
        let Some(parent) = src_dir.parent() else {
            return format!("{}-copia", base);
        };
        let first = format!("{}-copia", base);
        if !parent.join(&first).exists() {
            return first;
        }
        for i in 2..=99 {
            let cand = format!("{}-copia-{}", base, i);
            if !parent.join(&cand).exists() {
                return cand;
            }
        }
        format!("{}-{}", base, random_hex(4))
    }

    fn parse_build_clone_options(input: &Value) -> BuildCloneOptions {
        BuildCloneOptions {
            include_mods: input.get("includeMods").and_then(|v| v.as_bool()).unwrap_or(true),
            include_data: input.get("includeData").and_then(|v| v.as_bool()).unwrap_or(true),
            include_logs: input.get("includeLogs").and_then(|v| v.as_bool()).unwrap_or(false),
        }
    }

    fn collect_profile_junctions(&self, cfg: &AppConfig, profile_id: &str) -> Vec<(PathBuf, PathBuf)> {
        let old_root = self.store.get_profile_root(profile_id);
        let norm_old_root = normalize_win_path(&old_root.to_string_lossy());
        let old_prefix = format!("{}\\", norm_old_root);

        let mut candidates: Vec<PathBuf> = Vec::new();
        let mut push_unique = |p: PathBuf| {
            let norm = normalize_win_path(&p.to_string_lossy());
            if !norm.is_empty()
                && !candidates
                    .iter()
                    .any(|c| normalize_win_path(&c.to_string_lossy()) == norm)
            {
                candidates.push(p);
            }
        };

        let mut inspect_launcher_dirs = |launcher_dir: &str, game_save_dir: &str| {
            if !game_save_dir.trim().is_empty() {
                push_unique(PathBuf::from(game_save_dir.trim()));
            }
            if let Some(ach) = resolve_game_achievements_dir(game_save_dir) {
                push_unique(ach);
            }
            if let Some(mdir) = resolve_achievements_mods_dir(launcher_dir) {
                push_unique(mdir.join(local_achievements::HOME));
            }
        };

        inspect_launcher_dirs(&cfg.launcher_dir, &cfg.game_save_dir);
        for l in &cfg.launchers {
            inspect_launcher_dirs(&l.launcher_dir, &l.game_save_dir);
        }
        if let Some(merit) = resolve_meritline_achievements_dir() {
            push_unique(merit);
        }

        let mut out = Vec::new();
        for cand in candidates {
            let Ok(info) = inspect_path(&cand) else {
                continue;
            };
            if info.kind != "junction" {
                continue;
            }
            let Some(target) = info.target else {
                continue;
            };
            let norm_t = normalize_win_path(&target);
            if norm_t == norm_old_root {
                out.push((cand, PathBuf::new()));
            } else if norm_t.starts_with(&old_prefix) {
                let abs_t = resolve_path(&target);
                let old_comps = resolve_path(&old_root.to_string_lossy()).components().count();
                let mut rel = PathBuf::new();
                for c in abs_t.components().skip(old_comps) {
                    rel.push(c.as_os_str());
                }
                out.push((cand, rel));
            }
        }
        out
    }

    pub fn check_duplicate_launcher(
        &self,
        launcher_id: &str,
        input: &Value,
    ) -> Result<Value, AppError> {
        let cfg = self.store.get_config();
        let src = cfg
            .launchers
            .iter()
            .find(|l| l.id == launcher_id)
            .cloned()
            .ok_or_else(|| {
                AppError::new(
                    "ERR_LAUNCHER_PROFILE_NOT_FOUND",
                    "Launcher não encontrado",
                    format!("O perfil de launcher \"{}\" não foi encontrado.", launcher_id),
                )
                .with_status(404)
            })?;

        let requested_name = input
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("");
        let suggested_name = Self::suggest_unique_launcher_name(&cfg, &src.name, None);
        let final_name = if requested_name.is_empty() {
            suggested_name.clone()
        } else {
            requested_name.to_string()
        };

        let duplicate_folder = input
            .get("duplicateFolder")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let opts = Self::parse_build_clone_options(input);

        let src_dir = resolve_path(&src.launcher_dir);
        let suggested_folder_name = Self::suggest_unique_sibling_folder(&src_dir);
        let folder_name_input = input
            .get("folderName")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| suggested_folder_name.clone());

        let mut blockers: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut changes: Vec<String> = Vec::new();

        if final_name.len() > 60 {
            blockers.push("O nome da nova build pode ter no máximo 60 caracteres.".into());
        } else if cfg
            .launchers
            .iter()
            .any(|l| l.name.to_lowercase() == final_name.to_lowercase())
        {
            blockers.push(format!("Já existe uma build chamada \"{}\".", final_name));
        }

        let mut dest_dir_str = src.launcher_dir.clone();
        let mut new_save_dir = src.game_save_dir.clone();
        let save_inside_build = !src.game_save_dir.trim().is_empty()
            && !src.launcher_dir.trim().is_empty()
            && is_same_or_subpath(&src.game_save_dir, &src.launcher_dir);

        let mut file_count = 0usize;
        let mut total_bytes = 0u64;
        let mut available_bytes: Option<u64> = None;
        let mut skipped_junctions: Vec<String> = Vec::new();

        if !duplicate_folder {
            changes.push(format!(
                "Criar nova entrada \"{}\" apontando para a mesma pasta atual.",
                final_name
            ));
            warnings.push(
                "Como as duas entradas apontam para a mesma pasta, se o launcher tiver auto-updater (ex.: LMB) ele atualizará ambas."
                    .into(),
            );
        } else {
            let running = self.detect_any_running_game(&cfg);
            if !running.is_empty() {
                blockers.push(format!(
                    "Feche o jogo/launcher antes de duplicar a pasta (em execução: {}).",
                    running.join(", ")
                ));
            }
            let src_info = inspect_path(&src_dir)?;
            if !src_info.exists || src_info.kind != "directory" {
                blockers.push(format!(
                    "A pasta original \"{}\" não existe ou não é uma pasta real.",
                    src_dir.to_string_lossy()
                ));
            }
            let parent = src_dir.parent();
            if parent.is_none() {
                blockers.push("A pasta da build está na raiz do disco e não pode ser duplicada ao lado.".into());
            }

            let validated_folder = match validate_folder_name(&folder_name_input, false) {
                Ok(v) => Some(v),
                Err(e) => {
                    blockers.push(e.payload.message);
                    None
                }
            };

            if let (Some(p), Some(fname)) = (parent, validated_folder) {
                let dest_dir = p.join(&fname);
                dest_dir_str = dest_dir.to_string_lossy().to_string();
                if dest_dir.exists() {
                    blockers.push(format!(
                        "Já existe uma pasta ou arquivo chamado \"{}\" em \"{}\".",
                        fname,
                        p.to_string_lossy()
                    ));
                }
                if save_inside_build {
                    if let Some(updated) =
                        replace_path_prefix(&src.game_save_dir, &src.launcher_dir, &dest_dir_str)
                    {
                        new_save_dir = updated;
                    }
                }
                if src_info.exists && src_info.kind == "directory" {
                    match estimate_build_clone(&src_dir, p, opts) {
                        Ok(est) => {
                            file_count = est.file_count;
                            total_bytes = est.total_bytes;
                            available_bytes = est.available_bytes;
                            skipped_junctions = est.skipped_junctions;
                            if !est.enough_space {
                                blockers.push(format!(
                                    "Espaço insuficiente no disco (precisa de ~{}, disponível {}).",
                                    format_bytes(est.total_bytes),
                                    format_bytes(est.available_bytes.unwrap_or(0))
                                ));
                            }
                        }
                        Err(e) => blockers.push(e.payload.message),
                    }
                }
            }

            changes.push(format!(
                "Duplicar a pasta para \"{}\" ({} arquivo(s), {}).",
                dest_dir_str,
                file_count,
                format_bytes(total_bytes)
            ));
            changes.push(format!(
                "Criar build \"{}\" já apontando para a nova pasta.",
                final_name
            ));
            if save_inside_build {
                changes.push(format!("Ajustar a pasta de saves para \"{}\".", new_save_dir));
            } else if !src.game_save_dir.trim().is_empty() {
                warnings.push(format!(
                    "A pasta de saves fica fora da build (\"{}\") e continuará a mesma.",
                    src.game_save_dir
                ));
            }
            if !skipped_junctions.is_empty() {
                changes.push(format!(
                    "Pular {} link(s) Junction (ex.: {}) — o YAGL vincula novamente ao jogar.",
                    skipped_junctions.len(),
                    skipped_junctions.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
                ));
            }
        }

        Ok(json!({
            "ok": true,
            "canProceed": blockers.is_empty(),
            "blockers": blockers,
            "warnings": warnings,
            "changes": changes,
            "suggestedName": suggested_name,
            "suggestedFolderName": suggested_folder_name,
            "srcDir": src.launcher_dir,
            "destDir": dest_dir_str,
            "newGameSaveDir": new_save_dir,
            "saveInsideBuild": save_inside_build,
            "fileCount": file_count,
            "totalBytes": total_bytes,
            "formattedSize": format_bytes(total_bytes),
            "availableBytes": available_bytes,
            "formattedAvailable": available_bytes.map(format_bytes),
            "skippedJunctions": skipped_junctions
        }))
    }

    pub fn duplicate_launcher_with_options(
        &self,
        launcher_id: &str,
        input: &Value,
    ) -> Result<Value, AppError> {
        let duplicate_folder = input
            .get("duplicateFolder")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let select_after = input
            .get("selectAfterCreate")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        if !duplicate_folder {
            let cfg = self.store.get_config();
            let src = cfg
                .launchers
                .iter()
                .find(|l| l.id == launcher_id)
                .cloned()
                .ok_or_else(|| {
                    AppError::new(
                        "ERR_LAUNCHER_PROFILE_NOT_FOUND",
                        "Launcher não encontrado",
                        format!("O perfil de launcher \"{}\" não foi encontrado.", launcher_id),
                    )
                    .with_status(404)
                })?;
            let candidate = Self::suggest_unique_launcher_name(
                &cfg,
                &src.name,
                input.get("name").and_then(|v| v.as_str()),
            );
            let created = self.create_launcher(&json!({
                "name": candidate,
                "description": src.description,
                "gameSaveDir": src.game_save_dir,
                "launcherDir": src.launcher_dir,
                "launcherExe": src.launcher_exe,
                "launcherArgs": src.launcher_args,
                "repo": src.repo,
                "disableTrueKeys": src.disable_true_keys,
                "disableAchievements": src.disable_achievements,
                "selectAfterCreate": select_after
            }))?;
            return Ok(json!({
                "launcher": created,
                "duplicatedFolder": false,
                "copiedFiles": 0,
                "formattedSize": "0 B",
                "skippedJunctions": []
            }));
        }

        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut cfg = self.store.get_config();
        let src = cfg
            .launchers
            .iter()
            .find(|l| l.id == launcher_id)
            .cloned()
            .ok_or_else(|| {
                AppError::new(
                    "ERR_LAUNCHER_PROFILE_NOT_FOUND",
                    "Launcher não encontrado",
                    format!("O perfil de launcher \"{}\" não foi encontrado.", launcher_id),
                )
                .with_status(404)
            })?;

        let running = self.detect_any_running_game(&cfg);
        if !running.is_empty() {
            return Err(AppError::new(
                "ERR_GAME_RUNNING",
                "Feche o jogo antes de duplicar a pasta da build",
                format!("Processo(s) em execução: {}.", running.join(", ")),
            )
            .with_status(409)
            .with_suggestion("Feche o jogo e o launcher antes de clonar a pasta."));
        }

        let name = input
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| Self::suggest_unique_launcher_name(&cfg, &src.name, None));
        if name.len() > 60 {
            return Err(AppError::new(
                "ERR_INVALID_LAUNCHER_NAME",
                "Nome da build inválido",
                "Informe um nome com até 60 caracteres.",
            ));
        }
        if cfg
            .launchers
            .iter()
            .any(|l| l.name.to_lowercase() == name.to_lowercase())
        {
            return Err(AppError::new(
                "ERR_DUPLICATE_LAUNCHER",
                "Já existe uma build com este nome",
                format!("Já existe uma build chamada \"{}\".", name),
            ));
        }

        let src_dir = resolve_path(&src.launcher_dir);
        let src_info = inspect_path(&src_dir)?;
        if !src_info.exists || src_info.kind != "directory" {
            return Err(AppError::new(
                "ERR_INVALID_LAUNCHER_DIR",
                "Pasta original da build inválida",
                format!(
                    "A pasta \"{}\" não existe ou não é uma pasta real.",
                    src_dir.to_string_lossy()
                ),
            ));
        }
        let parent = src_dir.parent().ok_or_else(|| {
            AppError::new(
                "ERR_INVALID_LAUNCHER_DIR",
                "Pasta sem diretório pai",
                "Não é possível duplicar uma pasta na raiz do disco.",
            )
        })?;

        let raw_folder = input
            .get("folderName")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| Self::suggest_unique_sibling_folder(&src_dir));
        let folder_name = validate_folder_name(&raw_folder, false)?;
        let dest_dir = parent.join(&folder_name);
        if dest_dir.exists() {
            return Err(AppError::new(
                "ERR_FOLDER_EXISTS",
                "A pasta de destino já existe",
                format!("Já existe \"{}\". Escolha outro nome de pasta.", dest_dir.to_string_lossy()),
            )
            .with_status(409));
        }

        let opts = Self::parse_build_clone_options(input);
        let (copied_files, copied_bytes, skipped_junctions) =
            copy_build_directory(&src_dir, &dest_dir, opts)?;

        let dest_dir_str = dest_dir.to_string_lossy().to_string();
        let new_game_save_dir =
            replace_path_prefix(&src.game_save_dir, &src.launcher_dir, &dest_dir_str)
                .unwrap_or_else(|| src.game_save_dir.clone());
        let new_launcher_exe =
            replace_path_prefix(&src.launcher_exe, &src.launcher_dir, &dest_dir_str)
                .unwrap_or_else(|| src.launcher_exe.clone());

        let now = Utc::now().to_rfc3339();
        let id = format!("{}-{}", slugify(&name), random_hex(6));
        let color = PROFILE_COLORS[cfg.launchers.len() % PROFILE_COLORS.len()].to_string();
        let launcher = LauncherProfile {
            id: id.clone(),
            name,
            description: src.description.clone(),
            color,
            game_save_dir: new_game_save_dir,
            launcher_dir: dest_dir_str.clone(),
            launcher_exe: new_launcher_exe,
            launcher_args: src.launcher_args.clone(),
            disable_true_keys: src.disable_true_keys,
            disable_achievements: src.disable_achievements,
            active_profile_id: None,
            active_session: None,
            created_at: now.clone(),
            updated_at: now,
            last_used_at: None,
            direct_launch: None,
            launch_mode: src.launch_mode.clone(),
            repo: src.repo.clone(),
        };

        cfg.launchers.push(launcher.clone());
        if select_after {
            cfg.selected_launcher_id = Some(id.clone());
            Self::sync_selected_launcher_to_top_level(&mut cfg);
        }
        self.store.save_config(&cfg)?;

        self.logger.info(
            "LAUNCHER_DUPLICATED",
            &format!(
                "Build \"{}\" clonada com pasta duplicada em \"{}\" ({} arquivos, {}).",
                launcher.name,
                dest_dir_str,
                copied_files,
                format_bytes(copied_bytes)
            ),
            Some(json!({
                "sourceLauncherId": launcher_id,
                "newLauncherId": launcher.id,
                "destDir": dest_dir_str,
                "copiedFiles": copied_files,
                "copiedBytes": copied_bytes,
                "skippedJunctions": skipped_junctions
            })),
        );

        Ok(json!({
            "launcher": launcher,
            "duplicatedFolder": true,
            "destDir": dest_dir_str,
            "copiedFiles": copied_files,
            "totalBytes": copied_bytes,
            "formattedSize": format_bytes(copied_bytes),
            "skippedJunctions": skipped_junctions
        }))
    }

    #[allow(dead_code)]
    pub fn duplicate_launcher(
        &self,
        launcher_id: &str,
        new_name: Option<&str>,
    ) -> Result<LauncherProfile, AppError> {
        let mut payload = json!({ "duplicateFolder": false });
        if let Some(n) = new_name {
            payload["name"] = json!(n);
        }
        let res = self.duplicate_launcher_with_options(launcher_id, &payload)?;
        serde_json::from_value(res["launcher"].clone()).map_err(|e| {
            AppError::new("ERR_INTERNAL", "Erro interno ao clonar build", e.to_string())
        })
    }

    pub fn check_rename_launcher_folder(
        &self,
        launcher_id: &str,
        new_folder_name: &str,
    ) -> Result<Value, AppError> {
        let cfg = self.store.get_config();
        let target = cfg
            .launchers
            .iter()
            .find(|l| l.id == launcher_id)
            .cloned()
            .ok_or_else(|| {
                AppError::new(
                    "ERR_LAUNCHER_PROFILE_NOT_FOUND",
                    "Build não encontrada",
                    format!("A build \"{}\" não foi encontrada.", launcher_id),
                )
                .with_status(404)
            })?;

        let old_dir = resolve_path(&target.launcher_dir);
        let current_folder_name = old_dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let parent = old_dir.parent().map(Path::to_path_buf);

        let mut blockers: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut changes: Vec<String> = Vec::new();

        let running = self.detect_any_running_game(&cfg);
        if !running.is_empty() {
            blockers.push(format!(
                "Feche o jogo/launcher antes de renomear a pasta (em execução: {}).",
                running.join(", ")
            ));
        }

        let old_info = inspect_path(&old_dir)?;
        if target.launcher_dir.trim().is_empty() || !old_info.exists || old_info.kind != "directory" {
            blockers.push(format!(
                "A pasta \"{}\" não existe ou não é uma pasta real.",
                target.launcher_dir
            ));
        }
        if parent.is_none() || current_folder_name.is_empty() {
            blockers.push("Não é possível renomear uma pasta na raiz do disco.".into());
        }

        let trimmed = new_folder_name.trim();
        let validated = match validate_folder_name(trimmed, false) {
            Ok(v) => Some(v),
            Err(e) => {
                blockers.push(e.payload.message);
                None
            }
        };

        let mut new_path_str = target.launcher_dir.clone();
        if let (Some(p), Some(valid)) = (&parent, &validated) {
            if valid == &current_folder_name {
                blockers.push("O novo nome é igual ao nome atual da pasta.".into());
            } else {
                let new_dir = p.join(valid);
                new_path_str = new_dir.to_string_lossy().to_string();
                let case_only = normalize_win_path(&new_path_str)
                    == normalize_win_path(&old_dir.to_string_lossy());
                if !case_only && new_dir.exists() {
                    blockers.push(format!(
                        "Já existe outra pasta ou arquivo chamado \"{}\" em \"{}\".",
                        valid,
                        p.to_string_lossy()
                    ));
                }
            }
        }

        // Sonda rápida de bloqueio no executável principal da build
        let resolved_exe = Self::resolve_launcher_exe_from_parts(&target.launcher_dir, &target.launcher_exe);
        if !resolved_exe.is_empty() && Path::new(&resolved_exe).is_file() {
            if let Err(e) = fs::OpenOptions::new().read(true).write(true).open(&resolved_exe) {
                if matches!(e.raw_os_error(), Some(32) | Some(33)) {
                    blockers.push(format!(
                        "O arquivo \"{}\" está em uso no momento. Feche o launcher antes de renomear.",
                        resolved_exe
                    ));
                }
            }
        }

        let norm_old = normalize_win_path(&target.launcher_dir);
        let affected: Vec<String> = cfg
            .launchers
            .iter()
            .filter(|l| {
                !norm_old.is_empty()
                    && (is_same_or_subpath(&l.launcher_dir, &target.launcher_dir)
                        || is_same_or_subpath(&l.game_save_dir, &target.launcher_dir))
            })
            .map(|l| l.name.clone())
            .collect();

        if affected.len() > 1 {
            warnings.push(format!(
                "Outras builds também usam esta pasta ({}) — todas serão atualizadas automaticamente.",
                affected.join(", ")
            ));
        }
        if blockers.is_empty() {
            changes.push(format!("Renomear pasta no disco para \"{}\".", new_path_str));
            changes.push(format!(
                "Atualizar caminho em {} build(s) no config.json.",
                affected.len().max(1)
            ));
            let saves_inside = cfg
                .launchers
                .iter()
                .filter(|l| is_same_or_subpath(&l.game_save_dir, &target.launcher_dir))
                .count();
            if saves_inside > 0 {
                changes.push(format!(
                    "Atualizar pasta de saves interna em {} build(s).",
                    saves_inside
                ));
            }
            let direct_inside = cfg
                .launchers
                .iter()
                .filter(|l| {
                    l.direct_launch
                        .as_ref()
                        .is_some_and(|d| is_same_or_subpath(&d.exe, &target.launcher_dir))
                })
                .count();
            if direct_inside > 0 {
                changes.push(format!(
                    "Atualizar receita de abertura direta em {} build(s).",
                    direct_inside
                ));
            }
            changes.push(
                "Links (Junction) de saves e conquistas dentro da build continuam apontando para o AppData sem perder nada."
                    .into(),
            );
        }

        Ok(json!({
            "ok": true,
            "canProceed": blockers.is_empty(),
            "blockers": blockers,
            "warnings": warnings,
            "changes": changes,
            "currentFolderName": current_folder_name,
            "suggestedFolderName": current_folder_name,
            "currentPath": old_dir.to_string_lossy(),
            "newPath": new_path_str,
            "affectedLaunchers": affected
        }))
    }

    pub fn rename_launcher_folder(
        &self,
        launcher_id: &str,
        new_folder_name: &str,
    ) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let check = self.check_rename_launcher_folder(launcher_id, new_folder_name)?;
        if check["canProceed"] != true {
            let first = check["blockers"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .unwrap_or("As verificações de segurança bloquearam a renomeação.");
            return Err(AppError::new(
                "ERR_RENAME_PREFLIGHT_FAILED",
                "Não foi possível renomear a pasta da build",
                first,
            )
            .with_status(409)
            .with_details(check));
        }

        let mut cfg = self.store.get_config();
        let target = cfg
            .launchers
            .iter()
            .find(|l| l.id == launcher_id)
            .cloned()
            .ok_or_else(|| {
                AppError::new("ERR_LAUNCHER_PROFILE_NOT_FOUND", "Build não encontrada", launcher_id)
                    .with_status(404)
            })?;

        let old_dir = resolve_path(&target.launcher_dir);
        let old_dir_str = old_dir.to_string_lossy().to_string();
        let new_name = validate_folder_name(new_folder_name, false)?;
        let new_dir = old_dir
            .parent()
            .ok_or_else(|| {
                AppError::new("ERR_INVALID_LAUNCHER_DIR", "Pasta inválida", &old_dir_str)
            })?
            .join(&new_name);
        let new_dir_str = new_dir.to_string_lossy().to_string();

        // 1) Renomeia a pasta no disco primeiro (operação atômica no NTFS: se algum arquivo
        // estiver travado pelo Explorer/antivírus/jogo, falha antes de mexer no config.json).
        rename_directory_safe(&old_dir, &new_dir, "renomear a pasta da build").map_err(|e| {
            e.with_suggestion(
                "Feche janelas do Explorer, terminais ou processos que estejam com essa pasta aberta e tente novamente.",
            )
        })?;

        // 2) Atualiza todas as builds no config.json que apontavam para essa pasta.
        let now = Utc::now().to_rfc3339();
        let mut updated_names = Vec::new();
        for l in &mut cfg.launchers {
            let mut touched = false;
            if let Some(updated) = replace_path_prefix(&l.launcher_dir, &old_dir_str, &new_dir_str) {
                l.launcher_dir = updated;
                touched = true;
            }
            if let Some(updated) = replace_path_prefix(&l.game_save_dir, &old_dir_str, &new_dir_str) {
                l.game_save_dir = updated;
                touched = true;
            }
            if let Some(updated) = replace_path_prefix(&l.launcher_exe, &old_dir_str, &new_dir_str) {
                l.launcher_exe = updated;
                touched = true;
            }
            if let Some(ref mut dl) = l.direct_launch {
                if let Some(updated) = replace_path_prefix(&dl.exe, &old_dir_str, &new_dir_str) {
                    dl.exe = updated;
                    touched = true;
                }
            }
            if touched {
                l.updated_at = now.clone();
                updated_names.push(l.name.clone());
            }
        }
        Self::sync_selected_launcher_to_top_level(&mut cfg);
        self.store.save_config(&cfg)?;

        let updated_launcher = cfg
            .launchers
            .iter()
            .find(|l| l.id == launcher_id)
            .cloned();

        self.logger.info(
            "LAUNCHER_FOLDER_RENAMED",
            &format!(
                "Pasta da build renomeada: \"{}\" -> \"{}\" ({} build(s) atualizada(s)).",
                old_dir_str,
                new_dir_str,
                updated_names.len()
            ),
            Some(json!({
                "launcherId": launcher_id,
                "oldPath": old_dir_str,
                "newPath": new_dir_str,
                "updatedLaunchers": updated_names
            })),
        );

        Ok(json!({
            "launcher": updated_launcher,
            "oldPath": old_dir_str,
            "newPath": new_dir_str,
            "updatedLaunchers": updated_names
        }))
    }

    pub fn check_rename_profile_folder(
        &self,
        profile_id: &str,
        new_folder_name: &str,
    ) -> Result<Value, AppError> {
        let cfg = self.store.get_config();
        let profile = self.store.require_profile(profile_id)?;
        let old_root = self.store.get_profile_root(profile_id);

        let base_slug = slugify(&profile.name);
        let mut suggested = base_slug.clone();
        if suggested != profile_id && self.store.get_profile_root(&suggested).exists() {
            for i in 2..=99 {
                let cand = format!("{}-{}", base_slug, i);
                if cand == profile_id || !self.store.get_profile_root(&cand).exists() {
                    suggested = cand;
                    break;
                }
            }
        }

        let mut blockers: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut changes: Vec<String> = Vec::new();

        let running = self.detect_any_running_game(&cfg);
        if !running.is_empty() {
            blockers.push(format!(
                "Feche o jogo/launcher antes de renomear a pasta do perfil (em execução: {}).",
                running.join(", ")
            ));
        }

        let old_info = inspect_path(&old_root)?;
        if !old_info.exists || old_info.kind != "directory" {
            blockers.push(format!(
                "A pasta do perfil \"{}\" não existe ou não é uma pasta real.",
                old_root.to_string_lossy()
            ));
        }

        let trimmed = new_folder_name.trim();
        let validated = match validate_folder_name(trimmed, true) {
            Ok(v) => Some(v),
            Err(e) => {
                blockers.push(e.payload.message);
                None
            }
        };

        let mut new_root = old_root.clone();
        if let Some(ref valid) = validated {
            if valid == profile_id {
                blockers.push("O novo nome é igual ao nome atual da pasta.".into());
            } else {
                new_root = self.store.get_profile_root(valid);
                let case_only = normalize_win_path(&new_root.to_string_lossy())
                    == normalize_win_path(&old_root.to_string_lossy());
                if !case_only && new_root.exists() {
                    blockers.push(format!(
                        "Já existe outro perfil usando a pasta \"{}\".",
                        valid
                    ));
                }
            }
        }

        if old_info.exists && old_info.kind == "directory" {
            if let Err(e) = check_directory_unlocked(&old_root) {
                blockers.push(e.payload.message);
            }
        }

        let junctions = self.collect_profile_junctions(&cfg, profile_id);
        let backups_to_update = self
            .store
            .list_backups_raw()
            .unwrap_or_default()
            .into_iter()
            .filter(|b| b.profile_id.as_deref() == Some(profile_id))
            .count();

        if blockers.is_empty() {
            changes.push(format!(
                "Renomear pasta no AppData: \"{}\" → \"{}\".",
                profile_id,
                validated.as_deref().unwrap_or("")
            ));
            changes.push("Atualizar ID do perfil em meta.json e config.json.".into());
            if !junctions.is_empty() {
                changes.push(format!(
                    "Reapontar {} link(s) Junction ativos (saves / conquistas / Local-interactives) automaticamente.",
                    junctions.len()
                ));
            }
            if backups_to_update > 0 {
                changes.push(format!(
                    "Atualizar o vínculo de {} backup(s) existente(s) para o novo ID.",
                    backups_to_update
                ));
            }
        }

        if !junctions.is_empty() {
            warnings.push(format!(
                "Links que serão reapontados: {}",
                junctions
                    .iter()
                    .map(|(j, _)| j.to_string_lossy().to_string())
                    .collect::<Vec<_>>()
                    .join(" · ")
            ));
        }

        Ok(json!({
            "ok": true,
            "canProceed": blockers.is_empty(),
            "blockers": blockers,
            "warnings": warnings,
            "changes": changes,
            "currentFolderName": profile_id,
            "suggestedFolderName": suggested,
            "currentPath": old_root.to_string_lossy(),
            "newPath": new_root.to_string_lossy(),
            "junctionsToRelink": junctions.iter().map(|(j, _)| j.to_string_lossy().to_string()).collect::<Vec<_>>(),
            "backupsToUpdate": backups_to_update
        }))
    }

    pub fn rename_profile_folder(
        &self,
        profile_id: &str,
        new_folder_name: &str,
    ) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let check = self.check_rename_profile_folder(profile_id, new_folder_name)?;
        if check["canProceed"] != true {
            let first = check["blockers"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .unwrap_or("As verificações de segurança bloquearam a renomeação.");
            return Err(AppError::new(
                "ERR_RENAME_PREFLIGHT_FAILED",
                "Não foi possível renomear a pasta do perfil",
                first,
            )
            .with_status(409)
            .with_details(check));
        }

        let mut cfg = self.store.get_config();
        let mut profile = self.store.require_profile(profile_id)?;
        let new_id = validate_folder_name(new_folder_name, true)?;
        let old_root = self.store.get_profile_root(profile_id);
        let new_root = self.store.get_profile_root(&new_id);

        // Coleta todas as junctions que apontam para old_root ANTES de renomear
        let junctions = self.collect_profile_junctions(&cfg, profile_id);

        // 1) Renomeia a pasta no AppData primeiro (atômico no NTFS: falha sem efeitos colaterais se bloqueado)
        rename_directory_safe(&old_root, &new_root, "renomear a pasta do perfil").map_err(|e| {
            e.with_suggestion(
                "Feche o jogo, janelas do Explorer ou programas de backup que estejam usando a pasta do perfil.",
            )
        })?;

        // 2) Atualiza meta.json dentro da nova pasta
        let now = Utc::now().to_rfc3339();
        profile.id = new_id.clone();
        profile.updated_at = now;
        self.store.save_profile_meta(&profile)?;

        // 3) Reaponta todas as junctions (saves, achievements, Local-interactives, Meritline)
        let mut relinked: Vec<String> = Vec::new();
        for (j_path, rel_subpath) in &junctions {
            let new_target = if rel_subpath.as_os_str().is_empty() {
                new_root.clone()
            } else {
                new_root.join(rel_subpath)
            };
            remove_junction_only(j_path)?;
            create_junction(&new_target, j_path)?;
            relinked.push(j_path.to_string_lossy().to_string());
        }

        // 4) Atualiza referências no config.json (topo + todos os launchers)
        if cfg.active_profile_id.as_deref() == Some(profile_id) {
            cfg.active_profile_id = Some(new_id.clone());
        }
        if cfg.selected_profile_id.as_deref() == Some(profile_id) {
            cfg.selected_profile_id = Some(new_id.clone());
        }
        if let Some(ref mut sess) = cfg.active_session {
            if sess.profile_id == profile_id {
                sess.profile_id = new_id.clone();
            }
        }
        for l in &mut cfg.launchers {
            if l.active_profile_id.as_deref() == Some(profile_id) {
                l.active_profile_id = Some(new_id.clone());
            }
            if let Some(ref mut sess) = l.active_session {
                if sess.profile_id == profile_id {
                    sess.profile_id = new_id.clone();
                }
            }
        }
        self.store.save_config(&cfg)?;

        // 5) Atualiza metadados de backups vinculados ao perfil antigo
        let mut updated_backups = 0usize;
        if let Ok(backups) = self.store.list_backups_raw() {
            for mut b in backups {
                if b.profile_id.as_deref() == Some(profile_id) {
                    b.profile_id = Some(new_id.clone());
                    if let Some(updated_src) = replace_path_prefix(
                        &b.source_dir,
                        &old_root.to_string_lossy(),
                        &new_root.to_string_lossy(),
                    ) {
                        b.source_dir = updated_src;
                    }
                    let meta_path = self.store.get_backup_meta_path(&b.id);
                    if write_json_atomic(&meta_path, &b).is_ok() {
                        updated_backups += 1;
                    }
                }
            }
        }

        // 6) Atualiza playtime_tracker em memória se estiver referenciando o ID antigo
        if let Ok(mut pt) = self.playtime_tracker.lock() {
            if pt.pending_profile_id.as_deref() == Some(profile_id) {
                pt.pending_profile_id = Some(new_id.clone());
            }
            if pt.tracking_profile_id.as_deref() == Some(profile_id) {
                pt.tracking_profile_id = Some(new_id.clone());
            }
        }

        self.logger.info(
            "PROFILE_FOLDER_RENAMED",
            &format!(
                "Pasta do perfil \"{}\" renomeada: \"{}\" -> \"{}\" ({} link(s) reapontado(s), {} backup(s) atualizado(s)).",
                profile.name,
                profile_id,
                new_id,
                relinked.len(),
                updated_backups
            ),
            Some(json!({
                "oldId": profile_id,
                "newId": new_id,
                "oldPath": old_root.to_string_lossy(),
                "newPath": new_root.to_string_lossy(),
                "relinkedJunctions": relinked,
                "updatedBackups": updated_backups
            })),
        );

        Ok(json!({
            "profile": profile,
            "oldId": profile_id,
            "newId": new_id,
            "oldPath": old_root.to_string_lossy(),
            "newPath": new_root.to_string_lossy(),
            "relinkedJunctions": relinked,
            "updatedBackups": updated_backups
        }))
    }

    pub fn select_launcher(&self, launcher_id: &str) -> Result<LauncherProfile, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut cfg = self.store.get_config();
        let launcher = cfg
            .launchers
            .iter()
            .find(|l| l.id == launcher_id)
            .cloned()
            .ok_or_else(|| {
                AppError::new(
                    "ERR_LAUNCHER_PROFILE_NOT_FOUND",
                    "Launcher não encontrado",
                    format!("O perfil de launcher \"{}\" não foi encontrado.", launcher_id),
                )
                .with_status(404)
            })?;

        cfg.selected_launcher_id = Some(launcher.id.clone());
        Self::sync_selected_launcher_to_top_level(&mut cfg);
        self.store.save_config(&cfg)?;
        self.logger.info(
            "LAUNCHER_SELECTED",
            &format!("Launcher selecionado: \"{}\".", launcher.name),
            Some(json!({
                "launcherId": launcher.id,
                "launcherExe": launcher.launcher_exe,
                "gameSaveDir": launcher.game_save_dir
            })),
        );
        Ok(launcher)
    }

    pub fn delete_launcher(&self, launcher_id: &str) -> Result<LauncherProfile, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut cfg = self.store.get_config();
        let idx = cfg
            .launchers
            .iter()
            .position(|l| l.id == launcher_id)
            .ok_or_else(|| {
                AppError::new(
                    "ERR_LAUNCHER_PROFILE_NOT_FOUND",
                    "Launcher não encontrado",
                    format!("O perfil de launcher \"{}\" não foi encontrado.", launcher_id),
                )
                .with_status(404)
            })?;

        let removed = cfg.launchers.remove(idx);
        if cfg.selected_launcher_id.as_deref() == Some(launcher_id) {
            if let Some(first) = cfg.launchers.first() {
                cfg.selected_launcher_id = Some(first.id.clone());
                Self::sync_selected_launcher_to_top_level(&mut cfg);
            } else {
                cfg.selected_launcher_id = None;
            }
        }
        self.store.save_config(&cfg)?;
        self.logger.info(
            "LAUNCHER_DELETED",
            &format!("Launcher \"{}\" excluído.", removed.name),
            None,
        );
        Ok(removed)
    }

    pub fn build_backups_dir(&self) -> PathBuf {
        self.store.data_dir.join("build-backups")
    }

    pub fn check_delete_launcher(
        &self,
        launcher_id: &str,
        input: &Value,
    ) -> Result<Value, AppError> {
        let cfg = self.store.get_config();
        let target = cfg
            .launchers
            .iter()
            .find(|l| l.id == launcher_id)
            .cloned()
            .ok_or_else(|| {
                AppError::new(
                    "ERR_LAUNCHER_PROFILE_NOT_FOUND",
                    "Build não encontrada",
                    format!("A build \"{}\" não foi encontrada.", launcher_id),
                )
                .with_status(404)
            })?;

        let delete_folder = input
            .get("deleteFolder")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let delete_saves = input
            .get("deleteSaves")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let delete_achievements = input
            .get("deleteAchievements")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let create_backup = input
            .get("createBackup")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let mut blockers: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut changes: Vec<String> = Vec::new();

        let dir_path = resolve_path(&target.launcher_dir);
        let dir_info = if target.launcher_dir.trim().is_empty() {
            PathInspection {
                exists: false,
                kind: "missing".into(),
                target: None,
                target_exists: false,
            }
        } else {
            inspect_path(&dir_path)?
        };
        let folder_exists = dir_info.exists && dir_info.kind == "directory";

        let norm_dir = normalize_win_path(&target.launcher_dir);
        let shared_folder_with: Vec<String> = cfg
            .launchers
            .iter()
            .filter(|l| {
                l.id != target.id
                    && !norm_dir.is_empty()
                    && (is_same_or_subpath(&l.launcher_dir, &target.launcher_dir)
                        || is_same_or_subpath(&target.launcher_dir, &l.launcher_dir))
            })
            .map(|l| l.name.clone())
            .collect();

        let mut folder_files = 0usize;
        let mut folder_bytes = 0u64;
        let mut skipped_junctions: Vec<String> = Vec::new();
        if folder_exists {
            if let Ok(est) = estimate_build_clone(
                &dir_path,
                &self.build_backups_dir(),
                BuildCloneOptions {
                    include_mods: true,
                    include_data: true,
                    include_logs: true,
                },
            ) {
                folder_files = est.file_count;
                folder_bytes = est.total_bytes;
                skipped_junctions = est.skipped_junctions;
            }
        }

        let save_path = resolve_path(&target.game_save_dir);
        let save_info = if target.game_save_dir.trim().is_empty() {
            PathInspection {
                exists: false,
                kind: "missing".into(),
                target: None,
                target_exists: false,
            }
        } else {
            inspect_path(&save_path)?
        };
        let save_inside_build = !target.game_save_dir.trim().is_empty()
            && !target.launcher_dir.trim().is_empty()
            && is_same_or_subpath(&target.game_save_dir, &target.launcher_dir);
        let norm_save = normalize_win_path(&target.game_save_dir);
        let shared_save_with: Vec<String> = cfg
            .launchers
            .iter()
            .filter(|l| {
                l.id != target.id
                    && !norm_save.is_empty()
                    && normalize_win_path(&l.game_save_dir) == norm_save
            })
            .map(|l| l.name.clone())
            .collect();
        let save_bytes = if save_info.kind == "directory" {
            scan_directory(&save_path, false).map(|s| s.total_bytes).unwrap_or(0)
        } else {
            0
        };

        let ach_path = resolve_game_achievements_dir(&target.game_save_dir);
        let ach_info = match &ach_path {
            Some(p) => inspect_path(p)?,
            None => PathInspection {
                exists: false,
                kind: "missing".into(),
                target: None,
                target_exists: false,
            },
        };
        let ach_inside_build = ach_path.as_ref().is_some_and(|p| {
            !target.launcher_dir.trim().is_empty()
                && is_same_or_subpath(&p.to_string_lossy(), &target.launcher_dir)
        });
        let ach_bytes = if ach_info.kind == "directory" {
            ach_path
                .as_ref()
                .and_then(|p| scan_directory(p, false).ok())
                .map(|s| s.total_bytes)
                .unwrap_or(0)
        } else {
            0
        };

        if delete_folder || delete_saves || delete_achievements {
            let running = self.detect_any_running_game(&cfg);
            if !running.is_empty() {
                blockers.push(format!(
                    "Feche o jogo/launcher antes de excluir arquivos do disco (em execução: {}).",
                    running.join(", ")
                ));
            }
        }

        if delete_folder {
            if !folder_exists {
                warnings.push("A pasta da build não existe mais no disco (nada para apagar lá).".into());
            } else {
                if dir_path.parent().is_none() {
                    blockers.push("A pasta da build é a raiz de um disco e foi bloqueada por segurança.".into());
                }
                if !shared_folder_with.is_empty() {
                    blockers.push(format!(
                        "Não é seguro apagar a pasta porque outra(s) build(s) usam a mesma pasta: {}. Exclua só a entrada ou remova as outras builds primeiro.",
                        shared_folder_with.join(", ")
                    ));
                }
                if !delete_saves && save_info.kind == "directory" && save_inside_build {
                    warnings.push(format!(
                        "A pasta de saves (\"{}\") é uma pasta real dentro da build e também será removida ao excluir a pasta da build.",
                        target.game_save_dir
                    ));
                }
            }
        }

        if delete_saves && save_info.exists {
            if save_info.kind == "directory" && !shared_save_with.is_empty() && !save_inside_build {
                blockers.push(format!(
                    "A pasta de saves é compartilhada com outra(s) build(s): {}. Desmarque \"Excluir saves\" para não afetá-las.",
                    shared_save_with.join(", ")
                ));
            }
        }

        let mut backup_needed_bytes = 0u64;
        if create_backup {
            if delete_folder && folder_exists {
                backup_needed_bytes += folder_bytes;
            }
            if delete_saves && save_info.kind == "directory" && !(delete_folder && save_inside_build) {
                backup_needed_bytes += save_bytes;
            }
            if delete_achievements
                && ach_info.kind == "directory"
                && !(delete_folder && ach_inside_build)
            {
                backup_needed_bytes += ach_bytes;
            }
            let bak_dir = self.build_backups_dir();
            let probe = if bak_dir.exists() {
                bak_dir.clone()
            } else {
                self.store.data_dir.clone()
            };
            if let Ok(avail) = fs2::available_space(&probe) {
                // Staging + ZIP precisam de ~1.8x dos bytes (conservador)
                let est_need = backup_needed_bytes.saturating_mul(2) + 32 * 1024 * 1024;
                if avail < est_need {
                    blockers.push(format!(
                        "Espaço insuficiente no disco do AppData para gerar o backup .zip (precisa ~{}, disponível {}).",
                        format_bytes(est_need),
                        format_bytes(avail)
                    ));
                }
            }
        }

        if create_backup {
            let mut parts = vec!["configuração da build (build.json)".to_string()];
            if delete_folder && folder_exists {
                parts.push(format!(
                    "pasta da build ({} arquivo(s), {})",
                    folder_files,
                    format_bytes(folder_bytes)
                ));
            }
            if delete_saves && save_info.kind == "directory" && !(delete_folder && save_inside_build) {
                parts.push(format!("saves reais ({})", format_bytes(save_bytes)));
            }
            if delete_achievements
                && ach_info.kind == "directory"
                && !(delete_folder && ach_inside_build)
            {
                parts.push(format!("conquistas reais ({})", format_bytes(ach_bytes)));
            }
            changes.push(format!(
                "Gerar backup .zip em \"{}\" contendo: {}.",
                self.build_backups_dir().to_string_lossy(),
                parts.join(" + ")
            ));
        } else if delete_folder || (delete_saves && save_info.kind == "directory") {
            warnings.push("Backup .zip desmarcado: os arquivos excluídos do disco não poderão ser restaurados pelo YAGL.".into());
        }

        changes.push(format!("Remover \"{}\" da lista de builds do YAGL.", target.name));
        if delete_folder && folder_exists {
            changes.push(format!(
                "Excluir a pasta \"{}\" do disco ({}).",
                target.launcher_dir,
                format_bytes(folder_bytes)
            ));
            if !skipped_junctions.is_empty() {
                changes.push(format!(
                    "Desvincular {} link(s) Junction sem apagar os perfis no AppData.",
                    skipped_junctions.len()
                ));
            }
        }
        if delete_saves && save_info.exists {
            if save_info.kind == "junction" {
                changes.push("Desvincular o link (Junction) de saves — o save do perfil no AppData continua intacto.".into());
            } else if save_info.kind == "directory" {
                changes.push(format!(
                    "Excluir a pasta real de saves \"{}\" ({}).",
                    target.game_save_dir,
                    format_bytes(save_bytes)
                ));
            }
        }
        if delete_achievements && ach_info.exists {
            if ach_info.kind == "junction" {
                changes.push("Desvincular o link (Junction) de conquistas — os dados no AppData continuam intactos.".into());
            } else if ach_info.kind == "directory" {
                changes.push(format!(
                    "Excluir a pasta real de conquistas \"{}\" ({}).",
                    ach_path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
                    format_bytes(ach_bytes)
                ));
            }
        }

        Ok(json!({
            "ok": true,
            "canProceed": blockers.is_empty(),
            "blockers": blockers,
            "warnings": warnings,
            "changes": changes,
            "launcherDir": target.launcher_dir,
            "folderExists": folder_exists,
            "folderFileCount": folder_files,
            "folderSizeBytes": folder_bytes,
            "formattedFolderSize": format_bytes(folder_bytes),
            "sharedFolderWith": shared_folder_with,
            "gameSaveDir": target.game_save_dir,
            "saveExists": save_info.exists,
            "saveKind": save_info.kind,
            "saveInsideBuild": save_inside_build,
            "formattedSaveSize": format_bytes(save_bytes),
            "achDir": ach_path.map(|p| p.to_string_lossy().to_string()),
            "achExists": ach_info.exists,
            "achKind": ach_info.kind,
            "achInsideBuild": ach_inside_build,
            "formattedAchSize": format_bytes(ach_bytes),
            "backupDir": self.build_backups_dir().to_string_lossy()
        }))
    }

    pub fn delete_launcher_with_options(
        &self,
        launcher_id: &str,
        input: &Value,
    ) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let check = self.check_delete_launcher(launcher_id, input)?;
        if check["canProceed"] != true {
            let first = check["blockers"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .unwrap_or("As verificações de segurança bloquearam a exclusão.");
            return Err(AppError::new(
                "ERR_DELETE_PREFLIGHT_FAILED",
                "Não foi possível excluir a build",
                first,
            )
            .with_status(409)
            .with_details(check));
        }

        let delete_folder = input
            .get("deleteFolder")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let delete_saves = input
            .get("deleteSaves")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let delete_achievements = input
            .get("deleteAchievements")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let create_backup = input
            .get("createBackup")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let mut cfg = self.store.get_config();
        let idx = cfg
            .launchers
            .iter()
            .position(|l| l.id == launcher_id)
            .ok_or_else(|| {
                AppError::new("ERR_LAUNCHER_PROFILE_NOT_FOUND", "Build não encontrada", launcher_id)
                    .with_status(404)
            })?;
        let target = cfg.launchers[idx].clone();

        let dir_path = resolve_path(&target.launcher_dir);
        let folder_exists = !target.launcher_dir.trim().is_empty()
            && inspect_path(&dir_path).map(|i| i.kind == "directory").unwrap_or(false);
        let save_path = resolve_path(&target.game_save_dir);
        let save_info = if target.game_save_dir.trim().is_empty() {
            PathInspection { exists: false, kind: "missing".into(), target: None, target_exists: false }
        } else {
            inspect_path(&save_path)?
        };
        let save_inside_build = !target.game_save_dir.trim().is_empty()
            && !target.launcher_dir.trim().is_empty()
            && is_same_or_subpath(&target.game_save_dir, &target.launcher_dir);
        let ach_path = resolve_game_achievements_dir(&target.game_save_dir);
        let ach_info = match &ach_path {
            Some(p) => inspect_path(p)?,
            None => PathInspection { exists: false, kind: "missing".into(), target: None, target_exists: false },
        };
        let ach_inside_build = ach_path.as_ref().is_some_and(|p| {
            !target.launcher_dir.trim().is_empty()
                && is_same_or_subpath(&p.to_string_lossy(), &target.launcher_dir)
        });

        // 1) Se solicitado, cria backup .zip completo ANTES de apagar qualquer coisa
        let mut backup_zip_path: Option<String> = None;
        let mut backup_zip_bytes: u64 = 0;
        if create_backup {
            let bak_dir = self.build_backups_dir();
            fs::create_dir_all(&bak_dir).map_err(|e| {
                AppError::from_io(e, "criar pasta de backups de builds", Some(&bak_dir.to_string_lossy()))
            })?;
            let stamp = Utc::now().format("%Y%m%d-%H%M%S");
            let zip_name = format!("{}-{}.zip", slugify(&target.name), stamp);
            let dst_zip = bak_dir.join(&zip_name);
            let staging = self
                .store
                .data_dir
                .join(format!(".tmp-build-bak-{}", random_hex(8)));

            let bak_res: Result<PathBuf, AppError> = (|| {
                fs::create_dir_all(&staging).map_err(|e| {
                    AppError::from_io(e, "criar pasta temporária de backup", Some(&staging.to_string_lossy()))
                })?;

                let mut includes_folder = false;
                let mut includes_saves = false;
                let mut includes_achievements = false;

                if delete_folder && folder_exists {
                    let folder_dst = staging.join("folder");
                    copy_build_directory(
                        &dir_path,
                        &folder_dst,
                        BuildCloneOptions {
                            include_mods: true,
                            include_data: true,
                            include_logs: true,
                        },
                    )?;
                    includes_folder = true;
                }
                if delete_saves && save_info.kind == "directory" && !(includes_folder && save_inside_build) {
                    copy_directory_verified(
                        &save_path,
                        &staging.join("saves"),
                        false,
                        "copiar saves para backup da build",
                    )?;
                    includes_saves = true;
                }
                if delete_achievements
                    && ach_info.kind == "directory"
                    && !(includes_folder && ach_inside_build)
                {
                    if let Some(ref ap) = ach_path {
                        copy_directory_verified(
                            ap,
                            &staging.join("achievements"),
                            false,
                            "copiar conquistas para backup da build",
                        )?;
                        includes_achievements = true;
                    }
                }

                let manifest = json!({
                    "format": "yagl-build-backup",
                    "version": 1,
                    "appVersion": env!("CARGO_PKG_VERSION"),
                    "backedUpAt": Utc::now().to_rfc3339(),
                    "includesFolder": includes_folder,
                    "includesSaves": includes_saves,
                    "includesAchievements": includes_achievements,
                    "launcher": target
                });
                write_json_atomic(&staging.join("build.json"), &manifest)?;
                create_zip_from_dir(&staging, &dst_zip)
            })();

            let _ = fs::remove_dir_all(&staging);
            let created_zip = bak_res?;
            backup_zip_bytes = fs::metadata(&created_zip).map(|m| m.len()).unwrap_or(0);
            if backup_zip_bytes == 0 {
                return Err(AppError::new(
                    "ERR_ZIP_EMPTY",
                    "Backup .zip gerado vazio",
                    "O arquivo de backup não foi gravado corretamente; nada foi excluído.",
                ));
            }
            backup_zip_path = Some(created_zip.to_string_lossy().to_string());
        }

        // 2) Exclui os itens escolhidos no disco (sempre preservando alvos de Junctions!)
        let mut unlinked_junctions = 0usize;
        let mut deleted_saves_done = false;
        let mut deleted_ach_done = false;
        let mut deleted_folder_done = false;

        if delete_saves && save_info.exists {
            if save_info.kind == "junction" {
                remove_junction_only(&save_path)?;
                unlinked_junctions += 1;
                deleted_saves_done = true;
            } else if save_info.kind == "directory" {
                unlinked_junctions += remove_directory_safely_unlinking_junctions(&save_path)?;
                deleted_saves_done = true;
            }
        }
        if delete_achievements && ach_info.exists {
            if let Some(ref ap) = ach_path {
                if ach_info.kind == "junction" {
                    remove_junction_only(ap)?;
                    unlinked_junctions += 1;
                    deleted_ach_done = true;
                } else if ach_info.kind == "directory" {
                    unlinked_junctions += remove_directory_safely_unlinking_junctions(ap)?;
                    deleted_ach_done = true;
                }
            }
        }
        if delete_folder && folder_exists {
            unlinked_junctions += remove_directory_safely_unlinking_junctions(&dir_path)?;
            deleted_folder_done = true;
        }

        // 3) Remove a entrada do config.json
        let removed = cfg.launchers.remove(idx);
        if cfg.selected_launcher_id.as_deref() == Some(launcher_id) {
            if let Some(first) = cfg.launchers.first() {
                cfg.selected_launcher_id = Some(first.id.clone());
                Self::sync_selected_launcher_to_top_level(&mut cfg);
            } else {
                cfg.selected_launcher_id = None;
            }
        }
        self.store.save_config(&cfg)?;

        self.logger.info(
            "LAUNCHER_DELETED",
            &format!(
                "Build \"{}\" excluída (pasta: {}, saves: {}, backup: {}).",
                removed.name,
                if deleted_folder_done { "sim" } else { "não" },
                if deleted_saves_done { "sim" } else { "não" },
                backup_zip_path.as_deref().unwrap_or("não")
            ),
            Some(json!({
                "launcherId": removed.id,
                "deletedFolder": deleted_folder_done,
                "deletedSaves": deleted_saves_done,
                "deletedAchievements": deleted_ach_done,
                "unlinkedJunctions": unlinked_junctions,
                "backupZipPath": backup_zip_path
            })),
        );

        Ok(json!({
            "deletedLauncher": removed,
            "deletedFolder": deleted_folder_done,
            "deletedSaves": deleted_saves_done,
            "deletedAchievements": deleted_ach_done,
            "unlinkedJunctions": unlinked_junctions,
            "backupZipPath": backup_zip_path,
            "backupZipDir": self.build_backups_dir().to_string_lossy(),
            "formattedBackupSize": format_bytes(backup_zip_bytes)
        }))
    }

    pub fn check_restore_build_zip(
        &self,
        zip_path_raw: &str,
        input: &Value,
    ) -> Result<Value, AppError> {
        let trimmed = zip_path_raw.trim();
        if trimmed.is_empty() {
            return Err(AppError::new(
                "ERR_ZIP_NOT_FOUND",
                "Arquivo .zip não informado",
                "Selecione o arquivo .zip de backup da build.",
            ));
        }
        let zip_path = resolve_path(trimmed);
        if !zip_path.is_file() {
            return Err(AppError::new(
                "ERR_ZIP_NOT_FOUND",
                "Arquivo .zip não encontrado",
                format!("O arquivo \"{}\" não existe.", zip_path.to_string_lossy()),
            )
            .with_status(404));
        }
        let zip_bytes = fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);

        let raw_manifest = read_zip_entry_text(&zip_path, "build.json")?.ok_or_else(|| {
            AppError::new(
                "ERR_INVALID_BUILD_ZIP",
                "Este .zip não é um backup de build do YAGL",
                "Não encontrei o arquivo build.json dentro do .zip selecionado.",
            )
            .with_suggestion("Selecione um .zip gerado pelo YAGL na pasta build-backups.")
        })?;
        let manifest: Value = serde_json::from_str(raw_manifest.trim_start_matches('\u{feff}'))
            .map_err(|e| {
                AppError::new(
                    "ERR_INVALID_BUILD_ZIP",
                    "Arquivo build.json inválido",
                    format!("Não consegui ler os dados da build no .zip: {}", e),
                )
            })?;
        if manifest.get("format").and_then(|v| v.as_str()) != Some("yagl-build-backup") {
            return Err(AppError::new(
                "ERR_INVALID_BUILD_ZIP",
                "Formato de backup não reconhecido",
                "Este .zip não tem o cabeçalho de backup de build do YAGL.",
            ));
        }
        let orig_launcher: LauncherProfile =
            serde_json::from_value(manifest["launcher"].clone()).map_err(|e| {
                AppError::new(
                    "ERR_INVALID_BUILD_ZIP",
                    "Metadados da build incompletos",
                    format!("Falha ao interpretar os dados da build: {}", e),
                )
            })?;

        let includes_folder = manifest
            .get("includesFolder")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let includes_saves = manifest
            .get("includesSaves")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let includes_achievements = manifest
            .get("includesAchievements")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let backed_up_at = manifest
            .get("backedUpAt")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let cfg = self.store.get_config();
        let suggested_name = if cfg
            .launchers
            .iter()
            .any(|l| l.name.to_lowercase() == orig_launcher.name.to_lowercase())
        {
            Self::suggest_unique_launcher_name(&cfg, &orig_launcher.name, Some(&format!("{} (Restaurada)", orig_launcher.name)))
        } else {
            orig_launcher.name.clone()
        };

        let name = input
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| suggested_name.clone());
        let dest_dir_str = input
            .get("destDir")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| resolve_path(s).to_string_lossy().to_string())
            .unwrap_or_else(|| orig_launcher.launcher_dir.clone());
        let restore_folder = input
            .get("restoreFolder")
            .and_then(|v| v.as_bool())
            .unwrap_or(includes_folder);
        let restore_saves = input
            .get("restoreSaves")
            .and_then(|v| v.as_bool())
            .unwrap_or(includes_saves);

        let new_save_dir =
            replace_path_prefix(&orig_launcher.game_save_dir, &orig_launcher.launcher_dir, &dest_dir_str)
                .unwrap_or_else(|| orig_launcher.game_save_dir.clone());

        let mut blockers: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let mut changes: Vec<String> = Vec::new();

        let running = self.detect_any_running_game(&cfg);
        if !running.is_empty() {
            blockers.push(format!(
                "Feche o jogo/launcher antes de restaurar a build (em execução: {}).",
                running.join(", ")
            ));
        }
        if name.len() > 60 {
            blockers.push("O nome da build pode ter no máximo 60 caracteres.".into());
        } else if cfg
            .launchers
            .iter()
            .any(|l| l.name.to_lowercase() == name.to_lowercase())
        {
            blockers.push(format!("Já existe uma build chamada \"{}\".", name));
        }

        if restore_folder && includes_folder {
            if dest_dir_str.trim().is_empty() {
                blockers.push("Informe a pasta de destino onde os arquivos da build serão restaurados.".into());
            } else {
                let dp = PathBuf::from(&dest_dir_str);
                if dp.exists() {
                    blockers.push(format!(
                        "A pasta de destino \"{}\" já existe no disco. Escolha outra pasta para não sobrescrever arquivos existentes.",
                        dest_dir_str
                    ));
                }
                if dp.parent().is_none() {
                    blockers.push("A pasta de destino não pode ser a raiz de um disco.".into());
                } else if let Some(parent) = dp.parent() {
                    let mut probe = parent.to_path_buf();
                    while !probe.exists() {
                        if let Some(up) = probe.parent() {
                            if up == probe { break; }
                            probe = up.to_path_buf();
                        } else {
                            break;
                        }
                    }
                    if let Ok(avail) = fs2::available_space(&probe) {
                        let need = zip_bytes.saturating_mul(2) + 32 * 1024 * 1024;
                        if avail < need {
                            blockers.push(format!(
                                "Espaço insuficiente no disco de destino (precisa ~{}, disponível {}).",
                                format_bytes(need),
                                format_bytes(avail)
                            ));
                        }
                    }
                }
            }
            changes.push(format!("Extrair pasta da build para \"{}\".", dest_dir_str));
        } else if !dest_dir_str.trim().is_empty() && !Path::new(&dest_dir_str).is_dir() {
            warnings.push(format!(
                "Este .zip contém apenas a entrada (ou a extração da pasta foi desmarcada), e a pasta \"{}\" não existe no disco atualmente.",
                dest_dir_str
            ));
        }

        if restore_saves && includes_saves {
            let sp = PathBuf::from(&new_save_dir);
            if sp.exists() {
                blockers.push(format!(
                    "A pasta de saves \"{}\" já existe no disco. Desmarque \"Restaurar saves\" ou mova a pasta existente antes.",
                    new_save_dir
                ));
            } else {
                changes.push(format!("Restaurar saves reais para \"{}\".", new_save_dir));
            }
        }

        changes.push(format!("Recriar a build \"{}\" na lista do YAGL.", name));

        Ok(json!({
            "ok": true,
            "canProceed": blockers.is_empty(),
            "blockers": blockers,
            "warnings": warnings,
            "changes": changes,
            "zipPath": zip_path.to_string_lossy(),
            "formattedZipSize": format_bytes(zip_bytes),
            "backedUpAt": backed_up_at,
            "originalName": orig_launcher.name,
            "suggestedName": suggested_name,
            "originalDir": orig_launcher.launcher_dir,
            "destDir": dest_dir_str,
            "originalSaveDir": orig_launcher.game_save_dir,
            "newSaveDir": new_save_dir,
            "includesFolder": includes_folder,
            "includesSaves": includes_saves,
            "includesAchievements": includes_achievements
        }))
    }

    pub fn restore_build_zip(
        &self,
        zip_path_raw: &str,
        input: &Value,
    ) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let check = self.check_restore_build_zip(zip_path_raw, input)?;
        if check["canProceed"] != true {
            let first = check["blockers"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .unwrap_or("As verificações de segurança bloquearam a restauração.");
            return Err(AppError::new(
                "ERR_RESTORE_PREFLIGHT_FAILED",
                "Não foi possível restaurar a build",
                first,
            )
            .with_status(409)
            .with_details(check));
        }

        let zip_path = resolve_path(zip_path_raw.trim());
        let staging = self
            .store
            .data_dir
            .join(format!(".tmp-build-restore-{}", random_hex(8)));

        let restore_res: Result<Value, AppError> = (|| {
            extract_zip_safe(&zip_path, &staging)?;
            let raw_manifest = fs::read_to_string(staging.join("build.json")).map_err(|e| {
                AppError::from_io(e, "ler build.json extraído", Some(&staging.to_string_lossy()))
            })?;
            let manifest: Value =
                serde_json::from_str(raw_manifest.trim_start_matches('\u{feff}')).map_err(|e| {
                    AppError::new("ERR_INVALID_BUILD_ZIP", "build.json inválido", e.to_string())
                })?;
            let orig: LauncherProfile =
                serde_json::from_value(manifest["launcher"].clone()).map_err(|e| {
                    AppError::new("ERR_INVALID_BUILD_ZIP", "Dados da build inválidos", e.to_string())
                })?;

            let includes_folder = manifest
                .get("includesFolder")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let includes_saves = manifest
                .get("includesSaves")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let includes_achievements = manifest
                .get("includesAchievements")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            let restore_folder = input
                .get("restoreFolder")
                .and_then(|v| v.as_bool())
                .unwrap_or(includes_folder);
            let restore_saves = input
                .get("restoreSaves")
                .and_then(|v| v.as_bool())
                .unwrap_or(includes_saves);
            let select_after = input
                .get("selectAfterRestore")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);

            let mut cfg = self.store.get_config();
            let name = input
                .get("name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .unwrap_or_else(|| {
                    if cfg.launchers.iter().any(|l| l.name.to_lowercase() == orig.name.to_lowercase()) {
                        Self::suggest_unique_launcher_name(&cfg, &orig.name, Some(&format!("{} (Restaurada)", orig.name)))
                    } else {
                        orig.name.clone()
                    }
                });
            let dest_dir_str = input
                .get("destDir")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| resolve_path(s).to_string_lossy().to_string())
                .unwrap_or_else(|| orig.launcher_dir.clone());
            let new_save_dir =
                replace_path_prefix(&orig.game_save_dir, &orig.launcher_dir, &dest_dir_str)
                    .unwrap_or_else(|| orig.game_save_dir.clone());
            let new_exe = replace_path_prefix(&orig.launcher_exe, &orig.launcher_dir, &dest_dir_str)
                .unwrap_or_else(|| orig.launcher_exe.clone());

            let move_or_copy = |src: &Path, dst: &Path, ctx: &str| -> Result<(), AppError> {
                if let Some(p) = dst.parent() {
                    fs::create_dir_all(p)
                        .map_err(|e| AppError::from_io(e, ctx, Some(&p.to_string_lossy())))?;
                }
                if fs::rename(src, dst).is_err() {
                    copy_directory_verified(src, dst, false, ctx)?;
                }
                Ok(())
            };

            let mut restored_folder_done = false;
            if restore_folder && includes_folder && staging.join("folder").is_dir() {
                move_or_copy(
                    &staging.join("folder"),
                    Path::new(&dest_dir_str),
                    "restaurar pasta da build",
                )?;
                restored_folder_done = true;
            }

            let mut restored_saves_done = false;
            if restore_saves && includes_saves && staging.join("saves").is_dir() {
                move_or_copy(
                    &staging.join("saves"),
                    Path::new(&new_save_dir),
                    "restaurar saves da build",
                )?;
                restored_saves_done = true;
            }

            if includes_achievements && staging.join("achievements").is_dir() {
                if let Some(ach_dst) = resolve_game_achievements_dir(&new_save_dir) {
                    if !ach_dst.exists() {
                        let _ = move_or_copy(
                            &staging.join("achievements"),
                            &ach_dst,
                            "restaurar conquistas da build",
                        );
                    }
                }
            }

            let mut new_direct = orig.direct_launch.clone();
            if let Some(ref mut dl) = new_direct {
                if let Some(updated) = replace_path_prefix(&dl.exe, &orig.launcher_dir, &dest_dir_str) {
                    dl.exe = updated;
                }
            }

            let now = Utc::now().to_rfc3339();
            let id = format!("{}-{}", slugify(&name), random_hex(6));
            let launcher = LauncherProfile {
                id: id.clone(),
                name,
                description: orig.description,
                color: orig.color,
                game_save_dir: new_save_dir,
                launcher_dir: dest_dir_str.clone(),
                launcher_exe: new_exe,
                launcher_args: orig.launcher_args,
                disable_true_keys: orig.disable_true_keys,
                disable_achievements: orig.disable_achievements,
                active_profile_id: None,
                active_session: None,
                created_at: now.clone(),
                updated_at: now,
                last_used_at: None,
                direct_launch: new_direct,
                launch_mode: orig.launch_mode,
                repo: orig.repo,
            };

            cfg.launchers.push(launcher.clone());
            if select_after || cfg.launchers.len() == 1 {
                cfg.selected_launcher_id = Some(id.clone());
                Self::sync_selected_launcher_to_top_level(&mut cfg);
            }
            self.store.save_config(&cfg)?;

            self.logger.info(
                "LAUNCHER_RESTORED_FROM_ZIP",
                &format!(
                    "Build \"{}\" restaurada de \"{}\" (pasta: {}, saves: {}).",
                    launcher.name,
                    zip_path.to_string_lossy(),
                    if restored_folder_done { "sim" } else { "não" },
                    if restored_saves_done { "sim" } else { "não" }
                ),
                Some(json!({
                    "launcherId": launcher.id,
                    "destDir": dest_dir_str,
                    "zipPath": zip_path.to_string_lossy()
                })),
            );

            Ok(json!({
                "launcher": launcher,
                "restoredFolder": restored_folder_done,
                "restoredSaves": restored_saves_done,
                "destDir": dest_dir_str
            }))
        })();

        let _ = fs::remove_dir_all(&staging);
        restore_res
    }

    pub fn get_state(&self) -> Result<Value, AppError> {
        let mut config = self.store.get_config();
        if !config.launchers.is_empty() {
            Self::sync_selected_launcher_to_top_level(&mut config);
        }
        let raw_profiles = self.store.list_profiles_raw()?;
        let backups = self.store.list_backups_raw()?;
        let game_status = self.inspect_game_save_status(&config, &raw_profiles)?;

        let linked_id = game_status
            .get("linkedProfileId")
            .and_then(|v| v.as_str())
            .map(String::from);
        let status_type = game_status
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("unconfigured");

        let (playing_profile_id, live_unflushed_secs, live_session_secs) = self.live_playtime_snapshot();
        let mut active_playtime_name: Option<String> = None;

        let mod_library = crate::mods::list(&self.store.data_dir);
        let mut profiles_json = Vec::new();
        for p in &raw_profiles {
            let save_dir = self.store.get_profile_save_dir(&p.id);
            let scan = if save_dir.exists() {
                scan_directory(&save_dir, true).unwrap_or(DirectoryScan {
                    exists: false,
                    file_count: 0,
                    dir_count: 0,
                    total_bytes: 0,
                    latest_mtime_ms: 0,
                    latest_mtime_iso: None,
                    files: vec![],
                })
            } else {
                DirectoryScan {
                    exists: false,
                    file_count: 0,
                    dir_count: 0,
                    total_bytes: 0,
                    latest_mtime_ms: 0,
                    latest_mtime_iso: None,
                    files: vec![],
                }
            };
            let is_linked = linked_id.as_deref() == Some(p.id.as_str());
            let is_active = is_linked
                || (status_type != "junction" && config.active_profile_id.as_deref() == Some(p.id.as_str()));
            let is_selected = config.selected_profile_id.as_deref() == Some(p.id.as_str());
            let is_playing_now = playing_profile_id.as_deref() == Some(p.id.as_str());
            if is_playing_now {
                active_playtime_name = Some(p.name.clone());
            }
            let effective_playtime_secs = if is_playing_now {
                p.playtime_seconds.saturating_add(live_unflushed_secs)
            } else {
                p.playtime_seconds
            };
            let ach_dir = self.store.get_profile_achievements_dir(&p.id);
            let (ach_unlocked, ach_total) = if has_achievements_progress(&ach_dir) {
                count_achievements_progress(&ach_dir)
            } else if is_active {
                live_achievements_dir(&config.launcher_dir, &config.game_save_dir)
                    .map(|d| count_achievements_progress(&d))
                    .unwrap_or((0, ACHIEVEMENTS_TOTAL))
            } else {
                (0, ACHIEVEMENTS_TOTAL)
            };

            profiles_json.push(json!({
                "id": p.id,
                "name": p.name,
                "description": p.description,
                "color": p.color,
                "sourceMode": p.source_mode,
                "originalSourceDir": p.original_source_dir,
                "createdAt": p.created_at,
                "updatedAt": p.updated_at,
                "lastUsedAt": p.last_used_at,
                "disableTrueKeys": p.disable_true_keys,
                "disableAchievements": p.disable_achievements,
                "playtimeSeconds": effective_playtime_secs,
                "playtimeSessions": p.playtime_sessions,
                "lastSessionSeconds": if is_playing_now { live_session_secs } else { p.last_session_seconds },
                "isPlayingNow": is_playing_now,
                "currentSessionSeconds": if is_playing_now { live_session_secs } else { 0 },
                "achievementsUnlocked": ach_unlocked,
                "achievementsTotal": ach_total,
                "saveDir": save_dir.to_string_lossy(),
                "fileCount": scan.file_count,
                "totalBytes": scan.total_bytes,
                "formattedSize": format_bytes(scan.total_bytes),
                "latestMtimeIso": scan.latest_mtime_iso,
                "isLinked": is_linked,
                "isActive": is_active,
                "isSelected": is_selected,
                "mods": mod_library
                    .iter()
                    .map(|m| (m.id.clone(), json!(p.mods.get(&m.id).copied().unwrap_or(m.default_on))))
                    .collect::<serde_json::Map<String, Value>>()
            }));
        }

        let detected_exes = if !config.launcher_dir.trim().is_empty() && Path::new(&config.launcher_dir).exists() {
            find_executables_in_dir(&config.launcher_dir)
        } else {
            vec![]
        };
        let resolved_exe = self.resolve_launcher_exe(&config);

        let selected_launcher_name = config
            .selected_launcher_id
            .as_deref()
            .and_then(|id| config.launchers.iter().find(|l| l.id == id))
            .map(|l| l.name.clone());

        let mut launchers_json = Vec::new();
        for l in &config.launchers {
            let l_resolved = Self::resolve_launcher_exe_from_parts(&l.launcher_dir, &l.launcher_exe);
            let l_exe_exists = !l_resolved.is_empty() && Path::new(&l_resolved).exists();
            let l_dir_exists = !l.launcher_dir.trim().is_empty() && Path::new(&l.launcher_dir).exists();
            let l_save_configured = !l.game_save_dir.trim().is_empty();
            let mut l_save_exists = false;
            let mut l_save_type = "unconfigured".to_string();
            let mut l_linked_profile_name: Option<String> = None;

            if l_save_configured {
                if let Ok(info) = inspect_path(Path::new(&l.game_save_dir)) {
                    l_save_exists = info.exists;
                    l_save_type = info.kind.clone();
                    if info.kind == "junction" {
                        if let Some(ref target) = info.target {
                            let norm_t = normalize_win_path(target);
                            for p in &raw_profiles {
                                let p_dir = self.store.get_profile_save_dir(&p.id);
                                if normalize_win_path(&p_dir.to_string_lossy()) == norm_t {
                                    l_linked_profile_name = Some(p.name.clone());
                                    break;
                                }
                            }
                        }
                    }
                }
            }

            let l_dir = Path::new(l.launcher_dir.trim());
            let deck_resolution = crate::resolution::effective_resolution(
                l_dir,
                &crate::resolution::settings_ini(l_dir, &l.game_save_dir),
                &steam_deck_preset(&config),
            );
            launchers_json.push(json!({
                "id": l.id,
                "name": l.name,
                "description": l.description,
                "color": l.color,
                "gameSaveDir": l.game_save_dir,
                "launcherDir": l.launcher_dir,
                "launcherExe": l.launcher_exe,
                "launcherArgs": l.launcher_args,
                "repo": crate::build_updates::repo_of(l),
                "disableTrueKeys": l.disable_true_keys,
                "disableAchievements": l.disable_achievements,
                "activeProfileId": l.active_profile_id,
                "createdAt": l.created_at,
                "updatedAt": l.updated_at,
                "lastUsedAt": l.last_used_at,
                "isSelected": config.selected_launcher_id.as_deref() == Some(l.id.as_str()),
                "resolvedExe": l_resolved,
                "exeExists": l_exe_exists,
                "dirExists": l_dir_exists,
                "gameSaveConfigured": l_save_configured,
                "gameSaveExists": l_save_exists,
                "gameSaveType": l_save_type,
                "linkedProfileName": l_linked_profile_name,
                "modsDir": crate::mods::slot_dir(Path::new(l.launcher_dir.trim()), "mods").to_string_lossy(),
                "pluginsDir": crate::mods::slot_dir(Path::new(l.launcher_dir.trim()), "plugins").to_string_lossy(),
                "deckResolution": deck_resolution,
                "launchMode": if l.launch_mode == "direct" { "direct" } else { "launcher" },
                "directLaunch": l.direct_launch.as_ref().map(|d| json!({
                    "exe": d.exe,
                    "capturedAt": d.captured_at,
                    "vars": d.env.len(),
                    "exeExists": Path::new(&d.exe).exists()
                }))
            }));
        }

        let backups_json: Vec<Value> = backups
            .iter()
            .map(|b| {
                json!({
                    "id": b.id,
                    "createdAt": b.created_at,
                    "reason": b.reason,
                    "manual": b.manual,
                    "profileId": b.profile_id,
                    "profileName": b.profile_name,
                    "note": b.note,
                    "sourceDir": b.source_dir,
                    "fileCount": b.file_count,
                    "totalBytes": b.total_bytes,
                    "formattedSize": format_bytes(b.total_bytes),
                    "latestFileMtimeIso": b.latest_file_mtime_iso
                })
            })
            .collect();

        let game_dir_opt = resolve_game_dir_for_launcher(&config.launcher_dir);
        let selected_profile_ref = config
            .selected_profile_id
            .as_deref()
            .and_then(|id| raw_profiles.iter().find(|p| p.id == id));
        let selected_profile_disable_tk = selected_profile_ref.and_then(|p| p.disable_true_keys);
        let effective_disable_tk = selected_profile_disable_tk.unwrap_or(config.disable_true_keys);
        let true_keys_status = inspect_truekeys_in_game_dir(game_dir_opt.as_deref(), effective_disable_tk);

        let selected_profile_disable_ach = selected_profile_ref.and_then(|p| p.disable_achievements);
        let effective_disable_ach = selected_profile_disable_ach.unwrap_or(config.disable_achievements);
        let selected_profile_ach_dir = selected_profile_ref
            .map(|p| self.store.get_profile_achievements_dir(&p.id));
        let achievements_status = inspect_achievements_status(
            &config.launcher_dir,
            &config.game_save_dir,
            selected_profile_ach_dir.as_deref(),
            effective_disable_ach,
        );
        let dlc_status = inspect_dlc_status(&config.launcher_dir);

        Ok(json!({
            "appVersion": env!("CARGO_PKG_VERSION"),
            "dataDir": self.store.data_dir.to_string_lossy(),
            "profilesDir": self.store.profiles_dir.to_string_lossy(),
            "backupsDir": self.store.backups_dir.to_string_lossy(),
            "logsFile": self.logger.log_file_path().to_string_lossy(),
            "config": config,
            "selectedLauncherId": config.selected_launcher_id,
            "launchers": launchers_json,
            "launcherStatus": {
                "selectedLauncherId": config.selected_launcher_id,
                "selectedLauncherName": selected_launcher_name,
                "dirConfigured": !config.launcher_dir.trim().is_empty(),
                "dirExists": !config.launcher_dir.trim().is_empty() && Path::new(&config.launcher_dir).exists(),
                "resolvedExe": resolved_exe,
                "exeExists": !resolved_exe.is_empty() && Path::new(&resolved_exe).exists(),
                "detectedExecutables": detected_exes
            },
            "trueKeysStatus": true_keys_status,
            "achievementsStatus": achievements_status,
            "dlcStatus": dlc_status,
            "activePlaytime": {
                "isPlaying": playing_profile_id.is_some(),
                "profileId": playing_profile_id,
                "profileName": active_playtime_name,
                "currentSessionSeconds": live_session_secs
            },
            "gameSaveStatus": game_status,
            "profiles": profiles_json,
            "backups": backups_json,
            "mods": self.mods_state(&config, &mod_library),
            "gameRunning": self.running_and_learn(&resolved_exe),
            "photos": self.list_photos(),
            "photosDir": self.photos_dir().to_string_lossy()
        }))
    }

    pub fn inspect_game_save_status(
        &self,
        cfg: &AppConfig,
        profiles: &[ProfileMeta],
    ) -> Result<Value, AppError> {
        if cfg.game_save_dir.trim().is_empty() {
            return Ok(json!({
                "configured": false,
                "exists": false,
                "type": "unconfigured",
                "linkedProfileId": Value::Null,
                "linkedProfileName": Value::Null,
                "fileCount": 0,
                "totalBytes": 0,
                "formattedSize": "0 B",
                "latestMtimeIso": Value::Null,
                "unsyncedChanges": Value::Null,
                "warning": Value::Null
            }));
        }

        let game_path = Path::new(&cfg.game_save_dir);
        let info = inspect_path(game_path)?;
        let mut linked_profile_id: Option<String> = None;
        let mut linked_profile_name: Option<String> = None;
        let junction_broken = info.kind == "junction" && !info.target_exists;

        if info.kind == "junction" {
            if let Some(ref target) = info.target {
                let norm_t = normalize_win_path(target);
                for p in profiles {
                    let p_dir = self.store.get_profile_save_dir(&p.id);
                    if normalize_win_path(&p_dir.to_string_lossy()) == norm_t {
                        linked_profile_id = Some(p.id.clone());
                        linked_profile_name = Some(p.name.clone());
                        break;
                    }
                }
            }
        }

        let scan = if info.exists && (info.kind == "directory" || (info.kind == "junction" && !junction_broken)) {
            scan_directory(game_path, true).unwrap_or(DirectoryScan {
                exists: true,
                file_count: 0,
                dir_count: 0,
                total_bytes: 0,
                latest_mtime_ms: 0,
                latest_mtime_iso: None,
                files: vec![],
            })
        } else {
            DirectoryScan {
                exists: false,
                file_count: 0,
                dir_count: 0,
                total_bytes: 0,
                latest_mtime_ms: 0,
                latest_mtime_iso: None,
                files: vec![],
            }
        };

        let mut unsynced: Value = Value::Null;
        let mut warning: Option<String> = None;

        if info.kind == "file" {
            warning = Some("O caminho configurado aponta para um arquivo em vez de uma pasta.".into());
        } else if info.kind == "junction" && junction_broken {
            warning = Some("O Link Simbólico (Junction) da pasta do jogo está quebrado (destino ausente).".into());
        } else if info.kind == "directory" {
            if cfg.switch_mode == "junction" && scan.file_count > 0 {
                warning = Some("A pasta do jogo atualmente é uma pasta real (não um Junction). Ao dar Play, você poderá importar, sincronizar ou fazer backup antes de ativar o link simbólico.".into());
            } else if cfg.switch_mode == "copy" {
                if let Some(ref session) = cfg.active_session {
                    if let Some(ref before_fp) = session.fingerprint {
                        if let Ok(curr_fp) = build_directory_fingerprint(game_path) {
                            let diff = diff_fingerprints(before_fp, &curr_fp);
                            if diff.changed {
                                let mut v = serde_json::to_value(&diff).unwrap_or(json!({}));
                                if let Some(obj) = v.as_object_mut() {
                                    obj.insert("lastProfileId".into(), json!(session.profile_id));
                                    obj.insert("lastProfileName".into(), json!(session.profile_name));
                                }
                                unsynced = v;
                            }
                        }
                    }
                }
            }
        }

        Ok(json!({
            "configured": true,
            "path": cfg.game_save_dir,
            "exists": info.exists,
            "type": info.kind,
            "junctionTarget": info.target,
            "junctionBroken": junction_broken,
            "linkedProfileId": linked_profile_id,
            "linkedProfileName": linked_profile_name,
            "fileCount": scan.file_count,
            "totalBytes": scan.total_bytes,
            "formattedSize": format_bytes(scan.total_bytes),
            "latestMtimeIso": scan.latest_mtime_iso,
            "unsyncedChanges": unsynced,
            "warning": warning
        }))
    }

    /// Steam Deck desligado: devolve na hora a config de cada build. Com o jogo aberto fica
    /// para o próximo Jogar, porque o launcher ainda pode escrever no arquivo.
    fn give_back_steam_deck_files(&self, cfg: &AppConfig) {
        if !detect_running_game_processes(&self.resolve_launcher_exe(cfg)).is_empty() {
            return;
        }
        for l in &cfg.launchers {
            let dir = Path::new(l.launcher_dir.trim());
            let settings = crate::resolution::settings_ini(dir, &l.game_save_dir);
            match crate::resolution::apply(dir, &settings, None) {
                Ok(Some(step)) => self.logger.info("STEAM_DECK", &format!("{}: {step}", l.name), None),
                Ok(None) => {}
                Err(e) => self.logger.warn("STEAM_DECK", &format!("{}: {e}", l.name), None),
            }
        }
    }

    pub fn update_settings(&self, input: &Value) -> Result<AppConfig, AppError> {
        let mut next = self.store.get_config();

        if let Some(gs) = input.get("gameSaveDir").and_then(|v| v.as_str()) {
            let trimmed = gs.trim();
            if trimmed.is_empty() {
                next.game_save_dir = String::new();
            } else {
                next.game_save_dir = assert_safe_game_save_path(trimmed, &self.store.data_dir)?;
            }
        }

        if let Some(ld) = input.get("launcherDir").and_then(|v| v.as_str()) {
            let trimmed = ld.trim();
            if trimmed.is_empty() {
                next.launcher_dir = String::new();
            } else {
                let resolved = resolve_path(trimmed);
                if !resolved.is_dir() {
                    return Err(AppError::new(
                        "ERR_INVALID_LAUNCHER_DIR",
                        "Pasta do Launcher inválida",
                        format!("A pasta \"{}\" não existe ou não é um diretório válido.", resolved.to_string_lossy()),
                    )
                    .with_suggestion("Use o botão \"Procurar Pasta\" para escolher a pasta onde o launcher está instalado."));
                }
                let r_str = resolved.to_string_lossy().to_string();
                next.launcher_dir = r_str.clone();
                if input.get("launcherExe").is_none() {
                    let found = find_executables_in_dir(&r_str);
                    next.launcher_exe = found.first().map(|e| e.rel_path.clone()).unwrap_or_default();
                }
            }
        }

        if let Some(le) = input.get("launcherExe").and_then(|v| v.as_str()) {
            let trimmed = le.trim();
            if trimmed.is_empty() {
                next.launcher_exe = String::new();
            } else {
                let full = if Path::new(trimmed).is_absolute() {
                    PathBuf::from(trimmed)
                } else if !next.launcher_dir.is_empty() {
                    Path::new(&next.launcher_dir).join(trimmed)
                } else {
                    PathBuf::from(trimmed)
                };
                if !full.is_file() {
                    return Err(AppError::new(
                        "ERR_LAUNCHER_NOT_FOUND",
                        "Executável do Launcher não encontrado",
                        format!("O arquivo \"{}\" não foi encontrado.", full.to_string_lossy()),
                    )
                    .with_suggestion("Selecione um arquivo .cmd, .bat, .exe ou .lnk válido dentro da pasta do launcher."));
                }
                if Path::new(trimmed).is_absolute()
                    && !next.launcher_dir.is_empty()
                    && is_same_or_subpath(&full.to_string_lossy(), &next.launcher_dir)
                {
                    next.launcher_exe = full
                        .strip_prefix(&next.launcher_dir)
                        .unwrap_or(&full)
                        .to_string_lossy()
                        .to_string();
                } else {
                    next.launcher_exe = trimmed.to_string();
                }
                if next.launcher_dir.is_empty() {
                    if let Some(parent) = full.parent() {
                        next.launcher_dir = parent.to_string_lossy().to_string();
                    }
                }
            }
        }

        if let Some(args) = input.get("launcherArgs").and_then(|v| v.as_str()) {
            next.launcher_args = args.trim().to_string();
        }
        if let Some(dtk) = input.get("disableTrueKeys").and_then(|v| v.as_bool()) {
            next.disable_true_keys = dtk;
        }
        if let Some(dach) = input.get("disableAchievements").and_then(|v| v.as_bool()) {
            next.disable_achievements = dach;
        }

        if let Some(mode) = input.get("switchMode").and_then(|v| v.as_str()) {
            if mode == "junction" || mode == "copy" {
                next.switch_mode = mode.to_string();
            }
        }

        if let Some(ab) = input.get("autoBackupBeforePlay").and_then(|v| v.as_bool()) {
            next.auto_backup_before_play = ab;
        }

        if let Some(sd) = input.get("steamDeck").and_then(|v| v.as_bool()) {
            next.steam_deck = sd;
        }
        if let Some(r) = input.get("steamDeckResolution").and_then(|v| v.as_str()) {
            next.steam_deck_resolution = crate::resolution::normalize_resolution(r).ok_or_else(|| {
                AppError::new(
                    "ERR_INVALID_CONFIG",
                    "Resolução do Steam Deck inválida",
                    &format!("\"{}\" não é uma resolução. Use LARGURAxALTURA, por exemplo 1280x800.", r.trim()),
                )
            })?;
        }
        if let Some(m) = input.get("steamDeckUpscalerMode").and_then(|v| v.as_str()) {
            next.steam_deck_upscaler_mode = crate::resolution::normalize_upscaler_mode(m).ok_or_else(|| {
                AppError::new(
                    "ERR_INVALID_CONFIG",
                    "Modo do DLSS inválido",
                    &format!("\"{}\" não é um modo do upscaler.", m.trim()),
                )
            })?;
        }
        if let Some(da) = input.get("disableAds").and_then(|v| v.as_bool()) {
            next.disable_ads = da;
        }

        if let Some(cs) = input.get("cloudSyncEnabled").and_then(|v| v.as_bool()) {
            next.cloud_sync_enabled = cs;
        }

        if let Some(lp) = input.get("ludusaviPath").and_then(|v| v.as_str()) {
            next.ludusavi_path = lp.trim().to_string();
        }

        if let Some(mb) = input.get("maxAutoBackups").and_then(|v| v.as_u64()) {
            if !(3..=200).contains(&mb) {
                return Err(AppError::new(
                    "ERR_INVALID_CONFIG",
                    "Limite de backups inválido",
                    "O limite de backups automáticos deve ficar entre 3 e 200.",
                ));
            }
            next.max_auto_backups = mb as usize;
        }

        if let Some(sel) = input.get("selectedProfileId") {
            if sel.is_null() || sel.as_str() == Some("") {
                next.selected_profile_id = None;
            } else if let Some(id) = sel.as_str() {
                self.store.require_profile(id)?;
                next.selected_profile_id = Some(id.to_string());
            }
        }

        if let Some(sel_l) = input.get("selectedLauncherId") {
            if sel_l.is_null() || sel_l.as_str() == Some("") {
                next.selected_launcher_id = None;
            } else if let Some(lid) = sel_l.as_str() {
                if !next.launchers.iter().any(|l| l.id == lid) {
                    return Err(AppError::new(
                        "ERR_LAUNCHER_PROFILE_NOT_FOUND",
                        "Launcher não encontrado",
                        format!("O perfil de launcher \"{}\" não foi encontrado.", lid),
                    )
                    .with_status(404));
                }
                next.selected_launcher_id = Some(lid.to_string());
                Self::sync_selected_launcher_to_top_level(&mut next);
            }
        }

        let touched_launcher_fields = input.get("gameSaveDir").is_some()
            || input.get("launcherDir").is_some()
            || input.get("launcherExe").is_some()
            || input.get("launcherArgs").is_some()
            || input.get("disableTrueKeys").is_some()
            || input.get("disableAchievements").is_some();

        if touched_launcher_fields {
            if let Some(ref sel_id) = next.selected_launcher_id {
                if let Some(l) = next.launchers.iter_mut().find(|l| &l.id == sel_id) {
                    let old_save_norm = normalize_win_path(&l.game_save_dir);
                    l.game_save_dir = next.game_save_dir.clone();
                    l.launcher_dir = next.launcher_dir.clone();
                    l.launcher_exe = next.launcher_exe.clone();
                    l.launcher_args = next.launcher_args.clone();
                    l.disable_true_keys = next.disable_true_keys;
                    l.disable_achievements = next.disable_achievements;
                    l.updated_at = Utc::now().to_rfc3339();
                    if old_save_norm != normalize_win_path(&l.game_save_dir) {
                        l.active_profile_id = None;
                        l.active_session = None;
                        next.active_profile_id = None;
                        next.active_session = None;
                    }
                }
            }
        }

        let saved = self.store.save_config(&next)?;
        if input.get("steamDeck").is_some() && !saved.steam_deck {
            self.give_back_steam_deck_files(&saved);
        }
        if input.get("disableTrueKeys").is_some() {
            let _ = self.apply_truekeys_preference(&saved, saved.disable_true_keys, false, false);
        }
        if input.get("disableAchievements").is_some() {
            let _ = self.apply_achievements_preference(&saved, saved.disable_achievements, false, false);
        }
        self.logger.info(
            "SETTINGS_UPDATED",
            "Configurações atualizadas com sucesso.",
            Some(json!({
                "gameSaveDir": saved.game_save_dir,
                "launcherDir": saved.launcher_dir,
                "launcherExe": saved.launcher_exe,
                "switchMode": saved.switch_mode
            })),
        );
        Ok(saved)
    }

    /// Se o usuário selecionar uma pasta pai (ex: `marte`, `data`, ou `7952987A`) em vez de
    /// entrar até `...\saves`, detecta automaticamente a subpasta real onde está `0009000000000001`.
    fn resolve_smart_save_root(dir: &Path) -> (PathBuf, bool) {
        if dir.join("0009000000000001").is_dir() {
            return (dir.to_path_buf(), false);
        }
        let candidates = [
            dir.join("saves"),
            dir.join("7952987A").join("saves"),
            dir.join("data").join("7952987A").join("saves"),
        ];
        for cand in candidates {
            if cand.join("0009000000000001").is_dir() {
                return (cand, true);
            }
        }
        // Busca genérica de 1 nível de Title ID (ex: `<dir>/<TitleID>/saves/0009000000000001`)
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let s = p.join("saves");
                    if s.join("0009000000000001").is_dir() {
                        return (s, true);
                    }
                }
            }
        }
        (dir.to_path_buf(), false)
    }

    pub fn preview_save_folder(&self, folder_path: &str) -> Result<Value, AppError> {
        let trimmed = folder_path.trim();
        if trimmed.is_empty() {
            return Err(AppError::new(
                "ERR_PATH_NOT_FOUND",
                "Caminho não informado",
                "Informe o caminho da pasta onde está o save.",
            ));
        }
        let resolved = resolve_path(trimmed);
        let info = inspect_path(&resolved)?;
        if !info.exists || (info.kind != "directory" && info.kind != "junction") {
            return Err(AppError::new(
                "ERR_PATH_NOT_FOUND",
                "Pasta de save não encontrada",
                format!("A pasta \"{}\" não existe ou não é um diretório.", resolved.to_string_lossy()),
            )
            .with_status(404));
        }
        let (effective_dir, auto_detected) = Self::resolve_smart_save_root(&resolved);
        let scan = scan_directory(&effective_dir, true)?;
        let sample: Vec<String> = scan.files.iter().take(8).map(|f| f.rel_path.clone()).collect();
        Ok(json!({
            "path": effective_dir.to_string_lossy(),
            "autoDetectedSubdir": auto_detected,
            "fileCount": scan.file_count,
            "dirCount": scan.dir_count,
            "totalBytes": scan.total_bytes,
            "formattedSize": format_bytes(scan.total_bytes),
            "latestMtimeIso": scan.latest_mtime_iso,
            "sampleFiles": sample
        }))
    }

    pub fn create_profile(&self, input: &Value) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());

        let name = input
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();
        if name.is_empty() || name.len() > 60 {
            return Err(AppError::new(
                "ERR_INVALID_PROFILE_NAME",
                "Nome do perfil inválido",
                "Informe um nome entre 1 e 60 caracteres para o perfil.",
            ));
        }

        let existing = self.store.list_profiles_raw()?;
        if let Some(dup) = existing.iter().find(|p| p.name.to_lowercase() == name.to_lowercase()) {
            return Err(AppError::new(
                "ERR_DUPLICATE_PROFILE",
                "Já existe um perfil com este nome",
                format!("Já existe um perfil chamado \"{}\".", dup.name),
            )
            .with_suggestion("Escolha outro nome para evitar confusão entre seus saves."));
        }

        let description = input
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let color = input
            .get("color")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(PROFILE_COLORS[existing.len() % PROFILE_COLORS.len()])
            .to_string();
        let source_mode = input
            .get("sourceMode")
            .and_then(|v| v.as_str())
            .unwrap_or("import");
        let source_dir_raw = input
            .get("sourceDir")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim();

        let mut cfg = self.store.get_config();
        let resolved_source: Option<PathBuf> = match source_mode {
            "import" => {
                if source_dir_raw.is_empty() {
                    return Err(AppError::new(
                        "ERR_SOURCE_REQUIRED",
                        "Pasta do save não informada",
                        "Para importar um save existente, informe onde a pasta desse save está localizada.",
                    )
                    .with_suggestion("Clique em \"Procurar Pasta\" ou mude para \"Perfil Vazio (Novo Jogo)\"."));
                }
                let p = resolve_path(source_dir_raw);
                let info = inspect_path(&p)?;
                if !info.exists || (info.kind != "directory" && info.kind != "junction") {
                    return Err(AppError::new(
                        "ERR_PATH_NOT_FOUND",
                        "Pasta de origem do save não encontrada",
                        format!("Não encontramos a pasta \"{}\".", p.to_string_lossy()),
                    )
                    .with_status(404));
                }
                let (effective, _) = Self::resolve_smart_save_root(&p);
                Some(effective)
            }
            "current_game" => {
                if cfg.game_save_dir.trim().is_empty() {
                    return Err(AppError::new(
                        "ERR_INVALID_CONFIG",
                        "Pasta de save do jogo ainda não configurada",
                        "Configure a pasta de saves do GTA VI nas Configurações primeiro.",
                    ));
                }
                let p = PathBuf::from(&cfg.game_save_dir);
                if !p.exists() {
                    return Err(AppError::new(
                        "ERR_PATH_NOT_FOUND",
                        "Pasta de save do jogo não encontrada",
                        format!("A pasta \"{}\" ainda não existe.", p.to_string_lossy()),
                    )
                    .with_status(404));
                }
                Some(p)
            }
            "empty" => None,
            other => {
                return Err(AppError::new(
                    "ERR_INVALID_SOURCE_MODE",
                    "Tipo de criação inválido",
                    format!("Modo de origem desconhecido: \"{}\".", other),
                ));
            }
        };

        let id = format!("{}-{}", slugify(name), random_hex(6));
        let profile_root = self.store.get_profile_root(&id);
        let profile_save = self.store.get_profile_save_dir(&id);

        let create_res: Result<(ProfileMeta, usize, u64), AppError> = (|| {
            fs::create_dir_all(&profile_save).map_err(|e| {
                AppError::from_io(e, "criar pasta do perfil no AppData", Some(&profile_save.to_string_lossy()))
            })?;

            let mut copied_files = 0usize;
            let mut copied_bytes = 0u64;

            if let Some(ref src) = resolved_source {
                if is_same_or_subpath(&profile_save.to_string_lossy(), &src.to_string_lossy()) {
                    return Err(AppError::new(
                        "ERR_DANGEROUS_PATH",
                        "Pasta de origem inválida",
                        "A pasta de origem contém a própria pasta de destino no AppData.",
                    ));
                }
                let scan = copy_directory_verified(
                    src,
                    &profile_save,
                    true,
                    &format!("copiar o save do perfil \"{}\" para o AppData", name),
                )?;
                copied_files = scan.file_count;
                copied_bytes = scan.total_bytes;
            }

            let now = Utc::now().to_rfc3339();
            let disable_true_keys = input.get("disableTrueKeys").and_then(|v| v.as_bool());
            let disable_achievements = input.get("disableAchievements").and_then(|v| v.as_bool());
            let playtime_seconds = input
                .get("playtimeSeconds")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let playtime_sessions = input
                .get("playtimeSessions")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let last_session_seconds = input
                .get("lastSessionSeconds")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let profile = ProfileMeta {
                id: id.clone(),
                name: name.to_string(),
                description,
                color,
                source_mode: source_mode.to_string(),
                original_source_dir: resolved_source.as_ref().map(|p| p.to_string_lossy().to_string()),
                created_at: now.clone(),
                updated_at: now,
                last_used_at: None,
                disable_true_keys,
                disable_achievements,
                playtime_seconds,
                playtime_sessions,
                last_session_seconds,
                mods: Default::default(),
            };
            self.store.save_profile_meta(&profile)?;
            if cfg.selected_profile_id.is_none() {
                cfg.selected_profile_id = Some(id.clone());
                self.store.save_config(&cfg)?;
            }
            Ok((profile, copied_files, copied_bytes))
        })();

        match create_res {
            Ok((profile, copied_files, copied_bytes)) => {
                self.logger.info(
                    "PROFILE_CREATED",
                    &format!("Perfil \"{}\" criado no AppData.", profile.name),
                    Some(json!({
                        "profileId": profile.id,
                        "copiedFiles": copied_files,
                        "copiedBytes": copied_bytes
                    })),
                );
                Ok(json!({
                    "profile": profile,
                    "copiedFiles": copied_files,
                    "copiedBytes": copied_bytes,
                    "formattedSize": format_bytes(copied_bytes)
                }))
            }
            Err(err) => {
                let _ = fs::remove_dir_all(&profile_root);
                self.logger.error("PROFILE_CREATE_FAILED", &err.payload.message, Some(err.to_response_json()));
                Err(err)
            }
        }
    }

    pub fn update_profile(&self, profile_id: &str, input: &Value) -> Result<ProfileMeta, AppError> {
        let mut profile = self.store.require_profile(profile_id)?;
        if let Some(name) = input.get("name").and_then(|v| v.as_str()) {
            let clean = name.trim();
            if clean.is_empty() || clean.len() > 60 {
                return Err(AppError::new(
                    "ERR_INVALID_PROFILE_NAME",
                    "Nome do perfil inválido",
                    "O nome deve ter entre 1 e 60 caracteres.",
                ));
            }
            let all = self.store.list_profiles_raw()?;
            if let Some(dup) = all.iter().find(|p| p.id != profile_id && p.name.to_lowercase() == clean.to_lowercase()) {
                return Err(AppError::new(
                    "ERR_DUPLICATE_PROFILE",
                    "Nome já utilizado",
                    format!("Outro perfil já se chama \"{}\".", dup.name),
                ));
            }
            profile.name = clean.to_string();
        }
        if let Some(desc) = input.get("description").and_then(|v| v.as_str()) {
            profile.description = desc.trim().to_string();
        }
        if let Some(col) = input.get("color").and_then(|v| v.as_str()) {
            if !col.trim().is_empty() {
                profile.color = col.trim().to_string();
            }
        }
        let mut touched_true_keys: Option<bool> = None;
        if let Some(dtk_val) = input.get("disableTrueKeys") {
            if dtk_val.is_null() {
                profile.disable_true_keys = None;
            } else if let Some(b) = dtk_val.as_bool() {
                profile.disable_true_keys = Some(b);
                touched_true_keys = Some(b);
            }
        }
        let mut touched_achievements: Option<bool> = None;
        if let Some(dach_val) = input.get("disableAchievements") {
            if dach_val.is_null() {
                profile.disable_achievements = None;
            } else if let Some(b) = dach_val.as_bool() {
                profile.disable_achievements = Some(b);
                touched_achievements = Some(b);
            }
        }
        if let Some(pt_secs) = input.get("playtimeSeconds").and_then(|v| v.as_u64()) {
            profile.playtime_seconds = pt_secs;
            let mut tracker = self.playtime_tracker.lock().unwrap_or_else(|e| e.into_inner());
            if tracker.tracking_profile_id.as_deref() == Some(profile_id) {
                tracker.last_flushed_at = Some(Instant::now());
            }
        }
        profile.updated_at = Utc::now().to_rfc3339();
        self.store.save_profile_meta(&profile)?;
        if touched_true_keys.is_some() || touched_achievements.is_some() {
            let mut cfg = self.store.get_config();
            if !cfg.launchers.is_empty() {
                Self::sync_selected_launcher_to_top_level(&mut cfg);
            }
            if cfg.selected_profile_id.as_deref() == Some(profile_id) {
                if let Some(disable_tk) = touched_true_keys {
                    let _ = self.apply_truekeys_preference(&cfg, disable_tk, false, false);
                }
                if let Some(disable_ach) = touched_achievements {
                    let _ = self.apply_achievements_preference(&cfg, disable_ach, false, false);
                }
            }
        }
        self.logger.info("PROFILE_UPDATED", &format!("Perfil \"{}\" atualizado.", profile.name), None);
        Ok(profile)
    }

    pub fn duplicate_profile(&self, profile_id: &str, new_name: Option<&str>) -> Result<Value, AppError> {
        let src = self.store.require_profile(profile_id)?;
        let src_save = self.store.get_profile_save_dir(profile_id);
        let name = new_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("{} (Cópia)", src.name));
        let desc = if src.description.is_empty() {
            format!("Clonado de {}", src.name)
        } else {
            format!("Cópia de {} — {}", src.name, src.description)
        };
        let res = self.create_profile(&json!({
            "name": name,
            "description": desc,
            "sourceMode": "import",
            "sourceDir": src_save.to_string_lossy(),
            "disableTrueKeys": src.disable_true_keys,
            "disableAchievements": src.disable_achievements,
            "playtimeSeconds": src.playtime_seconds,
            "playtimeSessions": src.playtime_sessions,
            "lastSessionSeconds": src.last_session_seconds
        }))?;
        if let Some(new_id) = res.get("profile").and_then(|p| p.get("id")).and_then(|v| v.as_str()) {
            let src_ach = self.store.get_profile_achievements_dir(profile_id);
            if src_ach.is_dir() {
                let dst_ach = self.store.get_profile_achievements_dir(new_id);
                let _ = copy_missing_recursive(&src_ach, &dst_ach);
            }
        }
        Ok(res)
    }

    pub fn export_profile_zip(&self, profile_id: &str, dest_zip_path: &str) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dest_trimmed = dest_zip_path.trim();
        if dest_trimmed.is_empty() {
            return Err(AppError::new(
                "ERR_INVALID_DEST_PATH",
                "Caminho de destino inválido",
                "Informe onde salvar o arquivo .zip do perfil.",
            ));
        }

        let profile = self.store.require_profile(profile_id)?;
        let profile_save = self.store.get_profile_save_dir(&profile.id);
        let profile_ach = self.store.get_profile_achievements_dir(&profile.id);
        let mut cfg = self.store.get_config();
        if !cfg.launchers.is_empty() {
            Self::sync_selected_launcher_to_top_level(&mut cfg);
        }

        let staging_dir = self.store.data_dir.join(format!(
            ".tmp-export-{}-{}",
            slugify(&profile.name),
            random_hex(6)
        ));

        let result: Result<Value, AppError> = (|| {
            let staging_save = staging_dir.join("save");
            fs::create_dir_all(&staging_save).map_err(|e| {
                AppError::from_io(e, "criar pasta temporária de exportação", Some(&staging_save.to_string_lossy()))
            })?;

            let mut save_files = 0usize;
            let mut save_bytes = 0u64;
            if profile_save.is_dir() {
                let scan = copy_directory_verified(
                    &profile_save,
                    &staging_save,
                    true,
                    &format!("preparar save de \"{}\" para exportação", profile.name),
                )?;
                save_files = scan.file_count;
                save_bytes = scan.total_bytes;
            }

            let raw_profiles = self.store.list_profiles_raw()?;
            let game_status = self.inspect_game_save_status(&cfg, &raw_profiles)?;
            let linked_id = game_status.get("linkedProfileId").and_then(|v| v.as_str());
            let status_type = game_status.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let is_active = linked_id == Some(profile.id.as_str())
                || (status_type != "junction" && cfg.active_profile_id.as_deref() == Some(profile.id.as_str()));

            let mut ach_src: Option<PathBuf> = if profile_ach.is_dir() {
                Some(profile_ach.clone())
            } else {
                None
            };
            if is_active
                && !ach_src
                    .as_ref()
                    .is_some_and(|d| has_achievements_progress(d))
            {
                if let Some(live) = live_achievements_dir(&cfg.launcher_dir, &cfg.game_save_dir) {
                    ach_src = Some(live);
                }
            }
            // A pasta `mods` tem mais que o progresso: dela sai só a do Local Achievements.
            let from_mods = ach_src.is_some() && ach_src == resolve_achievements_mods_dir(&cfg.launcher_dir);

            let mut ach_files_copied = 0usize;
            let mut ach_unlocked = 0usize;
            let mut ach_total = ACHIEVEMENTS_TOTAL;
            if let Some(ref src_ach) = ach_src {
                let staging_ach = staging_dir.join("achievements");
                ach_files_copied = if from_mods {
                    copy_achievements_for_share(
                        &src_ach.join(local_achievements::HOME),
                        &staging_ach.join(local_achievements::HOME),
                    )?
                } else {
                    copy_achievements_for_share(src_ach, &staging_ach)?
                };
                if ach_files_copied == 0 {
                    let _ = fs::remove_dir_all(&staging_ach);
                } else {
                    let (u, t) = count_achievements_progress(&staging_ach);
                    ach_unlocked = u;
                    ach_total = t;
                }
            }

            let manifest = json!({
                "format": "gtavi-saveswitcher-profile",
                "version": 1,
                "exportedAt": Utc::now().to_rfc3339(),
                "appVersion": env!("CARGO_PKG_VERSION"),
                "profile": {
                    "name": profile.name,
                    "description": profile.description,
                    "color": profile.color,
                    "disableTrueKeys": profile.disable_true_keys,
                    "disableAchievements": profile.disable_achievements,
                    "playtimeSeconds": profile.playtime_seconds,
                    "playtimeSessions": profile.playtime_sessions,
                    "lastSessionSeconds": profile.last_session_seconds
                },
                "saveFileCount": save_files,
                "saveTotalBytes": save_bytes,
                "includesAchievements": ach_files_copied > 0,
                "achievementsUnlocked": ach_unlocked,
                "achievementsTotal": ach_total
            });
            write_json_atomic(&staging_dir.join("profile.json"), &manifest)?;

            let final_zip = create_zip_from_dir(&staging_dir, Path::new(dest_trimmed))?;
            let zip_size = fs::metadata(&final_zip).map(|m| m.len()).unwrap_or(0);
            let final_zip_str = final_zip.to_string_lossy().to_string();

            self.logger.info(
                "PROFILE_EXPORTED",
                &format!("Perfil \"{}\" exportado em .zip.", profile.name),
                Some(json!({
                    "profileId": profile.id,
                    "zipPath": final_zip_str,
                    "zipSizeBytes": zip_size,
                    "saveFiles": save_files,
                    "includesAchievements": ach_files_copied > 0
                })),
            );

            Ok(json!({
                "zipPath": final_zip_str,
                "zipSizeBytes": zip_size,
                "formattedZipSize": format_bytes(zip_size),
                "profileId": profile.id,
                "profileName": profile.name,
                "saveFiles": save_files,
                "includesAchievements": ach_files_copied > 0,
                "achievementsUnlocked": ach_unlocked,
                "achievementsTotal": ach_total
            }))
        })();

        let _ = fs::remove_dir_all(&staging_dir);
        result
    }

    pub fn import_profile_zip(&self, zip_path_raw: &str, input: &Value) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let trimmed = zip_path_raw.trim();
        if trimmed.is_empty() {
            return Err(AppError::new(
                "ERR_ZIP_NOT_FOUND",
                "Arquivo .zip não informado",
                "Selecione um arquivo .zip válido para importar.",
            ));
        }
        let zip_path = resolve_path(trimmed);
        if !zip_path.is_file() {
            return Err(AppError::new(
                "ERR_ZIP_NOT_FOUND",
                "Arquivo .zip não encontrado",
                format!("O arquivo \"{}\" não existe.", zip_path.to_string_lossy()),
            )
            .with_status(404));
        }

        let staging_dir = self
            .store
            .data_dir
            .join(format!(".tmp-import-{}", random_hex(8)));
        let mut created_profile_root: Option<PathBuf> = None;

        let result: Result<Value, AppError> = (|| {
            extract_zip_safe(&zip_path, &staging_dir)?;

            // Desembrulha pasta raiz única se existir profile.json dentro dela
            let mut content_root = staging_dir.clone();
            if !content_root.join("profile.json").is_file() {
                let top_entries: Vec<PathBuf> = fs::read_dir(&content_root)
                    .ok()
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .map(|n| !n.to_string_lossy().starts_with("__MACOSX"))
                            .unwrap_or(true)
                    })
                    .collect();
                if top_entries.len() == 1 && top_entries[0].is_dir() && top_entries[0].join("profile.json").is_file() {
                    content_root = top_entries[0].clone();
                }
            }

            let manifest_path = content_root.join("profile.json");
            let manifest: Option<Value> = if manifest_path.is_file() {
                fs::read_to_string(&manifest_path)
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
            } else {
                None
            };
            let is_package = manifest
                .as_ref()
                .and_then(|m| m.get("format").and_then(|v| v.as_str()))
                == Some("gtavi-saveswitcher-profile")
                && manifest.as_ref().and_then(|m| m.get("profile")).is_some();

            let zip_stem = zip_path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Perfil Importado".into());
            let fallback_base = zip_stem
                .strip_suffix("-gtavi-profile")
                .unwrap_or(&zip_stem)
                .trim()
                .to_string();
            let fallback_name = if fallback_base.is_empty() {
                "Perfil Importado".to_string()
            } else {
                fallback_base
            };

            let raw_name = input
                .get("name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .or_else(|| {
                    if is_package {
                        manifest
                            .as_ref()
                            .and_then(|m| m.get("profile"))
                            .and_then(|p| p.get("name"))
                            .and_then(|v| v.as_str())
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(String::from)
                    } else {
                        None
                    }
                })
                .unwrap_or(fallback_name);

            let desired_name: String = raw_name.chars().take(60).collect();
            let desired_name = if desired_name.trim().is_empty() {
                "Perfil Importado".to_string()
            } else {
                desired_name.trim().to_string()
            };

            let existing = self.store.list_profiles_raw()?;
            let mut final_name = desired_name.clone();
            if existing
                .iter()
                .any(|p| p.name.to_lowercase() == final_name.to_lowercase())
            {
                let mut idx = 1usize;
                loop {
                    let suffix = if idx == 1 {
                        " (Importado)".to_string()
                    } else {
                        format!(" (Importado {})", idx)
                    };
                    let max_base = 60usize.saturating_sub(suffix.chars().count()).max(1);
                    let base_cut: String = desired_name.chars().take(max_base).collect();
                    let cand = format!("{}{}", base_cut.trim(), suffix);
                    if !existing
                        .iter()
                        .any(|p| p.name.to_lowercase() == cand.to_lowercase())
                    {
                        final_name = cand;
                        break;
                    }
                    idx += 1;
                }
            }

            let (save_src, ach_src) = if is_package {
                let s = content_root.join("save");
                let a = content_root.join("achievements");
                (
                    if s.is_dir() { Some(s) } else { None },
                    if a.is_dir() { Some(a) } else { None },
                )
            } else {
                let top_entries: Vec<PathBuf> = fs::read_dir(&content_root)
                    .ok()
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .map(|n| !n.to_string_lossy().starts_with("__MACOSX"))
                            .unwrap_or(true)
                    })
                    .collect();
                let unwrapped = if top_entries.len() == 1
                    && top_entries[0].is_dir()
                    && top_entries[0]
                        .file_name()
                        .map(|n| n.to_string_lossy() != "0009000000000001")
                        .unwrap_or(true)
                {
                    top_entries[0].clone()
                } else {
                    content_root.clone()
                };
                let (smart_save, _) = Self::resolve_smart_save_root(&unwrapped);
                let loose_ach = unwrapped.join("achievements");
                (
                    Some(smart_save),
                    if loose_ach.is_dir() { Some(loose_ach) } else { None },
                )
            };

            let id = format!("{}-{}", slugify(&final_name), random_hex(6));
            let profile_root = self.store.get_profile_root(&id);
            let profile_save = self.store.get_profile_save_dir(&id);
            created_profile_root = Some(profile_root.clone());

            fs::create_dir_all(&profile_save).map_err(|e| {
                AppError::from_io(e, "criar pasta do perfil importado", Some(&profile_save.to_string_lossy()))
            })?;

            let mut copied_files = 0usize;
            let mut copied_bytes = 0u64;
            if let Some(ref sdir) = save_src {
                if sdir.is_dir() {
                    let scan = copy_directory_verified(
                        sdir,
                        &profile_save,
                        true,
                        &format!("importar save do pacote \"{}\"", final_name),
                    )?;
                    copied_files = scan.file_count;
                    copied_bytes = scan.total_bytes;
                }
            }

            let mut imported_ach_files = 0usize;
            let mut ach_unlocked = 0usize;
            let mut ach_total = ACHIEVEMENTS_TOTAL;
            if let Some(ref adir) = ach_src {
                if adir.is_dir() {
                    let dst_ach = self.store.get_profile_achievements_dir(&id);
                    imported_ach_files = copy_achievements_for_share(adir, &dst_ach)?;
                    if imported_ach_files > 0 {
                        let (u, t) = count_achievements_progress(&dst_ach);
                        ach_unlocked = u;
                        ach_total = t;
                    }
                }
            }

            let now = Utc::now().to_rfc3339();
            let pkg_profile = manifest.as_ref().and_then(|m| m.get("profile"));
            let description = if is_package {
                pkg_profile
                    .and_then(|p| p.get("description"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string()
            } else {
                format!(
                    "Importado de {}",
                    zip_path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "arquivo .zip".into())
                )
            };
            let color = if is_package {
                pkg_profile
                    .and_then(|p| p.get("color"))
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(PROFILE_COLORS[existing.len() % PROFILE_COLORS.len()])
                    .to_string()
            } else {
                PROFILE_COLORS[existing.len() % PROFILE_COLORS.len()].to_string()
            };
            let disable_true_keys = if is_package {
                pkg_profile.and_then(|p| p.get("disableTrueKeys")).and_then(|v| v.as_bool())
            } else {
                None
            };
            let disable_achievements = if is_package {
                pkg_profile
                    .and_then(|p| p.get("disableAchievements"))
                    .and_then(|v| v.as_bool())
            } else {
                None
            };

            let playtime_seconds = if is_package {
                pkg_profile.and_then(|p| p.get("playtimeSeconds")).and_then(|v| v.as_u64()).unwrap_or(0)
            } else {
                0
            };
            let playtime_sessions = if is_package {
                pkg_profile.and_then(|p| p.get("playtimeSessions")).and_then(|v| v.as_u64()).unwrap_or(0) as u32
            } else {
                0
            };
            let last_session_seconds = if is_package {
                pkg_profile.and_then(|p| p.get("lastSessionSeconds")).and_then(|v| v.as_u64()).unwrap_or(0)
            } else {
                0
            };

            let profile = ProfileMeta {
                id: id.clone(),
                name: final_name.clone(),
                description,
                color,
                source_mode: "import_zip".into(),
                original_source_dir: Some(zip_path.to_string_lossy().to_string()),
                created_at: now.clone(),
                updated_at: now,
                last_used_at: None,
                disable_true_keys,
                disable_achievements,
                playtime_seconds,
                playtime_sessions,
                last_session_seconds,
                mods: Default::default(),
            };
            self.store.save_profile_meta(&profile)?;
            let mut cfg = self.store.get_config();
            cfg.selected_profile_id = Some(id.clone());
            self.store.save_config(&cfg)?;
            created_profile_root = None;

            self.logger.info(
                "PROFILE_IMPORTED",
                &format!("Perfil \"{}\" importado de .zip.", final_name),
                Some(json!({
                    "profileId": id,
                    "zipPath": zip_path.to_string_lossy(),
                    "fileCount": copied_files,
                    "importedAchievements": imported_ach_files > 0,
                    "achievementsUnlocked": ach_unlocked
                })),
            );

            Ok(json!({
                "profile": profile,
                "copiedFiles": copied_files,
                "copiedBytes": copied_bytes,
                "formattedSize": format_bytes(copied_bytes),
                "importedAchievements": imported_ach_files > 0,
                "achievementsUnlocked": ach_unlocked,
                "achievementsTotal": ach_total,
                "fromPackage": is_package
            }))
        })();

        if let Some(partial) = created_profile_root {
            let _ = fs::remove_dir_all(&partial);
        }
        let _ = fs::remove_dir_all(&staging_dir);
        result
    }

    pub fn delete_profile(&self, profile_id: &str) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let profile = self.store.require_profile(profile_id)?;
        let profile_root = self.store.get_profile_root(profile_id);
        let profile_save = self.store.get_profile_save_dir(profile_id);
        let mut cfg = self.store.get_config();

        check_directory_unlocked(&profile_save)?;

        let mut safety_backup: Option<BackupMeta> = None;
        if scan_directory(&profile_save, true)?.file_count > 0 {
            safety_backup = Some(self.create_backup_internal(
                &profile_save,
                "PRE_DELETE",
                Some(profile.id.clone()),
                &profile.name,
                true,
                Some(&format!("Backup automático antes de excluir o perfil \"{}\"", profile.name)),
            )?);
        }

        let mut save_dirs_to_check: Vec<String> = Vec::new();
        if !cfg.game_save_dir.trim().is_empty() {
            save_dirs_to_check.push(cfg.game_save_dir.clone());
        }
        for l in &cfg.launchers {
            if !l.game_save_dir.trim().is_empty()
                && !save_dirs_to_check
                    .iter()
                    .any(|d| normalize_win_path(d) == normalize_win_path(&l.game_save_dir))
            {
                save_dirs_to_check.push(l.game_save_dir.clone());
            }
        }

        let profile_ach = self.store.get_profile_achievements_dir(profile_id);
        for dir_str in save_dirs_to_check {
            let game_path = Path::new(&dir_str);
            let info = inspect_path(game_path)?;
            if info.kind == "junction" {
                if let Some(ref target) = info.target {
                    if normalize_win_path(target) == normalize_win_path(&profile_save.to_string_lossy()) {
                        remove_junction_only(game_path)?;
                    }
                }
            }
            if let Some(ach_path) = resolve_game_achievements_dir(&dir_str) {
                if let Ok(ach_info) = inspect_path(&ach_path) {
                    if ach_info.kind == "junction" {
                        if let Some(ref target) = ach_info.target {
                            if normalize_win_path(target) == normalize_win_path(&profile_ach.to_string_lossy()) {
                                let _ = remove_junction_only(&ach_path);
                            }
                        }
                    }
                }
            }
        }

        if let Some(merit_ach_path) = resolve_meritline_achievements_dir() {
            if let Ok(ach_info) = inspect_path(&merit_ach_path) {
                if ach_info.kind == "junction" {
                    if let Some(ref target) = ach_info.target {
                        if normalize_win_path(target) == normalize_win_path(&profile_ach.to_string_lossy()) {
                            let _ = remove_junction_only(&merit_ach_path);
                        }
                    }
                }
            }
        }

        let mut launcher_dirs: Vec<String> = cfg.launchers.iter().map(|l| l.launcher_dir.clone()).collect();
        launcher_dirs.push(cfg.launcher_dir.clone());
        for dir in launcher_dirs {
            if let Some(mods_dir) = resolve_achievements_mods_dir(&dir) {
                local_achievements::detach(&mods_dir, &profile_ach)?;
            }
        }

        remove_real_directory(&profile_root)?;

        if cfg.active_profile_id.as_deref() == Some(profile_id) {
            cfg.active_profile_id = None;
            cfg.active_session = None;
        }
        for l in &mut cfg.launchers {
            if l.active_profile_id.as_deref() == Some(profile_id) {
                l.active_profile_id = None;
                l.active_session = None;
            }
        }
        if cfg.selected_profile_id.as_deref() == Some(profile_id) {
            let rem = self.store.list_profiles_raw()?;
            cfg.selected_profile_id = rem.first().map(|p| p.id.clone());
        }
        self.store.save_config(&cfg)?;

        self.logger.info("PROFILE_DELETED", &format!("Perfil \"{}\" excluído.", profile.name), None);
        Ok(json!({
            "deletedProfile": profile,
            "safetyBackup": safety_backup
        }))
    }

    fn create_backup_internal(
        &self,
        source_dir: &Path,
        reason: &str,
        profile_id: Option<String>,
        profile_name: &str,
        manual: bool,
        custom_note: Option<&str>,
    ) -> Result<BackupMeta, AppError> {
        if !source_dir.exists() {
            return Err(AppError::new(
                "ERR_PATH_NOT_FOUND",
                "Pasta para backup não encontrada",
                format!("Não foi possível fazer backup porque \"{}\" não existe.", source_dir.to_string_lossy()),
            ));
        }
        let scan = scan_directory(source_dir, true)?;
        let now = Utc::now();
        let stamp = now.format("%Y-%m-%d_%H-%M-%S").to_string();
        let id = format!(
            "{}_{}_{}_{}",
            stamp,
            reason.to_lowercase(),
            slugify(profile_name),
            random_hex(4)
        );
        let root = self.store.get_backup_root(&id);
        let save_dir = self.store.get_backup_save_dir(&id);

        let res: Result<BackupMeta, AppError> = (|| {
            fs::create_dir_all(&save_dir).map_err(|e| {
                AppError::from_io(e, "criar pasta de backup", Some(&save_dir.to_string_lossy()))
            })?;
            if scan.file_count > 0 {
                copy_directory_verified(
                    source_dir,
                    &save_dir,
                    true,
                    &format!("criar backup ({}) de \"{}\"", reason, profile_name),
                )?;
            }
            let note = custom_note
                .map(String::from)
                .unwrap_or_else(|| describe_backup_reason(reason, profile_name));
            let meta = BackupMeta {
                id: id.clone(),
                created_at: now.to_rfc3339(),
                reason: reason.to_string(),
                manual,
                profile_id,
                profile_name: profile_name.to_string(),
                note,
                source_dir: source_dir.to_string_lossy().to_string(),
                file_count: scan.file_count,
                total_bytes: scan.total_bytes,
                latest_file_mtime_iso: scan.latest_mtime_iso,
            };
            write_json_atomic(&self.store.get_backup_meta_path(&id), &meta)?;
            if !manual {
                self.prune_auto_backups();
            }
            Ok(meta)
        })();

        match res {
            Ok(meta) => {
                self.logger.info("BACKUP_CREATED", &format!("Backup criado: {}", meta.note), None);
                Ok(meta)
            }
            Err(err) => {
                let _ = fs::remove_dir_all(&root);
                Err(err)
            }
        }
    }

    fn prune_auto_backups(&self) {
        let cfg = self.store.get_config();
        let keep = cfg.max_auto_backups.max(3);
        if let Ok(all) = self.store.list_backups_raw() {
            let autos: Vec<BackupMeta> = all.into_iter().filter(|b| !b.manual).collect();
            if autos.len() > keep {
                for old in &autos[keep..] {
                    let _ = remove_real_directory(&self.store.get_backup_root(&old.id));
                }
            }
        }
    }

    pub fn create_manual_backup(&self, input: &Value) -> Result<BackupMeta, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = self.store.get_config();
        let target = input.get("target").and_then(|v| v.as_str()).unwrap_or("profile");
        let note = input.get("note").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty());

        if target == "game_dir" {
            if cfg.game_save_dir.trim().is_empty() || !Path::new(&cfg.game_save_dir).exists() {
                return Err(AppError::new(
                    "ERR_PATH_NOT_FOUND",
                    "Pasta do save do jogo indisponível",
                    "A pasta de save do jogo não está configurada ou não existe ainda.",
                ));
            }
            return self.create_backup_internal(
                Path::new(&cfg.game_save_dir),
                "MANUAL",
                cfg.active_profile_id,
                "Pasta Atual do Jogo",
                true,
                note.or(Some("Backup manual da pasta atual do jogo")),
            );
        }

        let pid = input
            .get("profileId")
            .and_then(|v| v.as_str())
            .map(String::from)
            .or(cfg.selected_profile_id)
            .unwrap_or_default();
        let profile = self.store.require_profile(&pid)?;
        let save_dir = self.store.get_profile_save_dir(&profile.id);
        let default_note = format!("Backup manual do perfil \"{}\"", profile.name);
        self.create_backup_internal(
            &save_dir,
            "MANUAL",
            Some(profile.id),
            &profile.name,
            true,
            note.or(Some(&default_note)),
        )
    }

    pub fn restore_backup(&self, backup_id: &str, input: &Value) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let backup = self.store.require_backup(backup_id)?;
        let backup_save = self.store.get_backup_save_dir(backup_id);
        if !backup_save.exists() {
            return Err(AppError::new(
                "ERR_BACKUP_CORRUPT",
                "Arquivos do backup ausentes",
                format!("A pasta de arquivos do backup \"{}\" não foi encontrada.", backup_id),
            ));
        }

        let target_mode = input
            .get("targetMode")
            .and_then(|v| v.as_str())
            .unwrap_or("original_profile");

        match target_mode {
            "new_profile" => {
                let name = input
                    .get("newProfileName")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .unwrap_or_else(|| format!("Restaurado - {}", backup.profile_name));
                let id = format!("{}-{}", slugify(&name), random_hex(6));
                let dest = self.store.get_profile_save_dir(&id);
                copy_directory_verified(&backup_save, &dest, true, &format!("restaurar backup como \"{}\"", name))?;
                let now = Utc::now().to_rfc3339();
                let profile = ProfileMeta {
                    id: id.clone(),
                    name: name.clone(),
                    description: format!("Restaurado do backup {}", backup.id),
                    color: PROFILE_COLORS[0].into(),
                    source_mode: "backup_restore".into(),
                    original_source_dir: Some(backup_save.to_string_lossy().to_string()),
                    created_at: now.clone(),
                    updated_at: now,
                    last_used_at: None,
                    disable_true_keys: None,
                    disable_achievements: None,
                    playtime_seconds: 0,
                    playtime_sessions: 0,
                    last_session_seconds: 0,
                    mods: Default::default(),
                };
                self.store.save_profile_meta(&profile)?;
                self.logger.info("BACKUP_RESTORED_NEW_PROFILE", &format!("Backup restaurado como \"{}\".", name), None);
                Ok(json!({ "mode": "new_profile", "profile": profile }))
            }
            "original_profile" => {
                let pid = backup.profile_id.as_deref().unwrap_or("");
                let profile = self.store.require_profile(pid)?;
                let dest = self.store.get_profile_save_dir(&profile.id);
                check_directory_unlocked(&dest)?;

                let mut safety: Option<BackupMeta> = None;
                if scan_directory(&dest, true)?.file_count > 0 {
                    safety = Some(self.create_backup_internal(
                        &dest,
                        "PRE_RESTORE",
                        Some(profile.id.clone()),
                        &profile.name,
                        true,
                        Some(&format!("Backup de segurança de \"{}\" antes de restaurar {}", profile.name, backup.id)),
                    )?);
                }

                self.replace_directory_with_rollback(
                    &backup_save,
                    &dest,
                    &format!("restaurar backup para \"{}\"", profile.name),
                    None,
                )?;
                self.logger.info("BACKUP_RESTORED_PROFILE", &format!("Backup {} restaurado para \"{}\".", backup_id, profile.name), None);
                Ok(json!({ "mode": "original_profile", "profile": profile, "safetyBackup": safety }))
            }
            "game_dir" => {
                let cfg = self.store.get_config();
                let game_dir = assert_safe_game_save_path(&cfg.game_save_dir, &self.store.data_dir)?;
                let info = inspect_path(Path::new(&game_dir))?;
                let actual_target = if info.kind == "junction" {
                    info.target.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(&game_dir))
                } else {
                    PathBuf::from(&game_dir)
                };
                check_directory_unlocked(&actual_target)?;

                let mut safety: Option<BackupMeta> = None;
                if actual_target.exists() && scan_directory(&actual_target, true)?.file_count > 0 {
                    safety = Some(self.create_backup_internal(
                        &actual_target,
                        "PRE_RESTORE",
                        cfg.active_profile_id,
                        "Pasta do Jogo",
                        true,
                        Some(&format!("Backup da pasta do jogo antes de restaurar {}", backup.id)),
                    )?);
                }
                self.replace_directory_with_rollback(
                    &backup_save,
                    &actual_target,
                    "restaurar backup diretamente na pasta do jogo",
                    None,
                )?;
                self.logger.info("BACKUP_RESTORED_GAME_DIR", &format!("Backup {} restaurado na pasta do jogo.", backup_id), None);
                Ok(json!({ "mode": "game_dir", "safetyBackup": safety }))
            }
            other => Err(AppError::new(
                "ERR_INVALID_RESTORE_MODE",
                "Destino de restauração inválido",
                format!("Modo desconhecido: \"{}\".", other),
            )),
        }
    }

    pub fn delete_backup(&self, backup_id: &str) -> Result<BackupMeta, AppError> {
        let backup = self.store.require_backup(backup_id)?;
        remove_real_directory(&self.store.get_backup_root(backup_id))?;
        self.logger.info("BACKUP_DELETED", &format!("Backup {} removido.", backup_id), None);
        Ok(backup)
    }

    fn replace_directory_with_rollback(
        &self,
        source_dir: &Path,
        target_dir: &Path,
        context: &str,
        marker_data: Option<&Value>,
    ) -> Result<(), AppError> {
        let parent = target_dir.parent().unwrap_or_else(|| Path::new("."));
        let base = target_dir
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "save".into());
        let stamp = format!("{}_{}", std::process::id(), Utc::now().timestamp_millis());
        let staging = parent.join(format!("{}.__staging_{}", base, stamp));
        let rollback = parent.join(format!("{}.__rollback_{}", base, stamp));

        fs::create_dir_all(parent)
            .map_err(|e| AppError::from_io(e, context, Some(&parent.to_string_lossy())))?;

        if let Err(err) = (|| -> Result<(), AppError> {
            fs::create_dir_all(&staging)
                .map_err(|e| AppError::from_io(e, context, Some(&staging.to_string_lossy())))?;
            copy_directory_verified(source_dir, &staging, true, context)?;
            if let Some(m) = marker_data {
                write_json_atomic(&staging.join(INTERNAL_MARKER_FILE), m)?;
            }
            Ok(())
        })() {
            let _ = fs::remove_dir_all(&staging);
            return Err(err);
        }

        let target_exists = inspect_path(target_dir)?.exists;
        let mut moved_old = false;

        if target_exists {
            if let Err(e) = fs::rename(target_dir, &rollback) {
                let _ = fs::remove_dir_all(&staging);
                return Err(AppError::from_io(e, context, Some(&target_dir.to_string_lossy()))
                    .with_rollback("NONE_NEEDED"));
            }
            moved_old = true;
        }

        if let Err(e) = fs::rename(&staging, target_dir) {
            let mut rb_status = "NONE_NEEDED".to_string();
            if moved_old && rollback.exists() && !target_dir.exists() {
                match fs::rename(&rollback, target_dir) {
                    Ok(_) => rb_status = "RESTORED".into(),
                    Err(rb_err) => {
                        rb_status = format!("FAILED_ROLLBACK_AT:{}", rollback.to_string_lossy());
                        self.logger.error("ROLLBACK_FAILED", &rb_err.to_string(), None);
                    }
                }
            }
            let _ = fs::remove_dir_all(&staging);
            let mut app_err = AppError::from_io(e, context, Some(&target_dir.to_string_lossy()))
                .with_rollback(rb_status.clone());
            if rb_status == "RESTORED" {
                app_err.payload.message.push_str(
                    " Felizmente o rollback automático restaurou sua pasta original intacta.",
                );
            }
            return Err(app_err);
        }

        if moved_old && rollback.exists() {
            let _ = fs::remove_dir_all(&rollback);
        }
        Ok(())
    }

    fn build_confirmation_options(last_profile: Option<&ProfileMeta>, target: &ProfileMeta) -> Value {
        let mut opts = Vec::new();
        if let Some(lp) = last_profile {
            opts.push(json!({
                "id": "sync_to_last_profile",
                "label": format!("Salvar progresso atual no perfil \"{}\" (Recomendado)", lp.name),
                "description": format!("Faz backup do estado antigo de \"{}\", grava os arquivos mais recentes da pasta do jogo nele, e então ativa \"{}\".", lp.name, target.name),
                "recommended": true
            }));
        }
        opts.push(json!({
            "id": "import_as_new_profile",
            "label": "Salvar pasta atual do jogo como um NOVO perfil",
            "description": format!("Cria um novo perfil no AppData com os arquivos atuais da pasta do jogo e depois ativa \"{}\".", target.name),
            "recommended": last_profile.is_none()
        }));
        opts.push(json!({
            "id": "backup_and_replace",
            "label": "Apenas fazer backup da pasta atual e substituir",
            "description": format!("Cria um backup completo na aba Backups (nada é perdido) e carrega \"{}\" sem alterar o perfil anterior.", target.name),
            "recommended": false
        }));
        Value::Array(opts)
    }

    fn analyze_preflight(&self, target_profile: &ProfileMeta) -> Result<Option<Value>, AppError> {
        let cfg = self.store.get_config();
        let game_dir = assert_safe_game_save_path(&cfg.game_save_dir, &self.store.data_dir)?;
        let game_path = Path::new(&game_dir);
        let info = inspect_path(game_path)?;

        if info.kind == "file" {
            return Err(AppError::new(
                "ERR_GAME_PATH_IS_FILE",
                "O caminho de save aponta para um arquivo",
                format!("\"{}\" é um arquivo, não uma pasta.", game_dir),
            ));
        }

        let last_profile = cfg
            .active_profile_id
            .as_deref()
            .and_then(|id| self.store.get_profile_raw(id));

        if cfg.switch_mode == "junction" {
            if info.kind == "directory" {
                let scan = scan_directory(game_path, true)?;
                if scan.file_count > 0 {
                    let is_replaced = cfg
                        .active_session
                        .as_ref()
                        .map(|s| s.mode == "junction")
                        .unwrap_or(false);
                    return Ok(Some(json!({
                        "reason": if is_replaced { "GAME_REPLACED_JUNCTION" } else { "REAL_DIR_IN_JUNCTION_MODE" },
                        "title": if is_replaced {
                            "O jogo substituiu o Link Simbólico por uma pasta real!"
                        } else {
                            "Pasta real com saves encontrada antes de ativar o Link Simbólico"
                        },
                        "description": if is_replaced {
                            format!("Detectamos que a pasta de saves voltou a ser uma pasta comum com {} arquivo(s) ({}). Escolha o que fazer com esses arquivos antes de religar o Junction para \"{}\":", scan.file_count, format_bytes(scan.total_bytes), target_profile.name)
                        } else {
                            format!("A pasta de saves do jogo já contém {} arquivo(s) ({}). Como vamos transformá-la em um Link Simbólico (Junction) apontando para \"{}\", escolha como preservar esses arquivos atuais:", scan.file_count, format_bytes(scan.total_bytes), target_profile.name)
                        },
                        "gameSaveDir": game_dir,
                        "fileCount": scan.file_count,
                        "totalBytes": scan.total_bytes,
                        "formattedSize": format_bytes(scan.total_bytes),
                        "latestMtimeIso": scan.latest_mtime_iso,
                        "lastProfileId": last_profile.as_ref().map(|p| p.id.clone()),
                        "lastProfileName": last_profile.as_ref().map(|p| p.name.clone()),
                        "targetProfileId": target_profile.id,
                        "targetProfileName": target_profile.name,
                        "options": Self::build_confirmation_options(last_profile.as_ref(), target_profile)
                    })));
                }
            }
            return Ok(None);
        }

        // Modo Cópia Segura
        if info.kind == "junction" {
            return Ok(Some(json!({
                "reason": "JUNCTION_IN_COPY_MODE",
                "title": "Converter de Link Simbólico para Modo Cópia",
                "description": format!("A pasta do jogo é um Junction apontando para \"{}\". Vamos remover APENAS o link (perfil original intacto no AppData) e copiar \"{}\".", info.target.unwrap_or_default(), target_profile.name),
                "gameSaveDir": game_dir,
                "targetProfileId": target_profile.id,
                "targetProfileName": target_profile.name,
                "options": [{
                    "id": "unlink_and_copy",
                    "label": format!("Desvincular Junction e copiar \"{}\"", target_profile.name),
                    "description": "Seguro: não apaga nenhum arquivo do perfil anterior no AppData.",
                    "recommended": true
                }]
            })));
        }

        if info.kind == "directory" {
            let current_fp = build_directory_fingerprint(game_path)?;
            if current_fp.file_count > 0 {
                let marker: Option<Value> = fs::read_to_string(game_path.join(INTERNAL_MARKER_FILE))
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok());

                let Some(ref session) = cfg.active_session else {
                    return Ok(Some(json!({
                        "reason": "UNTRACKED_GAME_SAVE",
                        "title": "Save existente detectado na pasta do jogo",
                        "description": format!("Encontramos {} arquivo(s) ({}) na pasta do jogo ainda não vinculados a uma sessão. Confirme como preservá-los antes de carregar \"{}\":", current_fp.file_count, format_bytes(current_fp.total_bytes), target_profile.name),
                        "gameSaveDir": game_dir,
                        "fileCount": current_fp.file_count,
                        "totalBytes": current_fp.total_bytes,
                        "formattedSize": format_bytes(current_fp.total_bytes),
                        "latestMtimeIso": current_fp.latest_mtime_iso,
                        "lastProfileId": Value::Null,
                        "lastProfileName": Value::Null,
                        "targetProfileId": target_profile.id,
                        "targetProfileName": target_profile.name,
                        "options": Self::build_confirmation_options(None, target_profile)
                    })));
                };

                if let Some(ref before_fp) = session.fingerprint {
                    let diff = diff_fingerprints(before_fp, &current_fp);
                    let marker_pid = marker
                        .as_ref()
                        .and_then(|m| m.get("profileId"))
                        .and_then(|v| v.as_str());
                    let marker_mismatch = marker_pid.map(|id| id != session.profile_id).unwrap_or(false);

                    if diff.changed || marker_mismatch {
                        let detected = marker_pid
                            .and_then(|id| self.store.get_profile_raw(id))
                            .or(last_profile);
                        let det_name = detected
                            .as_ref()
                            .map(|p| p.name.as_str())
                            .unwrap_or("perfil anterior");
                        return Ok(Some(json!({
                            "reason": if marker_mismatch { "PROFILE_MARKER_MISMATCH" } else { "UNSYNCED_GAME_CHANGES" },
                            "title": if marker_mismatch {
                                "Divergência de perfil detectada na pasta do jogo!"
                            } else {
                                "Alterações detectadas na pasta do jogo (Validação de Timestamp)"
                            },
                            "description": format!("Os arquivos na pasta do jogo foram modificados desde o último Play com \"{}\". Antes de carregar \"{}\", confirme como salvar esse progresso:", det_name, target_profile.name),
                            "gameSaveDir": game_dir,
                            "diff": diff,
                            "fileCount": current_fp.file_count,
                            "totalBytes": current_fp.total_bytes,
                            "formattedSize": format_bytes(current_fp.total_bytes),
                            "latestMtimeIso": current_fp.latest_mtime_iso,
                            "lastProfileId": detected.as_ref().map(|p| p.id.clone()),
                            "lastProfileName": detected.as_ref().map(|p| p.name.clone()),
                            "targetProfileId": target_profile.id,
                            "targetProfileName": target_profile.name,
                            "options": Self::build_confirmation_options(detected.as_ref(), target_profile)
                        })));
                    }
                }
            }
        }

        Ok(None)
    }

    pub fn sync_current_session(&self, input: &Value) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let confirm = input.get("confirm").and_then(|v| v.as_bool()).unwrap_or(false);
        let target_pid = input.get("targetProfileId").and_then(|v| v.as_str());

        let mut cfg = self.store.get_config();
        let game_dir = assert_safe_game_save_path(&cfg.game_save_dir, &self.store.data_dir)?;
        let game_path = Path::new(&game_dir);
        let info = inspect_path(game_path)?;

        if info.kind == "junction" {
            let profiles = self.store.list_profiles_raw()?;
            let gs = self.inspect_game_save_status(&cfg, &profiles)?;
            let linked_id = gs
                .get("linkedProfileId")
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    AppError::new(
                        "ERR_UNKNOWN_JUNCTION_TARGET",
                        "Junction aponta para uma pasta desconhecida",
                        "O link simbólico da pasta do jogo não aponta para um perfil cadastrado.",
                    )
                })?;
            let profile = self.store.require_profile(linked_id)?;
            if !confirm {
                return Ok(json!({
                    "mode": "junction",
                    "alreadyLive": true,
                    "needsConfirmation": true,
                    "profileId": profile.id,
                    "profileName": profile.name,
                    "fileCount": gs["fileCount"],
                    "formattedSize": gs["formattedSize"],
                    "latestMtimeIso": gs["latestMtimeIso"],
                    "message": format!("No modo Link Simbólico (Junction), o progresso já está salvo em tempo real direto no perfil \"{}\" no AppData! Deseja criar um backup pós-sessão agora?", profile.name)
                }));
            }
            let backup = self.create_backup_internal(
                &self.store.get_profile_save_dir(&profile.id),
                "POST_SESSION",
                Some(profile.id.clone()),
                &profile.name,
                false,
                None,
            )?;
            return Ok(json!({
                "mode": "junction",
                "synced": true,
                "backup": backup,
                "message": format!("Backup pós-sessão criado para \"{}\" ({} arquivos).", profile.name, backup.file_count)
            }));
        }

        if !info.exists || info.kind != "directory" {
            return Err(AppError::new(
                "ERR_PATH_NOT_FOUND",
                "Pasta de saves do jogo não encontrada",
                format!("A pasta \"{}\" não existe no momento.", game_dir),
            ));
        }

        let resolved_pid = target_pid
            .map(String::from)
            .or_else(|| cfg.active_session.as_ref().map(|s| s.profile_id.clone()))
            .or_else(|| cfg.active_profile_id.clone())
            .ok_or_else(|| {
                AppError::new(
                    "ERR_NO_ACTIVE_PROFILE",
                    "Nenhum perfil ativo para sincronizar",
                    "Não sabemos a qual perfil pertencem os arquivos atuais na pasta do jogo.",
                )
                .with_suggestion("Use \"Novo Perfil -> Copiar da pasta atual do jogo\" para salvar esses arquivos.")
            })?;

        let profile = self.store.require_profile(&resolved_pid)?;
        let profile_save = self.store.get_profile_save_dir(&profile.id);
        let current_fp = build_directory_fingerprint(game_path)?;
        let profile_fp = build_directory_fingerprint(&profile_save)?;
        let diff = diff_fingerprints(&profile_fp, &current_fp);

        if !diff.changed {
            return Ok(json!({
                "mode": "copy",
                "synced": false,
                "upToDate": true,
                "profileId": profile.id,
                "profileName": profile.name,
                "message": format!("O perfil \"{}\" já está 100% atualizado com a pasta do jogo.", profile.name)
            }));
        }

        if !confirm {
            return Ok(json!({
                "mode": "copy",
                "needsConfirmation": true,
                "profileId": profile.id,
                "profileName": profile.name,
                "diff": diff,
                "warningOlder": !diff.is_newer && profile_fp.latest_mtime_ms > current_fp.latest_mtime_ms,
                "message": format!("Foram detectadas alterações em {} arquivo(s) na pasta do jogo. Confirma copiar esse progresso para o último perfil utilizado (\"{}\")?", diff.total_changed, profile.name)
            }));
        }

        check_directory_unlocked(game_path)?;
        let mut safety = None;
        if profile_fp.file_count > 0 {
            safety = Some(self.create_backup_internal(
                &profile_save,
                "PRE_SYNC",
                Some(profile.id.clone()),
                &profile.name,
                false,
                None,
            )?);
        }

        self.replace_directory_with_rollback(
            game_path,
            &profile_save,
            &format!("sincronizar progresso para \"{}\"", profile.name),
            None,
        )?;
        let updated_fp = build_directory_fingerprint(game_path)?;
        cfg.active_session = Some(ActiveSession {
            profile_id: profile.id.clone(),
            profile_name: profile.name.clone(),
            applied_at: Utc::now().to_rfc3339(),
            mode: "copy".into(),
            fingerprint: Some(updated_fp.clone()),
        });
        Self::sync_top_level_session_to_launchers(&mut cfg);
        self.store.save_config(&cfg)?;

        Ok(json!({
            "mode": "copy",
            "synced": true,
            "profileId": profile.id,
            "profileName": profile.name,
            "fileCount": updated_fp.file_count,
            "safetyBackup": safety,
            "message": format!("Progresso sincronizado para \"{}\" com sucesso!", profile.name)
        }))
    }

    fn apply_requested_launcher_override(&self, input: &Value) -> Result<(), AppError> {
        if let Some(lid) = input
            .get("launcherId")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let mut cfg = self.store.get_config();
            if cfg.selected_launcher_id.as_deref() != Some(lid) {
                if !cfg.launchers.iter().any(|l| l.id == lid) {
                    return Err(AppError::new(
                        "ERR_LAUNCHER_PROFILE_NOT_FOUND",
                        "Launcher selecionado não encontrado",
                        format!("O perfil de launcher \"{}\" não existe mais.", lid),
                    )
                    .with_status(404));
                }
                cfg.selected_launcher_id = Some(lid.to_string());
                Self::sync_selected_launcher_to_top_level(&mut cfg);
                self.store.save_config(&cfg)?;
            }
        }
        Ok(())
    }

    pub fn switch_profile(&self, profile_id: &str, input: &Value) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.apply_requested_launcher_override(input)?;
        let mut res = self.switch_profile_unlocked(profile_id, input, "PRE_SWITCH")?;
        if !res.get("requiresConfirmation").and_then(|v| v.as_bool()).unwrap_or(false) {
            let cfg = self.store.get_config();
            if let Some(step) = self.apply_mods_unlocked(&cfg, profile_id, false)? {
                if let Some(steps) = res.get_mut("steps").and_then(|v| v.as_array_mut()) {
                    steps.push(json!(step));
                }
            }
        }
        Ok(res)
    }

    fn apply_truekeys_preference(
        &self,
        cfg: &AppConfig,
        disable_true_keys: bool,
        ignore_running: bool,
        fail_if_running: bool,
    ) -> Result<Option<String>, AppError> {
        let Some(game_dir) = resolve_game_dir_for_launcher(&cfg.launcher_dir) else {
            return Ok(None);
        };
        let status = inspect_truekeys_in_game_dir(Some(&game_dir), disable_true_keys);
        let state = status.get("state").and_then(|v| v.as_str()).unwrap_or("not_installed");

        let main_dll = game_dir.join(TRUEKEYS_MAIN_DLL);
        let orig_dll = game_dir.join(TRUEKEYS_ORIG_DLL);
        let stashed_dll = game_dir.join(TRUEKEYS_STASHED_DLL);

        match (state, disable_true_keys) {
            ("enabled", true) => {
                if !ignore_running {
                    let running = detect_running_game_processes(&self.resolve_launcher_exe(cfg));
                    if !running.is_empty() {
                        if fail_if_running {
                            return Err(AppError::new(
                                "ERR_GAME_RUNNING",
                                "Feche o jogo para alternar o TrueKeys",
                                format!("Processo(s) em execução: {}. Não é possível desabilitar o TrueKeys com o jogo aberto.", running.join(", ")),
                            )
                            .with_status(409)
                            .with_suggestion("Feche o GTA VI / larp primeiro e tente novamente."));
                        }
                        return Ok(None);
                    }
                }
                if stashed_dll.exists() {
                    return Err(AppError::new(
                        "ERR_TRUEKEYS_STATE",
                        "Conflito de arquivos do TrueKeys",
                        format!("O arquivo \"{}\" já existe na pasta do jogo.", stashed_dll.to_string_lossy()),
                    )
                    .with_suggestion("Verifique os arquivos amd_fidelityfx_loader_xbox*.dll na pasta do jogo."));
                }
                fs::rename(&main_dll, &stashed_dll).map_err(|e| {
                    AppError::from_io(e, "pausar a DLL do TrueKeys", Some(&main_dll.to_string_lossy()))
                })?;
                if let Err(e) = fs::rename(&orig_dll, &main_dll) {
                    let _ = fs::rename(&stashed_dll, &main_dll);
                    return Err(AppError::from_io(
                        e,
                        "restaurar a DLL original do jogo para desabilitar o TrueKeys",
                        Some(&orig_dll.to_string_lossy()),
                    ));
                }
                self.logger.info(
                    "TRUEKEYS_DISABLED",
                    "TrueKeys desabilitado para modo Controle (DLL original restaurada temporariamente).",
                    Some(json!({ "gameDir": game_dir.to_string_lossy() })),
                );
                Ok(Some("🎮 TrueKeys desabilitado para iniciar no modo Controle".into()))
            }
            ("disabled", false) => {
                if !ignore_running {
                    let running = detect_running_game_processes(&self.resolve_launcher_exe(cfg));
                    if !running.is_empty() {
                        if fail_if_running {
                            return Err(AppError::new(
                                "ERR_GAME_RUNNING",
                                "Feche o jogo para alternar o TrueKeys",
                                format!("Processo(s) em execução: {}. Não é possível reativar o TrueKeys com o jogo aberto.", running.join(", ")),
                            )
                            .with_status(409)
                            .with_suggestion("Feche o GTA VI / larp primeiro e tente novamente."));
                        }
                        return Ok(None);
                    }
                }
                if orig_dll.exists() {
                    return Err(AppError::new(
                        "ERR_TRUEKEYS_STATE",
                        "Conflito de arquivos do TrueKeys",
                        format!("O arquivo \"{}\" já existe na pasta do jogo.", orig_dll.to_string_lossy()),
                    )
                    .with_suggestion("Verifique os arquivos amd_fidelityfx_loader_xbox*.dll na pasta do jogo."));
                }
                fs::rename(&main_dll, &orig_dll).map_err(|e| {
                    AppError::from_io(e, "guardar a DLL original do jogo", Some(&main_dll.to_string_lossy()))
                })?;
                if let Err(e) = fs::rename(&stashed_dll, &main_dll) {
                    let _ = fs::rename(&orig_dll, &main_dll);
                    return Err(AppError::from_io(
                        e,
                        "reativar a DLL do TrueKeys",
                        Some(&stashed_dll.to_string_lossy()),
                    ));
                }
                self.logger.info(
                    "TRUEKEYS_ENABLED",
                    "TrueKeys reativado para modo Teclado/Mouse.",
                    Some(json!({ "gameDir": game_dir.to_string_lossy() })),
                );
                Ok(Some("⌨️ TrueKeys ativado (modo Teclado/Mouse)".into()))
            }
            ("disabled", true) => Ok(Some("🎮 TrueKeys mantido desabilitado (modo Controle)".into())),
            ("enabled", false) => Ok(Some("⌨️ TrueKeys ativo (modo Teclado/Mouse)".into())),
            ("unknown", _) => {
                self.logger.warn(
                    "TRUEKEYS_UNKNOWN_STATE",
                    "Estado incomum dos arquivos do TrueKeys na pasta do jogo; nenhuma DLL foi alterada.",
                    Some(json!({ "gameDir": game_dir.to_string_lossy() })),
                );
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    pub fn open_truekeys_ini(&self) -> Result<String, AppError> {
        let mut cfg = self.store.get_config();
        if !cfg.launchers.is_empty() {
            Self::sync_selected_launcher_to_top_level(&mut cfg);
        }
        let Some(game_dir) = resolve_game_dir_for_launcher(&cfg.launcher_dir) else {
            return Err(AppError::new(
                "ERR_TRUEKEYS_INI_NOT_FOUND",
                "Pasta do jogo não encontrada",
                "Não foi possível localizar a pasta do GTA VI a partir do launcher selecionado.",
            )
            .with_status(404)
            .with_suggestion("Verifique se o launcher selecionado possui o arquivo game-dir.txt ou options.ini apontando para a pasta do jogo."));
        };
        let ini_path = game_dir.join(TRUEKEYS_INI_FILE);
        if !ini_path.is_file() {
            return Err(AppError::new(
                "ERR_TRUEKEYS_INI_NOT_FOUND",
                "Arquivo truekeys.ini não encontrado",
                format!("O arquivo \"{}\" não foi encontrado na pasta do jogo.", ini_path.to_string_lossy()),
            )
            .with_status(404)
            .with_suggestion("Verifique se o TrueKeys está instalado na pasta do jogo."));
        }
        let path_str = ini_path.to_string_lossy().to_string();
        open_file_default(&path_str)?;
        self.logger.info(
            "TRUEKEYS_INI_OPENED",
            "Arquivo truekeys.ini aberto no editor padrão.",
            Some(json!({ "path": path_str })),
        );
        Ok(path_str)
    }

    fn apply_achievements_preference(
        &self,
        cfg: &AppConfig,
        disable_achievements: bool,
        ignore_running: bool,
        fail_if_running: bool,
    ) -> Result<Option<String>, AppError> {
        let Some(mods_dir) = resolve_achievements_mods_dir(&cfg.launcher_dir) else {
            return Ok(None);
        };
        let (active_dll, disabled_dll) = achievements_dll_paths(&mods_dir);
        let active_exists = active_dll.is_file();
        let disabled_exists = disabled_dll.is_file();

        let provider = if active_exists {
            detect_achievements_provider(Some(&active_dll))
        } else if disabled_exists {
            detect_achievements_provider(Some(&disabled_dll))
        } else {
            "unknown"
        };
        let is_meritline = provider == "meritline";
        let mod_label = if is_meritline {
            "Meritline Achievements"
        } else if provider == "local" {
            "Local Achievements"
        } else {
            "Achievements"
        };
        let shortcut_label = if is_meritline {
            "PS / Guide / Ctrl+Shift+F8".to_string()
        } else if provider == "local" {
            format!("{} no jogo", local_achievements::shortcut(&mods_dir))
        } else {
            "F11 no jogo".to_string()
        };

        match (active_exists, disabled_exists, disable_achievements) {
            (true, _, true) => {
                if !ignore_running {
                    let running = detect_running_game_processes(&self.resolve_launcher_exe(cfg));
                    if !running.is_empty() {
                        if fail_if_running {
                            return Err(AppError::new(
                                "ERR_GAME_RUNNING",
                                "Feche o jogo para alternar o mod de Achievements",
                                format!(
                                    "Processo(s) em execução: {}. Não é possível desativar o mod de Achievements com o jogo aberto.",
                                    running.join(", ")
                                ),
                            )
                            .with_status(409)
                            .with_suggestion("Feche o GTA VI / larp primeiro e tente novamente."));
                        }
                        return Ok(None);
                    }
                }
                if disabled_exists {
                    let _ = fs::remove_file(&disabled_dll);
                }
                fs::rename(&active_dll, &disabled_dll).map_err(|e| {
                    AppError::from_io(e, "pausar o mod de Achievements", Some(&active_dll.to_string_lossy()))
                })?;
                self.logger.info(
                    "ACHIEVEMENTS_DISABLED",
                    &format!("Mod {} desativado temporariamente (.dll.disabled).", mod_label),
                    Some(json!({ "modsDir": mods_dir.to_string_lossy(), "provider": provider })),
                );
                Ok(Some(format!("🚫 {} desativado para esta sessão", mod_label)))
            }
            (false, true, false) => {
                if !ignore_running {
                    let running = detect_running_game_processes(&self.resolve_launcher_exe(cfg));
                    if !running.is_empty() {
                        if fail_if_running {
                            return Err(AppError::new(
                                "ERR_GAME_RUNNING",
                                "Feche o jogo para alternar o mod de Achievements",
                                format!(
                                    "Processo(s) em execução: {}. Não é possível reativar o mod de Achievements com o jogo aberto.",
                                    running.join(", ")
                                ),
                            )
                            .with_status(409)
                            .with_suggestion("Feche o GTA VI / larp primeiro e tente novamente."));
                        }
                        return Ok(None);
                    }
                }
                fs::rename(&disabled_dll, &active_dll).map_err(|e| {
                    AppError::from_io(e, "reativar o mod de Achievements", Some(&disabled_dll.to_string_lossy()))
                })?;
                self.logger.info(
                    "ACHIEVEMENTS_ENABLED",
                    &format!("Mod {} reativado.", mod_label),
                    Some(json!({ "modsDir": mods_dir.to_string_lossy(), "provider": provider })),
                );
                Ok(Some(format!("🏆 {} ativado ({})", mod_label, shortcut_label)))
            }
            (false, true, true) => Ok(Some(format!("🚫 {} mantido desativado", mod_label))),
            (true, _, false) => Ok(Some(format!("🏆 {} ativo ({})", mod_label, shortcut_label))),
            _ => Ok(None),
        }
    }

    /// Liga a pasta do mod Local Achievements ao perfil. Uma falha aqui não desfaz a troca do save.
    fn sync_local_achievements(
        &self,
        cfg: &AppConfig,
        target_profile: &ProfileMeta,
        previous_profile_id: Option<&str>,
    ) -> Option<String> {
        let mods_dir = resolve_achievements_mods_dir(&cfg.launcher_dir)?;
        let target = self.store.get_profile_achievements_dir(&target_profile.id);
        let junction_mode = cfg.switch_mode == "junction";
        if !local_achievements::is_installed(&mods_dir)
            || (junction_mode && local_achievements::is_linked(&mods_dir, &target))
        {
            return None;
        }
        if !detect_running_game_processes(&self.resolve_launcher_exe(cfg)).is_empty() {
            self.logger.warn(
                "LOCAL_ACHIEVEMENTS_SKIPPED",
                "Jogo aberto: a pasta do Local Achievements não foi trocada.",
                None,
            );
            return Some("⚠️ Local Achievements não foi trocado porque o jogo está aberto".into());
        }
        let previous = previous_profile_id
            .filter(|id| self.store.get_profile_raw(id).is_some())
            .map(|id| self.store.get_profile_achievements_dir(id));
        match local_achievements::activate(&mods_dir, &target, previous.as_deref(), junction_mode) {
            Ok(true) => {
                self.logger.info(
                    "LOCAL_ACHIEVEMENTS_LINKED",
                    &format!("Progresso do Local Achievements isolado para \"{}\".", target_profile.name),
                    Some(json!({
                        "modsDir": mods_dir.to_string_lossy(),
                        "profileAchievementsDir": target.to_string_lossy()
                    })),
                );
                Some(format!("🏆 Local Achievements isolado para \"{}\"", target_profile.name))
            }
            Ok(false) => None,
            Err(err) => {
                self.logger
                    .warn("LOCAL_ACHIEVEMENTS_FAILED", &err.payload.message, Some(err.to_response_json()));
                Some(format!("⚠️ Local Achievements não foi isolado: {}", err.payload.message))
            }
        }
    }

    fn sync_profile_achievements_dir(
        &self,
        cfg: &AppConfig,
        target_profile: &ProfileMeta,
        previous_profile_id: Option<&str>,
    ) -> Result<Option<String>, AppError> {
        let game_ach_dir = resolve_game_achievements_dir(&cfg.game_save_dir);
        let merit_ach_dir = resolve_meritline_achievements_dir();
        let ach_status = inspect_achievements_status(&cfg.launcher_dir, &cfg.game_save_dir, None, false);
        let is_meritline = ach_status.get("provider").and_then(|v| v.as_str()) == Some("meritline");
        let merit_env_override = std::env::var("GTAVI_SWITCHER_MERITLINE_ACH_DIR")
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let should_sync_meritline = merit_ach_dir.as_ref().is_some_and(|d| {
            merit_env_override || is_meritline || inspect_path(d).map(|i| i.exists).unwrap_or(false)
        });

        let mut target_dirs: Vec<PathBuf> = Vec::new();
        if should_sync_meritline {
            if let Some(mdir) = merit_ach_dir {
                target_dirs.push(mdir);
            }
        }
        if let Some(gdir) = game_ach_dir {
            let norm_g = normalize_win_path(&gdir.to_string_lossy());
            if !target_dirs
                .iter()
                .any(|d| normalize_win_path(&d.to_string_lossy()) == norm_g)
            {
                target_dirs.push(gdir);
            }
        }
        if target_dirs.is_empty() {
            return Ok(None);
        }

        let profile_ach_dir = self.store.get_profile_achievements_dir(&target_profile.id);
        fs::create_dir_all(&profile_ach_dir).map_err(|e| {
            AppError::from_io(
                e,
                "garantir pasta de achievements do perfil",
                Some(&profile_ach_dir.to_string_lossy()),
            )
        })?;

        if !profile_ach_dir.join(ACHIEVEMENTS_CONFIG_FILE).is_file() {
            if let Some(prev_id) = previous_profile_id {
                let prev_cfg = self
                    .store
                    .get_profile_achievements_dir(prev_id)
                    .join(ACHIEVEMENTS_CONFIG_FILE);
                if prev_cfg.is_file() {
                    let _ = fs::copy(&prev_cfg, profile_ach_dir.join(ACHIEVEMENTS_CONFIG_FILE));
                }
            }
        }

        if cfg.switch_mode == "junction" {
            let mut linked_any = false;
            let norm_profile_ach = normalize_win_path(&profile_ach_dir.to_string_lossy());
            for target_dir in &target_dirs {
                let info = inspect_path(target_dir)?;
                let already_linked = info.kind == "junction"
                    && info
                        .target
                        .as_deref()
                        .map(|t| normalize_win_path(t) == norm_profile_ach)
                        .unwrap_or(false);
                if already_linked {
                    continue;
                }
                if info.kind == "junction" {
                    remove_junction_only(target_dir)?;
                } else if info.kind == "directory" {
                    copy_missing_recursive(target_dir, &profile_ach_dir)?;
                    remove_real_directory(target_dir)?;
                }
                if let Some(parent) = target_dir.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                create_junction(&profile_ach_dir, target_dir)?;
                self.logger.info(
                    "ACHIEVEMENTS_LINKED",
                    &format!("Pasta de achievements linkada (Junction) para \"{}\".", target_profile.name),
                    Some(json!({
                        "targetAchievementsDir": target_dir.to_string_lossy(),
                        "profileAchievementsDir": profile_ach_dir.to_string_lossy()
                    })),
                );
                linked_any = true;
            }
            if !linked_any {
                return Ok(None);
            }
            Ok(Some(format!(
                "🏆 Achievements isolados para \"{}\" (Junction)",
                target_profile.name
            )))
        } else {
            let mut synced_prev = false;
            for target_dir in &target_dirs {
                let info = inspect_path(target_dir)?;
                if info.kind == "directory" {
                    if let Some(prev_id) = previous_profile_id {
                        if prev_id != target_profile.id {
                            let prev_dir = self.store.get_profile_achievements_dir(prev_id);
                            if !synced_prev {
                                let _ = self.replace_directory_with_rollback(
                                    target_dir,
                                    &prev_dir,
                                    "sincronizar achievements do perfil anterior",
                                    None,
                                );
                                synced_prev = true;
                            } else {
                                let _ = copy_missing_recursive(target_dir, &prev_dir);
                            }
                        }
                    } else {
                        let _ = copy_missing_recursive(target_dir, &profile_ach_dir);
                    }
                } else if info.kind == "junction" {
                    remove_junction_only(target_dir)?;
                }
            }
            for target_dir in &target_dirs {
                if let Some(parent) = target_dir.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                self.replace_directory_with_rollback(
                    &profile_ach_dir,
                    target_dir,
                    &format!("copiar achievements de \"{}\"", target_profile.name),
                    None,
                )?;
            }
            Ok(Some(format!(
                "🏆 Achievements sincronizados para \"{}\"",
                target_profile.name
            )))
        }
    }

    pub fn open_achievements_config(&self) -> Result<String, AppError> {
        let mut cfg = self.store.get_config();
        if !cfg.launchers.is_empty() {
            Self::sync_selected_launcher_to_top_level(&mut cfg);
        }
        let status = inspect_achievements_status(&cfg.launcher_dir, &cfg.game_save_dir, None, false);
        if status.get("provider").and_then(|v| v.as_str()) == Some("local") {
            let path = cfg
                .selected_profile_id
                .as_deref()
                .map(|id| local_achievements::data_file(&self.store.get_profile_achievements_dir(id)))
                .filter(|p| p.is_file())
                .or_else(|| {
                    resolve_achievements_mods_dir(&cfg.launcher_dir).map(|d| local_achievements::data_file(&d))
                })
                .filter(|p| p.is_file())
                .ok_or_else(|| {
                    AppError::new(
                        "ERR_ACHIEVEMENTS_DIR_NOT_FOUND",
                        "Arquivo do Local Achievements ainda não existe",
                        "Abra o jogo uma vez com o mod Local Achievements para gerar o local_achievements.txt.",
                    )
                    .with_status(404)
                })?;
            let path_str = path.to_string_lossy().to_string();
            open_file_default(&path_str)?;
            return Ok(path_str);
        }
        let is_meritline = status.get("provider").and_then(|v| v.as_str()) == Some("meritline");
        let target_dir = cfg
            .selected_profile_id
            .as_deref()
            .map(|id| self.store.get_profile_achievements_dir(id))
            .or_else(|| {
                if is_meritline {
                    resolve_meritline_achievements_dir()
                } else {
                    resolve_game_achievements_dir(&cfg.game_save_dir)
                }
            })
            .ok_or_else(|| {
                AppError::new(
                    "ERR_ACHIEVEMENTS_DIR_NOT_FOUND",
                    "Pasta de Achievements não encontrada",
                    "Configure primeiro a pasta de saves do jogo ou selecione um perfil.",
                )
                .with_status(404)
            })?;
        fs::create_dir_all(&target_dir).map_err(|e| {
            AppError::from_io(e, "garantir pasta de achievements", Some(&target_dir.to_string_lossy()))
        })?;
        if is_meritline {
            let themes_dir = target_dir.join("themes");
            fs::create_dir_all(&themes_dir).map_err(|e| {
                AppError::from_io(e, "garantir pasta themes do Meritline", Some(&themes_dir.to_string_lossy()))
            })?;
            let path_str = themes_dir.to_string_lossy().to_string();
            open_in_explorer(&path_str)?;
            self.logger.info(
                "ACHIEVEMENTS_THEMES_OPENED",
                "Pasta de temas do Meritline aberta no Explorer.",
                Some(json!({ "path": path_str })),
            );
            return Ok(path_str);
        }
        let cfg_path = target_dir.join(ACHIEVEMENTS_CONFIG_FILE);
        if !cfg_path.is_file() {
            let default_cfg = "theme = own\nlanguage = pt-BR\nplace = auto\ntoast_seconds = 5.5\nscale = 1.0\nsound = on\nvolume = 80\nhidden = hide\nkey = F11\npad = LB+RB+Down\n";
            fs::write(&cfg_path, default_cfg).map_err(|e| {
                AppError::from_io(e, "criar config.ini padrão de Achievements", Some(&cfg_path.to_string_lossy()))
            })?;
        }
        let path_str = cfg_path.to_string_lossy().to_string();
        open_file_default(&path_str)?;
        self.logger.info(
            "ACHIEVEMENTS_CONFIG_OPENED",
            "Arquivo config.ini do mod Achievements aberto no editor padrão.",
            Some(json!({ "path": path_str })),
        );
        Ok(path_str)
    }

    pub fn open_achievements_log(&self) -> Result<String, AppError> {
        let mut cfg = self.store.get_config();
        if !cfg.launchers.is_empty() {
            Self::sync_selected_launcher_to_top_level(&mut cfg);
        }
        let mut candidates = Vec::new();
        if let Some(mods_dir) =
            resolve_achievements_mods_dir(&cfg.launcher_dir).filter(|d| local_achievements::is_installed(d))
        {
            let log = Path::new(local_achievements::HOME).join(local_achievements::LOG_FILE);
            if let Some(ref pid) = cfg.selected_profile_id {
                candidates.push(self.store.get_profile_achievements_dir(pid).join(&log));
            }
            candidates.push(mods_dir.join(&log));
        }
        if let Some(ref pid) = cfg.selected_profile_id {
            candidates.push(self.store.get_profile_achievements_dir(pid).join(ACHIEVEMENTS_LOG_FILE));
        }
        if let Some(mdir) = resolve_meritline_achievements_dir() {
            candidates.push(mdir.join(ACHIEVEMENTS_LOG_FILE));
        }
        if let Some(gdir) = resolve_game_achievements_dir(&cfg.game_save_dir) {
            candidates.push(gdir.join(ACHIEVEMENTS_LOG_FILE));
        }
        let log_path = candidates.into_iter().find(|p| p.is_file()).ok_or_else(|| {
            AppError::new(
                "ERR_ACHIEVEMENTS_LOG_NOT_FOUND",
                "Arquivo achievements.log ainda não existe",
                "Abra o jogo uma vez com o mod Achievements ativo para gerar o arquivo achievements.log.",
            )
            .with_status(404)
        })?;
        let path_str = log_path.to_string_lossy().to_string();
        open_file_default(&path_str)?;
        self.logger.info(
            "ACHIEVEMENTS_LOG_OPENED",
            "Arquivo achievements.log aberto no editor padrão.",
            Some(json!({ "path": path_str })),
        );
        Ok(path_str)
    }

    pub fn get_profile_achievements(&self, profile_id: &str) -> Result<Value, AppError> {
        let mut cfg = self.store.get_config();
        if !cfg.launchers.is_empty() {
            Self::sync_selected_launcher_to_top_level(&mut cfg);
        }
        let profile = self.store.require_profile(profile_id)?;
        let raw_profiles = self.store.list_profiles_raw()?;
        let game_status = self.inspect_game_save_status(&cfg, &raw_profiles)?;
        let linked_id = game_status.get("linkedProfileId").and_then(|v| v.as_str());
        let status_type = game_status
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("unconfigured");
        let is_active = linked_id == Some(profile.id.as_str())
            || (status_type != "junction" && cfg.active_profile_id.as_deref() == Some(profile.id.as_str()));

        let profile_ach_dir = self.store.get_profile_achievements_dir(&profile.id);
        let mut progress_dir = profile_ach_dir.clone();
        if !has_achievements_progress(&profile_ach_dir) && is_active {
            if let Some(live) = live_achievements_dir(&cfg.launcher_dir, &cfg.game_save_dir) {
                progress_dir = live;
            }
        }

        let mut pinned_dir = profile_ach_dir.clone();
        if !profile_ach_dir.join(ACHIEVEMENTS_PINNED_FILE).is_file() && is_active {
            if let Some(mdir) = resolve_meritline_achievements_dir()
                .filter(|d| d.join(ACHIEVEMENTS_PINNED_FILE).is_file())
            {
                pinned_dir = mdir;
            }
        }

        let entries = parse_achievements_progress_entries(&progress_dir);
        let pinned_ids = read_pinned_achievements(&pinned_dir);
        let unlocked_count = entries
            .iter()
            .filter(|(_, pct, at)| *pct >= 100 || *at > 0)
            .count();

        let entries_json: Vec<Value> = entries
            .into_iter()
            .map(|(id, pct, unlocked_at)| {
                json!({
                    "id": id,
                    "pct": pct,
                    "unlockedAt": unlocked_at
                })
            })
            .collect();

        Ok(json!({
            "profileId": profile.id,
            "profileName": profile.name,
            "achievementsDir": progress_dir.to_string_lossy(),
            "total": ACHIEVEMENTS_TOTAL.max(unlocked_count),
            "unlocked": unlocked_count,
            "entries": entries_json,
            "pinnedIds": pinned_ids
        }))
    }

    pub fn toggle_profile_achievement_pin(
        &self,
        profile_id: &str,
        achievement_id: u32,
    ) -> Result<Value, AppError> {
        let profile = self.store.require_profile(profile_id)?;
        if achievement_id < 1 || (achievement_id as usize) > ACHIEVEMENTS_TOTAL + 1 {
            return Err(AppError::new(
                "ERR_INVALID_ACHIEVEMENT_ID",
                "Achievement inválido",
                format!("ID de achievement inválido: {}.", achievement_id),
            ));
        }
        let profile_ach_dir = self.store.get_profile_achievements_dir(&profile.id);
        let mut current: std::collections::BTreeSet<u32> =
            read_pinned_achievements(&profile_ach_dir).into_iter().collect();
        let pinned = if current.remove(&achievement_id) {
            false
        } else {
            current.insert(achievement_id);
            true
        };
        let list: Vec<u32> = current.into_iter().collect();
        let pinned_ids = write_pinned_achievements(&profile_ach_dir, &list)?;
        Ok(json!({
            "profileId": profile.id,
            "id": achievement_id,
            "pinned": pinned,
            "pinnedIds": pinned_ids
        }))
    }

    pub fn set_dlc_enabled(&self, enabled: bool) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut cfg = self.store.get_config();
        if !cfg.launchers.is_empty() {
            Self::sync_selected_launcher_to_top_level(&mut cfg);
        }
        let trimmed = cfg.launcher_dir.trim();
        if trimmed.is_empty() || !Path::new(trimmed).is_dir() {
            return Err(AppError::new(
                "ERR_INVALID_LAUNCHER_DIR",
                "Pasta do Launcher não configurada",
                "Selecione ou configure um launcher válido para ativar ou desativar as DLCs.",
            )
            .with_suggestion("Configure a pasta do Launcher na aba Launchers ou Configurações."));
        }

        let base = Path::new(trimmed);
        let options_path = base.join("options.ini");
        let extra_env_path = base.join("bin").join("extra-env.txt");

        update_options_ini_licenses(&options_path, enabled)?;
        update_extra_env_owned(&extra_env_path, enabled)?;

        let status = inspect_dlc_status(trimmed);
        self.logger.info(
            if enabled { "DLC_ENABLED" } else { "DLC_DISABLED" },
            if enabled {
                "DLCs ativadas em options.ini (licenses = all) e bin\\extra-env.txt (LARP_OWNED)."
            } else {
                "DLCs desativadas em options.ini e bin\\extra-env.txt."
            },
            Some(json!({
                "launcherDir": trimmed,
                "optionsPath": options_path.to_string_lossy(),
                "extraEnvPath": extra_env_path.to_string_lossy()
            })),
        );
        Ok(status)
    }

    pub fn play_profile(&self, profile_id: &str, input: &Value) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.apply_requested_launcher_override(input)?;
        let mut cfg = self.store.get_config();
        let launcher_exe = self.resolve_launcher_exe(&cfg);
        if launcher_exe.is_empty() || !Path::new(&launcher_exe).exists() {
            return Err(AppError::new(
                "ERR_LAUNCHER_NOT_FOUND",
                "Launcher não configurado ou não encontrado",
                if launcher_exe.is_empty() {
                    "Você ainda não apontou a pasta/script do Launcher nas Configurações ou na aba Launchers.".into()
                } else {
                    format!("O arquivo do launcher (\"{}\") não foi encontrado.", launcher_exe)
                },
            )
            .with_suggestion("Configure a pasta e executável do Launcher na aba Launchers ou Configurações e salve. (Ou use \"Aplicar Save\" para trocar sem abrir o jogo.)"));
        }

        let mut res = self.switch_profile_unlocked(profile_id, input, "PRE_PLAY")?;
        if res
            .get("requiresConfirmation")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            return Ok(res);
        }

        cfg = self.store.get_config();
        let profile_disable_true_keys = self
            .store
            .get_profile_raw(profile_id)
            .and_then(|p| p.disable_true_keys);
        let effective_disable_true_keys = input
            .get("disableTrueKeys")
            .and_then(|v| v.as_bool())
            .or(profile_disable_true_keys)
            .unwrap_or(cfg.disable_true_keys);
        let ignore_running = input
            .get("ignoreRunningCheck")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if let Some(tk_step) = self.apply_truekeys_preference(&cfg, effective_disable_true_keys, ignore_running, true)? {
            if let Some(steps) = res.get_mut("steps").and_then(|v| v.as_array_mut()) {
                steps.push(json!(tk_step));
            }
        }

        let profile_disable_achievements = self
            .store
            .get_profile_raw(profile_id)
            .and_then(|p| p.disable_achievements);
        let effective_disable_achievements = input
            .get("disableAchievements")
            .and_then(|v| v.as_bool())
            .or(profile_disable_achievements)
            .unwrap_or(cfg.disable_achievements);
        if let Some(ach_step) = self.apply_achievements_preference(&cfg, effective_disable_achievements, ignore_running, true)? {
            if let Some(steps) = res.get_mut("steps").and_then(|v| v.as_array_mut()) {
                steps.push(json!(ach_step));
            }
        }

        if let Some(step) = self.apply_mods_unlocked(&cfg, profile_id, false)? {
            if let Some(steps) = res.get_mut("steps").and_then(|v| v.as_array_mut()) {
                steps.push(json!(step));
            }
        }

        // DLCs: não mexemos em options.ini / extra-env.txt ao jogar. Só o botão de DLC
        // (set_dlc_enabled) escreve esses arquivos, quando a pessoa pede.

        let deck = steam_deck_preset(&cfg);
        let launcher_dir = Path::new(cfg.launcher_dir.trim());
        let settings_ini = crate::resolution::settings_ini(launcher_dir, &cfg.game_save_dir);
        match crate::resolution::apply(launcher_dir, &settings_ini, cfg.steam_deck.then_some(&deck)) {
            Ok(Some(step)) => {
                self.logger.info("STEAM_DECK", &step, None);
                if let Some(steps) = res.get_mut("steps").and_then(|v| v.as_array_mut()) {
                    steps.push(json!(step));
                }
            }
            Ok(None) => {}
            Err(e) => {
                return Err(AppError::new("ERR_STEAM_DECK", "Não consegui mudar a resolução (Steam Deck)", e)
                    .with_suggestion("Feche o jogo e o launcher e tente de novo."));
            }
        }

        let mut direct_note: Option<String> = None;
        let launched = match self.try_direct_launch(&cfg) {
            Some(Ok((name, pid))) => {
                direct_note = Some(format!("Jogo aberto direto, sem o launcher: {}", name));
                self.logger.info("GAME_LAUNCHED_DIRECT", &format!("{} aberto direto (pid {}).", name, pid), None);
                json!({ "pid": pid, "direct": true })
            }
            Some(Err(e)) => {
                self.logger.warn("GAME_LAUNCH_DIRECT_FAILED", &format!("Não abri direto ({}); usando o launcher.", e), None);
                if let Some(steps) = res.get_mut("steps").and_then(|v| v.as_array_mut()) {
                    steps.push(json!(format!("Não deu para abrir direto ({}): fui pelo launcher.", e)));
                }
                launch_executable(&launcher_exe, &cfg.launcher_dir, &cfg.launcher_args)?
            }
            None => launch_executable(&launcher_exe, &cfg.launcher_dir, &cfg.launcher_args)?,
        };
        self.arm_playtime_tracker(profile_id);
        let exe_name = Path::new(&launcher_exe)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or(launcher_exe.clone());
        let mut launcher_label = exe_name.clone();
        if let Some(ref sel_id) = cfg.selected_launcher_id {
            if let Some(l) = cfg.launchers.iter_mut().find(|l| &l.id == sel_id) {
                l.last_used_at = Some(Utc::now().to_rfc3339());
                launcher_label = format!("{} ({})", l.name, exe_name);
            }
            let _ = self.store.save_config(&cfg);
        }
        if let Some(steps) = res.get_mut("steps").and_then(|v| v.as_array_mut()) {
            steps.push(json!(direct_note.clone().unwrap_or_else(|| format!("Launcher iniciado: {}", launcher_label))));
        }
        if let Some(obj) = res.as_object_mut() {
            obj.insert("launched".into(), launched);
        }
        self.logger.info(
            "GAME_LAUNCHED",
            &format!("Launcher iniciado ({}) com perfil {}.", launcher_label, profile_id),
            None,
        );
        Ok(res)
    }

    fn switch_profile_unlocked(
        &self,
        profile_id: &str,
        input: &Value,
        trigger_reason: &str,
    ) -> Result<Value, AppError> {
        let resolution = input.get("resolution").and_then(|v| v.as_str());
        let new_profile_name = input
            .get("newProfileName")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let ignore_running = input
            .get("ignoreRunningCheck")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let mut cfg = self.store.get_config();
        let mut target_profile = self.store.require_profile(profile_id)?;
        let target_save = self.store.get_profile_save_dir(&target_profile.id);
        let game_dir = assert_safe_game_save_path(&cfg.game_save_dir, &self.store.data_dir)?;
        let game_path = Path::new(&game_dir);

        fs::create_dir_all(&target_save).map_err(|e| {
            AppError::from_io(e, "garantir pasta do perfil", Some(&target_save.to_string_lossy()))
        })?;

        let all_profiles = self.store.list_profiles_raw()?;
        let cur_status = self.inspect_game_save_status(&cfg, &all_profiles)?;
        let cur_type = cur_status.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let cur_linked = cur_status.get("linkedProfileId").and_then(|v| v.as_str());

        let already_same = (cfg.switch_mode == "junction"
            && cur_type == "junction"
            && cur_linked == Some(target_profile.id.as_str()))
            || (cfg.switch_mode == "copy"
                && cur_type == "directory"
                && cfg.active_profile_id.as_deref() == Some(target_profile.id.as_str()));

        if !ignore_running && !already_same {
            let running = detect_running_game_processes(&self.resolve_launcher_exe(&cfg));
            if !running.is_empty() {
                return Err(AppError::new(
                    "ERR_GAME_RUNNING",
                    "Jogo ou Launcher em execução!",
                    format!("Detectamos que {} ainda está aberto. Trocar o save com o jogo rodando pode corromper seus arquivos!", running.join(", ")),
                )
                .with_status(409)
                .with_suggestion("Feche completamente o GTA VI / larp.exe antes de trocar o perfil.")
                .with_details(json!({ "runningProcesses": running })));
            }
        }

        if cur_type == "directory" {
            check_directory_unlocked(game_path)?;
        }

        let mut steps: Vec<String> = Vec::new();
        let mut created_backups: Vec<BackupMeta> = Vec::new();

        if let Some(conf) = self.analyze_preflight(&target_profile)? {
            let Some(res_choice) = resolution else {
                return Ok(json!({
                    "requiresConfirmation": true,
                    "confirmation": conf
                }));
            };

            match res_choice {
                "sync_to_last_profile" => {
                    let last_id = conf
                        .get("lastProfileId")
                        .and_then(|v| v.as_str())
                        .ok_or_else(|| {
                            AppError::new(
                                "ERR_NO_LAST_PROFILE",
                                "Perfil anterior não encontrado",
                                "Não há um perfil anterior identificado para sincronizar.",
                            )
                        })?;
                    let lp = self.store.require_profile(last_id)?;
                    let lp_save = self.store.get_profile_save_dir(&lp.id);
                    if scan_directory(&lp_save, true)?.file_count > 0 {
                        let b = self.create_backup_internal(
                            &lp_save,
                            "PRE_SYNC",
                            Some(lp.id.clone()),
                            &lp.name,
                            false,
                            None,
                        )?;
                        created_backups.push(b);
                        steps.push(format!("Backup do estado anterior de \"{}\" criado.", lp.name));
                    }
                    self.replace_directory_with_rollback(
                        game_path,
                        &lp_save,
                        &format!("sincronizar progresso para \"{}\"", lp.name),
                        None,
                    )?;
                    steps.push(format!("Progresso da pasta do jogo salvo em \"{}\".", lp.name));
                }
                "import_as_new_profile" => {
                    let safe_name = if new_profile_name.trim().is_empty() {
                        format!("Save Preservado {}", Utc::now().format("%Y-%m-%d %H-%M"))
                    } else {
                        new_profile_name.trim().to_string()
                    };
                    let new_id = format!("{}-{}", slugify(&safe_name), random_hex(6));
                    let new_save = self.store.get_profile_save_dir(&new_id);
                    copy_directory_verified(
                        game_path,
                        &new_save,
                        true,
                        &format!("preservar pasta do jogo como \"{}\"", safe_name),
                    )?;
                    let now = Utc::now().to_rfc3339();
                    self.store.save_profile_meta(&ProfileMeta {
                        id: new_id,
                        name: safe_name.clone(),
                        description: "Criado automaticamente a partir da pasta atual do jogo.".into(),
                        color: PROFILE_COLORS[2].into(),
                        source_mode: "preserved_game_dir".into(),
                        original_source_dir: Some(game_dir.clone()),
                        created_at: now.clone(),
                        updated_at: now,
                        last_used_at: None,
                        disable_true_keys: None,
                        disable_achievements: None,
                        playtime_seconds: 0,
                        playtime_sessions: 0,
                        last_session_seconds: 0,
                        mods: Default::default(),
                    })?;
                    steps.push(format!("Save atual preservado como novo perfil \"{}\".", safe_name));
                }
                "backup_and_replace" => {
                    let last_id = conf.get("lastProfileId").and_then(|v| v.as_str()).map(String::from);
                    let last_name = conf
                        .get("lastProfileName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Pasta Real do Jogo");
                    let b = self.create_backup_internal(
                        game_path,
                        if cfg.switch_mode == "junction" { "PRE_JUNCTION" } else { "PRE_SWITCH" },
                        last_id,
                        last_name,
                        true,
                        Some("Backup de segurança completo antes de substituir a pasta do jogo"),
                    )?;
                    steps.push(format!("Backup completo da pasta atual criado ({} arquivos).", b.file_count));
                    created_backups.push(b);
                }
                "unlink_and_copy" => {
                    remove_junction_only(game_path)?;
                    steps.push("Link simbólico antigo desvinculado (perfil anterior intacto no AppData).".into());
                }
                other => {
                    return Err(AppError::new(
                        "ERR_INVALID_RESOLUTION",
                        "Ação de confirmação inválida",
                        format!("Opção \"{}\" não reconhecida.", other),
                    ));
                }
            }
        }

        // Backup automático do perfil alvo antes de ativar
        if cfg.auto_backup_before_play && scan_directory(&target_save, true)?.file_count > 0 {
            let b = self.create_backup_internal(
                &target_save,
                trigger_reason,
                Some(target_profile.id.clone()),
                &target_profile.name,
                false,
                None,
            )?;
            steps.push(format!(
                "Backup automático de \"{}\" salvo ({} arquivos).",
                target_profile.name, b.file_count
            ));
            created_backups.push(b);
        }

        let now_iso = Utc::now().to_rfc3339();
        let mut session_fp: Option<DirectoryFingerprint> = None;

        let previous_profile_id = cfg.active_profile_id.clone();

        if cfg.switch_mode == "junction" {
            let post_info = inspect_path(game_path)?;
            let already_linked = post_info.kind == "junction"
                && post_info
                    .target
                    .as_deref()
                    .map(|t| normalize_win_path(t) == normalize_win_path(&target_save.to_string_lossy()))
                    .unwrap_or(false);

            if !already_linked {
                if post_info.kind == "junction" {
                    remove_junction_only(game_path)?;
                    steps.push("Link simbólico anterior desvinculado.".into());
                } else if post_info.kind == "directory" {
                    remove_real_directory(game_path)?;
                }
                create_junction(&target_save, game_path)?;
                steps.push(format!(
                    "Link Simbólico (Junction) ativado apontando para \"{}\" no AppData.",
                    target_profile.name
                ));
            } else {
                steps.push(format!("Junction já está ativo para \"{}\".", target_profile.name));
            }
        } else {
            let marker = json!({
                "profileId": target_profile.id,
                "profileName": target_profile.name,
                "appliedAt": now_iso
            });
            self.replace_directory_with_rollback(
                &target_save,
                game_path,
                &format!("copiar save de \"{}\" para a pasta do jogo", target_profile.name),
                Some(&marker),
            )?;
            let fp = build_directory_fingerprint(game_path)?;
            steps.push(format!(
                "Save de \"{}\" copiado e verificado ({} arquivos).",
                target_profile.name, fp.file_count
            ));
            session_fp = Some(fp);
        }

        if let Some(ach_step) = self.sync_profile_achievements_dir(
            &cfg,
            &target_profile,
            previous_profile_id.as_deref(),
        )? {
            steps.push(ach_step);
        }
        if let Some(step) = self.sync_local_achievements(&cfg, &target_profile, previous_profile_id.as_deref()) {
            steps.push(step);
        }

        target_profile.last_used_at = Some(now_iso.clone());
        target_profile.updated_at = now_iso.clone();
        self.store.save_profile_meta(&target_profile)?;

        cfg.active_profile_id = Some(target_profile.id.clone());
        cfg.selected_profile_id = Some(target_profile.id.clone());
        cfg.active_session = Some(ActiveSession {
            profile_id: target_profile.id.clone(),
            profile_name: target_profile.name.clone(),
            applied_at: now_iso,
            mode: cfg.switch_mode.clone(),
            fingerprint: session_fp,
        });
        Self::sync_top_level_session_to_launchers(&mut cfg);
        self.store.save_config(&cfg)?;

        self.logger.info(
            "PROFILE_SWITCHED",
            &format!("Perfil \"{}\" ativado ({}).", target_profile.name, cfg.switch_mode),
            None,
        );

        Ok(json!({
            "requiresConfirmation": false,
            "profile": target_profile,
            "mode": cfg.switch_mode,
            "steps": steps,
            "backups": created_backups
        }))
    }
}

fn describe_backup_reason(reason: &str, profile_name: &str) -> String {
    match reason {
        "MANUAL" => format!("Backup manual de \"{}\"", profile_name),
        "PRE_PLAY" => format!("Backup automático antes de jogar (\"{}\")", profile_name),
        "PRE_SWITCH" => format!("Backup automático antes de trocar de perfil (\"{}\")", profile_name),
        "PRE_SYNC" => format!("Backup do estado anterior antes de sincronizar (\"{}\")", profile_name),
        "PRE_JUNCTION" => "Backup de segurança da pasta real antes de ativar Junction".into(),
        "PRE_DELETE" => format!("Backup de segurança antes de excluir \"{}\"", profile_name),
        "PRE_RESTORE" => "Backup de segurança antes de restaurar outro backup".into(),
        "POST_SESSION" => format!("Backup pós-sessão de \"{}\"", profile_name),
        _ => format!("Backup ({}) de \"{}\"", reason, profile_name),
    }
}

// ---------------------------------------------------------------------------
// Biblioteca de mods (ver mods.rs) e fechar o jogo.
// ---------------------------------------------------------------------------
impl SaveSwitcher {
    fn mods_error(e: String) -> AppError {
        AppError::new("ERR_MODS", "Não deu pra mexer nos mods", e)
            .with_suggestion("Feche o jogo e tente de novo. Nada foi apagado: o que sai da build fica na biblioteca ou em .saveswitcher-mods-backup, dentro da build.")
    }

    fn require_mod(&self, id: &str) -> Result<crate::mods::ModMeta, AppError> {
        crate::mods::get(&self.store.data_dir, id).ok_or_else(|| {
            AppError::new("ERR_MOD_NOT_FOUND", "Mod não encontrado", format!("O mod \"{}\" não está na biblioteca.", id))
                .with_status(404)
        })
    }

    fn fail_if_game_running(&self, cfg: &AppConfig) -> Result<(), AppError> {
        let running = detect_running_game_processes(&self.resolve_launcher_exe(cfg));
        if running.is_empty() {
            return Ok(());
        }
        Err(AppError::new(
            "ERR_GAME_RUNNING",
            "O jogo está aberto",
            format!("{} está rodando. Com o jogo aberto as DLLs ficam presas.", running.join(", ")),
        )
        .with_status(409)
        .with_suggestion("Feche o jogo (tem o botão Fechar jogo na tela Jogar) e tente de novo."))
    }

    pub(crate) fn mods_state(&self, cfg: &AppConfig, library: &[crate::mods::ModMeta]) -> Value {
        let data = &self.store.data_dir;
        let build = cfg.launcher_dir.trim();
        let build_ok = !build.is_empty() && Path::new(build).is_dir();
        let dirs: Vec<(&str, &Path)> = cfg
            .launchers
            .iter()
            .map(|l| (l.id.as_str(), Path::new(l.launcher_dir.trim())))
            .filter(|(_, d)| !d.as_os_str().is_empty() && d.is_dir())
            .collect();
        let list: Vec<Value> = library
            .iter()
            .map(|m| {
                let (files, bytes) = crate::mods::size_of(data, m);
                let lib = crate::mods::files_dir(data, &m.id);
                let binaries: Vec<String> = crate::mods::walk(&lib)
                    .into_iter()
                    .filter(|r| crate::mods::is_code(&m.slot, r))
                    .map(|r| r.to_string_lossy().to_string())
                    .collect();
                let present_in: Vec<&str> = dirs
                    .iter()
                    .filter(|(_, d)| {
                        let slot = crate::mods::slot_dir(d, &m.slot);
                        binaries.iter().any(|b| slot.join(b).is_file())
                    })
                    .map(|(id, _)| *id)
                    .collect();
                json!({
                    "id": m.id,
                    "name": m.name,
                    "description": m.description,
                    "slot": m.slot,
                    "key": m.key,
                    "defaultOn": m.default_on,
                    "source": m.source,
                    "repo": crate::mod_updates::repo_of(&m.key, m.repo.as_deref()),
                    "builds": m.builds,
                    "presentIn": present_in,
                    "addedAt": m.added_at,
                    "updatedAt": m.updated_at,
                    "fileCount": files,
                    "sizeBytes": bytes,
                    "formattedSize": format_bytes(bytes),
                    "binaries": binaries,
                    "fingerprint": crate::mods::library_fingerprint(data, m),
                    "configFile": crate::mods::config_file(data, m).map(|p| p.to_string_lossy().to_string()),
                    "folder": lib.to_string_lossy(),
                    "inBuild": if build_ok { crate::mods::status_in(data, Path::new(build), m) } else { "off" }
                })
            })
            .collect();
        json!(list)
    }

    /// O que o perfil quer numa build. Um mod que não é pra essa build conta como desligado.
    fn profile_mod_plan(&self, profile_id: &str, launcher_id: Option<&str>) -> Vec<(crate::mods::ModMeta, bool)> {
        let chosen = self
            .store
            .get_profile_raw(profile_id)
            .map(|p| p.mods)
            .unwrap_or_default();
        crate::mods::list(&self.store.data_dir)
            .into_iter()
            .map(|m| {
                let on = chosen.get(&m.id).copied().unwrap_or(m.default_on);
                let fits = launcher_id.map_or(true, |id| m.goes_to(id));
                (m, on && fits)
            })
            .collect()
    }

    /// Deixa a build ativa com os mods do perfil. Com o jogo aberto não mexe em nada.
    fn apply_mods_unlocked(&self, cfg: &AppConfig, profile_id: &str, fail_if_running: bool) -> Result<Option<String>, AppError> {
        let plan = self.profile_mod_plan(profile_id, cfg.selected_launcher_id.as_deref());
        if plan.is_empty() {
            return Ok(None);
        }
        let build = cfg.launcher_dir.trim();
        if build.is_empty() || !Path::new(build).is_dir() {
            return Ok(None);
        }
        let running = detect_running_game_processes(&self.resolve_launcher_exe(cfg));
        if !running.is_empty() {
            if fail_if_running {
                self.fail_if_game_running(cfg)?;
            }
            return Ok(Some("Mods não mexidos: o jogo está aberto.".into()));
        }
        let report = crate::mods::apply(&self.store.data_dir, Path::new(build), &plan).map_err(Self::mods_error)?;
        let step = format!("Mods: {} ligado(s), {} desligado(s).", report.on.len(), report.off.len());
        self.logger.info(
            "MODS_APPLIED",
            &format!("{} Build {}.", step, build),
            Some(json!(report)),
        );
        Ok(Some(step))
    }

    /// Os mods das builds cadastradas (ou de uma pasta / .zip / repositório), juntos por mod.
    pub fn scan_mods(&self, input: &Value) -> Result<Value, AppError> {
        let data = &self.store.data_dir;
        let library = crate::mods::list(data);
        let mut found: Vec<(Option<&LauncherProfile>, crate::mods::Candidate)> = Vec::new();
        let cfg = self.store.get_config();

        let github = Self::repo_input(input)?.filter(|r| !r.is_empty());
        let source_path = input.get("path").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
        let mut from = "Pasta escolhida".to_string();
        let mut release: Option<String> = None;
        if github.is_some() || !source_path.is_empty() {
            // O que chegou antes já foi copiado pra biblioteca (ou a pessoa desistiu).
            let arriving = crate::mods::library_dir(data).join(".chegando");
            let _ = fs::remove_dir_all(&arriving);
            let dest = arriving.join(Utc::now().format("%Y%m%d-%H%M%S").to_string());
            let mut dir = PathBuf::from(source_path);
            if let Some(repo) = &github {
                let wanted = input.get("asset").and_then(|v| v.as_str());
                match self.fetch_mod(repo, wanted, &dest)? {
                    Ok(version) => {
                        from = format!("{repo} {version}");
                        release = Some(version);
                    }
                    Err(names) => return Ok(json!({ "repo": repo, "choose": names })),
                }
                dir = dest;
            } else if dir.is_file() && dir.extension().map(|e| e.to_string_lossy().to_lowercase()) == Some("zip".into()) {
                extract_zip_safe(&dir, &dest)?;
                dir = dest;
            }
            if !dir.is_dir() {
                return Err(AppError::new("ERR_PATH_NOT_FOUND", "Pasta não encontrada", format!("\"{}\" não existe.", source_path)).with_status(404));
            }
            let staged = arriving.join("vise");
            if self.stage_vise(&cfg, &library, &dir, &staged).map_err(Self::mods_error)? {
                found.extend(crate::mods::scan_slot(&staged, "vise").into_iter().map(|c| (None, c)));
            } else {
                found.extend(crate::mods::scan_source(&dir).into_iter().map(|c| (None, c)));
            }
        } else {
            for l in &cfg.launchers {
                let d = l.launcher_dir.trim();
                if d.is_empty() || !Path::new(d).is_dir() {
                    continue;
                }
                for c in crate::mods::scan_build(Path::new(d)) {
                    if !self.is_from_scripts(&library, &c) {
                        found.push((Some(l), c));
                    }
                }
            }
        }

        let mut by_key: Vec<(String, Vec<Value>, String, String)> = Vec::new();
        for (l, c) in &found {
            let place = json!({
                "launcherId": l.map(|l| l.id.clone()),
                "launcherName": l.map(|l| l.name.clone()).unwrap_or_else(|| from.clone()),
                "dir": c.dir,
                "entries": c.entries,
                "binaries": c.binaries,
                "sizeBytes": c.size_bytes,
                "formattedSize": format_bytes(c.size_bytes),
                "newestMs": c.newest_ms,
                "fingerprint": c.fingerprint
            });
            match by_key.iter_mut().find(|(k, _, _, _)| k == &c.key) {
                Some(entry) => entry.1.push(place),
                None => by_key.push((c.key.clone(), vec![place], c.name.clone(), c.slot.clone())),
            }
        }
        let candidates: Vec<Value> = by_key
            .into_iter()
            .map(|(key, mut places, name, slot)| {
                places.sort_by_key(|p| -(p.get("newestMs").and_then(|v| v.as_i64()).unwrap_or(0)));
                let lib = library.iter().find(|m| m.key == key);
                let repo = github
                    .clone()
                    .unwrap_or_else(|| crate::mod_updates::repo_of(&key, lib.and_then(|m| m.repo.as_deref())));
                let lib_fp = lib.map(|m| crate::mods::library_fingerprint(data, m));
                let versions = {
                    let mut fps: Vec<&str> = places.iter().filter_map(|p| p.get("fingerprint").and_then(|v| v.as_str())).collect();
                    fps.sort();
                    fps.dedup();
                    fps.len()
                };
                json!({
                    "fromVise": key.starts_with("plugins:vise-"),
                    "builds": lib.and_then(|m| m.builds.clone()),
                    "key": key,
                    "name": lib.map(|m| m.name.clone()).unwrap_or(name),
                    "slot": slot,
                    "places": places,
                    "versions": versions,
                    "libraryId": lib.map(|m| m.id.clone()),
                    "repo": repo,
                    "version": release,
                    "asset": input.get("asset").and_then(|v| v.as_str()),
                    "libraryFingerprint": lib_fp
                })
            })
            .collect();
        Ok(json!({ "candidates": candidates }))
    }

    pub fn import_mod(&self, input: &Value) -> Result<crate::mods::ModMeta, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let dir = input.get("dir").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let key = input.get("key").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        let slot = key.split(':').next().unwrap_or("mods").to_string();
        let cand = crate::mods::scan_slot(Path::new(&dir), &slot)
            .into_iter()
            .find(|c| c.key == key)
            .ok_or_else(|| {
                AppError::new("ERR_MOD_NOT_FOUND", "Mod não encontrado", format!("Não achei \"{}\" em \"{}\".", key, dir)).with_status(404)
            })?;
        let source = input.get("sourceLabel").and_then(|v| v.as_str()).unwrap_or(&dir).to_string();
        let name = input.get("name").and_then(|v| v.as_str());
        let repo = Self::repo_input(input)?;
        let builds = self.builds_input(input);
        // Um download traz a config de fábrica. Se o mod já está em uso, vale a de lá.
        let cfg = self.store.get_config();
        let places = self.mod_places(&cfg);
        let settings = if places.iter().any(|(_, c)| Path::new(&c.dir) == Path::new(&cand.dir)) {
            None
        } else {
            crate::mods::list(&self.store.data_dir)
                .iter()
                .find(|m| m.key == key)
                .and_then(|m| self.library_candidate(m))
                // Com a mesma data em duas builds, vale a da que está em uso.
                .or_else(|| {
                    let used = |l: &LauncherProfile| cfg.selected_launcher_id.as_deref() == Some(l.id.as_str());
                    places.into_iter().filter(|(_, c)| c.key == key).max_by_key(|(l, c)| (c.newest_ms, used(l))).map(|(_, c)| c)
                })
        };
        let mut m = crate::mods::import(&self.store.data_dir, &cand, name, &source, settings.as_ref()).map_err(Self::mods_error)?;
        let text = |k: &str| input.get(k).and_then(|v| v.as_str()).map(String::from);
        if m.slot == "vise" {
            m.version = text("version");
            m.asset = text("asset");
            crate::mods::save(&self.store.data_dir, &m).map_err(Self::mods_error)?;
        }
        if repo.is_some() || builds.is_some() {
            if repo.is_some() {
                m.repo = Self::unless_known(&m.key, repo);
            }
            if let Some(b) = builds {
                m.builds = b;
            }
            crate::mods::save(&self.store.data_dir, &m).map_err(Self::mods_error)?;
        }
        self.logger.info("MOD_IMPORTED", &format!("Mod \"{}\" na biblioteca (de {}).", m.name, source), None);
        Ok(m)
    }

    pub fn update_mod(&self, id: &str, input: &Value) -> Result<crate::mods::ModMeta, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut m = self.require_mod(id)?;
        if let Some(n) = input.get("name").and_then(|v| v.as_str()) {
            let n = n.trim();
            if n.is_empty() || n.chars().count() > 60 {
                return Err(AppError::new("ERR_INVALID_NAME", "Nome inválido", "O nome deve ter entre 1 e 60 caracteres."));
            }
            m.name = n.to_string();
        }
        if let Some(d) = input.get("description").and_then(|v| v.as_str()) {
            m.description = d.trim().chars().take(300).collect();
        }
        if let Some(b) = input.get("defaultOn").and_then(|v| v.as_bool()) {
            m.default_on = b;
        }
        if let Some(r) = Self::repo_input(input)? {
            m.repo = Self::unless_known(&m.key, Some(r));
        }
        let moved = self.builds_input(input).filter(|b| *b != m.builds);
        if let Some(b) = &moved {
            m.builds = b.clone();
        }
        m.updated_at = Utc::now().to_rfc3339();
        crate::mods::save(&self.store.data_dir, &m).map_err(Self::mods_error)?;
        if moved.is_some() {
            // Como ao ligar e desligar: a build em uso já muda, se der. Senão, muda no próximo Jogar.
            let cfg = self.store.get_config();
            if let Some(pid) = &cfg.selected_profile_id {
                if let Err(e) = self.apply_mods_unlocked(&cfg, pid, false) {
                    self.logger.info("MODS_APPLY_LATER", &e.payload.message, None);
                }
            }
        }
        Ok(m)
    }

    /// O campo "builds" que veio da tela. None: não veio. Some(None): em todas.
    fn builds_input(&self, input: &Value) -> Option<Option<Vec<String>>> {
        let ids = input.get("builds")?;
        let known = self.store.get_config().launchers;
        let ids: Vec<String> = known
            .iter()
            .filter(|l| ids.as_array().is_some_and(|a| a.iter().any(|v| v.as_str() == Some(l.id.as_str()))))
            .map(|l| l.id.clone())
            .collect();
        Some(if ids.is_empty() { None } else { Some(ids) })
    }

    /// Tira o mod de todas as builds e da biblioteca (os arquivos vão para mods\.antigos).
    pub fn delete_mod(&self, id: &str) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let m = self.require_mod(id)?;
        let cfg = self.store.get_config();
        self.fail_if_game_running(&cfg)?;
        let mut builds = 0;
        for l in &cfg.launchers {
            let d = l.launcher_dir.trim();
            if d.is_empty() || !Path::new(d).is_dir() {
                continue;
            }
            let r = crate::mods::apply(&self.store.data_dir, Path::new(d), &[(m.clone(), false)]).map_err(Self::mods_error)?;
            crate::mods::drop_libs(&self.store.data_dir, Path::new(d), &m).map_err(Self::mods_error)?;
            if r.removed > 0 {
                builds += 1;
            }
        }
        crate::mods::remove(&self.store.data_dir, id).map_err(Self::mods_error)?;
        self.logger.info("MOD_REMOVED", &format!("Mod \"{}\" saiu da biblioteca e de {} build(s).", m.name, builds), None);
        Ok(json!({ "name": m.name, "builds": builds }))
    }

    /// Liga ou desliga mods num perfil: {modId, enabled} ou {all: true/false}.
    /// Se for o perfil escolhido, a build ativa já é arrumada (se o jogo estiver fechado).
    pub fn set_profile_mods(&self, profile_id: &str, input: &Value) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut p = self.store.require_profile(profile_id)?;
        let library = crate::mods::list(&self.store.data_dir);
        if let Some(all) = input.get("all").and_then(|v| v.as_bool()) {
            for m in &library {
                p.mods.insert(m.id.clone(), all);
            }
        } else {
            let id = input.get("modId").and_then(|v| v.as_str()).unwrap_or("");
            let on = input.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            let m = self.require_mod(id)?;
            p.mods.insert(m.id, on);
        }
        p.mods.retain(|k, _| library.iter().any(|m| &m.id == k));
        p.updated_at = Utc::now().to_rfc3339();
        self.store.save_profile_meta(&p)?;

        let cfg = self.store.get_config();
        let applied = if cfg.selected_profile_id.as_deref() == Some(profile_id) {
            match self.apply_mods_unlocked(&cfg, profile_id, false) {
                Ok(step) => step,
                Err(e) => Some(format!("Fica pro próximo Jogar: {}", e.payload.message)),
            }
        } else {
            None
        };
        Ok(json!({ "applied": applied }))
    }

    pub fn apply_mods_now(&self) -> Result<Value, AppError> {
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = self.store.get_config();
        let pid = cfg.selected_profile_id.clone().ok_or_else(|| {
            AppError::new("ERR_NO_PROFILE", "Escolha um perfil", "Nenhum perfil está escolhido.")
        })?;
        let step = self.apply_mods_unlocked(&cfg, &pid, true)?;
        Ok(json!({ "applied": step }))
    }

    pub fn open_mod(&self, id: &str, what: &str) -> Result<String, AppError> {
        let m = self.require_mod(id)?;
        if what == "config" {
            if let Some(f) = crate::mods::config_file(&self.store.data_dir, &m) {
                let s = f.to_string_lossy().to_string();
                open_file_default(&s)?;
                return Ok(s);
            }
        }
        let dir = crate::mods::files_dir(&self.store.data_dir, &m.id).to_string_lossy().to_string();
        open_in_explorer(&dir)?;
        Ok(dir)
    }

    /// Onde um mod está nas builds.
    fn mod_places(&self, cfg: &AppConfig) -> Vec<(LauncherProfile, crate::mods::Candidate)> {
        let mut out = Vec::new();
        let library = crate::mods::list(&self.store.data_dir);
        for l in &cfg.launchers {
            let d = l.launcher_dir.trim();
            if d.is_empty() || !Path::new(d).is_dir() {
                continue;
            }
            out.extend(crate::mods::scan_build(Path::new(d)).into_iter().filter(|c| !self.is_from_scripts(&library, c)).map(|c| (l.clone(), c)));
        }
        out
    }

    /// O .asi achado numa build é a parte de um mod com scripts que já está na biblioteca?
    fn is_from_scripts(&self, library: &[crate::mods::ModMeta], c: &crate::mods::Candidate) -> bool {
        c.slot == "plugins"
            && library.iter().filter(|m| m.slot == "vise").any(|m| {
                let lib = crate::mods::files_dir(&self.store.data_dir, &m.id).join("plugins");
                c.binaries.iter().any(|b| lib.join(b).is_file())
            })
    }

    /// Separa um pacote com scripts do VISE. false: é um mod comum.
    fn stage_vise(&self, cfg: &AppConfig, library: &[crate::mods::ModMeta], from: &Path, to: &Path) -> Result<bool, String> {
        use crate::mods;
        let homes: Vec<PathBuf> = cfg.launchers.iter().filter_map(|l| mods::vise_home(Path::new(l.launcher_dir.trim()))).collect();
        let ours: Vec<PathBuf> = library.iter().filter(|m| m.slot == "vise").map(|m| mods::files_dir(&self.store.data_dir, &m.id)).collect();
        let has = |dirs: &[PathBuf], name: &str| dirs.iter().any(|d| d.join("scripts/lib").join(name).is_file());
        if !mods::stage_vise(from, to, |name| has(&homes, name) && !has(&ours, name))? {
            return Ok(false);
        }
        for c in mods::scan_slot(to, "vise") {
            for m in library.iter().filter(|m| m.slot == "plugins") {
                let dir = mods::files_dir(&self.store.data_dir, &m.id);
                if c.binaries.iter().filter_map(|b| b.strip_prefix("plugins\\")).any(|b| dir.join(b).is_file()) {
                    return Err(format!("\"{}\" já está na biblioteca, mas sem os scripts. Tire ele de lá e instale de novo pra guardar tudo junto.", m.name));
                }
            }
        }
        Ok(true)
    }

    /// A cópia da biblioteca, vista como a pasta mods/plugins de uma build.
    fn library_candidate(&self, m: &crate::mods::ModMeta) -> Option<crate::mods::Candidate> {
        let dir = crate::mods::files_dir(&self.store.data_dir, &m.id);
        crate::mods::scan_slot(&dir, &m.slot).into_iter().find(|c| c.key == m.key)
    }

    /// Todos os mods, um item cada, com a versão que vale e a mais nova publicada. Pra um mod da
    /// biblioteca a versão que vale é a dela (é a que vai pras builds); pros outros, a mais antiga
    /// que está numa build. Os plugins do próprio VISE ficam de fora: vêm e se atualizam com ele.
    /// Pergunta por vários repositórios ao mesmo tempo.
    fn ask_repos<'a>(&self, repos: &[&'a str], failed: &str) -> std::collections::HashMap<&'a str, Result<crate::mod_updates::Known, String>> {
        use crate::mod_updates as upd;
        let answers: std::collections::HashMap<&str, Result<upd::Known, String>> = std::thread::scope(|t| {
            let asked: Vec<_> = repos.iter().map(|r| (*r, t.spawn(move || upd::known_releases(&self.store.data_dir, r)))).collect();
            asked
                .into_iter()
                .map(|(r, h)| (r, h.join().unwrap_or_else(|_| Err("A consulta falhou.".into()))))
                .collect()
        });
        for (r, a) in &answers {
            if let Err(e) | Ok(upd::Known { missing: Some(e), .. }) = a {
                self.logger.info(failed, &format!("{}: {}", r, e), None);
            }
        }
        answers
    }

    /// O repositório que veio da tela. Igual ao que a build informa, não é guardado: se a build mudar, acompanha.
    fn with_build_repo(mut l: LauncherProfile, repo: Option<String>) -> LauncherProfile {
        if let Some(r) = repo {
            l.repo = None;
            if r != crate::build_updates::repo_of(&l) {
                l.repo = Some(r);
            }
        }
        l
    }

    /// Se há versão nova de cada build cadastrada. Só avisa: quem troca os arquivos é a pessoa.
    pub fn check_build_updates(&self) -> Vec<Value> {
        let builds: Vec<(LauncherProfile, String)> = self
            .store
            .get_config()
            .launchers
            .into_iter()
            .map(|l| { let r = crate::build_updates::repo_of(&l); (l, r) })
            .collect();
        let mut repos: Vec<&str> = builds.iter().map(|(_, r)| r.as_str()).filter(|r| !r.is_empty()).collect();
        repos.sort();
        repos.dedup();
        let answers = self.ask_repos(&repos, "BUILD_UPDATE_CHECK_FAILED");
        builds.iter().map(|(l, r)| crate::build_updates::report(l, answers.get(r.as_str()))).collect()
    }

    pub fn check_mod_updates(&self) -> Vec<Value> {
        use crate::mod_updates as upd;
        let cfg = self.store.get_config();
        let library = crate::mods::list(&self.store.data_dir);
        let places = self.mod_places(&cfg);
        // (chave, da biblioteca, repositório)
        let mut found: Vec<(String, Option<&crate::mods::ModMeta>, String)> = library
            .iter()
            .map(|m| (m.key.clone(), Some(m), upd::repo_of(&m.key, m.repo.as_deref())))
            .collect();
        for (_, c) in &places {
            if !c.key.starts_with("plugins:vise-") && !found.iter().any(|(k, _, _)| *k == c.key) {
                found.push((c.key.clone(), None, upd::repo_of(&c.key, None)));
            }
        }
        let mut repos: Vec<&str> = found.iter().map(|(_, _, r)| r.as_str()).filter(|r| !r.is_empty()).collect();
        repos.sort();
        repos.dedup();
        let answers = self.ask_repos(&repos, "MOD_UPDATE_CHECK_FAILED");

        let mut items: Vec<Value> = Vec::new();
        for (key, lib, repo) in &found {
            let recipe = upd::recipe(key, repo);
            let answer = answers.get(repo.as_str());
            let list: &[upd::Release] = match answer {
                Some(Ok(k)) => &k.releases,
                _ => &[],
            };
            let here: Vec<(&LauncherProfile, Option<String>)> = places
                .iter()
                .filter(|(_, c)| c.key == *key)
                .map(|(l, c)| (l, Self::candidate_version(c, recipe, list)))
                .collect();
            let have = match lib {
                Some(m) if m.slot == "vise" => m.version.clone(),
                Some(m) => self.library_candidate(m).and_then(|c| Self::candidate_version(&c, recipe, list)),
                None => Self::oldest(here.iter().filter_map(|(_, v)| v.clone())),
            };
            let newest = upd::newest(list);
            let (status, error) = match (answer, newest) {
                (None, _) => ("norepo", None),
                (Some(Err(e)), _) => ("error", Some(e.clone())),
                (Some(Ok(upd::Known { missing: Some(e), .. })), _) if have.is_none() => ("error", Some(e.clone())),
                (_, Some(r)) => (upd::state_of(have.as_deref(), r, recipe.is_some()), None),
                (_, None) => ("error", Some("Não achei nenhuma versão publicada.".into())),
            };
            let name = lib
                .map(|m| m.name.clone())
                .or_else(|| recipe.map(|s| s.name.to_string()))
                .or_else(|| places.iter().find(|(_, c)| c.key == *key).map(|(_, c)| c.name.clone()))
                .unwrap_or_else(|| key.clone());
            items.push(json!({
                "key": key,
                "name": name,
                "repo": repo,
                "libraryId": lib.map(|m| m.id.clone()),
                "installed": have,
                "latest": newest.map(|r| r.version()),
                "publishedAt": newest.map(|r| r.published_at.clone()),
                "status": status,
                "limited": error.as_deref().is_some_and(upd::is_limited),
                "error": error,
                "places": here.iter().map(|(l, v)| json!({ "launcherId": l.id, "launcherName": l.name, "version": v })).collect::<Vec<_>>()
            }));
        }
        items
    }

    fn candidate_version(c: &crate::mods::Candidate, recipe: Option<&crate::mod_updates::Source>, list: &[crate::mod_updates::Release]) -> Option<String> {
        crate::mod_updates::version_of(Path::new(&c.dir), c.binaries.first()?, recipe, list)
    }

    fn oldest(versions: impl Iterator<Item = String>) -> Option<String> {
        versions.min_by(|a, b| crate::mod_updates::compare(a, b))
    }

    pub fn open_mod_page(&self, input: &Value) -> Result<(), AppError> {
        let repo = Self::repo_input(input)?.filter(|r| !r.is_empty());
        let repo = repo.ok_or_else(|| AppError::new("ERR_INVALID_REPO", "Sem repositório", "Não há repositório cadastrado."))?;
        std::process::Command::new("explorer.exe")
            .arg(crate::mod_updates::releases_url(&repo))
            .spawn()
            .map_err(|e| AppError::from_io(e, "abrir a página de versões", None))?;
        Ok(())
    }

    fn catalog_error(e: String) -> AppError {
        AppError::new("ERR_CATALOG", "Não deu certo com o catálogo", e)
    }

    /// Os mods que as fontes publicam, pra escolher e instalar.
    pub fn mod_catalog(&self, live: bool) -> Result<Value, AppError> {
        let mut v = crate::catalog::list(&self.store.data_dir, live).map_err(Self::catalog_error)?;
        v["ok"] = json!(true);
        Ok(v)
    }

    /// Cadastra, liga, desliga ou tira uma fonte. "message" diz quando um site só deu pra atalho.
    pub fn change_mod_sources(&self, input: &Value) -> Result<Value, AppError> {
        use crate::catalog as cat;
        let data = &self.store.data_dir;
        let text = |k: &str| input.get(k).and_then(|v| v.as_str()).unwrap_or("");
        let mut out = json!({ "ok": true });
        match text("do") {
            "add" => {
                let (s, why) = cat::add(data, text("url"), text("name")).map_err(Self::catalog_error)?;
                out["source"] = json!(s);
                out["message"] = json!(why);
            }
            "enable" => cat::enable(data, text("id"), input["enabled"] == json!(true)).map_err(Self::catalog_error)?,
            "remove" => cat::remove(data, text("id")).map_err(Self::catalog_error)?,
            "restore" => cat::restore(data).map_err(Self::catalog_error)?,
            _ => return Err(Self::catalog_error("Pedido desconhecido.".into())),
        }
        Ok(out)
    }

    pub fn open_catalog_page(&self, input: &Value) -> Result<(), AppError> {
        let url = crate::catalog::clean_url(input.get("url").and_then(|v| v.as_str()).unwrap_or("")).map_err(Self::catalog_error)?;
        std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", &url])
            .spawn()
            .map_err(|e| AppError::from_io(e, "abrir a página", None))?;
        Ok(())
    }

    pub fn open_app_page(&self) -> Result<(), AppError> {
        std::process::Command::new("explorer.exe")
            .arg(format!("https://github.com/{}/releases", crate::app_update::REPO))
            .spawn()
            .map_err(|e| AppError::from_io(e, "abrir a página do YAGL", None))?;
        Ok(())
    }

    /// Só guarda o que difere do que o YAGL já conhece, pra uma lista nova valer pra quem não mexeu.
    fn unless_known(key: &str, repo: Option<String>) -> Option<String> {
        repo.filter(|r| *r != crate::mod_updates::repo_of(key, None))
    }

    /// O campo "repo" que veio da tela, já no formato de parse_repo. None se não veio.
    fn repo_input(input: &Value) -> Result<Option<String>, AppError> {
        match input.get("repo").and_then(|v| v.as_str()) {
            None => Ok(None),
            Some(t) => crate::mod_updates::parse_repo(t)
                .map(Some)
                .map_err(|e| AppError::new("ERR_INVALID_REPO", "Não entendi o repositório", e).with_suggestion("Se não há repositório, deixe o campo vazio.")),
        }
    }

    fn mod_update_error(e: String) -> AppError {
        AppError::new("ERR_MOD_UPDATE", "Não deu pra atualizar o mod", e)
            .with_suggestion("O mod continua como estava. Confira a internet, feche o jogo e tente de novo.")
    }

    /// Baixa a última versão de um mod e põe na biblioteca e em todas as builds onde ele está.
    pub fn install_mod_update(&self, input: &Value) -> Result<Value, AppError> {
        use crate::mod_updates as upd;
        let fail = Self::mod_update_error;
        let key = input.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let cfg = self.store.get_config();
        let lib = crate::mods::list(&self.store.data_dir).into_iter().find(|m| m.key == key);
        if let Some(m) = lib.as_ref().filter(|m| m.slot == "vise") {
            return self.update_script_mod(m);
        }
        let binary = lib
            .as_ref()
            .and_then(|m| self.library_candidate(m))
            .or_else(|| self.mod_places(&cfg).into_iter().map(|(_, c)| c).find(|c| c.key == key))
            .and_then(|c| c.binaries.first().cloned())
            .ok_or_else(|| fail("Não achei esse mod na biblioteca nem nas builds.".into()))?;
        let repo = upd::repo_of(&key, lib.as_ref().and_then(|m| m.repo.as_deref()));
        if repo.is_empty() {
            return Err(fail("Esse mod não tem repositório cadastrado.".into()));
        }
        self.fail_if_game_running(&cfg)?;

        let tmp = self.store.data_dir.join("tmp").join(format!("mod-update-{}", random_hex(6)));
        let result = (|| {
            let list = upd::fresh_releases(&self.store.data_dir, &repo).map_err(fail)?;
            let release = upd::newest(&list).ok_or_else(|| fail("Não achei nenhuma versão publicada.".into()))?;
            let file = match upd::recipe(&key, &repo) {
                Some(s) => upd::download(s, release, &tmp),
                None => upd::download_any(&repo, &binary, release, &tmp),
            }
            .map_err(fail)?;
            let unpacked = tmp.join("files");
            Self::unpack(&file, &binary, &unpacked)?;
            self.place_mod_update(&key, &repo, &list, &unpacked, &tmp)
        })();
        let _ = fs::remove_dir_all(&tmp);
        result
    }

    /// Um mod com scripts é trocado inteiro na biblioteca, com a config que já estava em uso. A build
    /// escolhida já muda; as outras, no próximo Jogar.
    fn update_script_mod(&self, m: &crate::mods::ModMeta) -> Result<Value, AppError> {
        let fail = Self::mod_update_error;
        let repo = crate::mod_updates::repo_of(&m.key, m.repo.as_deref());
        if repo.is_empty() {
            return Err(fail("Esse mod não tem repositório cadastrado.".into()));
        }
        let cfg = self.store.get_config();
        self.fail_if_game_running(&cfg)?;
        let mut r = self.scan_mods(&json!({ "repo": repo }))?;
        if let Some(names) = r["choose"].as_array() {
            // O mesmo arquivo de antes, que só muda o número no nome.
            let same = |n: &str| n.chars().filter(|c| !c.is_ascii_digit() && *c != '.').collect::<String>();
            let before = m.asset.as_deref().map(same);
            let hits: Vec<&str> = names.iter().filter_map(|n| n.as_str()).filter(|n| before.as_deref() == Some(same(n).as_str())).collect();
            let [one] = hits[..] else {
                return Err(fail("Não sei qual arquivo da versão nova é o seu. Instale de novo pelo repositório.".into()));
            };
            r = self.scan_mods(&json!({ "repo": repo, "asset": one }))?;
        }
        let none = vec![];
        let c = r["candidates"].as_array().unwrap_or(&none).iter().find(|c| c["key"] == json!(m.key));
        let c = c.ok_or_else(|| fail("O pacote da versão nova não tem esse mod onde eu esperava.".into()))?;
        let place = &c["places"][0];
        let new = self.import_mod(&json!({ "dir": place["dir"], "key": m.key, "sourceLabel": place["launcherName"], "version": c["version"], "asset": c["asset"] }))?;
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pid) = &cfg.selected_profile_id {
            self.apply_mods_unlocked(&cfg, pid, false)?;
        }
        let on = |l: &&LauncherProfile| crate::mods::status_in(&self.store.data_dir, Path::new(l.launcher_dir.trim()), &new) == "on";
        let builds: Vec<String> = cfg.launchers.iter().filter(on).map(|l| l.name.clone()).collect();
        Ok(json!({ "name": new.name, "from": m.version, "to": new.version, "builds": builds, "failed": [], "files": 0 }))
    }

    /// Um .zip vira a pasta com o conteúdo; uma DLL/ASI solta vai pra pasta com o nome dela.
    fn unpack(file: &Path, name: &str, to: &Path) -> Result<(), AppError> {
        if file.extension().is_some_and(|e| e == "zip") {
            extract_zip_safe(file, to)?;
            return Ok(());
        }
        fs::create_dir_all(to)
            .and_then(|_| fs::rename(file, to.join(name)))
            .map_err(|e| Self::mod_update_error(e.to_string()))
    }

    /// A parte sem rede de install_mod_update. Confere tudo antes de mexer: um mod da biblioteca
    /// tem uma versão só, então ou serve em todas as builds dele ou nada muda. Fora da biblioteca
    /// cada build é independente, e as que não servem voltam em "failed".
    fn place_mod_update(
        &self,
        key: &str,
        repo: &str,
        list: &[crate::mod_updates::Release],
        unpacked: &Path,
        tmp: &Path,
    ) -> Result<Value, AppError> {
        use crate::mod_updates as upd;
        let fail = Self::mod_update_error;
        let _guard = self.op_lock.lock().unwrap_or_else(|e| e.into_inner());
        let cfg = self.store.get_config();
        self.fail_if_game_running(&cfg)?;
        let release = upd::newest(list).ok_or_else(|| fail("Não achei nenhuma versão publicada.".into()))?;
        let recipe = upd::recipe(key, repo);
        let behind = |c: &crate::mods::Candidate| {
            upd::state_of(Self::candidate_version(c, recipe, list).as_deref(), release, recipe.is_some()) == "update"
        };
        let places: Vec<_> = self.mod_places(&cfg).into_iter().filter(|(_, c)| c.key == key).collect();
        let lib = crate::mods::list(&self.store.data_dir).into_iter().find(|m| m.key == key);
        let lib_cand = lib.as_ref().and_then(|m| self.library_candidate(m));
        let before = match &lib_cand {
            Some(c) => Self::candidate_version(c, recipe, list),
            None => Self::oldest(places.iter().filter_map(|(_, c)| Self::candidate_version(c, recipe, list))),
        };
        if upd::state_of(before.as_deref(), release, recipe.is_some()) == "unknown" {
            return Err(fail("Não reconheço a versão instalada (pode ser modificada), então não troco por cima dela.".into()));
        }
        let first = lib_cand.as_ref().or(places.first().map(|(_, c)| c));
        let binary = first
            .and_then(|c| c.binaries.first().cloned())
            .ok_or_else(|| fail("Não achei esse mod na biblioteca nem nas builds.".into()))?;
        let name = lib
            .as_ref()
            .map(|m| m.name.clone())
            .or_else(|| recipe.map(|s| s.name.to_string()))
            .or_else(|| first.map(|c| c.name.clone()))
            .unwrap_or_default();
        let prepare = |build: &Path| match recipe {
            Some(s) => upd::prepare(s, unpacked, build),
            None => upd::prepare_any(key, &binary, release.version(), unpacked, build),
        };

        let mut ready = Vec::new();
        let mut failed: Vec<(String, String)> = Vec::new();
        for (l, _) in places.iter().filter(|(_, c)| behind(c)) {
            match prepare(Path::new(l.launcher_dir.trim())) {
                Ok(r) => ready.push((l, r)),
                Err(e) if lib.is_some() => return Err(fail(format!("Em \"{}\": {}", l.name, e))),
                Err(e) => failed.push((l.name.clone(), e)),
            }
        }
        // A cópia da biblioteca é atualizada a partir dela mesma, pra config guardada não mudar.
        // Um mod com receita só tem como ir pra uma build com VISE, então a biblioteca copia de lá.
        let stage = tmp.join("biblioteca");
        let update_lib = lib.as_ref().zip(lib_cand.as_ref()).filter(|(_, c)| behind(c));
        if let Some((m, c)) = update_lib {
            if recipe.is_none() {
                for e in &c.entries {
                    crate::mods::copy_tree(&Path::new(&c.dir).join(e), &stage.join(&m.slot).join(e)).map_err(Self::mods_error)?;
                }
                prepare(&stage).and_then(|r| r.commit()).map_err(fail)?;
            } else if places.is_empty() {
                return Err(fail("Ele não está em nenhuma build agora. Ligue num perfil, use Só aplicar e atualize de novo.".into()));
            }
        }

        let mut version = release.version().to_string();
        let mut files = 0;
        let mut done: Vec<String> = Vec::new();
        for (l, r) in &ready {
            match r.commit() {
                Ok(n) => {
                    files += n;
                    version = r.version.clone();
                    done.push(l.name.clone());
                }
                Err(e) => failed.push((l.name.clone(), e)),
            }
        }
        if done.is_empty() && !failed.is_empty() {
            return Err(fail(format!("Em \"{}\": {}", failed[0].0, failed[0].1)));
        }
        // A DLL da biblioteca é a que vale no Jogar: sem isto a versão antiga voltaria.
        if let Some((m, _)) = update_lib {
            let fresh = match recipe {
                None => crate::mods::scan_slot(&stage.join(&m.slot), &m.slot).into_iter().find(|c| c.key == key),
                Some(_) => self.mod_places(&cfg).into_iter().map(|(_, c)| c).find(|c| c.key == key && !behind(c)),
            }
            .ok_or_else(|| fail("Não achei a versão nova pra guardar na biblioteca.".into()))?;
            crate::mods::import(&self.store.data_dir, &fresh, None, &m.source, None).map_err(Self::mods_error)?;
        }
        self.logger.info(
            "MOD_UPDATED",
            &format!("{} {} -> {} em {:?} ({} arquivo(s)).", name, before.as_deref().unwrap_or("?"), version, done, files),
            None,
        );
        Ok(json!({
            "name": name,
            "from": before,
            "to": version,
            "builds": done,
            "failed": failed.iter().map(|(n, e)| json!({ "launcherName": n, "error": e })).collect::<Vec<_>>(),
            "files": files
        }))
    }

    /// Baixa a última versão de um repositório pra pasta de chegada, pronta pra scan_source.
    /// Err(nomes) dentro do Ok: há mais de um arquivo e a pessoa precisa escolher.
    fn fetch_mod(&self, repo: &str, wanted: Option<&str>, dest: &Path) -> Result<Result<String, Vec<String>>, AppError> {
        use crate::mod_updates as upd;
        let fail = |e: String| AppError::new("ERR_MOD_DOWNLOAD", "Não deu pra baixar o mod", e);
        let list = upd::fresh_releases(&self.store.data_dir, repo).map_err(fail)?;
        let release = upd::newest(&list).ok_or_else(|| fail("Não achei nenhuma versão publicada.".into()))?;
        let (asset, sha) = match upd::pick_new(repo, release, wanted).map_err(fail)? {
            upd::Pick::One(a, sha) => (a, sha),
            upd::Pick::Many(names) => return Ok(Err(names)),
        };
        let tmp = self.store.data_dir.join("tmp").join(format!("mod-novo-{}", random_hex(6)));
        let result = (|| {
            let file = upd::fetch(asset, &sha, &tmp).map_err(fail)?;
            let unpacked = tmp.join("files");
            Self::unpack(&file, &asset.name, &unpacked)?;
            upd::library_layout(repo, &unpacked, dest).map_err(fail)
        })();
        let _ = fs::remove_dir_all(&tmp);
        result.map(|_| Ok(release.version().to_string()))
    }

    /// Tem versão nova do YAGL? Sem rede ou sem release publicada, "error" diz o motivo.
    pub fn check_app_update(&self) -> Value {
        use crate::{app_update as app, mod_updates as upd};
        let page = format!("https://github.com/{}/releases", app::REPO);
        let tag = upd::latest_tag(app::REPO).and_then(|t| t.ok_or_else(|| "O YAGL ainda não publicou versões.".into()));
        let tag = match tag {
            Ok(t) => t,
            Err(e) => {
                self.logger.info("APP_UPDATE_CHECK_FAILED", &e, None);
                return json!({ "current": app::VERSION, "status": "error", "limited": upd::is_limited(&e), "error": e, "page": page });
            }
        };
        match app::newer_tag(app::VERSION, &tag) {
            Some(v) => {
                // A data é só um detalhe: sem ela, o aviso sai do mesmo jeito.
                let date = upd::releases_at(&self.store.data_dir, app::REPO, Some(&tag))
                    .ok()
                    .and_then(|l| l.into_iter().find(|r| r.tag_name == tag))
                    .map(|r| r.published_at);
                json!({ "current": app::VERSION, "status": "update", "latest": v, "publishedAt": date, "page": page })
            }
            None => json!({ "current": app::VERSION, "status": "current", "page": page }),
        }
    }

    /// Troca o exe do YAGL pela última versão. Quem reabre é a janela.
    pub fn install_app_update(&self) -> Result<Value, AppError> {
        use crate::app_update as app;
        let fail = |e: String| {
            AppError::new("ERR_APP_UPDATE", "Não deu pra atualizar o YAGL", e)
                .with_suggestion("O YAGL continua na versão de antes. Dá pra baixar o YAGL.exe pela página de versões.")
        };
        // Com o jogo aberto o YAGL está contando as horas: reabrir agora perderia a sessão.
        self.fail_if_game_running(&self.store.get_config())?;
        let list = crate::mod_updates::fresh_releases(&self.store.data_dir, app::REPO).map_err(fail)?;
        let r = app::newer(app::VERSION, &list).ok_or_else(|| fail("Você já está na última versão.".into()))?;
        let exe = std::env::current_exe().map_err(|e| fail(e.to_string()))?;
        let tmp = self.store.data_dir.join("tmp").join(format!("yagl-{}", random_hex(6)));
        let result = app::download(r, &tmp).and_then(|f| app::swap_exe(&exe, &f));
        let _ = fs::remove_dir_all(&tmp);
        result.map_err(fail)?;
        self.logger.info("APP_UPDATED", &format!("YAGL {} -> {}.", app::VERSION, r.version()), None);
        Ok(json!({ "from": app::VERSION, "to": r.version() }))
    }

    /// Pede pro jogo fechar, como o X da janela (sem matar o processo).
    pub fn close_game(&self) -> Result<Value, AppError> {
        let cfg = self.store.get_config();
        let running = detect_running_game_processes(&self.resolve_launcher_exe(&cfg));
        if running.is_empty() {
            return Ok(json!({ "closed": [], "message": "O jogo já está fechado." }));
        }
        request_close_processes(&running);
        self.logger.info("GAME_CLOSE_REQUESTED", &format!("Pedido de fechar: {}.", running.join(", ")), None);
        Ok(json!({ "closed": running }))
    }
}

// ---------------------------------------------------------------------------
// Fotos: o que a pessoa pôr em <dados>\imagens e as capturas do jogo viram fundo da tela Jogar.
// ---------------------------------------------------------------------------
pub fn photo_content_type(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    if n.contains('/') || n.contains('\\') || n.contains("..") || n.starts_with('.') {
        return None;
    }
    match n.rsplit('.').next()? {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        _ => None,
    }
}

impl SaveSwitcher {
    pub fn photos_dir(&self) -> PathBuf {
        self.store.data_dir.join("imagens")
    }

    pub fn list_photos(&self) -> Vec<String> {
        let dir = self.photos_dir();
        let _ = fs::create_dir_all(&dir);
        let mut out: Vec<String> = fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .filter(|n| photo_content_type(n).is_some())
                    .collect()
            })
            .unwrap_or_default();
        out.sort_by_key(|n| n.to_lowercase());
        out.extend(self.game_captures().into_iter().map(|(name, _)| name));
        out
    }

    /// Onde os ports guardam capturas e fotos: na pasta da build, em data, ou em Imagens\<jogo>.
    fn capture_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        for l in &self.store.get_config().launchers {
            let dir = l.launcher_dir.trim();
            if dir.is_empty() { continue; }
            dirs.push(Path::new(dir).join("screenshots"));
            dirs.push(Path::new(dir).join("data").join("screenshots"));
        }
        if let Some(home) = std::env::var_os("USERPROFILE") {
            for e in fs::read_dir(Path::new(&home).join("Pictures")).into_iter().flatten().flatten() {
                let n = e.file_name().to_string_lossy().to_lowercase();
                if ["tequila", "grand theft auto vi", "gta vi", "gtavi", "gta6", "vodka", "larp"].iter().any(|k| n.starts_with(k)) {
                    dirs.push(e.path());
                }
            }
        }
        dirs.sort();
        dirs.dedup();
        dirs
    }

    /// As 24 capturas mais novas do jogo: (nome usado na página, arquivo). Só lê, nunca copia nem apaga.
    fn game_captures(&self) -> Vec<(String, PathBuf)> {
        let mut found: Vec<(std::time::SystemTime, String, PathBuf)> = Vec::new();
        for (i, dir) in self.capture_dirs().iter().enumerate() {
            for e in fs::read_dir(dir).into_iter().flatten().flatten() {
                let file = e.file_name().to_string_lossy().to_string();
                let Ok(meta) = e.metadata() else { continue };
                if !meta.is_file() || photo_content_type(&file).is_none() { continue; }
                found.push((meta.modified().unwrap_or(std::time::UNIX_EPOCH), format!("captura-{i}-{file}"), e.path()));
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0));
        found.into_iter().take(24).map(|(_, name, path)| (name, path)).collect()
    }

    /// (tipo, bytes) de uma foto pelo nome: da pasta imagens, ou uma das capturas da lista.
    pub fn photo(&self, name: &str) -> Option<(&'static str, Vec<u8>)> {
        let ctype = photo_content_type(name)?;
        if name.starts_with("captura-") {
            if let Some((_, path)) = self.game_captures().into_iter().find(|(n, _)| n == name) {
                return fs::read(path).ok().map(|b| (ctype, b));
            }
        }
        fs::read(self.photos_dir().join(name)).ok().map(|b| (ctype, b))
    }
}

// ---------------------------------------------------------------------------
// Abrir o jogo direto (sem a janela do launcher do port)
// ---------------------------------------------------------------------------
impl SaveSwitcher {
    fn running_and_learn(&self, resolved_exe: &str) -> Vec<String> {
        let running = detect_running_game_processes(resolved_exe);
        self.learn_direct_launch(&running);
        running
    }

    fn mark_recipe_seen(&self, pid: u32) {
        self.recipe_watch.lock().unwrap_or_else(|e| e.into_inner()).1.insert(pid);
    }

    /// Quando um vodka.exe/larp.exe aberto pelo launcher está rodando, copia
    /// como ele foi aberto para a build dele. Olha no máximo a cada 20 s e
    /// cada processo uma vez só.
    pub fn learn_direct_launch(&self, running: &[String]) {
        let has_game = running
            .iter()
            .any(|n| crate::direct_launch::GAME_EXES.contains(&n.to_lowercase().as_str()));
        if !has_game {
            return;
        }
        {
            let mut w = self.recipe_watch.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(t) = w.0 {
                if t.elapsed() < std::time::Duration::from_secs(20) {
                    return;
                }
            }
            w.0 = Some(Instant::now());
        }
        let me = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
        for g in crate::direct_launch::running_games() {
            if self.recipe_watch.lock().unwrap_or_else(|e| e.into_inner()).1.contains(&g.pid) {
                continue;
            }
            if g.parent_name.to_lowercase() == me {
                // Fomos nós que abrimos: nada novo para aprender.
                self.mark_recipe_seen(g.pid);
                continue;
            }
            let Ok(_guard) = self.op_lock.try_lock() else {
                return;
            };
            let mut cfg = self.store.get_config();
            let exe_norm = normalize_win_path(&g.path);
            let best = cfg
                .launchers
                .iter()
                .enumerate()
                .filter_map(|(i, l)| {
                    let d = normalize_win_path(&l.launcher_dir);
                    (!d.is_empty() && exe_norm.starts_with(&format!("{}\\", d))).then_some((i, d.len()))
                })
                .max_by_key(|(_, len)| *len)
                .map(|(i, _)| i);
            let Some(idx) = best else {
                self.mark_recipe_seen(g.pid);
                continue;
            };
            let scratch = self.store.data_dir.join("tmp");
            match crate::direct_launch::capture(g.pid, &scratch, &Utc::now().to_rfc3339()) {
                Ok(recipe) => {
                    self.mark_recipe_seen(g.pid);
                    let same = cfg.launchers[idx]
                        .direct_launch
                        .as_ref()
                        .map(|o| o.exe == recipe.exe && o.args == recipe.args && o.env == recipe.env)
                        .unwrap_or(false);
                    if !same {
                        let name = cfg.launchers[idx].name.clone();
                        let vars = recipe.env.len();
                        cfg.launchers[idx].direct_launch = Some(recipe);
                        if self.store.save_config(&cfg).is_ok() {
                            self.logger.info(
                                "DIRECT_LAUNCH_LEARNED",
                                &format!("Copiei como o launcher abre \"{}\" ({} configurações). O Jogar agora abre direto.", name, vars),
                                None,
                            );
                        }
                    }
                }
                Err(e) => {
                    self.mark_recipe_seen(g.pid);
                    self.logger.warn("DIRECT_LAUNCH_CAPTURE", &format!("Não copiei a receita: {}", e), None);
                }
            }
        }
    }

    /// Abre o jogo direto só se a build pediu isso ("direct") e tem receita.
    /// O padrão é o launcher da build, que lê a config dela: o YAGL não força nada.
    /// Devolve None quando é para usar o launcher.
    fn try_direct_launch(&self, cfg: &crate::store::AppConfig) -> Option<Result<(String, u32), String>> {
        let id = cfg.selected_launcher_id.as_ref()?;
        let l = cfg.launchers.iter().find(|l| &l.id == id)?;
        if l.launch_mode != "direct" {
            return None;
        }
        let recipe = l.direct_launch.as_ref()?;
        if !Path::new(&recipe.exe).exists() {
            return None;
        }
        Some(
            crate::direct_launch::launch(recipe, Path::new(l.launcher_dir.trim()))
                .map(|pid| (l.name.clone(), pid)),
        )
    }
}

fn steam_deck_preset(cfg: &AppConfig) -> crate::resolution::Deck {
    crate::resolution::Deck {
        resolution: crate::resolution::normalize_resolution(&cfg.steam_deck_resolution)
            .unwrap_or_else(|| crate::resolution::DEFAULT_RESOLUTION.into()),
        upscaler_mode: crate::resolution::normalize_upscaler_mode(&cfg.steam_deck_upscaler_mode).unwrap_or_default(),
    }
}

#[cfg(test)]
mod mod_tests {
    use super::*;
    use crate::mod_updates::Release;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn put(p: PathBuf, text: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    fn read(p: PathBuf) -> String {
        fs::read_to_string(p).unwrap()
    }
    fn release(tag: &str) -> Release {
        serde_json::from_value(json!({ "tag_name": tag })).unwrap()
    }

    /// Duas builds com o Rain 1.0.0. A escolhida é a "a".
    fn setup() -> (Temp, SaveSwitcher) {
        let t = Temp(std::env::temp_dir().join(format!("yagl-sw-{}", random_hex(6))));
        let builds: Vec<Value> = ["a", "b"]
            .iter()
            .map(|id| {
                put(t.0.join(id).join("mods/Rain.dll"), "Rain 1.0.0\0");
                put(t.0.join(id).join("mods/Rain.ini"), "padrao");
                json!({ "id": id, "name": id.to_uppercase(), "launcherDir": t.0.join(id), "launcherExe": "yagl-teste-nada.exe" })
            })
            .collect();
        put(
            t.0.join("data/config.json"),
            &json!({ "launchers": builds, "selectedLauncherId": "a", "launcherDir": t.0.join("a"), "launcherExe": "yagl-teste-nada.exe", "selectedProfileId": "p" }).to_string(),
        );
        put(
            t.0.join("data/profiles/p/meta.json"),
            &json!({ "id": "p", "name": "P", "createdAt": "", "updatedAt": "" }).to_string(),
        );
        let sw = SaveSwitcher::new(Some(t.0.join("data"))).unwrap();
        (t, sw)
    }
    #[test]
    fn turning_steam_deck_off_gives_lmb_toml_back_in_every_build() {
        let (t, sw) = setup();
        let toml = "[display]\nresolution = \"2560x1440\"\n";
        let on = crate::resolution::Deck::default();
        for id in ["a", "b"] {
            put(t.0.join(id).join("lmb.toml"), toml);
            crate::resolution::apply(&t.0.join(id), &t.0.join("nada.ini"), Some(&on)).unwrap();
            assert!(read(t.0.join(id).join("lmb.toml")).contains("1920x1200"));
        }
        sw.update_settings(&json!({ "steamDeck": true })).unwrap();
        sw.update_settings(&json!({ "steamDeck": false })).unwrap();
        for id in ["a", "b"] {
            assert_eq!(read(t.0.join(id).join("lmb.toml")), toml, "{id}");
        }
    }

    fn import(sw: &SaveSwitcher, t: &Temp, extra: Value) -> crate::mods::ModMeta {
        let mut body = json!({ "dir": t.0.join("a/mods"), "key": "mods:rain", "sourceLabel": "A" });
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        sw.import_mod(&body).unwrap()
    }
    fn package(t: &Temp) -> PathBuf {
        put(t.0.join("zip/mods/Rain.dll"), "Rain 1.1.0\0");
        put(t.0.join("zip/mods/Rain.ini"), "novo padrao");
        t.0.join("zip")
    }

    #[test]
    fn a_mod_does_not_enter_a_build_it_was_not_meant_for() {
        let (t, sw) = setup();
        let m = import(&sw, &t, json!({ "builds": ["b"] }));
        assert_eq!(m.builds.as_deref(), Some(&["b".to_string()][..]));
        sw.apply_mods_now().unwrap();
        assert!(!t.0.join("a/mods/Rain.dll").exists());
        assert!(t.0.join("b/mods/Rain.dll").exists());

        // Escolher as builds de novo já arruma a build em uso.
        let m = sw.update_mod(&m.id, &json!({ "builds": null })).unwrap();
        assert_eq!(m.builds, None);
        assert_eq!(read(t.0.join("a/mods/Rain.dll")), "Rain 1.0.0\0");
        assert_eq!(sw.update_mod(&m.id, &json!({ "builds": [] })).unwrap().builds, None);
        assert_eq!(sw.update_mod(&m.id, &json!({ "builds": ["b", "sumiu"] })).unwrap().builds, Some(vec!["b".to_string()]));
        assert_eq!(sw.update_mod(&m.id, &json!({ "name": "Chuva" })).unwrap().builds, Some(vec!["b".to_string()]));
    }

    #[test]
    fn one_update_reaches_the_library_and_every_build() {
        let (t, sw) = setup();
        let m = import(&sw, &t, json!({}));
        let lib = crate::mods::files_dir(&sw.store.data_dir, &m.id);
        fs::write(lib.join("Rain.ini"), "minha config").unwrap();
        let list = [release("v1.0.0"), release("v1.1.0")];
        let r = sw.place_mod_update("mods:rain", "a/b", &list, &package(&t), &t.0.join("tmp")).unwrap();
        assert_eq!((r["from"].as_str(), r["to"].as_str()), (Some("1.0.0"), Some("1.1.0")));
        assert_eq!(r["builds"], json!(["A", "B"]));
        for d in [t.0.join("a/mods"), t.0.join("b/mods"), lib.clone()] {
            assert_eq!(read(d.join("Rain.dll")), "Rain 1.1.0\0", "{}", d.display());
        }
        assert_eq!(read(lib.join("Rain.ini")), "minha config");
        assert_eq!(read(t.0.join("b/mods/Rain.ini")), "padrao");
        assert_eq!(crate::mods::list(&sw.store.data_dir)[0].source, "A");
    }

    #[test]
    fn a_mod_that_is_off_everywhere_is_updated_in_the_library() {
        let (t, sw) = setup();
        let m = import(&sw, &t, json!({}));
        fs::remove_file(t.0.join("a/mods/Rain.dll")).unwrap();
        fs::remove_file(t.0.join("b/mods/Rain.dll")).unwrap();
        let list = [release("v1.0.0"), release("v1.1.0")];
        let r = sw.place_mod_update("mods:rain", "a/b", &list, &package(&t), &t.0.join("tmp")).unwrap();
        assert_eq!(r["builds"], json!([]));
        assert_eq!(read(crate::mods::files_dir(&sw.store.data_dir, &m.id).join("Rain.dll")), "Rain 1.1.0\0");
        assert!(!t.0.join("a/mods/Rain.dll").exists());
    }

    #[test]
    fn adding_a_download_keeps_the_settings_already_in_use() {
        let (t, sw) = setup();
        fs::write(t.0.join("a/mods/Rain.ini"), "minha config").unwrap();
        let zip = package(&t).join("mods");
        let body = json!({ "dir": zip, "key": "mods:rain", "sourceLabel": "a/b 1.1.0", "repo": "a/b" });
        let m = sw.import_mod(&body).unwrap();
        let lib = crate::mods::files_dir(&sw.store.data_dir, &m.id);
        assert_eq!(read(lib.join("Rain.dll")), "Rain 1.1.0\0");
        assert_eq!(read(lib.join("Rain.ini")), "minha config");
        sw.apply_mods_now().unwrap();
        assert_eq!(read(t.0.join("a/mods/Rain.ini")), "minha config");

        // De novo por cima do que já está na biblioteca: a config de lá também fica.
        fs::write(lib.join("Rain.ini"), "mudei").unwrap();
        sw.import_mod(&body).unwrap();
        assert_eq!(read(lib.join("Rain.ini")), "mudei");
        // Já trazer de uma build é pra vir como está nela.
        import(&sw, &t, json!({}));
        assert_eq!(read(lib.join("Rain.ini")), "minha config");
    }

    #[test]
    fn a_changed_mod_is_never_replaced() {
        let (t, sw) = setup();
        fs::write(t.0.join("a/mods/Rain.dll"), "Rain 1.0.0-meu\0").unwrap();
        import(&sw, &t, json!({}));
        let list = [release("v1.0.0"), release("v1.1.0")];
        let e = sw.place_mod_update("mods:rain", "a/b", &list, &package(&t), &t.0.join("tmp")).unwrap_err();
        assert!(e.payload.message.contains("modificada"), "{}", e.payload.message);
        assert_eq!(read(t.0.join("a/mods/Rain.dll")), "Rain 1.0.0-meu\0");
        assert_eq!(read(t.0.join("b/mods/Rain.dll")), "Rain 1.0.0\0");
    }
}

#[cfg(test)]
pub(crate) static TEST_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod clone_and_rename_tests {
    use super::*;

    struct Temp(PathBuf, #[allow(dead_code)] std::sync::MutexGuard<'static, ()>);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn ok<T>(r: Result<T, AppError>) -> T {
        r.unwrap_or_else(|e| panic!("{}", e.to_response_json()))
    }

    fn setup(name: &str) -> (Temp, SaveSwitcher, PathBuf, String, String) {
        let one = TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("yagl-cr-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&root);
        std::env::set_var("GTAVI_SWITCHER_MERITLINE_ACH_DIR", root.join("meritline"));

        let build_dir = root.join("LmbBuild-0.8.1");
        let saves = build_dir.join(r"data\7952987A\saves");
        let mods = build_dir.join("mods");
        let logs = build_dir.join("logs");
        fs::create_dir_all(saves.join("0009000000000001")).unwrap();
        fs::write(saves.join(r"0009000000000001\slot.bin"), "save-data").unwrap();
        fs::create_dir_all(&mods).unwrap();
        fs::write(mods.join("local_achievements.dll"), "dll").unwrap();
        fs::write(mods.join("local_achievements.pak"), "pak").unwrap();
        fs::create_dir_all(&logs).unwrap();
        fs::write(logs.join("old.log"), "log-line").unwrap();
        fs::write(build_dir.join("launch-test.cmd"), "exe").unwrap();
        fs::write(build_dir.join("lmb.toml"), "ok = true\n").unwrap();

        let sw = ok(SaveSwitcher::new(Some(root.join("app"))));
        let launcher = ok(sw.create_launcher(&json!({
            "name": "LMB 0.8.1",
            "launcherDir": build_dir,
            "launcherExe": "launch-test.cmd",
            "gameSaveDir": saves
        })));
        let prof = ok(sw.create_profile(&json!({
            "name": "Perin",
            "sourceMode": "current_game"
        })));
        let pid = prof["profile"]["id"].as_str().unwrap().to_string();
        let mut sw_res = ok(sw.switch_profile(&pid, &json!({})));
        if sw_res["requiresConfirmation"] == true {
            sw_res = ok(sw.switch_profile(&pid, &json!({ "resolution": "backup_and_replace" })));
        }
        assert_eq!(sw_res["requiresConfirmation"], false);
        (Temp(root, one), sw, build_dir, launcher.id, pid)
    }

    #[test]
    fn cloning_build_with_folder_duplicates_and_skips_junctions_and_logs() {
        let (_t, sw, build_dir, lid, _) = setup("clone-folder");
        let chk = ok(sw.check_duplicate_launcher(
            &lid,
            &json!({
                "name": "LMB 0.8.1 Isolada",
                "duplicateFolder": true,
                "folderName": "LmbBuild-0.8.1-isolada",
                "includeMods": true,
                "includeData": true,
                "includeLogs": false
            }),
        ));
        assert_eq!(chk["ok"], true);
        assert_eq!(chk["canProceed"], true);
        assert!(chk["skippedJunctions"].as_array().unwrap().len() >= 2);

        let res = ok(sw.duplicate_launcher_with_options(
            &lid,
            &json!({
                "name": "LMB 0.8.1 Isolada",
                "duplicateFolder": true,
                "folderName": "LmbBuild-0.8.1-isolada",
                "includeMods": true,
                "includeData": true,
                "includeLogs": false
            }),
        ));
        assert_eq!(res["duplicatedFolder"], true);
        let new_dir = build_dir.parent().unwrap().join("LmbBuild-0.8.1-isolada");
        assert!(new_dir.join("launch-test.cmd").is_file());
        assert!(new_dir.join("lmb.toml").is_file());
        assert!(new_dir.join("mods/local_achievements.dll").is_file());
        // Logs skipped when includeLogs = false
        assert!(!new_dir.join("logs").exists());
        // Junctions were skipped, NOT copied or dereferenced
        assert!(!new_dir.join(r"data\7952987A\saves").exists());
        assert!(!new_dir.join(r"mods\Local-interactives").exists());
        // New launcher points to new dir and adjusted gameSaveDir
        assert_eq!(
            normalize_win_path(res["launcher"]["launcherDir"].as_str().unwrap()),
            normalize_win_path(&new_dir.to_string_lossy())
        );
        assert_eq!(
            normalize_win_path(res["launcher"]["gameSaveDir"].as_str().unwrap()),
            normalize_win_path(&new_dir.join(r"data\7952987A\saves").to_string_lossy())
        );
    }

    #[test]
    fn renaming_build_folder_updates_all_sharing_builds() {
        let (_t, sw, build_dir, lid, _) = setup("rename-build");
        // Clone entry-only so two builds share the same folder
        let entry_clone = ok(sw.duplicate_launcher(&lid, Some("LMB 0.8.1 Alt")));

        let bad = ok(sw.check_rename_launcher_folder(&lid, "bad:name"));
        assert_eq!(bad["canProceed"], false);

        let chk = ok(sw.check_rename_launcher_folder(&lid, "LmbBuild-Clean"));
        assert_eq!(chk["canProceed"], true);
        assert_eq!(chk["affectedLaunchers"].as_array().unwrap().len(), 2);

        let res = ok(sw.rename_launcher_folder(&lid, "LmbBuild-Clean"));
        let new_dir = build_dir.parent().unwrap().join("LmbBuild-Clean");
        assert!(!build_dir.exists());
        assert!(new_dir.join("launch-test.cmd").is_file());
        assert_eq!(res["updatedLaunchers"].as_array().unwrap().len(), 2);

        let cfg = sw.store.get_config();
        for id in [&lid, &entry_clone.id] {
            let l = cfg.launchers.iter().find(|x| &x.id == id).unwrap();
            assert_eq!(
                normalize_win_path(&l.launcher_dir),
                normalize_win_path(&new_dir.to_string_lossy())
            );
            assert_eq!(
                normalize_win_path(&l.game_save_dir),
                normalize_win_path(&new_dir.join(r"data\7952987A\saves").to_string_lossy())
            );
        }
    }

    #[test]
    fn renaming_profile_folder_relinks_junctions_and_updates_config_and_backups() {
        let (_t, sw, build_dir, _lid, old_pid) = setup("rename-profile");
        let _bak = ok(sw.create_manual_backup(&json!({ "target": "profile", "profileId": old_pid })));

        // Rejects invalid characters
        let bad = ok(sw.check_rename_profile_folder(&old_pid, "perin com espaco"));
        assert_eq!(bad["canProceed"], false);

        let chk = ok(sw.check_rename_profile_folder(&old_pid, "perin-limpo"));
        assert_eq!(chk["canProceed"], true);
        assert!(chk["junctionsToRelink"].as_array().unwrap().len() >= 3);
        assert!(chk["backupsToUpdate"].as_u64().unwrap() >= 1);

        let res = ok(sw.rename_profile_folder(&old_pid, "perin-limpo"));
        assert_eq!(res["newId"], "perin-limpo");
        assert!(!sw.store.get_profile_root(&old_pid).exists());
        assert!(sw.store.get_profile_root("perin-limpo").join("meta.json").is_file());

        // All active junctions now point to perin-limpo
        let new_root = sw.store.get_profile_root("perin-limpo");
        let save_j = ok(inspect_path(&build_dir.join(r"data\7952987A\saves")));
        assert_eq!(save_j.kind, "junction");
        assert_eq!(
            normalize_win_path(save_j.target.as_deref().unwrap()),
            normalize_win_path(&new_root.join("save").to_string_lossy())
        );
        let local_j = ok(inspect_path(&build_dir.join(r"mods\Local-interactives")));
        assert_eq!(local_j.kind, "junction");
        assert_eq!(
            normalize_win_path(local_j.target.as_deref().unwrap()),
            normalize_win_path(&new_root.join(r"achievements\Local-interactives").to_string_lossy())
        );

        // Config and backups updated
        let cfg = sw.store.get_config();
        assert_eq!(cfg.active_profile_id.as_deref(), Some("perin-limpo"));
        assert_eq!(cfg.selected_profile_id.as_deref(), Some("perin-limpo"));
        let baks = ok(sw.store.list_backups_raw());
        assert!(baks.iter().any(|b| b.profile_id.as_deref() == Some("perin-limpo")));
    }

    #[test]
    fn deleting_build_with_backup_zip_preserves_profile_and_restores_cleanly() {
        let (_t, sw, build_dir, lid, pid) = setup("delete-restore-zip");
        // Excluir build + pasta no disco + desvincular saves + backup .zip
        let chk = ok(sw.check_delete_launcher(
            &lid,
            &json!({
                "deleteFolder": true,
                "deleteSaves": true,
                "deleteAchievements": true,
                "createBackup": true
            }),
        ));
        assert_eq!(chk["canProceed"], true);

        let del = ok(sw.delete_launcher_with_options(
            &lid,
            &json!({
                "deleteFolder": true,
                "deleteSaves": true,
                "deleteAchievements": true,
                "createBackup": true
            }),
        ));
        assert_eq!(del["deletedFolder"], true);
        let zip_path = del["backupZipPath"].as_str().unwrap().to_string();
        assert!(Path::new(&zip_path).is_file());
        assert!(!build_dir.exists());

        // CRÍTICO: os arquivos reais do perfil no AppData sobreviveram intactos (junction foi só desvinculada)!
        assert!(sw.store.get_profile_save_dir(&pid).join(r"0009000000000001\slot.bin").is_file());
        assert!(sw.store.get_config().launchers.is_empty());

        // Agora restaura a partir do .zip
        let rchk = ok(sw.check_restore_build_zip(&zip_path, &json!({})));
        assert_eq!(rchk["canProceed"], true);
        assert_eq!(rchk["includesFolder"], true);

        let restored = ok(sw.restore_build_zip(&zip_path, &json!({})));
        assert_eq!(restored["restoredFolder"], true);
        assert!(build_dir.join("launch-test.cmd").is_file());
        assert!(build_dir.join("lmb.toml").is_file());
        assert!(build_dir.join("mods/local_achievements.dll").is_file());
        assert_eq!(sw.store.get_config().launchers.len(), 1);
    }
}
