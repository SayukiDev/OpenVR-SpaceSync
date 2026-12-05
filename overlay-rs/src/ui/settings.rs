// SPDX-License-Identifier: AGPL-3.0-only
// Settings tab: Tracking Method cards, toggles, telemetry, prediction slider, UI scale, speed, theme.

use std::sync::Arc;

use gpui::{AnyElement, ClickEvent, Context, Entity, FontWeight, IntoElement, ParentElement, SharedString, Styled, div};
use gpui_kit::base::slider::SliderState;
use gpui_kit::prelude::*;
use gpui_kit_material::{icons::Symbol, prelude::*};

use crate::config::{CalibrationSpeed, ThemePreference};
use crate::i18n::tr;
use crate::ui::SpaceSyncView;
use crate::ui::state::{AppStore, UiSnapshot};

pub struct SettingsControls {
    pub prediction: Entity<SliderState>,
}

impl SettingsControls {
    pub fn new(snap: &UiSnapshot, store: Arc<AppStore>, cx: &mut Context<SpaceSyncView>) -> Self {
        let prediction = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(10.0)
                .step(0.1)
                .default_value(snap.profile.prediction_time)
        });
        cx.subscribe(&prediction, move |this, _, ev: &gpui_kit::base::slider::SliderEvent, cx| {
            let gpui_kit::base::slider::SliderEvent::Change(val) = ev else { return; };
            let v = val.start();
            store.update_profile(|p| p.prediction_time = v);
            this.sync_from_store(cx);
        })
        .detach();
        Self { prediction }
    }
}

