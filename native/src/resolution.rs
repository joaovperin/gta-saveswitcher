//! Steam Deck: before Play, the launcher gets the preset's resolution (and DLSS mode); with it off again, what was there before comes back.
//! VODKA keeps the resolution in launcher-config.json (launch.resolution), LARP more better in lmb.toml (settings.ini before 0.8).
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
const LMB_TOML: &str = "lmb.toml";
/// Whole copy of lmb.toml from before Steam Deck mode went on, in case someone wants it by hand.
const LMB_TOML_BACKUP: &str = "lmb.toml.antes-steamdeck";
/// The resolutions LARP more better 0.8 takes; lmb.toml does not list them.
const LMB_RESOLUTIONS: [&str; 12] = [
    "5120x2160", "3840x2160", "5120x1440", "3840x1600", "3440x1440", "2560x1600",
    "2560x1440", "2560x1080", "1920x1200", "1920x1080", "1664x936", "1280x720",
];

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

/// The resolution lmb.toml gets for `want`: the same one, or the nearest with the same shape
/// (1280x800 → 1920x1200, which fills the Deck's screen), or else the largest that fits inside.
fn fit_lmb(want: &str) -> Option<String> {
    let allowed: Vec<String> = LMB_RESOLUTIONS.iter().map(|r| r.to_string()).collect();
    if allowed.iter().any(|a| a == want) { return Some(want.to_string()); }
    let (tw, th) = dims(want)?;
    let same_shape = allowed
        .iter()
        .filter_map(|a| dims(a))
        .filter(|(w, h)| w * th == h * tw)
        .min_by_key(|(w, _)| w.abs_diff(tw));
    match same_shape {
        Some((w, h)) => Some(format!("{w}x{h}")),
        None => fit(want, &allowed, true),
    }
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

#[derive(Clone, Copy, PartialEq)]
enum Format { Json, Ini, Toml }

/// One value the preset changes. `label` is its name in the sidecar: the first two keep the
/// names older versions used, so a sidecar from before still gives the right values back.
struct Item {
    label: &'static str,
    path: PathBuf,
    format: Format,
    key: &'static str,
    /// Add the line if the file lacks it.
    insert: bool,
    target: Option<String>,
}

impl Item {
    fn put(&self, text: &str, value: &str) -> Option<(String, String)> {
        match self.format {
            Format::Json => set(text, true, value),
            Format::Ini => set_ini(text, self.key, value),
            Format::Toml => {
                let old = self.current(text)?;
                set_ini(text, self.key, &format!("\"{value}\"")).map(|(t, _)| (t, old))
            }
        }
    }

    fn current(&self, text: &str) -> Option<String> {
        match self.format {
            Format::Json => json_value(text).map(|v| v.2),
            Format::Ini => ini_value(text, self.key).map(|v| v.2),
            // Only a plain "quoted" value: anything else is not ours to rewrite.
            Format::Toml => {
                let raw = ini_value(text, self.key)?.2;
                let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
                (!inner.contains('"')).then(|| inner.to_string())
            }
        }
    }

    /// What this file really gets: a launcher that lists its values gets one of them,
    /// never a resolution or mode it would refuse.
    fn fitted(&self, text: &str) -> Option<String> {
        let want = self.target.as_ref()?;
        let is_resolution = self.key == "resolution";
        match self.format {
            Format::Toml if is_resolution => fit_lmb(want),
            Format::Ini => match ini_allowed(text, self.key) {
                Some(allowed) => fit(want, &allowed, is_resolution),
                None => Some(want.clone()),
            },
            _ => Some(want.clone()),
        }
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

fn items(dir: &Path, settings: &Path, deck: Option<&Deck>) -> Vec<Item> {
    let res = deck.map(|d| d.resolution.clone()).filter(|r| !r.is_empty());
    let mode = deck.map(|d| d.upscaler_mode.clone()).filter(|m| !m.is_empty());
    let toml = |label, key, target| Item { label, path: dir.join(LMB_TOML), format: Format::Toml, key, insert: false, target };
    vec![
        Item { label: LAUNCHER_JSON, path: dir.join(LAUNCHER_JSON), format: Format::Json, key: "resolution", insert: false, target: res.clone() },
        Item { label: SETTINGS_INI, path: settings.to_path_buf(), format: Format::Ini, key: "resolution", insert: false, target: res.clone() },
        Item { label: "settings.ini#upscaler_mode", path: settings.to_path_buf(), format: Format::Ini, key: "upscaler_mode", insert: true, target: mode.clone() },
        // The Ray Reconstruction mode is never changed; this only gives back one an older YAGL changed.
        Item { label: "settings.ini#rr_mode", path: settings.to_path_buf(), format: Format::Ini, key: "rr_mode", insert: false, target: None },
        toml("lmb.toml#resolution", "resolution", res),
        toml("lmb.toml#upscaler_mode", "upscaler_mode", mode),
    ]
}

/// The resolution the build in `dir` opens in with `deck` on, or `None` if it has no file we know.
pub fn effective_resolution(dir: &Path, settings: &Path, deck: &Deck) -> Option<String> {
    items(dir, settings, Some(deck))
        .iter()
        .filter(|it| it.key == "resolution")
        .filter_map(|it| {
            let text = fs::read_to_string(&it.path).ok()?;
            it.current(&text)?;
            it.fitted(&text)
        })
        .last()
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
    let mut toml_was_changed = kept.keys().any(|k| k.starts_with(LMB_TOML));
    let mut changed = Vec::new();
    for it in &items(dir, settings, deck) {
        let Ok(text) = fs::read_to_string(&it.path) else { continue };
        let current = it.current(&text);
        let target = it.fitted(&text);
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
            if it.format == Format::Toml && deck.is_some() && !toml_was_changed {
                let backup = dir.join(LMB_TOML_BACKUP);
                fs::write(&backup, &text).map_err(|e| format!("{}: {e}", backup.display()))?;
                toml_was_changed = true;
            }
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
    let resolution = deck.and_then(|d| effective_resolution(dir, settings, d));
    if deck.is_some() && resolution.is_none() && changed.is_empty() {
        return Ok(Some("Steam Deck: não sei mudar a resolução desta build, então ela abre como está".into()));
    }
    if changed.is_empty() { return Ok(None); }
    let resolution = resolution.unwrap_or_else(|| "resolução da build".into());
    changed.dedup();
    Ok(Some(format!(
        "{} ({})",
        match deck {
            Some(d) if !d.upscaler_mode.is_empty() => format!("Steam Deck: {resolution} com DLSS {}", d.upscaler_mode),
            Some(_) => format!("Steam Deck: {resolution}"),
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
    fn lmb_gets_720p_and_keeps_its_rr_mode() {
        let dir = tmp("lmb");
        let ini = dir.join(SETTINGS_INI);
        fs::write(&ini, LMB_LISTED).unwrap();
        apply(&dir, &ini, Some(&deck())).unwrap();
        let t = fs::read_to_string(&ini).unwrap();
        assert!(t.contains("resolution = 1280x720") && t.contains("upscaler_mode = balanced") && t.contains("rr_mode = performance"), "{t}");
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

    const TOML: &str = "[meta]\nlast_version = \"0.8.1\"\n\n[display]\nframe_rate = 60\nresolution = \"2560x1440\"\n\n[graphics]\nrr_mode = \"default\"\nupscaler = \"dlss\"\nupscaler_mode = \"quality\"\n";

    #[test]
    fn lmb_toml_changes_only_with_deck_on_and_comes_back() {
        let dir = tmp("toml");
        let (ini, toml) = (dir.join(SETTINGS_INI), dir.join(LMB_TOML));
        fs::write(&toml, TOML).unwrap();
        assert!(apply(&dir, &ini, None).unwrap().is_none());
        assert_eq!(fs::read_to_string(&toml).unwrap(), TOML, "deck never on: the file is not touched");
        let step = apply(&dir, &ini, Some(&deck())).unwrap().unwrap();
        assert!(step.contains("1920x1200") && !step.contains("1280x800"), "says what was really set: {step}");
        assert_eq!(
            fs::read_to_string(&toml).unwrap(),
            TOML.replace("2560x1440", "1920x1200").replace("\"quality\"", "\"balanced\"")
        );
        apply(&dir, &ini, None).unwrap();
        assert_eq!(fs::read_to_string(&toml).unwrap(), TOML);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lmb_toml_is_copied_before_the_first_change_only() {
        let dir = tmp("tomlbak");
        let (ini, toml, bak) = (dir.join(SETTINGS_INI), dir.join(LMB_TOML), dir.join(LMB_TOML_BACKUP));
        fs::write(&toml, TOML).unwrap();
        apply(&dir, &ini, Some(&deck())).unwrap();
        let big = Deck { resolution: "2560x1600".into(), upscaler_mode: "quality".into() };
        apply(&dir, &ini, Some(&big)).unwrap();
        assert_eq!(fs::read_to_string(&bak).unwrap(), TOML);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn other_lmb_changes_made_with_deck_on_survive() {
        let dir = tmp("tomledit");
        let (ini, toml) = (dir.join(SETTINGS_INI), dir.join(LMB_TOML));
        fs::write(&toml, TOML).unwrap();
        apply(&dir, &ini, Some(&deck())).unwrap();
        let t = fs::read_to_string(&toml).unwrap().replace("0.8.1", "0.8.2");
        fs::write(&toml, t).unwrap();
        apply(&dir, &ini, None).unwrap();
        assert_eq!(fs::read_to_string(&toml).unwrap(), TOML.replace("0.8.1", "0.8.2"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lmb_toml_gets_a_resolution_it_has_in_the_same_shape() {
        assert_eq!(fit_lmb("1280x800").as_deref(), Some("1920x1200"));
        assert_eq!(fit_lmb("1680x1050").as_deref(), Some("1920x1200"));
        assert_eq!(fit_lmb("2560x1600").as_deref(), Some("2560x1600"));
        assert_eq!(fit_lmb("1600x900").as_deref(), Some("1664x936"));
        assert_eq!(fit_lmb("1280x1024").as_deref(), Some("1280x720"));
    }

    /// O launcher-config.json e o settings.ini do Tequila, com o que importa aqui.
    #[test]
    fn tequila_opens_in_1200p_and_comes_back() {
        let json = "{\n  \"launch\": {\n    \"engine\": \"native\",\n    \"resolution\": \"2560x1440\",\n    \"display\": \"default\"\n  }\n}";
        let text = "\n[picture]\nbeer_rr = on\nupscaler = dlss\nupscaler_mode = quality\nupscaler_sharpening = off\n";
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("ss-deck-tequila-{stamp}"));
        let ini = dir.join(SETTINGS_INI);
        fs::create_dir_all(ini.parent().unwrap()).unwrap();
        fs::write(dir.join(LAUNCHER_JSON), json).unwrap();
        fs::write(&ini, text).unwrap();
        let big = Deck { resolution: "1920x1200".into(), upscaler_mode: "balanced".into() };
        assert_eq!(effective_resolution(&dir, &ini, &big).as_deref(), Some("1920x1200"));
        apply(&dir, &ini, Some(&big)).unwrap();
        assert_eq!(fs::read_to_string(dir.join(LAUNCHER_JSON)).unwrap(), json.replace("2560x1440", "1920x1200"));
        assert_eq!(fs::read_to_string(&ini).unwrap(), text.replace("upscaler_mode = quality", "upscaler_mode = balanced"));
        apply(&dir, &ini, None).unwrap();
        assert_eq!(fs::read_to_string(dir.join(LAUNCHER_JSON)).unwrap(), json);
        assert_eq!(fs::read_to_string(&ini).unwrap(), text);
    }

    #[test]
    fn build_without_a_known_file_says_so() {
        let dir = tmp("none");
        let ini = dir.join(SETTINGS_INI);
        let step = apply(&dir, &ini, Some(&deck())).unwrap().unwrap();
        assert!(step.contains("abre como está"), "{step}");
        assert_eq!(effective_resolution(&dir, &ini, &deck()), None);
        fs::write(dir.join(LMB_TOML), TOML).unwrap();
        assert_eq!(effective_resolution(&dir, &ini, &deck()).as_deref(), Some("1920x1200"));
        let _ = fs::remove_dir_all(&dir);
    }
}
