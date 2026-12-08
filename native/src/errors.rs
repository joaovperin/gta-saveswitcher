use serde::Serialize;
use serde_json::{json, Value};
use std::io;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppErrorPayload {
    pub code: String,
    pub title: String,
    pub message: String,
    pub suggestion: Option<String>,
    pub rollback_status: Option<String>,
    pub details: Value,
}

#[derive(Debug, Clone)]
pub struct AppError {
    pub status_code: u16,
    pub payload: AppErrorPayload,
}

impl AppError {
    pub fn new(
        code: impl Into<String>,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            status_code: 400,
            payload: AppErrorPayload {
                code: code.into(),
                title: title.into(),
                message: message.into(),
                suggestion: Some(
                    "Verifique os logs na aba \"Logs & Diagnóstico\" e tente novamente.".into(),
                ),
                rollback_status: None,
                details: json!({}),
            },
        }
    }

    pub fn with_suggestion(mut self, suggestion: impl Into<String>) -> Self {
        self.payload.suggestion = Some(suggestion.into());
        self
    }

    pub fn with_status(mut self, status: u16) -> Self {
        self.status_code = status;
        self
    }

    pub fn with_details(mut self, details: Value) -> Self {
        self.payload.details = details;
        self
    }

    pub fn with_rollback(mut self, rollback: impl Into<String>) -> Self {
        self.payload.rollback_status = Some(rollback.into());
        self
    }

    pub fn to_response_json(&self) -> Value {
        json!({
            "ok": false,
            "error": self.payload
        })
    }

    pub fn from_io(err: io::Error, context: &str, path_hint: Option<&str>) -> Self {
        let raw_os = err.raw_os_error();
        let kind = err.kind();
        let hint = path_hint
            .filter(|s| !s.is_empty())
            .map(|s| format!(" (\"{}\")", s))
            .unwrap_or_default();

        // Windows ERROR_SHARING_VIOLATION (32), ERROR_LOCK_VIOLATION (33)
        if matches!(raw_os, Some(32) | Some(33)) {
            return Self::new(
                "ERR_FILE_LOCKED",
                "Arquivo em uso por outro programa",
                format!(
                    "Não foi possível {} porque um arquivo ou pasta{} está bloqueado no momento.",
                    context, hint
                ),
            )
            .with_status(409)
            .with_suggestion("Feche completamente o GTA VI / larp.exe (e verifique se o OneDrive não está sincronizando a pasta), depois tente novamente.")
            .with_details(json!({ "path": path_hint, "osError": raw_os, "originalMessage": err.to_string() }));
        }

        // Windows ERROR_DISK_FULL (112)
        if raw_os == Some(112) {
            return Self::new(
                "ERR_DISK_FULL",
                "Espaço insuficiente em disco",
                format!(
                    "Não há espaço livre suficiente no disco para {}{}.",
                    context, hint
                ),
            )
            .with_status(507)
            .with_suggestion("Libere espaço no disco ou apague backups antigos na aba \"Backups\" e tente novamente.")
            .with_details(json!({ "path": path_hint, "osError": raw_os, "originalMessage": err.to_string() }));
        }

        match kind {
            io::ErrorKind::PermissionDenied => Self::new(
                "ERR_PERMISSION_DENIED",
                "Sem permissão ou acesso bloqueado",
                format!(
                    "O Windows bloqueou o acesso ao tentar {}{}.",
                    context, hint
                ),
            )
            .with_status(403)
            .with_suggestion("Verifique se o jogo está fechado, se o Acesso a Pastas Controlado do Windows Defender não está bloqueando, ou se a pasta exige permissão elevada.")
            .with_details(json!({ "path": path_hint, "osError": raw_os, "originalMessage": err.to_string() })),

            io::ErrorKind::NotFound => Self::new(
                "ERR_PATH_NOT_FOUND",
                "Pasta ou arquivo não encontrado",
                format!(
                    "Não foi possível encontrar o caminho necessário ao {}{}.",
                    context, hint
                ),
            )
            .with_status(404)
            .with_suggestion("Verifique nas Configurações se a pasta de saves do jogo e a pasta do launcher ainda existem.")
            .with_details(json!({ "path": path_hint, "osError": raw_os, "originalMessage": err.to_string() })),

            _ => Self::new(
                "ERR_SYSTEM_FAILURE",
                "Falha inesperada do sistema",
                format!("Ocorreu um erro ao {}{}: {}", context, hint, err),
            )
            .with_status(500)
            .with_suggestion("Consulte os detalhes técnicos abaixo ou a aba \"Logs & Diagnóstico\". Nenhum backup anterior foi apagado.")
            .with_details(json!({ "path": path_hint, "osError": raw_os, "originalMessage": err.to_string() })),
        }
    }
}
