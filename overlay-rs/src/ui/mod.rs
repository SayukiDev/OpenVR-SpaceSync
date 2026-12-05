// SPDX-License-Identifier: AGPL-3.0-only
// Root Material Design 3 / M3 Expressive SpaceSync UI view (shared by Desktop & VR Overlay).

pub mod basestations;
pub mod calibration;
pub mod preview;
pub mod settings;
pub mod smoothing;
pub mod state;

use std::sync::Arc;

use gpui::{
    ClickEvent, Context, FontWeight, IntoElement, ParentElement, Render, SharedString, Styled,
    Window, div,
};
use gpui_kit::prelude::*;
use gpui_kit_material::{icons::Symbol, motion, prelude::*, theme, tokens::shape};

use crate::config::ThemePreference;
use crate::i18n::{Lang, tr};
use crate::vr_ui::theme_sync;

use preview::PreviewCamera;
use settings::SettingsControls;
use smoothing::SmoothingSliders;
use state::{AppStore, Tab, UiSnapshot};

const CREDIT_LINE: &str = "SpaceSync by Shinyflvres (AGPL-3.0) · Rust + GPUI Material 3 Overlay";

pub struct SpaceSyncView {
    store: Arc<AppStore>,
    snap: UiSnapshot,
    in_vr_overlay: bool,
    destinations: Vec<NavItem>,
    dest_lang: Lang,
    lang_menu_open: bool,
    theme_frame_pending: bool,
    pub preview_cam: PreviewCamera,
    smoothing_sliders: SmoothingSliders,
    settings_controls: SettingsControls,
}

impl SpaceSyncView {
    pub fn new(
        store: Arc<AppStore>,
        in_vr_overlay: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let snap = store.snapshot();
        let destinations = build_destinations(snap.language);
        let smoothing_sliders = SmoothingSliders::new(&snap, store.clone(), cx);
        let settings_controls = SettingsControls::new(&snap, store.clone(), cx);
        Self {
            dest_lang: snap.language,
            store,
            snap,
            in_vr_overlay,
            destinations,
            lang_menu_open: false,
            theme_frame_pending: false,
            preview_cam: PreviewCamera::default(),
            smoothing_sliders,
            settings_controls,
        }
    }

    pub fn sync_from_store(&mut self, cx: &mut Context<Self>) {
        let next = self.store.snapshot();
        if next.language != self.dest_lang {
            self.dest_lang = next.language;
            self.destinations = build_destinations(next.language);
        }
        if next != self.snap {
            self.snap = next;
            cx.notify();
        }
    }

    pub fn apply_theme_transition(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let scheme = theme_sync::build_scheme(self.snap.theme_mode);
        let scale = self.snap.ui_scale.clamp(0.8, 2.0);
        let running = theme::advance_component_theme(scheme, scale, window, cx);
        if running && !self.theme_frame_pending {
            self.theme_frame_pending = true;
            let view = cx.weak_entity();
            window.on_next_frame(move |window, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.theme_frame_pending = false;
                    this.apply_theme_transition(window, cx);
                });
            });
        }
    }
}

fn build_destinations(lang: Lang) -> Vec<NavItem> {
    vec![
        NavItem::new("calibration", tr(lang, "Calibration"), NavIcon::symbol(Symbol::TUNE)),
        NavItem::new("preview", tr(lang, "Tracking Preview"), NavIcon::symbol(Symbol::VIEW_IN_AR)),
        NavItem::new("smoothing", tr(lang, "Smoothing"), NavIcon::symbol(Symbol::WAVES)),
        NavItem::new("basestations", tr(lang, "Basestations"), NavIcon::symbol(Symbol::SENSORS)),
        NavItem::new("settings", tr(lang, "Settings"), NavIcon::symbol(Symbol::SETTINGS)),
    ]
}

