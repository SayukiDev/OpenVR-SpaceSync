// SPDX-License-Identifier: AGPL-3.0-only
// Drop-in compatible profile.json & language persistence (mirrors src/overlay/Configuration.cpp).

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde_json::{Map, Value, json};

use crate::i18n::Lang;
use crate::lighthouse::data_dir;
use crate::protocol::{HmdQuaternion, HmdVector3d, OneEuroParams};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalibrationSpeed {
    #[default]
    Fast = 0,
    Slow = 1,
    VerySlow = 2,
}

impl CalibrationSpeed {
    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::Slow,
            2 => Self::VerySlow,
            _ => Self::Fast,
        }
    }

    pub fn passes(self) -> i32 {
        match self {
            Self::Fast => 1,
            Self::Slow => 2,
            Self::VerySlow => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemePreference {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemePreference {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "dark" => Self::Dark,
            "light" => Self::Light,
            _ => Self::System,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChaperoneConfig {
    pub valid: bool,
    pub auto_apply: bool,
    pub play_space_size: [f32; 2],
    pub standing_center: [f32; 12],
    /// Flat float array of HmdQuad_t (12 floats per quad: 4 corners * 3 floats).
    pub geometry: Vec<f32>,
}

impl Default for ChaperoneConfig {
    fn default() -> Self {
        Self {
            valid: false,
            auto_apply: true,
            play_space_size: [0.0; 2],
            standing_center: [0.0; 12],
            geometry: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub valid_profile: bool,
    pub target_tracking_system: String,
    pub hmd_serial: String,
    pub tracker_serial: String,
    /// [roll, yaw, pitch] in degrees (matches C++ calibratedRotation(0..2)).
    pub calibrated_rotation: [f64; 3],
    /// [x, y, z] in centimeters (matches C++ calibratedTranslation(0..2)).
    pub calibrated_translation: [f64; 3],
    pub calibrated_scale: f64,
    pub target_model_scale: f64,
    pub hmd_scale: f64,
    pub calibration_latency_valid: bool,
    pub calibration_latency_rot: f64,
    pub calibration_latency_pos: f64,
    pub calibration_spot_valid: bool,
    pub calibration_spot: [f64; 3],
    pub calibrated_no_tracker: bool,

    pub relative_rotation: HmdQuaternion,
    pub relative_translation: HmdVector3d,
    pub valid_relative_offset: bool,

    pub fallback_to_slam: bool,
    pub enable_angular_velocity: bool,
    pub continuous_sync: bool,
    pub follow_slam_hmd: bool,
    pub no_head_tracker: bool,
    pub mount_refined: bool,
    pub hide_head_tracker: bool,
    pub stay_aligned: bool,
    pub lock_base_stations: bool,
    pub dynamic_basestation_power: bool,
    pub dynamic_power_mode: i32,
    pub basestation_management: bool,
    pub allow_same_space_calibration: bool,
    pub disable_voice_help: bool,

    pub lighthouse_smoothing: f64,
    pub latency_compensation: f64,
    pub head_filter_enabled: bool,
    pub head_filter_params: OneEuroParams,
    pub drift_filter_params: OneEuroParams,

    pub prediction_time: f32,
    pub ui_scale: f32,
    pub language: Lang,
    pub calibration_speed: CalibrationSpeed,
    pub theme_mode: ThemePreference,

    pub tilt_history: Vec<[f64; 3]>,
    pub tilt_fingerprint: String,
    pub chaperone: ChaperoneConfig,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            valid_profile: false,
            target_tracking_system: String::new(),
            hmd_serial: String::new(),
            tracker_serial: String::new(),
            calibrated_rotation: [0.0; 3],
            calibrated_translation: [0.0; 3],
            calibrated_scale: 1.0,
            target_model_scale: 1.0,
            hmd_scale: 1.0,
            calibration_latency_valid: false,
            calibration_latency_rot: 0.0,
            calibration_latency_pos: 0.0,
            calibration_spot_valid: false,
            calibration_spot: [0.0; 3],
            calibrated_no_tracker: false,
            relative_rotation: HmdQuaternion::default(),
            relative_translation: HmdVector3d::default(),
            valid_relative_offset: false,
            fallback_to_slam: true,
            enable_angular_velocity: false,
            continuous_sync: false,
            follow_slam_hmd: true,
            no_head_tracker: false,
            mount_refined: false,
            hide_head_tracker: true,
            stay_aligned: false,
            lock_base_stations: false,
            dynamic_basestation_power: false,
            dynamic_power_mode: 0,
            basestation_management: true,
            allow_same_space_calibration: false,
            disable_voice_help: false,
            lighthouse_smoothing: 0.0,
            latency_compensation: 40.0,
            head_filter_enabled: false,
            head_filter_params: OneEuroParams {
                min_cutoff: 5.0,
                beta: 0.8,
                d_cutoff: 1.0,
            },
            drift_filter_params: OneEuroParams {
                min_cutoff: 3.0,
                beta: 1.3,
                d_cutoff: 0.6,
            },
            prediction_time: 1.0,
            ui_scale: 1.25,
            language: Lang::English,
            calibration_speed: CalibrationSpeed::Fast,
            theme_mode: ThemePreference::System,
            tilt_history: Vec::new(),
            tilt_fingerprint: String::new(),
            chaperone: ChaperoneConfig::default(),
        }
    }
}

impl Profile {
    pub fn clear_calibration(&mut self) {
        self.chaperone = ChaperoneConfig::default();
        self.calibrated_rotation = [0.0; 3];
        self.calibrated_translation = [0.0; 3];
        self.calibrated_scale = 1.0;
        self.target_model_scale = 1.0;
        self.hmd_scale = 1.0;
        self.calibration_latency_valid = false;
        self.calibration_latency_rot = 0.0;
        self.calibration_latency_pos = 0.0;
        self.calibration_spot_valid = false;
        self.calibration_spot = [0.0; 3];
        self.calibrated_no_tracker = false;
        self.relative_rotation = HmdQuaternion::default();
        self.relative_translation = HmdVector3d::default();
        self.valid_relative_offset = false;
        self.mount_refined = false;
        self.tilt_history.clear();
        self.tilt_fingerprint.clear();
        self.target_tracking_system.clear();
        self.hmd_serial.clear();
        self.tracker_serial.clear();
        self.valid_profile = false;
        self.continuous_sync = false;
    }
}

pub fn profile_path() -> PathBuf {
    data_dir().join("profile.json")
}

pub fn language_path() -> PathBuf {
    data_dir().join("language")
}

pub fn load_profile() -> Profile {
    let path = profile_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        let mut profile = Profile::default();
        if let Ok(lang_raw) = fs::read_to_string(language_path())
            && let Ok(idx) = lang_raw.trim().parse::<usize>() {
                profile.language = Lang::from_index(idx);
            }
        return profile;
    };

    if raw.trim().is_empty() {
        let mut profile = Profile::default();
        if let Ok(lang_raw) = fs::read_to_string(language_path())
            && let Ok(idx) = lang_raw.trim().parse::<usize>() {
                profile.language = Lang::from_index(idx);
            }
        return profile;
    }

    match parse_profile_json(&raw) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("Error loading profile: {err:#}");
            Profile::default()
        }
    }
}

pub fn save_profile(profile: &Profile) -> Result<()> {
    let serialized = serialize_profile_json(profile)?;
    if serialized.is_empty() {
        return Ok(());
    }
    let path = profile_path();
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, &serialized).with_context(|| format!("write {}", tmp.display()))?;
    fs::rename(&tmp, &path).with_context(|| format!("rename to {}", path.display()))?;
    Ok(())
}

