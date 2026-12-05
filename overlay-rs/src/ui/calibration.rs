// SPDX-License-Identifier: AGPL-3.0-only
// Calibration tab, Edit Calibration sub-view, Calibration Wizard & Remove Confirmation dialogs.

use std::sync::Arc;

use gpui::{AnyElement, ClickEvent, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, px};
use gpui_kit::prelude::*;
use gpui_kit_material::{icons::Symbol, prelude::*, tokens::elevation};

use crate::calibration::CalibrationState;
use crate::i18n::{Lang, tr, tr_dyn};
use crate::ui::SpaceSyncView;
use crate::ui::state::{AppStore, UiSnapshot};

struct StatusInfo {
    headline: &'static str,
    detail: String,
    kind: StatusKind,
}

fn build_status(snap: &UiSnapshot) -> StatusInfo {
    if !snap.vr_running {
        return StatusInfo {
            headline: "Start SteamVR to calibrate",
            detail: String::new(),
            kind: StatusKind::Neutral,
        };
    }
    if !snap.driver_connected {
        return StatusInfo {
            headline: "SpaceSync driver not loaded",
            detail: tr(snap.language, "Restart SteamVR and enable the SpaceSync add-on").into(),
            kind: StatusKind::Danger,
        };
    }
    if !snap.profile.valid_profile {
        return StatusInfo {
            headline: "No calibration yet",
            detail: tr(snap.language, "Click the circle to calibrate").into(),
            kind: StatusKind::Neutral,
        };
    }
    if snap.profile.follow_slam_hmd && snap.profile.no_head_tracker {
        return StatusInfo {
            headline: "HMD Driven, one-time calibration",
            detail: tr(snap.language, "no running alignment").into(),
            kind: StatusKind::Success,
        };
    }
    if !snap.tracker_connected {
        return StatusInfo {
            headline: "Headset tracker not connected",
            detail: snap.profile.tracker_serial.clone(),
            kind: StatusKind::Warning,
        };
    }
    if snap.profile.calibrated_no_tracker && !snap.profile.no_head_tracker {
        return StatusInfo {
            headline: "Calibrated without a head tracker",
            detail: tr(snap.language, "Calibrate again with the tracker on your head").into(),
            kind: StatusKind::Warning,
        };
    }
    if !snap.cal_enabled {
        return StatusInfo {
            headline: "Override disabled",
            detail: tr(snap.language, "HMD tracking system changed?").into(),
            kind: StatusKind::Warning,
        };
    }
    StatusInfo {
        headline: if snap.profile.follow_slam_hmd {
            "HMD Driven active"
        } else {
            "Lighthouse Driven active"
        },
        detail: snap.profile.tracker_serial.clone(),
        kind: StatusKind::Success,
    }
}

