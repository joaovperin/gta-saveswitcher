use crate::errors::AppError;
use crate::fs_utils::{write_json_atomic, DirectoryFingerprint};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSession {
    pub profile_id: String,
    pub profile_name: String,
    pub applied_at: String,
    pub mode: String,
    pub fingerprint: Option<DirectoryFingerprint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub game_save_dir: String,
    #[serde(default)]
    pub launcher_dir: String,
    #[serde(default)]
    pub launcher_exe: String,
    #[serde(default)]
    pub launcher_args: String,
    #[serde(default)]
    pub disable_true_keys: bool,
    #[serde(default)]
    pub disable_achievements: bool,
    #[serde(default)]
    pub active_profile_id: Option<String>,
    #[serde(default)]
    pub active_session: Option<ActiveSession>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub last_used_at: Option<String>,
    /// Como o launcher abriu o jogo da última vez (copiado pelo YAGL).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct_launch: Option<crate::direct_launch::DirectLaunch>,
    /// "direct" = direto pela receita copiada (só se escolhido); vazio ou "launcher" = pelo launcher, que usa a config da própria build.
    #[serde(default)]
    pub launch_mode: String,
    /// De onde vêm as versões desta build. None = o que a própria build informa; vazio = nenhum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub game_save_dir: String,
    #[serde(default)]
    pub launcher_dir: String,
    #[serde(default)]
    pub launcher_exe: String,
    #[serde(default)]
    pub launcher_args: String,
    #[serde(default)]
    pub disable_true_keys: bool,
    #[serde(default)]
    pub disable_achievements: bool,
    #[serde(default = "default_switch_mode")]
    pub switch_mode: String,
    #[serde(default = "default_true")]
    pub auto_backup_before_play: bool,
    #[serde(default = "default_max_backups")]
    pub max_auto_backups: usize,
    #[serde(default)]
    pub active_profile_id: Option<String>,
    #[serde(default)]
    pub selected_profile_id: Option<String>,
    #[serde(default)]
    pub active_session: Option<ActiveSession>,
    #[serde(default)]
    pub launchers: Vec<LauncherProfile>,
    #[serde(default)]
    pub selected_launcher_id: Option<String>,
    #[serde(default = "default_true")]
    pub disable_ads: bool,
    #[serde(default)]
    pub steam_deck: bool,
    /// Steam Deck preset: output size (`1280x800`) and DLSS mode (`balanced`, "" = leave alone).
    #[serde(default = "default_deck_resolution")]
    pub steam_deck_resolution: String,
    #[serde(default = "default_deck_upscaler_mode")]
    pub steam_deck_upscaler_mode: String,
    /// Envio dos perfis pra nuvem via Ludusavi quando o jogo fecha.
    #[serde(default)]
    pub cloud_sync_enabled: bool,
    /// Caminho do ludusavi.exe ("" = procurar onde o winget instala).
    #[serde(default)]
    pub ludusavi_path: String,
    #[serde(default)]
    pub last_cloud_sync: Option<LastCloudSync>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastCloudSync {
    /// RFC 3339
    pub at: String,
    pub outcome: crate::cloud::CloudOutcome,
}

fn default_deck_resolution() -> String {
    crate::resolution::DEFAULT_RESOLUTION.into()
}
fn default_deck_upscaler_mode() -> String {
    crate::resolution::DEFAULT_UPSCALER_MODE.into()
}

fn default_version() -> u32 {
    1
}
fn default_switch_mode() -> String {
    "junction".into()
}
fn default_true() -> bool {
    true
}
fn default_max_backups() -> usize {
    25
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: 1,
            game_save_dir: String::new(),
            launcher_dir: String::new(),
            launcher_exe: String::new(),
            launcher_args: String::new(),
            disable_true_keys: false,
            disable_achievements: false,
            switch_mode: "junction".into(),
            auto_backup_before_play: true,
            max_auto_backups: 25,
            active_profile_id: None,
            selected_profile_id: None,
            active_session: None,
            launchers: Vec::new(),
            selected_launcher_id: None,
            disable_ads: true,
            steam_deck: false,
            steam_deck_resolution: default_deck_resolution(),
            steam_deck_upscaler_mode: default_deck_upscaler_mode(),
            cloud_sync_enabled: false,
            ludusavi_path: String::new(),
            last_cloud_sync: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileMeta {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub source_mode: String,
    #[serde(default)]
    pub original_source_dir: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub last_used_at: Option<String>,
    #[serde(default)]
    pub disable_true_keys: Option<bool>,
    #[serde(default)]
    pub disable_achievements: Option<bool>,
    #[serde(default)]
    pub playtime_seconds: u64,
    #[serde(default)]
    pub playtime_sessions: u32,
    #[serde(default)]
    pub last_session_seconds: u64,
    /// Mod da biblioteca -> ligado neste perfil. Mod que não aparece aqui usa o padrão dele.
    #[serde(default)]
    pub mods: std::collections::BTreeMap<String, bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupMeta {
    pub id: String,
    pub created_at: String,
    pub reason: String,
    #[serde(default)]
    pub manual: bool,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(default)]
    pub profile_name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub source_dir: String,
    #[serde(default)]
    pub file_count: usize,
    #[serde(default)]
    pub total_bytes: u64,
    #[serde(default)]
    pub latest_file_mtime_iso: Option<String>,
}

pub struct AppStore {
    pub data_dir: PathBuf,
    pub config_file: PathBuf,
    pub profiles_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl AppStore {
    pub fn new(custom_data_dir: Option<PathBuf>) -> Result<Self, AppError> {
        let data_dir = if let Some(d) = custom_data_dir {
            d
        } else if let Ok(env_dir) = env::var("GTAVI_SWITCHER_DATA_DIR") {
            PathBuf::from(env_dir)
        } else {
            let appdata = env::var("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|_| {
                    PathBuf::from(env::var("USERPROFILE").unwrap_or_else(|_| ".".into()))
                        .join("AppData")
                        .join("Roaming")
                });
            appdata.join("GTAVISaveSwitcher")
        };

        let store = Self {
            config_file: data_dir.join("config.json"),
            profiles_dir: data_dir.join("profiles"),
            backups_dir: data_dir.join("backups"),
            logs_dir: data_dir.join("logs"),
            data_dir,
        };
        store.ensure_structure()?;
        Ok(store)
    }

    pub fn ensure_structure(&self) -> Result<(), AppError> {
        for dir in [
            &self.data_dir,
            &self.profiles_dir,
            &self.backups_dir,
            &self.logs_dir,
        ] {
            fs::create_dir_all(dir).map_err(|e| {
                AppError::from_io(
                    e,
                    "inicializar a pasta do aplicativo no AppData",
                    Some(&dir.to_string_lossy()),
                )
            })?;
        }
        if !self.config_file.exists() {
            write_json_atomic(&self.config_file, &AppConfig::default())?;
        }
        Ok(())
    }

    pub fn get_config(&self) -> AppConfig {
        let _ = self.ensure_structure();
        fs::read_to_string(&self.config_file)
            .ok()
            .and_then(|s| serde_json::from_str::<AppConfig>(s.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default()
    }

    pub fn save_config(&self, cfg: &AppConfig) -> Result<AppConfig, AppError> {
        write_json_atomic(&self.config_file, cfg)?;
        Ok(cfg.clone())
    }

    pub fn get_profile_root(&self, id: &str) -> PathBuf {
        self.profiles_dir.join(id)
    }

    pub fn get_profile_meta_path(&self, id: &str) -> PathBuf {
        self.get_profile_root(id).join("meta.json")
    }

    pub fn get_profile_save_dir(&self, id: &str) -> PathBuf {
        self.get_profile_root(id).join("save")
    }

    pub fn get_profile_achievements_dir(&self, id: &str) -> PathBuf {
        self.get_profile_root(id).join("achievements")
    }

    pub fn list_profiles_raw(&self) -> Result<Vec<ProfileMeta>, AppError> {
        self.ensure_structure()?;
        let entries = fs::read_dir(&self.profiles_dir).map_err(|e| {
            AppError::from_io(
                e,
                "listar os perfis no AppData",
                Some(&self.profiles_dir.to_string_lossy()),
            )
        })?;
        let mut profiles = Vec::new();
        for entry in entries.flatten() {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let id = entry.file_name().to_string_lossy().to_string();
                if let Some(meta) = self.get_profile_raw(&id) {
                    profiles.push(meta);
                }
            }
        }
        profiles.sort_by(|a, b| {
            let ka = a.last_used_at.as_deref().unwrap_or(&a.created_at);
            let kb = b.last_used_at.as_deref().unwrap_or(&b.created_at);
            kb.cmp(ka)
        });
        Ok(profiles)
    }

    pub fn get_profile_raw(&self, id: &str) -> Option<ProfileMeta> {
        if id.trim().is_empty() {
            return None;
        }
        fs::read_to_string(self.get_profile_meta_path(id))
            .ok()
            .and_then(|s| serde_json::from_str::<ProfileMeta>(s.trim_start_matches('\u{feff}')).ok())
    }

    pub fn require_profile(&self, id: &str) -> Result<ProfileMeta, AppError> {
        self.get_profile_raw(id).ok_or_else(|| {
            AppError::new(
                "ERR_PROFILE_NOT_FOUND",
                "Perfil não encontrado",
                format!("O perfil \"{}\" não existe mais ou foi removido.", id),
            )
            .with_status(404)
            .with_suggestion("Atualize a lista de perfis e selecione um perfil válido.")
        })
    }

    pub fn save_profile_meta(&self, profile: &ProfileMeta) -> Result<(), AppError> {
        write_json_atomic(&self.get_profile_meta_path(&profile.id), profile)
    }

    pub fn get_backup_root(&self, id: &str) -> PathBuf {
        self.backups_dir.join(id)
    }

    pub fn get_backup_meta_path(&self, id: &str) -> PathBuf {
        self.get_backup_root(id).join("backup-meta.json")
    }

    pub fn get_backup_save_dir(&self, id: &str) -> PathBuf {
        self.get_backup_root(id).join("save")
    }

    pub fn list_backups_raw(&self) -> Result<Vec<BackupMeta>, AppError> {
        self.ensure_structure()?;
        let entries = fs::read_dir(&self.backups_dir).map_err(|e| {
            AppError::from_io(
                e,
                "listar os backups",
                Some(&self.backups_dir.to_string_lossy()),
            )
        })?;
        let mut backups = Vec::new();
        for entry in entries.flatten() {
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                let id = entry.file_name().to_string_lossy().to_string();
                if let Ok(raw) = fs::read_to_string(self.get_backup_meta_path(&id)) {
                    if let Ok(meta) = serde_json::from_str::<BackupMeta>(raw.trim_start_matches('\u{feff}')) {
                        backups.push(meta);
                    }
                }
            }
        }
        backups.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(backups)
    }

    pub fn require_backup(&self, id: &str) -> Result<BackupMeta, AppError> {
        fs::read_to_string(self.get_backup_meta_path(id))
            .ok()
            .and_then(|s| serde_json::from_str::<BackupMeta>(s.trim_start_matches('\u{feff}')).ok())
            .ok_or_else(|| {
                AppError::new(
                    "ERR_BACKUP_NOT_FOUND",
                    "Backup não encontrado",
                    format!("O backup \"{}\" não foi encontrado no disco.", id),
                )
                .with_status(404)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ads_start_off_but_a_saved_choice_stays() {
        assert!(AppConfig::default().disable_ads);
        let mut v = serde_json::to_value(AppConfig::default()).unwrap();
        v["disableAds"] = false.into();
        let kept: AppConfig = serde_json::from_value(v.clone()).unwrap();
        assert!(!kept.disable_ads);
        v.as_object_mut().unwrap().remove("disableAds");
        let missing: AppConfig = serde_json::from_value(v).unwrap();
        assert!(missing.disable_ads);
    }
}
