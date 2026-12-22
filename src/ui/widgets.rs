use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Response, Rounding, Sense, Stroke, Ui, Vec2};
use std::f32::consts::{PI, TAU};

use crate::engine::track::TrackState;

// Matte Boss RC-505mkII palette
pub const CHASSIS_BG: Color32 = Color32::from_rgb(22, 24, 28);
pub const PANEL_BG: Color32 = Color32::from_rgb(28, 30, 35);
pub const WELL_BG: Color32 = Color32::from_rgb(9, 10, 12);
pub const SEAM: Color32 = Color32::from_rgb(52, 55, 63);
pub const SILKSCREEN: Color32 = Color32::from_rgb(236, 238, 242);
pub const SILKSCREEN_DIM: Color32 = Color32::from_rgb(154, 159, 168);
pub const BOSS_RED: Color32 = Color32::from_rgb(235, 36, 42);
pub const BOSS_GREEN: Color32 = Color32::from_rgb(28, 212, 96);
pub const BOSS_AMBER: Color32 = Color32::from_rgb(255, 152, 24);
pub const BOSS_YELLOW: Color32 = Color32::from_rgb(255, 196, 61);

pub fn state_color(state: TrackState) -> Color32 {
    match state {
        TrackState::Empty => Color32::from_rgb(76, 78, 84),
        TrackState::WaitingToRec => BOSS_YELLOW,
        TrackState::Recording => BOSS_RED,
        TrackState::Playing => BOSS_GREEN,
        TrackState::Overdubbing => BOSS_AMBER,
        TrackState::WaitingToStop => Color32::from_rgb(228, 231, 236),
        TrackState::Stopped => Color32::from_rgb(138, 142, 150),
    }
}

pub fn state_label(state: TrackState) -> &'static str {
    match state {
        TrackState::Empty => "EMPTY",
        TrackState::WaitingToRec => "WAIT",
        TrackState::Recording => "REC",
        TrackState::Playing => "PLAY",
        TrackState::Overdubbing => "DUB",
        TrackState::WaitingToStop => "STOP..",
        TrackState::Stopped => "STOP",
    }
}

/// Draws a glowing hardware-style LED indicator dot.
pub fn draw_led_dot(ui: &mut Ui, active: bool, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    let c = rect.center();
    let r = size * 0.34;
    if active {
        painter.circle_filled(c, r * 1.8, color.gamma_multiply(0.24));
        painter.circle_filled(c, r, color);
        painter.circle_filled(
            c + Vec2::new(-r * 0.25, -r * 0.25),
            r * 0.30,
            Color32::WHITE.gamma_multiply(0.8),
        );
    } else {
        painter.circle_filled(c, r, Color32::from_rgb(18, 20, 24));
        painter.circle_stroke(c, r, Stroke::new(1.0_f32, Color32::from_rgb(48, 52, 60)));
    }
}

