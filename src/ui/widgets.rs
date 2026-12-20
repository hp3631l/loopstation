use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Response, Rounding, Sense, Stroke, Ui, Vec2};
use std::f32::consts::{PI, TAU};

use crate::engine::track::TrackState;

pub fn state_color(state: TrackState) -> Color32 {
    // Authentic Boss RC-505mkII track LED status colors
    match state {
        TrackState::Empty => Color32::from_rgb(76, 78, 84),
        TrackState::WaitingToRec => Color32::from_rgb(255, 196, 61),
        TrackState::Recording => Color32::from_rgb(235, 36, 42),   // Boss Red
        TrackState::Playing => Color32::from_rgb(28, 212, 96),     // Boss Green
        TrackState::Overdubbing => Color32::from_rgb(255, 152, 24), // Boss Amber/Orange
        TrackState::WaitingToStop => Color32::from_rgb(228, 231, 236), // White standby
        TrackState::Stopped => Color32::from_rgb(138, 142, 150),   // Cool gray/silver
    }
}

pub fn state_label(state: TrackState) -> &'static str {
    match state {
        TrackState::Empty => "EMPTY",
        TrackState::WaitingToRec => "WAIT REC",
        TrackState::Recording => "REC",
        TrackState::Playing => "PLAY",
        TrackState::Overdubbing => "OVERDUB",
        TrackState::WaitingToStop => "WAIT STOP",
        TrackState::Stopped => "STOPPED",
    }
}

/// Draws subtle machined corner screws on a hardware chassis rect.
pub fn draw_chassis_screws(ui: &Ui, rect: Rect) {
    let painter = ui.painter();
    let inset = 8.0;
    let corners = [
        Pos2::new(rect.min.x + inset, rect.min.y + inset),
        Pos2::new(rect.max.x - inset, rect.min.y + inset),
        Pos2::new(rect.min.x + inset, rect.max.y - inset),
        Pos2::new(rect.max.x - inset, rect.max.y - inset),
    ];
    for c in corners {
        painter.circle_filled(c, 3.0, Color32::from_rgb(10, 11, 14));
        painter.circle_filled(c, 2.3, Color32::from_rgb(42, 46, 54));
        painter.circle_stroke(c, 2.3, Stroke::new(0.7_f32, Color32::from_rgb(68, 74, 86)));
        painter.line_segment(
            [c + Vec2::new(-1.3, -1.3), c + Vec2::new(1.3, 1.3)],
            Stroke::new(0.8_f32, Color32::from_rgb(16, 18, 22)),
        );
    }
}

/// Draws a thin glowing LED accent bar across the top of a track card.
pub fn draw_card_accent_bar(ui: &mut Ui, color: Color32, active: bool) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 3.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    if active {
        painter.rect_filled(rect, Rounding::same(1.5), color);
        painter.rect_filled(
            rect.expand2(Vec2::new(0.0, 1.5)),
            Rounding::same(2.5),
            color.gamma_multiply(0.22),
        );
    } else {
        painter.rect_filled(rect, Rounding::same(1.5), Color32::from_rgb(38, 42, 50));
    }
}

/// Draws a glowing hardware-style LED beat indicator dot.
pub fn draw_led_dot(ui: &mut Ui, active: bool, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    let c = rect.center();
    let r = size * 0.35;
    if active {
        painter.circle_filled(c, r * 1.6, color.gamma_multiply(0.26));
        painter.circle_filled(c, r, color);
        painter.circle_filled(
            c + Vec2::new(-r * 0.25, -r * 0.25),
            r * 0.32,
            Color32::WHITE.gamma_multiply(0.75),
        );
    } else {
        painter.circle_filled(c, r, Color32::from_rgb(24, 27, 34));
        painter.circle_stroke(c, r, Stroke::new(1.0_f32, Color32::from_rgb(46, 51, 62)));
    }
}

