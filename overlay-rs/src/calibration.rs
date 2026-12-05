// SPDX-License-Identifier: AGPL-3.0-only
// Port of src/overlay/Calibration.cpp using nalgebra.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::f64::consts::PI;

use nalgebra::{
    DMatrix, DVector, Matrix3, Matrix4, Rotation3, SMatrix, SVector, UnitQuaternion, Vector3,
    Vector4,
};

use crate::config::{Profile, load_profile, save_profile};
use crate::ipc::IpcClient;
use crate::lighthouse;
use crate::openvr_session::{
    DeviceClass, HMD_INDEX, INVALID_DEVICE, MAX_DEVICES, OpenVrSession, TrackedPose, VrDeviceInfo,
};
use crate::protocol::{
    DriverStatus, HmdQuaternion, HmdVector3d, Request, SetDeviceTransform, SetHmdTracker,
    SetOneEuro, SetSlamSync, SetUniverseLock,
};
use crate::sound::SoundPlayer;

pub const SEQUENCE_CYCLE: i32 = 8;
pub const STEP_SECONDS: f64 = 1.5;

const AXIS_VARIANCE_THRESHOLD: f64 = 0.0005;
const SCALE_SPREAD_THRESHOLD: f64 = 0.5;
const MIN_CALIBRATED_SCALE: f64 = 0.97;
const MAX_CALIBRATED_SCALE: f64 = 1.03;
const MAX_RMS_ERROR_METERS: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalibrationState {
    #[default]
    None,
    Begin,
    Detect,
    Sampling,
    Editing,
}

#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub rot: Matrix3<f64>,
    pub trans: Vector3<f64>,
}

impl Pose {
    pub fn from_matrix34(m: &[[f32; 4]; 3]) -> Self {
        let rot = Matrix3::new(
            f64::from(m[0][0]),
            f64::from(m[0][1]),
            f64::from(m[0][2]),
            f64::from(m[1][0]),
            f64::from(m[1][1]),
            f64::from(m[1][2]),
            f64::from(m[2][0]),
            f64::from(m[2][1]),
            f64::from(m[2][2]),
        );
        let trans = Vector3::new(f64::from(m[0][3]), f64::from(m[1][3]), f64::from(m[2][3]));
        Self { rot, trans }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Sample {
    pub ref_pose: Pose,
    pub target: Pose,
    pub time: f64,
}

#[derive(Debug, Clone, Copy)]
struct DSample {
    ref_axis: Vector3<f64>,
    target_axis: Vector3<f64>,
    valid: bool,
}

#[derive(Default)]
struct DetectionState {
    candidates: Vec<u32>,
    candidate_speeds: Vec<Vec<f64>>,
    hmd_speeds: Vec<f64>,
    prev_rot: Vec<Matrix3<f64>>, // [0] = HMD, [i + 1] = candidates[i]
    have_prev: bool,
    prev_time: f64,
}

impl DetectionState {
    fn clear(&mut self) {
        self.candidates.clear();
        self.candidate_speeds.clear();
        self.hmd_speeds.clear();
        self.prev_rot.clear();
        self.have_prev = false;
        self.prev_time = 0.0;
    }
}

pub struct CalibrationEngine {
    pub profile: Profile,
    pub state: CalibrationState,
    pub target_id: u32,
    pub enabled: bool,
    pub last_calibration_ok: bool,
    pub driver_status: DriverStatus,
    pub open_house: bool,
    pub sequence_start: f64,
    pub sequence_step: i32,
    pub sequence_steps: i32,
    pub progress_fraction: f32,
    pub status_message: String,
    pub wizard_open: bool,

    ipc: IpcClient,
    time_last_tick: f64,
    time_last_scan: f64,
    time_last_connect_attempt: f64,
    wanted_update_interval: f64,
    samples: Vec<Sample>,
    detection: DetectionState,
    coplanar_retries: usize,
    carried_absolute_hmd_scale: f64,
    last_good_sample_time: f64,
    last_sound_step: i32,
    lock_commit_pending: bool,
    refinement_dirty: bool,
    time_refinement_saved: f64,
    tilt_session_entry: isize,
    tilt_steps_recorded: u32,
}

impl CalibrationEngine {
    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            state: CalibrationState::None,
            target_id: INVALID_DEVICE,
            enabled: false,
            last_calibration_ok: false,
            driver_status: DriverStatus::default(),
            open_house: false,
            sequence_start: 0.0,
            sequence_step: 0,
            sequence_steps: 0,
            progress_fraction: 0.0,
            status_message: String::new(),
            wizard_open: false,
            ipc: IpcClient::new(),
            time_last_tick: 0.0,
            time_last_scan: 0.0,
            time_last_connect_attempt: -1e9,
            wanted_update_interval: 1.0,
            samples: Vec::new(),
            detection: DetectionState::default(),
            coplanar_retries: 0,
            carried_absolute_hmd_scale: 1.0,
            last_good_sample_time: 0.0,
            last_sound_step: -1,
            lock_commit_pending: false,
            refinement_dirty: false,
            time_refinement_saved: 0.0,
            tilt_session_entry: -1,
            tilt_steps_recorded: 0,
        }
    }

    pub fn try_connect_driver(&mut self) -> bool {
        if self.ipc.is_connected() {
            return true;
        }
        if self.ipc.try_connect() {
            self.send_one_euro_params();
            self.send_universe_lock();
            true
        } else {
            false
        }
    }

    pub fn driver_connected(&self) -> bool {
        self.ipc.is_connected()
    }

    pub fn sequence_step_count(&self) -> i32 {
        SEQUENCE_CYCLE * self.profile.calibration_speed.passes()
    }

    pub fn sequence_seconds(&self) -> f64 {
        f64::from(self.sequence_step_count()) * STEP_SECONDS
    }

    pub fn start_calibration(&mut self, sound: &SoundPlayer) {
        self.samples.clear();
        self.detection.clear();
        self.coplanar_retries = 0;
        self.state = CalibrationState::Begin;
        self.wanted_update_interval = 0.0;
        self.progress_fraction = 0.0;
        self.status_message.clear();
        self.last_calibration_ok = false;
        self.wizard_open = true;
        self.last_sound_step = -1;
        sound.stop();
        self.send_universe_lock();
    }

    pub fn cancel_calibration(&mut self, sound: &SoundPlayer) {
        sound.stop();
        self.detection.clear();
        self.abort_and_restore_profile();
    }

    fn abort_and_restore_profile(&mut self) {
        if self.target_id != INVALID_DEVICE && self.ipc.is_connected() {
            self.ipc.send_blocking(&Request::set_device_transform(
                SetDeviceTransform::disable(self.target_id),
            ));
        }
        self.samples.clear();
        self.coplanar_retries = 0;
        self.profile = load_profile();
        self.tilt_session_entry = -1;
        self.tilt_steps_recorded = 0;
        self.state = CalibrationState::None;
        self.wanted_update_interval = 1.0;
        self.time_last_scan = 0.0;
        self.send_universe_lock();
    }

    pub fn remove_calibration(&mut self) {
        if self.ipc.is_connected() {
            for id in 0..MAX_DEVICES as u32 {
                self.ipc
                    .send_blocking(&Request::set_device_transform(SetDeviceTransform::disable(id)));
                self.ipc.send_blocking(&Request::set_slam_sync(SetSlamSync {
                    open_vr_id: id,
                    enabled: false,
                }));
            }
            self.ipc.send_blocking(&Request::set_hmd_tracker(SetHmdTracker {
                hmd_id: HMD_INDEX,
                tracker_id: INVALID_DEVICE,
                enabled: false,
                ..Default::default()
            }));
        }
        self.profile.clear_calibration();
        self.tilt_session_entry = -1;
        self.tilt_steps_recorded = 0;
        self.enabled = false;
        let _ = save_profile(&self.profile);
    }

    pub fn send_one_euro_params(&mut self) {
        if !self.ipc.is_connected() {
            return;
        }
        self.ipc.send_blocking(&Request::set_one_euro(SetOneEuro {
            head_enabled: self.profile.head_filter_enabled,
            head: self.profile.head_filter_params,
            drift: self.profile.drift_filter_params,
            device_smoothing: self.profile.lighthouse_smoothing,
            latency_compensation: self.profile.latency_compensation,
        }));
    }

    pub fn send_universe_lock(&mut self) {
        if !self.ipc.is_connected() {
            return;
        }
        let calibrating = self.state != CalibrationState::None;
        let command = if self.lock_commit_pending && self.state == CalibrationState::None {
            1
        } else {
            0
        };
        let resp = self
            .ipc
            .send_blocking(&Request::set_universe_lock(SetUniverseLock {
                enabled: self.profile.lock_base_stations && !self.open_house,
                calibrating,
                command,
            }));
        if command == 1 && self.ipc.is_connected() {
            let _ = resp;
            self.lock_commit_pending = false;
        }
    }

    pub fn keep_calibration_spot_after_rotation_edit(&mut self, previous_rotation: [f64; 3]) {
        if !self.profile.calibration_spot_valid {
            return;
        }
        let prev_r = calibration_matrix(previous_rotation);
        let new_r = calibration_matrix(self.profile.calibrated_rotation);
        let spot = Vector3::new(
            self.profile.calibration_spot[0],
            self.profile.calibration_spot[1],
            self.profile.calibration_spot[2],
        );
        let delta = (prev_r - new_r) * spot * self.profile.calibrated_scale * 100.0;
        self.profile.calibrated_translation[0] += delta.x;
        self.profile.calibrated_translation[1] += delta.y;
        self.profile.calibrated_translation[2] += delta.z;
    }

