// SPDX-License-Identifier: AGPL-3.0-only
// Smoothing tab (Lighthouse smoothing, Latency compensation, Headset tracker One-Euro filter).

use std::sync::Arc;

use gpui::{AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement, Styled, div};
use gpui_kit::base::slider::SliderState;
use gpui_kit::prelude::*;
use gpui_kit_material::{icons::Symbol, prelude::*};

use crate::i18n::tr;
use crate::ui::SpaceSyncView;
use crate::ui::state::{AppStore, UiSnapshot};

pub struct SmoothingSliders {
    pub lh_smoothing: Entity<SliderState>,
    pub latency_comp: Entity<SliderState>,
    pub head_min_cutoff: Entity<SliderState>,
    pub head_beta: Entity<SliderState>,
    pub head_d_cutoff: Entity<SliderState>,
}

impl SmoothingSliders {
    pub fn new(snap: &UiSnapshot, store: Arc<AppStore>, cx: &mut Context<SpaceSyncView>) -> Self {
        let lh_smoothing = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(snap.profile.lighthouse_smoothing as f32)
        });
        let latency_comp = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(100.0)
                .step(1.0)
                .default_value(snap.profile.latency_compensation as f32)
        });
        let head_min_cutoff = cx.new(|_| {
            SliderState::new()
                .min(0.1)
                .max(20.0)
                .step(0.1)
                .default_value(snap.profile.head_filter_params.min_cutoff as f32)
        });
        let head_beta = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(5.0)
                .step(0.05)
                .default_value(snap.profile.head_filter_params.beta as f32)
        });
        let head_d_cutoff = cx.new(|_| {
            SliderState::new()
                .min(0.1)
                .max(10.0)
                .step(0.1)
                .default_value(snap.profile.head_filter_params.d_cutoff as f32)
        });

        // Subscribe to slider changes and push immediately to driver + save profile.
        {
            let st = store.clone();
            cx.subscribe(&lh_smoothing, move |this, _, ev: &gpui_kit::base::slider::SliderEvent, cx| {
                let gpui_kit::base::slider::SliderEvent::Change(val) = ev else { return; };
                let v = f64::from(val.start());
                st.update_smoothing(|p| p.lighthouse_smoothing = v, true);
                this.sync_from_store(cx);
            })
            .detach();
        }
        {
            let st = store.clone();
            cx.subscribe(&latency_comp, move |this, _, ev: &gpui_kit::base::slider::SliderEvent, cx| {
                let gpui_kit::base::slider::SliderEvent::Change(val) = ev else { return; };
                let v = f64::from(val.start());
                st.update_smoothing(|p| p.latency_compensation = v, true);
                this.sync_from_store(cx);
            })
            .detach();
        }
        {
            let st = store.clone();
            cx.subscribe(&head_min_cutoff, move |this, _, ev: &gpui_kit::base::slider::SliderEvent, cx| {
                let gpui_kit::base::slider::SliderEvent::Change(val) = ev else { return; };
                let v = f64::from(val.start());
                st.update_smoothing(|p| p.head_filter_params.min_cutoff = v, true);
                this.sync_from_store(cx);
            })
            .detach();
        }
        {
            let st = store.clone();
            cx.subscribe(&head_beta, move |this, _, ev: &gpui_kit::base::slider::SliderEvent, cx| {
                let gpui_kit::base::slider::SliderEvent::Change(val) = ev else { return; };
                let v = f64::from(val.start());
                st.update_smoothing(|p| p.head_filter_params.beta = v, true);
                this.sync_from_store(cx);
            })
            .detach();
        }
        {
            let st = store.clone();
            cx.subscribe(&head_d_cutoff, move |this, _, ev: &gpui_kit::base::slider::SliderEvent, cx| {
                let gpui_kit::base::slider::SliderEvent::Change(val) = ev else { return; };
                let v = f64::from(val.start());
                st.update_smoothing(|p| p.head_filter_params.d_cutoff = v, true);
                this.sync_from_store(cx);
            })
            .detach();
        }

        Self {
            lh_smoothing,
            latency_comp,
            head_min_cutoff,
            head_beta,
            head_d_cutoff,
        }
    }
}

