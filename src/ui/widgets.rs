use eframe::egui::{self, Color32, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use std::f32::consts::{PI, TAU};

use crate::engine::track::TrackState;

pub fn state_color(state: TrackState) -> Color32 {
    match state {
        TrackState::Empty => Color32::from_rgb(55, 65, 81),
        TrackState::WaitingToRec => Color32::from_rgb(250, 204, 21),
        TrackState::Recording => Color32::from_rgb(239, 68, 68),
        TrackState::Playing => Color32::from_rgb(34, 197, 94),
        TrackState::Overdubbing => Color32::from_rgb(245, 158, 11),
        TrackState::WaitingToStop => Color32::from_rgb(56, 189, 248),
        TrackState::Stopped => Color32::from_rgb(100, 116, 139),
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

/// Draws an RC-505 style circular loop wheel. Clicking it triggers Rec/Play/Dub.
pub fn draw_loop_wheel(
    ui: &mut Ui,
    track_num: usize,
    state: TrackState,
    playhead_norm: f32,
    loop_seconds: f32,
    size: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }

    let painter = ui.painter_at(rect);
    let center = rect.center();
    let radius = size * 0.45;
    let color = state_color(state);

    // Outer hardware bezel
    painter.circle_filled(center, radius, Color32::from_rgb(18, 21, 28));
    painter.circle_stroke(center, radius, Stroke::new(2.0_f32, Color32::from_rgb(45, 52, 66)));

    // Subtle background track ring
    let ring_r = radius * 0.80;
    painter.circle_stroke(center, ring_r, Stroke::new(8.0_f32, Color32::from_rgb(30, 35, 45)));

    // 4-beat quadrant ticks
    for i in 0..16 {
        let angle = -PI / 2.0 + (i as f32 / 16.0) * TAU;
        let inner = if i % 4 == 0 { ring_r - 9.0 } else { ring_r - 5.0 };
        let outer = ring_r + 5.0;
        let p1 = Pos2::new(center.x + angle.cos() * inner, center.y + angle.sin() * inner);
        let p2 = Pos2::new(center.x + angle.cos() * outer, center.y + angle.sin() * outer);
        let tick_col = if i % 4 == 0 {
            Color32::from_rgb(90, 100, 120)
        } else {
            Color32::from_rgb(45, 52, 66)
        };
        painter.line_segment([p1, p2], Stroke::new(1.5_f32, tick_col));
    }

    // Active progress arc
    let arc_fraction = match state {
        TrackState::Empty => 0.0,
        TrackState::Recording => 1.0,
        _ => playhead_norm.clamp(0.0, 1.0),
    };

    if arc_fraction > 0.005 {
        let segments = ((arc_fraction * 64.0).ceil() as usize).max(2);
        let mut points = Vec::with_capacity(segments + 1);
        for s in 0..=segments {
            let t = s as f32 / segments as f32;
            let angle = -PI / 2.0 + t * arc_fraction * TAU;
            points.push(Pos2::new(
                center.x + angle.cos() * ring_r,
                center.y + angle.sin() * ring_r,
            ));
        }
        // Soft outer glow
        painter.add(egui::Shape::line(
            points.clone(),
            Stroke::new(12.0_f32, color.gamma_multiply(0.25)),
        ));
        painter.add(egui::Shape::line(points, Stroke::new(6.5_f32, color)));
    } else if state != TrackState::Empty {
        // Subtle ring when stopped at 0
        painter.circle_stroke(center, ring_r, Stroke::new(4.0_f32, color.gamma_multiply(0.35)));
    }

    // Playhead dot
    if matches!(
        state,
        TrackState::Playing | TrackState::Overdubbing | TrackState::WaitingToStop
    ) {
        let angle = -PI / 2.0 + playhead_norm * TAU;
        let dot_pos = Pos2::new(center.x + angle.cos() * ring_r, center.y + angle.sin() * ring_r);
        painter.circle_filled(dot_pos, 5.5, Color32::WHITE);
    }

    // Center text: Track # + State + Duration
    painter.text(
        center + Vec2::new(0.0, -14.0),
        egui::Align2::CENTER_CENTER,
        format!("TRK {track_num}"),
        egui::FontId::proportional(11.0),
        Color32::from_rgb(148, 163, 184),
    );
    painter.text(
        center + Vec2::new(0.0, 2.0),
        egui::Align2::CENTER_CENTER,
        state_label(state),
        egui::FontId::proportional(14.0),
        color,
    );
    let dur_text = if loop_seconds > 0.01 {
        format!("{loop_seconds:.1}s")
    } else {
        "--".to_string()
    };
    painter.text(
        center + Vec2::new(0.0, 18.0),
        egui::Align2::CENTER_CENTER,
        dur_text,
        egui::FontId::monospace(11.0),
        Color32::from_rgb(148, 163, 184),
    );

    if response.hovered() {
        painter.circle_stroke(center, radius, Stroke::new(2.0_f32, Color32::from_rgb(148, 163, 184)));
    }

    response
}

/// Draws a stereo horizontal or vertical peak meter.
pub fn draw_stereo_meter(ui: &mut Ui, peak_l: f32, peak_r: f32, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, Color32::from_rgb(15, 18, 24));

    let bar_h = (height - 4.0) * 0.5;
    for (idx, peak) in [peak_l, peak_r].iter().enumerate() {
        let level = peak.clamp(0.0, 1.0);
        let y = rect.min.y + 1.5 + idx as f32 * (bar_h + 1.0);
        let bar_rect = Rect::from_min_size(
            Pos2::new(rect.min.x + 2.0, y),
            Vec2::new((width - 4.0) * level, bar_h),
        );
        let col = if level > 0.90 {
            Color32::from_rgb(239, 68, 68)
        } else if level > 0.70 {
            Color32::from_rgb(245, 158, 11)
        } else {
            Color32::from_rgb(34, 197, 94)
        };
        if level > 0.005 {
            painter.rect_filled(bar_rect, 2.0, col);
        }
    }
}
