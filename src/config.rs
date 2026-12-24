use std::fs;
use std::path::PathBuf;

use crate::engine::fx_rack::{FxRackConfig, FxTriggerMode, FxType, FX_BANKS, FX_SLOTS_PER_BANK};

#[derive(Clone, Debug)]
pub struct SavedConfig {
    pub buffer_size_frames: u32,
    pub input_fx: FxRackConfig,
    pub track_fx: FxRackConfig,
    /// `(action_code, optional_key_name)`
    pub keybinds: Vec<(String, Option<String>)>,
}

impl Default for SavedConfig {
    fn default() -> Self {
        Self {
            buffer_size_frames: 256,
            input_fx: FxRackConfig::default_input(),
            track_fx: FxRackConfig::default_track(),
            keybinds: Vec::new(),
        }
    }
}

pub fn config_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("loopstation").join("config.cfg"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return Some(
                PathBuf::from(home)
                    .join(".config")
                    .join("loopstation")
                    .join("config.cfg"),
            );
        }
    }
    None
}

fn write_rack(out: &mut String, prefix: &str, rack: &FxRackConfig) {
    out.push_str(&format!("{prefix}.active_bank={}\n", rack.active_bank));
    for b in 0..FX_BANKS {
        for s in 0..FX_SLOTS_PER_BANK {
            let slot = &rack.banks[b].slots[s];
            out.push_str(&format!(
                "{prefix}.b{b}.s{s}={},{},{:.4},{:.4},{:.4},{:.4}\n",
                slot.fx_type.code(),
                slot.trigger.short_label(),
                slot.main,
                slot.p1,
                slot.p2,
                slot.p3
            ));
        }
    }
}

fn apply_rack_line(rack: &mut FxRackConfig, rest: &str, val: &str) {
    if rest == "active_bank" {
        if let Ok(b) = val.parse::<usize>() {
            rack.active_bank = b.min(FX_BANKS - 1);
        }
        return;
    }
    let mut parts = rest.split('.');
    let (Some(b_str), Some(s_str)) = (parts.next(), parts.next()) else {
        return;
    };
    let (Some(b), Some(s)) = (
        b_str.strip_prefix('b').and_then(|x| x.parse::<usize>().ok()),
        s_str.strip_prefix('s').and_then(|x| x.parse::<usize>().ok()),
    ) else {
        return;
    };
    if b >= FX_BANKS || s >= FX_SLOTS_PER_BANK {
        return;
    }
    let fields: Vec<&str> = val.split(',').collect();
    if fields.len() < 6 {
        return;
    }
    let slot = &mut rack.banks[b].slots[s];
    slot.fx_type = FxType::from_code(fields[0]);
    slot.trigger = FxTriggerMode::from_code(fields[1]);
    // Keep FX disabled on launch so nothing loops/screeches unexpectedly on startup
    slot.enabled = false;
    if let Ok(v) = fields[2].parse::<f32>() {
        slot.main = v.clamp(0.0, 1.0);
    }
    if let Ok(v) = fields[3].parse::<f32>() {
        slot.p1 = v.clamp(0.0, 1.0);
    }
    if let Ok(v) = fields[4].parse::<f32>() {
        slot.p2 = v.clamp(0.0, 1.0);
    }
    if let Ok(v) = fields[5].parse::<f32>() {
        slot.p3 = v.clamp(0.0, 1.0);
    }
}

pub fn load_config() -> SavedConfig {
    let mut cfg = SavedConfig::default();
    let Some(path) = config_path() else {
        return cfg;
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return cfg;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        if key == "buffer_size_frames" {
            if let Ok(frames) = val.parse::<u32>() {
                cfg.buffer_size_frames = if frames >= 384 { 512 } else { 256 };
            }
        } else if let Some(rest) = key.strip_prefix("input_fx.") {
            apply_rack_line(&mut cfg.input_fx, rest, val);
        } else if let Some(rest) = key.strip_prefix("track_fx.") {
            apply_rack_line(&mut cfg.track_fx, rest, val);
        } else if let Some(action) = key.strip_prefix("key.") {
            let key_opt = if val.is_empty() || val.eq_ignore_ascii_case("none") {
                None
            } else {
                Some(val.to_string())
            };
            cfg.keybinds.push((action.to_string(), key_opt));
        }
    }
    cfg
}

pub fn save_config(cfg: &SavedConfig) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut out = String::from("# Loopstation saved configuration\n");
    out.push_str(&format!("buffer_size_frames={}\n", cfg.buffer_size_frames));
    write_rack(&mut out, "input_fx", &cfg.input_fx);
    write_rack(&mut out, "track_fx", &cfg.track_fx);
    for (action, key) in &cfg.keybinds {
        out.push_str(&format!(
            "key.{action}={}\n",
            key.as_deref().unwrap_or("none")
        ));
    }
    let _ = fs::write(&path, out);
}