    pub fn tick(&mut self, now: f64, vr: &OpenVrSession, sound: &SoundPlayer) {
        if now - self.time_last_tick < 0.05 {
            return;
        }
        self.time_last_tick = now;

        if !self.ipc.is_connected() && now - self.time_last_connect_attempt >= 3.0 {
            self.time_last_connect_attempt = now;
            self.try_connect_driver();
        }
        if !self.ipc.is_connected() {
            return;
        }

        // Calibration and universe fingerprinting MUST operate in RawAndUncalibrated space.
        let poses = vr.raw_device_poses();

        match self.state {
            CalibrationState::None => {
                self.wanted_update_interval = 1.0;
                if now - self.time_last_scan >= 1.0 {
                    self.time_last_scan = now;
                    self.scan_and_apply_profile(now, vr, &poses);
                }
            }
            CalibrationState::Editing => {
                self.wanted_update_interval = 0.1;
                if now - self.time_last_scan >= 0.1 {
                    self.time_last_scan = now;
                    self.scan_and_apply_profile(now, vr, &poses);
                }
            }
            CalibrationState::Begin => {
                self.tick_begin(now, vr, &poses, sound);
            }
            CalibrationState::Detect => {
                self.tick_detect(now, vr, &poses, sound);
            }
            CalibrationState::Sampling => {
                self.tick_sampling(now, vr, &poses, sound);
            }
        }
    }

    fn begin_sampling_phase(
        &mut self,
        target_id: u32,
        now: f64,
        vr: &OpenVrSession,
        sound: &SoundPlayer,
    ) {
        let hmd_serial = vr.string_property(
            HMD_INDEX,
            openvr_sys::ETrackedDeviceProperty_Prop_SerialNumber_String,
        );
        let abs_scale = if self.profile.target_model_scale > 0.0 {
            self.profile.hmd_scale / self.profile.target_model_scale
        } else {
            self.profile.hmd_scale
        };
        self.carried_absolute_hmd_scale = if self.profile.valid_profile
            && self.profile.hmd_serial == hmd_serial
            && (MIN_CALIBRATED_SCALE..=MAX_CALIBRATED_SCALE).contains(&abs_scale)
        {
            abs_scale
        } else {
            1.0
        };

        self.target_id = target_id;
        self.profile.target_tracking_system = vr.string_property(
            target_id,
            openvr_sys::ETrackedDeviceProperty_Prop_TrackingSystemName_String,
        );
        self.profile.hmd_serial = hmd_serial;
        self.profile.tracker_serial = vr.string_property(
            target_id,
            openvr_sys::ETrackedDeviceProperty_Prop_SerialNumber_String,
        );

        self.ipc
            .send_blocking(&Request::set_device_transform(SetDeviceTransform::disable(
                target_id,
            )));
        self.send_hmd_tracker_command(HMD_INDEX, INVALID_DEVICE, false, &[], &TrackPosesEmpty, None);

        self.samples.clear();
        self.coplanar_retries = 0;
        self.sequence_start = now;
        self.sequence_steps = self.sequence_step_count();
        self.sequence_step = 0;
        self.last_good_sample_time = now;
        self.state = CalibrationState::Sampling;
        self.wanted_update_interval = 0.0;
        self.progress_fraction = 0.0;
        self.status_message.clear();
        if !self.profile.disable_voice_help {
            sound.stop();
            sound.play("look_left");
            self.last_sound_step = 0;
        }
    }

    fn tick_begin(
        &mut self,
        now: f64,
        vr: &OpenVrSession,
        poses: &[TrackedPose; MAX_DEVICES],
        sound: &SoundPlayer,
    ) {
        self.send_universe_lock();
        for id in 0..MAX_DEVICES as u32 {
            self.ipc
                .send_blocking(&Request::set_device_transform(SetDeviceTransform::disable(id)));
        }
        self.send_hmd_tracker_command(HMD_INDEX, INVALID_DEVICE, false, &[], &TrackPosesEmpty, None);

        if vr.device_class(HMD_INDEX) != DeviceClass::Hmd || !poses[HMD_INDEX as usize].valid {
            self.status_message = "No tracking HMD found, aborting calibration!".into();
            self.last_calibration_ok = false;
            self.abort_and_restore_profile();
            return;
        }

        let hmd_sys = vr.string_property(
            HMD_INDEX,
            openvr_sys::ETrackedDeviceProperty_Prop_TrackingSystemName_String,
        );

        self.detection.clear();
        for id in 0..MAX_DEVICES as u32 {
            let cls = vr.device_class(id);
            let usable = cls == DeviceClass::GenericTracker
                || (self.profile.no_head_tracker && cls == DeviceClass::Controller);
            if !usable || !poses[id as usize].valid {
                continue;
            }
            let sys_name = vr.string_property(
                id,
                openvr_sys::ETrackedDeviceProperty_Prop_TrackingSystemName_String,
            );
            if !self.profile.allow_same_space_calibration && sys_name == hmd_sys {
                continue;
            }
            self.detection.candidates.push(id);
        }

        if self.detection.candidates.is_empty() {
            self.status_message = if self.profile.allow_same_space_calibration {
                if self.profile.no_head_tracker {
                    "No tracker or controller detected, aborting! Turn on the device you want to hold against your head."
                } else {
                    "No trackers detected, aborting! Turn on the tracker you want to mount on your head."
                }
            } else if self.profile.no_head_tracker {
                "No tracker or controller from a different tracking system detected, aborting! Turn on the device you want to hold against your head."
            } else {
                "No trackers from a different tracking system detected, aborting!"
            }
            .into();
            self.last_calibration_ok = false;
            self.abort_and_restore_profile();
            return;
        }

        if self.detection.candidates.len() == 1 {
            let target_id = self.detection.candidates[0];
            self.detection.clear();
            self.begin_sampling_phase(target_id, now, vr, sound);
            return;
        }

        self.detection
            .candidate_speeds
            .resize(self.detection.candidates.len(), Vec::new());
        self.state = CalibrationState::Detect;
        self.wanted_update_interval = 0.0;
        self.progress_fraction = 0.0;
        self.status_message = "Move your head around".into();
    }

    fn tick_detect(
        &mut self,
        now: f64,
        vr: &OpenVrSession,
        poses: &[TrackedPose; MAX_DEVICES],
        sound: &SoundPlayer,
    ) {
        if !poses[HMD_INDEX as usize].valid {
            return;
        }
        let hmd_rot = Pose::from_matrix34(&poses[HMD_INDEX as usize].matrix).rot;
        let mut cur_rot = Vec::with_capacity(self.detection.candidates.len());
        for &cid in &self.detection.candidates {
            cur_rot.push(Pose::from_matrix34(&poses[cid as usize].matrix).rot);
        }

        let dt = now - self.detection.prev_time;
        if self.detection.have_prev && dt > 1e-4 {
            self.detection
                .hmd_speeds
                .push(angular_speed_between(&hmd_rot, &self.detection.prev_rot[0], dt));
            for (i, rot) in cur_rot.iter().enumerate() {
                let spd = angular_speed_between(rot, &self.detection.prev_rot[i + 1], dt);
                self.detection.candidate_speeds[i].push(spd);
            }
            self.progress_fraction = (self.detection.hmd_speeds.len() as f32 / 40.0).clamp(0.0, 1.0);
        }

        self.detection.prev_rot.clear();
        self.detection.prev_rot.push(hmd_rot);
        self.detection.prev_rot.extend_from_slice(&cur_rot);
        self.detection.prev_time = now;
        self.detection.have_prev = true;

        if self.detection.hmd_speeds.len() < 40 {
            return;
        }

        let hmd_peak = self
            .detection
            .hmd_speeds
            .iter()
            .copied()
            .fold(0.0f64, f64::max);
        if hmd_peak < 0.5 {
            self.detection.clear();
            self.status_message =
                "Didn't detect enough head movement, aborting! Try again and move your head more."
                    .into();
            self.last_calibration_ok = false;
            self.abort_and_restore_profile();
            return;
        }

        let mut best_corr = -2.0f64;
        let mut second_corr = -2.0f64;
        let mut best_idx: Option<usize> = None;
        for (i, speeds) in self.detection.candidate_speeds.iter().enumerate() {
            let corr = pearson_correlation(&self.detection.hmd_speeds, speeds);
            if corr > best_corr {
                second_corr = best_corr;
                best_corr = corr;
                best_idx = Some(i);
            } else if corr > second_corr {
                second_corr = corr;
            }
        }

        let Some(idx) = best_idx else {
            self.detection.clear();
            self.status_message =
                "Couldn't clearly identify the headset tracker, aborting!".into();
            self.last_calibration_ok = false;
            self.abort_and_restore_profile();
            return;
        };
        if best_corr < 0.7 || (best_corr - second_corr) < 0.1 {
            self.detection.clear();
            self.status_message = "Couldn't clearly identify the headset tracker, aborting! Make sure only the headset tracker moves with your head, then try again.".into();
            self.last_calibration_ok = false;
            self.abort_and_restore_profile();
            return;
        }

        let target_id = self.detection.candidates[idx];
        self.detection.clear();
        self.begin_sampling_phase(target_id, now, vr, sound);
    }

