#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_update;
mod build_updates;
mod catalog;
mod cloud;
mod errors;
mod fs_utils;
mod local_achievements;
mod logger;
mod mod_updates;
mod mods;
mod direct_launch;
mod resolution;
mod store;
mod switcher;
mod windows_ops;

use errors::AppError;
use http::{Response, StatusCode};
use serde_json::{json, Value};
use std::sync::Arc;
use switcher::SaveSwitcher;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::WindowBuilderExtWindows,
    window::{Fullscreen, Icon, Theme, WindowBuilder},
};
use wry::WebViewBuilder;

const INDEX_HTML: &str = include_str!("../../public/index.html");
const STYLES_CSS: &str = include_str!("../../public/styles.css");
const APP_JS: &str = include_str!("../../public/app.js");

fn build_window_icon() -> Option<Icon> {
    let size: u32 = 64;
    let s = size as f32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let r = s * 0.22;
    let cx = s / 2.0;
    let cy = s / 2.0;

    let mut set_px = |x: i32, y: i32, cr: u8, cg: u8, cb: u8, ca: u8| {
        if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 {
            return;
        }
        let idx = ((y as u32 * size + x as u32) * 4) as usize;
        let a = ca as f32 / 255.0;
        let inv = 1.0 - a;
        rgba[idx] = (cr as f32 * a + rgba[idx] as f32 * inv).round() as u8;
        rgba[idx + 1] = (cg as f32 * a + rgba[idx + 1] as f32 * inv).round() as u8;
        rgba[idx + 2] = (cb as f32 * a + rgba[idx + 2] as f32 * inv).round() as u8;
        rgba[idx + 3] = (ca as f32 + rgba[idx + 3] as f32 * inv).min(255.0).round() as u8;
    };

    for y in 0..size {
        for x in 0..size {
            let hw = s / 2.0 - s * 0.04 - r;
            let hh = s / 2.0 - s * 0.04 - r;
            let dx = ((x as f32 + 0.5 - cx).abs() - hw).max(0.0);
            let dy = ((y as f32 + 0.5 - cy).abs() - hh).max(0.0);
            let d = dx.hypot(dy) - r;
            if d <= 0.5 {
                let alpha = if d < -0.5 { 255 } else { ((0.5 - d) * 255.0).round() as u8 };
                let t = (x as f32 + y as f32) / (2.0 * s);
                if d > -s * 0.08 {
                    set_px(
                        x as i32,
                        y as i32,
                        (255.0 * (1.0 - t * 0.45)).round() as u8,
                        (46.0 + t * 180.0).round() as u8,
                        (147.0 + t * 108.0).min(255.0).round() as u8,
                        alpha,
                    );
                } else {
                    set_px(
                        x as i32,
                        y as i32,
                        (18.0 + t * 14.0) as u8,
                        (14.0 + t * 12.0) as u8,
                        (34.0 + t * 20.0) as u8,
                        alpha,
                    );
                }
            }
        }
    }

    let mut draw_seg = |x1: f32, y1: f32, x2: f32, y2: f32, thick: f32| {
        let min_x = (x1.min(x2) - thick - 1.0).floor() as i32;
        let max_x = (x1.max(x2) + thick + 1.0).ceil() as i32;
        let min_y = (y1.min(y2) - thick - 1.0).floor() as i32;
        let max_y = (y1.max(y2) + thick + 1.0).ceil() as i32;
        let vx = x2 - x1;
        let vy = y2 - y1;
        let l2 = (vx * vx + vy * vy).max(1.0);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let proj = (((x as f32 - x1) * vx + (y as f32 - y1) * vy) / l2).clamp(0.0, 1.0);
                let px = x1 + proj * vx;
                let py = y1 + proj * vy;
                let dist = (x as f32 - px).hypot(y as f32 - py) - thick;
                if dist <= 0.5 {
                    let a = if dist < -0.5 { 255 } else { ((0.5 - dist) * 255.0).round() as u8 };
                    let t = (x as f32 + y as f32) / (2.0 * s);
                    set_px(
                        x,
                        y,
                        255,
                        (46.0 + t * 155.0).clamp(0.0, 255.0) as u8,
                        (147.0 * (1.0 - t) + 255.0 * t).clamp(0.0, 255.0) as u8,
                        a,
                    );
                }
            }
        }
    };

    let th = s * 0.068;
    draw_seg(s * 0.24, s * 0.28, s * 0.41, s * 0.72, th);
    draw_seg(s * 0.41, s * 0.72, s * 0.58, s * 0.28, th);
    draw_seg(s * 0.73, s * 0.28, s * 0.73, s * 0.72, th);

    Icon::from_rgba(rgba, size, size).ok()
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn json_response(status: u16, value: Value) -> Response<Vec<u8>> {
    let body = serde_json::to_vec(&value).unwrap_or_else(|_| b"{\"ok\":false}".to_vec());
    Response::builder()
        .status(StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR))
        .header("Content-Type", "application/json; charset=utf-8")
        .header("Cache-Control", "no-store")
        .body(body)
        .unwrap()
}