pub fn render_calibration(
    snap: &UiSnapshot,
    store: &Arc<AppStore>,
    cx: &mut Context<SpaceSyncView>,
) -> AnyElement {
    if snap.edit_view {
        return render_edit(snap, store, cx);
    }

    let lang = snap.language;
    let calibrated = snap.profile.valid_profile;
    let vr_ready = snap.vr_running;
    let status = build_status(snap);

    let store_cal = store.clone();
    let store_edit = store.clone();
    let store_rm = store.clone();

    let hero_bg = if calibrated {
        color(ColorRole::PRIMARY_CONTAINER)
    } else {
        color(ColorRole::SURFACE_CONTAINER_HIGH)
    };
    let hero_fg = if calibrated {
        color(ColorRole::ON_PRIMARY_CONTAINER)
    } else {
        color(ColorRole::ON_SURFACE)
    };
    let hero_border = if calibrated {
        color(ColorRole::PRIMARY)
    } else {
        color(ColorRole::OUTLINE_VARIANT)
    };

    let hmd_serial = snap
        .hmd_serial
        .clone()
        .unwrap_or_else(|| tr(lang, "not detected").to_string());
    let hmd_sys = snap.hmd_system.clone().unwrap_or_default();

    let hero_circle = div()
        .id("calibration-hero")
        .w(rem(320.))
        .h(rem(320.))
        .rounded_full()
        .bg(hero_bg)
        .border_2()
        .border_color(hero_border)
        .shadow(elevation::level2())
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(rem(8.))
        .px(rem(28.))
        .when(vr_ready, |el| {
            el.cursor_pointer()
                .hover(|s| s.border_color(color(ColorRole::PRIMARY)).shadow(elevation::level3()))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    store_cal.start_calibration();
                    this.sync_from_store(cx);
                }))
        })
        .child(
            if calibrated {
                Symbol::CHECK_CIRCLE
                    .icon()
                    .filled(true)
                    .component()
                    .size(rem(42.))
                    .text_color(color(ColorRole::PRIMARY))
            } else {
                Symbol::TRACK_CHANGES
                    .icon()
                    .component()
                    .size(rem(42.))
                    .text_color(color(ColorRole::PRIMARY))
            },
        )
        .child(
            div()
                .text_size(rem(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(hero_fg)
                .child(tr(lang, if calibrated { "Calibrated" } else { "Calibrate" })),
        )
        .child(
            div()
                .text_size(rem(12.5))
                .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                .child(tr(
                    lang,
                    if !vr_ready {
                        "Start SteamVR to calibrate"
                    } else if calibrated {
                        "Click to calibrate again"
                    } else {
                        "Click to start"
                    },
                )),
        )
        .child(
            div()
                .w(rem(140.))
                .h(px(1.))
                .my(rem(6.))
                .bg(color(ColorRole::OUTLINE_VARIANT)),
        )
        .child(
            div()
                .text_size(rem(11.5))
                .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                .child(format!("{}  {}", tr(lang, "HMD"), hmd_serial)),
        )
        .when(!hmd_sys.is_empty(), |el| {
            el.child(
                div()
                    .text_size(rem(11.))
                    .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                    .child(hmd_sys),
            )
        })
        .child(
            div().mt(rem(4.)).child(
                status_chip(status.kind)
                    .child(tr(lang, status.headline)),
            ),
        )
        .when(!status.detail.is_empty(), |el| {
            el.child(
                div()
                    .text_size(rem(11.))
                    .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                    .child(status.detail),
            )
        });

    let actions = div()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(rem(12.))
        .child(
            MaterialButton::new("edit-cal")
                .variant(ButtonVariant::Tonal)
                .icon(Symbol::TUNE)
                .disabled(!calibrated)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    store_edit.set_edit_view(true);
                    this.sync_from_store(cx);
                }))
                .child(tr(lang, "Edit Calibration")),
        )
        .child(
            MaterialButton::new("remove-cal")
                .variant(ButtonVariant::Outlined)
                .icon(Symbol::DELETE_OUTLINE)
                .disabled(!calibrated)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    store_rm.set_confirm_remove(true);
                    this.sync_from_store(cx);
                }))
                .child(tr(lang, "Remove Calibration")),
        );

    let mount_warning = if calibrated && snap.driver_status.mount_shift_suspected {
        Some(notice_banner(
            "mount-shift-warning",
            NoticeKind::Warning,
            format!(
                "The head tracker seems to have moved on the headset ({:.1} deg / {:.1} cm). A fresh calibration is the clean fix.",
                snap.driver_status.tilt_deg,
                snap.driver_status.translation_deviation_m * 100.0
            ),
        ))
    } else {
        None
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(rem(22.))
        .py(rem(12.))
        .child(hero_circle)
        .child(actions)
        .children(mount_warning)
        .into_any_element()
}

