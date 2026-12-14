use crate::errors::AppError;
use serde::Serialize;
use serde_json::json;
use std::collections::HashSet;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedExecutable {
    pub name: String,
    pub rel_path: String,
    pub full_path: String,
}

pub fn pick_folder(title: &str, initial_dir: &str) -> Option<String> {
    let mut dialog = rfd::FileDialog::new().set_title(title);
    if !initial_dir.trim().is_empty() && Path::new(initial_dir).exists() {
        dialog = dialog.set_directory(initial_dir);
    }
    dialog
        .pick_folder()
        .map(|p| p.to_string_lossy().to_string())
}

pub fn pick_executable_file(title: &str, initial_dir: &str) -> Option<String> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(title)
        .add_filter("Executáveis e Scripts", &["exe", "cmd", "bat", "ps1", "lnk"])
        .add_filter("Todos os arquivos", &["*"]);
    if !initial_dir.trim().is_empty() && Path::new(initial_dir).exists() {
        dialog = dialog.set_directory(initial_dir);
    }
    dialog
        .pick_file()
        .map(|p| p.to_string_lossy().to_string())
}

pub fn open_in_explorer(target_path: &str) -> Result<(), AppError> {
    let p = Path::new(target_path);
    if target_path.trim().is_empty() || !p.exists() {
        return Err(AppError::new(
            "ERR_PATH_NOT_FOUND",
            "Pasta não encontrada",
            format!("A pasta \"{}\" não existe no computador.", target_path),
        )
        .with_status(404));
    }
    Command::new("explorer.exe")
        .arg(p)
        .spawn()
        .map_err(|e| AppError::from_io(e, "abrir a pasta no Explorer", Some(target_path)))?;
    Ok(())
}

pub fn open_file_default(target_path: &str) -> Result<(), AppError> {
    let p = Path::new(target_path);
    if target_path.trim().is_empty() || !p.is_file() {
        return Err(AppError::new(
            "ERR_FILE_NOT_FOUND",
            "Arquivo não encontrado",
            format!("O arquivo \"{}\" não existe no computador.", target_path),
        )
        .with_status(404));
    }
    let q_path = format!("\"{}\"", p.to_string_lossy().replace('"', ""));
    let raw_args = format!("/c start \"\" {}", q_path);
    Command::new("cmd.exe")
        .raw_arg(&raw_args)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| AppError::from_io(e, "abrir o arquivo no editor padrão", Some(target_path)))?;
    Ok(())
}

pub fn detect_running_game_processes(launcher_exe_path: &str) -> Vec<String> {
    let mut candidates: HashSet<String> = [
        "gta6.exe",
        "gtavi.exe",
        "playgtavi.exe",
        "playgta6.exe",
        "larp.exe",
        "game_scarlett_master.exe",
    ]
    .into_iter()
    .map(String::from)
    .collect();

    if !launcher_exe_path.trim().is_empty() {
        if let Some(name) = Path::new(launcher_exe_path).file_name() {
            let lower = name.to_string_lossy().to_lowercase();
            if lower.ends_with(".exe") {
                candidates.insert(lower);
            }
        }
    }

    let output = Command::new("tasklist.exe")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let Ok(out) = output else {
        return vec![];
    };

    let text = String::from_utf8_lossy(&out.stdout);
    let mut found = HashSet::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix('"') {
            if let Some(end) = rest.find('"') {
                let proc_name = &rest[..end];
                if candidates.contains(&proc_name.to_lowercase()) {
                    found.insert(proc_name.to_string());
                }
            }
        }
    }
    let mut list: Vec<String> = found.into_iter().collect();
    list.sort();
    list
}