fn handle_api(
    switcher: &Arc<SaveSwitcher>,
    method: &str,
    path: &str,
    query: &str,
    body_bytes: &[u8],
) -> Response<Vec<u8>> {
    let body: Value = if body_bytes.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(body_bytes) {
            Ok(v) => v,
            Err(_) => {
                return json_response(
                    400,
                    AppError::new("ERR_INVALID_JSON", "Dados inválidos", "JSON malformado.").to_response_json(),
                )
            }
        }
    };

    let result: Result<(u16, Value), AppError> = (|| match (method, path) {
        ("GET", "/api/ping") => Ok((200, json!({
            "ok": true,
            "app": "gta6-saveswitcher",
            "version": env!("CARGO_PKG_VERSION"),
            "native": true
        }))),
        ("POST", "/api/heartbeat") => Ok((200, json!({ "ok": true, "active": windows_ops::window_in_use() }))),
        ("POST", "/api/window-closed") => Ok((200, json!({ "ok": true }))),

        ("GET", "/api/state") => Ok((200, json!({ "ok": true, "state": switcher.get_state()? }))),

        ("POST", "/api/settings") => {
            let cfg = switcher.update_settings(&body)?;
            Ok((200, json!({ "ok": true, "config": cfg, "state": switcher.get_state()? })))
        }

        ("POST", "/api/pick-folder") => {
            let title = body.get("title").and_then(|v| v.as_str()).unwrap_or("Selecione uma pasta");
            let init = body.get("initialDir").and_then(|v| v.as_str()).unwrap_or("");
            let picked = windows_ops::pick_folder(title, init);
            Ok((200, json!({ "ok": true, "path": picked })))
        }

        ("POST", "/api/pick-file") => {
            let title = body
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Selecione o executável do Launcher");
            let init = body.get("initialDir").and_then(|v| v.as_str()).unwrap_or("");
            let picked = windows_ops::pick_executable_file(title, init);
            Ok((200, json!({ "ok": true, "path": picked })))
        }

        ("POST", "/api/open-explorer") => {
            let p = body.get("path").and_then(|v| v.as_str()).unwrap_or("");
            windows_ops::open_in_explorer(p)?;
            Ok((200, json!({ "ok": true })))
        }

        ("POST", "/api/open-truekeys-ini") => {
            let path = switcher.open_truekeys_ini()?;
            Ok((200, json!({ "ok": true, "path": path })))
        }

        ("POST", "/api/open-achievements-config") => {
            let path = switcher.open_achievements_config()?;
            Ok((200, json!({ "ok": true, "path": path })))
        }

        ("POST", "/api/open-achievements-log") => {
            let path = switcher.open_achievements_log()?;
            Ok((200, json!({ "ok": true, "path": path })))
        }

        ("POST", "/api/dlc") => {
            let enabled = body.get("enabled").and_then(|v| v.as_bool()).unwrap_or(false);
            let dlc_status = switcher.set_dlc_enabled(enabled)?;
            Ok((200, json!({ "ok": true, "dlcStatus": dlc_status, "state": switcher.get_state()? })))
        }

        ("POST", "/api/preview-folder") => {
            let p = body.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let preview = switcher.preview_save_folder(p)?;
            Ok((200, json!({ "ok": true, "preview": preview })))
        }

        ("POST", "/api/scan-launcher") => {
            let dir = body.get("dir").and_then(|v| v.as_str()).unwrap_or("");
            let exes = windows_ops::find_executables_in_dir(dir);
            Ok((200, json!({ "ok": true, "executables": exes })))
        }

        ("POST", "/api/profiles") => {
            let mut res = switcher.create_profile(&body)?;
            if let Some(obj) = res.as_object_mut() {
                obj.insert("ok".into(), json!(true));
                obj.insert("state".into(), switcher.get_state()?);
            }
            Ok((201, res))
        }

        ("POST", "/api/profiles/import-zip") => {
            let mut zip_path = body
                .get("zipPath")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if zip_path.is_empty() {
                match windows_ops::pick_zip_file("Importar Perfil (.zip)", "") {
                    Some(p) => zip_path = p,
                    None => return Ok((200, json!({ "ok": true, "cancelled": true }))),
                }
            }
            let mut res = switcher.import_profile_zip(&zip_path, &body)?;
            if let Some(obj) = res.as_object_mut() {
                obj.insert("ok".into(), json!(true));
                obj.insert("cancelled".into(), json!(false));
                obj.insert("state".into(), switcher.get_state()?);
            }
            Ok((201, res))
        }

        ("POST", "/api/launchers") => {
            let launcher = switcher.create_launcher(&body)?;
            Ok((201, json!({ "ok": true, "launcher": launcher, "state": switcher.get_state()? })))
        }

        ("POST", "/api/launchers/restore-zip/pick") => {
            let initial = switcher.build_backups_dir();
            let init_str = if initial.is_dir() {
                initial.to_string_lossy().to_string()
            } else {
                String::new()
            };
            match windows_ops::pick_zip_file("Escolher backup de Build (.zip)", &init_str) {
                Some(p) => Ok((200, json!({ "ok": true, "cancelled": false, "zipPath": p }))),
                None => Ok((200, json!({ "ok": true, "cancelled": true }))),
            }
        }

        ("POST", "/api/launchers/restore-zip/check") => {
            let zip_path = body.get("zipPath").and_then(|v| v.as_str()).unwrap_or("");
            let res = switcher.check_restore_build_zip(zip_path, &body)?;
            Ok((200, res))
        }

        ("POST", "/api/launchers/restore-zip") => {
            let zip_path = body.get("zipPath").and_then(|v| v.as_str()).unwrap_or("");
            let mut res = switcher.restore_build_zip(zip_path, &body)?;
            if let Some(obj) = res.as_object_mut() {
                obj.insert("ok".into(), json!(true));
                obj.insert("state".into(), switcher.get_state()?);
            }
            Ok((201, res))
        }

        ("POST", "/api/sync-session") => {
            let mut res = switcher.sync_current_session(&body)?;
            if let Some(obj) = res.as_object_mut() {
                obj.insert("ok".into(), json!(true));
                obj.insert("state".into(), switcher.get_state()?);
            }
            Ok((200, res))
        }

        ("POST", "/api/mods/scan") => {
            let mut req = body.clone();
            match body.get("pick").and_then(|v| v.as_str()) {
                Some("zip") => match windows_ops::pick_zip_file("Escolha o .zip do mod", "") {
                    Some(p) => req["path"] = json!(p),
                    None => return Ok((200, json!({ "ok": true, "cancelled": true }))),
                },
                Some("folder") => match windows_ops::pick_folder("Escolha a pasta do mod", "") {
                    Some(p) => req["path"] = json!(p),
                    None => return Ok((200, json!({ "ok": true, "cancelled": true }))),
                },
                _ => {}
            }
            let mut res = switcher.scan_mods(&req)?;
            if let Some(obj) = res.as_object_mut() {
                obj.insert("ok".into(), json!(true));
            }
            Ok((200, res))
        }

        ("POST", "/api/mods/import") => {
            let m = switcher.import_mod(&body)?;
            Ok((201, json!({ "ok": true, "mod": m, "state": switcher.get_state()? })))
        }

        ("POST", "/api/mods/apply") => {
            let res = switcher.apply_mods_now()?;
            Ok((200, json!({ "ok": true, "applied": res["applied"], "state": switcher.get_state()? })))
        }

        ("GET", "/api/app-update") => Ok((200, json!({ "ok": true, "app": switcher.check_app_update() }))),

        ("POST", "/api/app-update/open") => {
            switcher.open_app_page()?;
            Ok((200, json!({ "ok": true })))
        }

        ("POST", "/api/app-update/install") => {
            let res = switcher.install_app_update()?;
            Ok((200, json!({ "ok": true, "updated": res })))
        }

        ("GET", "/api/mod-updates") => Ok((200, json!({ "ok": true, "items": switcher.check_mod_updates() }))),

        ("GET", "/api/build-updates") => Ok((200, json!({ "ok": true, "items": switcher.check_build_updates() }))),

        ("POST", "/api/mod-updates/open") => {
            switcher.open_mod_page(&body)?;
            Ok((200, json!({ "ok": true })))
        }

        ("POST", "/api/mod-updates/install") => {
            let res = switcher.install_mod_update(&body)?;
            Ok((200, json!({ "ok": true, "updated": res, "state": switcher.get_state()? })))
        }

        ("GET", "/api/catalog") => Ok((200, switcher.mod_catalog(query.contains("live=1"))?)),

        ("POST", "/api/catalog/sources") => Ok((200, switcher.change_mod_sources(&body)?)),

        ("POST", "/api/catalog/open") => {
            switcher.open_catalog_page(&body)?;
            Ok((200, json!({ "ok": true })))
        }

        ("POST", "/api/game/close") => {
            let res = switcher.close_game()?;
            Ok((200, json!({ "ok": true, "closed": res["closed"], "message": res["message"] })))
        }

        ("GET", "/api/cloud/status") => Ok((200, json!({ "ok": true, "cloud": switcher.cloud_status() }))),

        ("POST", "/api/cloud/upload") => Ok((200, switcher.start_cloud_upload("manual")?)),

        ("POST", "/api/cloud/open-ludusavi") => {
            let path = switcher.cloud_status()["ludusaviPath"].as_str().unwrap_or("").to_string();
            if path.is_empty() {
                return Err(AppError::new("ERR_LUDUSAVI_NOT_FOUND", "Ludusavi não encontrado", "O YAGL não achou o ludusavi.exe."));
            }
            std::process::Command::new(&path)
                .spawn()
                .map_err(|e| AppError::new("ERR_LUDUSAVI_OPEN", "Não deu pra abrir o Ludusavi", e.to_string()))?;
            Ok((200, json!({ "ok": true })))
        }

        ("POST", "/api/backups") => {
            let backup = switcher.create_manual_backup(&body)?;
            Ok((201, json!({ "ok": true, "backup": backup, "state": switcher.get_state()? })))
        }

        ("GET", "/api/logs") => {
            let limit = query
                .split('&')
                .find_map(|kv| kv.strip_prefix("limit="))
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(150);
            Ok((200, json!({ "ok": true, "logs": switcher.logger.read_recent(limit) })))
        }

        ("POST", "/api/logs/clear") => {
            switcher.logger.clear();
            Ok((200, json!({ "ok": true, "logs": switcher.logger.read_recent(150) })))
        }

        _ => {
            let segs: Vec<&str> = path.trim_start_matches('/').split('/').collect();
            if segs.len() == 3 && segs[0] == "api" && segs[1] == "profiles" {
                let id = url_decode(segs[2]);
                if method == "PUT" {
                    let profile = switcher.update_profile(&id, &body)?;
                    return Ok((200, json!({ "ok": true, "profile": profile, "state": switcher.get_state()? })));
                }
                if method == "DELETE" {
                    let mut res = switcher.delete_profile(&id)?;
                    if let Some(obj) = res.as_object_mut() {
                        obj.insert("ok".into(), json!(true));
                        obj.insert("state".into(), switcher.get_state()?);
                    }
                    return Ok((200, res));
                }
            }

            if segs.len() == 4 && segs[0] == "api" && segs[1] == "profiles" && segs[3] == "achievements" && method == "GET" {
                let id = url_decode(segs[2]);
                let mut res = switcher.get_profile_achievements(&id)?;
                if let Some(obj) = res.as_object_mut() {
                    obj.insert("ok".into(), json!(true));
                }
                return Ok((200, res));
            }

            if segs.len() == 5
                && segs[0] == "api"
                && segs[1] == "profiles"
                && segs[3] == "achievements"
                && segs[4] == "pin"
                && method == "POST"
            {
                let id = url_decode(segs[2]);
                let ach_id = body
                    .get("id")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as u32)
                    .unwrap_or(0);
                let mut res = switcher.toggle_profile_achievement_pin(&id, ach_id)?;
                if let Some(obj) = res.as_object_mut() {
                    obj.insert("ok".into(), json!(true));
                }
                return Ok((200, res));
            }

            if segs.len() == 4 && segs[0] == "api" && segs[1] == "profiles" && segs[3] == "mods" && method == "POST" {
                let res = switcher.set_profile_mods(segs[2], &body)?;
                return Ok((200, json!({ "ok": true, "applied": res["applied"], "state": switcher.get_state()? })));
            }
            if segs.len() == 3 && segs[0] == "api" && segs[1] == "mods" {
                if method == "PUT" {
                    let m = switcher.update_mod(segs[2], &body)?;
                    return Ok((200, json!({ "ok": true, "mod": m, "state": switcher.get_state()? })));
                }
                if method == "DELETE" {
                    let res = switcher.delete_mod(segs[2])?;
                    return Ok((200, json!({ "ok": true, "removed": res, "state": switcher.get_state()? })));
                }
            }
            if segs.len() == 4 && segs[0] == "api" && segs[1] == "mods" && segs[3] == "open" && method == "POST" {
                let what = body.get("what").and_then(|v| v.as_str()).unwrap_or("folder");
                let path = switcher.open_mod(segs[2], what)?;
                return Ok((200, json!({ "ok": true, "path": path })));
            }
            if segs.len() == 4 && segs[0] == "api" && segs[1] == "profiles" && segs[3] == "export" && method == "POST" {
                let id = url_decode(segs[2]);
                let profile = switcher.store.require_profile(&id)?;
                let mut dest_path = body
                    .get("destPath")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if dest_path.is_empty() {
                    let default_file = format!("{}-gtavi-profile.zip", fs_utils::slugify(&profile.name));
                    let title = format!("Exportar \"{}\" como .zip", profile.name);
                    match windows_ops::save_zip_file(&title, &default_file, "") {
                        Some(p) => dest_path = p,
                        None => return Ok((200, json!({ "ok": true, "cancelled": true }))),
                    }
                }
                let mut res = switcher.export_profile_zip(&id, &dest_path)?;
                if let Some(obj) = res.as_object_mut() {
                    obj.insert("ok".into(), json!(true));
                    obj.insert("cancelled".into(), json!(false));
                }
                return Ok((200, res));
            }

            if segs.len() == 5
                && segs[0] == "api"
                && segs[1] == "profiles"
                && segs[3] == "rename-folder"
                && segs[4] == "check"
                && method == "POST"
            {
                let id = url_decode(segs[2]);
                let new_name = body.get("folderName").and_then(|v| v.as_str()).unwrap_or("");
                let res = switcher.check_rename_profile_folder(&id, new_name)?;
                return Ok((200, res));
            }

            if segs.len() == 4 && segs[0] == "api" && segs[1] == "profiles" && method == "POST" {
                let id = url_decode(segs[2]);
                let action = segs[3];
                let mut res = match action {
                    "duplicate" => switcher.duplicate_profile(&id, body.get("name").and_then(|v| v.as_str()))?,
                    "switch" => switcher.switch_profile(&id, &body)?,
                    "play" => switcher.play_profile(&id, &body)?,
                    "rename-folder" => {
                        let new_name = body.get("folderName").and_then(|v| v.as_str()).unwrap_or("");
                        switcher.rename_profile_folder(&id, new_name)?
                    }
                    _ => {
                        return Err(AppError::new("ERR_NOT_FOUND", "Rota não encontrada", path).with_status(404));
                    }
                };
                if let Some(obj) = res.as_object_mut() {
                    obj.insert("ok".into(), json!(true));
                    obj.insert("state".into(), switcher.get_state()?);
                }
                return Ok((if action == "duplicate" { 201 } else { 200 }, res));
            }

            if segs.len() == 3 && segs[0] == "api" && segs[1] == "launchers" {
                let id = url_decode(segs[2]);
                if method == "PUT" {
                    let launcher = switcher.update_launcher(&id, &body)?;
                    return Ok((200, json!({ "ok": true, "launcher": launcher, "state": switcher.get_state()? })));
                }
                if method == "DELETE" {
                    let deleted = switcher.delete_launcher(&id)?;
                    return Ok((200, json!({ "ok": true, "deletedLauncher": deleted, "state": switcher.get_state()? })));
                }
            }

            if segs.len() == 5
                && segs[0] == "api"
                && segs[1] == "launchers"
                && segs[4] == "check"
                && method == "POST"
            {
                let id = url_decode(segs[2]);
                return match segs[3] {
                    "duplicate" => {
                        let res = switcher.check_duplicate_launcher(&id, &body)?;
                        Ok((200, res))
                    }
                    "rename-folder" => {
                        let new_name = body.get("folderName").and_then(|v| v.as_str()).unwrap_or("");
                        let res = switcher.check_rename_launcher_folder(&id, new_name)?;
                        Ok((200, res))
                    }
                    "delete" => {
                        let res = switcher.check_delete_launcher(&id, &body)?;
                        Ok((200, res))
                    }
                    _ => Err(AppError::new("ERR_NOT_FOUND", "Rota não encontrada", path).with_status(404)),
                };
            }

            if segs.len() == 4 && segs[0] == "api" && segs[1] == "launchers" && method == "POST" {
                let id = url_decode(segs[2]);
                let action = segs[3];
                return match action {
                    "select" => {
                        let launcher = switcher.select_launcher(&id)?;
                        Ok((200, json!({ "ok": true, "launcher": launcher, "state": switcher.get_state()? })))
                    }
                    "duplicate" => {
                        let mut res = switcher.duplicate_launcher_with_options(&id, &body)?;
                        if let Some(obj) = res.as_object_mut() {
                            obj.insert("ok".into(), json!(true));
                            obj.insert("state".into(), switcher.get_state()?);
                        }
                        Ok((201, res))
                    }
                    "rename-folder" => {
                        let new_name = body.get("folderName").and_then(|v| v.as_str()).unwrap_or("");
                        let mut res = switcher.rename_launcher_folder(&id, new_name)?;
                        if let Some(obj) = res.as_object_mut() {
                            obj.insert("ok".into(), json!(true));
                            obj.insert("state".into(), switcher.get_state()?);
                        }
                        Ok((200, res))
                    }
                    "delete" => {
                        let mut res = switcher.delete_launcher_with_options(&id, &body)?;
                        if let Some(obj) = res.as_object_mut() {
                            obj.insert("ok".into(), json!(true));
                            obj.insert("state".into(), switcher.get_state()?);
                        }
                        Ok((200, res))
                    }
                    _ => Err(AppError::new("ERR_NOT_FOUND", "Rota não encontrada", path).with_status(404)),
                };
            }

            if segs.len() == 4 && segs[0] == "api" && segs[1] == "backups" && segs[3] == "restore" && method == "POST" {
                let id = url_decode(segs[2]);
                let mut res = switcher.restore_backup(&id, &body)?;
                if let Some(obj) = res.as_object_mut() {
                    obj.insert("ok".into(), json!(true));
                    obj.insert("state".into(), switcher.get_state()?);
                }
                return Ok((200, res));
            }

            if segs.len() == 3 && segs[0] == "api" && segs[1] == "backups" && method == "DELETE" {
                let id = url_decode(segs[2]);
                let deleted = switcher.delete_backup(&id)?;
                return Ok((200, json!({ "ok": true, "deleted": deleted, "state": switcher.get_state()? })));
            }

            Err(AppError::new("ERR_NOT_FOUND", "Rota não encontrada", format!("{} {}", method, path)).with_status(404))
        }
    })();

    match result {
        Ok((status, val)) => json_response(status, val),
        Err(err) => {
            switcher
                .logger
                .error(&err.payload.code, &err.payload.message, Some(err.to_response_json()));
            json_response(err.status_code, err.to_response_json())
        }
    }
}

