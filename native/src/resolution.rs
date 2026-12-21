//! Steam Deck: before Play, the launcher gets the preset's resolution (and DLSS mode); with it off again, what was there before comes back.
//! VODKA keeps the resolution in launcher-config.json (launch.resolution), LARP more better in settings.ini.
//! The upscaler mode lives in settings.ini (`upscaler_mode`), beside the saves folder.
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_RESOLUTION: &str = "1280x800";
pub const DEFAULT_UPSCALER_MODE: &str = "balanced";
/// `upscaler_mode` values in settings.ini.
pub const UPSCALER_MODES: [&str; 6] = ["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"];

const SIDECAR: &str = ".saveswitcher-steamdeck.json";
const LAUNCHER_JSON: &str = "launcher-config.json";
const SETTINGS_INI: &str = "data\\7952987A\\settings.ini";

/// What Steam Deck mode puts in. An empty `upscaler_mode` leaves the DLSS mode alone.
#[derive(Debug, Clone, PartialEq)]
pub struct Deck {
    pub resolution: String,
    pub upscaler_mode: String,
}

impl Default for Deck {
    fn default() -> Self {
        Self { resolution: DEFAULT_RESOLUTION.into(), upscaler_mode: DEFAULT_UPSCALER_MODE.into() }
    }
}

/// `1280x800`, `1280 X 800`, ... as `1280x800`; anything else is `None`.
pub fn normalize_resolution(s: &str) -> Option<String> {
    let t: String = s.to_ascii_lowercase().replace('×', "x").chars().filter(|c| !c.is_whitespace()).collect();
    let (w, h) = t.split_once('x')?;
    let (w, h): (u32, u32) = (w.parse().ok()?, h.parse().ok()?);
    ((640..=7680).contains(&w) && (360..=4320).contains(&h)).then(|| format!("{w}x{h}"))
}

/// A known upscaler mode, `""` for "don't touch", or `None` if it is not one.
pub fn normalize_upscaler_mode(s: &str) -> Option<String> {
    let t = s.trim().to_ascii_lowercase().replace(['_', '-'], " ");
    (t.is_empty() || UPSCALER_MODES.contains(&t.as_str())).then_some(t)
}

/// The value after `"resolution"` in a JSON text, and where its quotes start and end.
fn json_value(text: &str) -> Option<(usize, usize, String)> {
    let key = text.find("\"resolution\"")?;
    let rest = &text[key + 12..];
    let colon = rest.find(':')?;
    if !rest[..colon].trim().is_empty() { return None; }
    let after = &rest[colon + 1..];
    let open = after.find('"')?;
    if !after[..open].trim().is_empty() { return None; }
    let start = key + 12 + colon + 1 + open;
    let close = text[start + 1..].find('"')? + start + 1;
    Some((start, close, text[start + 1..close].to_string()))
}

/// The first `key = ...` line of an INI text: where its value is, and the value.
fn ini_value(text: &str, key: &str) -> Option<(usize, usize, String)> {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        let trimmed = body.trim_start();
        if let Some(after) = trimmed.strip_prefix(key) {
            if let Some(eq) = after.find('=') {
                if after[..eq].trim().is_empty() {
                    let lead = body.len() - trimmed.len();
                    let value_from = at + lead + key.len() + eq + 1;
                    let raw = &text[value_from..at + body.len()];
                    let start = value_from + (raw.len() - raw.trim_start().len());
                    let end = at + body.len() - (raw.len() - raw.trim_end().len());
                    return Some((start, end, text[start..end].to_string()));
                }
            }
        }
        at += line.len();
    }
    None
}

/// The values the comment above `key = ...` lists (`; Values: a, b, c. ...`), if it lists any.
fn ini_allowed(text: &str, key: &str) -> Option<Vec<String>> {
    let (start, _, _) = ini_value(text, key)?;
    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    for line in text[..line_start].lines().rev() {
        let t = line.trim();
        let Some(c) = t.strip_prefix(';') else { break };
        if let Some(list) = c.trim().strip_prefix("Values:") {
            let list = list.split(". ").next().unwrap_or("").trim().trim_end_matches('.');
            return Some(list.split(',').map(|v| v.trim().to_ascii_lowercase()).filter(|v| !v.is_empty()).collect());
        }
    }
    None
}

