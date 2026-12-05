// SPDX-License-Identifier: AGPL-3.0-only
// Offscreen GPUI (VrPlatform) + SteamVR Dashboard Overlay loop + PNG snapshot runner.

pub mod platform;
pub mod theme_sync;
pub mod vulkan;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use gpui::{
    AppContext, Bounds, Modifiers, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, PlatformInput, Point, ScrollDelta, ScrollEvent, Size, Styled,
    WindowBackgroundAppearance, WindowBounds, WindowOptions, px,
};
use gpui_kit_material::icons::Assets;

use crate::config::ThemePreference;
use crate::lighthouse;
use crate::openvr_session::{OpenVrSession, OverlayEvent};
use crate::ui::SpaceSyncView;
use crate::ui::state::{AppStore, Tab, UiSnapshot};

use platform::{VrPlatform, set_next_window_scale, window_ctl};
use vulkan::VulkanOverlayBridge;

pub const OVERLAY_WIDTH: f32 = 1080.0;
pub const OVERLAY_HEIGHT: f32 = 700.0;
pub const OVERLAY_SCALE: f32 = 1.5;

thread_local! {
    static VR_APP: RefCell<Option<gpui::AsyncApp>> = const { RefCell::new(None) };
    static VR_PLATFORM: RefCell<Option<Rc<VrPlatform>>> = const { RefCell::new(None) };
}

fn run_vr_gpui(pref: ThemePreference, scale: f32, body: impl FnOnce() + 'static) {
    let plat = VrPlatform::new(Box::new(body));
    VR_PLATFORM.with_borrow_mut(|p| *p = Some(plat.clone()));
    gpui::Application::with_platform(plat)
        .with_assets(Assets::new())
        .run(move |cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
            theme_sync::init_theme(pref, scale, cx);
            VR_APP.with_borrow_mut(|a| *a = Some(cx.to_async()));
        });
    VR_APP.with_borrow_mut(|a| *a = None);
    VR_PLATFORM.with_borrow_mut(|p| *p = None);
}

fn pump_vr_gpui() {
    VR_PLATFORM.with_borrow(|p| {
        if let Some(plat) = p {
            plat.dispatcher.drain_main();
        }
    });
}

fn with_vr_app<R>(f: impl FnOnce(&mut gpui::App) -> R) -> R {
    let app = VR_APP
        .with_borrow(Clone::clone)
        .expect("VR GPUI app not initialized");
    app.update(f)
}