    fn tick_sampling(
        &mut self,
        now: f64,
        vr: &OpenVrSession,
        poses: &[TrackedPose; MAX_DEVICES],
        sound: &SoundPlayer,
    ) {
        let hmd = poses[HMD_INDEX as usize];
        let tgt = poses
            .get(self.target_id as usize)
            .copied()
            .unwrap_or_default();

        let total_sec = self.sequence_seconds();
        let elapsed = (now - self.sequence_start).max(0.0);
        let max_step = (self.sequence_steps - 1).max(0);
        let step = ((elapsed / STEP_SECONDS) as i32).clamp(0, max_step);
        self.sequence_step = step;
        self.progress_fraction = (elapsed / total_sec).clamp(0.0, 1.0) as f32;

        if !self.profile.disable_voice_help && step != self.last_sound_step {
            self.last_sound_step = step;
            let cues = [
                "look_left",
                "look_center",
                "look_right",
                "look_center",
                "look_up",
                "look_center",
                "look_down",
                "look_center",
            ];
            sound.stop();
            sound.play(cues[(step as usize) % cues.len()]);
        }

        if hmd.tracking_ok && tgt.tracking_ok {
            self.samples.push(Sample {
                ref_pose: Pose::from_matrix34(&hmd.matrix),
                target: Pose::from_matrix34(&tgt.matrix),
                time: now,
            });
            self.last_good_sample_time = now;
            self.status_message = format!("Collecting samples ({})...", self.samples.len());
        } else {
            if now - self.last_good_sample_time > 1.0 {
                let problem = if !hmd.tracking_ok {
                    "The headset is not tracking"
                } else {
                    "The device on your head is not tracking (sensors covered?)"
                };
                self.status_message =
                    format!("{problem} for more than a second, aborting calibration!");
                self.last_calibration_ok = false;
                sound.stop();
                self.abort_and_restore_profile();
            }
            return;
        }

        if elapsed < total_sec {
            return;
        }

        if self.samples.len() < 40 {
            sound.stop();
            self.status_message = "Not enough samples collected. Please try again.".into();
            self.last_calibration_ok = false;
            self.abort_and_restore_profile();
            return;
        }

        let axis_var = second_axis_variance(&self.samples);
        if axis_var < AXIS_VARIANCE_THRESHOLD {
            self.coplanar_retries += 1;
            if self.coplanar_retries >= 10 {
                sound.stop();
                self.status_message =
                    "Not enough rotation variety after several attempts, aborting calibration!"
                        .into();
                self.last_calibration_ok = false;
                self.abort_and_restore_profile();
                return;
            }
            let drop_n = self.samples.len() / 4;
            self.samples.drain(0..drop_n);
            self.status_message =
                "Head movement is too uniform — tilt and turn your head in more directions!"
                    .into();
            return;
        }
        self.coplanar_retries = 0;
        sound.stop();

        let target_model = vr.string_property(
            self.target_id,
            openvr_sys::ETrackedDeviceProperty_Prop_ModelNumber_String,
        );
        let devices = vr.collect_devices();
        let current_fp = lighthouse_fingerprint(
            self.target_id,
            &self.profile.target_tracking_system,
            &devices,
            poses,
            vr,
        );

        let mut work_samples = std::mem::take(&mut self.samples);
        let (tau_rot, tau_pos) = estimate_time_offsets(&work_samples);
        if tau_rot != 0.0 || tau_pos != 0.0 {
            let (omega, velocity) = target_rates(&work_samples);
            work_samples = shift_targets(&work_samples, &omega, &velocity, tau_rot, tau_pos);
        }

        let Some(mut euler_deg) = calibrate_rotation_euler(&work_samples) else {
            self.status_message =
                "Calibration quality is too low, move your head in more directions and try again."
                    .into();
            self.last_calibration_ok = false;
            self.abort_and_restore_profile();
            return;
        };
        let mut cal_rot = calibration_matrix(euler_deg);

        let cal_scale = 1.0f64;
        self.profile.calibrated_scale = cal_scale;
        let mut model_scale = get_lighthouse_model_scale(&target_model);
        if model_scale <= 0.0 {
            model_scale = 1.0;
        }
        self.profile.target_model_scale = model_scale;

        if let Some(fitted_hmd_scale) = estimate_hmd_space_scale(&work_samples, &cal_rot) {
            self.profile.hmd_scale = fitted_hmd_scale;
        } else {
            self.profile.hmd_scale = self.carried_absolute_hmd_scale * model_scale;
        }

        for s in &mut work_samples {
            s.ref_pose.trans /= self.profile.hmd_scale;
        }

        if self.profile.no_head_tracker {
            cal_rot = levelled_rotation(
                &self.profile,
                &current_fp,
                &work_samples,
                &cal_rot,
            );
            euler_deg = euler_from_matrix(&cal_rot);
            cal_rot = calibration_matrix(euler_deg);
        }

        let Some(trans_m) = solve_translation(&work_samples, &cal_rot, cal_scale) else {
            self.status_message = "Failed to solve translation, please try again.".into();
            self.last_calibration_ok = false;
            self.abort_and_restore_profile();
            return;
        };
        let trans_cm = trans_m * 100.0;

        let hmd_to_target = compute_ref_to_target_offset(&work_samples, &cal_rot, &trans_m, cal_scale);
        let rms_error = retargeting_error_rms(&work_samples, &hmd_to_target, &cal_rot, &trans_m, cal_scale);
        if rms_error > MAX_RMS_ERROR_METERS {
            self.status_message = format!(
                "Calibration quality is too low (RMS {:.1} mm), aborting! Try again moving smoothly.",
                rms_error * 1000.0
            );
            self.last_calibration_ok = false;
            self.abort_and_restore_profile();
            return;
        }

        self.profile.calibrated_rotation = euler_deg;
        self.profile.calibrated_translation = [trans_cm.x, trans_cm.y, trans_cm.z];

        apply_relative_offset(&mut self.profile, &work_samples, &cal_rot, &trans_m, cal_scale);

        self.profile.calibration_latency_valid = tau_rot != 0.0;
        self.profile.calibration_latency_rot = tau_rot;
        self.profile.calibration_latency_pos = if tau_pos != 0.0 { tau_pos } else { tau_rot };

        let mut spot = Vector3::<f64>::zeros();
        for s in &work_samples {
            spot += s.target.trans;
        }
        spot /= work_samples.len() as f64;
        self.profile.calibration_spot = [spot.x, spot.y, spot.z];
        self.profile.calibration_spot_valid = true;
        self.profile.calibrated_no_tracker = self.profile.no_head_tracker;

        let prev_auto_apply = self.profile.chaperone.auto_apply;
        if let Some(chap) = vr.load_chaperone(prev_auto_apply) {
            self.profile.chaperone = chap;
        }

        self.profile.valid_profile = true;
        self.last_calibration_ok = true;
        self.state = CalibrationState::None;
        self.wanted_update_interval = 1.0;
        self.status_message = format!("RMS {:.1} mm", rms_error * 1000.0);
        let _ = save_profile(&self.profile);

        if !self.profile.disable_voice_help {
            sound.play("next");
        }
        self.lock_commit_pending = true;
        self.send_universe_lock();
        self.scan_and_apply_profile(now, vr, poses);
        lighthouse::note("calibration completed and saved");
    }