fn render_edit(
    snap: &UiSnapshot,
    store: &Arc<AppStore>,
    cx: &mut Context<SpaceSyncView>,
) -> AnyElement {
    let lang = snap.language;
    let hmd_driven = snap.profile.follow_slam_hmd && !snap.profile.no_head_tracker;
    let step = snap.edit_step;

    let store_back = store.clone();
    let store_save = store.clone();
    let store_step = store.clone();

    let step_key = if (step - 0.01).abs() < 1e-4 {
        "0.01"
    } else if (step - 1.0).abs() < 1e-4 {
        "1.0"
    } else {
        "0.1"
    };

    let header = div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            MaterialButton::new("edit-back")
                .variant(ButtonVariant::Text)
                .icon(Symbol::ARROW_BACK)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    store_back.set_edit_view(false);
                    this.sync_from_store(cx);
                }))
                .child(tr(lang, "Back")),
        )
        .child(
            ConnectedButtonGroup::new("edit-step", "Step size")
                .options([("0.01", "0.01"), ("0.1", "0.1"), ("1.0", "1.0")])
                .selected(step_key)
                .on_change(cx.listener(move |this, val: &SharedString, _, cx| {
                    let s = match val.as_ref() {
                        "0.01" => 0.01,
                        "1.0" => 1.0,
                        _ => 0.1,
                    };
                    store_step.set_edit_step(s);
                    this.sync_from_store(cx);
                })),
        )
        .child(
            MaterialButton::new("edit-save")
                .variant(ButtonVariant::Filled)
                .icon(Symbol::SAVE)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    store_save.save_edit();
                    this.sync_from_store(cx);
                }))
                .child(tr(lang, "Save Profile")),
        );

    let fields: [(&str, &str, f64, &str, bool); 8] = [
        ("yaw", tr(lang, "Yaw"), snap.profile.calibrated_rotation[1], "°", hmd_driven),
        ("pitch", tr(lang, "Pitch"), snap.profile.calibrated_rotation[2], "°", false),
        ("roll", tr(lang, "Roll"), snap.profile.calibrated_rotation[0], "°", false),
        ("x", "X", snap.profile.calibrated_translation[0], " cm", hmd_driven),
        ("y", "Y", snap.profile.calibrated_translation[1], " cm", hmd_driven),
        ("z", "Z", snap.profile.calibrated_translation[2], " cm", hmd_driven),
        ("scale", tr(lang, "Scale"), snap.profile.calibrated_scale, "x", false),
        ("hmd_scale", tr(lang, "HMD Scale"), snap.profile.hmd_scale, "x", false),
    ];

    let view_weak = cx.weak_entity();
    let mut group = TileGroup::new("edit-fields", tr(lang, "Edit Calibration"));
    for (id, label, value, unit, disabled) in fields {
        let store_dec = store.clone();
        let store_inc = store.clone();
        let view_dec = view_weak.clone();
        let view_inc = view_weak.clone();
        let field_dec = id.to_string();
        let field_inc = id.to_string();
        let val_str = if id == "scale" || id == "hmd_scale" {
            format!("{value:.4}{unit}")
        } else {
            format!("{value:.2}{unit}")
        };
        let label_str = label.to_string();

        group = group.tile(move |_corners| {
            let store_dec = store_dec.clone();
            let store_inc = store_inc.clone();
            let view_dec = view_dec.clone();
            let view_inc = view_inc.clone();
            let field_dec = field_dec.clone();
            let field_inc = field_inc.clone();
            let val_str = val_str.clone();
            let label_str = label_str.clone();
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .px(rem(16.))
                .py(rem(10.))
                .child(
                    div()
                        .text_size(rem(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if disabled {
                            color(ColorRole::ON_SURFACE_VARIANT)
                        } else {
                            color(ColorRole::ON_SURFACE)
                        })
                        .child(label_str),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(10.))
                        .child(
                            IconButton::new(SharedString::from(format!("dec-{id}")), Symbol::REMOVE, "Decrease")
                                .variant(IconButtonVariant::Tonal)
                                .disabled(disabled)
                                .on_click(move |_, _, cx| {
                                    store_dec.adjust_calibration_field(&field_dec, -step);
                                    let _ = view_dec.update(cx, |this, cx| this.sync_from_store(cx));
                                }),
                        )
                        .child(
                            div()
                                .w(rem(92.))
                                .text_center()
                                .text_size(rem(13.5))
                                .text_color(color(ColorRole::ON_SURFACE))
                                .child(val_str),
                        )
                        .child(
                            IconButton::new(SharedString::from(format!("inc-{id}")), Symbol::ADD, "Increase")
                                .variant(IconButtonVariant::Tonal)
                                .disabled(disabled)
                                .on_click(move |_, _, cx| {
                                    store_inc.adjust_calibration_field(&field_inc, step);
                                    let _ = view_inc.update(cx, |this, cx| this.sync_from_store(cx));
                                }),
                        ),
                )
                .into_any_element()
        });
    }

    div()
        .w_full()
        .max_w(rem(760.))
        .flex()
        .flex_col()
        .gap(rem(16.))
        .child(header)
        .when(hmd_driven, |el| {
            el.child(notice_banner(
                "edit-hmd-note",
                NoticeKind::Info,
                tr(
                    lang,
                    "Greyed out fields do nothing in HMD Driven mode: the runtime alignment measures yaw and position against your head every frame and undoes those edits within a few seconds. Switch to Lighthouse Driven to use them.",
                ),
            ))
        })
        .child(group)
        .into_any_element()
}

