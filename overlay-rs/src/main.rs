// SPDX-License-Identifier: AGPL-3.0-only
// OpenVR-SpaceSync Overlay (Rust + GPUI + Material Design 3).

mod calibration;
mod config;
mod i18n;
mod ipc;
mod lighthouse;
mod openvr_session;
mod protocol;
mod sound;
mod ui;
mod vr_ui;

use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use gpui::{AppContext, Bounds, Size, WindowBounds, WindowOptions, px};
use gpui_kit_material::icons::Assets;

use openvr_session::{
    OpenVrSession, SingleInstanceLock, exe_directory, steamvr_process_running,
    write_activate_multiple_drivers_offline, write_manifest_registration_offline,
};
use ui::SpaceSyncView;
use ui::state::AppStore;
use vr_ui::{OVERLAY_HEIGHT, OVERLAY_WIDTH, theme_sync};

struct CliArgs {
    desktop_forced: bool,
    handover: bool,
    install_manifest: bool,
    remove_manifest: bool,
    activate_multiple_drivers: bool,
    snapshot_dir: Option<PathBuf>,
}

fn parse_args() -> CliArgs {
    let mut out = CliArgs {
        desktop_forced: false,
        handover: false,
        install_manifest: false,
        remove_manifest: false,
        activate_multiple_drivers: false,
        snapshot_dir: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-ui" | "--ui" => out.desktop_forced = true,
            "-handover" | "--handover" => out.handover = true,
            "-installmanifest" => out.install_manifest = true,
            "-removemanifest" => out.remove_manifest = true,
            "-activatemultipledrivers" => out.activate_multiple_drivers = true,
            "--snapshot" => {
                if let Some(dir) = args.next() {
                    out.snapshot_dir = Some(PathBuf::from(dir));
                }
            }
            _ => {}
        }
    }
    out
}