    pub fn scan_and_apply_profile(
        &mut self,
        now: f64,
        vr: &OpenVrSession,
        raw_poses: &[TrackedPose; MAX_DEVICES],
    ) {
        if !self.ipc.is_connected() {
            self.enabled = false;
            return;
        }

        self.enabled = self.profile.valid_profile;
        let devices = vr.collect_devices();

        if self.enabled {
            self.target_id = devices
                .iter()
                .find(|d| {
                    !self.profile.tracker_serial.is_empty()
                        && d.serial == self.profile.tracker_serial
                })
                .map(|d| d.id)
                .unwrap_or(INVALID_DEVICE);
        } else {
            self.target_id = INVALID_DEVICE;
        }

        let target_is_generic = self.target_id == INVALID_DEVICE
            || devices
                .iter()
                .any(|d| d.id == self.target_id && d.class == DeviceClass::GenericTracker);
        let head_tracker_profile = !self.profile.calibrated_no_tracker && target_is_generic;
        let override_active = self.enabled
            && self.profile.valid_relative_offset
            && self.target_id != INVALID_DEVICE
            && !self.profile.no_head_tracker
            && head_tracker_profile;
        let no_tracker_follow = self.enabled
            && self.profile.valid_profile
            && self.profile.follow_slam_hmd
            && self.profile.no_head_tracker;

        // Follow mode: send the HMD command first so the driver is already in follow mode when
        // the head tracker gets its transform. Otherwise transforms first, HMD command last.
        let mut hmd_command_sent = false;
        if override_active && self.profile.follow_slam_hmd {
            self.send_hmd_tracker_command(
                HMD_INDEX,
                self.target_id,
                true,
                &devices,
                raw_poses,
                Some(vr),
            );
            hmd_command_sent = true;
        } else if no_tracker_follow {
            self.send_hmd_tracker_command(
                HMD_INDEX,
                INVALID_DEVICE,
                true,
                &devices,
                raw_poses,
                Some(vr),
            );
            hmd_command_sent = true;
        }

        let cal_rot = vr_rotation_quat(self.profile.calibrated_rotation);
        let cal_trans = vr_translation_vec(self.profile.calibrated_translation);
        let base_model_scale = if self.profile.target_model_scale > 0.0 {
            self.profile.target_model_scale
        } else {
            1.0
        };

        for dev in &devices {
            let mut apply_calibration = false;
            if self.enabled
                && dev.id != HMD_INDEX
                && !self.profile.target_tracking_system.is_empty()
                && dev.tracking_system == self.profile.target_tracking_system
            {
                let is_head_tracker = head_tracker_profile
                    && dev.class == DeviceClass::GenericTracker
                    && dev.id == self.target_id;
                apply_calibration = !is_head_tracker || self.profile.follow_slam_hmd;
            }

            if apply_calibration {
                let known = get_lighthouse_model_scale(&dev.model);
                let device_scale = self.profile.calibrated_scale
                    * (if known > 0.0 { known } else { base_model_scale })
                    / base_model_scale;
                self.ipc.send_blocking(&Request::set_device_transform(
                    SetDeviceTransform::full(dev.id, true, cal_trans, cal_rot, device_scale),
                ));
            } else {
                self.ipc.send_blocking(&Request::set_device_transform(
                    SetDeviceTransform::disable(dev.id),
                ));
            }
        }

        for dev in &devices {
            if dev.id == HMD_INDEX || dev.class == DeviceClass::TrackingReference {
                continue;
            }
            let sync = override_active
                && self.profile.continuous_sync
                && !self.profile.follow_slam_hmd
                && !self.profile.target_tracking_system.is_empty()
                && dev.tracking_system != self.profile.target_tracking_system;
            self.ipc.send_blocking(&Request::set_slam_sync(SetSlamSync {
                open_vr_id: dev.id,
                enabled: sync,
            }));
        }

        if !hmd_command_sent {
            if override_active {
                self.send_hmd_tracker_command(
                    HMD_INDEX,
                    self.target_id,
                    true,
                    &devices,
                    raw_poses,
                    Some(vr),
                );
            } else {
                self.send_hmd_tracker_command(
                    HMD_INDEX,
                    INVALID_DEVICE,
                    false,
                    &devices,
                    raw_poses,
                    Some(vr),
                );
            }
        }

        self.send_one_euro_params();
        self.send_universe_lock();

        if let Some(st) = self.ipc.send_blocking(&Request::get_status()).driver_status() {
            self.driver_status = st;
            self.record_tilt(&st, &devices, raw_poses, vr);
            if st.refinement_valid
                && self.enabled
                && self.profile.valid_profile
                && st.refinement_solves >= 1
            {
                let differs = |a: f64, b: f64| (a - b).abs() > 1e-12;
                let changed = differs(st.offset_rotation.w, self.profile.relative_rotation.w)
                    || differs(st.offset_rotation.x, self.profile.relative_rotation.x)
                    || differs(st.offset_rotation.y, self.profile.relative_rotation.y)
                    || differs(st.offset_rotation.z, self.profile.relative_rotation.z)
                    || differs(
                        st.offset_translation.v[0],
                        self.profile.relative_translation.v[0],
                    )
                    || differs(
                        st.offset_translation.v[1],
                        self.profile.relative_translation.v[1],
                    )
                    || differs(
                        st.offset_translation.v[2],
                        self.profile.relative_translation.v[2],
                    )
                    || differs(st.hmd_scale, self.profile.hmd_scale);
                if changed {
                    self.profile.relative_rotation = st.offset_rotation;
                    self.profile.relative_translation = st.offset_translation;
                    self.profile.hmd_scale = st.hmd_scale;
                    self.refinement_dirty = true;
                }
                if st.refinement_translation_solves >= 1 && !self.profile.mount_refined {
                    self.profile.mount_refined = true;
                    self.refinement_dirty = true;
                }
            }
            if self.refinement_dirty
                && self.profile.valid_profile
                && now - self.time_refinement_saved > 30.0
            {
                let _ = save_profile(&self.profile);
                self.refinement_dirty = false;
                self.time_refinement_saved = now;
            }
        }

        if self.enabled && self.profile.chaperone.valid && self.profile.chaperone.auto_apply {
            let saved_quads = self.profile.chaperone.geometry.len() / 12;
            if saved_quads > 0
                && let Some(live_quads) = vr.live_chaperone_quad_count()
                && live_quads != saved_quads
            {
                vr.apply_chaperone(&self.profile.chaperone);
            }
        }
    }

    fn send_hmd_tracker_command<P: PoseLookup>(
        &mut self,
        hmd_id: u32,
        tracker_id: u32,
        enabled: bool,
        devices: &[VrDeviceInfo],
        raw_poses: &P,
        vr: Option<&OpenVrSession>,
    ) {
        let mut tilt_seed = HmdVector3d::default();
        let tilt_seed_valid = enabled
            && vr
                .and_then(|v| raw_poses.as_slice().map(|p| (v, p)))
                .map(|(v, poses)| {
                    let fp = lighthouse_fingerprint(
                        self.target_id,
                        &self.profile.target_tracking_system,
                        devices,
                        poses,
                        v,
                    );
                    compute_tilt_seed(&self.profile, &fp, &mut tilt_seed)
                })
                .unwrap_or(false);

        let stay_aligned = enabled
            && self.profile.stay_aligned
            && self.profile.follow_slam_hmd
            && self.profile.no_head_tracker
            && self.state == CalibrationState::None;
        let stay_hip_id = if stay_aligned {
            find_body_tracker(devices)
        } else {
            INVALID_DEVICE
        };

        self.ipc.send_blocking(&Request::set_hmd_tracker(SetHmdTracker {
            hmd_id,
            tracker_id,
            enabled,
            slam_fallback: self.profile.fallback_to_slam,
            enable_angular_velocity: self.profile.enable_angular_velocity,
            prediction_time: self.profile.prediction_time,
            offset_rotation: self.profile.relative_rotation,
            offset_translation: self.profile.relative_translation,
            calibration_rotation: vr_rotation_quat(self.profile.calibrated_rotation),
            calibration_translation: vr_translation_vec(self.profile.calibrated_translation),
            calibration_scale: self.profile.calibrated_scale,
            hmd_scale: self.profile.hmd_scale,
            follow_slam_hmd: self.profile.follow_slam_hmd,
            hide_head_tracker: self.profile.hide_head_tracker
                && self.state == CalibrationState::None,
            tilt_seed_valid,
            tilt_seed,
            stay_aligned,
            stay_hip_id,
            calibration_latency_valid: self.profile.calibration_latency_valid,
            calibration_latency_rot: self.profile.calibration_latency_rot,
            calibration_latency_pos: self.profile.calibration_latency_pos,
        }));
    }

    fn record_tilt(
        &mut self,
        st: &DriverStatus,
        devices: &[VrDeviceInfo],
        raw_poses: &[TrackedPose; MAX_DEVICES],
        vr: &OpenVrSession,
    ) {
        if st.tilt_steps < self.tilt_steps_recorded {
            self.tilt_steps_recorded = 0;
            self.tilt_session_entry = -1;
        }
        if !st.slam_up_valid
            || st.tilt_steps <= self.tilt_steps_recorded
            || !self.enabled
            || !self.profile.valid_profile
            || !self.profile.follow_slam_hmd
            || self.profile.no_head_tracker
        {
            return;
        }
        let g = Vector3::new(
            st.slam_up_in_lighthouse.v[0],
            st.slam_up_in_lighthouse.v[1],
            st.slam_up_in_lighthouse.v[2],
        );
        if !(g.norm() > 0.5) {
            return;
        }
        let g = g.normalize();
        let entry = [g.x, g.y, g.z];

        let fp = lighthouse_fingerprint(
            self.target_id,
            &self.profile.target_tracking_system,
            devices,
            raw_poses,
            vr,
        );
        if !self.profile.tilt_fingerprint.is_empty()
            && !fingerprints_match(&self.profile.tilt_fingerprint, &fp)
        {
            self.profile.tilt_history.clear();
            self.tilt_session_entry = -1;
            lighthouse::note("Lighthouse setup changed, stored world tilt history cleared");
        }

        if self.tilt_session_entry < 0
            || (self.tilt_session_entry as usize) >= self.profile.tilt_history.len()
        {
            self.profile.tilt_history.push(entry);
            if self.profile.tilt_history.len() > 10 {
                self.profile.tilt_history.remove(0);
            }
            self.tilt_session_entry = self.profile.tilt_history.len() as isize - 1;
        } else {
            self.profile.tilt_history[self.tilt_session_entry as usize] = entry;
        }

        self.profile.tilt_fingerprint = fp;
        self.tilt_steps_recorded = st.tilt_steps;
        self.refinement_dirty = true;
    }
}

trait PoseLookup {
    fn as_slice(&self) -> Option<&[TrackedPose; MAX_DEVICES]>;
}

struct TrackPosesEmpty;

impl PoseLookup for TrackPosesEmpty {
    fn as_slice(&self) -> Option<&[TrackedPose; MAX_DEVICES]> {
        None
    }
}

impl PoseLookup for [TrackedPose; MAX_DEVICES] {
    fn as_slice(&self) -> Option<&[TrackedPose; MAX_DEVICES]> {
        Some(self)
    }
}

fn find_body_tracker(devices: &[VrDeviceInfo]) -> u32 {
    let mut chest = INVALID_DEVICE;
    for dev in devices {
        if dev.class != DeviceClass::GenericTracker {
            continue;
        }
        if dev.controller_type == "vive_tracker_waist" {
            return dev.id;
        }
        if dev.controller_type == "vive_tracker_chest" && chest == INVALID_DEVICE {
            chest = dev.id;
        }
    }
    chest
}

pub fn get_lighthouse_model_scale(model: &str) -> f64 {
    let lower = model.to_ascii_lowercase();
    if lower.contains("tundra tracker") {
        0.9969
    } else if lower.contains("vive tracker 3.0 mv") {
        1.0034
    } else if lower.contains("vive tracker mv") {
        1.00585
    } else {
        0.0
    }
}

pub fn calibration_matrix(rot_deg: [f64; 3]) -> Matrix3<f64> {
    let roll = rot_deg[0].to_radians();
    let yaw = rot_deg[1].to_radians();
    let pitch = rot_deg[2].to_radians();
    let rz = Rotation3::from_axis_angle(&Vector3::z_axis(), roll);
    let ry = Rotation3::from_axis_angle(&Vector3::y_axis(), yaw);
    let rx = Rotation3::from_axis_angle(&Vector3::x_axis(), pitch);
    *(rz * ry * rx).matrix()
}