/// Só na versão de teste: SAVESWITCHER_PREVIEW=porta serve a tela de public/ num navegador, com os dados de SAVESWITCHER_DATA (uma cópia).
#[cfg(debug_assertions)]
fn preview(port: &str) {
    use std::io::{Read, Write};
    use std::path::PathBuf;
    let data = std::env::var_os("SAVESWITCHER_DATA").map(PathBuf::from).expect("SAVESWITCHER_DATA");
    let sw = Arc::new(SaveSwitcher::new(Some(data)).expect("dados"));
    let public = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("public");
    let listener = std::net::TcpListener::bind(format!("127.0.0.1:{port}")).expect("porta");
    for stream in listener.incoming().flatten() {
        let sw = Arc::clone(&sw);
        let public = public.clone();
        std::thread::spawn(move || {
            let mut stream = stream;
            let mut buf = Vec::new();
            let mut chunk = [0u8; 8192];
            let (head_end, len) = loop {
                let n = match stream.read(&mut chunk) { Ok(0) | Err(_) => return, Ok(n) => n };
                buf.extend_from_slice(&chunk[..n]);
                if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let head = String::from_utf8_lossy(&buf[..i]).to_lowercase();
                    let len = head.lines().find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                    break (i + 4, len);
                }
            };
            while buf.len() < head_end + len {
                let n = match stream.read(&mut chunk) { Ok(0) | Err(_) => break, Ok(n) => n };
                buf.extend_from_slice(&chunk[..n]);
            }
            let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
            let mut first = head.lines().next().unwrap_or("").split(' ');
            let method = first.next().unwrap_or("GET").to_string();
            let target = first.next().unwrap_or("/").to_string();
            let (path, query) = target.split_once('?').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((target.clone(), String::new()));
            let body = buf[head_end..].to_vec();
            let (status, ctype, bytes) = if path.starts_with("/api/") {
                let r = handle_api(&sw, &method, &path, &query, &body);
                (r.status().as_u16(), "application/json; charset=utf-8".to_string(), r.body().clone())
            } else if let Some(photo) = path.strip_prefix("/img/").and_then(|n| sw.photo(&percent_decode(n))) {
                (200, photo.0.to_string(), photo.1)
            } else {
                let name = if path == "/" { "index.html".to_string() } else { path.trim_start_matches('/').to_string() };
                let ctype = if name.ends_with(".css") { "text/css" } else if name.ends_with(".js") { "application/javascript" } else if name.ends_with(".png") { "image/png" } else { "text/html" };
                match std::fs::read(public.join(&name)) { Ok(b) => (200, format!("{ctype}; charset=utf-8"), b), Err(_) => (404, "text/plain".into(), b"Not Found".to_vec()) }
            };
            let _ = stream.write_all(format!("HTTP/1.1 {status} X\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", bytes.len()).as_bytes());
            let _ = stream.write_all(&bytes);
        });
    }
}

