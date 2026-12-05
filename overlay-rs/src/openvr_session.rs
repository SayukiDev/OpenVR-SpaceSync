// SPDX-License-Identifier: AGPL-3.0-only
// OpenVR session wrapper built on rust-openvr (`openvr`) + `openvr_sys`.

use std::ffi::{CStr, CString};
use std::fs::{self, File};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use openvr_sys as sys;
use serde_json::{Map, Value, json};

use crate::lighthouse;

pub const APP_KEY: &str = "Shinyflvres.SpaceSync";
pub const APP_NAME: &str = "SpaceSync";
#[allow(dead_code)]
pub const NOTIFY_KEY: &str = "Shinyflvres.SpaceSyncNotifier";
pub const MAX_DEVICES: usize = sys::k_unMaxTrackedDeviceCount as usize;
pub const HMD_INDEX: u32 = sys::k_unTrackedDeviceIndex_Hmd as u32;
pub const INVALID_DEVICE: u32 = sys::k_unTrackedDeviceIndexInvalid as u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceClass {
    Invalid,
    Hmd,
    Controller,
    GenericTracker,
    TrackingReference,
    DisplayRedirect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerRole {
    Invalid,
    LeftHand,
    RightHand,
    Other,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VrDeviceInfo {
    pub id: u32,
    pub class: DeviceClass,
    pub model: String,
    pub serial: String,
    pub tracking_system: String,
    pub controller_type: String,
    pub role: ControllerRole,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackedPose {
    pub valid: bool,
    pub tracking_ok: bool,
    pub connected: bool,
    /// Row-major 3x4 `mDeviceToAbsoluteTracking`.
    pub matrix: [[f32; 4]; 3],
}

impl Default for TrackedPose {
    fn default() -> Self {
        Self {
            valid: false,
            tracking_ok: false,
            connected: false,
            matrix: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
            ],
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum OverlayEvent {
    MouseMove { x: f32, y: f32 },
    MouseDown { x: f32, y: f32, button: u32 },
    MouseUp { x: f32, y: f32, button: u32 },
    ScrollDiscrete { x: f32, y: f32 },
    MouseLeave,
    Quit,
    Other,
}

pub struct SingleInstanceLock {
    _file: File,
}

impl SingleInstanceLock {
    pub fn acquire(wait_for_handover: bool) -> Option<Self> {
        let path = lighthouse::data_dir().join("instance.lock");
        let Ok(file) = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
        else {
            return None;
        };

        let fd = file.as_raw_fd();
        let mut owned = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) == 0 };
        if !owned && wait_for_handover {
            for _ in 0..240 {
                std::thread::sleep(std::time::Duration::from_millis(250));
                owned = unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) == 0 };
                if owned {
                    break;
                }
            }
        }
        if owned {
            Some(Self { _file: file })
        } else {
            None
        }
    }
}

pub fn steamvr_process_running() -> bool {
    let Ok(entries) = fs::read_dir("/proc") else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(s) = name.to_str() else { continue };
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if let Ok(comm) = fs::read_to_string(entry.path().join("comm"))
            && comm.starts_with("vrserver") {
                return true;
            }
    }
    false
}

pub fn exe_directory() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub struct OpenVrSession {
    _ctx: openvr::Context,
    system: &'static sys::VR_IVRSystem_FnTable,
    overlay: &'static sys::VR_IVROverlay_FnTable,
    compositor: Option<&'static sys::VR_IVRCompositor_FnTable>,
    applications: Option<&'static sys::VR_IVRApplications_FnTable>,
    settings: Option<&'static sys::VR_IVRSettings_FnTable>,
    chaperone_setup: Option<&'static sys::VR_IVRChaperoneSetup_FnTable>,
    dashboard_handle: sys::VROverlayHandle_t,
    thumbnail_handle: sys::VROverlayHandle_t,
}