fn main() {
    let cli = parse_args();
    let exe_dir = exe_directory();

    if let Some(dir) = cli.snapshot_dir {
        if let Err(err) = vr_ui::run_snapshots(&dir) {
            eprintln!("Snapshot failed: {err:#}");
            std::process::exit(1);
        }
        return;
    }

    if cli.install_manifest || cli.remove_manifest || cli.activate_multiple_drivers {
        let live_vr = if steamvr_process_running() {
            OpenVrSession::init_background().ok()
        } else {
            None
        };
        let mut failed = false;

        if cli.install_manifest {
            let res = if let Some(ref vr) = live_vr {
                vr.install_manifest_cli(&exe_dir)
                    .or_else(|_| write_manifest_registration_offline(&exe_dir, true))
            } else {
                write_manifest_registration_offline(&exe_dir, true)
            };
            if let Err(e) = res {
                eprintln!("installmanifest failed: {e:#}");
                failed = true;
            }
        }
        if cli.remove_manifest {
            let res = if let Some(ref vr) = live_vr {
                vr.remove_manifest_cli(&exe_dir)
                    .or_else(|_| write_manifest_registration_offline(&exe_dir, false))
            } else {
                write_manifest_registration_offline(&exe_dir, false)
            };
            if let Err(e) = res {
                eprintln!("removemanifest failed: {e:#}");
                failed = true;
            }
        }
        if cli.activate_multiple_drivers {
            let res = if let Some(ref vr) = live_vr {
                vr.activate_multiple_drivers()
                    .or_else(|_| write_activate_multiple_drivers_offline())
            } else {
                write_activate_multiple_drivers_offline()
            };
            if let Err(e) = res {
                eprintln!("activatemultipledrivers failed: {e:#}");
                failed = true;
            }
        }
        if failed {
            std::process::exit(1);
        }
        return;
    }

    let want_vr = !cli.desktop_forced && (cli.handover || steamvr_process_running());
    let Some(_instance_lock) = SingleInstanceLock::acquire(cli.handover || want_vr) else {
        lighthouse::note("second launch: another instance is running, exiting");
        return;
    };

    let stop_flag = Arc::new(AtomicBool::new(false));

    // Keep VR_Init, overlay event polling, and VR_Shutdown on a single dedicated thread.
    let (vr_startup, vr_running) = if cli.desktop_forced {
        (None, false)
    } else {
        let (init_tx, init_rx) = std::sync::mpsc::sync_channel::<bool>(1);
        let (store_tx, store_rx) = std::sync::mpsc::sync_channel::<Arc<AppStore>>(1);
        let stop = stop_flag.clone();
        let dir = exe_dir.clone();
        let is_handover = cli.handover;
        let handle = std::thread::Builder::new()
            .name("spacesync-vr-overlay".into())
            .spawn(move || {
                let attempts = if is_handover { 20 } else { 1 };
                let mut session = None;
                for i in 0..attempts {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    match OpenVrSession::init_background() {
                        Ok(vr) => {
                            session = Some(vr);
                            break;
                        }
                        Err(_) if i + 1 < attempts => {
                            std::thread::sleep(Duration::from_millis(500));
                        }
                        Err(_) => {}
                    }
                }
                let Some(vr) = session else {
                    let _ = init_tx.send(false);
                    return;
                };
                let _ = vr.activate_multiple_drivers();
                vr.ensure_manifest_and_autolaunch(&dir);
                let _ = init_tx.send(true);
                if let Ok(st) = store_rx.recv() {
                    vr_ui::run_dashboard_overlay(vr, dir, st, stop);
                }
            })
            .expect("spawn VR overlay thread");

        let ok = init_rx.recv().unwrap_or(false);
        if ok {
            (Some((handle, store_tx)), true)
        } else {
            let _ = handle.join();
            (None, false)
        }
    };

    if vr_running {
        lighthouse::note(if cli.handover {
            "started (SteamVR mode, handover from desktop instance)"
        } else {
            "started (SteamVR mode)"
        });
    } else {
        lighthouse::note(if cli.desktop_forced {
            "started (desktop mode, forced by -ui)"
        } else {
            "started (desktop mode, SteamVR not available)"
        });
    }

    let store = Arc::new(AppStore::new(vr_running));
    let vr_thread = vr_startup.map(|(handle, store_tx)| {
        let _ = store_tx.send(store.clone());
        handle
    });

    // If started in desktop mode without -ui, watch for SteamVR startup and hand over cleanly.
    let handover_watcher = if !vr_running && !cli.desktop_forced {
        let stop = stop_flag.clone();
        Some(
            std::thread::Builder::new()
                .name("spacesync-vr-probe".into())
                .spawn(move || {
                    while !stop.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_secs(5));
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        if steamvr_process_running()
                            && let Ok(exe) = std::env::current_exe()
                                && std::process::Command::new(exe)
                                    .arg("-handover")
                                    .spawn()
                                    .is_ok()
                                {
                                    lighthouse::note("steamvr detected, handing over to full-mode instance");
                                    stop.store(true, Ordering::Relaxed);
                                    break;
                                }
                    }
                })
                .ok(),
        )
    } else {
        None
    };

    // Main thread: native GPUI desktop window.
    let initial = store.snapshot();
    let store_main = store.clone();
    let stop_main = stop_flag.clone();

    gpui_kit::application()
        .with_assets(Assets::new())
        .run(move |cx| {
            gpui_kit::init(cx);
            gpui_kit_material::init(cx);
            theme_sync::init_theme(initial.theme_mode, initial.ui_scale, cx);

            let bounds = Bounds::centered(
                None,
                Size {
                    width: px(OVERLAY_WIDTH),
                    height: px(OVERLAY_HEIGHT),
                },
                cx,
            );
            let opts = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("SpaceSync".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            let store_for_win = store_main.clone();
            let stop_for_win = stop_main.clone();
            let win = gpui_kit::open_window(opts, cx, move |window, cx| {
                let view = cx.new(|cx| SpaceSyncView::new(store_for_win.clone(), false, window, cx));
                let weak_view = view.downgrade();
                let st_poll = store_for_win.clone();
                let stop_poll = stop_for_win.clone();

                // Sync store changes (from VR overlay / calibration ticks) into the desktop view.
                window
                    .spawn(cx, async move |cx| {
                        let mut last_ver = st_poll.version();
                        let mut last_theme_gen = theme_sync::desktop_generation();
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(33))
                                .await;
                            if stop_poll.load(Ordering::Relaxed) {
                                let _ = cx.update(|_, cx| cx.quit());
                                break;
                            }
                            let ver = st_poll.version();
                            let theme_gen = theme_sync::desktop_generation();
                            let theme_changed = theme_gen != last_theme_gen;
                            if ver != last_ver || theme_changed {
                                last_ver = ver;
                                last_theme_gen = theme_gen;
                                let _ = cx.update(|window, cx| {
                                    let _ = weak_view.update(cx, |this, cx| {
                                        this.sync_from_store(cx);
                                        if theme_changed {
                                            this.apply_theme_transition(window, cx);
                                        }
                                    });
                                });
                            }
                        }
                    })
                    .detach();

                view
            });

            if let Err(err) = win {
                eprintln!("Failed to open desktop window: {err:#}");
                cx.quit();
            }
        });

    stop_flag.store(true, Ordering::Relaxed);
    if let Some(handle) = vr_thread {
        let _ = handle.join();
    }
    let _ = handover_watcher;
}