/// O YAGL abre em tela cheia com `--fullscreen` (ou -fullscreen, /fullscreen, --fs):
/// pra abrir pelo Apollo / Moonlight já ocupando a tela. F11 alterna enquanto roda.
fn wants_fullscreen() -> bool {
    std::env::args().skip(1).any(|a| {
        let a = a.trim().trim_start_matches(['-', '/']).to_ascii_lowercase();
        a == "fullscreen" || a == "fs"
    })
}

/// Pedidos da página que só a thread da janela pode atender.
enum UiEvent {
    ToggleFullscreen,
    /// Fechar e abrir de novo, pelo exe que está agora no lugar deste.
    Restart,
}

fn main() {
    #[cfg(debug_assertions)]
    if let Ok(port) = std::env::var("SAVESWITCHER_PREVIEW") {
        return preview(&port);
    }
    let switcher = Arc::new(
        SaveSwitcher::new(None).expect("Falha ao inicializar pasta de dados no AppData"),
    );
    switcher.logger.info(
        "APP_STARTED",
        "GTA VI SaveSwitcher nativo iniciado.",
        Some(json!({ "dataDir": switcher.store.data_dir.to_string_lossy() })),
    );

    // Monitor leve de playtime em background (verifica a cada 10s se o jogo está aberto)
    let switcher_playtime = Arc::clone(&switcher);
    std::thread::spawn(move || loop {
        switcher_playtime.tick_playtime_tracker();
        switcher_playtime.cloud_poll();
        std::thread::sleep(std::time::Duration::from_secs(10));
    });

    let event_loop = EventLoopBuilder::<UiEvent>::with_user_event().build();
    let ui_proxy = event_loop.create_proxy();
    let start_fullscreen = wants_fullscreen();
    let mut wb = WindowBuilder::new()
        .with_title(format!("YAGL v{}", env!("CARGO_PKG_VERSION")))
        .with_inner_size(LogicalSize::new(1220.0, 810.0))
        .with_min_inner_size(LogicalSize::new(900.0, 620.0))
        .with_theme(Some(Theme::Dark));

    if let Some(icon) = build_window_icon() {
        wb = wb.with_window_icon(Some(icon));
    }
    if start_fullscreen {
        wb = wb.with_fullscreen(Some(Fullscreen::Borderless(None)));
    }

    let window = wb.build(&event_loop).expect("Falha ao criar janela nativa");

    let switcher_proto = Arc::clone(&switcher);
    let webview = WebViewBuilder::new()
        .with_asynchronous_custom_protocol("gtavi".into(), move |_webview_id, request, responder| {
            let method = request.method().as_str().to_uppercase();
            let path = request.uri().path().to_string();
            let query = request.uri().query().unwrap_or("").to_string();
            let body = request.body().clone();

            // Arquivos estáticos embutidos no .exe (resposta instantânea)
            if !path.starts_with("/api/") {
                let (content_type, bytes): (&str, Vec<u8>) = match path.as_str() {
                    "/" | "/index.html" => ("text/html; charset=utf-8", INDEX_HTML.as_bytes().to_vec()),
                    "/styles.css" => ("text/css; charset=utf-8", STYLES_CSS.as_bytes().to_vec()),
                    "/app.js" => ("application/javascript; charset=utf-8", APP_JS.as_bytes().to_vec()),
                    p if p.starts_with("/img/") && switcher_proto.photo(&percent_decode(&p[5..])).is_some() => {
                        let (t, b) = switcher_proto.photo(&percent_decode(&p[5..])).unwrap();
                        (t, b)
                    }
                    _ => {
                        let resp = Response::builder()
                            .status(StatusCode::NOT_FOUND)
                            .header("Content-Type", "text/plain; charset=utf-8")
                            .body(b"Not Found".to_vec())
                            .unwrap();
                        responder.respond(resp);
                        return;
                    }
                };
                let resp = Response::builder()
                    .status(StatusCode::OK)
                    .header("Content-Type", content_type)
                    .header("Cache-Control", "no-store")
                    .body(bytes)
                    .unwrap();
                responder.respond(resp);
                return;
            }

            if path == "/api/window/fullscreen" || path == "/api/window/restart" {
                let restart = path.ends_with("restart");
                let _ = ui_proxy.send_event(if restart { UiEvent::Restart } else { UiEvent::ToggleFullscreen });
                let resp = Response::builder()
                    .status(StatusCode::OK)
                    .header("Content-Type", "application/json")
                    .body(br#"{"ok":true}"#.to_vec())
                    .unwrap();
                responder.respond(resp);
                return;
            }

            // API roda em thread separada para nunca travar a UI (diálogos de pasta, cópias grandes, backups)
            let sw = Arc::clone(&switcher_proto);
            std::thread::spawn(move || {
                let resp = handle_api(&sw, &method, &path, &query, &body);
                responder.respond(resp);
            });
        })
        .with_url("http://gtavi.localhost/")
        .with_background_color((11, 10, 20, 255))
        .with_devtools(cfg!(debug_assertions))
        .build(&window)
        .expect("Falha ao inicializar WebView2 nativo");

    // Guardado agora: depois da troca, este processo aparece com o nome do exe antigo.
    let own_exe = std::env::current_exe();
    let switcher_exit = Arc::clone(&switcher);
    if start_fullscreen {
        switcher.logger.info("APP_FULLSCREEN", "Aberto em tela cheia (--fullscreen).", None);
    }
    let mut webview_shown = true;
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        // Ninguém avisa o WebView2 que a janela foi minimizada: sem isto ele segue desenhando no mesmo ritmo.
        if let Event::WindowEvent { event: WindowEvent::Resized(_), .. } = event {
            let shown = !window.is_minimized();
            if shown != webview_shown {
                webview_shown = shown;
                let _ = webview.set_visible(shown);
                if shown && windows_ops::window_in_use() {
                    let _ = webview.focus();
                }
            }
            return;
        }
        if let Event::UserEvent(UiEvent::ToggleFullscreen) = event {
            let next = if window.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) };
            window.set_fullscreen(next);
            return;
        }
        if let Event::UserEvent(UiEvent::Restart) = event {
            if let Ok(exe) = &own_exe {
                switcher_exit.flush_playtime_on_exit();
                if std::process::Command::new(exe).args(std::env::args_os().skip(1)).spawn().is_ok() {
                    *control_flow = ControlFlow::Exit;
                }
            }
            return;
        }
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            switcher_exit.flush_playtime_on_exit();
            *control_flow = ControlFlow::Exit;
        }
    });
}