fn load_fn_table<T>(version: &[u8]) -> Option<&'static T> {
    let mut name = Vec::with_capacity(8 + version.len());
    name.extend_from_slice(b"FnTable:");
    name.extend_from_slice(version);
    if !name.ends_with(&[0]) {
        name.push(0);
    }
    let mut err = sys::EVRInitError_VRInitError_None;
    let ptr = unsafe { sys::VR_GetGenericInterface(name.as_ptr().cast(), &mut err) };
    if err != sys::EVRInitError_VRInitError_None || ptr == 0 {
        None
    } else {
        Some(unsafe { &*(ptr as *const T) })
    }
}

impl OpenVrSession {
    pub fn init_background() -> Result<Self> {
        let ctx = unsafe { openvr::init(openvr::ApplicationType::Background) }
            .map_err(|e| anyhow::anyhow!("OpenVR init failed: {e:?}"))?;

        let system = load_fn_table::<sys::VR_IVRSystem_FnTable>(sys::IVRSystem_Version)
            .ok_or_else(|| anyhow::anyhow!("IVRSystem unavailable"))?;
        let overlay = load_fn_table::<sys::VR_IVROverlay_FnTable>(sys::IVROverlay_Version)
            .ok_or_else(|| anyhow::anyhow!("IVROverlay unavailable"))?;
        let compositor = load_fn_table::<sys::VR_IVRCompositor_FnTable>(sys::IVRCompositor_Version);
        let applications =
            load_fn_table::<sys::VR_IVRApplications_FnTable>(sys::IVRApplications_Version);
        let settings = load_fn_table::<sys::VR_IVRSettings_FnTable>(sys::IVRSettings_Version);
        let chaperone_setup =
            load_fn_table::<sys::VR_IVRChaperoneSetup_FnTable>(sys::IVRChaperoneSetup_Version);

        Ok(Self {
            _ctx: ctx,
            system,
            overlay,
            compositor,
            applications,
            settings,
            chaperone_setup,
            dashboard_handle: sys::k_ulOverlayHandleInvalid,
            thumbnail_handle: sys::k_ulOverlayHandleInvalid,
        })
    }

    pub fn activate_multiple_drivers(&self) -> Result<()> {
        let Some(settings) = self.settings else {
            return Ok(());
        };
        let section = CString::new("steamvr")?;
        let key = CString::new("activateMultipleDrivers")?;
        let mut err = sys::EVRSettingsError_VRSettingsError_None;
        let enabled = unsafe {
            settings.GetBool.unwrap()(section.as_ptr().cast_mut(), key.as_ptr().cast_mut(), &mut err)
        };
        if err != sys::EVRSettingsError_VRSettingsError_None {
            bail!("GetBool(activateMultipleDrivers) failed: {err:?}");
        }
        if !enabled {
            unsafe {
                settings.SetBool.unwrap()(
                    section.as_ptr().cast_mut(),
                    key.as_ptr().cast_mut(),
                    true,
                    &mut err,
                );
            }
            if err != sys::EVRSettingsError_VRSettingsError_None {
                bail!("SetBool(activateMultipleDrivers) failed: {err:?}");
            }
            lighthouse::note("Enabled activateMultipleDrivers setting");
        }
        Ok(())
    }

    pub fn ensure_manifest_and_autolaunch(&self, exe_dir: &Path) {
        let Some(apps) = self.applications else {
            return;
        };
        let Ok(app_key) = CString::new(APP_KEY) else {
            return;
        };
        let installed = unsafe { apps.IsApplicationInstalled.unwrap()(app_key.as_ptr().cast_mut()) };
        if !installed {
            let manifest = exe_dir.join("manifest.vrmanifest");
            if let Ok(cpath) = CString::new(manifest.to_string_lossy().as_bytes()) {
                let err = unsafe { apps.AddApplicationManifest.unwrap()(cpath.as_ptr().cast_mut(), false) };
                if err == sys::EVRApplicationError_VRApplicationError_None {
                    lighthouse::note("manifest registered with SteamVR on first run");
                }
            }
        }
        let marker = lighthouse::data_dir().join("autolaunch-initialized");
        if !marker.exists()
            && unsafe { apps.IsApplicationInstalled.unwrap()(app_key.as_ptr().cast_mut()) }
        {
            let err =
                unsafe { apps.SetApplicationAutoLaunch.unwrap()(app_key.as_ptr().cast_mut(), true) };
            if err == sys::EVRApplicationError_VRApplicationError_None {
                let _ = fs::write(&marker, b"1");
                lighthouse::note("autolaunch with SteamVR enabled");
            }
        }
    }

