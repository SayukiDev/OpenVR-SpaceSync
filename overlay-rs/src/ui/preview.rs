// SPDX-License-Identifier: AGPL-3.0-only
// Interactive 3D Tracking Preview rendered with GPUI canvas (mirrors TrackingPreview.cpp).

use gpui::{
    AnyElement, Bounds, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, PathBuilder, Pixels, Point, ScrollDelta,
    ScrollEvent, Styled, canvas, div, fill, point, px, size,
};
use gpui_kit_material::{prelude::*, tokens::shape};

use crate::i18n::{tr, tr_dyn};
use crate::ui::SpaceSyncView;
use crate::ui::state::{PreviewKind, UiSnapshot};

#[derive(Debug, Clone, Copy)]
pub struct PreviewCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub dragging: bool,
    pub last_mouse: Point<Pixels>,
}

impl Default for PreviewCamera {
    fn default() -> Self {
        Self {
            yaw: 0.55,
            pitch: 0.42,
            dist: 3.1,
            dragging: false,
            last_mouse: Point::default(),
        }
    }
}

#[derive(Clone, Copy)]
struct V3(f32, f32, f32);

impl V3 {
    fn add(self, o: V3) -> V3 { V3(self.0 + o.0, self.1 + o.1, self.2 + o.2) }
    fn sub(self, o: V3) -> V3 { V3(self.0 - o.0, self.1 - o.1, self.2 - o.2) }
    fn mul(self, s: f32) -> V3 { V3(self.0 * s, self.1 * s, self.2 * s) }
    fn dot(self, o: V3) -> f32 { self.0 * o.0 + self.1 * o.1 + self.2 * o.2 }
    fn cross(self, o: V3) -> V3 {
        V3(
            self.1 * o.2 - self.2 * o.1,
            self.2 * o.0 - self.0 * o.2,
            self.0 * o.1 - self.1 * o.0,
        )
    }
    fn norm(self, fallback: V3) -> V3 {
        let l = self.dot(self).sqrt();
        if l > 1e-6 { self.mul(1.0 / l) } else { fallback }
    }
}

struct Cam {
    pos: V3,
    r: V3,
    u: V3,
    f: V3,
    focal: f32,
    center: Point<Pixels>,
}

impl Cam {
    fn project(&self, p: V3) -> Option<(Point<Pixels>, f32)> {
        let d = p.sub(self.pos);
        let z = d.dot(self.f);
        if z < 0.05 {
            return None;
        }
        let sx = f32::from(self.center.x) + d.dot(self.r) * self.focal / z;
        let sy = f32::from(self.center.y) - d.dot(self.u) * self.focal / z;
        Some((point(px(sx), px(sy)), z))
    }
}

