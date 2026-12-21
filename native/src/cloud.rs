//! Envio dos perfis pra nuvem via Ludusavi (CLI `--api`).
//! O YAGL só faz backup + upload; restaurar é sempre pelo Ludusavi.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const LUDUSAVI_GAME: &str = "YAGL - GTA VI";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub enum CloudOutcome {
    Uploaded,
    NoChanges,
    UploadFailed(String),
    Conflict,
    GameUnknown,
    NoRemote,
    Failed(String),
}

pub fn locate_ludusavi(configured: &str, candidates: &[PathBuf]) -> Option<PathBuf> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let p = PathBuf::from(configured);
        if p.is_file() {
            return Some(p);
        }
    }
    candidates.iter().find(|p| p.is_file()).cloned()
}

pub fn default_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        out.push(local.join(r"Microsoft\WinGet\Links\ludusavi.exe"));
        if let Ok(entries) = std::fs::read_dir(local.join(r"Microsoft\WinGet\Packages")) {
            for e in entries.flatten() {
                if e.file_name().to_string_lossy().starts_with("mtkennerly.ludusavi") {
                    out.push(e.path().join("ludusavi.exe"));
                }
            }
        }
    }
    out
}

/// Caminho do config.yaml do Ludusavi (padrão do Windows).
pub fn ludusavi_config_path() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|a| PathBuf::from(a).join(r"ludusavi\config.yaml"))
}

pub fn parse_backup_output(json: &str) -> CloudOutcome {
    let v: Value = match serde_json::from_str(json.trim()) {
        Ok(v) => v,
        Err(_) => return CloudOutcome::Failed("Resposta do Ludusavi ilegível".into()),
    };
    let errors = v.get("errors").cloned().unwrap_or(Value::Null);
    let present = |k: &str| errors.get(k).map(|x| !x.is_null()).unwrap_or(false);
    if let Some(unknown) = errors.get("unknownGames").and_then(|x| x.as_array()) {
        if unknown.iter().any(|g| g.as_str() == Some(LUDUSAVI_GAME)) {
            return CloudOutcome::GameUnknown;
        }
    }
    if present("cloudConflict") {
        return CloudOutcome::Conflict;
    }
    if present("cloudSyncFailed") {
        return CloudOutcome::UploadFailed("Não deu pra sincronizar com a nuvem".into());
    }
    if errors.get("someGamesFailed").and_then(|x| x.as_bool()).unwrap_or(false) {
        return CloudOutcome::Failed("Alguns arquivos não foram copiados".into());
    }
    let Some(game) = v.get("games").and_then(|g| g.get(LUDUSAVI_GAME)) else {
        return CloudOutcome::Failed("O Ludusavi não processou os perfis".into());
    };
    if game.get("decision").and_then(|x| x.as_str()).map_or(false, |d| d != "Processed") {
        return CloudOutcome::Failed("O YAGL está desmarcado/ignorado no Ludusavi".into());
    }
    match game.get("change").and_then(|x| x.as_str()) {
        Some("Same") => CloudOutcome::NoChanges,
        Some("New") | Some("Different") => CloudOutcome::Uploaded,
        Some("Removed") => CloudOutcome::Failed("O Ludusavi não achou a pasta de perfis".into()),
        _ => CloudOutcome::Failed("O Ludusavi não informou o que mudou".into()),
    }
}

/// `cloud.remote: ~` (ou ausente) = nuvem não configurada no Ludusavi.
pub fn remote_configured(config_yaml: &str) -> bool {
    let mut in_cloud = false;
    for line in config_yaml.lines() {
        if !line.starts_with(' ') && !line.trim().is_empty() {
            in_cloud = line.trim_end() == "cloud:";
            continue;
        }
        if in_cloud {
            if let Some(rest) = line.strip_prefix("  remote:") {
                let rest = rest.trim();
                return !(rest == "~" || rest == "null");
            }
        }
    }
    false
}

pub fn run_backup(exe: &Path, timeout: Duration) -> CloudOutcome {
    use std::io::Read;
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    let mut cmd = Command::new(exe);
    cmd.args(["backup", "--force", "--cloud-sync", "--api", LUDUSAVI_GAME])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return CloudOutcome::Failed(format!("Não deu pra abrir o Ludusavi: {e}")),
    };
    let mut stdout = child.stdout.take().expect("stdout piped");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.read_to_string(&mut s);
        let _ = tx.send(s);
    });
    // Encerra o Ludusavi e o rclone que ele abriu (árvore inteira).
    let kill_tree = |child: &mut std::process::Child| {
        let mut tk = Command::new("taskkill");
        tk.args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        tk.creation_flags(0x0800_0000);
        let _ = tk.status();
        let _ = child.kill();
        let _ = child.wait();
    };
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() >= timeout => {
                kill_tree(&mut child);
                return CloudOutcome::Failed("Tempo esgotado".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(250)),
            Err(e) => return CloudOutcome::Failed(e.to_string()),
        }
    }
    match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(out) => parse_backup_output(&out),
        Err(_) => CloudOutcome::Failed("O Ludusavi terminou sem responder".into()),
    }
}

pub fn game_exit_edge(was_running: bool, is_running: bool) -> bool {
    was_running && !is_running
}

#[derive(Default)]
pub struct UploadGate(AtomicBool);

impl UploadGate {
    pub fn try_begin(&self) -> bool {
        self.0
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
    pub fn end(&self) {
        self.0.store(false, Ordering::Release);
    }
    pub fn is_busy(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    /// Guarda pra um gate já tomado com `try_begin`: libera no drop (inclusive em panic).
    pub fn guard(&self) -> GateGuard<'_> {
        GateGuard(self)
    }
}

pub struct GateGuard<'a>(&'a UploadGate);