pub fn render_smoothing(
    snap: &UiSnapshot,
    sliders: &SmoothingSliders,
    store: &Arc<AppStore>,
    cx: &mut Context<SpaceSyncView>,
) -> AnyElement {
    let lang = snap.language;
    let store_head = store.clone();

    let lh_card = MaterialCard::new("lh-smoothing-card", CardVariant::Filled).child(
        div()
            .p(rem(20.))
            .flex()
            .flex_col()
            .gap(rem(12.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(rem(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color(ColorRole::ON_SURFACE))
                            .child(tr(lang, "Lighthouse Trackers & Controllers")),
                    )
                    .child(
                        div()
                            .text_size(rem(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color(ColorRole::PRIMARY))
                            .child(format!("{:.0}%", snap.profile.lighthouse_smoothing)),
                    ),
            )
            .child(
                div()
                    .text_size(rem(12.5))
                    .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                    .child(tr(
                        lang,
                        "Smooths all lighthouse devices (Vive/Tundra trackers, Index controllers) so they show less jittery movement, for example for dancing or full body recordings. Recommended: 25% - smooth movement while keeping latency minimal. The higher the percentage, the more latency you get on fast movement. 0% turns it off.",
                    )),
            )
            .child(
                MaterialSlider::new(&sliders.lh_smoothing, tr(lang, "Smoothing"))
                    .size(SliderSize::Medium)
                    .icon(Symbol::WAVES),
            ),
    );

    let latency_card = MaterialCard::new("latency-comp-card", CardVariant::Filled).child(
        div()
            .p(rem(20.))
            .flex()
            .flex_col()
            .gap(rem(12.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(rem(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color(ColorRole::ON_SURFACE))
                            .child(tr(lang, "Latency Compensation")),
                    )
                    .child(
                        div()
                            .text_size(rem(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color(ColorRole::PRIMARY))
                            .child(format!("{:.0}%", snap.profile.latency_compensation)),
                    ),
            )
            .child(
                div()
                    .text_size(rem(12.5))
                    .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                    .child(tr(
                        lang,
                        "Lighthouse devices reach the headset about 40-60 ms late. SpaceSync predicts where they are right now and learns your movement while you play. 100% removes the delay, 0% turns the prediction off. Lower it if devices overshoot when you stop quickly.",
                    )),
            )
            .child(
                MaterialSlider::new(&sliders.latency_comp, tr(lang, "Strength"))
                    .size(SliderSize::Medium)
                    .icon(Symbol::SPEED),
            )
            .when(
                snap.profile.no_head_tracker
                    && snap.profile.valid_profile
                    && !snap.profile.calibration_latency_valid,
                |el| {
                    el.child(
                        div()
                            .text_size(rem(12.))
                            .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                            .child(tr(
                                lang,
                                "Not active yet without a head tracker. Calibrate once so SpaceSync can measure the delay.",
                            )),
                    )
                },
            ),
    );

    let head_card = MaterialCard::new("head-filter-card", CardVariant::Filled).child(
        div()
            .p(rem(20.))
            .flex()
            .flex_col()
            .gap(rem(14.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(rem(4.))
                            .flex_1()
                            .min_w_0()
                            .pr(rem(16.))
                            .child(
                                div()
                                    .text_size(rem(15.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color(ColorRole::ON_SURFACE))
                                    .child(tr(lang, "Headset Tracker")),
                            )
                            .child(
                                div()
                                    .text_size(rem(12.5))
                                    .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                                    .child(tr(
                                        lang,
                                        "Steadies what you see through the headset to reduce shaking (HMD Driven mode only). Adds a tiny bit of delay - if the view feels laggy when you move quickly, adjust the sliders below.",
                                    )),
                            ),
                    )
                    .child(
                        MaterialSwitch::new("head-filter-switch", tr(lang, "Smooth headset tracker"))
                            .checked(snap.profile.head_filter_enabled)
                            .on_change(cx.listener(move |this, on: &bool, _, cx| {
                                let v = *on;
                                store_head.update_smoothing(|p| p.head_filter_enabled = v, true);
                                this.sync_from_store(cx);
                            })),
                    ),
            )
            .when(snap.profile.head_filter_enabled, |el| {
                el.child(slider_row(
                    "Min Cutoff",
                    tr(
                        lang,
                        "How steady things look when you are not moving. Lower = calmer image, higher = more responsive (drag right if things feel laggy or floaty).",
                    ),
                    format!("{:.1} Hz", snap.profile.head_filter_params.min_cutoff),
                    MaterialSlider::new(&sliders.head_min_cutoff, "Min Cutoff"),
                ))
                .child(slider_row(
                    "Beta",
                    tr(
                        lang,
                        "How quickly the smoothing keeps up when you move fast. Drag right if fast movements feel delayed; drag left if they look shaky.",
                    ),
                    format!("{:.2}", snap.profile.head_filter_params.beta),
                    MaterialSlider::new(&sliders.head_beta, "Beta"),
                ))
                .child(slider_row(
                    "Derivative Cutoff",
                    tr(
                        lang,
                        "Fine-tunes how the smoothing reacts as your movement speed changes. Most people can leave this alone.",
                    ),
                    format!("{:.1} Hz", snap.profile.head_filter_params.d_cutoff),
                    MaterialSlider::new(&sliders.head_d_cutoff, "Derivative Cutoff"),
                ))
            }),
    );

    div()
        .w_full()
        .max_w(rem(820.))
        .flex()
        .flex_col()
        .gap(rem(16.))
        .child(notice_banner(
            "smoothing-instant-note",
            NoticeKind::Info,
            tr(
                lang,
                "NOTE: Changes here take effect instantly, no need to re-calibrate.",
            ),
        ))
        .child(lh_card)
        .child(latency_card)
        .child(head_card)
        .into_any_element()
}

fn slider_row(
    label: &'static str,
    desc: &'static str,
    value: String,
    slider: impl IntoElement,
) -> impl IntoElement {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(rem(6.))
        .pt(rem(6.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(rem(13.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color(ColorRole::ON_SURFACE))
                        .child(label),
                )
                .child(
                    div()
                        .text_size(rem(13.))
                        .text_color(color(ColorRole::PRIMARY))
                        .child(value),
                ),
        )
        .child(slider)
        .child(
            div()
                .text_size(rem(11.5))
                .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                .child(desc),
        )
}