pub fn render_preview(
    snap: &UiSnapshot,
    cam_state: PreviewCamera,
    cx: &mut Context<SpaceSyncView>,
) -> AnyElement {
    let lang = snap.language;
    let markers = snap.preview_markers.clone();
    let count = markers.len();
    let play_space = if snap.profile.chaperone.valid {
        Some(snap.profile.chaperone.play_space_size)
    } else {
        None
    };

    let bg = color(ColorRole::SURFACE_CONTAINER_LOWEST);
    let border = color(ColorRole::OUTLINE_VARIANT);
    let grid_col = color(ColorRole::OUTLINE_VARIANT).alpha(0.35);
    let axis_col = color(ColorRole::OUTLINE).alpha(0.65);
    let play_col = color(ColorRole::PRIMARY).alpha(0.55);
    let hmd_col = color(ColorRole::PRIMARY);
    let ctrl_col = color(ColorRole::TERTIARY);
    let trk_col = color(ColorRole::SUCCESS);

    let viewport = div()
        .id("tracking-preview-viewport")
        .w_full()
        .h(rem(470.))
        .rounded(shape::RADIUS_LARGE)
        .bg(bg)
        .border_1()
        .border_color(border)
        .overflow_hidden()
        .relative()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                this.preview_cam.dragging = true;
                this.preview_cam.last_mouse = ev.position;
                cx.notify();
            }),
        )
        .on_mouse_up(
            MouseButton::Left,
            cx.listener(|this, _: &MouseUpEvent, _, cx| {
                this.preview_cam.dragging = false;
                cx.notify();
            }),
        )
        .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
            if this.preview_cam.dragging {
                let dx = f32::from(ev.position.x - this.preview_cam.last_mouse.x);
                let dy = f32::from(ev.position.y - this.preview_cam.last_mouse.y);
                this.preview_cam.last_mouse = ev.position;
                this.preview_cam.yaw -= dx * 0.011;
                this.preview_cam.pitch = (this.preview_cam.pitch + dy * 0.009).clamp(0.05, 1.3);
                cx.notify();
            }
        }))
        .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
            let dy = match ev.delta {
                ScrollDelta::Lines(p) => p.y,
                ScrollDelta::Pixels(p) => f32::from(p.y) / 48.0,
            };
            this.preview_cam.dist = (this.preview_cam.dist * (-dy * 0.12).exp()).clamp(1.4, 7.0);
            cx.notify();
        }))
        .child(if markers.is_empty() {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                .child(tr(lang, "Waiting for SteamVR tracking..."))
                .into_any_element()
        } else {
            let markers_paint = markers.clone();
            canvas(
                move |bounds, _window, _cx| bounds,
                move |bounds, _, window, _cx| {
                    let hmd_pos = markers_paint
                        .iter()
                        .find(|m| m.kind == PreviewKind::Hmd)
                        .map(|m| V3(m.pos[0], 1.0, m.pos[2]))
                        .unwrap_or(V3(0.0, 1.0, 0.0));

                    let cam_pos = hmd_pos.add(
                        V3(
                            cam_state.pitch.cos() * cam_state.yaw.sin(),
                            cam_state.pitch.sin(),
                            cam_state.pitch.cos() * cam_state.yaw.cos(),
                        )
                        .mul(cam_state.dist),
                    );
                    let f = hmd_pos.sub(cam_pos).norm(V3(0.0, 0.0, -1.0));
                    let r = f.cross(V3(0.0, 1.0, 0.0)).norm(V3(1.0, 0.0, 0.0));
                    let u = r.cross(f);
                    let cam = Cam {
                        pos: cam_pos,
                        r,
                        u,
                        f,
                        focal: 0.5 * f32::from(bounds.size.height) / 0.42f32.tan(),
                        center: point(
                            bounds.origin.x + bounds.size.width * 0.5,
                            bounds.origin.y + bounds.size.height * 0.5,
                        ),
                    };

                    let draw_line = |window: &mut gpui::Window, a: V3, b: V3, col: gpui::Hsla, width: f32| {
                        if let (Some((pa, _)), Some((pb, _))) = (cam.project(a), cam.project(b)) {
                            let mut pb_path = PathBuilder::stroke(px(width));
                            pb_path.move_to(pa);
                            pb_path.line_to(pb);
                            if let Ok(path) = pb_path.build() {
                                window.paint_path(path, col);
                            }
                        }
                    };

                    // Floor grid
                    let ext = 3.0f32;
                    let gx = hmd_pos.0 - (hmd_pos.0 % 0.5);
                    let gz = hmd_pos.2 - (hmd_pos.2 % 0.5);
                    for i in -6..=6 {
                        let c = i as f32 * 0.5;
                        let col_x = if (gx + c).abs() < 0.01 { axis_col } else { grid_col };
                        let col_z = if (gz + c).abs() < 0.01 { axis_col } else { grid_col };
                        draw_line(window, V3(gx + c, 0.0, gz - ext), V3(gx + c, 0.0, gz + ext), col_x.into(), 1.0);
                        draw_line(window, V3(gx - ext, 0.0, gz + c), V3(gx + ext, 0.0, gz + c), col_z.into(), 1.0);
                    }

                    // Play-space bounds
                    if let Some([sx, sz]) = play_space
                        && sx > 0.1 && sz > 0.1 {
                            let hx = sx * 0.5;
                            let hz = sz * 0.5;
                            let c0 = V3(-hx, 0.005, -hz);
                            let c1 = V3(hx, 0.005, -hz);
                            let c2 = V3(hx, 0.005, hz);
                            let c3 = V3(-hx, 0.005, hz);
                            draw_line(window, c0, c1, play_col.into(), 2.0);
                            draw_line(window, c1, c2, play_col.into(), 2.0);
                            draw_line(window, c2, c3, play_col.into(), 2.0);
                            draw_line(window, c3, c0, play_col.into(), 2.0);
                        }

                    // Depth-sorted markers
                    let mut order: Vec<usize> = (0..markers_paint.len()).collect();
                    order.sort_by(|&a, &b| {
                        let pa = V3(markers_paint[a].pos[0], markers_paint[a].pos[1], markers_paint[a].pos[2]);
                        let pb = V3(markers_paint[b].pos[0], markers_paint[b].pos[1], markers_paint[b].pos[2]);
                        let da = pa.sub(cam.pos).dot(cam.f);
                        let db = pb.sub(cam.pos).dot(cam.f);
                        db.partial_cmp(&da).unwrap_or(std::cmp::Ordering::Equal)
                    });

                    for idx in order {
                        let m = &markers_paint[idx];
                        let pos = V3(m.pos[0], m.pos[1], m.pos[2]);
                        let fwd = V3(m.fwd[0], m.fwd[1], m.fwd[2]);
                        let col = match m.kind {
                            PreviewKind::Hmd => hmd_col,
                            PreviewKind::Controller => ctrl_col,
                            PreviewKind::Tracker => trk_col,
                        };
                        draw_line(window, pos, pos.add(fwd.mul(0.12)), col.alpha(0.75).into(), 2.0);
                        if let Some((pt, z)) = cam.project(pos) {
                            let r = (7.0 * (2.2 / z).min(1.6)).max(4.0);
                            let dot_bounds = Bounds {
                                origin: point(pt.x - px(r), pt.y - px(r)),
                                size: size(px(r * 2.0), px(r * 2.0)),
                            };
                            window.paint_quad(
                                fill(dot_bounds, col).corner_radii(px(r)),
                            );
                        }
                    }
                },
            )
            .size_full()
            .into_any_element()
        });

    let legend = div()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .px(rem(4.))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(rem(12.))
                .child(
                    div()
                        .text_size(rem(12.5))
                        .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                        .child(format!("{count} {}", tr(lang, "devices tracked"))),
                )
                .children(markers.iter().take(6).map(|m| {
                    let dot_col = match m.kind {
                        PreviewKind::Hmd => hmd_col,
                        PreviewKind::Controller => ctrl_col,
                        PreviewKind::Tracker => trk_col,
                    };
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(rem(5.))
                        .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(dot_col))
                        .child(
                            div()
                                .text_size(rem(11.5))
                                .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                                .child(tr_dyn(lang, &m.label).to_string()),
                        )
                })),
        )
        .child(
            div()
                .text_size(rem(12.))
                .text_color(color(ColorRole::ON_SURFACE_VARIANT))
                .child(tr(lang, "Drag to orbit  ·  Scroll to zoom")),
        );

    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(rem(12.))
        .child(viewport)
        .child(legend)
        .into_any_element()
}