/// Flat matte silicone hardware pad with sharp bevel, recessed well, and optional subtle LED glow.
#[allow(clippy::too_many_arguments)]
pub fn draw_hw_pad(
    ui: &mut Ui,
    label: &str,
    sublabel: &str,
    size: Vec2,
    fill: Color32,
    accent: Color32,
    lit: bool,
    enabled: bool,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let response = if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    };

    let painter = ui.painter_at(rect);
    let pressed = enabled && response.is_pointer_button_down_on();
    let hovered = enabled && response.hovered();

    // Recessed bezel well
    painter.rect_filled(rect, Rounding::same(3.0), Color32::from_rgb(7, 8, 10));

    let pad_rect = rect.shrink(1.5).translate(if pressed {
        Vec2::new(0.0, 1.0)
    } else {
        Vec2::ZERO
    });

    let body_col = if !enabled {
        Color32::from_rgb(26, 28, 32)
    } else if pressed {
        Color32::from_rgb(
            fill.r().saturating_add(16),
            fill.g().saturating_add(16),
            fill.b().saturating_add(16),
        )
    } else if hovered {
        Color32::from_rgb(
            fill.r().saturating_add(10),
            fill.g().saturating_add(10),
            fill.b().saturating_add(10),
        )
    } else {
        fill
    };

    let border_col = if !enabled {
        Color32::from_rgb(40, 42, 48)
    } else if lit || pressed {
        accent
    } else if hovered {
        accent.gamma_multiply(0.75)
    } else {
        Color32::from_rgb(62, 66, 74)
    };

    if enabled && lit {
        painter.rect_stroke(
            rect.shrink(0.5),
            Rounding::same(3.5),
            Stroke::new(2.0_f32, accent.gamma_multiply(0.26)),
        );
    }

    painter.rect_filled(pad_rect, Rounding::same(2.0), body_col);
    painter.rect_stroke(pad_rect, Rounding::same(2.0), Stroke::new(1.0_f32, border_col));

    // Subtle top specular highlight like moulded rubber pads
    if enabled {
        let sheen = Rect::from_min_max(
            Pos2::new(pad_rect.min.x + 3.0, pad_rect.min.y + 1.0),
            Pos2::new(pad_rect.max.x - 3.0, pad_rect.min.y + 2.5),
        );
        painter.rect_filled(
            sheen,
            Rounding::same(0.5),
            Color32::WHITE.gamma_multiply(if pressed { 0.04 } else { 0.13 }),
        );
    }

    let fg = if !enabled {
        Color32::from_rgb(84, 88, 96)
    } else if lit {
        Color32::WHITE
    } else {
        Color32::from_rgb(218, 222, 228)
    };

    let stack_key = !sublabel.is_empty() && sublabel.len() > 2 && pad_rect.height() < 42.0;
    let font_size = if pad_rect.height() >= 40.0 {
        13.5
    } else if stack_key {
        10.5
    } else if pad_rect.height() >= 28.0 {
        11.0
    } else {
        9.5
    };
    if stack_key {
        painter.text(
            pad_rect.center() + Vec2::new(0.0, -5.5),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(font_size),
            fg,
        );
        painter.text(
            pad_rect.center() + Vec2::new(0.0, 6.5),
            egui::Align2::CENTER_CENTER,
            sublabel,
            egui::FontId::monospace(8.0),
            fg.gamma_multiply(0.62),
        );
    } else {
        painter.text(
            pad_rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(font_size),
            fg,
        );
        if !sublabel.is_empty() {
            painter.text(
                Pos2::new(pad_rect.min.x + 6.0, pad_rect.min.y + 4.0),
                egui::Align2::LEFT_TOP,
                sublabel,
                egui::FontId::monospace(if pad_rect.height() >= 40.0 { 9.5 } else { 8.5 }),
                fg.gamma_multiply(0.58),
            );
        }
    }

    response
}

/// Flat matte rectangular hardware switch (for UNDO, REDO, CLR, REV, 1-SHOT, SYNC, MET, etc.).
pub fn draw_hw_switch(
    ui: &mut Ui,
    active: bool,
    text: &str,
    accent: Color32,
    size: Vec2,
    enabled: bool,
) -> Response {
    let fill = if !enabled {
        Color32::from_rgb(24, 26, 30)
    } else if active {
        accent.gamma_multiply(0.24)
    } else {
        Color32::from_rgb(33, 35, 41)
    };
    let border = if !enabled {
        Color32::from_rgb(44, 47, 54)
    } else if active {
        accent
    } else {
        Color32::from_rgb(64, 68, 78)
    };
    let fg = if !enabled {
        Color32::from_rgb(98, 103, 112)
    } else if active {
        Color32::WHITE
    } else {
        Color32::from_rgb(196, 200, 208)
    };
    let btn = egui::Button::new(egui::RichText::new(text).size(10.0).strong().color(fg))
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .rounding(Rounding::same(2.0))
        .min_size(size);
    ui.add_enabled_ui(enabled, |ui| ui.add_sized(size, btn)).inner
}

