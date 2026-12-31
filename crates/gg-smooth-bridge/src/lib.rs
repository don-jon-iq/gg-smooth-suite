//! Configuration renderer and atomic external-feed writer for Smooth v0.7.1.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmoothThemePreset {
    pub language: String,
    pub brand_name: String,
    pub accent_hex: String,
    pub font: String,
    pub kiosk_safe_keys: bool,
    pub hide_on_fullscreen: bool,
    pub feed_path: String,
}

impl Default for SmoothThemePreset {
    fn default() -> Self {
        Self {
            language: "ar".to_string(),
            brand_name: "GG Smooth".to_string(),
            accent_hex: "#ff8a1f".to_string(),
            font: "IBM Plex Sans Arabic".to_string(),
            kiosk_safe_keys: true,
            hide_on_fullscreen: true,
            feed_path: r"C:\ProgramData\GGSmoothSuite\smooth-session.json".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionFeedInput {
    pub active: bool,
    pub label: String,
    /// Remaining share in `0.0..=1.0`, or `None` for an open/untimed session.
    pub progress: Option<f64>,
}

#[derive(Serialize)]
struct SmoothConfigDoc<'a> {
    general: GeneralSection<'a>,
    look: LookSection<'a>,
    bar: BarSection,
    pill: PillSection<'a>,
    quick: QuickSection,
    ai: AiSection<'a>,
}

#[derive(Serialize)]
struct GeneralSection<'a> {
    language: &'a str,
    name: &'a str,
    replace_taskbar: bool,
    win_key: bool,
    alt_tab: bool,
    media_keys: bool,
    clips_key: bool,
    search_key: bool,
    updates: bool,
    welcomed: bool,
}

#[derive(Serialize)]
struct LookSection<'a> {
    theme: &'static str,
    glass: &'static str,
    tint: f32,
    shadows: f32,
    corners: f32,
    border: &'static str,
    accent: &'a str,
    font: &'a str,
    animations: &'static str,
    style: &'static str,
    speed: &'static str,
}

