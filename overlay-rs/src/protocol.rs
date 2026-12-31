// SPDX-License-Identifier: AGPL-3.0-only
// Rust port of include/shared/Protocol.h (IPC protocol v20).

use std::mem::size_of;

pub const PROTOCOL_VERSION: u32 = 20;
pub const MAX_REFERENCE_POSITIONS: usize = 16;
pub const SPACESYNC_SOCKET_NAME: &str = "SpaceSyncCom";

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HmdVector3d {
    pub v: [f64; 3],
}

impl Default for HmdVector3d {
    fn default() -> Self {
        Self { v: [0.0; 3] }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HmdQuaternion {
    pub w: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Default for HmdQuaternion {
    fn default() -> Self {
        Self {
            w: 1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    }
}

#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum RequestType {
    Invalid = 0,
    Handshake = 1,
    SetDeviceTransform = 2,
    SetHmdTracker = 3,
    SetSlamSync = 4,
    SetOneEuro = 5,
    GetStatus = 6,
    SetUniverseLock = 7,
    GetReferencePositions = 8,
}

#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ResponseType {
    Invalid = 0,
    Handshake = 1,
    Success = 2,
    Status = 3,
    ReferencePositions = 4,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProtocolHeader {
    pub version: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetDeviceTransform {
    pub open_vr_id: u32,
    pub enabled: bool,
    pub update_translation: bool,
    pub update_rotation: bool,
    pub update_scale: bool,
    pub translation: HmdVector3d,
    pub rotation: HmdQuaternion,
    pub scale: f64,
}

impl SetDeviceTransform {
    pub fn disable(id: u32) -> Self {
        Self {
            open_vr_id: id,
            enabled: false,
            update_translation: false,
            update_rotation: false,
            update_scale: false,
            translation: HmdVector3d::default(),
            rotation: HmdQuaternion::default(),
            scale: 1.0,
        }
    }

    pub fn full(
        id: u32,
        enabled: bool,
        translation: HmdVector3d,
        rotation: HmdQuaternion,
        scale: f64,
    ) -> Self {
        Self {
            open_vr_id: id,
            enabled,
            update_translation: true,
            update_rotation: true,
            update_scale: true,
            translation,
            rotation,
            scale,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetHmdTracker {
    pub hmd_id: u32,
    pub tracker_id: u32,
    pub enabled: bool,
    pub slam_fallback: bool,
    pub enable_angular_velocity: bool,
    pub prediction_time: f32,
    pub offset_rotation: HmdQuaternion,
    pub offset_translation: HmdVector3d,
    pub calibration_rotation: HmdQuaternion,
    pub calibration_translation: HmdVector3d,
    pub calibration_scale: f64,
    pub hmd_scale: f64,
    pub follow_slam_hmd: bool,
    pub hide_head_tracker: bool,
    pub tilt_seed_valid: bool,
    pub tilt_seed: HmdVector3d,
    pub stay_aligned: bool,
    pub stay_hip_id: u32,
    pub calibration_latency_valid: bool,
    pub calibration_latency_rot: f64,
    pub calibration_latency_pos: f64,
}

impl Default for SetHmdTracker {
    fn default() -> Self {
        Self {
            hmd_id: 0,
            tracker_id: 0,
            enabled: false,
            slam_fallback: true,
            enable_angular_velocity: false,
            prediction_time: 1.0,
            offset_rotation: HmdQuaternion::default(),
            offset_translation: HmdVector3d::default(),
            calibration_rotation: HmdQuaternion::default(),
            calibration_translation: HmdVector3d::default(),
            calibration_scale: 1.0,
            hmd_scale: 1.0,
            follow_slam_hmd: true,
            hide_head_tracker: false,
            tilt_seed_valid: false,
            tilt_seed: HmdVector3d::default(),
            stay_aligned: false,
            stay_hip_id: 0xFFFF_FFFF,
            calibration_latency_valid: false,
            calibration_latency_rot: 0.0,
            calibration_latency_pos: 0.0,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetSlamSync {
    pub open_vr_id: u32,
    pub enabled: bool,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OneEuroParams {
    pub min_cutoff: f64,
    pub beta: f64,
    pub d_cutoff: f64,
}

impl Default for OneEuroParams {
    fn default() -> Self {
        Self {
            min_cutoff: 2.0,
            beta: 0.5,
            d_cutoff: 1.0,
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetOneEuro {
    pub head_enabled: bool,
    pub head: OneEuroParams,
    pub drift: OneEuroParams,
    pub device_smoothing: f64,
    pub latency_compensation: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetUniverseLock {
    pub enabled: bool,
    pub calibrating: bool,
    pub command: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriverStatus {
    pub drift_valid: bool,
    pub mount_shift_suspected: bool,
    pub tilt_deg: f64,
    pub translation_deviation_m: f64,
    pub latency_ms: f64,
    pub latency_pos_ms: f64,
    pub jumps_compensated: u32,
    pub sigma_yaw_deg: f64,
    pub sigma_translation_m: f64,
    pub calm_seconds: f64,
    pub refinement_solves: u32,
    pub refinement_translation_solves: u32,
    pub refinement_valid: bool,
    pub offset_rotation: HmdQuaternion,
    pub offset_translation: HmdVector3d,
    pub hmd_scale: f64,
    pub slam_up_valid: bool,
    pub slam_up_in_lighthouse: HmdVector3d,
    pub tilt_steps: u32,
    pub stay_active: bool,
    pub stay_hip_found: bool,
    pub stay_body_ready: bool,
    pub stay_rescuing: bool,
    pub stay_recenters: u32,
    pub stay_held: u32,
    pub stay_rescues: u32,
    pub stay_yaw_deg: f64,
    pub stay_shift_m: f64,
    pub lock_state: i32,
    pub lock_bases: u32,
    pub lock_held_jumps: u32,
    pub lock_largest_held_m: f64,
    pub lock_offset_m: f64,
    pub lock_offset_deg: f64,
    pub lock_inconsistent_m: f64,
}

impl Default for DriverStatus {
    fn default() -> Self {
        // SAFETY: DriverStatus is a plain C data struct where all-zero is valid.
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReferencePositions {
    pub count: u32,
    pub open_vr_id: [u32; MAX_REFERENCE_POSITIONS],
    pub position: [HmdVector3d; MAX_REFERENCE_POSITIONS],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union RequestPayload {
    pub set_device_transform: SetDeviceTransform,
    pub set_hmd_tracker: SetHmdTracker,
    pub set_slam_sync: SetSlamSync,
    pub set_one_euro: SetOneEuro,
    pub set_universe_lock: SetUniverseLock,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Request {
    pub kind: RequestType,
    pub payload: RequestPayload,
}

impl Request {
    pub fn handshake() -> Self {
        Self::empty(RequestType::Handshake)
    }

    pub fn get_status() -> Self {
        Self::empty(RequestType::GetStatus)
    }

    #[allow(dead_code)]
    pub fn get_reference_positions() -> Self {
        Self::empty(RequestType::GetReferencePositions)
    }

    pub fn set_device_transform(body: SetDeviceTransform) -> Self {
        let mut req = Self::empty(RequestType::SetDeviceTransform);
        req.payload.set_device_transform = body;
        req
    }

    pub fn set_hmd_tracker(body: SetHmdTracker) -> Self {
        let mut req = Self::empty(RequestType::SetHmdTracker);
        req.payload.set_hmd_tracker = body;
        req
    }

    pub fn set_slam_sync(body: SetSlamSync) -> Self {
        let mut req = Self::empty(RequestType::SetSlamSync);
        req.payload.set_slam_sync = body;
        req
    }

    pub fn set_one_euro(body: SetOneEuro) -> Self {
        let mut req = Self::empty(RequestType::SetOneEuro);
        req.payload.set_one_euro = body;
        req
    }

    pub fn set_universe_lock(body: SetUniverseLock) -> Self {
        let mut req = Self::empty(RequestType::SetUniverseLock);
        req.payload.set_universe_lock = body;
        req
    }

    fn empty(kind: RequestType) -> Self {
        // SAFETY: zero-initializing the union padding prevents uninitialized bytes over IPC.
        let mut req: Self = unsafe { std::mem::zeroed() };
        req.kind = kind;
        req
    }

    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: Request is repr(C) and fully initialized via zeroed().
        unsafe { std::slice::from_raw_parts((self as *const Self).cast::<u8>(), size_of::<Self>()) }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union ResponsePayload {
    pub protocol: ProtocolHeader,
    pub status: DriverStatus,
    pub reference_positions: ReferencePositions,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Response {
    pub kind: ResponseType,
    pub payload: ResponsePayload,
}

impl Default for Response {
    fn default() -> Self {
        // SAFETY: all-zero represents ResponseType::Invalid with zeroed payload.
        unsafe { std::mem::zeroed() }
    }
}

impl Response {
    pub fn as_bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: Response is repr(C) plain old data.
        unsafe {
            std::slice::from_raw_parts_mut((self as *mut Self).cast::<u8>(), size_of::<Self>())
        }
    }

    pub fn protocol_version(&self) -> Option<u32> {
        if self.kind == ResponseType::Handshake {
            // SAFETY: kind == Handshake guarantees payload.protocol is active.
            Some(unsafe { self.payload.protocol.version })
        } else {
            None
        }
    }

    pub fn driver_status(&self) -> Option<DriverStatus> {
        if self.kind == ResponseType::Status {
            // SAFETY: kind == Status guarantees payload.status is active.
            Some(unsafe { self.payload.status })
        } else {
            None
        }
    }

    #[allow(dead_code)]
    pub fn reference_positions(&self) -> Option<ReferencePositions> {
        if self.kind == ResponseType::ReferencePositions {
            // SAFETY: kind == ReferencePositions guarantees payload.reference_positions is active.
            Some(unsafe { self.payload.reference_positions })
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn protocol_abi_matches_cpp_driver() {
        assert_eq!(size_of::<Request>(), 216);
        assert_eq!(size_of::<Response>(), 464);
        assert_eq!(size_of::<ProtocolHeader>(), 4);
        assert_eq!(size_of::<SetDeviceTransform>(), 72);
        assert_eq!(size_of::<SetHmdTracker>(), 208);
        assert_eq!(size_of::<SetSlamSync>(), 8);
        assert_eq!(size_of::<OneEuroParams>(), 24);
        assert_eq!(size_of::<SetOneEuro>(), 72);
        assert_eq!(size_of::<SetUniverseLock>(), 8);
        assert_eq!(size_of::<DriverStatus>(), 272);
        assert_eq!(size_of::<ReferencePositions>(), 456);
        assert_eq!(offset_of!(ReferencePositions, position), 72);

        assert_eq!(offset_of!(Request, payload), 8);
        assert_eq!(offset_of!(Response, payload), 8);

        assert_eq!(offset_of!(SetHmdTracker, prediction_time), 12);
        assert_eq!(offset_of!(SetHmdTracker, offset_rotation), 16);
        assert_eq!(offset_of!(SetHmdTracker, follow_slam_hmd), 144);
        assert_eq!(offset_of!(SetHmdTracker, stay_aligned), 176);
        assert_eq!(offset_of!(SetHmdTracker, calibration_latency_rot), 192);

        assert_eq!(offset_of!(DriverStatus, tilt_deg), 8);
        assert_eq!(offset_of!(DriverStatus, offset_rotation), 88);
        assert_eq!(offset_of!(DriverStatus, slam_up_valid), 152);
        assert_eq!(offset_of!(DriverStatus, stay_active), 188);
        assert_eq!(offset_of!(DriverStatus, lock_state), 224);
        assert_eq!(offset_of!(DriverStatus, lock_inconsistent_m), 264);
    }
}