    pub fn install_manifest_cli(&self, exe_dir: &Path) -> Result<()> {
        let apps = self
            .applications
            .ok_or_else(|| anyhow::anyhow!("IVRApplications unavailable"))?;
        let manifest = exe_dir.join("manifest.vrmanifest");
        let cpath = CString::new(manifest.to_string_lossy().as_bytes())?;
        let err = unsafe { apps.AddApplicationManifest.unwrap()(cpath.as_ptr().cast_mut(), false) };
        if err != sys::EVRApplicationError_VRApplicationError_None {
            bail!("AddApplicationManifest failed: {err:?}");
        }
        let app_key = CString::new(APP_KEY)?;
        let _ = unsafe { apps.SetApplicationAutoLaunch.unwrap()(app_key.as_ptr().cast_mut(), true) };
        Ok(())
    }

    pub fn remove_manifest_cli(&self, exe_dir: &Path) -> Result<()> {
        let apps = self
            .applications
            .ok_or_else(|| anyhow::anyhow!("IVRApplications unavailable"))?;
        let manifest = exe_dir.join("manifest.vrmanifest");
        let cpath = CString::new(manifest.to_string_lossy().as_bytes())?;
        let err = unsafe { apps.RemoveApplicationManifest.unwrap()(cpath.as_ptr().cast_mut()) };
        if err != sys::EVRApplicationError_VRApplicationError_None {
            bail!("RemoveApplicationManifest failed: {err:?}");
        }
        Ok(())
    }

    pub fn create_dashboard_overlay(&mut self, exe_dir: &Path, width_px: f32, height_px: f32) -> Result<()> {
        let key = CString::new(APP_KEY)?;
        let name = CString::new(APP_NAME)?;
        let mut handle = sys::k_ulOverlayHandleInvalid;
        let mut thumb = sys::k_ulOverlayHandleInvalid;
        let err = unsafe {
            self.overlay.CreateDashboardOverlay.unwrap()(
                key.as_ptr().cast_mut(),
                name.as_ptr().cast_mut(),
                &mut handle,
                &mut thumb,
            )
        };
        if err != sys::EVROverlayError_VROverlayError_None {
            bail!("CreateDashboardOverlay failed: {err:?}");
        }
        self.dashboard_handle = handle;
        self.thumbnail_handle = thumb;

        let icon = exe_dir.join("icon.png");
        if icon.exists()
            && let Ok(cicon) = CString::new(icon.to_string_lossy().as_bytes()) {
                let _ = unsafe {
                    self.overlay.SetOverlayFromFile.unwrap()(thumb, cicon.as_ptr().cast_mut())
                };
            }

        unsafe {
            let _ = self.overlay.SetOverlayInputMethod.unwrap()(
                handle,
                sys::VROverlayInputMethod_Mouse,
            );
            let _ = self.overlay.SetOverlayWidthInMeters.unwrap()(handle, 3.0);
            let _ = self.overlay.SetOverlayFlag.unwrap()(
                handle,
                sys::VROverlayFlags_SendVRDiscreteScrollEvents,
                true,
            );
            let _ = self.overlay.SetOverlayFlag.unwrap()(
                handle,
                sys::VROverlayFlags_EnableClickStabilization,
                true,
            );
            let _ = self.overlay.SetOverlayFlag.unwrap()(
                handle,
                sys::VROverlayFlags_IsPremultiplied,
                true,
            );
            let mut scale = sys::HmdVector2_t {
                v: [width_px, height_px],
            };
            let _ = self.overlay.SetOverlayMouseScale.unwrap()(handle, &mut scale);
        }
        Ok(())
    }