/// Tall vertical hardware channel volume fader (Boss RC-505mkII style).
/// Double-click resets to `default_val`.
pub fn draw_vertical_fader(
    ui: &mut Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    height: f32,
    width: f32,
    accent: Color32,
    tooltip: &str,
) -> bool {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1e-6);

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let resp = resp
        .on_hover_cursor(CursorIcon::ResizeVertical)
        .on_hover_text(tooltip);

    let pad_y = 14.0;
    let usable_h = (rect.height() - pad_y * 2.0).max(1.0);
    let mut changed = false;

    if resp.double_clicked() {
        if (*value - default_val).abs() > 1e-5 {
            *value = default_val.clamp(min, max);
            changed = true;
        }
    } else if (resp.dragged() || resp.clicked()) && resp.interact_pointer_pos().is_some() {
        let py = resp.interact_pointer_pos().unwrap().y;
        let norm = 1.0 - ((py - (rect.min.y + pad_y)) / usable_h).clamp(0.0, 1.0);
        let new_val = min + norm * span;
        if (new_val - *value).abs() > 1e-5 {
            *value = new_val;
            changed = true;
        }
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter_at(rect);
        let cx = rect.center().x;
        let norm = ((*value - min) / span).clamp(0.0, 1.0);
        let cap_y = rect.max.y - pad_y - norm * usable_h;

        // Recessed fader bay background
        painter.rect_filled(rect, Rounding::same(3.0), Color32::from_rgb(15, 16, 20));
        painter.rect_stroke(rect, Rounding::same(3.0), Stroke::new(1.0_f32, Color32::from_rgb(44, 47, 54)));

        // Silkscreen calibration ticks + dB labels on left side
        let wide_bay = width >= 72.0;
        let num_ticks = 10;
        for i in 0..=num_ticks {
            let t = i as f32 / num_ticks as f32;
            let ty = rect.max.y - pad_y - t * usable_h;
            let major = i == 0 || i == 2 || i == 5 || i == 8 || i == 10;
            let inner_gap = 7.5;
            let tick_len = if major { 10.0 } else { 5.0 };
            let col = if i == 8 {
                SILKSCREEN
            } else if major {
                Color32::from_rgb(162, 167, 176)
            } else {
                Color32::from_rgb(72, 76, 86)
            };
            painter.line_segment(
                [Pos2::new(cx - inner_gap - tick_len, ty), Pos2::new(cx - inner_gap, ty)],
                Stroke::new(if major { 1.1_f32 } else { 0.8_f32 }, col),
            );
            painter.line_segment(
                [Pos2::new(cx + inner_gap, ty), Pos2::new(cx + inner_gap + tick_len, ty)],
                Stroke::new(if major { 1.1_f32 } else { 0.8_f32 }, col),
            );
            if wide_bay && major {
                let lbl = match i {
                    10 => "+6",
                    8 => "0",
                    5 => "-6",
                    2 => "-18",
                    0 => "-∞",
                    _ => "",
                };
                if !lbl.is_empty() {
                    painter.text(
                        Pos2::new(cx - inner_gap - tick_len - 4.0, ty),
                        egui::Align2::RIGHT_CENTER,
                        lbl,
                        egui::FontId::monospace(8.5),
                        if i == 8 { SILKSCREEN } else { SILKSCREEN_DIM },
                    );
                }
            }
        }

        // Recessed vertical slot
        let slot_rect = Rect::from_min_max(
            Pos2::new(cx - 3.5, rect.min.y + pad_y - 3.0),
            Pos2::new(cx + 3.5, rect.max.y - pad_y + 3.0),
        );
        painter.rect_filled(slot_rect, Rounding::same(1.5), Color32::from_rgb(5, 6, 8));
        painter.rect_stroke(slot_rect, Rounding::same(1.5), Stroke::new(0.8_f32, Color32::from_rgb(44, 46, 54)));

        // Subtle LED fill below cap
        if norm > 0.01 {
            let fill_rect = Rect::from_min_max(
                Pos2::new(cx - 1.5, cap_y),
                Pos2::new(cx + 1.5, rect.max.y - pad_y),
            );
            painter.rect_filled(fill_rect, Rounding::same(1.0), accent.gamma_multiply(0.88));
        }

        // Authentic machined rectangular Boss fader cap
        let active = resp.hovered() || resp.dragged();
        let cap_w = if wide_bay { 46.0 } else { 36.0 };
        let cap_h = if wide_bay { 22.0 } else { 18.0 };
        let cap_rect = Rect::from_center_size(Pos2::new(cx, cap_y), Vec2::new(cap_w, cap_h));
        painter.rect_filled(
            cap_rect.translate(Vec2::new(0.0, 2.0)),
            Rounding::same(2.0),
            Color32::from_rgb(0, 0, 0).gamma_multiply(0.65),
        );
        painter.rect_filled(
            cap_rect,
            Rounding::same(2.0),
            if active {
                Color32::from_rgb(66, 70, 78)
            } else {
                Color32::from_rgb(48, 51, 58)
            },
        );
        // Subtle top/bottom bevel ridges on cap
        painter.rect_filled(
            Rect::from_min_max(cap_rect.min + Vec2::new(1.0, 1.0), Pos2::new(cap_rect.max.x - 1.0, cap_rect.min.y + 4.5)),
            Rounding::same(1.0),
            Color32::WHITE.gamma_multiply(0.10),
        );
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(cap_rect.min.x + 1.0, cap_rect.max.y - 4.5), cap_rect.max - Vec2::new(1.0, 1.0)),
            Rounding::same(1.0),
            Color32::BLACK.gamma_multiply(0.28),
        );
        painter.rect_stroke(
            cap_rect,
            Rounding::same(2.0),
            Stroke::new(
                1.0_f32,
                if active {
                    accent
                } else {
                    Color32::from_rgb(96, 102, 114)
                },
            ),
        );
        // White center indicator line
        painter.line_segment(
            [Pos2::new(cap_rect.min.x + 3.0, cap_y), Pos2::new(cap_rect.max.x - 3.0, cap_y)],
            Stroke::new(2.0_f32, Color32::from_rgb(245, 247, 250)),
        );
    }

    changed
}