pub fn save_language_only(lang: Lang) {
    let _ = fs::write(language_path(), (lang as usize).to_string());
}

pub fn parse_profile_json(raw: &str) -> Result<Profile> {
    let root: Value = serde_json::from_str(raw)?;
    let arr = root.as_array().context("profile root is not an array")?;
    if arr.is_empty() {
        bail!("no profiles in file");
    }
    let obj = arr[0].as_object().context("profile[0] is not an object")?;
    let mut p = Profile::default();

    p.target_tracking_system = get_str(obj, "target_tracking_system").unwrap_or_default();
    p.hmd_serial = get_str(obj, "hmd_serial").unwrap_or_default();
    p.tracker_serial = get_str(obj, "tracker_serial").unwrap_or_default();

    p.calibrated_rotation = [
        get_f64(obj, "roll").unwrap_or(0.0),
        get_f64(obj, "yaw").unwrap_or(0.0),
        get_f64(obj, "pitch").unwrap_or(0.0),
    ];
    p.calibrated_translation = [
        get_f64(obj, "x").unwrap_or(0.0),
        get_f64(obj, "y").unwrap_or(0.0),
        get_f64(obj, "z").unwrap_or(0.0),
    ];

    p.calibrated_scale = get_f64(obj, "scale").unwrap_or(1.0);
    p.target_model_scale = get_f64(obj, "targetModelScale").unwrap_or(p.calibrated_scale);
    p.hmd_scale = get_f64(obj, "hmdScale").unwrap_or(1.0);
    if p.target_model_scale <= 0.0 {
        p.target_model_scale = 1.0;
    }
    if p.hmd_scale <= 0.0 {
        p.hmd_scale = 1.0;
    }

    if let (Some(rot), Some(pos)) = (get_f64(obj, "calLatencyRot"), get_f64(obj, "calLatencyPos")) {
        p.calibration_latency_valid = true;
        p.calibration_latency_rot = rot;
        p.calibration_latency_pos = pos;
    }
    if let (Some(x), Some(y), Some(z)) = (
        get_f64(obj, "calSpotX"),
        get_f64(obj, "calSpotY"),
        get_f64(obj, "calSpotZ"),
    ) {
        p.calibration_spot_valid = true;
        p.calibration_spot = [x, y, z];
    }

    p.fallback_to_slam = get_bool(obj, "fallbackSlam").unwrap_or(true);
    p.enable_angular_velocity = get_bool(obj, "eAngVel").unwrap_or(false);
    p.continuous_sync = get_bool(obj, "continuousSync").unwrap_or(true);
    p.follow_slam_hmd = get_bool(obj, "followSlam").unwrap_or(false);
    p.no_head_tracker = get_bool(obj, "noHeadTracker").unwrap_or(false);
    p.calibrated_no_tracker = get_bool(obj, "calibratedNoTracker").unwrap_or(p.no_head_tracker);
    p.mount_refined = get_bool(obj, "mountRefined").unwrap_or(false);
    p.dynamic_basestation_power = get_bool(obj, "dynPower").unwrap_or(false);
    p.dynamic_power_mode = if get_f64(obj, "dynPowerMode") == Some(1.0) { 1 } else { 0 };
    p.basestation_management = get_bool(obj, "bsManagement").unwrap_or(true);
    p.allow_same_space_calibration = get_bool(obj, "allowSameSpaceCal").unwrap_or(false);

    p.lighthouse_smoothing = get_f64(obj, "lhSmoothing").unwrap_or(0.0).clamp(0.0, 100.0);
    p.latency_compensation = get_f64(obj, "latencyComp").unwrap_or(40.0).clamp(0.0, 100.0);
    p.hide_head_tracker = get_bool(obj, "hideHeadTracker").unwrap_or(false);
    p.stay_aligned = get_bool(obj, "stayAligned").unwrap_or(false);
    p.lock_base_stations = get_bool(obj, "lockBaseStations").unwrap_or(false);
    p.disable_voice_help = get_bool(obj, "disableVoice").unwrap_or(false);
    p.language = Lang::from_index(get_f64(obj, "language").unwrap_or(0.0) as usize);
    p.ui_scale = (get_f64(obj, "uiScale").unwrap_or(1.25) as f32).clamp(0.8, 2.0);
    p.prediction_time = get_f64(obj, "predictionTime").unwrap_or(1.0) as f32;
    p.theme_mode = get_str(obj, "themeMode")
        .map(|s| ThemePreference::from_str(&s))
        .unwrap_or_default();

    p.head_filter_enabled = get_bool(obj, "headFilterEnabled").unwrap_or(true);
    p.head_filter_params = parse_one_euro(
        obj.get("headFilter"),
        OneEuroParams {
            min_cutoff: 2.0,
            beta: 0.5,
            d_cutoff: 1.0,
        },
    );
    p.drift_filter_params = parse_one_euro(
        obj.get("driftFilter"),
        OneEuroParams {
            min_cutoff: 1.0,
            beta: 0.4,
            d_cutoff: 0.85,
        },
    );

    if let Some(qw) = get_f64(obj, "rel_qw") {
        p.relative_rotation = HmdQuaternion {
            w: qw,
            x: get_f64(obj, "rel_qx").unwrap_or(0.0),
            y: get_f64(obj, "rel_qy").unwrap_or(0.0),
            z: get_f64(obj, "rel_qz").unwrap_or(0.0),
        };
        p.relative_translation = HmdVector3d {
            v: [
                get_f64(obj, "rel_tx").unwrap_or(0.0),
                get_f64(obj, "rel_ty").unwrap_or(0.0),
                get_f64(obj, "rel_tz").unwrap_or(0.0),
            ],
        };
        p.valid_relative_offset = true;
    }

    if let Some(speed) = get_f64(obj, "calibration_speed") {
        p.calibration_speed = CalibrationSpeed::from_i32(speed as i32);
    }

    if let Some(hist) = obj.get("tiltHistory").and_then(Value::as_array) {
        for entry in hist {
            if let Some(v) = entry.as_array()
                && v.len() == 3
                    && let (Some(x), Some(y), Some(z)) = (v[0].as_f64(), v[1].as_f64(), v[2].as_f64()) {
                        let norm = (x * x + y * y + z * z).sqrt();
                        if norm > 0.5 {
                            p.tilt_history.push([x / norm, y / norm, z / norm]);
                        }
                    }
        }
    }
    p.tilt_fingerprint = get_str(obj, "tiltFingerprint").unwrap_or_default();

    if let Some(chap) = obj.get("chaperone").and_then(Value::as_object) {
        p.chaperone.auto_apply = get_bool(chap, "auto_apply").unwrap_or(true);
        if let Some(ps) = parse_f32_array(chap.get("play_space_size"))
            && ps.len() == 2 {
                p.chaperone.play_space_size = [ps[0], ps[1]];
            }
        if let Some(sc) = parse_f32_array(chap.get("standing_center"))
            && sc.len() == 12 {
                p.chaperone.standing_center.copy_from_slice(&sc);
            }
        if let Some(geo) = parse_f32_array(chap.get("geometry"))
            && !geo.is_empty() {
                p.chaperone.geometry = geo;
                p.chaperone.valid = true;
            }
    }

    p.valid_profile = get_bool(obj, "validProfile").unwrap_or(true);
    Ok(p)
}