    pub fn is_dashboard_active(&self) -> bool {
        if self.dashboard_handle == sys::k_ulOverlayHandleInvalid {
            return false;
        }
        unsafe { self.overlay.IsActiveDashboardOverlay.unwrap()(self.dashboard_handle) }
    }

    pub fn trigger_haptic(&self) {
        if self.dashboard_handle == sys::k_ulOverlayHandleInvalid {
            return;
        }
        unsafe {
            let _ = self.overlay.TriggerLaserMouseHapticVibration.unwrap()(
                self.dashboard_handle,
                0.015,
                160.0,
                0.35,
            );
        }
    }

    pub fn required_vulkan_instance_extensions(&self) -> Vec<String> {
        let Some(comp) = self.compositor else {
            return Vec::new();
        };
        let len = unsafe { comp.GetVulkanInstanceExtensionsRequired.unwrap()(std::ptr::null_mut(), 0) };
        if len == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u8; len as usize];
        unsafe {
            comp.GetVulkanInstanceExtensionsRequired.unwrap()(buf.as_mut_ptr().cast(), len);
        }
        CStr::from_bytes_until_nul(&buf)
            .ok()
            .and_then(|s| s.to_str().ok())
            .map(|s| s.split_whitespace().map(ToOwned::to_owned).collect())
            .unwrap_or_default()
    }

    pub fn required_vulkan_device_extensions(&self, physical_device: *mut sys::VkPhysicalDevice_T) -> Vec<String> {
        let Some(comp) = self.compositor else {
            return Vec::new();
        };
        let len = unsafe {
            comp.GetVulkanDeviceExtensionsRequired.unwrap()(physical_device, std::ptr::null_mut(), 0)
        };
        if len == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u8; len as usize];
        unsafe {
            comp.GetVulkanDeviceExtensionsRequired.unwrap()(
                physical_device,
                buf.as_mut_ptr().cast(),
                len,
            );
        }
        CStr::from_bytes_until_nul(&buf)
            .ok()
            .and_then(|s| s.to_str().ok())
            .map(|s| s.split_whitespace().map(ToOwned::to_owned).collect())
            .unwrap_or_default()
    }

    pub fn submit_vulkan_texture(&self, data: &mut sys::VRVulkanTextureData_t) -> Result<()> {
        if self.dashboard_handle == sys::k_ulOverlayHandleInvalid {
            return Ok(());
        }
        let mut tex = sys::Texture_t {
            handle: (data as *mut sys::VRVulkanTextureData_t).cast(),
            eType: sys::ETextureType_TextureType_Vulkan,
            eColorSpace: sys::EColorSpace_ColorSpace_Auto,
        };
        let err = unsafe { self.overlay.SetOverlayTexture.unwrap()(self.dashboard_handle, &mut tex) };
        if err != sys::EVROverlayError_VROverlayError_None {
            bail!("SetOverlayTexture failed: {err:?}");
        }
        Ok(())
    }

    pub fn submit_raw_rgba(&self, pixels: &[u8], width: u32, height: u32) -> Result<()> {
        if self.dashboard_handle == sys::k_ulOverlayHandleInvalid {
            return Ok(());
        }
        let err = unsafe {
            self.overlay.SetOverlayRaw.unwrap()(
                self.dashboard_handle,
                pixels.as_ptr().cast_mut().cast(),
                width,
                height,
                4,
            )
        };
        if err != sys::EVROverlayError_VROverlayError_None {
            bail!("SetOverlayRaw failed: {err:?}");
        }
        Ok(())
    }

    pub fn poll_system_quit(&self) -> bool {
        let mut ev: sys::VREvent_t = unsafe { std::mem::zeroed() };
        while unsafe {
            self.system.PollNextEvent.unwrap()(&mut ev, std::mem::size_of::<sys::VREvent_t>() as u32)
        } {
            if ev.eventType == sys::EVREventType_VREvent_Quit {
                unsafe {
                    self.system.AcknowledgeQuit_Exiting.unwrap()();
                }
                return true;
            }
        }
        false
    }

    pub fn poll_overlay_events(&self) -> Vec<OverlayEvent> {
        let mut out = Vec::new();
        if self.dashboard_handle == sys::k_ulOverlayHandleInvalid {
            return out;
        }
        let mut ev: sys::VREvent_t = unsafe { std::mem::zeroed() };
        while unsafe {
            self.overlay.PollNextOverlayEvent.unwrap()(
                self.dashboard_handle,
                &mut ev,
                std::mem::size_of::<sys::VREvent_t>() as u32,
            )
        } {
            let kind = ev.eventType;
            if kind == sys::EVREventType_VREvent_MouseMove {
                let m = unsafe { ev.data.mouse };
                out.push(OverlayEvent::MouseMove { x: m.x, y: m.y });
            } else if kind == sys::EVREventType_VREvent_MouseButtonDown {
                let m = unsafe { ev.data.mouse };
                out.push(OverlayEvent::MouseDown {
                    x: m.x,
                    y: m.y,
                    button: m.button,
                });
            } else if kind == sys::EVREventType_VREvent_MouseButtonUp {
                let m = unsafe { ev.data.mouse };
                out.push(OverlayEvent::MouseUp {
                    x: m.x,
                    y: m.y,
                    button: m.button,
                });
            } else if kind == sys::EVREventType_VREvent_ScrollDiscrete {
                let s = unsafe { ev.data.scroll };
                out.push(OverlayEvent::ScrollDiscrete {
                    x: s.xdelta,
                    y: s.ydelta,
                });
            } else if kind == sys::EVREventType_VREvent_FocusLeave {
                out.push(OverlayEvent::MouseLeave);
            } else if kind == sys::EVREventType_VREvent_Quit {
                out.push(OverlayEvent::Quit);
            } else {
                out.push(OverlayEvent::Other);
            }
        }
        out
    }

    pub fn raw_device_poses(&self) -> [TrackedPose; MAX_DEVICES] {
        self.poses_for_origin(sys::ETrackingUniverseOrigin_TrackingUniverseRawAndUncalibrated)
    }

    pub fn standing_device_poses(&self) -> [TrackedPose; MAX_DEVICES] {
        self.poses_for_origin(sys::ETrackingUniverseOrigin_TrackingUniverseStanding)
    }

    fn poses_for_origin(&self, origin: sys::ETrackingUniverseOrigin) -> [TrackedPose; MAX_DEVICES] {
        let mut raw: [sys::TrackedDevicePose_t; MAX_DEVICES] = unsafe { std::mem::zeroed() };
        unsafe {
            self.system.GetDeviceToAbsoluteTrackingPose.unwrap()(
                origin,
                0.0,
                raw.as_mut_ptr(),
                MAX_DEVICES as u32,
            );
        }
        let mut out = [TrackedPose::default(); MAX_DEVICES];
        for i in 0..MAX_DEVICES {
            let valid = raw[i].bPoseIsValid;
            let tracking_ok =
                valid && raw[i].eTrackingResult == sys::ETrackingResult_TrackingResult_Running_OK;
            out[i] = TrackedPose {
                valid,
                tracking_ok,
                connected: raw[i].bDeviceIsConnected,
                matrix: raw[i].mDeviceToAbsoluteTracking.m,
            };
        }
        out
    }

    pub fn string_property(&self, id: u32, prop: sys::ETrackedDeviceProperty) -> String {
        let mut buf = [0u8; 256];
        let mut err = sys::ETrackedPropertyError_TrackedProp_Success;
        let n = unsafe {
            self.system.GetStringTrackedDeviceProperty.unwrap()(
                id,
                prop,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut err,
            )
        };
        if err != sys::ETrackedPropertyError_TrackedProp_Success || n <= 1 {
            return String::new();
        }
        CStr::from_bytes_until_nul(&buf)
            .ok()
            .and_then(|s| s.to_str().ok())
            .unwrap_or("")
            .to_string()
    }

    pub fn u64_property(&self, id: u32, prop: sys::ETrackedDeviceProperty) -> Option<u64> {
        let mut err = sys::ETrackedPropertyError_TrackedProp_Success;
        let val = unsafe { self.system.GetUint64TrackedDeviceProperty.unwrap()(id, prop, &mut err) };
        if err == sys::ETrackedPropertyError_TrackedProp_Success {
            Some(val)
        } else {
            None
        }
    }

    pub fn device_class(&self, id: u32) -> DeviceClass {
        let cls = unsafe { self.system.GetTrackedDeviceClass.unwrap()(id) };
        match cls {
            sys::ETrackedDeviceClass_TrackedDeviceClass_HMD => DeviceClass::Hmd,
            sys::ETrackedDeviceClass_TrackedDeviceClass_Controller => DeviceClass::Controller,
            sys::ETrackedDeviceClass_TrackedDeviceClass_GenericTracker => DeviceClass::GenericTracker,
            sys::ETrackedDeviceClass_TrackedDeviceClass_TrackingReference => DeviceClass::TrackingReference,
            sys::ETrackedDeviceClass_TrackedDeviceClass_DisplayRedirect => DeviceClass::DisplayRedirect,
            _ => DeviceClass::Invalid,
        }
    }

    pub fn controller_role(&self, id: u32) -> ControllerRole {
        let role = unsafe { self.system.GetControllerRoleForTrackedDeviceIndex.unwrap()(id) };
        match role {
            sys::ETrackedControllerRole_TrackedControllerRole_LeftHand => ControllerRole::LeftHand,
            sys::ETrackedControllerRole_TrackedControllerRole_RightHand => ControllerRole::RightHand,
            sys::ETrackedControllerRole_TrackedControllerRole_Invalid => ControllerRole::Invalid,
            _ => ControllerRole::Other,
        }
    }

    pub fn collect_devices(&self) -> Vec<VrDeviceInfo> {
        let mut devices = Vec::new();
        for id in 0..MAX_DEVICES as u32 {
            let class = self.device_class(id);
            if class == DeviceClass::Invalid {
                continue;
            }
            let serial = self.string_property(id, sys::ETrackedDeviceProperty_Prop_SerialNumber_String);
            let model = self.string_property(id, sys::ETrackedDeviceProperty_Prop_ModelNumber_String);
            let tracking_system =
                self.string_property(id, sys::ETrackedDeviceProperty_Prop_TrackingSystemName_String);
            let controller_type =
                self.string_property(id, sys::ETrackedDeviceProperty_Prop_ControllerType_String);
            let role = if class == DeviceClass::Controller {
                self.controller_role(id)
            } else {
                ControllerRole::Invalid
            };
            devices.push(VrDeviceInfo {
                id,
                class,
                model,
                serial,
                tracking_system,
                controller_type,
                role,
            });
        }
        devices
    }

    pub fn live_chaperone_quad_count(&self) -> Option<usize> {
        let setup = self.chaperone_setup?;
        let mut count = 0u32;
        unsafe {
            setup.GetLiveCollisionBoundsInfo.unwrap()(std::ptr::null_mut(), &mut count);
        }
        Some(count as usize)
    }

    pub fn load_chaperone(&self, auto_apply: bool) -> Option<crate::config::ChaperoneConfig> {
        let setup = self.chaperone_setup?;
        unsafe {
            setup.RevertWorkingCopy.unwrap()();
            let mut count = 0u32;
            setup.GetLiveCollisionBoundsInfo.unwrap()(std::ptr::null_mut(), &mut count);
            let mut quads: Vec<sys::HmdQuad_t> = vec![std::mem::zeroed(); count as usize];
            if count > 0
                && !setup.GetLiveCollisionBoundsInfo.unwrap()(quads.as_mut_ptr(), &mut count)
            {
                quads.clear();
            }
            let mut standing: sys::HmdMatrix34_t = std::mem::zeroed();
            setup.GetWorkingStandingZeroPoseToRawTrackingPose.unwrap()(&mut standing);
            let mut sx = 0.0f32;
            let mut sz = 0.0f32;
            setup.GetWorkingPlayAreaSize.unwrap()(&mut sx, &mut sz);

            let mut geometry = Vec::with_capacity(quads.len() * 12);
            for q in &quads {
                for corner in &q.vCorners {
                    geometry.extend_from_slice(&corner.v);
                }
            }
            let mut standing_center = [0.0f32; 12];
            for r in 0..3 {
                for c in 0..4 {
                    standing_center[r * 4 + c] = standing.m[r][c];
                }
            }
            Some(crate::config::ChaperoneConfig {
                valid: true,
                auto_apply,
                play_space_size: [sx, sz],
                standing_center,
                geometry,
            })
        }
    }

    pub fn apply_chaperone(&self, chap: &crate::config::ChaperoneConfig) {
        if !chap.valid {
            return;
        }
        let Some(setup) = self.chaperone_setup else {
            return;
        };
        unsafe {
            setup.RevertWorkingCopy.unwrap()();
            let mut standing: sys::HmdMatrix34_t = std::mem::zeroed();
            for r in 0..3 {
                for c in 0..4 {
                    standing.m[r][c] = chap.standing_center[r * 4 + c];
                }
            }
            setup.SetWorkingStandingZeroPoseToRawTrackingPose.unwrap()(&mut standing);
            setup.SetWorkingPlayAreaSize.unwrap()(chap.play_space_size[0], chap.play_space_size[1]);
            let quad_count = chap.geometry.len() / 12;
            if quad_count > 0 {
                let mut quads = Vec::with_capacity(quad_count);
                for i in 0..quad_count {
                    let base = i * 12;
                    let mut q: sys::HmdQuad_t = std::mem::zeroed();
                    for c in 0..4 {
                        q.vCorners[c].v = [
                            chap.geometry[base + c * 3],
                            chap.geometry[base + c * 3 + 1],
                            chap.geometry[base + c * 3 + 2],
                        ];
                    }
                    quads.push(q);
                }
                setup.SetWorkingCollisionBoundsInfo.unwrap()(quads.as_mut_ptr(), quad_count as u32);
            } else {
                setup.SetWorkingCollisionBoundsInfo.unwrap()(std::ptr::null_mut(), 0);
            }
            setup.CommitWorkingCopy.unwrap()(sys::EChaperoneConfigFile_Live);
        }
    }
}

