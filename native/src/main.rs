#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod errors;
mod fs_utils;
mod logger;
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
    event_loop::{ControlFlow, EventLoop},
    platform::windows::WindowBuilderExtWindows,
    window::{Icon, Theme, WindowBuilder},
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
    switcher: &SaveSwitcher,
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
        ("POST", "/api/heartbeat") | ("POST", "/api/window-closed") => Ok((200, json!({ "ok": true }))),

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

        ("POST", "/api/sync-session") => {
            let mut res = switcher.sync_current_session(&body)?;
            if let Some(obj) = res.as_object_mut() {
                obj.insert("ok".into(), json!(true));
                obj.insert("state".into(), switcher.get_state()?);
            }
            Ok((200, res))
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

            if segs.len() == 4 && segs[0] == "api" && segs[1] == "profiles" && method == "POST" {
                let id = url_decode(segs[2]);
                let action = segs[3];
                let mut res = match action {
                    "duplicate" => switcher.duplicate_profile(&id, body.get("name").and_then(|v| v.as_str()))?,
                    "switch" => switcher.switch_profile(&id, &body)?,
                    "play" => switcher.play_profile(&id, &body)?,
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

            if segs.len() == 4 && segs[0] == "api" && segs[1] == "launchers" && method == "POST" {
                let id = url_decode(segs[2]);
                let action = segs[3];
                return match action {
                    "select" => {
                        let launcher = switcher.select_launcher(&id)?;
                        Ok((200, json!({ "ok": true, "launcher": launcher, "state": switcher.get_state()? })))
                    }
                    "duplicate" => {
                        let launcher = switcher.duplicate_launcher(&id, body.get("name").and_then(|v| v.as_str()))?;
                        Ok((201, json!({ "ok": true, "launcher": launcher, "state": switcher.get_state()? })))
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

fn main() {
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
        std::thread::sleep(std::time::Duration::from_secs(10));
    });

    let event_loop = EventLoop::new();
    let mut wb = WindowBuilder::new()
        .with_title(format!("GTA VI SaveSwitcher v{}", env!("CARGO_PKG_VERSION")))
        .with_inner_size(LogicalSize::new(1220.0, 810.0))
        .with_min_inner_size(LogicalSize::new(900.0, 620.0))
        .with_theme(Some(Theme::Dark));

    if let Some(icon) = build_window_icon() {
        wb = wb.with_window_icon(Some(icon));
    }

    let window = wb.build(&event_loop).expect("Falha ao criar janela nativa");

    let switcher_proto = Arc::clone(&switcher);
    let _webview = WebViewBuilder::new()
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

    let switcher_exit = Arc::clone(&switcher);
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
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
