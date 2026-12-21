//! Abrir o jogo direto, sem a janela do launcher do port.
//!
//! O launcher do VODKA (e do LARP) monta um comando `vodka.exe run ...` com
//! várias variáveis `LARP_*` tiradas das configurações dele. Não dá pra pedir
//! pra ele "já abrir jogando", então o YAGL copia a receita: quando vê um
//! `vodka.exe`/`larp.exe` de uma build rodando, aberto pelo launcher, lê a
//! linha de comando e as variáveis desse processo e guarda na build. No Jogar,
//! abre o mesmo comando direto. A resolução é lida na hora do
//! launcher-config.json, pra a chave do Steam Deck continuar valendo.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Nomes dos executáveis de jogo que o launcher abre.
pub const GAME_EXES: [&str; 2] = ["vodka.exe", "larp.exe"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DirectLaunch {
    /// Caminho completo do vodka.exe / larp.exe.
    pub exe: String,
    /// Tudo o que vem depois do executável na linha de comando, como estava.
    pub args: String,
    /// Só as variáveis que o launcher põe (LARP_*, NO_COLOR, SDL_*, DXVK_*, VKD3D_*).
    pub env: BTreeMap<String, String>,
    pub captured_at: String,
}

fn wanted_var(name: &str) -> bool {
    let up = name.to_ascii_uppercase();
    up.starts_with("LARP_")
        || up.starts_with("VODKA_")
        || up.starts_with("SDL_")
        || up.starts_with("DXVK_")
        || up.starts_with("VKD3D_")
        || up == "NO_COLOR"
}

/// Separa o executável do resto da linha de comando.
pub fn split_command_line(cmd: &str) -> Option<(String, String)> {
    let t = cmd.trim_start();
    if let Some(rest) = t.strip_prefix('"') {
        let end = rest.find('"')?;
        Some((rest[..end].to_string(), rest[end + 1..].trim().to_string()))
    } else {
        let end = t.find(' ').unwrap_or(t.len());
        Some((t[..end].to_string(), t[end..].trim().to_string()))
    }
}

/// Monta a receita a partir do texto "CMD=<linha>\nVAR=valor\n..." do leitor.
pub fn parse_capture(text: &str, now: &str) -> Option<DirectLaunch> {
    let mut lines = text.lines();
    let first = lines.find(|l| l.starts_with("CMD="))?;
    let (exe, args) = split_command_line(&first[4..])?;
    let mut env = BTreeMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once('=') {
            if !k.is_empty() && wanted_var(k) {
                env.insert(k.to_string(), v.to_string());
            }
        }
    }
    if !env.keys().any(|k| k.starts_with("LARP_")) {
        return None;
    }
    Some(DirectLaunch { exe, args, env, captured_at: now.to_string() })
}

/// Processo de jogo rodando agora.
#[derive(Debug, Clone)]
pub struct GameProcess {
    pub pid: u32,
    pub path: String,
    pub parent_name: String,
}

/// Lista vodka.exe / larp.exe rodando, com o nome do processo pai.
pub fn running_games() -> Vec<GameProcess> {
    let script = "$p = Get-CimInstance Win32_Process -Filter \"Name='vodka.exe' OR Name='larp.exe'\"; \
        foreach ($x in $p) { $par = (Get-CimInstance Win32_Process -Filter \"ProcessId=$($x.ParentProcessId)\").Name; \
        \"$($x.ProcessId)|$($x.ExecutablePath)|$par\" }";
    let Ok(out) = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return vec![];
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut it = l.trim().splitn(3, '|');
            let pid = it.next()?.parse().ok()?;
            Some(GameProcess { pid, path: it.next()?.to_string(), parent_name: it.next().unwrap_or("").to_string() })
        })
        .collect()
}

const READER: &str = r#"
param([int]$ProcId)
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class YaglPEnv {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(int a, bool i, int p);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  [DllImport("kernel32.dll")] static extern bool ReadProcessMemory(IntPtr h, IntPtr a, byte[] b, IntPtr n, out IntPtr r);
  [DllImport("ntdll.dll")] static extern int NtQueryInformationProcess(IntPtr h, int c, byte[] i, int l, out int r);
  static byte[] Read(IntPtr h, long a, int n) { var b = new byte[n]; IntPtr r; if (!ReadProcessMemory(h, (IntPtr)a, b, (IntPtr)n, out r)) throw new Exception("read"); return b; }
  public static string Get(int pid) {
    IntPtr h = OpenProcess(0x0410, false, pid);
    if (h == IntPtr.Zero) throw new Exception("open");
    try {
      var pbi = new byte[48]; int rl;
      if (NtQueryInformationProcess(h, 0, pbi, pbi.Length, out rl) != 0) throw new Exception("ntq");
      long peb = BitConverter.ToInt64(pbi, 8);
      long pp = BitConverter.ToInt64(Read(h, peb + 0x20, 8), 0);
      var p = Read(h, pp, 0x400);
      int clLen = BitConverter.ToUInt16(p, 0x70); long clPtr = BitConverter.ToInt64(p, 0x78);
      long envPtr = BitConverter.ToInt64(p, 0x80); long envSize = BitConverter.ToInt64(p, 0x3F0);
      if (envSize <= 0 || envSize > 1048576) envSize = 65536;
      string cl = Encoding.Unicode.GetString(Read(h, clPtr, clLen));
      string env = Encoding.Unicode.GetString(Read(h, envPtr, (int)envSize));
      return "CMD=" + cl + "\n" + env.Replace("\0", "\n");
    } finally { CloseHandle(h); }
  }
}
"@
[Console]::OutputEncoding = [Text.Encoding]::UTF8
[YaglPEnv]::Get($ProcId)
"#;