/// Tactile backlit rubber hardware pad with corner keycap badge and subtle bevel lighting.
#[allow(clippy::too_many_arguments)]
pub fn draw_hw_pad(
    ui: &mut Ui,
    key_hint: &str,
    label: &str,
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

    // Recessed outer pad well
    painter.rect_filled(rect, Rounding::same(6.0), Color32::from_rgb(8, 9, 12));

    let pad_rect = rect.shrink(1.5).translate(if pressed {
        Vec2::new(0.0, 0.8)
    } else {
        Vec2::ZERO
    });

    let body_col = if !enabled {
        Color32::from_rgb(24, 26, 32)
    } else if pressed {
        fill.gamma_multiply(1.15)
    } else if hovered {
        Color32::from_rgb(
            fill.r().saturating_add(14),
            fill.g().saturating_add(14),
            fill.b().saturating_add(14),
        )
    } else {
        fill
    };

    let border_col = if !enabled {
        Color32::from_rgb(38, 42, 50)
    } else if lit || pressed {
        accent
    } else if hovered {
        accent.gamma_multiply(0.85)
    } else {
        accent.gamma_multiply(0.50)
    };

    // Soft backlit glow behind active/lit pad
    if enabled && lit {
        painter.rect_stroke(
            rect.shrink(0.5),
            Rounding::same(6.5),
            Stroke::new(2.0_f32, accent.gamma_multiply(0.28)),
        );
    }

    painter.rect_filled(pad_rect, Rounding::same(5.0), body_col);
    painter.rect_stroke(pad_rect, Rounding::same(5.0), Stroke::new(1.0_f32, border_col));

    // Subtle top bevel sheen like moulded rubber/silicone hardware caps
    if enabled {
        let sheen = Rect::from_min_max(
            Pos2::new(pad_rect.min.x + 5.0, pad_rect.min.y + 1.5),
            Pos2::new(pad_rect.max.x - 5.0, pad_rect.min.y + 3.0),
        );
        painter.rect_filled(
            sheen,
            Rounding::same(1.0),
            Color32::WHITE.gamma_multiply(if pressed { 0.06 } else { 0.14 }),
        );
    }

    // Corner keycap legend badge (if key hint provided and pad is wide enough)
    let has_key = !key_hint.is_empty() && pad_rect.width() >= 44.0;
    let text_center = if has_key {
        let badge_w = (key_hint.len() as f32 * 6.2 + 7.0).clamp(15.0, 32.0);
        let badge_rect = Rect::from_min_size(
            Pos2::new(pad_rect.min.x + 4.0, pad_rect.center().y - 7.5),
            Vec2::new(badge_w, 15.0),
        );
        painter.rect_filled(
            badge_rect,
            Rounding::same(3.0),
            Color32::from_rgb(0, 0, 0).gamma_multiply(if enabled { 0.42 } else { 0.25 }),
        );
        painter.rect_stroke(
            badge_rect,
            Rounding::same(3.0),
            Stroke::new(0.8_f32, Color32::WHITE.gamma_multiply(if enabled { 0.20 } else { 0.08 })),
        );
        painter.text(
            badge_rect.center(),
            egui::Align2::CENTER_CENTER,
            key_hint,
            egui::FontId::monospace(9.5),
            if enabled {
                Color32::from_rgb(235, 240, 248)
            } else {
                Color32::from_rgb(100, 108, 122)
            },
        );
        Pos2::new(
            (badge_rect.max.x + pad_rect.max.x) * 0.5,
            pad_rect.center().y,
        )
    } else {
        pad_rect.center()
    };

    let fg = if enabled {
        Color32::from_rgb(248, 250, 252)
    } else {
        Color32::from_rgb(92, 100, 115)
    };
    let font_size = if pad_rect.height() >= 30.0 { 12.0 } else { 10.5 };
    painter.text(
        text_center,
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(font_size),
        fg,
    );

    response
}