pub fn find_executables_in_dir(dir_path: &str) -> Vec<DetectedExecutable> {
    let root = Path::new(dir_path);
    if dir_path.trim().is_empty() || !root.exists() {
        return vec![];
    }

    let mut results = Vec::new();
    fn scan(root: &Path, current: &Path, depth: usize, out: &mut Vec<DetectedExecutable>) {
        let Ok(entries) = fs::read_dir(current) else {
            return;
        };
        for entry in entries.flatten() {
            let full = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_file() {
                let ext = full
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                if matches!(ext.as_str(), "exe" | "cmd" | "bat" | "ps1" | "lnk") {
                    let name = entry.file_name().to_string_lossy().to_string();
                    let rel = full
                        .strip_prefix(root)
                        .unwrap_or(&full)
                        .to_string_lossy()
                        .to_string();
                    out.push(DetectedExecutable {
                        name,
                        rel_path: rel,
                        full_path: full.to_string_lossy().to_string(),
                    });
                }
            } else if ft.is_dir() && depth < 1 {
                scan(root, &full, depth + 1, out);
            }
        }
    }

    scan(root, root, 0, &mut results);

    let score = |item: &DetectedExecutable| -> i32 {
        let lower = item.name.to_lowercase();
        let mut s = 0;
        if lower == "series-x.cmd" || lower == "series-s.cmd" || lower == "play.cmd" || lower == "launch.ps1" {
            s += 65;
        }
        if lower.contains("launcher") {
            s += 50;
        }
        if lower.contains("gta") {
            s += 40;
        }
        if lower.contains("rockstar") {
            s += 35;
        }
        if lower.contains("play") {
            s += 25;
        }
        if lower.contains("configure")
            || lower.contains("unins")
            || lower.contains("crash")
            || lower.contains("redist")
            || lower.contains("setup")
        {
            s -= 60;
        }
        if !item.rel_path.contains('\\') && !item.rel_path.contains('/') {
            s += 10;
        }
        s
    };

    results.sort_by(|a, b| score(b).cmp(&score(a)).then_with(|| a.rel_path.cmp(&b.rel_path)));
    results
}

pub fn launch_executable(
    launcher_exe_path: &str,
    launcher_dir: &str,
    args_str: &str,
) -> Result<serde_json::Value, AppError> {
    let exe_path = PathBuf::from(launcher_exe_path);
    if launcher_exe_path.trim().is_empty() || !exe_path.exists() {
        return Err(AppError::new(
            "ERR_LAUNCHER_NOT_FOUND",
            "Executável do Launcher não encontrado",
            format!("O arquivo do launcher \"{}\" não foi encontrado.", launcher_exe_path),
        )
        .with_suggestion("Vá em Configurações, aponte a pasta do launcher e selecione o arquivo .cmd ou .exe correto."));
    }

    let cwd = if !launcher_dir.trim().is_empty() && Path::new(launcher_dir).exists() {
        PathBuf::from(launcher_dir)
    } else {
        exe_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    };

    let ext = exe_path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    let child = if ext == "cmd" || ext == "bat" {
        let q_cwd = format!("\"{}\"", cwd.to_string_lossy().replace('"', ""));
        let q_exe = format!("\"{}\"", exe_path.to_string_lossy().replace('"', ""));
        let extra = if args_str.trim().is_empty() {
            String::new()
        } else {
            format!(" {}", args_str.trim())
        };
        let raw_args = format!("/c start \"\" /D {} cmd.exe /c \"{}{}\"", q_cwd, q_exe, extra);
        Command::new("cmd.exe")
            .raw_arg(&raw_args)
            .current_dir(&cwd)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
    } else if ext == "ps1" {
        let q_cwd = format!("\"{}\"", cwd.to_string_lossy().replace('"', ""));
        let q_exe = format!("\"{}\"", exe_path.to_string_lossy().replace('"', ""));
        let extra = if args_str.trim().is_empty() {
            String::new()
        } else {
            format!(" {}", args_str.trim())
        };
        let raw_args = format!(
            "/c start \"\" /D {} powershell.exe -NoProfile -ExecutionPolicy Bypass -File {}{}",
            q_cwd, q_exe, extra
        );
        Command::new("cmd.exe")
            .raw_arg(&raw_args)
            .current_dir(&cwd)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
    } else if ext == "lnk" {
        let q_cwd = format!("\"{}\"", cwd.to_string_lossy().replace('"', ""));
        let q_exe = format!("\"{}\"", exe_path.to_string_lossy().replace('"', ""));
        let raw_args = format!("/c start \"\" /D {} {}", q_cwd, q_exe);
        Command::new("cmd.exe")
            .raw_arg(&raw_args)
            .current_dir(&cwd)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
    } else {
        let mut cmd = Command::new(&exe_path);
        cmd.current_dir(&cwd);
        if !args_str.trim().is_empty() {
            cmd.raw_arg(args_str.trim());
        }
        cmd.spawn()
    };

    match child {
        Ok(c) => Ok(json!({
            "pid": c.id(),
            "executable": exe_path.to_string_lossy(),
            "cwd": cwd.to_string_lossy()
        })),
        Err(e) => Err(AppError::new(
            "ERR_LAUNCHER_FAILED",
            "Falha ao iniciar o Launcher",
            format!("Não foi possível executar \"{}\": {}", launcher_exe_path, e),
        )
        .with_status(500)
        .with_suggestion("Verifique se o executável/script não está bloqueado pelo antivírus e se você tem permissão para abri-lo.")),
    }
}