fn dims(s: &str) -> Option<(u32, u32)> {
    let (w, h) = s.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

/// `want` if `allowed` has it; otherwise, for a resolution, the largest one listed that fits inside it
/// (1280x800 → 1280x720), or the smallest if none fits; for anything else, `None` (leave it alone).
fn fit(want: &str, allowed: &[String], is_resolution: bool) -> Option<String> {
    if allowed.iter().any(|a| a == want) { return Some(want.to_string()); }
    if !is_resolution { return None; }
    let (tw, th) = dims(want)?;
    let all: Vec<(u32, u32)> = allowed.iter().filter_map(|a| dims(a)).collect();
    let inside = all.iter().filter(|(w, h)| *w <= tw && *h <= th).max_by_key(|(w, h)| w * h);
    let (w, h) = inside.or_else(|| all.iter().min_by_key(|(w, h)| w * h))?;
    Some(format!("{w}x{h}"))
}

/// The text with `key = value` added right under `[picture]` (or at the end, if there is no such section).
fn ini_insert(text: &str, key: &str, value: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let line = format!("{key} = {value}{nl}");
    let mut at = 0;
    for l in text.split_inclusive('\n') {
        at += l.len();
        if l.trim().eq_ignore_ascii_case("[picture]") {
            let head = if l.ends_with('\n') { String::new() } else { nl.to_string() };
            return format!("{}{head}{line}{}", &text[..at], &text[at..]);
        }
    }
    let head = if text.is_empty() || text.ends_with('\n') { "" } else { nl };
    format!("{text}{head}[picture]{nl}{line}")
}

/// The text without its first `key = ...` line.
fn ini_remove(text: &str, key: &str) -> Option<String> {
    let (start, _, _) = ini_value(text, key)?;
    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[start..].find('\n').map(|i| start + i + 1).unwrap_or(text.len());
    Some(format!("{}{}", &text[..line_start], &text[line_end..]))
}

/// The text with its resolution set to `value`, and the one it had.
pub fn set(text: &str, is_json: bool, value: &str) -> Option<(String, String)> {
    if is_json {
        let (start, close, old) = json_value(text)?;
        Some((format!("{}\"{}\"{}", &text[..start], value, &text[close + 1..]), old))
    } else {
        set_ini(text, "resolution", value)
    }
}

fn set_ini(text: &str, key: &str, value: &str) -> Option<(String, String)> {
    let (start, end, old) = ini_value(text, key)?;
    Some((format!("{}{}{}", &text[..start], value, &text[end..]), old))
}

/// One value the preset changes. `label` is its name in the sidecar: the first two keep the
/// names older versions used, so a sidecar from before still gives the right values back.
struct Item {
    label: &'static str,
    path: PathBuf,
    is_json: bool,
    key: &'static str,
    /// Add the line if the file lacks it.
    insert: bool,
    target: Option<String>,
}

impl Item {
    fn put(&self, text: &str, value: &str) -> Option<(String, String)> {
        if self.is_json { set(text, true, value) } else { set_ini(text, self.key, value) }
    }
}

/// Where settings.ini is: beside the saves folder of the build, or under the launcher's data.
pub fn settings_ini(launcher_dir: &Path, game_save_dir: &str) -> PathBuf {
    let save = game_save_dir.trim();
    if !save.is_empty() {
        if let Some(parent) = Path::new(save).parent() {
            let p = parent.join("settings.ini");
            if p.exists() { return p; }
        }
    }
    launcher_dir.join(SETTINGS_INI)
}

/// Puts the launcher in `dir` on the `deck` preset, or back where it was (`None`). Returns a line for the steps, if anything changed.
pub fn apply(dir: &Path, settings: &Path, deck: Option<&Deck>) -> Result<Option<String>, String> {
    let sidecar = dir.join(SIDECAR);
    let mut kept: Map<String, Value> = fs::read_to_string(&sidecar)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    if deck.is_none() && kept.is_empty() { return Ok(None); }
    let res = deck.map(|d| d.resolution.clone()).filter(|r| !r.is_empty());
    let mode = deck.map(|d| d.upscaler_mode.clone()).filter(|m| !m.is_empty());
    let items = [
        Item { label: LAUNCHER_JSON, path: dir.join(LAUNCHER_JSON), is_json: true, key: "resolution", insert: false, target: res.clone() },
        Item { label: SETTINGS_INI, path: settings.to_path_buf(), is_json: false, key: "resolution", insert: false, target: res },
        Item { label: "settings.ini#upscaler_mode", path: settings.to_path_buf(), is_json: false, key: "upscaler_mode", insert: true, target: mode.clone() },
        // LARP more better: with Ray Reconstruction on, rr_mode sets the render size (only touched if the line is there).
        Item { label: "settings.ini#rr_mode", path: settings.to_path_buf(), is_json: false, key: "rr_mode", insert: false, target: mode },
    ];
    let mut changed = Vec::new();
    for it in &items {
        let Ok(text) = fs::read_to_string(&it.path) else { continue };
        let current = if it.is_json { json_value(&text).map(|v| v.2) } else { ini_value(&text, it.key).map(|v| v.2) };
        // A launcher that lists its values gets one of them: never a resolution or mode it would refuse.
        let target = match (&it.target, if it.is_json { None } else { ini_allowed(&text, it.key) }) {
            (Some(t), Some(allowed)) => fit(t, &allowed, it.key == "resolution"),
            (t, _) => t.clone(),
        };
        let next = match &target {
            Some(target) => {
                // Deck on: keep what was there the first time, then put the preset in.
                if !kept.contains_key(it.label) {
                    match &current {
                        Some(old) if old != target => { kept.insert(it.label.into(), json!(old)); }
                        None if it.insert => { kept.insert(it.label.into(), Value::Null); }
                        _ => {}
                    }
                }
                match &current {
                    Some(old) if old == target => None,
                    Some(_) => it.put(&text, target).map(|(t, old)| (t, format!("{}: {old} -> {target}", it.key))),
                    None if it.insert => Some((ini_insert(&text, it.key, target), format!("{}: -> {target}", it.key))),
                    None => None,
                }
            }
            None => {
                // Deck off (or this part of the preset off): give back what was kept.
                let Some(old) = kept.remove(it.label) else { continue };
                match (old.as_str(), &current) {
                    (Some(old), Some(cur)) if old != cur => it.put(&text, old).map(|(t, cur)| (t, format!("{}: {cur} -> {old}", it.key))),
                    (None, Some(cur)) if it.insert => ini_remove(&text, it.key).map(|t| (t, format!("{}: {cur} -> (sem)", it.key))),
                    _ => None,
                }
            }
        };
        if let Some((t, line)) = next {
            fs::write(&it.path, t).map_err(|e| format!("{}: {e}", it.path.display()))?;
            changed.push(line);
        }
    }
    if kept.is_empty() {
        let _ = fs::remove_file(&sidecar);
    } else {
        fs::write(&sidecar, serde_json::to_string_pretty(&Value::Object(kept)).unwrap_or_default())
            .map_err(|e| format!("{}: {e}", sidecar.display()))?;
    }
    if changed.is_empty() { return Ok(None); }
    changed.dedup();
    Ok(Some(format!(
        "{} ({})",
        match deck {
            Some(d) if !d.upscaler_mode.is_empty() => format!("Steam Deck: {} com DLSS {}", d.resolution, d.upscaler_mode),
            Some(d) => format!("Steam Deck: {}", d.resolution),
            None => "Steam Deck desligado: o que tinha antes voltou".into(),
        },
        changed.join(", ")
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VODKA: &str = "{\n    \"launch\":  {\n                   \"console\":  \"series-s\",\n                   \"resolution\":  \"2560x1440\",\n                   \"skipIntro\":  true\n    }\n}";
    const LMB: &str = "[picture]\r\nframe_rate = 60\r\nresolution = 2560x1440\r\nupscaler = dlss\r\nupscaler_mode = performance\r\n; Lens flare resolution shift\r\ndecoration_resolution_shift = default\r\n";
    const NO_MODE: &str = "[picture]\nframe_rate = 60\nupscaler = dlss\n";

    fn deck() -> Deck { Deck::default() }

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ss-deck-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("data\\7952987A")).unwrap();
        dir
    }

    #[test]
    fn json_keeps_everything_else() {
        let (next, old) = set(VODKA, true, "1280x800").unwrap();
        assert_eq!(old, "2560x1440");
        assert_eq!(next, VODKA.replace("2560x1440", "1280x800"));
    }

    #[test]
    fn ini_only_the_asked_line() {
        let (next, old) = set(LMB, false, "1280x800").unwrap();
        assert_eq!(old, "2560x1440");
        assert_eq!(next, LMB.replace("resolution = 2560x1440", "resolution = 1280x800"));
        assert!(next.contains("decoration_resolution_shift = default"));
        let (next, old) = set_ini(LMB, "upscaler_mode", "balanced").unwrap();
        assert_eq!(old, "performance");
        assert!(next.contains("upscaler = dlss\r\nupscaler_mode = balanced\r\n"));
    }

    #[test]
    fn insert_then_remove_gives_the_text_back() {
        let with = ini_insert(NO_MODE, "upscaler_mode", "balanced");
        assert_eq!(with, "[picture]\nupscaler_mode = balanced\nframe_rate = 60\nupscaler = dlss\n");
        assert_eq!(ini_remove(&with, "upscaler_mode").unwrap(), NO_MODE);
    }

    #[test]
    fn normalizes() {
        assert_eq!(normalize_resolution(" 1280 X 800 ").as_deref(), Some("1280x800"));
        assert_eq!(normalize_resolution("1920×1200").as_deref(), Some("1920x1200"));
        assert_eq!(normalize_resolution("abc"), None);
        assert_eq!(normalize_upscaler_mode("Ultra_Performance").as_deref(), Some("ultra performance"));
        assert_eq!(normalize_upscaler_mode("").as_deref(), Some(""));
        assert_eq!(normalize_upscaler_mode("turbo"), None);
    }

    #[test]
    fn on_then_off_gives_the_files_back() {
        let dir = tmp("onoff");
        let ini = dir.join(SETTINGS_INI);
        fs::write(dir.join(LAUNCHER_JSON), VODKA).unwrap();
        fs::write(&ini, LMB).unwrap();
        assert!(apply(&dir, &ini, Some(&deck())).unwrap().is_some());
        assert!(fs::read_to_string(dir.join(LAUNCHER_JSON)).unwrap().contains("\"1280x800\""));
        let t = fs::read_to_string(&ini).unwrap();
        assert!(t.contains("resolution = 1280x800") && t.contains("upscaler_mode = balanced"));
        assert!(apply(&dir, &ini, Some(&deck())).unwrap().is_none(), "a second play changes nothing and keeps the old value");
        // Another preset while on: the first values stay kept.
        let big = Deck { resolution: "1920x1200".into(), upscaler_mode: "quality".into() };
        assert!(apply(&dir, &ini, Some(&big)).unwrap().is_some());
        assert!(apply(&dir, &ini, None).unwrap().is_some());
        assert_eq!(fs::read_to_string(dir.join(LAUNCHER_JSON)).unwrap(), VODKA);
        assert_eq!(fs::read_to_string(&ini).unwrap(), LMB);
        assert!(!dir.join(SIDECAR).exists());
        assert!(apply(&dir, &ini, None).unwrap().is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mode_left_alone_and_given_back_when_dropped() {
        let dir = tmp("mode");
        let ini = dir.join(SETTINGS_INI);
        fs::write(&ini, LMB).unwrap();
        apply(&dir, &ini, Some(&deck())).unwrap();
        // Same deck, but now "don't touch DLSS": the mode goes back, the resolution stays.
        let keep = Deck { resolution: "1280x800".into(), upscaler_mode: String::new() };
        apply(&dir, &ini, Some(&keep)).unwrap();
        let t = fs::read_to_string(&ini).unwrap();
        assert!(t.contains("upscaler_mode = performance") && t.contains("resolution = 1280x800"));
        apply(&dir, &ini, None).unwrap();
        assert_eq!(fs::read_to_string(&ini).unwrap(), LMB);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_mode_line_is_added_then_taken_out() {
        let dir = tmp("add");
        let ini = dir.join(SETTINGS_INI);
        fs::write(&ini, NO_MODE).unwrap();
        apply(&dir, &ini, Some(&deck())).unwrap();
        assert!(fs::read_to_string(&ini).unwrap().contains("upscaler_mode = balanced"));
        apply(&dir, &ini, None).unwrap();
        assert_eq!(fs::read_to_string(&ini).unwrap(), NO_MODE);
        let _ = fs::remove_dir_all(&dir);
    }

    const LMB_LISTED: &str = "[picture]\n; Resolution.\n; Values: default, 2560x1440, 1920x1080, 1664x936, 1280x720. Takes effect at once. LARP_RESOLUTION wins over it.\nresolution = 2560x1440\n; Values: default, native, ultra quality, quality, balanced, performance. Takes effect at once.\nupscaler_mode = performance\n; Values: default, native, quality, balanced, performance, ultra performance. Takes effect.\nrr_mode = performance\n";

    #[test]
    fn listed_values_are_kept_to() {
        let all = ini_allowed(LMB_LISTED, "resolution").unwrap();
        assert_eq!(all, ["default", "2560x1440", "1920x1080", "1664x936", "1280x720"]);
        assert_eq!(fit("1280x800", &all, true).as_deref(), Some("1280x720"));
        assert_eq!(fit("1920x1200", &all, true).as_deref(), Some("1920x1080"));
        assert_eq!(fit("1920x1080", &all, true).as_deref(), Some("1920x1080"));
        assert_eq!(fit("800x500", &all, true).as_deref(), Some("1280x720"));
        let rr = ini_allowed(LMB_LISTED, "rr_mode").unwrap();
        assert_eq!(fit("ultra quality", &rr, false), None);
        assert!(ini_allowed(LMB, "resolution").is_none());
    }

    #[test]
    fn lmb_gets_720p_and_rr_mode_then_back() {
        let dir = tmp("lmb");
        let ini = dir.join(SETTINGS_INI);
        fs::write(&ini, LMB_LISTED).unwrap();
        apply(&dir, &ini, Some(&deck())).unwrap();
        let t = fs::read_to_string(&ini).unwrap();
        assert!(t.contains("resolution = 1280x720") && t.contains("upscaler_mode = balanced") && t.contains("rr_mode = balanced"), "{t}");
        apply(&dir, &ini, None).unwrap();
        assert_eq!(fs::read_to_string(&ini).unwrap(), LMB_LISTED);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_sidecar_still_restores() {
        let dir = tmp("old");
        let ini = dir.join(SETTINGS_INI);
        fs::write(dir.join(LAUNCHER_JSON), VODKA.replace("2560x1440", "1920x1080")).unwrap();
        fs::write(&ini, NO_MODE).unwrap();
        fs::write(dir.join(SIDECAR), r#"{ "launcher-config.json": "2560x1440" }"#).unwrap();
        apply(&dir, &ini, Some(&deck())).unwrap();
        apply(&dir, &ini, None).unwrap();
        assert_eq!(fs::read_to_string(dir.join(LAUNCHER_JSON)).unwrap(), VODKA);
        assert_eq!(fs::read_to_string(&ini).unwrap(), NO_MODE);
        let _ = fs::remove_dir_all(&dir);
    }
}