/// Tall vertical stereo segmented LED peak meter paired with a channel fader.
pub fn draw_vertical_stereo_meter(ui: &mut Ui, peak_l: f32, peak_r: f32, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Rounding::same(2.0), Color32::from_rgb(7, 8, 10));
    painter.rect_stroke(rect, Rounding::same(2.0), Stroke::new(0.8_f32, Color32::from_rgb(36, 38, 44)));

    let inner = rect.shrink2(Vec2::new(2.5, 3.0));
    let bar_w = ((inner.width() - 2.0) * 0.5).max(2.0);
    let seg_h = 3.5;
    let gap = 1.5;
    let num_segs = ((inner.height() + gap) / (seg_h + gap)).floor().max(6.0) as usize;
    let actual_h = (inner.height() - gap * (num_segs as f32 - 1.0)) / num_segs as f32;

    for (ch, peak) in [peak_l, peak_r].iter().enumerate() {
        let level = peak.clamp(0.0, 1.0);
        let x = inner.min.x + ch as f32 * (bar_w + 2.0);
        for s in 0..num_segs {
            let frac = (s as f32 + 0.7) / num_segs as f32;
            let lit = level >= frac - (0.35 / num_segs as f32);
            let base_col = if frac > 0.88 {
                BOSS_RED
            } else if frac > 0.68 {
                BOSS_AMBER
            } else {
                BOSS_GREEN
            };
            let col = if lit {
                base_col
            } else {
                base_col.gamma_multiply(0.11)
            };
            let y = inner.max.y - (s as f32 + 1.0) * actual_h - s as f32 * gap;
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(x, y), Vec2::new(bar_w, actual_h)),
                Rounding::same(0.5),
                col,
            );
        }
    }
}