pub fn render_wizard_dialog(
    snap: &UiSnapshot,
    store: &Arc<AppStore>,
    cx: &mut Context<SpaceSyncView>,
) -> impl IntoElement {
    let lang = snap.language;
    let running = matches!(
        snap.cal_state,
        CalibrationState::Begin | CalibrationState::Detect | CalibrationState::Sampling
    );

    let (counter, title, symbol, progress): (String, &'static str, Symbol, Option<f32>) =
        match snap.cal_state {
            CalibrationState::Begin => (
                tr(lang, "Starting").into(),
                "Starting calibration",
                Symbol::TRACK_CHANGES,
                None,
            ),
            CalibrationState::Detect => (
                tr(lang, "Detecting tracker").into(),
                "Move your head around",
                Symbol::ROTATE_90_DEGREES_CCW,
                Some(snap.progress_fraction),
            ),
            CalibrationState::Sampling => {
                let steps: [(&str, Symbol); 8] = [
                    ("Look left", Symbol::ARROW_BACK),
                    ("Look straight ahead", Symbol::CENTER_FOCUS_STRONG),
                    ("Look right", Symbol::ARROW_FORWARD),
                    ("Look straight ahead", Symbol::CENTER_FOCUS_STRONG),
                    ("Look up", Symbol::ARROW_UPWARD),
                    ("Look straight ahead", Symbol::CENTER_FOCUS_STRONG),
                    ("Look down", Symbol::ARROW_DOWNWARD),
                    ("Look straight ahead", Symbol::CENTER_FOCUS_STRONG),
                ];
                let idx = (snap.sequence_step.max(0) as usize) % steps.len();
                (
                    format!("{} / {}", snap.sequence_step + 1, snap.sequence_steps),
                    steps[idx].0,
                    steps[idx].1,
                    Some(snap.progress_fraction),
                )
            }
            _ => {
                if snap.last_calibration_ok {
                    (
                        tr(lang, "Complete").into(),
                        "Done",
                        Symbol::CHECK_CIRCLE,
                        Some(1.0),
                    )
                } else {
                    (
                        tr(lang, "Aborted").into(),
                        "Calibration failed",
                        Symbol::ERROR,
                        Some(0.0),
                    )
                }
            }
        };

    let store_cancel = store.clone();
    let store_done = store.clone();
    let store_dismiss = store.clone();
    let view_dismiss = cx.weak_entity();

    let mut dlg = MaterialDialog::new("calibration-wizard")
        .modal(snap.wizard_open)
        .headline(format!("{} — {}", tr(lang, "Calibration"), counter))
        .content(
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(rem(16.))
                .py(rem(12.))
                .child(
                    symbol
                        .icon()
                        .component()
                        .size(rem(48.))
                        .text_color(if !running && !snap.last_calibration_ok {
                            color(ColorRole::ERROR)
                        } else {
                            color(ColorRole::PRIMARY)
                        }),
                )
                .child(
                    div()
                        .text_size(rem(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color(ColorRole::ON_SURFACE))
                        .child(tr(lang, title)),
                )
                .child(
                    div().w_full().child(
                        LinearProgress::new("wizard-progress", "Calibration progress")
                            .value(progress),
                    ),
                )
                .when(!snap.status_message.is_empty(), |el| {
                    el.child(
                        div()
                            .w_full()
                            .text_size(rem(12.5))
                            .text_color(if !running && !snap.last_calibration_ok {
                                color(ColorRole::ERROR)
                            } else {
                                color(ColorRole::ON_SURFACE_VARIANT)
                            })
                            .child(tr_dyn(lang, &snap.status_message).to_string()),
                    )
                }),
        )
        .action(
            MaterialButton::new("wizard-cancel")
                .variant(ButtonVariant::Text)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    store_cancel.cancel_or_close_wizard();
                    this.sync_from_store(cx);
                }))
                .child(tr(lang, if running { "Cancel" } else { "Close" })),
        )
        .on_dismiss(move |_, cx| {
            store_dismiss.cancel_or_close_wizard();
            let _ = view_dismiss.update(cx, |this, cx| this.sync_from_store(cx));
        });

    if !running && snap.last_calibration_ok {
        dlg = dlg.action(
            MaterialButton::new("wizard-done")
                .variant(ButtonVariant::Filled)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    store_done.cancel_or_close_wizard();
                    this.sync_from_store(cx);
                }))
                .child(tr(lang, "Done")),
        );
    }

    dlg
}

pub fn render_confirm_remove_dialog(
    snap: &UiSnapshot,
    store: &Arc<AppStore>,
    cx: &mut Context<SpaceSyncView>,
) -> impl IntoElement {
    let lang: Lang = snap.language;
    let store_cancel = store.clone();
    let store_confirm = store.clone();
    let store_dismiss = store.clone();
    let view_dismiss = cx.weak_entity();

    MaterialDialog::new("confirm-remove-dialog")
        .modal(snap.confirm_remove)
        .headline(tr(lang, "Remove Calibration?"))
        .supporting_text(tr(
            lang,
            "All offsets will be discarded. You will need to calibrate again.",
        ))
        .action(
            MaterialButton::new("remove-cancel")
                .variant(ButtonVariant::Text)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    store_cancel.set_confirm_remove(false);
                    this.sync_from_store(cx);
                }))
                .child(tr(lang, "Cancel")),
        )
        .action(
            MaterialButton::new("remove-confirm")
                .variant(ButtonVariant::Filled)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    store_confirm.remove_calibration();
                    this.sync_from_store(cx);
                }))
                .child(tr(lang, "Remove")),
        )
        .on_dismiss(move |_, cx| {
            store_dismiss.set_confirm_remove(false);
            let _ = view_dismiss.update(cx, |this, cx| this.sync_from_store(cx));
        })
}