/// "%20" e companhia de volta para o nome do arquivo.
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && s.is_char_boundary(i + 1) && s.is_char_boundary(i + 3) {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

#[cfg(test)]
mod tests {
    use super::STYLES_CSS;

    /// Uma animação sem fim faz o WebView2 redesenhar a janela na taxa do monitor (a 165 Hz, um núcleo inteiro),
    /// mesmo atrás do jogo. Toda animação dessas precisa de uma regra `.calm` que a pare.
    #[test]
    fn endless_animations_stop_when_the_window_is_calm() {
        // Só aparecem enquanto a pessoa espera uma ação terminar.
        const WAITING: &[&str] = &[".launching-orb i", ".launching-orb i:nth-child(3)", ".spinner"];
        let mut css = STYLES_CSS.to_string();
        while let Some(a) = css.find("/*") {
            let b = css[a..].find("*/").map(|i| a + i + 2).unwrap_or(css.len());
            css.replace_range(a..b, "");
        }
        let rules: Vec<(&str, &str)> = css
            .split('}')
            .filter_map(|r| r.rsplit_once('{'))
            .map(|(sel, body)| (sel.trim(), body))
            .collect();
        let calm: Vec<&str> = rules
            .iter()
            .filter(|(_, body)| body.contains("animation: none") || body.contains("animation-play-state: paused"))
            .flat_map(|(sel, _)| sel.split(',').map(str::trim))
            .filter_map(|s| s.strip_prefix(".calm "))
            .collect();
        let endless: Vec<&str> = rules
            .iter()
            .filter(|(_, body)| body.contains("infinite"))
            .map(|(sel, _)| *sel)
            .filter(|sel| !WAITING.contains(sel))
            .collect();
        assert!(!endless.is_empty(), "nenhuma animação encontrada: o teste não está lendo o CSS");
        for sel in endless {
            assert!(calm.contains(&sel), "\"{sel}\" anima sem parar e não tem regra .calm em styles.css");
        }
    }
}