/// Runs the SteamVR Dashboard Overlay loop on a dedicated thread using VrPlatform + Vulkan.
pub fn run_dashboard_overlay(
    mut vr: OpenVrSession,
    exe_dir: std::path::PathBuf,
    store: Arc<AppStore>,
    stop_flag: Arc<AtomicBool>,
) {
    if let Err(err) = vr.create_dashboard_overlay(&exe_dir, OVERLAY_WIDTH, OVERLAY_HEIGHT) {
        lighthouse::note(&format!("Failed to create dashboard overlay: {err:#}"));
    }

    let snap = store.snapshot();
    let pref = snap.theme_mode;
    let text_scale = snap.ui_scale;

    run_vr_gpui(pref, text_scale, move || {
        let mut vk_bridge = VulkanOverlayBridge::new(
            &vr,
            (OVERLAY_WIDTH * OVERLAY_SCALE) as u32,
            (OVERLAY_HEIGHT * OVERLAY_SCALE) as u32,
        )
        .ok();
        if vk_bridge.is_none() {
            lighthouse::note("Vulkan overlay bridge unavailable, falling back to SetOverlayRaw");
        }

        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: px(OVERLAY_WIDTH),
                height: px(OVERLAY_HEIGHT),
            },
        };
        let store_for_view = store.clone();
        let (handle, view_entity) = with_vr_app(|cx| {
            set_next_window_scale(OVERLAY_SCALE);
            let mut inner_view = None;
            let win = cx
                .open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        window_background: WindowBackgroundAppearance::Transparent,
                        titlebar: None,
                        ..Default::default()
                    },
                    |window, cx| {
                        let v = cx.new(|cx| SpaceSyncView::new(store_for_view, true, window, cx));
                        inner_view = Some(v.clone());
                        cx.new(|cx| {
                            gpui_kit::base::Root::new(v, window, cx)
                                .bg(gpui::transparent_black())
                        })
                    },
                )
                .expect("open offscreen VR window");
            (win.into(), inner_view.unwrap())
        });

        let ctl = window_ctl(handle).expect("window_ctl for VR window");
        let mut last_serial = 0u64;
        let mut last_version = 0u64;
        let mut last_pref = pref;
        let mut last_scale = text_scale;
        let mut last_theme_gen = theme_sync::desktop_generation();
        let mut was_over_control = false;
        let mut pressed_button: Option<MouseButton> = None;
        let mut last_pos = Point {
            x: px(-1.0),
            y: px(-1.0),
        };

        while !stop_flag.load(Ordering::Relaxed) {
            let turn = Instant::now();

            if vr.poll_system_quit() {
                lighthouse::note("SteamVR requested quit");
                stop_flag.store(true, Ordering::Relaxed);
                break;
            }

            let active = vr.is_dashboard_active();
            for ev in vr.poll_overlay_events() {
                match ev {
                    OverlayEvent::MouseMove { x, y } => {
                        let pos = Point {
                            x: px(x),
                            y: px(OVERLAY_HEIGHT - y),
                        };
                        last_pos = pos;
                        ctl.set_hovered(true);
                        ctl.input(PlatformInput::MouseMove(MouseMoveEvent {
                            position: pos,
                            pressed_button,
                            modifiers: Modifiers::none(),
                        }));
                    }
                    OverlayEvent::MouseDown { x, y, button } => {
                        let pos = Point {
                            x: px(x),
                            y: px(OVERLAY_HEIGHT - y),
                        };
                        let btn = map_vr_button(button);
                        last_pos = pos;
                        ctl.set_hovered(true);
                        ctl.input(PlatformInput::MouseMove(MouseMoveEvent {
                            position: pos,
                            pressed_button,
                            modifiers: Modifiers::none(),
                        }));
                        pressed_button = Some(btn);
                        ctl.input(PlatformInput::MouseDown(MouseDownEvent {
                            button: btn,
                            position: pos,
                            modifiers: Modifiers::none(),
                            click_count: 1,
                            first_mouse: false,
                        }));
                    }
                    OverlayEvent::MouseUp { x, y, button } => {
                        let pos = Point {
                            x: px(x),
                            y: px(OVERLAY_HEIGHT - y),
                        };
                        let btn = map_vr_button(button);
                        if pressed_button == Some(btn) {
                            pressed_button = None;
                        }
                        last_pos = pos;
                        ctl.input(PlatformInput::MouseUp(MouseUpEvent {
                            button: btn,
                            position: pos,
                            modifiers: Modifiers::none(),
                            click_count: 1,
                        }));
                    }
                    OverlayEvent::ScrollDiscrete { x, y } => {
                        ctl.input(PlatformInput::Scroll(ScrollEvent {
                            position: last_pos,
                            delta: ScrollDelta::Pixels(Point {
                                x: px(x * 48.0),
                                y: px(y * 48.0),
                            }),
                            modifiers: Modifiers::none(),
                            touch_phase: gpui::TouchPhase::Moved,
                            source: gpui::ScrollSource::default(),
                        }));
                    }
                    OverlayEvent::MouseLeave => {
                        pressed_button = None;
                        ctl.input(PlatformInput::MouseMove(MouseMoveEvent {
                            position: Point {
                                x: px(-1.0),
                                y: px(-1.0),
                            },
                            pressed_button: None,
                            modifiers: Modifiers::none(),
                        }));
                        ctl.input(PlatformInput::MouseExited(MouseExitEvent {
                            position: Point {
                                x: px(-1.0),
                                y: px(-1.0),
                            },
                            pressed_button: None,
                            modifiers: Modifiers::none(),
                        }));
                        ctl.set_hovered(false);
                    }
                    OverlayEvent::Quit => {
                        stop_flag.store(true, Ordering::Relaxed);
                    }
                    OverlayEvent::Other => {}
                }
            }

            // Sync core state & calibration tick.
            store.tick_vr(&vr);

            let ver = store.version();
            let cur_snap = store.snapshot();
            let theme_gen = theme_sync::desktop_generation();
            if cur_snap.theme_mode != last_pref
                || (cur_snap.ui_scale - last_scale).abs() > 0.001
                || theme_gen != last_theme_gen
            {
                last_pref = cur_snap.theme_mode;
                last_scale = cur_snap.ui_scale;
                last_theme_gen = theme_gen;
                with_vr_app(|cx| {
                    theme_sync::init_theme(last_pref, last_scale, cx);
                    cx.refresh_windows();
                });
            }

            if ver != last_version {
                last_version = ver;
                with_vr_app(|cx| {
                    view_entity.update(cx, |view, cx| {
                        view.sync_from_store(cx);
                    });
                });
            }

            pump_vr_gpui();

            if active {
                let drew = ctl.tick();
                let over = platform::pointer_over_control();
                if over && !was_over_control {
                    vr.trigger_haptic();
                }
                was_over_control = over;

                let serial = ctl.serial();
                if drew && serial != last_serial {
                    last_serial = serial;
                    ctl.with_frame(|frame| {
                        if let Some(img) = frame {
                            let res = if let Some(ref mut bridge) = vk_bridge {
                                bridge.upload_and_submit(&vr, &img.pixels, img.width, img.height)
                            } else {
                                vr.submit_raw_rgba(&img.pixels, img.width, img.height)
                            };
                            if let Err(err) = res {
                                lighthouse::note(&format!("Overlay submit error: {err:#}"));
                            }
                        }
                    });
                }
            }

            let target = if active || store.is_calibrating_or_editing() {
                Duration::from_millis(11)
            } else {
                Duration::from_millis(50)
            };
            if let Some(sleep_for) = target.checked_sub(turn.elapsed()) {
                std::thread::sleep(sleep_for);
            }
        }
    });
}

