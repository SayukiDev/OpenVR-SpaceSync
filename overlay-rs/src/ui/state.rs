// SPDX-License-Identifier: AGPL-3.0-only
// Shared application store & immutable UI snapshot for Desktop + VR GPUI views.

use std::sync::{
    Mutex, RwLock,
    atomic::{AtomicU64, Ordering},
};
use std::time::Instant;

use crate::calibration::{CalibrationEngine, CalibrationState};
use crate::config::{
    CalibrationSpeed, Profile, ThemePreference, load_profile, save_language_only, save_profile,
};
use crate::i18n::Lang;
use crate::openvr_session::{
    ControllerRole, DeviceClass, HMD_INDEX, OpenVrSession, TrackedPose, VrDeviceInfo, exe_directory,
};
use crate::protocol::DriverStatus;
use crate::sound::SoundPlayer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Calibration,
    Preview,
    Smoothing,
    Basestations,
    Settings,
}

impl Tab {
    pub fn key(self) -> &'static str {
        match self {
            Tab::Calibration => "calibration",
            Tab::Preview => "preview",
            Tab::Smoothing => "smoothing",
            Tab::Basestations => "basestations",
            Tab::Settings => "settings",
        }
    }

    pub fn from_key(k: &str) -> Self {
        match k {
            "preview" => Tab::Preview,
            "smoothing" => Tab::Smoothing,
            "basestations" => Tab::Basestations,
            "settings" => Tab::Settings,
            _ => Tab::Calibration,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewMarker {
    pub pos: [f32; 3],
    pub fwd: [f32; 3],
    pub label: String,
    pub kind: PreviewKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewKind {
    Hmd,
    Controller,
    Tracker,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiSnapshot {
    pub tab: Tab,
    pub vr_running: bool,
    pub driver_connected: bool,
    pub edit_view: bool,
    pub edit_step: f64,
    pub wizard_open: bool,
    pub confirm_remove: bool,

    pub profile: Profile,
    pub cal_state: CalibrationState,
    pub cal_enabled: bool,
    pub last_calibration_ok: bool,
    pub driver_status: DriverStatus,
    pub open_house: bool,
    pub sequence_step: i32,
    pub sequence_steps: i32,
    pub progress_fraction: f32,
    pub status_message: String,

    pub hmd_serial: Option<String>,
    pub hmd_system: Option<String>,
    pub tracker_connected: bool,
    pub tracker_serial_live: Option<String>,
    pub preview_markers: Vec<PreviewMarker>,

    pub language: Lang,
    pub ui_scale: f32,
    pub theme_mode: ThemePreference,
}

impl Default for UiSnapshot {
    fn default() -> Self {
        let profile = Profile::default();
        Self {
            tab: Tab::Calibration,
            vr_running: false,
            driver_connected: false,
            edit_view: false,
            edit_step: 0.1,
            wizard_open: false,
            confirm_remove: false,
            language: profile.language,
            ui_scale: profile.ui_scale,
            theme_mode: profile.theme_mode,
            profile,
            cal_state: CalibrationState::None,
            cal_enabled: false,
            last_calibration_ok: false,
            driver_status: DriverStatus::default(),
            open_house: false,
            sequence_step: 0,
            sequence_steps: 8,
            progress_fraction: 0.0,
            status_message: String::new(),
            hmd_serial: None,
            hmd_system: None,
            tracker_connected: false,
            tracker_serial_live: None,
            preview_markers: Vec::new(),
        }
    }
}

pub struct AppStore {
    engine: Mutex<CalibrationEngine>,
    sound: SoundPlayer,
    snapshot: RwLock<UiSnapshot>,
    version: AtomicU64,
    started_at: Instant,
}

impl AppStore {
    pub fn new(vr_running: bool) -> Self {
        let profile = load_profile();
        let sound = SoundPlayer::start(exe_directory());
        sound.set_language(profile.language);
        let engine = CalibrationEngine::new(profile.clone());

        let snap = UiSnapshot {
            vr_running,
            language: profile.language,
            ui_scale: profile.ui_scale,
            theme_mode: profile.theme_mode,
            profile,
            ..Default::default()
        };

        Self {
            engine: Mutex::new(engine),
            sound,
            snapshot: RwLock::new(snap),
            version: AtomicU64::new(1),
            started_at: Instant::now(),
        }
    }

    pub fn new_mock(pref: ThemePreference) -> Self {
        let mut profile = Profile {
            valid_profile: true,
            hmd_serial: "WMHD-302918".into(),
            tracker_serial: "LHR-88412A0F".into(),
            target_tracking_system: "lighthouse".into(),
            calibrated_rotation: [0.42, -37.85, -1.10],
            calibrated_translation: [14.2, -3.5, 28.9],
            lighthouse_smoothing: 25.0,
            latency_compensation: 40.0,
            theme_mode: pref,
            ..Default::default()
        };
        profile.chaperone.valid = true;
        profile.chaperone.play_space_size = [2.6, 2.2];

        let sound = SoundPlayer::start(exe_directory());
        let engine = CalibrationEngine::new(profile.clone());
        let snap = UiSnapshot {
            vr_running: true,
            driver_connected: true,
            cal_enabled: true,
            hmd_serial: Some("WMHD-302918".into()),
            hmd_system: Some("oculus".into()),
            tracker_connected: true,
            tracker_serial_live: Some("LHR-88412A0F".into()),
            theme_mode: pref,
            ui_scale: 1.0,
            profile,
            cal_state: CalibrationState::Sampling,
            sequence_step: 2,
            sequence_steps: 8,
            progress_fraction: 0.35,
            status_message: "Collecting samples (142)...".into(),
            preview_markers: vec![
                PreviewMarker { pos: [0.0, 1.55, 0.0], fwd: [0.0, 0.0, -1.0], label: "HMD".into(), kind: PreviewKind::Hmd },
                PreviewMarker { pos: [0.0, 1.68, -0.04], fwd: [0.0, 0.0, -1.0], label: "Head tracker".into(), kind: PreviewKind::Tracker },
                PreviewMarker { pos: [-0.28, 1.10, -0.25], fwd: [0.1, 0.0, -0.95], label: "Left controller".into(), kind: PreviewKind::Controller },
                PreviewMarker { pos: [0.28, 1.12, -0.22], fwd: [-0.1, 0.0, -0.95], label: "Right controller".into(), kind: PreviewKind::Controller },
                PreviewMarker { pos: [0.02, 0.92, 0.05], fwd: [0.0, 0.0, -1.0], label: "Waist".into(), kind: PreviewKind::Tracker },
                PreviewMarker { pos: [-0.15, 0.12, 0.02], fwd: [0.0, 0.0, -1.0], label: "Left foot".into(), kind: PreviewKind::Tracker },
                PreviewMarker { pos: [0.16, 0.12, -0.02], fwd: [0.0, 0.0, -1.0], label: "Right foot".into(), kind: PreviewKind::Tracker },
            ],
            ..Default::default()
        };

        Self {
            engine: Mutex::new(engine),
            sound,
            snapshot: RwLock::new(snap),
            version: AtomicU64::new(1),
            started_at: Instant::now(),
        }
    }

    pub fn mutate_mock(&self, f: impl FnOnce(&mut UiSnapshot)) {
        let mut snap = self.snapshot.write().unwrap();
        f(&mut snap);
        self.bump();
    }

    pub fn snapshot(&self) -> UiSnapshot {
        self.snapshot.read().unwrap().clone()
    }

    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Relaxed)
    }

    fn bump(&self) {
        self.version.fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_tab(&self, tab: Tab) {
        let mut snap = self.snapshot.write().unwrap();
        if snap.tab != tab {
            snap.tab = tab;
            self.bump();
        }
    }

    pub fn set_edit_view(&self, open: bool) {
        {
            let mut eng = self.engine.lock().unwrap();
            if open {
                eng.state = CalibrationState::Editing;
            } else {
                eng.profile = load_profile();
                eng.state = CalibrationState::None;
            }
        }
        self.sync_snapshot(|s| s.edit_view = open);
    }

    pub fn set_edit_step(&self, step: f64) {
        let mut snap = self.snapshot.write().unwrap();
        snap.edit_step = step;
        self.bump();
    }

    pub fn adjust_calibration_field(&self, field: &str, delta: f64) {
        {
            let mut eng = self.engine.lock().unwrap();
            let prev_rot = eng.profile.calibrated_rotation;
            match field {
                "roll" => {
                    eng.profile.calibrated_rotation[0] += delta;
                    eng.keep_calibration_spot_after_rotation_edit(prev_rot);
                }
                "yaw" => {
                    eng.profile.calibrated_rotation[1] += delta;
                    eng.keep_calibration_spot_after_rotation_edit(prev_rot);
                }
                "pitch" => {
                    eng.profile.calibrated_rotation[2] += delta;
                    eng.keep_calibration_spot_after_rotation_edit(prev_rot);
                }
                "x" => eng.profile.calibrated_translation[0] += delta,
                "y" => eng.profile.calibrated_translation[1] += delta,
                "z" => eng.profile.calibrated_translation[2] += delta,
                "scale" => {
                    eng.profile.calibrated_scale = (eng.profile.calibrated_scale + delta * 0.01).clamp(0.5, 2.0);
                }
                "hmd_scale" => {
                    eng.profile.hmd_scale = (eng.profile.hmd_scale + delta * 0.01).clamp(0.5, 2.0);
                }
                _ => {}
            }
        }
        self.sync_snapshot(|_| {});
    }

    pub fn save_edit(&self) {
        {
            let mut eng = self.engine.lock().unwrap();
            let _ = save_profile(&eng.profile);
            eng.state = CalibrationState::None;
        }
        self.sync_snapshot(|s| s.edit_view = false);
    }

    pub fn start_calibration(&self) {
        {
            let mut eng = self.engine.lock().unwrap();
            eng.start_calibration(&self.sound);
        }
        self.sync_snapshot(|s| s.wizard_open = true);
    }

    pub fn cancel_or_close_wizard(&self) {
        {
            let mut eng = self.engine.lock().unwrap();
            if matches!(
                eng.state,
                CalibrationState::Begin | CalibrationState::Detect | CalibrationState::Sampling
            ) {
                eng.cancel_calibration(&self.sound);
            }
            eng.wizard_open = false;
        }
        self.sync_snapshot(|s| s.wizard_open = false);
    }

    pub fn set_confirm_remove(&self, open: bool) {
        let mut snap = self.snapshot.write().unwrap();
        snap.confirm_remove = open;
        self.bump();
    }

    pub fn remove_calibration(&self) {
        {
            let mut eng = self.engine.lock().unwrap();
            eng.remove_calibration();
        }
        self.sync_snapshot(|s| {
            s.confirm_remove = false;
            s.edit_view = false;
        });
    }

    pub fn update_smoothing(
        &self,
        f: impl FnOnce(&mut Profile),
        save_now: bool,
    ) {
        {
            let mut eng = self.engine.lock().unwrap();
            f(&mut eng.profile);
            eng.send_one_euro_params();
            if save_now {
                let _ = save_profile(&eng.profile);
            }
        }
        self.sync_snapshot(|_| {});
    }

    pub fn update_profile(&self, f: impl FnOnce(&mut Profile)) {
        let mut lang_changed = None;
        {
            let mut eng = self.engine.lock().unwrap();
            let prev_lock = eng.profile.lock_base_stations;
            let prev_lang = eng.profile.language;
            f(&mut eng.profile);
            let lock_changed = eng.profile.lock_base_stations != prev_lock;
            if eng.profile.language != prev_lang {
                lang_changed = Some(eng.profile.language);
            }
            let _ = save_profile(&eng.profile);
            if lock_changed {
                eng.send_universe_lock();
            }
        }
        if let Some(lang) = lang_changed {
            self.sound.set_language(lang);
            save_language_only(lang);
        }
        self.sync_snapshot(|_| {});
    }

    pub fn set_tracking_method(&self, follow_slam: bool, no_head_tracker: bool) {
        self.update_profile(|p| {
            p.follow_slam_hmd = follow_slam;
            p.no_head_tracker = no_head_tracker;
        });
    }

    pub fn set_calibration_speed(&self, speed: CalibrationSpeed) {
        self.update_profile(|p| p.calibration_speed = speed);
    }

    pub fn set_theme_mode(&self, pref: ThemePreference) {
        self.update_profile(|p| p.theme_mode = pref);
    }

    pub fn set_ui_scale(&self, scale: f32) {
        self.update_profile(|p| p.ui_scale = scale.clamp(0.8, 2.0));
    }

    pub fn set_language(&self, lang: Lang) {
        self.update_profile(|p| p.language = lang);
    }

    pub fn is_calibrating_or_editing(&self) -> bool {
        let snap = self.snapshot.read().unwrap();
        snap.cal_state != CalibrationState::None
    }

    pub fn tick_vr(&self, vr: &OpenVrSession) {
        let now = self.started_at.elapsed().as_secs_f64();
        let devices = vr.collect_devices();
        let poses = vr.standing_device_poses();

        let (hmd_serial, hmd_system) = devices
            .iter()
            .find(|d| d.id == HMD_INDEX)
            .map(|d| (Some(d.serial.clone()), Some(d.tracking_system.clone())))
            .unwrap_or((None, None));

        let (tracker_connected, tracker_serial_live, markers) = {
            let mut eng = self.engine.lock().unwrap();
            eng.tick(now, vr, &self.sound);
            let tracker = devices
                .iter()
                .find(|d| !eng.profile.tracker_serial.is_empty() && d.serial == eng.profile.tracker_serial);
            let markers = build_preview_markers(&devices, &poses, &eng.profile.tracker_serial);
            (
                tracker.is_some(),
                tracker.map(|d| d.serial.clone()),
                markers,
            )
        };

        self.sync_snapshot(|s| {
            s.vr_running = true;
            s.hmd_serial = hmd_serial;
            s.hmd_system = hmd_system;
            s.tracker_connected = tracker_connected;
            s.tracker_serial_live = tracker_serial_live;
            s.preview_markers = markers;
        });
    }

    fn sync_snapshot(&self, extra: impl FnOnce(&mut UiSnapshot)) {
        let eng = self.engine.lock().unwrap();
        let mut snap = self.snapshot.write().unwrap();
        snap.driver_connected = eng.driver_connected();
        snap.profile = eng.profile.clone();
        snap.cal_state = eng.state;
        snap.cal_enabled = eng.enabled;
        snap.last_calibration_ok = eng.last_calibration_ok;
        snap.driver_status = eng.driver_status;
        snap.open_house = eng.open_house;
        snap.sequence_step = eng.sequence_step;
        snap.sequence_steps = eng.sequence_steps.max(1);
        snap.progress_fraction = eng.progress_fraction;
        snap.status_message = eng.status_message.clone();
        snap.wizard_open = eng.wizard_open;
        snap.language = eng.profile.language;
        snap.ui_scale = eng.profile.ui_scale;
        snap.theme_mode = eng.profile.theme_mode;
        extra(&mut snap);
        drop(snap);
        drop(eng);
        self.bump();
    }
}

fn build_preview_markers(
    devices: &[VrDeviceInfo],
    poses: &[TrackedPose],
    head_tracker_serial: &str,
) -> Vec<PreviewMarker> {
    let mut out = Vec::new();
    for dev in devices {
        let Some(pose) = poses.get(dev.id as usize) else {
            continue;
        };
        if !pose.valid {
            continue;
        }
        let m = pose.matrix;
        let pos = [m[0][3], m[1][3], m[2][3]];
        let fwd = [-m[0][2], -m[1][2], -m[2][2]];
        match dev.class {
            DeviceClass::Hmd => out.push(PreviewMarker {
                pos,
                fwd,
                label: "HMD".into(),
                kind: PreviewKind::Hmd,
            }),
            DeviceClass::Controller => {
                let label = match dev.role {
                    ControllerRole::LeftHand => "Left controller",
                    ControllerRole::RightHand => "Right controller",
                    _ => "Controller",
                };
                out.push(PreviewMarker {
                    pos,
                    fwd,
                    label: label.into(),
                    kind: PreviewKind::Controller,
                });
            }
            DeviceClass::GenericTracker => {
                let label = if !head_tracker_serial.is_empty() && dev.serial == head_tracker_serial {
                    "Head tracker".to_string()
                } else if let Some(role) = tracker_role_name(&dev.controller_type) {
                    role.to_string()
                } else if dev.serial.len() >= 4 {
                    format!("Tracker {}", &dev.serial[dev.serial.len() - 4..])
                } else {
                    "Tracker".to_string()
                };
                out.push(PreviewMarker {
                    pos,
                    fwd,
                    label,
                    kind: PreviewKind::Tracker,
                });
            }
            _ => {}
        }
    }
    out
}

fn tracker_role_name(ct: &str) -> Option<&'static str> {
    Some(match ct {
        "vive_tracker_waist" => "Waist",
        "vive_tracker_chest" => "Chest",
        "vive_tracker_left_foot" => "Left foot",
        "vive_tracker_right_foot" => "Right foot",
        "vive_tracker_left_knee" => "Left knee",
        "vive_tracker_right_knee" => "Right knee",
        "vive_tracker_left_elbow" => "Left elbow",
        "vive_tracker_right_elbow" => "Right elbow",
        "vive_tracker_left_shoulder" => "Left shoulder",
        "vive_tracker_right_shoulder" => "Right shoulder",
        "vive_tracker_left_wrist" => "Left wrist",
        "vive_tracker_right_wrist" => "Right wrist",
        "vive_tracker_left_ankle" => "Left ankle",
        "vive_tracker_right_ankle" => "Right ankle",
        "vive_tracker_handed" => "Hand tracker",
        "vive_tracker_camera" => "Camera",
        "vive_tracker_keyboard" => "Keyboard",
        _ => return None,
    })
}