/// Interactive hardware mixer fader (recessed slot + scale ticks + LED fill + machined cap).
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
    } else if total_width >= 195.0 {
        42.0
    } else {
        26.0
    };
    let val_w = if !show_labels {
        0.0
    } else if total_width >= 195.0 {
        40.0
    } else {
        34.0
    };
    let gap = if show_labels { 4.0 } else { 0.0 };
    let track_w = (total_width - label_w - val_w - gap * 2.0).max(44.0);

    let mut changed = false;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        if show_labels {
            ui.add_sized(
                [label_w, 18.0],
                egui::Label::new(
                    egui::RichText::new(label)
                        .size(10.5)
                        .strong()
                        .color(Color32::from_rgb(138, 146, 162)),
                ),
            );
        }

        let (rect, resp) = ui.allocate_exact_size(
            Vec2::new(track_w, 18.0),
            Sense::click_and_drag(),
        );
        let resp = resp.on_hover_cursor(CursorIcon::ResizeHorizontal).on_hover_text(tooltip);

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

            // Subtle scale ticks behind fader slot
            let tick_count = 6;
            for i in 0..=tick_count {
                let tx = rect.min.x + pad_x + (i as f32 / tick_count as f32) * usable_w;
                let is_center = bipolar && i * 2 == tick_count;
                let th = if is_center { 6.5 } else { 4.5 };
                painter.line_segment(
                    [Pos2::new(tx, cy - th), Pos2::new(tx, cy + th)],
                    Stroke::new(
                        if is_center { 1.2_f32 } else { 0.8_f32 },
                        if is_center {
                            Color32::from_rgb(120, 130, 148)
                        } else {
                            Color32::from_rgb(48, 53, 64)
                        },
                    ),
                );
            }

            // Recessed dark metal slot
            let slot_rect = Rect::from_min_max(
                Pos2::new(rect.min.x + pad_x - 2.0, cy - 2.5),
                Pos2::new(rect.max.x - pad_x + 2.0, cy + 2.5),
            );
            painter.rect_filled(slot_rect, Rounding::same(2.0), Color32::from_rgb(6, 7, 10));
            painter.rect_stroke(
                slot_rect,
                Rounding::same(2.0),
                Stroke::new(0.8_f32, Color32::from_rgb(40, 44, 54)),
            );

            // Colored LED fill strip along slot
            let fill_rect = if bipolar {
                let center_x = rect.min.x + pad_x + 0.5 * usable_w;
                let (x0, x1) = if cap_x < center_x {
                    (cap_x, center_x)
                } else {
                    (center_x, cap_x)
                };
                Rect::from_min_max(Pos2::new(x0, cy - 1.5), Pos2::new(x1, cy + 1.5))
            } else {
                Rect::from_min_max(
                    Pos2::new(rect.min.x + pad_x, cy - 1.5),
                    Pos2::new(cap_x, cy + 1.5),
                )
            };
            if fill_rect.width() > 1.0 {
                painter.rect_filled(fill_rect, Rounding::same(1.0), accent.gamma_multiply(0.9));
            }

            // Machined rectangular hardware fader cap
            let cap_rect = Rect::from_center_size(Pos2::new(cap_x, cy), Vec2::new(11.0, 15.0));
            let active = resp.hovered() || resp.dragged();
            painter.rect_filled(
                cap_rect.translate(Vec2::new(0.0, 1.0)),
                Rounding::same(2.5),
                Color32::from_rgb(0, 0, 0).gamma_multiply(0.55),
            );
            painter.rect_filled(
                cap_rect,
                Rounding::same(2.5),
                if active {
                    Color32::from_rgb(78, 86, 102)
                } else {
                    Color32::from_rgb(56, 62, 74)
                },
            );
            painter.rect_stroke(
                cap_rect,
                Rounding::same(2.5),
                Stroke::new(
                    0.9_f32,
                    if active {
                        accent
                    } else {
                        Color32::from_rgb(110, 118, 134)
                    },
                ),
            );
            // Center fader notch indicator line
            painter.line_segment(
                [Pos2::new(cap_x, cap_rect.min.y + 2.5), Pos2::new(cap_x, cap_rect.max.y - 2.5)],
                Stroke::new(1.5_f32, Color32::from_rgb(245, 248, 252)),
            );
        }

        if show_labels {
            ui.add_sized(
                [val_w, 18.0],
                egui::Label::new(
                    egui::RichText::new(format_val(*value))
                        .monospace()
                        .size(10.0)
                        .color(Color32::from_rgb(180, 190, 206)),
                ),
            );
        }
    });

    changed
}