pub fn euler_from_matrix(rot: &Matrix3<f64>) -> [f64; 3] {
    let (pitch, yaw, roll) = Rotation3::from_matrix_unchecked(*rot).euler_angles();
    [roll.to_degrees(), yaw.to_degrees(), pitch.to_degrees()]
}

pub fn vr_rotation_quat(rot_deg: [f64; 3]) -> HmdQuaternion {
    let mat = calibration_matrix(rot_deg);
    let q = UnitQuaternion::from_matrix(&mat);
    HmdQuaternion {
        w: q.w,
        x: q.i,
        y: q.j,
        z: q.k,
    }
}

pub fn vr_translation_vec(trans_cm: [f64; 3]) -> HmdVector3d {
    HmdVector3d {
        v: [
            trans_cm[0] / 100.0,
            trans_cm[1] / 100.0,
            trans_cm[2] / 100.0,
        ],
    }
}

fn rotation_vector(rot: &Matrix3<f64>) -> Vector3<f64> {
    UnitQuaternion::from_matrix(rot).scaled_axis()
}

fn exp_rotation(v: &Vector3<f64>) -> Matrix3<f64> {
    *UnitQuaternion::from_scaled_axis(*v)
        .to_rotation_matrix()
        .matrix()
}

fn angle_from_rot(rot: &Matrix3<f64>) -> f64 {
    let trace = ((rot.trace() - 1.0) * 0.5).clamp(-1.0, 1.0);
    trace.acos()
}

fn angular_speed_between(cur: &Matrix3<f64>, prev: &Matrix3<f64>, dt: f64) -> f64 {
    let d = cur * prev.transpose();
    angle_from_rot(&d) / dt.max(1e-4)
}

fn pearson_correlation(a: &[f64], b: &[f64]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let n = a.len() as f64;
    let mean_a = a.iter().sum::<f64>() / n;
    let mean_b = b.iter().sum::<f64>() / n;
    let mut cov = 0.0;
    let mut var_a = 0.0;
    let mut var_b = 0.0;
    for (&xa, &xb) in a.iter().zip(b.iter()) {
        let da = xa - mean_a;
        let db = xb - mean_b;
        cov += da * db;
        var_a += da * da;
        var_b += db * db;
    }
    if var_a < 1e-9 || var_b < 1e-9 {
        0.0
    } else {
        cov / (var_a * var_b).sqrt()
    }
}

fn delta_rotation_sample(s1: &Sample, s2: &Sample) -> DSample {
    let dref = s1.ref_pose.rot * s2.ref_pose.rot.transpose();
    let dtarget = s1.target.rot * s2.target.rot.transpose();
    let ref_axis = rotation_vector(&dref);
    let target_axis = rotation_vector(&dtarget);
    let ref_a = angle_from_rot(&dref);
    let target_a = angle_from_rot(&dtarget);
    // Reject pairs too close to 0 (noisy axis) or too close to pi (shortest-arc sign flip).
    let valid = ref_a > 0.4
        && target_a > 0.4
        && ref_a < 2.9
        && target_a < 2.9
        && ref_axis.norm() > 0.01
        && target_axis.norm() > 0.01;
    DSample {
        ref_axis,
        target_axis,
        valid,
    }
}

fn rotation_pairs(samples: &[Sample]) -> Vec<DSample> {
    let mut deltas = Vec::new();
    for i in 0..samples.len() {
        for j in 0..i {
            let d = delta_rotation_sample(&samples[i], &samples[j]);
            if d.valid {
                deltas.push(d);
            }
        }
    }
    deltas
}

fn rotation_fit(samples: &[Sample]) -> Option<(Matrix3<f64>, f64)> {
    let deltas = rotation_pairs(samples);
    if deltas.len() < 10 {
        return None;
    }
    let mut cross_cv = Matrix3::<f64>::zeros();
    for d in &deltas {
        cross_cv += d.ref_axis * d.target_axis.transpose();
    }
    let svd = cross_cv.svd(true, true);
    let u = svd.u?;
    let v_t = svd.v_t?;
    let mut eye = Matrix3::identity();
    if (u * v_t).determinant() < 0.0 {
        eye[(2, 2)] = -1.0;
    }
    let rot = u * eye * v_t;

    let mut sum = 0.0;
    for d in &deltas {
        sum += (d.ref_axis - rot * d.target_axis).norm_squared();
    }
    Some((rot, sum / deltas.len() as f64))
}

fn calibrate_rotation_euler(samples: &[Sample]) -> Option<[f64; 3]> {
    let (rot, _) = rotation_fit(samples)?;
    Some(euler_from_matrix(&rot))
}

fn solve_translation(samples: &[Sample], rotation: &Matrix3<f64>, scale: f64) -> Option<Vector3<f64>> {
    if samples.len() < 2 {
        return None;
    }
    let mut ata = Matrix3::<f64>::zeros();
    let mut atb = Vector3::<f64>::zeros();
    for i in 0..samples.len() {
        let si_t_rot = rotation * samples[i].target.rot;
        let si_t_pos = scale * (rotation * samples[i].target.trans);
        let qai = samples[i].ref_pose.rot.transpose();
        let qbi = si_t_rot.transpose();
        let di = samples[i].ref_pose.trans - si_t_pos;

        for j in 0..i {
            let sj_t_rot = rotation * samples[j].target.rot;
            let sj_t_pos = scale * (rotation * samples[j].target.trans);
            let qaj = samples[j].ref_pose.rot.transpose();
            let qbj = sj_t_rot.transpose();
            let dj = samples[j].ref_pose.trans - sj_t_pos;

            let dqa = qaj - qai;
            let ca = qaj * dj - qai * di;
            let dqb = qbj - qbi;
            let cb = qbj * dj - qbi * di;
            ata += dqa.transpose() * dqa + dqb.transpose() * dqb;
            atb += dqa.transpose() * ca + dqb.transpose() * cb;
        }
    }
    ata.svd(true, true).solve(&atb, 1e-9).ok()
}

fn translation_fit_residual(samples: &[Sample], rotation: &Matrix3<f64>) -> f64 {
    let mut ata = Matrix3::<f64>::zeros();
    let mut atb = Vector3::<f64>::zeros();
    for i in 0..samples.len() {
        let qai = samples[i].ref_pose.rot.transpose();
        let qbi = (rotation * samples[i].target.rot).transpose();
        let di = samples[i].ref_pose.trans - rotation * samples[i].target.trans;
        for j in 0..i {
            let qaj = samples[j].ref_pose.rot.transpose();
            let qbj = (rotation * samples[j].target.rot).transpose();
            let dj = samples[j].ref_pose.trans - rotation * samples[j].target.trans;
            let dqa = qaj - qai;
            let dqb = qbj - qbi;
            let ca = qaj * dj - qai * di;
            let cb = qbj * dj - qbi * di;
            ata += dqa.transpose() * dqa + dqb.transpose() * dqb;
            atb += dqa.transpose() * ca + dqb.transpose() * cb;
        }
    }
    let Some(tc) = ata.lu().solve(&atb) else {
        return f64::INFINITY;
    };

    let mut mount = Vector3::<f64>::zeros();
    for s in samples {
        let tracker_rot = rotation * s.target.rot;
        mount += tracker_rot.transpose() * (s.ref_pose.trans - (rotation * s.target.trans + tc));
    }
    mount /= samples.len() as f64;

    let mut sum = 0.0;
    for s in samples {
        let pred = rotation * s.target.trans + tc + rotation * s.target.rot * mount;
        sum += (pred - s.ref_pose.trans).norm_squared();
    }
    sum / samples.len() as f64
}

fn target_rates(samples: &[Sample]) -> (Vec<Vector3<f64>>, Vec<Vector3<f64>>) {
    let mut omega = vec![Vector3::zeros(); samples.len()];
    let mut velocity = vec![Vector3::zeros(); samples.len()];
    for i in 0..samples.len() {
        let a = i.saturating_sub(1);
        let b = (i + 1).min(samples.len().saturating_sub(1));
        let dt = samples[b].time - samples[a].time;
        if dt <= 1e-4 || dt > 0.3 {
            continue;
        }
        omega[i] = rotation_vector(&(samples[b].target.rot * samples[a].target.rot.transpose())) / dt;
        velocity[i] = (samples[b].target.trans - samples[a].target.trans) / dt;
    }
    (omega, velocity)
}

fn shift_targets(
    samples: &[Sample],
    omega: &[Vector3<f64>],
    velocity: &[Vector3<f64>],
    tau_rot: f64,
    tau_pos: f64,
) -> Vec<Sample> {
    let mut out = samples.to_vec();
    for (i, s) in out.iter_mut().enumerate() {
        s.target.rot = exp_rotation(&(omega[i] * tau_rot)) * s.target.rot;
        s.target.trans += velocity[i] * tau_pos;
    }
    out
}

fn grid_minimum(grid: &[f64], values: &[f64]) -> Option<f64> {
    if values.len() < 3 {
        return None;
    }
    let (k, _) = values
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(Ordering::Equal))?;
    if k == 0 || k + 1 >= values.len() {
        return None;
    }
    let mut best = grid[k];
    let a = values[k - 1];
    let b = values[k];
    let c = values[k + 1];
    let den = a - 2.0 * b + c;
    if den > 0.0 {
        best += 0.5 * (a - c) / den * (grid[k + 1] - grid[k]);
    }
    Some(best)
}