impl Drop for GateGuard<'_> {
    fn drop(&mut self) {
        self.0.end();
    }
}

/// Envio pós-jogo: espera 10 s fechado; se o jogo voltou, não envia.
pub fn exit_upload_due(pending_for: Option<Duration>, is_running: bool) -> bool {
    !is_running && pending_for.map(|d| d >= Duration::from_secs(10)).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(change: &str, errors: &str) -> String {
        format!(
            r#"{{"errors":{{{errors}}},"overall":{{"totalGames":1,"totalBytes":10,"processedGames":1,"processedBytes":10,"changedGames":{{"new":0,"different":0,"same":0}}}},
            "games":{{"YAGL - GTA VI":{{"decision":"Processed","change":"{change}","files":{{}},"registry":{{}}}}}}}}"#
        )
    }

    #[test]
    fn parse_sample_processed_new() {
        assert_eq!(parse_backup_output(&sample("New", "")), CloudOutcome::Uploaded);
        assert_eq!(parse_backup_output(&sample("Different", "")), CloudOutcome::Uploaded);
    }

    #[test]
    fn parse_sample_same_is_no_changes() {
        assert_eq!(parse_backup_output(&sample("Same", "")), CloudOutcome::NoChanges);
    }

    #[test]
    fn parse_real_preview_without_errors_key() {
        let real = r#"{"overall":{"totalGames":1,"totalBytes":6102139,"processedGames":1,"processedBytes":6102139,"changedGames":{"new":1,"different":0,"same":0}},"games":{"YAGL - GTA VI":{"decision":"Processed","change":"New","files":{},"registry":{}}}}"#;
        assert_eq!(parse_backup_output(real), CloudOutcome::Uploaded);
    }

    #[test]
    fn parse_cloud_conflict() {
        assert_eq!(parse_backup_output(&sample("New", r#""cloudConflict":{}"#)), CloudOutcome::Conflict);
    }

    #[test]
    fn parse_cloud_sync_failed() {
        assert!(matches!(
            parse_backup_output(&sample("New", r#""cloudSyncFailed":{}"#)),
            CloudOutcome::UploadFailed(_)
        ));
    }

    #[test]
    fn parse_unknown_game() {
        let j = r#"{"errors":{"unknownGames":["YAGL - GTA VI"]},"overall":{},"games":{}}"#;
        assert_eq!(parse_backup_output(j), CloudOutcome::GameUnknown);
    }

    #[test]
    fn parse_some_games_failed() {
        assert!(matches!(
            parse_backup_output(&sample("New", r#""someGamesFailed":true"#)),
            CloudOutcome::Failed(_)
        ));
    }

    #[test]
    fn parse_garbage() {
        assert!(matches!(parse_backup_output("não é json"), CloudOutcome::Failed(_)));
    }

    #[test]
    fn remote_detection() {
        assert!(!remote_configured("cloud:\n  remote: ~\n  path: ludusavi-backup\n"));
        assert!(remote_configured("cloud:\n  remote:\n    GoogleDrive:\n      id: ludusavi-1\n  path: x\n"));
        assert!(!remote_configured(""));
    }

    #[test]
    fn locate_none_when_missing() {
        let c = vec![PathBuf::from(r"C:\nao\existe\ludusavi.exe")];
        assert_eq!(locate_ludusavi(r"C:\nao\existe.exe", &c), None);
    }

    #[test]
    fn locate_prefers_configured() {
        let me = std::env::current_exe().unwrap();
        let c = vec![PathBuf::from(r"C:\nao\existe\ludusavi.exe")];
        assert_eq!(locate_ludusavi(&me.to_string_lossy(), &c), Some(me));
    }

    #[test]
    fn edge_only_on_close() {
        assert!(game_exit_edge(true, false));
        assert!(!game_exit_edge(false, false));
        assert!(!game_exit_edge(false, true));
        assert!(!game_exit_edge(true, true));
    }

    fn sample_decision(decision: &str, change: &str) -> String {
        format!(
            r#"{{"overall":{{}},"games":{{"YAGL - GTA VI":{{"decision":"{decision}","change":"{change}","files":{{}},"registry":{{}}}}}}}}"#
        )
    }

    #[test]
    fn removed_and_unknown_are_not_uploaded() {
        assert!(matches!(parse_backup_output(&sample("Removed", "")), CloudOutcome::Failed(_)));
        assert!(matches!(parse_backup_output(&sample("Unknown", "")), CloudOutcome::Failed(_)));
    }

    #[test]
    fn ignored_decision_is_not_uploaded() {
        assert!(matches!(parse_backup_output(&sample_decision("Ignored", "New")), CloudOutcome::Failed(_)));
        assert_eq!(parse_backup_output(&sample_decision("Processed", "New")), CloudOutcome::Uploaded);
    }

    #[test]
    fn exit_upload_waits_and_skips_if_relaunched() {
        assert!(!exit_upload_due(None, false));
        assert!(!exit_upload_due(Some(Duration::from_secs(3)), false));
        assert!(exit_upload_due(Some(Duration::from_secs(10)), false));
        assert!(!exit_upload_due(Some(Duration::from_secs(30)), true));
    }

    #[test]
    fn guard_releases_gate_on_drop_even_on_panic() {
        let g = std::sync::Arc::new(UploadGate::default());
        assert!(g.try_begin());
        let g2 = g.clone();
        let _ = std::thread::spawn(move || {
            let _guard = g2.guard();
            panic!("boom");
        })
        .join();
        assert!(g.try_begin());
    }

    #[test]
    fn gate_blocks_second() {
        let g = UploadGate::default();
        assert!(g.try_begin());
        assert!(!g.try_begin());
        g.end();
        assert!(g.try_begin());
    }
}