/// Compact hardware-style toggle pill button with a custom active accent color.
pub fn toggle_chip(
    ui: &mut Ui,
    active: bool,
    text: &str,
    accent: Color32,
    size: Vec2,
) -> Response {
    let fill = if active {
        accent.gamma_multiply(0.24)
    } else {
        Color32::from_rgb(26, 29, 36)
    };
    let stroke = if active {
        Stroke::new(1.2_f32, accent.gamma_multiply(0.9))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(48, 53, 64))
    };
    let text_col = if active {
        Color32::from_rgb(248, 250, 252)
    } else {
        Color32::from_rgb(142, 150, 166)
    };
    let btn = egui::Button::new(egui::RichText::new(text).size(10.5).strong().color(text_col))
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(5.0))
        .min_size(size);
    ui.add_sized(size, btn)
}

/// Draws an authentic Boss RC-505 style illuminated 24-segment circular loop wheel.
/// Clicking it triggers Rec/Play/Dub.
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
    let radius = size * 0.45;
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

    // Soft ambient halo glow behind active RC-505 ring
    if matches!(
        state,
        TrackState::Recording
            | TrackState::Playing
            | TrackState::Overdubbing
            | TrackState::WaitingToRec
            | TrackState::WaitingToStop
    ) {
        let glow_alpha = if is_pulsing {
            0.10 + pulse * 0.14
        } else {
            0.10
        };
        painter.circle_filled(center, radius + 5.0, color.gamma_multiply(glow_alpha));
    }

    // Outer recessed rubber bezel + machined metallic ring
    painter.circle_filled(center, radius, Color32::from_rgb(8, 9, 12));
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(1.8_f32, Color32::from_rgb(46, 51, 62)),
    );
    painter.circle_filled(center, radius - 4.0, Color32::from_rgb(16, 18, 23));
    painter.circle_stroke(
        center,
        radius - 4.0,
        Stroke::new(1.0_f32, Color32::from_rgb(32, 36, 44)),
    );

    // RC-505 iconic 24-segment illuminated LED ring
    let ring_r = radius * 0.78;
    let seg_w = (size * 0.062).clamp(7.0, 10.5);
    let num_segs = 24_usize;
    let seg_step = TAU / num_segs as f32;
    let gap_rad = 0.065;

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
            TrackState::WaitingToRec => true,
            TrackState::Recording => true,
            TrackState::Stopped => s < active_segs || loop_seconds > 0.0,
            _ => s < active_segs,
        };

        let seg_col = if !is_lit {
            Color32::from_rgb(28, 31, 38)
        } else if state == TrackState::WaitingToRec {
            color.gamma_multiply(0.28 + pulse * 0.65)
        } else if state == TrackState::Recording {
            color.gamma_multiply(0.65 + pulse * 0.35)
        } else if state == TrackState::Stopped {
            if s < active_segs {
                color.gamma_multiply(0.55)
            } else {
                color.gamma_multiply(0.18)
            }
        } else {
            color
        };

        // Recessed dark LED socket
        painter.add(egui::Shape::line(
            vec![p0, pm, p1],
            Stroke::new(seg_w + 2.0, Color32::from_rgb(8, 9, 12)),
        ));
        if is_lit && state != TrackState::Stopped {
            painter.add(egui::Shape::line(
                vec![p0, pm, p1],
                Stroke::new(seg_w + 3.5, seg_col.gamma_multiply(0.25)),
            ));
        }
        painter.add(egui::Shape::line(
            vec![p0, pm, p1],
            Stroke::new(seg_w, seg_col),
        ));
    }

    // Playhead beacon dot with halo
    if matches!(
        state,
        TrackState::Playing | TrackState::Overdubbing | TrackState::WaitingToStop
    ) {
        let angle = -PI / 2.0 + playhead_norm * TAU;
        let dot_pos = Pos2::new(center.x + angle.cos() * ring_r, center.y + angle.sin() * ring_r);
        painter.circle_filled(dot_pos, 7.2, color.gamma_multiply(0.45));
        painter.circle_filled(dot_pos, 4.2, Color32::WHITE);
    }

    // Machined inner dial + recessed dark LCD center display
    let inner_dial_r = ring_r - seg_w * 0.72 - 5.0;
    painter.circle_filled(center, inner_dial_r, Color32::from_rgb(18, 20, 26));
    painter.circle_stroke(
        center,
        inner_dial_r,
        Stroke::new(1.0_f32, Color32::from_rgb(44, 49, 60)),
    );
    painter.circle_filled(center, inner_dial_r - 3.5, Color32::from_rgb(10, 12, 16));
    painter.circle_stroke(
        center,
        inner_dial_r - 3.5,
        Stroke::new(0.8_f32, Color32::from_rgb(28, 32, 40)),
    );

    // Center LCD typography
    let scale = (size / 150.0).clamp(0.78, 1.1);
    painter.text(
        center + Vec2::new(0.0, -17.0 * scale),
        egui::Align2::CENTER_CENTER,
        format!("TRK {track_num}"),
        egui::FontId::monospace(10.0 * scale),
        Color32::from_rgb(122, 132, 148),
    );
    let state_col = if state == TrackState::Empty {
        Color32::from_rgb(142, 150, 166)
    } else {
        color
    };
    painter.text(
        center + Vec2::new(0.0, -1.0 * scale),
        egui::Align2::CENTER_CENTER,
        state_label(state),
        egui::FontId::monospace(13.5 * scale),
        state_col,
    );
    let dur_text = if loop_seconds > 0.01 {
        format!("{loop_seconds:04.1}s")
    } else {
        "--.-s".to_string()
    };
    painter.text(
        center + Vec2::new(0.0, 15.0 * scale),
        egui::Align2::CENTER_CENTER,
        dur_text,
        egui::FontId::monospace(10.5 * scale),
        if loop_seconds > 0.01 {
            Color32::from_rgb(236, 239, 244)
        } else {
            Color32::from_rgb(120, 124, 132)
        },
    );

    if reverse || one_shot {
        let badge = match (reverse, one_shot) {
            (true, true) => "REV·1S",
            (true, false) => "REV",
            (false, true) => "1-SHOT",
            (false, false) => "",
        };
        let badge_col = if one_shot {
            Color32::from_rgb(235, 36, 42)
        } else {
            Color32::from_rgb(255, 152, 24)
        };
        painter.text(
            center + Vec2::new(0.0, 27.5 * scale),
            egui::Align2::CENTER_CENTER,
            badge,
            egui::FontId::monospace(8.5 * scale),
            badge_col,
        );
    }

    if response.hovered() {
        let hover_col = if state == TrackState::Empty {
            Color32::from_rgb(239, 54, 62).gamma_multiply(0.6)
        } else {
            color.gamma_multiply(0.75)
        };
        painter.circle_stroke(center, radius, Stroke::new(2.0_f32, hover_col));
    }

    response
}

