// SPDX-License-Identifier: AGPL-3.0-only
// Basestations tab (Bluetooth LE power management settings & Linux status notice).

use std::sync::Arc;

use gpui::{AnyElement, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled, div};
use gpui_kit::prelude::*;
use gpui_kit_material::prelude::*;

use crate::i18n::tr;
use crate::lighthouse;
use crate::ui::SpaceSyncView;
use crate::ui::state::{AppStore, UiSnapshot};

pub fn render_basestations(
    snap: &UiSnapshot,
    store: &Arc<AppStore>,
    cx: &mut Context<SpaceSyncView>,
) -> AnyElement {
    let lang = snap.language;
    let store_mgmt = store.clone();
    let store_dyn = store.clone();
    let store_mode = store.clone();

    let mode_selected = if snap.profile.dynamic_power_mode == 1 {
        "sleep"
    } else {
        "standby"
    };

    let bs_mgmt = snap.profile.basestation_management;
    let bs_dyn = snap.profile.dynamic_basestation_power;
    let on_mgmt = cx.listener(move |this, on: &bool, _, cx| {
        let v = *on;
        store_mgmt.update_profile(|p| p.basestation_management = v);
        this.sync_from_store(cx);
    });
    let on_dyn = cx.listener(move |this, on: &bool, _, cx| {
        let v = *on;
        store_dyn.update_profile(|p| p.dynamic_basestation_power = v);
        this.sync_from_store(cx);
    });
    let on_mode = cx.listener(move |this, val: &SharedString, _, cx| {
        let m = if val.as_ref() == "sleep" { 1 } else { 0 };
        store_mode.update_profile(|p| p.dynamic_power_mode = m);
        this.sync_from_store(cx);
    });

    let mut group = TileGroup::new("bs-group", tr(lang, "Basestations"));
    group = group.tile(move |_| {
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
                            .child(tr(lang, "Basestation Management")),
                    )
                    .child(
                        div()
                            .text_size(rem(12.))
                            .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                            .child(tr(
                                lang,
                                "SpaceSync connects to your basestations over Bluetooth to show and switch their power state. Turn this off if you manage your basestations with another tool.",
                            )),
                    ),
            )
            .child(
                MaterialSwitch::new("bs-mgmt-switch", tr(lang, "Basestation Management"))
                    .checked(bs_mgmt)
                    .on_change(on_mgmt),
            )
            .into_any_element()
    });

    group = group.tile(move |_| {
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
                            .child(tr(lang, "Dynamic Power")),
                    )
                    .child(
                        div()
                            .text_size(rem(12.))
                            .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                            .child(tr(
                                lang,
                                "When enabled, SpaceSync wakes up all basestations as soon as it runs. When SpaceSync gets closed, it puts all basestations into standby or sleep (see Dynamic Power Mode).",
                            )),
                    ),
            )
            .child(
                MaterialSwitch::new("bs-dyn-switch", tr(lang, "Dynamic Power"))
                    .checked(bs_dyn)
                    .disabled(!bs_mgmt)
                    .on_change(on_dyn),
            )
            .into_any_element()
    });

    group = group.tile(move |_| {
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
                            .child(tr(lang, "Dynamic Power Mode")),
                    )
                    .child(
                        div()
                            .text_size(rem(12.))
                            .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                            .child(tr(
                                lang,
                                "What the basestations do when SpaceSync closes. Standby wakes up faster, sleep uses less power.",
                            )),
                    ),
            )
            .child(
                ConnectedButtonGroup::new("bs-power-mode", tr(lang, "Dynamic Power Mode"))
                    .options([
                        ("standby", tr(lang, "Standby")),
                        ("sleep", tr(lang, "Sleep")),
                    ])
                    .selected(mode_selected)
                    .on_change(on_mode),
            )
            .into_any_element()
    });

    div()
        .w_full()
        .max_w(rem(820.))
        .flex()
        .flex_col()
        .gap(rem(16.))
        .child(
            div()
                .text_size(rem(13.))
                .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                .child(tr(
                    lang,
                    "Turn your basestations on, into standby, or to sleep without a Lighthouse headset. Works with V2 basestations over Bluetooth LE.",
                )),
        )
        .when(!lighthouse::available(), |el| {
            el.child(notice_banner(
                "bs-linux-notice",
                NoticeKind::Info,
                lighthouse::availability_error(),
            ))
        })
        .child(group)
        .into_any_element()
}