fn rotation_fit_with_ref_pairs(
    samples: &[Sample],
    ref_pairs: &[(usize, usize, Vector3<f64>)],
) -> Option<(Matrix3<f64>, f64)> {
    let mut deltas: Vec<(Vector3<f64>, Vector3<f64>)> = Vec::with_capacity(ref_pairs.len());
    let mut cross_cv = Matrix3::<f64>::zeros();
    for &(i, j, ref_axis) in ref_pairs {
        let dtarget = samples[i].target.rot * samples[j].target.rot.transpose();
        let target_a = angle_from_rot(&dtarget);
        if !(0.4..2.9).contains(&target_a) {
            continue;
        }
        let target_axis = rotation_vector(&dtarget);
        if target_axis.norm() <= 0.01 {
            continue;
        }
        cross_cv += ref_axis * target_axis.transpose();
        deltas.push((ref_axis, target_axis));
    }
    if deltas.len() < 10 {
        return None;
    }
    let svd = cross_cv.svd(true, true);
    let u = svd.u?;
    let v_t = svd.v_t?;
    let mut eye = Matrix3::identity();
    if (u * v_t).determinant() < 0.0 {
        eye[(2, 2)] = -1.0;
    }
    let rot = u * eye * v_t;

    let mut sum = 0.0;
    for (r_ax, t_ax) in &deltas {
        sum += (r_ax - rot * t_ax).norm_squared();
    }
    Some((rot, sum / deltas.len() as f64))
}

fn estimate_time_offsets(samples: &[Sample]) -> (f64, f64) {
    let (omega_all, velocity_all) = target_rates(samples);
    let stride = if samples.len() > 120 {
        samples.len().div_ceil(120)
    } else {
        1
    };
    let mut sub = Vec::new();
    let mut omega = Vec::new();
    let mut velocity = Vec::new();
    for i in (0..samples.len()).step_by(stride) {
        sub.push(samples[i]);
        omega.push(omega_all[i]);
        velocity.push(velocity_all[i]);
    }

    // Reference poses do not depend on tau — precompute candidate reference rotation pairs once.
    let mut ref_pairs = Vec::new();
    for i in 0..sub.len() {
        for j in 0..i {
            let dref = sub[i].ref_pose.rot * sub[j].ref_pose.rot.transpose();
            let ref_a = angle_from_rot(&dref);
            if !(0.4..2.9).contains(&ref_a) {
                continue;
            }
            let ref_axis = rotation_vector(&dref);
            if ref_axis.norm() > 0.01 {
                ref_pairs.push((i, j, ref_axis));
            }
        }
    }
    if ref_pairs.len() < 10 {
        return (0.0, 0.0);
    }

    let mut grid = Vec::with_capacity(51);
    let mut rot_residual = Vec::with_capacity(51);
    for step in 0..=50 {
        let tau = -0.05 + step as f64 * 0.004;
        let shifted = shift_targets(&sub, &omega, &velocity, tau, 0.0);
        let Some((_, r)) = rotation_fit_with_ref_pairs(&shifted, &ref_pairs) else {
            return (0.0, 0.0);
        };
        grid.push(tau);
        rot_residual.push(r);
    }

    let Some(best_rot) = grid_minimum(&grid, &rot_residual) else {
        return (0.0, 0.0);
    };
    let Some((rot_at_best, _)) = rotation_fit_with_ref_pairs(
        &shift_targets(&sub, &omega, &velocity, best_rot, 0.0),
        &ref_pairs,
    ) else {
        return (0.0, 0.0);
    };

    let mut pos_residual = Vec::with_capacity(grid.len());
    for &tau in &grid {
        let shifted = shift_targets(&sub, &omega, &velocity, best_rot, tau);
        pos_residual.push(translation_fit_residual(&shifted, &rot_at_best));
    }
    let best_pos = grid_minimum(&grid, &pos_residual).unwrap_or(0.0);
    (best_rot, best_pos)
}

fn estimate_hmd_space_scale(samples: &[Sample], rotation: &Matrix3<f64>) -> Option<f64> {
    if samples.is_empty() {
        return None;
    }
    let mut centroid = Vector3::<f64>::zeros();
    for s in samples {
        centroid += rotation * s.target.trans;
    }
    centroid /= samples.len() as f64;

    let mut spread = 0.0;
    for s in samples {
        spread += (rotation * s.target.trans - centroid).norm_squared();
    }
    spread = (spread / samples.len() as f64).sqrt();
    if spread < SCALE_SPREAD_THRESHOLD {
        return None;
    }

    let rows = samples.len() * 3;
    let mut coeff = DMatrix::<f64>::zeros(rows, 7);
    let mut rhs = DVector::<f64>::zeros(rows);
    for (i, s) in samples.iter().enumerate() {
        let rotated_pos = rotation * s.target.trans;
        let rotated_rot = rotation * s.target.rot;
        for r in 0..3 {
            coeff[(i * 3 + r, 0)] = rotated_pos[r];
            coeff[(i * 3 + r, 1 + r)] = 1.0;
            for c in 0..3 {
                coeff[(i * 3 + r, 4 + c)] = rotated_rot[(r, c)];
            }
            rhs[i * 3 + r] = s.ref_pose.trans[r];
        }
    }
    let result = coeff.svd(true, true).solve(&rhs, 1e-9).ok()?;
    let fitted = result[0];
    if (MIN_CALIBRATED_SCALE..=MAX_CALIBRATED_SCALE).contains(&fitted) {
        Some(fitted)
    } else {
        None
    }
}

fn second_axis_variance(samples: &[Sample]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut points = Vec::with_capacity(samples.len());
    let mut mean = Vector4::<f64>::zeros();
    for s in samples {
        let q = UnitQuaternion::from_matrix(&s.target.rot);
        let mut p = Vector4::new(q.w, q.i, q.j, q.k);
        if p[0] < 0.0 {
            p = -p;
        }
        mean += p;
        points.push(p);
    }
    mean /= points.len() as f64;

    let mut cov = Matrix4::<f64>::zeros();
    for p in &points {
        let d = p - mean;
        cov += d * d.transpose();
    }
    cov /= points.len() as f64;

    let mut eigs = cov.symmetric_eigenvalues().as_slice().to_vec();
    eigs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    eigs[1]
}

fn compute_ref_to_target_offset(
    samples: &[Sample],
    cal_rot: &Matrix3<f64>,
    cal_trans: &Vector3<f64>,
    cal_scale: f64,
) -> Vector3<f64> {
    let mut accum = Vector3::<f64>::zeros();
    for s in samples {
        accum += s.ref_pose.rot.transpose()
            * (cal_scale * (cal_rot * s.target.trans) + cal_trans - s.ref_pose.trans);
    }
    accum / samples.len() as f64
}

fn retargeting_error_rms(
    samples: &[Sample],
    hmd_to_target: &Vector3<f64>,
    cal_rot: &Matrix3<f64>,
    cal_trans: &Vector3<f64>,
    cal_scale: f64,
) -> f64 {
    let mut accum = 0.0;
    for s in samples {
        let diff = cal_scale * (cal_rot * s.target.trans) + cal_trans
            - (s.ref_pose.rot * hmd_to_target + s.ref_pose.trans);
        accum += diff.norm_squared();
    }
    (accum / samples.len() as f64).sqrt()
}

fn compute_average_mount_offset(
    samples: &[Sample],
    cal_rot: &Matrix3<f64>,
    cal_trans: &Vector3<f64>,
    cal_scale: f64,
) -> (UnitQuaternion<f64>, Vector3<f64>) {
    let mut quat_accum = Matrix4::<f64>::zeros();
    let mut trans_accum = Vector3::<f64>::zeros();
    for s in samples {
        let tracker_rot = cal_rot * s.target.rot;
        let tracker_trans = cal_scale * (cal_rot * s.target.trans) + cal_trans;
        let offset_rot = tracker_rot.transpose() * s.ref_pose.rot;
        let offset_trans = tracker_rot.transpose() * (s.ref_pose.trans - tracker_trans);
        let q = UnitQuaternion::from_matrix(&offset_rot);
        let v = Vector4::new(q.w, q.i, q.j, q.k);
        quat_accum += v * v.transpose();
        trans_accum += offset_trans;
    }
    let eig = quat_accum.symmetric_eigen();
    let mut best_col = 0;
    for c in 1..4 {
        if eig.eigenvalues[c] > eig.eigenvalues[best_col] {
            best_col = c;
        }
    }
    let mut avg = eig.eigenvectors.column(best_col).normalize();
    if avg[0] < 0.0 {
        avg = -avg;
    }
    let q = UnitQuaternion::new_normalize(nalgebra::Quaternion::new(
        avg[0], avg[1], avg[2], avg[3],
    ));
    (q, trans_accum / samples.len() as f64)
}

fn apply_relative_offset(
    profile: &mut Profile,
    samples: &[Sample],
    cal_rot: &Matrix3<f64>,
    cal_trans: &Vector3<f64>,
    cal_scale: f64,
) {
    if samples.is_empty() {
        return;
    }
    let (q, trans_avg) = compute_average_mount_offset(samples, cal_rot, cal_trans, cal_scale);

    if profile.mount_refined {
        let stored_q = UnitQuaternion::new_normalize(nalgebra::Quaternion::new(
            profile.relative_rotation.w,
            profile.relative_rotation.x,
            profile.relative_rotation.y,
            profile.relative_rotation.z,
        ));
        let stored_t = Vector3::new(
            profile.relative_translation.v[0],
            profile.relative_translation.v[1],
            profile.relative_translation.v[2],
        );
        let ang_deg = stored_q.angle_to(&q).to_degrees();
        let trans_m = (stored_t - trans_avg).norm();
        if ang_deg < 5.0 && trans_m < 0.03 {
            profile.valid_relative_offset = true;
            return;
        }
        profile.mount_refined = false;
    }

    profile.relative_rotation = HmdQuaternion {
        w: q.w,
        x: q.i,
        y: q.j,
        z: q.k,
    };
    profile.relative_translation = HmdVector3d {
        v: [trans_avg.x, trans_avg.y, trans_avg.z],
    };
    profile.valid_relative_offset = true;
}

