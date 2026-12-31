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

#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> isize;
    fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
}

/// A janela do YAGL (ou um diálogo dele) é a que está em uso agora.
pub fn window_in_use() -> bool {
    let mut pid = 0u32;
    // GetForegroundWindow pode devolver 0 durante a troca de janelas; aí o pid fica 0.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    pid == std::process::id()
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

pub fn pick_zip_file(title: &str, initial_dir: &str) -> Option<String> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(title)
        .add_filter("Arquivo .zip", &["zip"])
        .add_filter("Todos os arquivos", &["*"]);
    if !initial_dir.trim().is_empty() && Path::new(initial_dir).exists() {
        dialog = dialog.set_directory(initial_dir);
    }
    dialog
        .pick_file()
        .map(|p| p.to_string_lossy().to_string())
}

pub fn read_zip_entry_text(zip_path: &Path, entry_name: &str) -> Result<Option<String>, AppError> {
    if !zip_path.is_file() {
        return Err(AppError::new(
            "ERR_ZIP_NOT_FOUND",
            "Arquivo .zip não encontrado",
            format!("O arquivo \"{}\" não existe.", zip_path.to_string_lossy()),
        )
        .with_status(404));
    }
    let script = r#"
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$arch = [System.IO.Compression.ZipFile]::OpenRead($env:GTAVI_ZIP_SRC)
try {
  $want = $env:GTAVI_ZIP_ENTRY.Replace('\','/')
  $e = $arch.Entries | Where-Object { $_.FullName.Replace('\','/') -ieq $want } | Select-Object -First 1
  if (-not $e) { exit 0 }
  $sr = New-Object System.IO.StreamReader($e.Open(), [System.Text.Encoding]::UTF8)
  try { [Console]::Out.Write($sr.ReadToEnd()) } finally { $sr.Close() }
} finally { $arch.Dispose() }
"#;
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
        .env("GTAVI_ZIP_SRC", zip_path)
        .env("GTAVI_ZIP_ENTRY", entry_name)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| AppError::from_io(e, "ler arquivo dentro do .zip", Some(&zip_path.to_string_lossy())))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AppError::new(
            "ERR_ZIP_READ_FAILED",
            "Não foi possível ler o arquivo .zip",
            format!("Falha ao abrir \"{}\": {}", zip_path.to_string_lossy(), stderr),
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    if text.trim().is_empty() {
        Ok(None)
    } else {
        Ok(Some(text))
    }
}

pub fn save_zip_file(title: &str, default_file_name: &str, initial_dir: &str) -> Option<String> {
    let mut dialog = rfd::FileDialog::new()
        .set_title(title)
        .set_file_name(default_file_name)
        .add_filter("Pacote de Perfil GTA VI (.zip)", &["zip"]);
    if !initial_dir.trim().is_empty() && Path::new(initial_dir).exists() {
        dialog = dialog.set_directory(initial_dir);
    }
    dialog.save_file().map(|p| {
        let s = p.to_string_lossy().to_string();
        if s.to_lowercase().ends_with(".zip") {
            s
        } else {
            format!("{}.zip", s)
        }
    })
}

pub fn create_zip_from_dir(source_dir: &Path, dest_zip: &Path) -> Result<PathBuf, AppError> {
    let dst = if dest_zip
        .to_string_lossy()
        .to_lowercase()
        .ends_with(".zip")
    {
        dest_zip.to_path_buf()
    } else {
        PathBuf::from(format!("{}.zip", dest_zip.to_string_lossy()))
    };
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            AppError::from_io(e, "garantir pasta de destino do .zip", Some(&parent.to_string_lossy()))
        })?;
    }
    let tmp_dst = PathBuf::from(format!(
        "{}.tmp-{}",
        dst.to_string_lossy(),
        chrono::Utc::now().timestamp_millis()
    ));
    let script = r#"$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.IO.Compression; Add-Type -AssemblyName System.IO.Compression.FileSystem; if (Test-Path -LiteralPath $env:GTAVI_ZIP_DST) { Remove-Item -LiteralPath $env:GTAVI_ZIP_DST -Force }; [System.IO.Compression.ZipFile]::CreateFromDirectory($env:GTAVI_ZIP_SRC, $env:GTAVI_ZIP_DST, [System.IO.Compression.CompressionLevel]::Optimal, $false)"#;

    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
        .env("GTAVI_ZIP_SRC", source_dir)
        .env("GTAVI_ZIP_DST", &tmp_dst)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| {
            let _ = fs::remove_file(&tmp_dst);
            AppError::from_io(e, "executar compactação .zip", Some(&dst.to_string_lossy()))
        })?;

    if !output.status.success() {
        let _ = fs::remove_file(&tmp_dst);
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AppError::new(
            "ERR_ZIP_CREATE_FAILED",
            "Falha ao gerar arquivo .zip",
            format!("Não foi possível compactar o perfil em \"{}\": {}", dst.to_string_lossy(), stderr),
        )
        .with_suggestion("Verifique se há espaço livre em disco e permissão de escrita na pasta escolhida."));
    }

    if dst.exists() {
        let _ = fs::remove_file(&dst);
    }
    fs::rename(&tmp_dst, &dst).map_err(|e| {
        let _ = fs::remove_file(&tmp_dst);
        AppError::from_io(e, "finalizar arquivo .zip exportado", Some(&dst.to_string_lossy()))
    })?;
    Ok(dst)
}