impl Render for SpaceSyncView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.snap.language;
        let vr_running = self.snap.vr_running;

        // Language popup menu
        let mut lang_menu = MaterialMenu::new("lang-menu").density(MenuDensity::Dense);
        for candidate in Lang::ALL {
            let st = self.store.clone();
            lang_menu = lang_menu.item(
                MaterialMenuItem::new(candidate.label()).on_click(cx.listener(
                    move |this, _: &ClickEvent, _, cx| {
                        this.lang_menu_open = false;
                        st.set_language(candidate);
                        this.sync_from_store(cx);
                    },
                )),
            );
        }

        let lang_button = MaterialButton::new("lang-trigger")
            .variant(ButtonVariant::Tonal)
            .icon(Symbol::LANGUAGE)
            .child(lang.short_code());
        let lang_popup = MenuPopup::new("lang-popup", lang_button, lang_menu)
            .open(self.lang_menu_open)
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.lang_menu_open = *open;
                cx.notify();
            }));

        // Quick theme cycle button (System -> Dark -> Light)
        let next_theme = match self.snap.theme_mode {
            ThemePreference::System => ThemePreference::Dark,
            ThemePreference::Dark => ThemePreference::Light,
            ThemePreference::Light => ThemePreference::System,
        };
        let theme_icon = match self.snap.theme_mode {
            ThemePreference::Dark => Symbol::DARK_MODE,
            ThemePreference::Light => Symbol::LIGHT_MODE,
            ThemePreference::System => Symbol::CONTRAST,
        };
        let store_theme = self.store.clone();

        let top_bar = div()
            .w_full()
            .h(rem(56.))
            .px(rem(20.))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .bg(color(ColorRole::SURFACE_CONTAINER_LOW))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rem(10.))
                    .child(
                        Symbol::SPATIAL_TRACKING
                            .icon()
                            .component()
                            .size(rem(22.))
                            .text_color(color(ColorRole::PRIMARY)),
                    )
                    .child(
                        div()
                            .text_size(rem(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color(ColorRole::ON_SURFACE))
                            .child("SpaceSync"),
                    )
                    .when(self.in_vr_overlay, |el| {
                        el.child(status_chip(StatusKind::Tonal).child("VR"))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(rem(10.))
                    .child(
                        status_chip(if vr_running {
                            StatusKind::Success
                        } else {
                            StatusKind::Danger
                        })
                        .child(tr(
                            lang,
                            if vr_running {
                                "SteamVR Running"
                            } else {
                                "SteamVR Not Running"
                            },
                        )),
                    )
                    .child(lang_popup)
                    .child(
                        IconButton::new("theme-cycle", theme_icon, "Switch theme")
                            .variant(IconButtonVariant::Standard)
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                store_theme.set_theme_mode(next_theme);
                                this.sync_from_store(cx);
                                this.apply_theme_transition(window, cx);
                            })),
                    ),
            );

        let store_nav = self.store.clone();
        let rail = NavigationRail::new("main-rail", "SpaceSync navigation")
            .items(self.destinations.iter().cloned())
            .selected(SharedString::from(self.snap.tab.key()))
            .expanded(true)
            .on_change(cx.listener(move |this, val: &SharedString, _, cx| {
                store_nav.set_tab(Tab::from_key(val.as_ref()));
                this.sync_from_store(cx);
            }));

        let page_body = match self.snap.tab {
            Tab::Calibration => calibration::render_calibration(&self.snap, &self.store, cx),
            Tab::Preview => preview::render_preview(&self.snap, self.preview_cam, cx),
            Tab::Smoothing => {
                smoothing::render_smoothing(&self.snap, &self.smoothing_sliders, &self.store, cx)
            }
            Tab::Basestations => basestations::render_basestations(&self.snap, &self.store, cx),
            Tab::Settings => {
                settings::render_settings(&self.snap, &self.settings_controls, &self.store, cx)
            }
        };

        let content_pane = div()
            .id("content-scroll")
            .flex_1()
            .h_full()
            .min_w_0()
            .overflow_y_scroll()
            .bg(color(ColorRole::SURFACE))
            .rounded_tl(shape::RADIUS_LARGE)
            .border_t_1()
            .border_l_1()
            .border_color(color(ColorRole::OUTLINE_VARIANT))
            .p(rem(24.))
            .child(motion::page_enter(
                ("page", self.snap.tab as usize),
                div().w_full().flex().flex_col().items_center().child(page_body),
            ));

        let footer = div()
            .w_full()
            .h(rem(30.))
            .px(rem(20.))
            .flex()
            .items_center()
            .bg(color(ColorRole::SURFACE_CONTAINER_LOW))
            .border_t_1()
            .border_color(color(ColorRole::OUTLINE_VARIANT))
            .child(
                div()
                    .text_size(rem(11.))
                    .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                    .child(CREDIT_LINE),
            );

        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(color(ColorRole::SURFACE_CONTAINER_LOW))
            .rounded(if self.in_vr_overlay {
                shape::RADIUS_LARGE
            } else {
                gpui::px(0.)
            })
            .overflow_hidden()
            .child(top_bar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_row()
                    .child(rail)
                    .child(content_pane),
            )
            .child(footer)
            .child(calibration::render_wizard_dialog(&self.snap, &self.store, cx))
            .child(calibration::render_confirm_remove_dialog(&self.snap, &self.store, cx))
    }
}
