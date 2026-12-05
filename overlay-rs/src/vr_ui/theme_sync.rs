// SPDX-License-Identifier: AGPL-3.0-only
// Desktop appearance (dark/light + accent color) via org.freedesktop.portal.Settings.

use std::sync::{
    Mutex, OnceLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use gpui::App;
use gpui_kit_material::{
    color::{
        Scheme,
        dynamic::{SeedScheme, Variant as SeedVariant},
        themes::{Contrast, ThemeId, ThemeMode},
    },
    theme,
};

use crate::config::ThemePreference;

#[derive(Clone, Copy, Default, PartialEq)]
struct DesktopAppearance {
    dark: Option<bool>,
    accent: Option<[f32; 3]>,
}

static DESKTOP: OnceLock<Mutex<DesktopAppearance>> = OnceLock::new();
static DESKTOP_WATCHED: AtomicBool = AtomicBool::new(false);
static DESKTOP_GENERATION: AtomicU64 = AtomicU64::new(1);

fn desktop_state() -> &'static Mutex<DesktopAppearance> {
    DESKTOP.get_or_init(|| Mutex::new(DesktopAppearance::default()))
}

pub fn start_portal_watch() {
    if DESKTOP_WATCHED.swap(true, Ordering::SeqCst) {
        return;
    }
    read_initial_portal();
    let _ = std::thread::Builder::new()
        .name("spacesync-portal-theme".into())
        .spawn(|| {
            let Ok(conn) = zbus::blocking::Connection::session() else {
                return;
            };
            let Ok(proxy) = zbus::blocking::Proxy::new(
                &conn,
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.Settings",
            ) else {
                return;
            };
            let Ok(iter) = proxy.receive_signal("SettingChanged") else {
                return;
            };
            for msg in iter {
                if let Ok((ns, key, val)) =
                    msg.body().deserialize::<(String, String, zbus::zvariant::OwnedValue)>()
                    && ns == "org.freedesktop.appearance" {
                        apply_portal_value(&key, &val);
                    }
            }
        });
}

fn read_initial_portal() {
    let Ok(conn) = zbus::blocking::Connection::session() else {
        return;
    };
    let Ok(proxy) = zbus::blocking::Proxy::new(
        &conn,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    ) else {
        return;
    };

    for key in ["color-scheme", "accent-color"] {
        let val: Result<zbus::zvariant::OwnedValue, _> =
            proxy.call("ReadOne", &("org.freedesktop.appearance", key));
        if let Ok(v) = val {
            apply_portal_value(key, &v);
        }
    }
}

fn peel_variant<'a>(mut v: &'a zbus::zvariant::Value<'a>) -> &'a zbus::zvariant::Value<'a> {
    while let zbus::zvariant::Value::Value(inner) = v {
        v = inner;
    }
    v
}

fn apply_portal_value(key: &str, val: &zbus::zvariant::OwnedValue) {
    let raw: &zbus::zvariant::Value<'_> = val;
    let peeled = peel_variant(raw);
    let mut guard = desktop_state().lock().unwrap();
    let before = *guard;
    match key {
        "color-scheme" => {
            if let Ok(code) = u32::try_from(peeled) {
                guard.dark = match code {
                    1 => Some(true),
                    2 => Some(false),
                    _ => None,
                };
            }
        }
        "accent-color" => {
            if let zbus::zvariant::Value::Structure(s) = peeled {
                let fields = s.fields();
                if fields.len() == 3
                    && let (Ok(r), Ok(g), Ok(b)) = (
                        f64::try_from(&fields[0]),
                        f64::try_from(&fields[1]),
                        f64::try_from(&fields[2]),
                    )
                {
                    if (0.0..=1.0).contains(&r)
                        && (0.0..=1.0).contains(&g)
                        && (0.0..=1.0).contains(&b)
                    {
                        guard.accent = Some([r as f32, g as f32, b as f32]);
                    } else {
                        guard.accent = None;
                    }
                }
            }
        }
        _ => {}
    }
    if *guard != before {
        DESKTOP_GENERATION.fetch_add(1, Ordering::Relaxed);
    }
}

pub fn desktop_generation() -> u64 {
    DESKTOP_GENERATION.load(Ordering::Relaxed)
}

pub fn build_scheme(pref: ThemePreference) -> Scheme {
    let desktop = *desktop_state().lock().unwrap();
    let dark = match pref {
        ThemePreference::Dark => true,
        ThemePreference::Light => false,
        ThemePreference::System => desktop.dark.unwrap_or(true),
    };
    if let Some([r, g, b]) = desktop.accent {
        let rgb = (((r * 255.0).round() as u32) << 16)
            | (((g * 255.0).round() as u32) << 8)
            | ((b * 255.0).round() as u32);
        SeedScheme::new(rgb)
            .variant(SeedVariant::TonalSpot)
            .dark(dark)
            .scheme()
    } else {
        let mode = if dark { ThemeMode::Dark } else { ThemeMode::Light };
        ThemeId::Baseline.scheme(mode, Contrast::Standard)
    }
}

pub fn init_theme(pref: ThemePreference, text_scale: f32, cx: &mut App) {
    start_portal_watch();
    let scheme = build_scheme(pref);
    theme::init_component_theme(scheme, text_scale.clamp(0.8, 2.0), cx);
}