pub fn extract_zip_safe(zip_path: &Path, dest_dir: &Path) -> Result<(), AppError> {
    if !zip_path.is_file() {
        return Err(AppError::new(
            "ERR_ZIP_NOT_FOUND",
            "Arquivo .zip não encontrado",
            format!("O arquivo \"{}\" não existe.", zip_path.to_string_lossy()),
        )
        .with_status(404));
    }
    fs::create_dir_all(dest_dir).map_err(|e| {
        AppError::from_io(e, "criar pasta temporária de extração", Some(&dest_dir.to_string_lossy()))
    })?;

    let script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$destFull = [System.IO.Path]::GetFullPath($env:GTAVI_ZIP_DST)
if (-not $destFull.EndsWith([System.IO.Path]::DirectorySeparatorChar)) { $destFull += [System.IO.Path]::DirectorySeparatorChar }
$archive = [System.IO.Compression.ZipFile]::OpenRead($env:GTAVI_ZIP_SRC)
try {
  foreach ($entry in $archive.Entries) {
    $rel = $entry.FullName -replace '/', '\'
    if ([System.IO.Path]::IsPathRooted($rel)) { throw "Caminho absoluto bloqueado no ZIP: $($entry.FullName)" }
    $targetPath = [System.IO.Path]::GetFullPath([System.IO.Path]::Combine($destFull, $rel))
    if (-not $targetPath.StartsWith($destFull, [System.StringComparison]::OrdinalIgnoreCase)) { throw "Caminho inseguro (Zip Slip) bloqueado: $($entry.FullName)" }
    if ([string]::IsNullOrEmpty($entry.Name)) {
      [System.IO.Directory]::CreateDirectory($targetPath) | Out-Null
    } else {
      [System.IO.Directory]::CreateDirectory([System.IO.Path]::GetDirectoryName($targetPath)) | Out-Null
      [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $targetPath, $true)
    }
  }
} finally { $archive.Dispose() }
"#;

    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
        .env("GTAVI_ZIP_SRC", zip_path)
        .env("GTAVI_ZIP_DST", dest_dir)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| AppError::from_io(e, "extrair arquivo .zip", Some(&zip_path.to_string_lossy())))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AppError::new(
            "ERR_ZIP_EXTRACT_FAILED",
            "Falha ao extrair arquivo .zip",
            format!("Não foi possível ler ou extrair o pacote .zip: {}", stderr),
        )
        .with_status(400)
        .with_suggestion("Verifique se o arquivo é um .zip válido e não está corrompido."));
    }
    Ok(())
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

/// Os exes do jogo que o YAGL conhece, em minúsculas.
const GAME_PROCESSES: &[&str] = &["gta6.exe", "gtavi.exe", "playgtavi.exe", "playgta6.exe", "larp.exe", "larp-znver5.exe", "larp-night.exe", "larp-night-znver5.exe", "vodka.exe", "game_scarlett_master.exe"];

pub fn detect_running_game_processes(launcher_exe_path: &str) -> Vec<String> {
    let mut candidates: HashSet<String> = GAME_PROCESSES.iter().map(|n| n.to_string()).collect();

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

/// Manda fechar os processos pelo nome, do jeito que o X da janela faz (taskkill sem /F).
pub fn request_close_processes(names: &[String]) {
    for n in names {
        let _ = Command::new("taskkill.exe")
            .args(["/IM", n.as_str()])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
}

#[cfg(test)]
mod game_process_tests {
    #[test]
    fn knows_the_other_engines_of_the_ports() {
        for exe in ["larp.exe", "vodka.exe", "larp-znver5.exe", "larp-night.exe", "larp-night-znver5.exe"] {
            assert!(super::GAME_PROCESSES.contains(&exe), "{exe}");
        }
    }
}