/// Interactive horizontal hardware mixer fader (for Input FX, Track FX, Pan, Gain, Master).
/// Double-click resets to `default_val`.
#[allow(clippy::too_many_arguments)]
pub fn draw_hw_fader(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_val: f32,
    total_width: f32,
    accent: Color32,
    bipolar: bool,
    format_val: impl FnOnce(f32) -> String,
    tooltip: &str,
) -> bool {
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(1e-6);

    let show_labels = !label.is_empty();
    let label_w = if !show_labels {
        0.0
    } else if total_width >= 180.0 {
        40.0
    } else if total_width >= 115.0 {
        30.0
    } else {
        26.0
    };
    let val_w = if !show_labels {
        0.0
    } else if total_width >= 180.0 {
        34.0
    } else if total_width >= 115.0 {
        26.0
    } else {
        22.0
    };
    let gap = if show_labels { 3.0 } else { 0.0 };
    let track_w = (total_width - label_w - val_w - gap * 2.0).max(34.0);

    let mut changed = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        if show_labels {
            ui.add_sized(
                [label_w, 17.0],
                egui::Label::new(
                    egui::RichText::new(label)
                        .size(9.5)
                        .strong()
                        .color(SILKSCREEN_DIM),
                ),
            );
        }

        let (rect, resp) = ui.allocate_exact_size(Vec2::new(track_w, 17.0), Sense::click_and_drag());
        let resp = resp
            .on_hover_cursor(CursorIcon::ResizeHorizontal)
            .on_hover_text(tooltip);

        let pad_x = 6.0;
        let usable_w = (rect.width() - pad_x * 2.0).max(1.0);

        if resp.double_clicked() {
            if (*value - default_val).abs() > 1e-5 {
                *value = default_val.clamp(min, max);
                changed = true;
            }
        } else if (resp.dragged() || resp.clicked()) && resp.interact_pointer_pos().is_some() {
            let px = resp.interact_pointer_pos().unwrap().x;
            let norm = ((px - (rect.min.x + pad_x)) / usable_w).clamp(0.0, 1.0);
            let new_val = min + norm * span;
            if (new_val - *value).abs() > 1e-5 {
                *value = new_val;
                changed = true;
            }
        }

        if ui.is_rect_visible(rect) {
            let painter = ui.painter_at(rect);
            let cy = rect.center().y;
            let norm = ((*value - min) / span).clamp(0.0, 1.0);
            let cap_x = rect.min.x + pad_x + norm * usable_w;

            for i in 0..=6 {
                let tx = rect.min.x + pad_x + (i as f32 / 6.0) * usable_w;
                let is_center = bipolar && i == 3;
                let th = if is_center { 6.0 } else { 4.0 };
                painter.line_segment(
                    [Pos2::new(tx, cy - th), Pos2::new(tx, cy + th)],
                    Stroke::new(
                        if is_center { 1.1_f32 } else { 0.7_f32 },
                        if is_center {
                            Color32::from_rgb(128, 132, 140)
                        } else {
                            Color32::from_rgb(48, 50, 56)
                        },
                    ),
                );
            }

            let slot_rect = Rect::from_min_max(
                Pos2::new(rect.min.x + pad_x - 2.0, cy - 2.2),
                Pos2::new(rect.max.x - pad_x + 2.0, cy + 2.2),
            );
            painter.rect_filled(slot_rect, Rounding::same(1.0), Color32::from_rgb(5, 6, 8));
            painter.rect_stroke(
                slot_rect,
                Rounding::same(1.0),
                Stroke::new(0.7_f32, Color32::from_rgb(38, 40, 46)),
            );

            let fill_rect = if bipolar {
                let center_x = rect.min.x + pad_x + 0.5 * usable_w;
                let (x0, x1) = if cap_x < center_x {
                    (cap_x, center_x)
                } else {
                    (center_x, cap_x)
                };
                Rect::from_min_max(Pos2::new(x0, cy - 1.3), Pos2::new(x1, cy + 1.3))
            } else {
                Rect::from_min_max(
                    Pos2::new(rect.min.x + pad_x, cy - 1.3),
                    Pos2::new(cap_x, cy + 1.3),
                )
            };
            if fill_rect.width() > 1.0 {
                painter.rect_filled(fill_rect, Rounding::same(0.8), accent.gamma_multiply(0.9));
            }

            let cap_rect = Rect::from_center_size(Pos2::new(cap_x, cy), Vec2::new(9.5, 13.5));
            let active = resp.hovered() || resp.dragged();
            painter.rect_filled(
                cap_rect.translate(Vec2::new(0.0, 1.0)),
                Rounding::same(1.5),
                Color32::BLACK.gamma_multiply(0.55),
            );
            painter.rect_filled(
                cap_rect,
                Rounding::same(1.5),
                if active {
                    Color32::from_rgb(76, 80, 90)
                } else {
                    Color32::from_rgb(54, 57, 64)
                },
            );
            painter.rect_stroke(
                cap_rect,
                Rounding::same(1.5),
                Stroke::new(
                    0.9_f32,
                    if active {
                        accent
                    } else {
                        Color32::from_rgb(104, 108, 118)
                    },
                ),
            );
            painter.line_segment(
                [
                    Pos2::new(cap_x, cap_rect.min.y + 2.0),
                    Pos2::new(cap_x, cap_rect.max.y - 2.0),
                ],
                Stroke::new(1.3_f32, Color32::WHITE),
            );
        }

        if show_labels {
            ui.add_sized(
                [val_w, 17.0],
                egui::Label::new(
                    egui::RichText::new(format_val(*value))
                        .monospace()
                        .size(9.5)
                        .color(Color32::from_rgb(186, 190, 198)),
                ),
            );
        }
    });

    changed
}