fn lighthouse_fingerprint(
    target_id: u32,
    target_system: &str,
    devices: &[VrDeviceInfo],
    raw_poses: &[TrackedPose; MAX_DEVICES],
    vr: &OpenVrSession,
) -> String {
    let universe = if (target_id as usize) < MAX_DEVICES {
        vr.u64_property(
            target_id,
            openvr_sys::ETrackedDeviceProperty_Prop_CurrentUniverseId_Uint64,
        )
        .unwrap_or(0)
    } else {
        0
    };

    let mut stations: Vec<(String, Vector3<f64>)> = Vec::new();
    for dev in devices {
        if dev.class != DeviceClass::TrackingReference || dev.tracking_system != target_system {
            continue;
        }
        let pose = raw_poses[dev.id as usize];
        if !pose.valid {
            continue;
        }
        stations.push((dev.serial.clone(), Pose::from_matrix34(&pose.matrix).trans));
    }
    stations.sort_by(|a, b| a.0.cmp(&b.0));

    let serials: Vec<&str> = stations.iter().map(|s| s.0.as_str()).collect();
    let mut dists = Vec::new();
    for i in 0..stations.len() {
        for j in (i + 1)..stations.len() {
            let mm = ((stations[i].1 - stations[j].1).norm() * 1000.0).round() as i64;
            dists.push(mm.to_string());
        }
    }
    format!("{universe}|{}|{}", serials.join(","), dists.join(","))
}

type ParsedFingerprint = (String, BTreeMap<(String, String), i64>, Vec<String>);

fn parse_fingerprint(fp: &str) -> Option<ParsedFingerprint> {
    let parts: Vec<&str> = fp.split('|').collect();
    if parts.len() != 3 {
        return None;
    }
    let universe = parts[0].to_string();
    let serials: Vec<String> = if parts[1].is_empty() {
        Vec::new()
    } else {
        parts[1].split(',').map(ToOwned::to_owned).collect()
    };
    let d_strs: Vec<&str> = if parts[2].is_empty() {
        Vec::new()
    } else {
        parts[2].split(',').collect()
    };
    let mut distances = BTreeMap::new();
    let mut k = 0;
    for i in 0..serials.len() {
        for j in (i + 1)..serials.len() {
            let mm = d_strs.get(k)?.parse::<i64>().ok()?;
            k += 1;
            distances.insert((serials[i].clone(), serials[j].clone()), mm);
        }
    }
    Some((universe, distances, serials))
}

fn fingerprints_match(stored: &str, current: &str) -> bool {
    let (Some((ua, da, sa)), Some((ub, db, sb))) =
        (parse_fingerprint(stored), parse_fingerprint(current))
    else {
        return false;
    };
    if ua != "0" && ub != "0" && ua != ub {
        return false;
    }
    for s in &sb {
        if !sa.contains(s) {
            return false;
        }
    }
    for (pair, mm_b) in &db {
        if let Some(mm_a) = da.get(pair)
            && (mm_a - mm_b).abs() > 30
        {
            return false;
        }
    }
    true
}

fn compute_tilt_seed(profile: &Profile, current_fp: &str, seed: &mut HmdVector3d) -> bool {
    if profile.tilt_history.is_empty()
        || !profile.follow_slam_hmd
        || profile.no_head_tracker
        || !profile.valid_profile
    {
        return false;
    }
    if !profile.tilt_fingerprint.is_empty()
        && !fingerprints_match(&profile.tilt_fingerprint, current_fp)
    {
        return false;
    }

    let c_mat = calibration_matrix(profile.calibrated_rotation);
    let up = Vector3::new(0.0, 1.0, 0.0);
    let mut tilts = Vec::with_capacity(profile.tilt_history.len());
    for g_arr in &profile.tilt_history {
        let g = Vector3::new(g_arr[0], g_arr[1], g_arr[2]);
        let u = (c_mat * g).normalize();
        let axis = up.cross(&u);
        let s = axis.norm();
        let angle = s.atan2(up.dot(&u));
        tilts.push(if s > 1e-12 {
            axis / s * angle
        } else {
            Vector3::zeros()
        });
    }

    let n = tilts.len() as f64;
    let mean = tilts.iter().copied().sum::<Vector3<f64>>() / n;
    let spread = if tilts.len() > 1 {
        tilts
            .iter()
            .map(|t| (t - mean).norm_squared())
            .sum::<f64>()
            / (n - 1.0)
    } else {
        let prior = 0.3_f64.to_radians();
        prior * prior
    };
    let m2 = mean.norm_squared();
    let w = if m2 > 0.0 {
        m2 / (m2 + spread / n + spread)
    } else {
        0.0
    };
    let res = mean * w;
    seed.v = [res.x, 0.0, res.z];
    true
}

fn yaw_rotation(angle: f64) -> Matrix3<f64> {
    *Rotation3::from_axis_angle(&Vector3::y_axis(), angle).matrix()
}

fn yaw_between(rot: &Matrix3<f64>, base: &Matrix3<f64>) -> f64 {
    let y = rot * base.transpose();
    (y[(0, 2)] - y[(2, 0)]).atan2(y[(0, 0)] + y[(2, 2)])
}

fn shortest_arc(from: &Vector3<f64>, to: &Vector3<f64>) -> Matrix3<f64> {
    let a = from.normalize();
    let b = to.normalize();
    let axis = a.cross(&b);
    let s = axis.norm();
    let c = a.dot(&b);
    if s < 1e-15 {
        Matrix3::identity()
    } else {
        *Rotation3::from_axis_angle(&nalgebra::Unit::new_unchecked(axis / s), s.atan2(c)).matrix()
    }
}

fn angle_between(a: &Vector3<f64>, b: &Vector3<f64>) -> f64 {
    a.cross(b).norm().atan2(a.dot(b))
}

fn yaw_from_rotation_axes(pairs: &[DSample], level: &Matrix3<f64>) -> Matrix3<f64> {
    let mut a = 0.0;
    let mut b = 0.0;
    for p in pairs {
        let v = level * p.target_axis;
        a += p.ref_axis.x * v.x + p.ref_axis.z * v.z;
        b += p.ref_axis.x * v.z - p.ref_axis.z * v.x;
    }
    yaw_rotation(b.atan2(a)) * level
}

fn yaw_from_positions(samples: &[Sample], level: &Matrix3<f64>) -> Matrix3<f64> {
    let mut ata = SMatrix::<f64, 8, 8>::zeros();
    let mut atb = SVector::<f64, 8>::zeros();
    for s in samples {
        let v = level * s.target.trans;
        let p = s.ref_pose.trans;
        let q = &s.ref_pose.rot;
        let mut a = SMatrix::<f64, 3, 8>::zeros();
        a[(0, 0)] = v.x;
        a[(0, 1)] = v.z;
        a[(0, 2)] = 1.0;
        a[(0, 5)] = -q[(0, 0)];
        a[(0, 6)] = -q[(0, 1)];
        a[(0, 7)] = -q[(0, 2)];

        a[(1, 3)] = 1.0;
        a[(1, 5)] = -q[(1, 0)];
        a[(1, 6)] = -q[(1, 1)];
        a[(1, 7)] = -q[(1, 2)];

        a[(2, 0)] = v.z;
        a[(2, 1)] = -v.x;
        a[(2, 4)] = 1.0;
        a[(2, 5)] = -q[(2, 0)];
        a[(2, 6)] = -q[(2, 1)];
        a[(2, 7)] = -q[(2, 2)];

        let b = Vector3::new(p.x, p.y - v.y, p.z);
        ata += a.transpose() * a;
        atb += a.transpose() * b;
    }
    if let Some(x) = ata.lu().solve(&atb) {
        yaw_rotation(x[1].atan2(x[0])) * level
    } else {
        *level
    }
}

fn fuse_yaw(
    pairs: &[DSample],
    samples: &[Sample],
    from_axes: &Matrix3<f64>,
    from_positions: &Matrix3<f64>,
    level: &Matrix3<f64>,
) -> Matrix3<f64> {
    let mut er = 0.0;
    let mut sr = 0.0;
    for p in pairs {
        let v = from_axes * p.target_axis;
        er += (p.ref_axis - v).norm_squared();
        sr += v.x * v.x + v.z * v.z;
    }
    let var_axes = er / sr.max(1e-12);

    let mut ata = SMatrix::<f64, 6, 6>::zeros();
    let mut atb = SVector::<f64, 6>::zeros();
    let mut center = Vector3::<f64>::zeros();
    for s in samples {
        let mut a = SMatrix::<f64, 3, 6>::zeros();
        a.fixed_view_mut::<3, 3>(0, 0).fill_with_identity();
        a.fixed_view_mut::<3, 3>(0, 3).copy_from(&(-s.ref_pose.rot));
        let b = s.ref_pose.trans - from_positions * s.target.trans;
        ata += a.transpose() * a;
        atb += a.transpose() * b;
        center += from_positions * s.target.trans;
    }
    let Some(td) = ata.lu().solve(&atb) else {
        return *from_axes;
    };
    center /= samples.len() as f64;
    let td_head = Vector3::new(td[0], td[1], td[2]);
    let td_tail = Vector3::new(td[3], td[4], td[5]);
    let mut ep = 0.0;
    let mut sp = 0.0;
    for s in samples {
        let v = from_positions * s.target.trans;
        ep += (s.ref_pose.trans - (v + td_head - s.ref_pose.rot * td_tail)).norm_squared();
        let d = v - center;
        sp += d.x * d.x + d.z * d.z;
    }
    let var_positions = ep / sp.max(1e-12);

    let axes_weight = if var_axes + var_positions > 0.0 {
        var_positions / (var_axes + var_positions)
    } else {
        0.5
    };
    let ya = yaw_between(from_axes, level);
    let yp = yaw_between(from_positions, level);
    let diff = (yp - ya) - ((yp - ya) / (2.0 * PI)).round() * (2.0 * PI);
    yaw_rotation(ya + (1.0 - axes_weight) * diff) * level
}