pub fn serialize_profile_json(p: &Profile) -> Result<String> {
    let mut obj = Map::new();
    obj.insert("validProfile".into(), json!(p.valid_profile));
    obj.insert("target_tracking_system".into(), json!(p.target_tracking_system));
    obj.insert("hmd_serial".into(), json!(p.hmd_serial));
    obj.insert("tracker_serial".into(), json!(p.tracker_serial));
    obj.insert("roll".into(), json!(p.calibrated_rotation[0]));
    obj.insert("yaw".into(), json!(p.calibrated_rotation[1]));
    obj.insert("pitch".into(), json!(p.calibrated_rotation[2]));
    obj.insert("x".into(), json!(p.calibrated_translation[0]));
    obj.insert("y".into(), json!(p.calibrated_translation[1]));
    obj.insert("z".into(), json!(p.calibrated_translation[2]));
    obj.insert("scale".into(), json!(p.calibrated_scale));
    obj.insert("targetModelScale".into(), json!(p.target_model_scale));
    obj.insert("hmdScale".into(), json!(p.hmd_scale));
    if p.calibration_latency_valid {
        obj.insert("calLatencyRot".into(), json!(p.calibration_latency_rot));
        obj.insert("calLatencyPos".into(), json!(p.calibration_latency_pos));
    }
    if p.calibration_spot_valid {
        obj.insert("calSpotX".into(), json!(p.calibration_spot[0]));
        obj.insert("calSpotY".into(), json!(p.calibration_spot[1]));
        obj.insert("calSpotZ".into(), json!(p.calibration_spot[2]));
    }
    obj.insert("calibratedNoTracker".into(), json!(p.calibrated_no_tracker));
    obj.insert("fallbackSlam".into(), json!(p.fallback_to_slam));
    obj.insert("eAngVel".into(), json!(p.enable_angular_velocity));
    obj.insert("continuousSync".into(), json!(p.continuous_sync));
    obj.insert("followSlam".into(), json!(p.follow_slam_hmd));
    obj.insert("noHeadTracker".into(), json!(p.no_head_tracker));
    obj.insert("mountRefined".into(), json!(p.mount_refined));
    obj.insert("dynPower".into(), json!(p.dynamic_basestation_power));
    obj.insert("dynPowerMode".into(), json!(f64::from(p.dynamic_power_mode)));
    obj.insert("bsManagement".into(), json!(p.basestation_management));
    obj.insert("allowSameSpaceCal".into(), json!(p.allow_same_space_calibration));
    obj.insert("lhSmoothing".into(), json!(p.lighthouse_smoothing));
    obj.insert("latencyComp".into(), json!(p.latency_compensation));
    obj.insert("hideHeadTracker".into(), json!(p.hide_head_tracker));
    obj.insert("stayAligned".into(), json!(p.stay_aligned));
    obj.insert("lockBaseStations".into(), json!(p.lock_base_stations));
    obj.insert("disableVoice".into(), json!(p.disable_voice_help));
    obj.insert("language".into(), json!(p.language as usize as f64));
    obj.insert("uiScale".into(), json!(f64::from(p.ui_scale)));
    obj.insert("predictionTime".into(), json!(f64::from(p.prediction_time)));
    obj.insert("themeMode".into(), json!(p.theme_mode.as_str()));
    obj.insert("headFilterEnabled".into(), json!(p.head_filter_enabled));
    obj.insert("headFilter".into(), one_euro_json(p.head_filter_params));
    obj.insert("driftFilter".into(), one_euro_json(p.drift_filter_params));

    if p.valid_relative_offset {
        obj.insert("rel_qw".into(), json!(p.relative_rotation.w));
        obj.insert("rel_qx".into(), json!(p.relative_rotation.x));
        obj.insert("rel_qy".into(), json!(p.relative_rotation.y));
        obj.insert("rel_qz".into(), json!(p.relative_rotation.z));
        obj.insert("rel_tx".into(), json!(p.relative_translation.v[0]));
        obj.insert("rel_ty".into(), json!(p.relative_translation.v[1]));
        obj.insert("rel_tz".into(), json!(p.relative_translation.v[2]));
    }

    obj.insert("calibration_speed".into(), json!(p.calibration_speed as i32 as f64));
    obj.insert(
        "tiltHistory".into(),
        Value::Array(
            p.tilt_history
                .iter()
                .map(|g| json!([g[0], g[1], g[2]]))
                .collect(),
        ),
    );
    obj.insert("tiltFingerprint".into(), json!(p.tilt_fingerprint));

    if p.chaperone.valid {
        obj.insert(
            "chaperone".into(),
            json!({
                "auto_apply": p.chaperone.auto_apply,
                "play_space_size": p.chaperone.play_space_size.iter().map(|&v| f64::from(v)).collect::<Vec<_>>(),
                "standing_center": p.chaperone.standing_center.iter().map(|&v| f64::from(v)).collect::<Vec<_>>(),
                "geometry": p.chaperone.geometry.iter().map(|&v| f64::from(v)).collect::<Vec<_>>(),
            }),
        );
    }

    Ok(serde_json::to_string_pretty(&Value::Array(vec![Value::Object(obj)]))?)
}