pub fn render_settings(
    snap: &UiSnapshot,
    controls: &SettingsControls,
    store: &Arc<AppStore>,
    cx: &mut Context<SpaceSyncView>,
) -> AnyElement {
    let lang = snap.language;
    let is_hmd = snap.profile.follow_slam_hmd && !snap.profile.no_head_tracker;
    let is_lh = !snap.profile.follow_slam_hmd;
    let is_no_trk = snap.profile.follow_slam_hmd && snap.profile.no_head_tracker;

    let method_cards = div()
        .w_full()
        .flex()
        .flex_row()
        .gap(rem(12.))
        .child(method_card(
            "method-hmd",
            tr(lang, "HMD Driven"),
            tr(lang, "Highly Recommended"),
            StatusKind::Success,
            tr(
                lang,
                "The headset owns the tracking space and your lighthouse devices follow it. A tracker on your head keeps them lined up continuously, even when the headset silently re-centres.",
            ),
            tr(lang, "Requires a tracker on top of your head."),
            is_hmd,
            store.clone(),
            true,
            false,
            cx,
        ))
        .child(method_card(
            "method-lh",
            tr(lang, "Lighthouse Driven"),
            tr(lang, "Recommended"),
            StatusKind::Warning,
            tr(
                lang,
                "The tracker on your head owns the tracking space and the headset follows it. Not recommended on Galaxy XR, Vive Pro or Pico 4, where it can cause jitter.",
            ),
            tr(lang, "Requires a tracker on top of your head."),
            is_lh,
            store.clone(),
            false,
            false,
            cx,
        ))
        .child(method_card(
            "method-notrk",
            tr(lang, "HMD Driven + No Tracker"),
            tr(lang, "Not Recommended"),
            StatusKind::Danger,
            tr(
                lang,
                "The headset owns the tracking space and your lighthouse devices follow it, but there is no running alignment. You calibrate once by holding a controller or a tracker against your head, then put it back.",
            ),
            tr(lang, "No permanent tracker needed. Drifts over time."),
            is_no_trk,
            store.clone(),
            true,
            true,
            cx,
        ));

    // Toggle switches tile group
    let mut toggles = TileGroup::new("settings-toggles", tr(lang, "Settings"));
    toggles = add_toggle(
        toggles,
        "sw-fallback",
        tr(lang, "Fallback to SLAM"),
        tr(
            lang,
            "Temporarily uses the headset's own (SLAM) tracking if the head tracker loses line of sight.",
        ),
        snap.profile.fallback_to_slam,
        false,
        store.clone(),
        |p, v| p.fallback_to_slam = v,
        cx,
    );
    toggles = add_toggle(
        toggles,
        "sw-angvel",
        tr(lang, "Enable Angular Velocity"),
        tr(
            lang,
            "Passes the tracker's angular velocity through to SteamVR. Off by default, it can cause issues with some devices.",
        ),
        snap.profile.enable_angular_velocity,
        false,
        store.clone(),
        |p, v| p.enable_angular_velocity = v,
        cx,
    );
    toggles = add_toggle(
        toggles,
        "sw-samespace",
        "Allow Same Tracking Space",
        "Normally calibration requires the head tracker to come from a different tracking system than the headset. Turn this on if you want to use a lighthouse tracker as the head tracker for a lighthouse headset.",
        snap.profile.allow_same_space_calibration,
        false,
        store.clone(),
        |p, v| p.allow_same_space_calibration = v,
        cx,
    );
    toggles = add_toggle(
        toggles,
        "sw-relcal",
        tr(lang, "Relative Calibration"),
        tr(
            lang,
            "Continuously re-aligns SLAM-tracked devices (controllers etc.) to the calibrated space by comparing the headset's SLAM pose with the tracker-driven pose.",
        ),
        snap.profile.continuous_sync,
        false,
        store.clone(),
        |p, v| p.continuous_sync = v,
        cx,
    );
    toggles = add_toggle(
        toggles,
        "sw-hide",
        tr(lang, "Hide Head Tracker"),
        tr(
            lang,
            "Parks the tracker mounted on your headset far out of the way so games and SteamVR stop treating it as a device in your play space. Alignment is unaffected. Needs HMD Driven with a tracker, and pauses itself while you calibrate.",
        ),
        snap.profile.hide_head_tracker,
        false,
        store.clone(),
        |p, v| p.hide_head_tracker = v,
        cx,
    );
    toggles = add_toggle(
        toggles,
        "sw-stay",
        tr(lang, "Stay Aligned"),
        tr(
            lang,
            "Only for HMD Driven + No Tracker, and it still requires at least one Vive/Tundra hip tracker (SteamVR role \"Waist\"). It reduces drift over time when hiccups occur. It will not completely eliminate drift, but it reduces it drastically.",
        ),
        snap.profile.stay_aligned,
        false,
        store.clone(),
        |p, v| p.stay_aligned = v,
        cx,
    );
    toggles = add_toggle(
        toggles,
        "sw-lockbs",
        tr(lang, "Lock Base Stations"),
        if snap.open_house {
            tr(
                lang,
                "OpenHouse is installed and takes care of your base stations itself, so Lock Base Stations is not needed and stays off.",
            )
        } else {
            tr(
                lang,
                "Keeps your base stations where they were when you calibrated. SteamVR sometimes moves base stations by mistake (for example after a tracker loses tracking or the headset wakes from standby), which makes your hands, feet or the whole view jump. Works in all modes. If you really move a base station, just calibrate again.",
            )
        },
        snap.profile.lock_base_stations && !snap.open_house,
        snap.open_house,
        store.clone(),
        |p, v| p.lock_base_stations = v,
        cx,
    );
    toggles = add_toggle(
        toggles,
        "sw-voice",
        tr(lang, "Disable Voice Help"),
        tr(
            lang,
            "Disables the voice that tells you how to calibrate during the calibration.",
        ),
        snap.profile.disable_voice_help,
        false,
        store.clone(),
        |p, v| p.disable_voice_help = v,
        cx,
    );

    // Tuning & Display tile group
    let store_scale = store.clone();
    let store_speed = store.clone();
    let store_theme = store.clone();

    let scale_key = if (snap.ui_scale - 1.0).abs() < 0.05 {
        "1.00"
    } else if (snap.ui_scale - 1.5).abs() < 0.05 {
        "1.50"
    } else if (snap.ui_scale - 2.0).abs() < 0.05 {
        "2.00"
    } else {
        "1.25"
    };

    let speed_key = match snap.profile.calibration_speed {
        CalibrationSpeed::Fast => "fast",
        CalibrationSpeed::Slow => "slow",
        CalibrationSpeed::VerySlow => "very_slow",
    };

    let theme_key = snap.theme_mode.as_str();

    let pred_entity = controls.prediction.clone();
    let pred_val = snap.profile.prediction_time;
    let speed_val = snap.profile.calibration_speed;
    let on_speed = cx.listener(move |this, val: &SharedString, _, cx| {
        let sp = match val.as_ref() {
            "slow" => CalibrationSpeed::Slow,
            "very_slow" => CalibrationSpeed::VerySlow,
            _ => CalibrationSpeed::Fast,
        };
        store_speed.set_calibration_speed(sp);
        this.sync_from_store(cx);
    });
    let on_scale = cx.listener(move |this, val: &SharedString, window, cx| {
        let sc = val.parse::<f32>().unwrap_or(1.25);
        store_scale.set_ui_scale(sc);
        this.sync_from_store(cx);
        this.apply_theme_transition(window, cx);
    });
    let on_theme = cx.listener(move |this, val: &SharedString, window, cx| {
        let pref = ThemePreference::from_str(val.as_ref());
        store_theme.set_theme_mode(pref);
        this.sync_from_store(cx);
        this.apply_theme_transition(window, cx);
    });

    let mut tuning = TileGroup::new("settings-tuning", tr(lang, "Calibration Speed"));
    tuning = tuning.tile(move |_| {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(rem(8.))
            .px(rem(16.))
            .py(rem(14.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(rem(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color(ColorRole::ON_SURFACE))
                            .child(tr(lang, "Prediction Time")),
                    )
                    .child(
                        div()
                            .text_size(rem(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color(ColorRole::PRIMARY))
                            .child(format!("{pred_val:.1}")),
                    ),
            )
            .child(MaterialSlider::new(&pred_entity, tr(lang, "Prediction Time")))
            .child(
                div()
                    .text_size(rem(12.))
                    .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                    .child(tr(
                        lang,
                        "How many frames of prediction SteamVR applies to the tracker. Some wireless solutions may need more prediction to feel smooth.",
                    )),
            )
            .into_any_element()
    });

    tuning = tuning.tile(move |_| {
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(rem(16.))
            .py(rem(14.))
            .gap(rem(16.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(rem(4.))
                    .child(
                        div()
                            .text_size(rem(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color(ColorRole::ON_SURFACE))
                            .child(tr(lang, "Calibration Speed")),
                    )
                    .child(
                        div()
                            .text_size(rem(12.))
                            .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                            .child(match speed_val {
                                CalibrationSpeed::Fast => tr(lang, "One pass through the look-around sequence. Quickest option, but small mistakes during calibration show up as inaccuracy."),
                                CalibrationSpeed::Slow => tr(lang, "Recommended. Two passes through the look-around sequence, so the same samples cover more directions."),
                                CalibrationSpeed::VerySlow => tr(lang, "Three passes and the most samples. Use this when you want the most precise result."),
                            }),
                    ),
            )
            .child(
                ConnectedButtonGroup::new("cal-speed", tr(lang, "Calibration Speed"))
                    .options([
                        ("fast", tr(lang, "Fast")),
                        ("slow", tr(lang, "Slow")),
                        ("very_slow", tr(lang, "Very Slow")),
                    ])
                    .selected(speed_key)
                    .on_change(on_speed),
            )
            .into_any_element()
    });

    tuning = tuning.tile(move |_| {
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(rem(16.))
            .py(rem(14.))
            .gap(rem(16.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(rem(4.))
                    .child(
                        div()
                            .text_size(rem(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color(ColorRole::ON_SURFACE))
                            .child(tr(lang, "UI Scale")),
                    )
                    .child(
                        div()
                            .text_size(rem(12.))
                            .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                            .child(tr(
                                lang,
                                "Size of text and controls in this window and in the SteamVR dashboard overlay.",
                            )),
                    ),
            )
            .child(
                ConnectedButtonGroup::new("ui-scale", tr(lang, "UI Scale"))
                    .options([
                        ("1.00", "1.00"),
                        ("1.25", "1.25"),
                        ("1.50", "1.50"),
                        ("2.00", "2.00"),
                    ])
                    .selected(scale_key)
                    .on_change(on_scale),
            )
            .into_any_element()
    });

    tuning = tuning.tile(move |_| {
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(rem(16.))
            .py(rem(14.))
            .gap(rem(16.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(rem(4.))
                    .child(
                        div()
                            .text_size(rem(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color(ColorRole::ON_SURFACE))
                            .child("Theme"),
                    )
                    .child(
                        div()
                            .text_size(rem(12.))
                            .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                            .child("Follow desktop dark/light & accent color, or override manually."),
                    ),
            )
            .child(
                ConnectedButtonGroup::new("theme-mode", "Theme")
                    .options([
                        ("system", "System"),
                        ("dark", "Dark"),
                        ("light", "Light"),
                    ])
                    .selected(theme_key)
                    .on_change(on_theme),
            )
            .into_any_element()
    });

    div()
        .w_full()
        .max_w(rem(880.))
        .flex()
        .flex_col()
        .gap(rem(18.))
        .child(notice_banner(
            "settings-recal-note",
            NoticeKind::Warning,
            tr(
                lang,
                "NOTE: Most settings below require re-calibration to be applied",
            ),
        ))
        .child(section_title("tracking-method-title", tr(lang, "Tracking Method")))
        .child(method_cards)
        .child(toggles)
        .child(tuning)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn method_card(
    id: &'static str,
    title: &'static str,
    badge: &'static str,
    badge_kind: StatusKind,
    desc: &'static str,
    req: &'static str,
    selected: bool,
    store: Arc<AppStore>,
    follow_slam: bool,
    no_head_tracker: bool,
    cx: &mut Context<SpaceSyncView>,
) -> impl IntoElement {
    let variant = if selected {
        CardVariant::Filled
    } else {
        CardVariant::Outlined
    };
    div().flex_1().min_w_0().child(
        MaterialCard::new(id, variant)
            .accessibility_label(title)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                store.set_tracking_method(follow_slam, no_head_tracker);
                this.sync_from_store(cx);
            }))
            .child(
                div()
                    .p(rem(16.))
                    .flex()
                    .flex_col()
                    .gap(rem(10.))
                    .when(selected, |el| {
                        el.bg(color(ColorRole::SECONDARY_CONTAINER).alpha(0.35))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(rem(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(rem(8.))
                                    .child(
                                        if selected {
                                            Symbol::RADIO_BUTTON_CHECKED
                                                .icon()
                                                .component()
                                                .size(rem(18.))
                                                .text_color(color(ColorRole::PRIMARY))
                                        } else {
                                            Symbol::RADIO_BUTTON_UNCHECKED
                                                .icon()
                                                .component()
                                                .size(rem(18.))
                                                .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                                        },
                                    )
                                    .child(
                                        div()
                                            .text_size(rem(13.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(color(ColorRole::ON_SURFACE))
                                            .child(title),
                                    ),
                            ),
                    )
                    .child(status_chip(badge_kind).child(badge))
                    .child(
                        div()
                            .text_size(rem(12.))
                            .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                            .child(desc),
                    )
                    .child(
                        div()
                            .text_size(rem(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                            .child(req),
                    ),
            ),
    )
}

#[allow(clippy::too_many_arguments)]
fn add_toggle(
    group: TileGroup,
    id: &'static str,
    title: &'static str,
    desc: &'static str,
    checked: bool,
    disabled: bool,
    store: Arc<AppStore>,
    apply: impl Fn(&mut crate::config::Profile, bool) + 'static,
    cx: &mut Context<SpaceSyncView>,
) -> TileGroup {
    let on_change = cx.listener(move |this, on: &bool, _, cx| {
        let v = *on;
        store.update_profile(|p| apply(p, v));
        this.sync_from_store(cx);
    });
    group.tile(move |_| {
        div()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(rem(16.))
            .py(rem(12.))
            .gap(rem(16.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(rem(4.))
                    .child(
                        div()
                            .text_size(rem(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color(ColorRole::ON_SURFACE))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(rem(12.))
                            .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                            .child(desc),
                    ),
            )
            .child(
                MaterialSwitch::new(id, title)
                    .checked(checked)
                    .disabled(disabled)
                    .on_change(on_change),
            )
            .into_any_element()
    })
}