/// Draws an authentic Boss RC-505mkII illuminated 24-segment circular loop wheel.
#[allow(clippy::too_many_arguments)]
pub fn draw_loop_wheel(
    ui: &mut Ui,
    track_num: usize,
    state: TrackState,
    playhead_norm: f32,
    loop_seconds: f32,
    reverse: bool,
    one_shot: bool,
    size: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let response = response.on_hover_cursor(CursorIcon::PointingHand);

    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = size * 0.46;
    let color = state_color(state);
    let time = ui.input(|i| i.time) as f32;

    let is_pulsing = matches!(
        state,
        TrackState::Recording | TrackState::WaitingToRec | TrackState::WaitingToStop
    );
    let pulse = if is_pulsing {
        0.5 + 0.5 * (time * 6.5).sin()
    } else {
        0.0
    };

    if matches!(
        state,
        TrackState::Recording
            | TrackState::Playing
            | TrackState::Overdubbing
            | TrackState::WaitingToRec
            | TrackState::WaitingToStop
    ) {
        let glow_alpha = if is_pulsing {
            0.09 + pulse * 0.14
        } else {
            0.10
        };
        painter.circle_filled(center, radius + 4.0, color.gamma_multiply(glow_alpha));
    }

    // Recessed matte bezel
    painter.circle_filled(center, radius, WELL_BG);
    painter.circle_stroke(center, radius, Stroke::new(1.5_f32, Color32::from_rgb(48, 50, 56)));
    painter.circle_filled(center, radius - 3.0, Color32::from_rgb(16, 17, 20));

    let ring_r = radius * 0.78;
    let seg_w = (size * 0.068).clamp(5.5, 9.5);
    let num_segs = 24_usize;
    let seg_step = TAU / num_segs as f32;
    let gap_rad = 0.075;

    let active_segs = match state {
        TrackState::Empty => 0,
        TrackState::Recording | TrackState::WaitingToRec => num_segs,
        TrackState::Stopped => (num_segs as f32 * playhead_norm.clamp(0.0, 1.0)).ceil() as usize,
        _ => ((playhead_norm.clamp(0.0, 1.0) * num_segs as f32).ceil() as usize).max(1),
    };

    for s in 0..num_segs {
        let a0 = -PI / 2.0 + s as f32 * seg_step + gap_rad * 0.5;
        let a1 = -PI / 2.0 + (s + 1) as f32 * seg_step - gap_rad * 0.5;
        let p0 = Pos2::new(center.x + a0.cos() * ring_r, center.y + a0.sin() * ring_r);
        let pm = Pos2::new(
            center.x + ((a0 + a1) * 0.5).cos() * ring_r,
            center.y + ((a0 + a1) * 0.5).sin() * ring_r,
        );
        let p1 = Pos2::new(center.x + a1.cos() * ring_r, center.y + a1.sin() * ring_r);

        let is_lit = match state {
            TrackState::Empty => false,
            TrackState::WaitingToRec | TrackState::Recording => true,
            TrackState::Stopped => s < active_segs || loop_seconds > 0.0,
            _ => s < active_segs,
        };

        let seg_col = if !is_lit {
            Color32::from_rgb(30, 32, 37)
        } else if state == TrackState::WaitingToRec {
            color.gamma_multiply(0.30 + pulse * 0.65)
        } else if state == TrackState::Recording {
            color.gamma_multiply(0.68 + pulse * 0.32)
        } else if state == TrackState::Stopped {
            if s < active_segs {
                color.gamma_multiply(0.55)
            } else {
                color.gamma_multiply(0.18)
            }
        } else {
            color
        };

        painter.add(egui::Shape::line(
            vec![p0, pm, p1],
            Stroke::new(seg_w + 1.5, WELL_BG),
        ));
        if is_lit && state != TrackState::Stopped {
            painter.add(egui::Shape::line(
                vec![p0, pm, p1],
                Stroke::new(seg_w + 3.0, seg_col.gamma_multiply(0.24)),
            ));
        }
        painter.add(egui::Shape::line(
            vec![p0, pm, p1],
            Stroke::new(seg_w, seg_col),
        ));
    }

    if matches!(
        state,
        TrackState::Playing | TrackState::Overdubbing | TrackState::WaitingToStop
    ) {
        let angle = -PI / 2.0 + playhead_norm * TAU;
        let dot_pos = Pos2::new(center.x + angle.cos() * ring_r, center.y + angle.sin() * ring_r);
        painter.circle_filled(dot_pos, 6.0, color.gamma_multiply(0.45));
        painter.circle_filled(dot_pos, 3.6, Color32::WHITE);
    }

    let inner_r = ring_r - seg_w * 0.72 - 4.0;
    painter.circle_filled(center, inner_r, WELL_BG);
    painter.circle_stroke(center, inner_r, Stroke::new(1.0_f32, Color32::from_rgb(40, 42, 48)));

    let scale = (size / 120.0).clamp(0.75, 1.15);
    painter.text(
        center + Vec2::new(0.0, -14.0 * scale),
        egui::Align2::CENTER_CENTER,
        format!("{track_num}"),
        egui::FontId::monospace(10.0 * scale),
        SILKSCREEN_DIM,
    );
    let state_col = if state == TrackState::Empty {
        Color32::from_rgb(138, 142, 150)
    } else {
        color
    };
    painter.text(
        center + Vec2::new(0.0, 0.0),
        egui::Align2::CENTER_CENTER,
        state_label(state),
        egui::FontId::monospace(13.0 * scale),
        state_col,
    );
    let dur_text = if loop_seconds > 0.01 {
        format!("{loop_seconds:04.1}s")
    } else {
        "--.-s".to_string()
    };
    painter.text(
        center + Vec2::new(0.0, 14.0 * scale),
        egui::Align2::CENTER_CENTER,
        dur_text,
        egui::FontId::monospace(9.5 * scale),
        if loop_seconds > 0.01 {
            SILKSCREEN
        } else {
            Color32::from_rgb(100, 104, 112)
        },
    );

    if reverse || one_shot {
        let badge = match (reverse, one_shot) {
            (true, true) => "R·1S",
            (true, false) => "REV",
            (false, true) => "1-S",
            (false, false) => "",
        };
        painter.text(
            center + Vec2::new(0.0, 24.0 * scale),
            egui::Align2::CENTER_CENTER,
            badge,
            egui::FontId::monospace(8.0 * scale),
            if one_shot { BOSS_RED } else { BOSS_AMBER },
        );
    }

    if response.hovered() {
        painter.circle_stroke(
            center,
            radius,
            Stroke::new(1.5_f32, if state == TrackState::Empty { BOSS_RED.gamma_multiply(0.6) } else { color.gamma_multiply(0.7) }),
        );
    }

    response
}