fn saved_world_up(profile: &Profile, current_fp: &str) -> (Vector3<f64>, f64) {
    let default_up = Vector3::new(0.0, 1.0, 0.0);
    let default_sigma = 0.4_f64.to_radians();
    if profile.tilt_history.is_empty() {
        return (default_up, default_sigma);
    }
    if !profile.tilt_fingerprint.is_empty()
        && !fingerprints_match(&profile.tilt_fingerprint, current_fp)
    {
        return (default_up, default_sigma);
    }
    let mut mean = Vector3::<f64>::zeros();
    for g in &profile.tilt_history {
        let v = Vector3::new(g[0], g[1], g[2]);
        if v.norm() > 1e-9 {
            mean += v.normalize();
        }
    }
    if !(mean.norm() > 1e-9) {
        return (default_up, default_sigma);
    }
    mean = mean.normalize();

    let n = profile.tilt_history.len() as f64;
    let mut spread = 0.0;
    for g in &profile.tilt_history {
        let v = Vector3::new(g[0], g[1], g[2]).normalize();
        let a = angle_between(&v, &mean);
        spread += a * a;
    }
    let min_sigma = 0.2_f64.to_radians();
    let var = if n > 1.0 {
        spread / (n - 1.0) * (1.0 + 1.0 / n)
    } else {
        0.0
    };
    (mean, (min_sigma * min_sigma).max(var).sqrt())
}

fn levelled_rotation(
    profile: &Profile,
    current_fp: &str,
    samples: &[Sample],
    full_rot: &Matrix3<f64>,
) -> Matrix3<f64> {
    let pairs = rotation_pairs(samples);
    if pairs.len() < 10 {
        return *full_rot;
    }
    let mut er = 0.0;
    let mut sr = 0.0;
    for p in &pairs {
        er += (p.ref_axis - full_rot * p.target_axis).norm_squared();
        sr += p.target_axis.norm_squared();
    }
    let cal_var = er / sr.max(1e-12);

    let (prior_up, prior_sigma) = saved_world_up(profile, current_fp);
    let prior_var = prior_sigma * prior_sigma;
    let cal_weight = prior_var / (prior_var + cal_var);
    let unit_y = Vector3::new(0.0, 1.0, 0.0);
    let cal_up = full_rot.transpose() * unit_y;
    let up = (cal_weight * cal_up + (1.0 - cal_weight) * prior_up).normalize();
    let level = shortest_arc(&up, &unit_y);

    let from_axes = yaw_from_rotation_axes(&pairs, &level);
    let from_pos = yaw_from_positions(samples, &level);
    fuse_yaw(&pairs, samples, &from_axes, &from_pos, &level)
}

#[allow(dead_code)]
pub type CalibrationSolution = (
    Vector3<f64>,
    Vector3<f64>,
    Matrix3<f64>,
    HmdQuaternion,
    HmdVector3d,
);

#[allow(dead_code)]
pub fn solve_calibration(samples: &[Sample]) -> Option<CalibrationSolution> {
    let euler_arr = calibrate_rotation_euler(samples)?;
    let rot = calibration_matrix(euler_arr);
    let trans_vec = solve_translation(samples, &rot, 1.0)?;
    let hmd_to_target = compute_ref_to_target_offset(samples, &rot, &trans_vec, 1.0);
    let rms = retargeting_error_rms(samples, &hmd_to_target, &rot, &trans_vec, 1.0);
    if rms > MAX_RMS_ERROR_METERS {
        return None;
    }
    let (q, trans_avg) = compute_average_mount_offset(samples, &rot, &trans_vec, 1.0);
    let euler_deg = Vector3::new(euler_arr[0], euler_arr[1], euler_arr[2]);
    Some((
        euler_deg,
        trans_vec * 100.0,
        rot,
        HmdQuaternion {
            w: q.w,
            x: q.i,
            y: q.j,
            z: q.k,
        },
        HmdVector3d {
            v: [trans_avg.x, trans_avg.y, trans_avg.z],
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn euler_and_calibration_matrix_roundtrip() {
        let angles = [12.5, -137.25, 8.75];
        let mat = calibration_matrix(angles);
        let recovered = euler_from_matrix(&mat);
        let mat2 = calibration_matrix(recovered);
        let err = angle_from_rot(&(mat * mat2.transpose())).to_degrees();
        assert!(err < 1e-9, "err={err}");
    }

    #[test]
    fn solve_calibration_handles_wide_yaw_and_recovers_transform() {
        let true_rot = calibration_matrix([5.0, 42.0, -3.0]);
        let true_trans = Vector3::new(0.45, -0.15, 0.80);
        let mount_rot = calibration_matrix([10.0, -20.0, 5.0]);
        let mount_trans = Vector3::new(0.0, 0.08, -0.04);

        let mut samples = Vec::new();
        for i in 0..90 {
            let t = i as f64 * 0.05;
            // Include +-95 degree sweeps so pairs span ~180 degrees.
            let tgt_rot = calibration_matrix([
                (t * 1.3).sin() * 35.0,
                (t * 0.9).cos() * 95.0,
                (t * 1.1).sin() * 40.0,
            ]);
            let tgt_trans = Vector3::new(
                (t * 0.5).sin() * 0.3,
                1.5 + (t * 0.8).cos() * 0.1,
                (t * 0.6).cos() * 0.3,
            );
            let hmd_rot = true_rot * tgt_rot * mount_rot;
            let hmd_trans =
                true_rot * tgt_trans + true_trans + (true_rot * tgt_rot) * mount_trans;
            samples.push(Sample {
                ref_pose: Pose {
                    rot: hmd_rot,
                    trans: hmd_trans,
                },
                target: Pose {
                    rot: tgt_rot,
                    trans: tgt_trans,
                },
                time: t,
            });
        }

        let (_euler, trans_cm, solved_rot, _rel_q, rel_t) = solve_calibration(&samples).unwrap();
        let rot_err = angle_from_rot(&(solved_rot * true_rot.transpose())).to_degrees();
        assert!(rot_err < 0.05, "rot_err={rot_err}");
        assert!((trans_cm / 100.0 - true_trans).norm() < 1e-3);
        let solved_mount = Vector3::new(rel_t.v[0], rel_t.v[1], rel_t.v[2]);
        assert!((solved_mount - mount_trans).norm() < 1e-3);
    }

    #[test]
    fn estimate_time_offsets_recovers_synthetic_delay() {
        let true_rot = calibration_matrix([2.0, -30.0, 4.0]);
        let true_trans = Vector3::new(-0.2, 0.05, 0.4);
        let mount_rot = calibration_matrix([0.0, 15.0, 0.0]);
        let mount_trans = Vector3::new(0.0, 0.09, -0.02);
        let delay = 0.044; // 44ms wireless HMD lag (target leads ref by +44ms -> shift target by -44ms? Let's check: target(t - tau) aligns with ref(t))

        let mut samples = Vec::new();
        for i in 0..200 {
            let t = i as f64 * 0.02;
            let pose_at = |tm: f64| {
                let r = calibration_matrix([
                    (tm * 2.1).sin() * 30.0,
                    (tm * 1.7).cos() * 55.0,
                    (tm * 2.5).sin() * 35.0,
                ]);
                let p = Vector3::new(
                    (tm * 1.5).sin() * 0.25,
                    1.55 + (tm * 1.9).cos() * 0.1,
                    (tm * 1.3).cos() * 0.25,
                );
                (r, p)
            };
            let (hmd_base_rot, hmd_base_trans) = pose_at(t);
            let (tgt_rot, tgt_trans) = pose_at(t - delay);
            let hmd_rot = true_rot * hmd_base_rot * mount_rot;
            let hmd_trans =
                true_rot * hmd_base_trans + true_trans + (true_rot * hmd_base_rot) * mount_trans;
            samples.push(Sample {
                ref_pose: Pose {
                    rot: hmd_rot,
                    trans: hmd_trans,
                },
                target: Pose {
                    rot: tgt_rot,
                    trans: tgt_trans,
                },
                time: t,
            });
        }

        let (tau_rot, tau_pos) = estimate_time_offsets(&samples);
        assert!((tau_rot - delay).abs() < 0.008, "tau_rot={tau_rot}");
        assert!((tau_pos - delay).abs() < 0.012, "tau_pos={tau_pos}");
    }

    #[test]
    fn model_scale_lookup_matches_known_trackers() {
        assert_eq!(get_lighthouse_model_scale("Tundra Tracker"), 0.9969);
        assert_eq!(get_lighthouse_model_scale("VIVE Tracker 3.0 MV"), 1.0034);
        assert_eq!(get_lighthouse_model_scale("Vive Tracker MV"), 1.00585);
        assert_eq!(get_lighthouse_model_scale("Index Controller"), 0.0);
    }
}