#[derive(Serialize)]
struct BarSection {
    edge: &'static str,
    left: [&'static str; 4],
    order: [&'static str; 2],
    right: [&'static str; 2],
    locked: bool,
    all_screens: bool,
    floating_panels: bool,
    hide: &'static str,
    edge_glow: bool,
    line: bool,
    on_alert: bool,
    backing: &'static str,
    meters: &'static str,
    gpu: &'static str,
    recycle_bin: bool,
    start_button: &'static str,
}

#[derive(Serialize)]
struct PillSection<'a> {
    at_rest: &'static str,
    words: &'a str,
    changes: bool,
    music: bool,
    keys: bool,
    progress: bool,
    lyrics: bool,
}

#[derive(Serialize)]
struct QuickSection {
    tiles: [&'static str; 4],
    percent: bool,
    drives: bool,
}

#[derive(Serialize)]
struct AiSection<'a> {
    t3: bool,
    claude: bool,
    codex: bool,
    ask_claude: bool,
    ask_codex: bool,
    orca: bool,
    sources: [&'a str; 1],
    count: &'static str,
    detail: &'static str,
    warn: bool,
}

/// Renders a valid Smooth v0.7.1 `config.toml` document matching the preset.
pub fn render_smooth_toml(preset: &SmoothThemePreset) -> String {
    let override_keys = !preset.kiosk_safe_keys;
    let doc = SmoothConfigDoc {
        general: GeneralSection {
            language: &preset.language,
            name: &preset.brand_name,
            replace_taskbar: true,
            win_key: override_keys,
            alt_tab: override_keys,
            media_keys: true,
            clips_key: override_keys,
            search_key: override_keys,
            updates: false,
            welcomed: true,
        },
        look: LookSection {
            theme: "dark",
            glass: "live",
            tint: 0.72,
            shadows: 65.0,
            corners: 100.0,
            border: "normal",
            accent: &preset.accent_hex,
            font: &preset.font,
            animations: "on",
            style: "springy",
            speed: "snappy",
        },
        bar: BarSection {
            edge: "bottom",
            left: ["gpu", "cpu", "memory", "network"],
            order: ["pill", "apps"],
            right: ["ai", "status"],
            locked: preset.kiosk_safe_keys,
            all_screens: false,
            floating_panels: true,
            hide: if preset.hide_on_fullscreen {
                "covered"
            } else {
                "never"
            },
            edge_glow: true,
            line: true,
            on_alert: true,
            backing: "off",
            meters: "compact",
            gpu: "temperature",
            recycle_bin: false,
            start_button: "hidden",
        },
        pill: PillSection {
            at_rest: "words",
            words: &preset.brand_name,
            changes: true,
            music: true,
            keys: true,
            progress: true,
            lyrics: false,
        },
        quick: QuickSection {
            tiles: ["sound", "microphones", "network", "screenshot"],
            percent: true,
            drives: false,
        },
        ai: AiSection {
            t3: false,
            claude: false,
            codex: false,
            ask_claude: false,
            ask_codex: false,
            orca: false,
            sources: [&preset.feed_path],
            count: "left",
            detail: "numbers",
            warn: true,
        },
    };

    toml::to_string_pretty(&doc).expect("SmoothConfigDoc serialization cannot fail")
}

/// Builds Smooth's external limits JSON schema representing session progress.
pub fn build_session_feed(input: &SessionFeedInput) -> Value {
    if !input.active {
        return json!({
            "name": "GG Session",
            "windows": [
                {
                    "label": "مقفل",
                    "used": 100,
                    "of": 100
                }
            ]
        });
    }

    let label = if input.label.trim().is_empty() {
        "نشط"
    } else {
        input.label.trim()
    };

    let used = match input.progress {
        Some(p) if p.is_finite() => ((1.0 - p.clamp(0.0, 1.0)) * 100.0).round() as u32,
        _ => 0,
    };

    json!({
        "name": "GG Session",
        "windows": [
            {
                "label": label,
                "used": used,
                "of": 100
            }
        ]
    })
}

/// Atomically writes Smooth's external session feed via a sibling `.tmp` file.
pub fn write_session_feed_atomic(path: &Path, input: &SessionFeedInput) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory: {}", parent.display()))?;
    }

    let bytes = serde_json::to_vec_pretty(&build_session_feed(input))
        .context("Failed to serialize session feed JSON")?;

    let tmp_name = match path.file_name().and_then(|n| n.to_str()) {
        Some(name) => format!("{name}.tmp"),
        None => "smooth-session.json.tmp".to_string(),
    };
    let tmp_path = path.with_file_name(tmp_name);

    fs::write(&tmp_path, bytes)
        .with_context(|| format!("Failed to write temp file: {}", tmp_path.display()))?;
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err).with_context(|| format!("Failed to replace {}", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rendered_toml_parses_with_all_sections() {
        let preset = SmoothThemePreset::default();
        let raw = render_smooth_toml(&preset);
        let parsed: toml::Value = toml::from_str(&raw).expect("rendered TOML must be valid");
        for section in ["general", "look", "bar", "pill", "quick", "ai"] {
            assert!(parsed.get(section).is_some(), "missing [{section}]");
        }
        assert_eq!(parsed["general"]["language"].as_str(), Some("ar"));
        assert_eq!(parsed["look"]["accent"].as_str(), Some("#ff8a1f"));
        assert_eq!(parsed["general"]["win_key"].as_bool(), Some(false));
        assert_eq!(parsed["bar"]["hide"].as_str(), Some("covered"));
    }

    #[test]
    fn session_feed_handles_active_open_and_locked_states() {
        let locked = build_session_feed(&SessionFeedInput {
            active: false,
            label: "ignored".into(),
            progress: Some(0.5),
        });
        assert_eq!(locked["windows"][0]["label"], "مقفل");
        assert_eq!(locked["windows"][0]["used"], 100);

        let active = build_session_feed(&SessionFeedInput {
            active: true,
            label: "01:42 · CS2".into(),
            progress: Some(0.65),
        });
        assert_eq!(active["windows"][0]["label"], "01:42 · CS2");
        assert_eq!(active["windows"][0]["used"], 35);

        let open = build_session_feed(&SessionFeedInput {
            active: true,
            label: "مفتوح".into(),
            progress: None,
        });
        assert_eq!(open["windows"][0]["used"], 0);
    }

    #[test]
    fn atomic_write_persists_valid_json() {
        let target = std::env::temp_dir().join(format!(
            "gg-smooth-bridge-test-{}.json",
            std::process::id()
        ));
        let input = SessionFeedInput {
            active: true,
            label: "00:45 · Valorant".into(),
            progress: Some(0.25),
        };
        write_session_feed_atomic(&target, &input).unwrap();
        let raw = fs::read_to_string(&target).unwrap();
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["windows"][0]["label"], "00:45 · Valorant");
        assert_eq!(parsed["windows"][0]["used"], 75);
        let _ = fs::remove_file(&target);
    }
}