fn map_vr_button(btn: u32) -> MouseButton {
    if (btn & 2) != 0 {
        MouseButton::Right
    } else if (btn & 4) != 0 {
        MouseButton::Middle
    } else {
        MouseButton::Left
    }
}

/// Renders every SpaceSync screen headlessly to PNGs for visual verification without SteamVR.
pub fn run_snapshots(out_dir: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(out_dir)?;
    let out_dir = out_dir.to_path_buf();

    run_vr_gpui(ThemePreference::Dark, 1.0, move || {
        let store = Arc::new(AppStore::new_mock(ThemePreference::Dark));
        let bounds = Bounds {
            origin: Point::default(),
            size: Size {
                width: px(OVERLAY_WIDTH),
                height: px(OVERLAY_HEIGHT),
            },
        };
        let store_for_view = store.clone();
        let (handle, view_entity) = with_vr_app(|cx| {
            set_next_window_scale(1.5);
            let mut inner = None;
            let win = cx
                .open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(bounds)),
                        window_background: WindowBackgroundAppearance::Transparent,
                        titlebar: None,
                        ..Default::default()
                    },
                    |window, cx| {
                        let v = cx.new(|cx| SpaceSyncView::new(store_for_view, false, window, cx));
                        inner = Some(v.clone());
                        cx.new(|cx| {
                            gpui_kit::base::Root::new(v, window, cx)
                                .bg(gpui::transparent_black())
                        })
                    },
                )
                .expect("open snapshot window");
            (win.into(), inner.unwrap())
        });
        let ctl = window_ctl(handle).expect("window_ctl");

        type ShotFn = fn(&mut UiSnapshot);
        let shots: &[(&str, ShotFn)] = &[
            ("calibration", |s| { s.tab = Tab::Calibration; s.edit_view = false; s.wizard_open = false; s.confirm_remove = false; }),
            ("edit", |s| { s.tab = Tab::Calibration; s.edit_view = true; s.wizard_open = false; s.confirm_remove = false; }),
            ("wizard", |s| { s.tab = Tab::Calibration; s.edit_view = false; s.wizard_open = true; s.confirm_remove = false; }),
            ("preview", |s| { s.tab = Tab::Preview; s.edit_view = false; s.wizard_open = false; s.confirm_remove = false; }),
            ("smoothing", |s| { s.tab = Tab::Smoothing; s.edit_view = false; s.wizard_open = false; s.confirm_remove = false; }),
            ("basestations", |s| { s.tab = Tab::Basestations; s.edit_view = false; s.wizard_open = false; s.confirm_remove = false; }),
            ("settings", |s| { s.tab = Tab::Settings; s.edit_view = false; s.wizard_open = false; s.confirm_remove = false; }),
        ];

        for (mode_name, pref) in [
            ("dark", ThemePreference::Dark),
            ("light", ThemePreference::Light),
        ] {
            store.mutate_mock(|snap| snap.theme_mode = pref);
            with_vr_app(|cx| {
                theme_sync::init_theme(pref, 1.0, cx);
                cx.refresh_windows();
            });
            for (name, mutate) in shots {
                store.mutate_mock(*mutate);
                with_vr_app(|cx| {
                    view_entity.update(cx, |v, cx| v.sync_from_store(cx));
                });
                // Let spring / dialog / page transitions settle completely before capturing.
                let settle_start = Instant::now();
                while settle_start.elapsed() < Duration::from_millis(550) {
                    pump_vr_gpui();
                    ctl.tick();
                    std::thread::sleep(Duration::from_millis(16));
                }
                pump_vr_gpui();
                ctl.tick();

                let path = out_dir.join(format!("{mode_name}_{name}.png"));
                ctl.with_frame(|frame| {
                    if let Some(img) = frame {
                        let mut straight = img.pixels.clone();
                        for px_rgba in straight.as_chunks_mut::<4>().0 {
                            let a = px_rgba[3] as u32;
                            if a > 0 && a < 255 {
                                px_rgba[0] = ((px_rgba[0] as u32 * 255 + a / 2) / a).min(255) as u8;
                                px_rgba[1] = ((px_rgba[1] as u32 * 255 + a / 2) / a).min(255) as u8;
                                px_rgba[2] = ((px_rgba[2] as u32 * 255 + a / 2) / a).min(255) as u8;
                            }
                        }
                        if let Some(buf) = image::RgbaImage::from_raw(img.width, img.height, straight) {
                            let _ = buf.save(&path);
                            eprintln!("saved {}", path.display());
                        }
                    }
                });
            }
        }
    });
    Ok(())
}