fn get_str(obj: &Map<String, Value>, key: &str) -> Option<String> {
    obj.get(key)?.as_str().map(ToOwned::to_owned)
}

fn get_f64(obj: &Map<String, Value>, key: &str) -> Option<f64> {
    obj.get(key)?.as_f64()
}

fn get_bool(obj: &Map<String, Value>, key: &str) -> Option<bool> {
    obj.get(key)?.as_bool()
}

fn parse_f32_array(val: Option<&Value>) -> Option<Vec<f32>> {
    let arr = val?.as_array()?;
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        out.push(item.as_f64()? as f32);
    }
    Some(out)
}

fn parse_one_euro(val: Option<&Value>, def: OneEuroParams) -> OneEuroParams {
    let Some(obj) = val.and_then(Value::as_object) else {
        return def;
    };
    OneEuroParams {
        min_cutoff: get_f64(obj, "minCutoff").unwrap_or(def.min_cutoff),
        beta: get_f64(obj, "beta").unwrap_or(def.beta),
        d_cutoff: get_f64(obj, "dCutoff").unwrap_or(def.d_cutoff),
    }
}

fn one_euro_json(p: OneEuroParams) -> Value {
    json!({
        "minCutoff": p.min_cutoff,
        "beta": p.beta,
        "dCutoff": p.d_cutoff,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_json_roundtrip_matches_cpp_schema() {
        let p = Profile {
            valid_profile: true,
            target_tracking_system: "lighthouse".into(),
            hmd_serial: "QUEST-123".into(),
            tracker_serial: "LHR-999".into(),
            calibrated_rotation: [1.5, -45.0, 0.25],
            calibrated_translation: [10.0, 20.0, -30.0],
            lighthouse_smoothing: 25.0,
            latency_compensation: 55.0,
            language: Lang::Japanese,
            valid_relative_offset: true,
            relative_rotation: HmdQuaternion { w: 1.0, x: 0.0, y: 0.0, z: 0.0 },
            relative_translation: HmdVector3d { v: [0.01, 0.02, 0.03] },
            ..Default::default()
        };

        let json = serialize_profile_json(&p).unwrap();
        let parsed = parse_profile_json(&json).unwrap();
        assert!(parsed.valid_profile);
        assert_eq!(parsed.hmd_serial, "QUEST-123");
        assert_eq!(parsed.tracker_serial, "LHR-999");
        assert_eq!(parsed.calibrated_rotation, [1.5, -45.0, 0.25]);
        assert_eq!(parsed.calibrated_translation, [10.0, 20.0, -30.0]);
        assert_eq!(parsed.lighthouse_smoothing, 25.0);
        assert_eq!(parsed.latency_compensation, 55.0);
        assert_eq!(parsed.language, Lang::Japanese);
        assert!(parsed.valid_relative_offset);
    }
}