/// Draws a segmented hardware-style stereo LED peak meter.
pub fn draw_stereo_meter(ui: &mut Ui, peak_l: f32, peak_r: f32, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, Rounding::same(3.0), Color32::from_rgb(7, 8, 11));
    painter.rect_stroke(
        rect,
        Rounding::same(3.0),
        Stroke::new(0.9_f32, Color32::from_rgb(38, 42, 52)),
    );

    let inner = rect.shrink2(Vec2::new(2.5, 2.5));
    let bar_h = ((inner.height() - 1.5) * 0.5).max(2.0);
    let seg_w = if width >= 110.0 { 5.5 } else { 4.2 };
    let gap = 1.5;
    let num_segs = ((inner.width() + gap) / (seg_w + gap)).floor().max(4.0) as usize;
    let actual_seg_w = (inner.width() - gap * (num_segs as f32 - 1.0)) / num_segs as f32;

    for (ch, peak) in [peak_l, peak_r].iter().enumerate() {
        let level = peak.clamp(0.0, 1.0);
        let y = inner.min.y + ch as f32 * (bar_h + 1.5);
        for s in 0..num_segs {
            let frac = (s as f32 + 0.7) / num_segs as f32;
            let lit = level >= frac - (0.35 / num_segs as f32);
            let base_col = if frac > 0.88 {
                Color32::from_rgb(239, 54, 62)
            } else if frac > 0.68 {
                Color32::from_rgb(245, 158, 11)
            } else {
                Color32::from_rgb(16, 205, 118)
            };
            let col = if lit {
                base_col
            } else {
                base_col.gamma_multiply(0.11)
            };
            let x = inner.min.x + s as f32 * (actual_seg_w + gap);
            let seg_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(actual_seg_w, bar_h));
            painter.rect_filled(seg_rect, Rounding::same(0.8), col);
        }
    }
}
