use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

const MAX_LOG_SIZE_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: String,
    pub event: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<Value>,
}

pub struct Logger {
    log_dir: PathBuf,
    log_file: PathBuf,
    lock: Mutex<()>,
}

impl Logger {
    pub fn new(log_dir: PathBuf) -> Self {
        let log_file = log_dir.join("app.log");
        let _ = fs::create_dir_all(&log_dir);
        Self {
            log_dir,
            log_file,
            lock: Mutex::new(()),
        }
    }

    pub fn log_file_path(&self) -> &PathBuf {
        &self.log_file
    }

    fn rotate_if_needed(&self) {
        if let Ok(meta) = fs::metadata(&self.log_file) {
            if meta.len() >= MAX_LOG_SIZE_BYTES {
                let prev = self.log_dir.join("app.prev.log");
                let _ = fs::remove_file(&prev);
                let _ = fs::rename(&self.log_file, &prev);
            }
        }
    }

    pub fn write(&self, level: &str, event: &str, message: &str, meta: Option<Value>) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let entry = LogEntry {
            timestamp: Utc::now().to_rfc3339(),
            level: level.to_string(),
            event: event.to_string(),
            message: message.to_string(),
            meta,
        };
        let _ = fs::create_dir_all(&self.log_dir);
        self.rotate_if_needed();
        if let Ok(line) = serde_json::to_string(&entry) {
            if let Ok(mut file) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.log_file)
            {
                let _ = writeln!(file, "{}", line);
            }
        }
    }

    pub fn info(&self, event: &str, message: &str, meta: Option<Value>) {
        self.write("INFO", event, message, meta);
    }

    pub fn warn(&self, event: &str, message: &str, meta: Option<Value>) {
        self.write("WARN", event, message, meta);
    }

    pub fn error(&self, event: &str, message: &str, meta: Option<Value>) {
        self.write("ERROR", event, message, meta);
    }

    pub fn read_recent(&self, limit: usize) -> Vec<LogEntry> {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let content = match fs::read_to_string(&self.log_file) {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        let lines: Vec<&str> = content.lines().filter(|l| !l.trim().is_empty()).collect();
        let start = lines.len().saturating_sub(limit);
        lines[start..]
            .iter()
            .rev()
            .map(|line| {
                serde_json::from_str::<LogEntry>(line).unwrap_or(LogEntry {
                    timestamp: String::new(),
                    level: "INFO".into(),
                    event: "RAW".into(),
                    message: (*line).to_string(),
                    meta: None,
                })
            })
            .collect()
    }

    pub fn clear(&self) {
        {
            let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
            let _ = fs::write(&self.log_file, "");
        }
        self.info("LOG_CLEARED", "Arquivo de log limpo pelo usuário.", None);
    }
}