pub fn steamvr_config_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    steamvr_config_dir_from_vrpath(&base.join("openvr").join("openvrpaths.vrpath"))
}

fn steamvr_config_dir_from_vrpath(vrpath: &Path) -> Option<PathBuf> {
    let raw = fs::read_to_string(vrpath).ok()?;
    let root: Value = serde_json::from_str(&raw).ok()?;
    let first = root.get("config")?.as_array()?.first()?.as_str()?;
    if first.is_empty() {
        None
    } else {
        Some(PathBuf::from(first))
    }
}

fn edit_json_object_file(path: &Path, edit: impl FnOnce(&mut Map<String, Value>)) -> Result<()> {
    let mut obj = if path.exists() {
        let raw = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        if raw.trim().is_empty() {
            Map::new()
        } else {
            let parsed: Value = serde_json::from_str(&raw)
                .with_context(|| format!("parse {}", path.display()))?;
            parsed
                .as_object()
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("{} root is not a JSON object", path.display()))?
        }
    } else {
        Map::new()
    };

    edit(&mut obj);

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("create dir {}", parent.display()))?;
    }
    let serialized = serde_json::to_string_pretty(&Value::Object(obj))?;
    fs::write(path, serialized).with_context(|| format!("write {}", path.display()))?;
    Ok(())
}

