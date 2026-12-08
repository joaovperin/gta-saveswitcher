use crate::errors::AppError;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const INTERNAL_MARKER_FILE: &str = ".gtavi-saveswitcher-marker.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntryInfo {
    pub rel_path: String,
    pub size: u64,
    pub mtime_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryScan {
    pub exists: bool,
    pub file_count: usize,
    pub dir_count: usize,
    pub total_bytes: u64,
    pub latest_mtime_ms: i64,
    pub latest_mtime_iso: Option<String>,
    pub files: Vec<FileEntryInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryFingerprint {
    pub file_count: usize,
    pub total_bytes: u64,
    pub latest_mtime_ms: i64,
    pub latest_mtime_iso: Option<String>,
    pub digest: String,
    pub files: Vec<FileEntryInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FingerprintDiff {
    pub changed: bool,
    pub added_count: usize,
    pub modified_count: usize,
    pub removed_count: usize,
    pub total_changed: usize,
    pub sample_changed: Vec<String>,
    pub before_latest_mtime_iso: Option<String>,
    pub after_latest_mtime_iso: Option<String>,
    pub is_newer: bool,
}

#[derive(Debug, Clone)]
pub struct PathInspection {
    pub exists: bool,
    pub kind: String, // "missing" | "directory" | "junction" | "file" | "other"
    pub target: Option<String>,
    pub target_exists: bool,
}

pub fn normalize_win_path(p: &str) -> String {
    let trimmed = p.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let abs = resolve_path(trimmed);
    let mut s = abs.to_string_lossy().to_string();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        s = stripped.to_string();
    }
    s.trim_end_matches(['\\', '/']).to_lowercase()
}

pub fn resolve_path(p: &str) -> PathBuf {
    let pb = PathBuf::from(p.trim());
    if pb.is_absolute() {
        clean_path(&pb)
    } else if let Ok(cwd) = env::current_dir() {
        clean_path(&cwd.join(pb))
    } else {
        pb
    }
}

fn clean_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        use std::path::Component;
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn is_same_or_subpath(child: &str, parent: &str) -> bool {
    let c = normalize_win_path(child);
    let p = normalize_win_path(parent);
    if c.is_empty() || p.is_empty() {
        return false;
    }
    c == p || c.starts_with(&format!("{}\\", p))
}

pub fn assert_safe_game_save_path(target_path: &str, app_data_dir: &Path) -> Result<String, AppError> {
    let trimmed = target_path.trim();
    if trimmed.is_empty() {
        return Err(AppError::new(
            "ERR_INVALID_CONFIG",
            "Pasta do save do jogo não informada",
            "Você precisa informar o caminho da pasta onde o GTA VI guarda os saves.",
        )
        .with_suggestion("Vá em Configurações e selecione a pasta de saves do jogo."));
    }

    let resolved = resolve_path(trimmed);
    let resolved_str = resolved.to_string_lossy().to_string();
    let norm = normalize_win_path(&resolved_str);

    // Bloqueia raiz de qualquer unidade (ex: C:\, D:\)
    if norm.len() == 2 && norm.as_bytes()[1] == b':' {
        return Err(AppError::new(
            "ERR_DANGEROUS_PATH",
            "Caminho perigoso bloqueado por segurança",
            format!(
                "A pasta \"{}\" é a raiz de um disco e não pode ser usada como pasta de save.",
                resolved_str
            ),
        )
        .with_suggestion(
            "Selecione especificamente a subpasta de saves do GTA VI (ex: ...\\data\\7952987A\\saves).",
        ));
    }

    let user_profile = env::var("USERPROFILE").unwrap_or_default();
    let mut forbidden = vec![
        env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()),
        env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into()),
        env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".into()),
        user_profile.clone(),
        env::var("APPDATA").unwrap_or_default(),
        env::var("LOCALAPPDATA").unwrap_or_default(),
        r"C:\Users".into(),
        r"C:\ProgramData".into(),
    ];
    if !user_profile.is_empty() {
        let up = PathBuf::from(&user_profile);
        forbidden.push(up.join("Documents").to_string_lossy().to_string());
        forbidden.push(up.join("Desktop").to_string_lossy().to_string());
        forbidden.push(up.join("Downloads").to_string_lossy().to_string());
    }

    for f in forbidden {
        if !f.is_empty() && norm == normalize_win_path(&f) {
            return Err(AppError::new(
                "ERR_DANGEROUS_PATH",
                "Pasta do sistema protegida",
                format!(
                    "A pasta \"{}\" é uma pasta raiz importante do Windows/Usuário e foi bloqueada por segurança.",
                    resolved_str
                ),
            )
            .with_suggestion(
                "Aponte uma subpasta específica dedicada aos saves do GTA VI, nunca a pasta inteira de Documentos, Downloads ou do Usuário.",
            ));
        }
    }

    let win_dir = env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    if is_same_or_subpath(&resolved_str, &win_dir) {
        return Err(AppError::new(
            "ERR_DANGEROUS_PATH",
            "Pasta do Windows bloqueada",
            format!(
                "Não é permitido usar pastas dentro do diretório do Windows (\"{}\").",
                resolved_str
            ),
        )
        .with_suggestion("Selecione a pasta correta onde o GTA VI armazena os saves."));
    }

    let app_str = app_data_dir.to_string_lossy().to_string();
    if is_same_or_subpath(&resolved_str, &app_str) || is_same_or_subpath(&app_str, &resolved_str) {
        return Err(AppError::new(
            "ERR_DANGEROUS_PATH",
            "Conflito com a pasta interna do SaveSwitcher",
            format!(
                "A pasta do save do jogo (\"{}\") conflita com a pasta interna do GTA VI SaveSwitcher (\"{}\").",
                resolved_str, app_str
            ),
        )
        .with_suggestion("Escolha a pasta real de saves do GTA VI, fora da pasta GTAVISaveSwitcher no AppData."));
    }

    Ok(resolved_str)
}