/// Lê a linha de comando e as variáveis de um processo e monta a receita.
pub fn capture(pid: u32, scratch_dir: &Path, now: &str) -> Result<DirectLaunch, String> {
    std::fs::create_dir_all(scratch_dir).map_err(|e| e.to_string())?;
    let script = scratch_dir.join("ler-receita.ps1");
    std::fs::write(&script, READER).map_err(|e| e.to_string())?;
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg(pid.to_string())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout);
    parse_capture(&text, now).ok_or_else(|| {
        format!("não consegui ler o processo {pid}: {}", String::from_utf8_lossy(&out.stderr).trim())
    })
}

/// Resolução atual nas configurações do launcher (a chave do Steam Deck mexe nela).
pub fn current_resolution(launcher_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(launcher_dir.join("launcher-config.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let r = v.get("launch")?.get("resolution")?.as_str()?.trim().to_string();
    (!r.is_empty()).then_some(r)
}

/// Variáveis que vão de fato pro jogo: a receita, com a resolução de agora.
pub fn effective_env(recipe: &DirectLaunch, launcher_dir: &Path) -> BTreeMap<String, String> {
    let mut env = recipe.env.clone();
    if env.contains_key("LARP_RESOLUTION") {
        if let Some(res) = current_resolution(launcher_dir) {
            env.insert("LARP_RESOLUTION".into(), res);
        }
    }
    env
}

/// Abre o jogo com a receita. A saída vai para logs\yagl-jogo.log da build.
pub fn launch(recipe: &DirectLaunch, launcher_dir: &Path) -> Result<u32, String> {
    let exe = PathBuf::from(&recipe.exe);
    if !exe.exists() {
        return Err(format!("{} não existe mais", recipe.exe));
    }
    let cwd = exe.parent().map(Path::to_path_buf).unwrap_or_else(|| launcher_dir.to_path_buf());
    let mut cmd = Command::new(&exe);
    cmd.current_dir(&cwd).creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null());
    if !recipe.args.trim().is_empty() {
        cmd.raw_arg(recipe.args.trim());
    }
    for (k, v) in effective_env(recipe, launcher_dir) {
        cmd.env(k, v);
    }
    let log_dir = cwd.join("logs");
    let _ = std::fs::create_dir_all(&log_dir);
    let log_path = log_dir.join("yagl-jogo.log");
    match OpenOptions::new().create(true).write(true).truncate(true).open(&log_path) {
        Ok(f) => {
            let f2 = f.try_clone().map_err(|e| e.to_string())?;
            cmd.stdout(Stdio::from(f)).stderr(Stdio::from(f2));
        }
        Err(_) => {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }
    cmd.spawn().map(|c| c.id()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "CMD=\"C:\\Ports\\vodka-077\\vodka.exe\" run C:\\Games\\G\\game_scarlett_master.exe --execute --console series-s -- -skipToIIS\n\
ALLUSERSPROFILE=C:\\ProgramData\n\
LARP_RESOLUTION=2560x1440\n\
LARP_DLSS_PRESET=L\n\
NO_COLOR=1\n\
Path=C:\\Windows\n";

    #[test]
    fn parses_launcher_capture() {
        let r = parse_capture(SAMPLE, "agora").unwrap();
        assert_eq!(r.exe, "C:\\Ports\\vodka-077\\vodka.exe");
        assert_eq!(r.args, "run C:\\Games\\G\\game_scarlett_master.exe --execute --console series-s -- -skipToIIS");
        assert_eq!(r.env.len(), 3);
        assert_eq!(r.env["LARP_DLSS_PRESET"], "L");
        assert!(!r.env.contains_key("Path"));
    }

    #[test]
    fn refuses_process_without_larp_vars() {
        assert!(parse_capture("CMD=\"C:\\x\\vodka.exe\" run\nPath=C:\\\n", "agora").is_none());
    }

    #[test]
    fn steam_deck_resolution_wins() {
        let dir = std::env::temp_dir().join(format!("yagl-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("launcher-config.json"), r#"{"launch":{"resolution":"1920x1080"}}"#).unwrap();
        let r = parse_capture(SAMPLE, "agora").unwrap();
        let env = effective_env(&r, &dir);
        assert_eq!(env["LARP_RESOLUTION"], "1920x1080");
        assert_eq!(env["LARP_DLSS_PRESET"], "L");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn splits_unquoted_exe() {
        assert_eq!(split_command_line("vodka.exe run x").unwrap(), ("vodka.exe".into(), "run x".into()));
    }
}