/// Draws a compact horizontal segmented stereo LED peak meter.
pub fn draw_stereo_meter(ui: &mut Ui, peak_l: f32, peak_r: f32, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Rounding::same(2.0), WELL_BG);
    painter.rect_stroke(rect, Rounding::same(2.0), Stroke::new(0.8_f32, Color32::from_rgb(38, 40, 46)));

    let inner = rect.shrink2(Vec2::new(2.0, 2.0));
    let bar_h = ((inner.height() - 1.5) * 0.5).max(2.0);
    let seg_w = 4.5;
    let gap = 1.2;
    let num_segs = ((inner.width() + gap) / (seg_w + gap)).floor().max(4.0) as usize;
    let actual_w = (inner.width() - gap * (num_segs as f32 - 1.0)) / num_segs as f32;

    for (ch, peak) in [peak_l, peak_r].iter().enumerate() {
        let level = peak.clamp(0.0, 1.0);
        let y = inner.min.y + ch as f32 * (bar_h + 1.5);
        for s in 0..num_segs {
            let frac = (s as f32 + 0.7) / num_segs as f32;
            let lit = level >= frac - (0.35 / num_segs as f32);
            let base_col = if frac > 0.88 {
                BOSS_RED
            } else if frac > 0.68 {
                BOSS_AMBER
            } else {
                BOSS_GREEN
            };
            let col = if lit {
                base_col
            } else {
                base_col.gamma_multiply(0.11)
            };
            let x = inner.min.x + s as f32 * (actual_w + gap);
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(x, y), Vec2::new(actual_w, bar_h)),
                Rounding::same(0.5),
                col,
            );
        }
    }
}