pub fn inspect_path(target_path: &Path) -> Result<PathInspection, AppError> {
    if target_path.as_os_str().is_empty() {
        return Ok(PathInspection {
            exists: false,
            kind: "missing".into(),
            target: None,
            target_exists: false,
        });
    }

    // Checa se é Junction NTFS primeiro
    if junction::exists(target_path).unwrap_or(false) {
        let target = junction::get_target(target_path)
            .ok()
            .map(|p| {
                let s = p.to_string_lossy().to_string();
                s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
            });
        let target_exists = target
            .as_deref()
            .map(|t| Path::new(t).exists())
            .unwrap_or(false);
        return Ok(PathInspection {
            exists: true,
            kind: "junction".into(),
            target,
            target_exists,
        });
    }

    match fs::symlink_metadata(target_path) {
        Ok(meta) => {
            let ft = meta.file_type();
            if ft.is_symlink() {
                let target = fs::read_link(target_path)
                    .ok()
                    .map(|p| {
                        let s = p.to_string_lossy().to_string();
                        s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
                    });
                let target_exists = target_path.exists();
                Ok(PathInspection {
                    exists: true,
                    kind: "junction".into(),
                    target,
                    target_exists,
                })
            } else if ft.is_dir() {
                Ok(PathInspection {
                    exists: true,
                    kind: "directory".into(),
                    target: None,
                    target_exists: true,
                })
            } else if ft.is_file() {
                Ok(PathInspection {
                    exists: true,
                    kind: "file".into(),
                    target: None,
                    target_exists: true,
                })
            } else {
                Ok(PathInspection {
                    exists: true,
                    kind: "other".into(),
                    target: None,
                    target_exists: false,
                })
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(PathInspection {
            exists: false,
            kind: "missing".into(),
            target: None,
            target_exists: false,
        }),
        Err(e) => Err(AppError::from_io(
            e,
            "inspecionar a pasta",
            Some(&target_path.to_string_lossy()),
        )),
    }
}

fn system_time_to_ms(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn ms_to_iso(ms: i64) -> Option<String> {
    if ms <= 0 {
        return None;
    }
    DateTime::<Utc>::from_timestamp_millis(ms).map(|dt| dt.to_rfc3339())
}

pub fn scan_directory(dir_path: &Path, ignore_marker: bool) -> Result<DirectoryScan, AppError> {
    let mut result = DirectoryScan {
        exists: false,
        file_count: 0,
        dir_count: 0,
        total_bytes: 0,
        latest_mtime_ms: 0,
        latest_mtime_iso: None,
        files: Vec::new(),
    };

    if !dir_path.exists() {
        return Ok(result);
    }
    result.exists = true;

    fn walk(
        current: &Path,
        rel_base: &str,
        ignore_marker: bool,
        res: &mut DirectoryScan,
    ) -> Result<(), AppError> {
        let entries = fs::read_dir(current).map_err(|e| {
            AppError::from_io(e, "ler os arquivos da pasta", Some(&current.to_string_lossy()))
        })?;

        for entry_res in entries {
            let entry = entry_res.map_err(|e| {
                AppError::from_io(e, "ler entrada da pasta", Some(&current.to_string_lossy()))
            })?;
            let name = entry.file_name().to_string_lossy().to_string();
            if ignore_marker && rel_base.is_empty() && name == INTERNAL_MARKER_FILE {
                continue;
            }
            let full = entry.path();
            let rel = if rel_base.is_empty() {
                name
            } else {
                format!("{}/{}", rel_base, name)
            };

            let ft = entry.file_type().map_err(|e| {
                AppError::from_io(e, "inspecionar arquivo", Some(&full.to_string_lossy()))
            })?;

            if ft.is_dir() {
                res.dir_count += 1;
                walk(&full, &rel, ignore_marker, res)?;
            } else if ft.is_file() {
                let meta = fs::metadata(&full).map_err(|e| {
                    AppError::from_io(e, "ler metadados do arquivo", Some(&full.to_string_lossy()))
                })?;
                let size = meta.len();
                let mtime_ms = meta.modified().map(system_time_to_ms).unwrap_or(0);
                res.file_count += 1;
                res.total_bytes += size;
                if mtime_ms > res.latest_mtime_ms {
                    res.latest_mtime_ms = mtime_ms;
                }
                res.files.push(FileEntryInfo {
                    rel_path: rel,
                    size,
                    mtime_ms,
                });
            }
        }
        Ok(())
    }

    walk(dir_path, "", ignore_marker, &mut result)?;
    result.files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    result.latest_mtime_iso = ms_to_iso(result.latest_mtime_ms);
    Ok(result)
}

pub fn build_directory_fingerprint(dir_path: &Path) -> Result<DirectoryFingerprint, AppError> {
    let scan = scan_directory(dir_path, true)?;
    let mut hasher = Sha256::new();
    for f in &scan.files {
        hasher.update(format!("{}|{}|{}\n", f.rel_path, f.size, f.mtime_ms).as_bytes());
    }
    let digest = format!("{:x}", hasher.finalize());
    Ok(DirectoryFingerprint {
        file_count: scan.file_count,
        total_bytes: scan.total_bytes,
        latest_mtime_ms: scan.latest_mtime_ms,
        latest_mtime_iso: scan.latest_mtime_iso,
        digest,
        files: scan.files,
    })
}

pub fn diff_fingerprints(
    before: &DirectoryFingerprint,
    after: &DirectoryFingerprint,
) -> FingerprintDiff {
    let before_map: HashMap<&str, &FileEntryInfo> = before
        .files
        .iter()
        .map(|f| (f.rel_path.as_str(), f))
        .collect();
    let after_map: HashMap<&str, &FileEntryInfo> = after
        .files
        .iter()
        .map(|f| (f.rel_path.as_str(), f))
        .collect();

    let mut added = Vec::new();
    let mut modified = Vec::new();
    let mut removed = Vec::new();

    for (rel, af) in &after_map {
        match before_map.get(rel) {
            None => added.push((*rel).to_string()),
            Some(bf) => {
                if bf.size != af.size || (bf.mtime_ms - af.mtime_ms).abs() > 1500 {
                    modified.push((*rel).to_string());
                }
            }
        }
    }

    for rel in before_map.keys() {
        if !after_map.contains_key(rel) {
            removed.push((*rel).to_string());
        }
    }

    let changed = !added.is_empty() || !modified.is_empty() || !removed.is_empty();
    let total_changed = added.len() + modified.len() + removed.len();
    let mut sample = Vec::new();
    sample.extend(modified.iter().cloned());
    sample.extend(added.iter().cloned());
    sample.extend(removed.iter().cloned());
    sample.truncate(8);

    FingerprintDiff {
        changed,
        added_count: added.len(),
        modified_count: modified.len(),
        removed_count: removed.len(),
        total_changed,
        sample_changed: sample,
        before_latest_mtime_iso: before.latest_mtime_iso.clone(),
        after_latest_mtime_iso: after.latest_mtime_iso.clone(),
        is_newer: after.latest_mtime_ms > before.latest_mtime_ms,
    }
}

pub fn check_directory_unlocked(dir_path: &Path) -> Result<(), AppError> {
    if !dir_path.exists() {
        return Ok(());
    }
    fn walk(current: &Path) -> Result<(), AppError> {
        let entries = fs::read_dir(current).map_err(|e| {
            AppError::from_io(e, "verificar bloqueio de arquivos", Some(&current.to_string_lossy()))
        })?;
        for entry_res in entries {
            let entry = match entry_res {
                Ok(e) => e,
                Err(_) => continue,
            };
            let full = entry.path();
            if let Ok(ft) = entry.file_type() {
                if ft.is_dir() {
                    walk(&full)?;
                } else if ft.is_file() {
                    if let Err(e) = OpenOptions::new().read(true).write(true).open(&full) {
                        if matches!(e.raw_os_error(), Some(32) | Some(33))
                            || e.kind() == std::io::ErrorKind::PermissionDenied
                        {
                            return Err(AppError::new(
                                "ERR_FILE_LOCKED",
                                "Arquivos de save em uso no momento",
                                format!(
                                    "O arquivo \"{}\" está travado por outro processo.",
                                    full.to_string_lossy()
                                ),
                            )
                            .with_status(409)
                            .with_suggestion("Feche completamente o GTA VI / larp.exe e o OneDrive antes de trocar ou restaurar saves.")
                            .with_details(json!({ "path": full.to_string_lossy(), "originalMessage": e.to_string() })));
                        }
                    }
                }
            }
        }
        Ok(())
    }
    walk(dir_path)
}

pub fn check_disk_space(dest_path: &Path, required_bytes: u64, context: &str) -> Result<(), AppError> {
    let mut probe = dest_path.to_path_buf();
    while !probe.exists() {
        if let Some(parent) = probe.parent() {
            if parent == probe {
                break;
            }
            probe = parent.to_path_buf();
        } else {
            break;
        }
    }
    if let Ok(avail) = fs2::available_space(&probe) {
        let needed = (required_bytes as f64 * 1.1) as u64 + 5 * 1024 * 1024;
        if avail < needed {
            return Err(AppError::new(
                "ERR_DISK_FULL",
                "Espaço insuficiente em disco",
                format!(
                    "Falta espaço no disco para {}. Necessário ~{}, disponível {}.",
                    context,
                    format_bytes(needed),
                    format_bytes(avail)
                ),
            )
            .with_status(507)
            .with_suggestion("Libere espaço no disco ou apague backups antigos na aba \"Backups\"."));
        }
    }
    Ok(())
}

pub fn copy_directory_verified(
    src_dir: &Path,
    dest_dir: &Path,
    ignore_marker: bool,
    context: &str,
) -> Result<DirectoryScan, AppError> {
    if !src_dir.exists() {
        return Err(AppError::new(
            "ERR_PATH_NOT_FOUND",
            "Pasta de origem não encontrada",
            format!("A pasta de origem \"{}\" não existe.", src_dir.to_string_lossy()),
        )
        .with_status(404));
    }

    let src_scan = scan_directory(src_dir, ignore_marker)?;
    check_disk_space(dest_dir, src_scan.total_bytes, context)?;

    fs::create_dir_all(dest_dir)
        .map_err(|e| AppError::from_io(e, context, Some(&dest_dir.to_string_lossy())))?;

    fn copy_rec(src: &Path, dst: &Path, rel_base: &str, ignore_marker: bool, context: &str) -> Result<(), AppError> {
        let entries = fs::read_dir(src)
            .map_err(|e| AppError::from_io(e, context, Some(&src.to_string_lossy())))?;
        for entry_res in entries {
            let entry = entry_res
                .map_err(|e| AppError::from_io(e, context, Some(&src.to_string_lossy())))?;
            let name = entry.file_name().to_string_lossy().to_string();
            if ignore_marker && rel_base.is_empty() && name == INTERNAL_MARKER_FILE {
                continue;
            }
            let from = entry.path();
            let to = dst.join(&name);
            let rel = if rel_base.is_empty() {
                name
            } else {
                format!("{}/{}", rel_base, name)
            };

            let ft = entry
                .file_type()
                .map_err(|e| AppError::from_io(e, context, Some(&from.to_string_lossy())))?;

            if ft.is_dir() {
                fs::create_dir_all(&to)
                    .map_err(|e| AppError::from_io(e, context, Some(&to.to_string_lossy())))?;
                copy_rec(&from, &to, &rel, ignore_marker, context)?;
            } else if ft.is_file() {
                fs::copy(&from, &to)
                    .map_err(|e| AppError::from_io(e, context, Some(&from.to_string_lossy())))?;
                if let Ok(meta) = fs::metadata(&from) {
                    if let Ok(mtime) = meta.modified() {
                        if let Ok(f) = OpenOptions::new().write(true).open(&to) {
                            let _ = f.set_modified(mtime);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    copy_rec(src_dir, dest_dir, "", ignore_marker, context)?;

    let dest_scan = scan_directory(dest_dir, ignore_marker)?;
    if dest_scan.file_count != src_scan.file_count || dest_scan.total_bytes != src_scan.total_bytes {
        return Err(AppError::new(
            "ERR_COPY_VERIFICATION_FAILED",
            "Falha na verificação de integridade da cópia",
            format!(
                "Os arquivos copiados não bateram com a origem (origem: {} arquivos / {}; destino: {} arquivos / {}).",
                src_scan.file_count,
                format_bytes(src_scan.total_bytes),
                dest_scan.file_count,
                format_bytes(dest_scan.total_bytes)
            ),
        )
        .with_status(500)
        .with_suggestion("Verifique se o jogo estava gravando arquivos ou se o antivírus bloqueou algum arquivo."));
    }

    Ok(dest_scan)
}

pub fn remove_junction_only(junction_path: &Path) -> Result<(), AppError> {
    let info = inspect_path(junction_path)?;
    if !info.exists {
        return Ok(());
    }
    if info.kind != "junction" {
        return Err(AppError::new(
            "ERR_NOT_A_JUNCTION",
            "Operação abortada por segurança",
            format!(
                "O caminho \"{}\" é uma pasta real, não um Link Simbólico (Junction). Remoção direta bloqueada para proteger seus arquivos.",
                junction_path.to_string_lossy()
            ),
        ));
    }
    if let Err(e) = junction::delete(junction_path) {
        // Fallback: remove_dir remove apenas o reparse point no Windows
        fs::remove_dir(junction_path).map_err(|_| {
            AppError::from_io(
                e,
                "remover o link simbólico (Junction) antigo",
                Some(&junction_path.to_string_lossy()),
            )
        })?;
    }
    // junction::delete limpa o reparse point; remove a pasta vazia resultante se ainda existir
    if junction_path.exists() {
        let _ = fs::remove_dir(junction_path);
    }
    Ok(())
}

pub fn create_junction(target_real_dir: &Path, junction_path: &Path) -> Result<(), AppError> {
    if let Some(parent) = junction_path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            AppError::from_io(e, "criar pasta pai do Junction", Some(&parent.to_string_lossy()))
        })?;
    }
    fs::create_dir_all(target_real_dir).map_err(|e| {
        AppError::from_io(
            e,
            "garantir pasta do perfil no AppData",
            Some(&target_real_dir.to_string_lossy()),
        )
    })?;

    junction::create(target_real_dir, junction_path).map_err(|e| {
        AppError::new(
            "ERR_JUNCTION_UNSUPPORTED",
            "Não foi possível criar o Link Simbólico (Junction)",
            format!(
                "O Windows não permitiu criar um Junction em \"{}\" apontando para \"{}\": {}",
                junction_path.to_string_lossy(),
                target_real_dir.to_string_lossy(),
                e
            ),
        )
        .with_status(422)
        .with_suggestion("Verifique se o disco é NTFS (FAT32/exFAT e pastas de rede não suportam Junction) e se o jogo está fechado. Se preferir, alterne para o modo \"Cópia Segura\" nas Configurações.")
        .with_details(json!({
            "targetRealDir": target_real_dir.to_string_lossy(),
            "junctionPath": junction_path.to_string_lossy(),
            "originalMessage": e.to_string()
        }))
    })
}

pub fn remove_real_directory(dir_path: &Path) -> Result<(), AppError> {
    let info = inspect_path(dir_path)?;
    if !info.exists {
        return Ok(());
    }
    if info.kind == "junction" {
        return remove_junction_only(dir_path);
    }
    fs::remove_dir_all(dir_path).map_err(|e| {
        AppError::from_io(e, "limpar a pasta de destino", Some(&dir_path.to_string_lossy()))
    })
}

pub fn write_json_atomic<T: Serialize>(file_path: &Path, data: &T) -> Result<(), AppError> {
    if let Some(parent) = file_path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            AppError::from_io(e, "criar pasta de configuração", Some(&parent.to_string_lossy()))
        })?;
    }
    let tmp = file_path.with_extension(format!("json.{}.tmp", std::process::id()));
    let content = serde_json::to_string_pretty(data).map_err(|e| {
        AppError::new("ERR_SERIALIZE", "Erro ao serializar JSON", e.to_string()).with_status(500)
    })?;
    fs::write(&tmp, content).map_err(|e| {
        AppError::from_io(e, "gravar arquivo temporário", Some(&tmp.to_string_lossy()))
    })?;
    if file_path.exists() {
        let _ = fs::remove_file(file_path);
    }
    fs::rename(&tmp, file_path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        AppError::from_io(e, "salvar arquivo de configuração", Some(&file_path.to_string_lossy()))
    })
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".into();
    }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut idx = 0;
    let mut val = bytes as f64;
    while val >= 1024.0 && idx < units.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{} B", bytes)
    } else {
        format!("{:.2} {}", val, units[idx])
    }
}

pub fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in input.chars() {
        let mapped = match ch.to_ascii_lowercase() {
            'a'..='z' | '0'..='9' => Some(ch.to_ascii_lowercase()),
            'á' | 'à' | 'â' | 'ã' | 'Á' | 'À' | 'Â' | 'Ã' => Some('a'),
            'é' | 'è' | 'ê' | 'É' | 'È' | 'Ê' => Some('e'),
            'í' | 'ì' | 'î' | 'Í' | 'Ì' | 'Î' => Some('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'Ó' | 'Ò' | 'Ô' | 'Õ' => Some('o'),
            'ú' | 'ù' | 'û' | 'Ú' | 'Ù' | 'Û' => Some('u'),
            'ç' | 'Ç' => Some('c'),
            _ => None,
        };
        if let Some(c) = mapped {
            out.push(c);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
        if out.len() >= 32 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "perfil".into()
    } else {
        trimmed
    }
}

pub fn random_hex(len: usize) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    SystemTime::now().hash(&mut h);
    std::process::id().hash(&mut h);
    std::thread::current().id().hash(&mut h);
    let mut s = format!("{:016x}", h.finish());
    s.truncate(len);
    s
}