fn is_spacesync_manifest_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    lower.ends_with("/spacesync/manifest.vrmanifest") || lower == "spacesync/manifest.vrmanifest"
}

pub fn write_manifest_registration_offline(exe_dir: &Path, install: bool) -> Result<()> {
    let cfg = steamvr_config_dir()
        .ok_or_else(|| anyhow::anyhow!("SteamVR config directory not found in openvrpaths.vrpath"))?;
    write_manifest_registration_in_dir(&cfg, exe_dir, install)
}

fn write_manifest_registration_in_dir(cfg: &Path, exe_dir: &Path, install: bool) -> Result<()> {
    let manifest = exe_dir.join("manifest.vrmanifest");
    let manifest_str = manifest.to_string_lossy().into_owned();

    edit_json_object_file(&cfg.join("appconfig.json"), |obj| {
        let mut paths: Vec<Value> = obj
            .get("manifest_paths")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter(|v| {
                        v.as_str()
                            .map(|s| s != manifest_str && !is_spacesync_manifest_path(s))
                            .unwrap_or(true)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if install {
            paths.push(Value::String(manifest_str.clone()));
        }
        obj.insert("manifest_paths".into(), Value::Array(paths));
    })?;

    if install {
        let vrapp = cfg.join("vrappconfig").join(format!("{APP_KEY}.vrappconfig"));
        edit_json_object_file(&vrapp, |obj| {
            obj.insert("autolaunch".into(), json!(true));
            if !obj.contains_key("last_launch_time") {
                obj.insert("last_launch_time".into(), json!("0"));
            }
        })?;
    }
    Ok(())
}

pub fn write_activate_multiple_drivers_offline() -> Result<()> {
    let cfg = steamvr_config_dir()
        .ok_or_else(|| anyhow::anyhow!("SteamVR config directory not found in openvrpaths.vrpath"))?;
    write_activate_multiple_drivers_in_dir(&cfg)
}

fn write_activate_multiple_drivers_in_dir(cfg: &Path) -> Result<()> {
    edit_json_object_file(&cfg.join("steamvr.vrsettings"), |obj| {
        let mut section = obj
            .get("steamvr")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        section.insert("activateMultipleDrivers".into(), json!(true));
        obj.insert("steamvr".into(), Value::Object(section));
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_manifest_and_settings_registration_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("spacesync-openvr-cfg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let app_dir = PathBuf::from("/tmp/SpaceSync");
        write_manifest_registration_in_dir(&tmp, &app_dir, true).unwrap();
        write_manifest_registration_in_dir(&tmp, &app_dir, true).unwrap();
        write_activate_multiple_drivers_in_dir(&tmp).unwrap();

        let appcfg: Value =
            serde_json::from_str(&fs::read_to_string(tmp.join("appconfig.json")).unwrap()).unwrap();
        let paths = appcfg["manifest_paths"].as_array().unwrap();
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].as_str().unwrap(), "/tmp/SpaceSync/manifest.vrmanifest");

        let vrapp: Value = serde_json::from_str(
            &fs::read_to_string(tmp.join("vrappconfig/Shinyflvres.SpaceSync.vrappconfig")).unwrap(),
        )
        .unwrap();
        assert_eq!(vrapp["autolaunch"], json!(true));
        assert_eq!(vrapp["last_launch_time"], json!("0"));

        let vrsettings: Value =
            serde_json::from_str(&fs::read_to_string(tmp.join("steamvr.vrsettings")).unwrap())
                .unwrap();
        assert_eq!(vrsettings["steamvr"]["activateMultipleDrivers"], json!(true));

        write_manifest_registration_in_dir(&tmp, &app_dir, false).unwrap();
        let appcfg_after: Value =
            serde_json::from_str(&fs::read_to_string(tmp.join("appconfig.json")).unwrap()).unwrap();
        assert!(appcfg_after["manifest_paths"].as_array().unwrap().is_empty());

        let _ = fs::remove_dir_all(&tmp);
    }
}
