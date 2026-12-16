use crate::model::{
    format_si, grid_to_screen, lerp_color, voltage_color, CircuitDoc, CurrentDotsMode, Kind, Part,
    PartLiveState, ScopeTrace, SimSnapshot, Theme, Waveform, GRID,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Sense, Stroke, Vec2,
};
use std::collections::HashMap;

pub fn draw_grid(painter: &Painter, rect: Rect, origin: Pos2, zoom: f32, theme: Theme) {
    painter.rect_filled(rect, 0.0, theme.canvas_bg());
    let step = (GRID * zoom).max(6.0);
    let minor = Stroke::new(1.0, theme.grid_minor());
    let major = Stroke::new(1.0, theme.grid_major());

    let start_gx = ((rect.left() - origin.x) / step).floor() as i32 - 1;
    let end_gx = ((rect.right() - origin.x) / step).ceil() as i32 + 1;
    let start_gy = ((rect.top() - origin.y) / step).floor() as i32 - 1;
    let end_gy = ((rect.bottom() - origin.y) / step).ceil() as i32 + 1;

    for gx in start_gx..=end_gx {
        let x = origin.x + (gx as f32) * step;
        if x >= rect.left() && x <= rect.right() {
            let s = if gx.rem_euclid(4) == 0 { major } else { minor };
            painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], s);
        }
    }
    for gy in start_gy..=end_gy {
        let y = origin.y + (gy as f32) * step;
        if y >= rect.top() && y <= rect.bottom() {
            let s = if gy.rem_euclid(4) == 0 { major } else { minor };
            painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], s);
        }
    }
}

pub fn draw_wires_and_dots(
    painter: &Painter,
    doc: &CircuitDoc,
    snap: &SimSnapshot,
    origin: Pos2,
    zoom: f32,
    anim_phase: f64,
    selected_wire: Option<usize>,
) {
    let mut point_degree: HashMap<(i32, i32), usize> = HashMap::new();
    for w in &doc.wires {
        *point_degree.entry(w.a).or_insert(0) += 1;
        *point_degree.entry(w.b).or_insert(0) += 1;
    }
    for p in &doc.parts {
        for (pt, _) in p.terminals_grid() {
            *point_degree.entry(pt).or_insert(0) += 1;
        }
    }

    // Draw wire lines
    for (idx, w) in doc.wires.iter().enumerate() {
        let pa = grid_to_screen(w.a.0, w.a.1, origin, zoom);
        let pb = grid_to_screen(w.b.0, w.b.1, origin, zoom);
        let va = snap.point_voltages.get(&w.a).copied().unwrap_or(0.0);
        let vb = snap.point_voltages.get(&w.b).copied().unwrap_or(0.0);
        let v_avg = 0.5 * (va + vb);
        let col = if selected_wire == Some(idx) {
            Color32::from_rgb(66, 150, 245)
        } else {
            voltage_color(v_avg, doc.settings.theme, doc.settings.voltage_color)
        };
        let width = if selected_wire == Some(idx) {
            3.6 * zoom
        } else {
            2.3 * zoom
        };
        painter.line_segment([pa, pb], Stroke::new(width.max(1.5), col));
    }

    // Draw animated current dots (bright yellow squares like iCircuit)
    if doc.settings.current_dots != CurrentDotsMode::Off && snap.error.is_none() {
        let dot_color = Color32::from_rgb(245, 232, 22);
        let dot_half = (2.6 * zoom).clamp(2.0, 4.2);
        let spacing = 18.0 * zoom;

        for (idx, w) in doc.wires.iter().enumerate() {
            let curr = snap.wire_currents.get(idx).copied().unwrap_or(0.0);
            let mag = curr.abs();
            if mag < 2e-5 {
                continue;
            }
            let pa = grid_to_screen(w.a.0, w.a.1, origin, zoom);
            let pb = grid_to_screen(w.b.0, w.b.1, origin, zoom);
            let delta = pb - pa;
            let len = delta.length();
            if len < 4.0 {
                continue;
            }
            let dir = delta / len;
            let sign = match doc.settings.current_dots {
                CurrentDotsMode::ConventionalFlow => {
                    if curr >= 0.0 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                CurrentDotsMode::ElectronFlow => {
                    if curr >= 0.0 {
                        -1.0
                    } else {
                        1.0
                    }
                }
                CurrentDotsMode::Off => 0.0,
            };

            let speed = (1.0 + (mag * 50.0).ln_1p() * 1.4).clamp(0.6, 6.0);
            let offset = (anim_phase * speed * (sign as f64)).rem_euclid(1.0) as f32;
            let count = (len / spacing).ceil() as i32;
            for k in 0..=count {
                let d = ((k as f32) + offset) * spacing;
                if d >= 2.0 && d <= len - 2.0 {
                    let pos = pa + dir * d;
                    let r = Rect::from_center_size(pos, Vec2::splat(dot_half * 2.0));
                    painter.rect_filled(r, 0.5, dot_color);
                }
            }
        }
    }

    // Junction dots where 3+ connections meet
    for (pt, deg) in point_degree {
        if deg >= 3 {
            let pos = grid_to_screen(pt.0, pt.1, origin, zoom);
            let v = snap.point_voltages.get(&pt).copied().unwrap_or(0.0);
            let col = voltage_color(v, doc.settings.theme, doc.settings.voltage_color);
            painter.circle_filled(pos, (3.6 * zoom).max(2.5), col);
        }
    }
}

pub fn draw_part(
    painter: &Painter,
    part: &Part,
    live: Option<&PartLiveState>,
    theme: Theme,
    use_iec: bool,
    voltage_color_enabled: bool,
    origin: Pos2,
    zoom: f32,
    selected: bool,
    is_error: bool,
    show_terminals: bool,
) {
    let center = grid_to_screen(part.gx, part.gy, origin, zoom);
    let step = GRID * zoom;
    let base_stroke = Stroke::new((2.2 * zoom).max(1.5), theme.symbol_stroke());
    let text_col = theme.text();

    let v0 = live.and_then(|s| s.terminal_voltages.first().copied()).unwrap_or(0.0);
    let v1 = live.and_then(|s| s.terminal_voltages.get(1).copied()).unwrap_or(0.0);
    let c0 = voltage_color(v0, theme, voltage_color_enabled);
    let c1 = voltage_color(v1, theme, voltage_color_enabled);

    // Draw connecting leads from terminals to symbol body
    let rot_vec = |dx: f32, dy: f32| -> Vec2 {
        match part.rotation % 4 {
            0 => Vec2::new(dx, dy),
            1 => Vec2::new(-dy, dx),
            2 => Vec2::new(-dx, -dy),
            _ => Vec2::new(dy, -dx),
        }
    };
    let pt_at = |dx: f32, dy: f32| -> Pos2 { center + rot_vec(dx * step, dy * step) };

    match part.kind {
        Kind::Ground => {
            let p_top = pt_at(0.0, -1.0);
            let p_mid = pt_at(0.0, 0.0);
            let g_col = theme.neutral_wire();
            let s = Stroke::new((2.2 * zoom).max(1.5), g_col);
            painter.line_segment([p_top, p_mid], s);
            painter.line_segment([pt_at(-0.65, 0.0), pt_at(0.65, 0.0)], s);
            painter.line_segment([pt_at(-0.4, 0.28), pt_at(0.4, 0.28)], s);
            painter.line_segment([pt_at(-0.18, 0.56), pt_at(0.18, 0.56)], s);
        }
        Kind::DcRail => {
            let p_bot = pt_at(0.0, 1.0);
            let p_top = pt_at(0.0, 0.0);
            painter.line_segment([p_bot, p_top], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(-0.45, 0.0), pt_at(0.45, 0.0)], Stroke::new(2.4 * zoom, c0));
            painter.text(
                pt_at(0.0, -0.35),
                Align2::CENTER_BOTTOM,
                format!("+{}", format_si(part.value, "V")),
                FontId::proportional(12.0 * zoom),
                text_col,
            );
        }
        Kind::VoltageSource => {
            let p_top = pt_at(0.0, -2.0);
            let p_bot = pt_at(0.0, 2.0);
            painter.line_segment([p_top, pt_at(0.0, -0.45)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([p_bot, pt_at(0.0, 0.45)], Stroke::new(2.2 * zoom, c1));

            let plate_stroke = Stroke::new((2.4 * zoom).max(1.6), theme.symbol_stroke());
            let thin_stroke = Stroke::new((3.4 * zoom).max(2.0), theme.symbol_stroke());
            painter.line_segment([pt_at(-0.7, -0.45), pt_at(0.7, -0.45)], plate_stroke);
            painter.line_segment([pt_at(-0.35, -0.15), pt_at(0.35, -0.15)], thin_stroke);
            painter.line_segment([pt_at(-0.7, 0.15), pt_at(0.7, 0.15)], plate_stroke);
            painter.line_segment([pt_at(-0.35, 0.45), pt_at(0.35, 0.45)], thin_stroke);

            painter.text(
                center + Vec2::new(0.85 * step, 0.0),
                Align2::LEFT_CENTER,
                format_si(part.value, "V"),
                FontId::proportional(14.0 * zoom),
                text_col,
            );
        }
        Kind::SignalSource => {
            let p_top = pt_at(0.0, -2.0);
            let p_bot = pt_at(0.0, 2.0);
            painter.line_segment([p_top, pt_at(0.0, -0.8)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([p_bot, pt_at(0.0, 0.8)], Stroke::new(2.2 * zoom, c1));

            // Pill badge matching pic 1, 2, 4, 5, 7
            let pill_col = match part.waveform {
                Waveform::Square => Color32::from_rgba_premultiplied(92, 146, 232, 225),
                Waveform::Sine => Color32::from_rgba_premultiplied(128, 86, 206, 225),
                Waveform::Triangle => Color32::from_rgba_premultiplied(236, 134, 118, 225),
            };
            let pill = Rect::from_center_size(center, Vec2::new(1.55 * step, 2.25 * step));
            painter.rect_filled(pill, CornerRadius::same((12.0 * zoom) as u8), pill_col);

            let r = 0.56 * step;
            painter.circle_stroke(center, r, Stroke::new((2.2 * zoom).max(1.5), Color32::WHITE));
            draw_waveform_glyph(painter, center, r * 0.58, part.waveform, Color32::WHITE, zoom);

            painter.text(
                center + Vec2::new(0.95 * step, 0.0),
                Align2::LEFT_CENTER,
                format_si(part.frequency, "Hz"),
                FontId::proportional(14.0 * zoom),
                text_col,
            );
        }
        Kind::DcMotor => {
            let p_top = pt_at(0.0, -2.0);
            let p_bot = pt_at(0.0, 2.0);
            painter.line_segment([p_top, pt_at(0.0, -0.8)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([p_bot, pt_at(0.0, 0.8)], Stroke::new(2.2 * zoom, c1));

            let vd = live.map(|s| s.vd).unwrap_or(0.0);
            let badge_col = if vd.abs() > 0.2 {
                Color32::from_rgba_premultiplied(212, 92, 82, 205)
            } else {
                Color32::from_rgba_premultiplied(105, 140, 200, 175)
            };
            let pill = Rect::from_center_size(center, Vec2::new(1.55 * step, 2.2 * step));
            painter.rect_filled(pill, CornerRadius::same((14.0 * zoom) as u8), badge_col);

            // Motor body circle & brushes
            let r = 0.58 * step;
            painter.circle_filled(center, r, Color32::from_rgb(245, 245, 248));
            painter.circle_stroke(center, r, Stroke::new(2.0 * zoom, Color32::from_rgb(50, 50, 60)));

            // Animated spinning rotor segments
            let angle = live.map(|s| s.motor_angle).unwrap_or(0.0);
            for k in 0..3 {
                let a = angle + (k as f32) * (std::f32::consts::TAU / 3.0);
                let p_edge = center + Vec2::new(a.cos(), a.sin()) * (r * 0.62);
                painter.line_segment([center, p_edge], Stroke::new(2.2 * zoom, Color32::from_rgb(60, 150, 90)));
            }
            painter.circle_filled(center, 3.0 * zoom, Color32::from_rgb(55, 55, 65));
        }
        Kind::Resistor => {
            let p_a = pt_at(-2.0, 0.0);
            let p_b = pt_at(2.0, 0.0);
            painter.line_segment([p_a, pt_at(-0.75, 0.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(0.75, 0.0), p_b], Stroke::new(2.2 * zoom, c1));

            let power = live.map(|s| s.power).unwrap_or(0.0);
            if power > 1e-4 && voltage_color_enabled {
                let glow = lerp_color(
                    Color32::from_rgba_premultiplied(40, 180, 50, 90),
                    Color32::from_rgba_premultiplied(60, 225, 65, 190),
                    (power * 200.0).clamp(0.0, 1.0) as f32,
                );
                let pill_sz = if part.rotation % 2 == 1 {
                    Vec2::new(1.1 * step, 2.2 * step)
                } else {
                    Vec2::new(2.2 * step, 1.1 * step)
                };
                painter.rect_filled(
                    Rect::from_center_size(center, pill_sz),
                    CornerRadius::same((12.0 * zoom) as u8),
                    glow,
                );
            }

            if use_iec {
                let box_sz = if part.rotation % 2 == 1 {
                    Vec2::new(0.65 * step, 1.5 * step)
                } else {
                    Vec2::new(1.5 * step, 0.65 * step)
                };
                painter.rect_stroke(
                    Rect::from_center_size(center, box_sz),
                    0.0,
                    base_stroke,
                    egui::StrokeKind::Middle,
                );
            } else {
                let pts = [
                    pt_at(-0.75, 0.0),
                    pt_at(-0.56, -0.32),
                    pt_at(-0.32, 0.32),
                    pt_at(-0.08, -0.32),
                    pt_at(0.16, 0.32),
                    pt_at(0.40, -0.32),
                    pt_at(0.62, 0.32),
                    pt_at(0.75, 0.0),
                ];
                painter.add(egui::Shape::line(pts.to_vec(), base_stroke));
            }

            let lbl_offset = if part.rotation % 2 == 1 {
                Vec2::new(0.65 * step, 0.0)
            } else {
                Vec2::new(0.0, -0.75 * step)
            };
            let align = if part.rotation % 2 == 1 {
                Align2::LEFT_CENTER
            } else {
                Align2::CENTER_BOTTOM
            };
            painter.text(
                center + lbl_offset,
                align,
                format_si(part.value, ""),
                FontId::proportional(13.5 * zoom),
                text_col,
            );
        }
        Kind::Potentiometer => {
            let p_top = pt_at(0.0, -2.0);
            let p_bot = pt_at(0.0, 2.0);
            let p_wip = pt_at(2.0, 0.0);
            let c2 = live.and_then(|s| s.terminal_voltages.get(2).copied()).map(|v| voltage_color(v, theme, voltage_color_enabled)).unwrap_or(theme.neutral_wire());

            painter.line_segment([p_top, pt_at(0.0, -0.85)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(0.0, 0.85), p_bot], Stroke::new(2.2 * zoom, c1));

            let pts = [
                pt_at(0.0, -0.85),
                pt_at(-0.32, -0.62),
                pt_at(0.32, -0.35),
                pt_at(-0.32, -0.08),
                pt_at(0.32, 0.19),
                pt_at(-0.32, 0.46),
                pt_at(0.32, 0.72),
                pt_at(0.0, 0.85),
            ];
            painter.add(egui::Shape::line(pts.to_vec(), base_stroke));

            // Wiper arrow pointing into resistor body
            let wy = -0.7 + 1.4 * (1.0 - part.position as f32);
            let tip = pt_at(0.36, wy);
            let elbow = pt_at(1.0, wy);
            let wip_stroke = Stroke::new((2.3 * zoom).max(1.6), c2);
            painter.line_segment([p_wip, pt_at(1.0, 0.0)], wip_stroke);
            painter.line_segment([pt_at(1.0, 0.0), elbow], wip_stroke);
            painter.line_segment([elbow, tip], wip_stroke);
            let arrow_head = vec![
                tip,
                pt_at(0.62, wy - 0.18),
                pt_at(0.62, wy + 0.18),
            ];
            painter.add(egui::Shape::convex_polygon(arrow_head, c2, Stroke::NONE));
        }
        Kind::Capacitor => {
            let p_a = pt_at(-2.0, 0.0);
            let p_b = pt_at(2.0, 0.0);
            painter.line_segment([p_a, pt_at(-0.18, 0.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(0.18, 0.0), p_b], Stroke::new(2.2 * zoom, c1));

            let plate_s = Stroke::new((2.6 * zoom).max(1.8), theme.symbol_stroke());
            painter.line_segment([pt_at(-0.18, -0.6), pt_at(-0.18, 0.6)], plate_s);
            painter.line_segment([pt_at(0.18, -0.6), pt_at(0.18, 0.6)], plate_s);

            let lbl_off = if part.rotation % 2 == 1 {
                Vec2::new(0.75 * step, 0.0)
            } else {
                Vec2::new(0.0, -0.8 * step)
            };
            painter.text(
                center + lbl_off,
                Align2::LEFT_CENTER,
                format_si(part.value, "F"),
                FontId::proportional(13.5 * zoom),
                text_col,
            );
        }
        Kind::Inductor => {
            let p_a = pt_at(-2.0, 0.0);
            let p_b = pt_at(2.0, 0.0);
            painter.line_segment([p_a, pt_at(-0.9, 0.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(0.9, 0.0), p_b], Stroke::new(2.2 * zoom, c1));

            if voltage_color_enabled && live.map(|s| s.current.abs()).unwrap_or(0.0) > 1e-4 {
                let pill_sz = if part.rotation % 2 == 1 {
                    Vec2::new(1.0 * step, 2.0 * step)
                } else {
                    Vec2::new(2.0 * step, 1.0 * step)
                };
                painter.rect_filled(
                    Rect::from_center_size(center, pill_sz),
                    CornerRadius::same((12.0 * zoom) as u8),
                    Color32::from_rgba_premultiplied(96, 165, 240, 180),
                );
            }

            // 4 coil humps
            let mut pts = Vec::new();
            for i in 0..4 {
                let x0 = -0.9 + (i as f32) * 0.45;
                for s in 0..=8 {
                    let t = (s as f32) / 8.0;
                    let ang = t * std::f32::consts::PI;
                    let lx = x0 + t * 0.45;
                    let ly = -0.35 * ang.sin();
                    pts.push(pt_at(lx, ly));
                }
            }
            painter.add(egui::Shape::line(pts, base_stroke));

            let lbl_off = if part.rotation % 2 == 1 {
                Vec2::new(0.7 * step, 0.0)
            } else {
                Vec2::new(0.0, -0.75 * step)
            };
            painter.text(
                center + lbl_off,
                Align2::LEFT_CENTER,
                format_si(part.value, "H"),
                FontId::proportional(13.5 * zoom),
                text_col,
            );
        }
        Kind::Switch => {
            painter.line_segment([pt_at(-2.0, 0.0), pt_at(-0.6, 0.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(0.6, 0.0), pt_at(2.0, 0.0)], Stroke::new(2.2 * zoom, c1));
            painter.circle_filled(pt_at(-0.6, 0.0), 3.2 * zoom, theme.symbol_stroke());
            painter.circle_filled(pt_at(0.6, 0.0), 3.2 * zoom, theme.symbol_stroke());
            let tip = if part.switch_on {
                pt_at(0.6, 0.0)
            } else {
                pt_at(0.55, -0.55)
            };
            painter.line_segment([pt_at(-0.6, 0.0), tip], base_stroke);
        }
        Kind::SpdtSwitch => {
            painter.line_segment([pt_at(-2.0, 0.0), pt_at(-0.6, 0.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(0.6, -1.0), pt_at(2.0, -1.0)], Stroke::new(2.2 * zoom, c1));
            painter.line_segment([pt_at(0.6, 1.0), pt_at(2.0, 1.0)], base_stroke);
            let target = if part.switch_on {
                pt_at(0.6, 1.0)
            } else {
                pt_at(0.6, -1.0)
            };
            painter.line_segment([pt_at(-0.6, 0.0), target], base_stroke);
            painter.circle_filled(pt_at(-0.6, 0.0), 3.0 * zoom, theme.symbol_stroke());
        }
        Kind::Lamp => {
            painter.line_segment([pt_at(-2.0, 0.0), pt_at(-0.65, 0.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(0.65, 0.0), pt_at(2.0, 0.0)], Stroke::new(2.2 * zoom, c1));
            let bright = live.map(|s| s.led_brightness).unwrap_or(0.0);
            if bright > 0.02 {
                let glow = Color32::from_rgba_premultiplied(
                    255,
                    (220.0 * bright) as u8,
                    40,
                    (180.0 * bright) as u8,
                );
                painter.circle_filled(center, 0.65 * step, glow);
            }
            painter.circle_stroke(center, 0.65 * step, base_stroke);
            painter.line_segment([pt_at(-0.42, -0.42), pt_at(0.42, 0.42)], base_stroke);
            painter.line_segment([pt_at(-0.42, 0.42), pt_at(0.42, -0.42)], base_stroke);
        }
        Kind::OpAmp => {
            // Matching picture-7.png crisp large triangle
            let p_plus = pt_at(-3.0, -1.0);
            let p_minus = pt_at(-3.0, 1.0);
            let p_out = pt_at(3.0, 0.0);
            let c2 = live.and_then(|s| s.terminal_voltages.get(2).copied()).map(|v| voltage_color(v, theme, voltage_color_enabled)).unwrap_or(theme.neutral_wire());

            painter.line_segment([p_plus, pt_at(-1.2, -1.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([p_minus, pt_at(-1.2, 1.0)], Stroke::new(2.2 * zoom, c1));
            painter.line_segment([pt_at(1.8, 0.0), p_out], Stroke::new(2.2 * zoom, c2));

            let tri = vec![pt_at(-1.2, -1.9), pt_at(-1.2, 1.9), pt_at(1.8, 0.0)];
            painter.add(egui::Shape::closed_line(tri, base_stroke));
            painter.text(
                pt_at(-0.85, -1.0),
                Align2::CENTER_CENTER,
                "+",
                FontId::proportional(15.0 * zoom),
                text_col,
            );
            painter.text(
                pt_at(-0.85, 1.0),
                Align2::CENTER_CENTER,
                "-",
                FontId::proportional(16.0 * zoom),
                text_col,
            );
        }
        Kind::Diode | Kind::ZenerDiode | Kind::Led => {
            painter.line_segment([pt_at(-2.0, 0.0), pt_at(-0.4, 0.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(0.4, 0.0), pt_at(2.0, 0.0)], Stroke::new(2.2 * zoom, c1));

            if part.kind == Kind::Led {
                let bright = live.map(|s| s.led_brightness).unwrap_or(0.0);
                if bright > 0.02 {
                    painter.circle_filled(
                        center,
                        0.8 * step,
                        Color32::from_rgba_premultiplied(245, 70, 60, (190.0 * bright) as u8),
                    );
                }
            }
            let tri = vec![pt_at(-0.4, -0.45), pt_at(-0.4, 0.45), pt_at(0.4, 0.0)];
            painter.add(egui::Shape::closed_line(tri, base_stroke));
            painter.line_segment([pt_at(0.4, -0.45), pt_at(0.4, 0.45)], base_stroke);
            if part.kind == Kind::ZenerDiode {
                painter.line_segment([pt_at(0.4, -0.45), pt_at(0.22, -0.58)], base_stroke);
                painter.line_segment([pt_at(0.4, 0.45), pt_at(0.58, 0.58)], base_stroke);
            }
        }
        Kind::BjtNpn | Kind::BjtPnp | Kind::Nmos | Kind::Pmos => {
            let c2 = live.and_then(|s| s.terminal_voltages.get(2).copied()).map(|v| voltage_color(v, theme, voltage_color_enabled)).unwrap_or(theme.neutral_wire());
            painter.line_segment([pt_at(-2.0, 0.0), pt_at(-0.4, 0.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(1.0, -2.0), pt_at(1.0, -1.0)], Stroke::new(2.2 * zoom, c1));
            painter.line_segment([pt_at(1.0, 2.0), pt_at(1.0, 1.0)], Stroke::new(2.2 * zoom, c2));
            painter.circle_stroke(pt_at(0.3, 0.0), 0.9 * step, base_stroke);
            painter.line_segment([pt_at(-0.4, -0.55), pt_at(-0.4, 0.55)], base_stroke);
            painter.line_segment([pt_at(-0.4, -0.25), pt_at(1.0, -1.0)], base_stroke);
            painter.line_segment([pt_at(-0.4, 0.25), pt_at(1.0, 1.0)], base_stroke);
        }
        Kind::CurrentSource => {
            painter.line_segment([pt_at(-2.0, 0.0), pt_at(-0.6, 0.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(0.6, 0.0), pt_at(2.0, 0.0)], Stroke::new(2.2 * zoom, c1));
            painter.circle_stroke(center, 0.6 * step, base_stroke);
            painter.line_segment([pt_at(-0.35, 0.0), pt_at(0.35, 0.0)], base_stroke);
            painter.line_segment([pt_at(0.15, -0.2), pt_at(0.35, 0.0)], base_stroke);
            painter.line_segment([pt_at(0.15, 0.2), pt_at(0.35, 0.0)], base_stroke);
        }
        Kind::TextLabel => {
            painter.text(
                center,
                Align2::CENTER_CENTER,
                &part.text,
                FontId::proportional(15.0 * zoom),
                text_col,
            );
        }
        Kind::LogicInput => {
            let col = if part.switch_on {
                Color32::from_rgb(38, 204, 64)
            } else {
                theme.neutral_wire()
            };
            let box_r = Rect::from_center_size(center, Vec2::new(1.5 * step, 1.2 * step));
            painter.rect_filled(box_r, 4.0 * zoom, col);
            painter.rect_stroke(box_r, 4.0 * zoom, base_stroke, egui::StrokeKind::Middle);
            painter.text(
                center,
                Align2::CENTER_CENTER,
                if part.switch_on { "1" } else { "0" },
                FontId::proportional(15.0 * zoom),
                Color32::WHITE,
            );
            painter.line_segment([pt_at(0.75, 0.0), pt_at(2.0, 0.0)], Stroke::new(2.2 * zoom, c0));
        }
        Kind::LogicOutput => {
            painter.line_segment([pt_at(-2.0, 0.0), pt_at(-0.6, 0.0)], Stroke::new(2.2 * zoom, c0));
            let high = v0 >= 2.5;
            let fill = if high {
                Color32::from_rgb(44, 214, 72)
            } else {
                Color32::from_rgb(90, 90, 96)
            };
            painter.circle_filled(center, 0.55 * step, fill);
            painter.circle_stroke(center, 0.55 * step, base_stroke);
            painter.text(
                center,
                Align2::CENTER_CENTER,
                if high { "1" } else { "0" },
                FontId::proportional(13.0 * zoom),
                Color32::WHITE,
            );
        }
        Kind::Inverter => {
            painter.line_segment([pt_at(-2.0, 0.0), pt_at(-0.7, 0.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(0.85, 0.0), pt_at(2.0, 0.0)], Stroke::new(2.2 * zoom, c1));
            let tri = vec![pt_at(-0.7, -0.65), pt_at(-0.7, 0.65), pt_at(0.55, 0.0)];
            painter.add(egui::Shape::closed_line(tri, base_stroke));
            painter.circle_stroke(pt_at(0.7, 0.0), 0.16 * step, base_stroke);
        }
        Kind::LogicAnd | Kind::LogicNand | Kind::LogicOr | Kind::LogicNor | Kind::LogicXor => {
            let c2 = live.and_then(|s| s.terminal_voltages.get(2).copied()).map(|v| voltage_color(v, theme, voltage_color_enabled)).unwrap_or(theme.neutral_wire());
            painter.line_segment([pt_at(-2.0, -1.0), pt_at(-0.85, -1.0)], Stroke::new(2.2 * zoom, c0));
            painter.line_segment([pt_at(-2.0, 1.0), pt_at(-0.85, 1.0)], Stroke::new(2.2 * zoom, c1));
            painter.line_segment([pt_at(1.0, 0.0), pt_at(2.0, 0.0)], Stroke::new(2.2 * zoom, c2));

            let body = Rect::from_center_size(center, Vec2::new(1.7 * step, 2.3 * step));
            painter.rect_stroke(body, (10.0 * zoom) as u8, base_stroke, egui::StrokeKind::Middle);
            let sym = match part.kind {
                Kind::LogicAnd => "&",
                Kind::LogicNand => "!&",
                Kind::LogicOr => "≥1",
                Kind::LogicNor => "!≥1",
                Kind::LogicXor => "=1",
                _ => "",
            };
            painter.text(center, Align2::CENTER_CENTER, sym, FontId::proportional(14.0 * zoom), text_col);
        }
        Kind::Timer555 | Kind::DFlipFlop | Kind::JkFlipFlop | Kind::Counter | Kind::Bcd7Seg | Kind::Adc | Kind::Dac | Kind::Accelerometer | Kind::DependentVoltage => {
            let sz = if part.kind == Kind::Timer555 {
                Vec2::new(3.4 * step, 3.2 * step)
            } else {
                Vec2::new(2.4 * step, 3.0 * step)
            };
            let box_r = Rect::from_center_size(center, sz);
            painter.rect_stroke(box_r, 3.0 * zoom, base_stroke, egui::StrokeKind::Middle);

            for (idx, (t_pt, lbl)) in part.terminals_grid().iter().enumerate() {
                let tp = grid_to_screen(t_pt.0, t_pt.1, origin, zoom);
                let tv = live.and_then(|s| s.terminal_voltages.get(idx).copied()).unwrap_or(0.0);
                let tc = voltage_color(tv, theme, voltage_color_enabled);
                let stub = tp + (center - tp).normalized() * (0.65 * step);
                painter.line_segment([tp, stub], Stroke::new(2.0 * zoom, tc));
                painter.text(
                    stub.lerp(center, 0.35),
                    Align2::CENTER_CENTER,
                    *lbl,
                    FontId::proportional(9.5 * zoom),
                    text_col,
                );
            }

            if part.kind == Kind::Bcd7Seg {
                let digit = live.and_then(|s| s.bcd_digit).unwrap_or(0);
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    format!("{:X}", digit),
                    FontId::monospace(26.0 * zoom),
                    Color32::from_rgb(245, 70, 60),
                );
            } else {
                let chip_lbl = match part.kind {
                    Kind::Timer555 => "555",
                    Kind::DFlipFlop => "D-FF",
                    Kind::JkFlipFlop => "JK-FF",
                    Kind::Counter => "CNT",
                    Kind::Adc => "ADC",
                    Kind::Dac => "DAC",
                    Kind::Accelerometer => "ACCEL",
                    Kind::DependentVoltage => "VCVS",
                    _ => "",
                };
                painter.text(center, Align2::CENTER_CENTER, chip_lbl, FontId::proportional(13.0 * zoom), text_col);
            }
        }
    }

    // Error highlight (red rounded rectangle matching picture-6.png)
    if is_error {
        let err_r = Rect::from_center_size(center, Vec2::new(2.4 * step, 2.7 * step));
        painter.rect_stroke(
            err_r,
            CornerRadius::same((10.0 * zoom) as u8),
            Stroke::new(3.0, Color32::from_rgb(228, 62, 62)),
            egui::StrokeKind::Middle,
        );
    } else if selected {
        let sel_r = Rect::from_center_size(center, Vec2::new(2.5 * step, 2.5 * step));
        painter.rect_stroke(
            sel_r,
            CornerRadius::same((8.0 * zoom) as u8),
            Stroke::new(2.0, Color32::from_rgb(56, 134, 232)),
            egui::StrokeKind::Middle,
        );
    }

    if show_terminals || selected {
        for (idx, (pt, _)) in part.terminals_grid().iter().enumerate() {
            let tp = grid_to_screen(pt.0, pt.1, origin, zoom);
            let tv = live.and_then(|s| s.terminal_voltages.get(idx).copied()).unwrap_or(0.0);
            let tc = voltage_color(tv, theme, voltage_color_enabled);
            painter.circle_filled(tp, (3.4 * zoom).max(2.5), tc);
            if show_terminals {
                painter.circle_stroke(tp, (5.2 * zoom).max(3.5), Stroke::new(1.2, Color32::from_rgb(80, 160, 245)));
            }
        }
    }
}

pub fn draw_waveform_glyph(
    painter: &Painter,
    c: Pos2,
    r: f32,
    wf: Waveform,
    col: Color32,
    zoom: f32,
) {
    let s = Stroke::new((2.0 * zoom).max(1.4), col);
    match wf {
        Waveform::Sine => {
            let mut pts = Vec::new();
            for i in 0..=16 {
                let t = (i as f32) / 16.0;
                let x = c.x - r + t * 2.0 * r;
                let y = c.y - (t * std::f32::consts::TAU).sin() * (r * 0.65);
                pts.push(Pos2::new(x, y));
            }
            painter.add(egui::Shape::line(pts, s));
        }
        Waveform::Square => {
            let h = r * 0.62;
            let pts = vec![
                Pos2::new(c.x - r, c.y),
                Pos2::new(c.x - r, c.y - h),
                Pos2::new(c.x, c.y - h),
                Pos2::new(c.x, c.y + h),
                Pos2::new(c.x + r, c.y + h),
                Pos2::new(c.x + r, c.y),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        Waveform::Triangle => {
            let h = r * 0.65;
            let pts = vec![
                Pos2::new(c.x - r, c.y),
                Pos2::new(c.x - r * 0.5, c.y - h),
                Pos2::new(c.x + r * 0.5, c.y + h),
                Pos2::new(c.x + r, c.y),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
    }
}

pub fn draw_toolbox_icon(painter: &Painter, center: Pos2, kind: Kind, col: Color32) {
    let s = Stroke::new(1.5, col);
    let r = 13.0;
    match kind {
        Kind::Ground => {
            painter.line_segment([center + Vec2::new(0.0, -r), center], s);
            painter.line_segment([center + Vec2::new(-10.0, 0.0), center + Vec2::new(10.0, 0.0)], s);
            painter.line_segment([center + Vec2::new(-6.0, 4.0), center + Vec2::new(6.0, 4.0)], s);
            painter.line_segment([center + Vec2::new(-3.0, 8.0), center + Vec2::new(3.0, 8.0)], s);
        }
        Kind::Resistor => {
            let pts = vec![
                center + Vec2::new(-15.0, 0.0),
                center + Vec2::new(-10.0, 0.0),
                center + Vec2::new(-7.0, -6.0),
                center + Vec2::new(-2.0, 6.0),
                center + Vec2::new(3.0, -6.0),
                center + Vec2::new(8.0, 6.0),
                center + Vec2::new(11.0, 0.0),
                center + Vec2::new(15.0, 0.0),
            ];
            painter.add(egui::Shape::line(pts, s));
        }
        Kind::Potentiometer => {
            let pts = vec![
                center + Vec2::new(0.0, -14.0),
                center + Vec2::new(-5.0, -8.0),
                center + Vec2::new(5.0, -3.0),
                center + Vec2::new(-5.0, 2.0),
                center + Vec2::new(5.0, 7.0),
                center + Vec2::new(0.0, 14.0),
            ];
            painter.add(egui::Shape::line(pts, s));
            painter.line_segment([center + Vec2::new(13.0, 0.0), center + Vec2::new(5.0, 0.0)], s);
        }
        Kind::Capacitor => {
            painter.line_segment([center + Vec2::new(-14.0, 0.0), center + Vec2::new(-3.0, 0.0)], s);
            painter.line_segment([center + Vec2::new(3.0, 0.0), center + Vec2::new(14.0, 0.0)], s);
            painter.line_segment([center + Vec2::new(-3.0, -9.0), center + Vec2::new(-3.0, 9.0)], s);
            painter.line_segment([center + Vec2::new(3.0, -9.0), center + Vec2::new(3.0, 9.0)], s);
        }
        Kind::Inductor => {
            painter.line_segment([center + Vec2::new(-15.0, 0.0), center + Vec2::new(-9.0, 0.0)], s);
            painter.line_segment([center + Vec2::new(9.0, 0.0), center + Vec2::new(15.0, 0.0)], s);
            for i in 0..3 {
                let cx = -6.0 + (i as f32) * 6.0;
                painter.circle_stroke(center + Vec2::new(cx, -2.0), 3.0, s);
            }
        }
        Kind::VoltageSource => {
            painter.line_segment([center + Vec2::new(0.0, -14.0), center + Vec2::new(0.0, -5.0)], s);
            painter.line_segment([center + Vec2::new(0.0, 5.0), center + Vec2::new(0.0, 14.0)], s);
            painter.line_segment([center + Vec2::new(-9.0, -5.0), center + Vec2::new(9.0, -5.0)], s);
            painter.line_segment([center + Vec2::new(-5.0, 0.0), center + Vec2::new(5.0, 0.0)], s);
            painter.line_segment([center + Vec2::new(-9.0, 5.0), center + Vec2::new(9.0, 5.0)], s);
        }
        Kind::SignalSource => {
            painter.circle_stroke(center, 11.0, s);
            draw_waveform_glyph(painter, center, 6.5, Waveform::Sine, col, 0.9);
        }
        Kind::DcMotor => {
            painter.circle_stroke(center, 11.0, s);
            painter.text(center, Align2::CENTER_CENTER, "M", FontId::proportional(13.0), col);
        }
        Kind::OpAmp => {
            let tri = vec![
                center + Vec2::new(-11.0, -11.0),
                center + Vec2::new(-11.0, 11.0),
                center + Vec2::new(12.0, 0.0),
            ];
            painter.add(egui::Shape::closed_line(tri, s));
        }
        Kind::Diode | Kind::ZenerDiode | Kind::Led => {
            let tri = vec![
                center + Vec2::new(-7.0, -8.0),
                center + Vec2::new(-7.0, 8.0),
                center + Vec2::new(6.0, 0.0),
            ];
            painter.add(egui::Shape::closed_line(tri, s));
            painter.line_segment([center + Vec2::new(6.0, -8.0), center + Vec2::new(6.0, 8.0)], s);
        }
        Kind::Inverter => {
            let tri = vec![
                center + Vec2::new(-10.0, -9.0),
                center + Vec2::new(-10.0, 9.0),
                center + Vec2::new(7.0, 0.0),
            ];
            painter.add(egui::Shape::closed_line(tri, s));
            painter.circle_stroke(center + Vec2::new(10.0, 0.0), 2.5, s);
        }
        Kind::Switch => {
            painter.line_segment([center + Vec2::new(-14.0, 0.0), center + Vec2::new(-5.0, 0.0)], s);
            painter.line_segment([center + Vec2::new(5.0, 0.0), center + Vec2::new(14.0, 0.0)], s);
            painter.circle_filled(center + Vec2::new(-5.0, 0.0), 2.2_f32, col);
            painter.circle_filled(center + Vec2::new(5.0, 0.0), 2.2_f32, col);
            painter.line_segment([center + Vec2::new(-5.0, 0.0), center + Vec2::new(5.0, -7.0)], s);
        }
        Kind::SpdtSwitch => {
            painter.line_segment([center + Vec2::new(-14.0, 0.0), center + Vec2::new(-5.0, 0.0)], s);
            painter.line_segment([center + Vec2::new(5.0, -6.0), center + Vec2::new(14.0, -6.0)], s);
            painter.line_segment([center + Vec2::new(5.0, 6.0), center + Vec2::new(14.0, 6.0)], s);
            painter.circle_filled(center + Vec2::new(-5.0, 0.0), 2.0_f32, col);
            painter.line_segment([center + Vec2::new(-5.0, 0.0), center + Vec2::new(5.0, -6.0)], s);
        }
        Kind::Lamp => {
            painter.line_segment([center + Vec2::new(-14.0, 0.0), center + Vec2::new(-8.0, 0.0)], s);
            painter.line_segment([center + Vec2::new(8.0, 0.0), center + Vec2::new(14.0, 0.0)], s);
            painter.circle_stroke(center, 8.0_f32, s);
            painter.line_segment([center + Vec2::new(-5.0, -5.0), center + Vec2::new(5.0, 5.0)], s);
            painter.line_segment([center + Vec2::new(-5.0, 5.0), center + Vec2::new(5.0, -5.0)], s);
        }
        Kind::TextLabel => {
            painter.text(center, Align2::CENTER_CENTER, "Aa", FontId::proportional(15.0_f32), col);
        }
        Kind::DcRail => {
            painter.line_segment([center + Vec2::new(0.0, 11.0), center + Vec2::new(0.0, -4.0)], s);
            painter.line_segment([center + Vec2::new(-8.0, -4.0), center + Vec2::new(8.0, -4.0)], s);
            painter.text(center + Vec2::new(0.0, -11.0), Align2::CENTER_CENTER, "+V", FontId::proportional(9.5_f32), col);
        }
        Kind::CurrentSource => {
            painter.circle_stroke(center, 10.0_f32, s);
            painter.line_segment([center + Vec2::new(-6.0, 0.0), center + Vec2::new(6.0, 0.0)], s);
            painter.line_segment([center + Vec2::new(2.0, -3.5), center + Vec2::new(6.0, 0.0)], s);
            painter.line_segment([center + Vec2::new(2.0, 3.5), center + Vec2::new(6.0, 0.0)], s);
        }
        Kind::BjtNpn | Kind::BjtPnp | Kind::Nmos | Kind::Pmos => {
            painter.circle_stroke(center, 11.0_f32, s);
            painter.line_segment([center + Vec2::new(-13.0, 0.0), center + Vec2::new(-4.0, 0.0)], s);
            painter.line_segment([center + Vec2::new(-4.0, -6.0), center + Vec2::new(-4.0, 6.0)], s);
            painter.line_segment([center + Vec2::new(-4.0, -3.0), center + Vec2::new(6.0, -9.0)], s);
            painter.line_segment([center + Vec2::new(-4.0, 3.0), center + Vec2::new(6.0, 9.0)], s);
        }
        Kind::LogicAnd | Kind::LogicNand | Kind::LogicOr | Kind::LogicNor | Kind::LogicXor => {
            let rect = Rect::from_center_size(center, Vec2::new(20.0, 20.0));
            painter.rect_stroke(rect, 4.0_f32, s, egui::StrokeKind::Middle);
            let txt = match kind {
                Kind::LogicAnd => "&",
                Kind::LogicNand => "!&",
                Kind::LogicOr => "≥1",
                Kind::LogicNor => "!≥",
                _ => "=1",
            };
            painter.text(center, Align2::CENTER_CENTER, txt, FontId::proportional(11.0_f32), col);
        }
        _ => {
            let rect = Rect::from_center_size(center, Vec2::new(22.0, 20.0));
            painter.rect_stroke(rect, 2.0_f32, s, egui::StrokeKind::Middle);
            let short = match kind {
                Kind::Timer555 => "555",
                Kind::DFlipFlop => "DFF",
                Kind::JkFlipFlop => "JK",
                Kind::Counter => "CNT",
                Kind::Bcd7Seg => "7S",
                Kind::Adc => "ADC",
                Kind::Dac => "DAC",
                Kind::Accelerometer => "ACC",
                Kind::DependentVoltage => "E",
                Kind::LogicInput => "IN",
                Kind::LogicOutput => "OUT",
                _ => "IC",
            };
            painter.text(center, Align2::CENTER_CENTER, short, FontId::proportional(9.5_f32), col);
        }
    }
}

pub fn draw_top_scope_strip(
    ui: &mut egui::Ui,
    rect: Rect,
    traces: &[ScopeTrace],
    sim_time: f64,
    window_secs: f64,
    theme: Theme,
) -> egui::Response {
    let painter = ui.painter_at(rect);
    let resp = ui.interact(rect, ui.id().with("top_scope_strip"), Sense::click());

    painter.rect_filled(rect, 0.0, theme.canvas_bg());
    // Faint vertical & horizontal grid lines like pic 1, 2, 4, 7
    let grid_col = theme.grid_minor();
    let cols = 20;
    for i in 1..cols {
        let x = rect.left() + rect.width() * (i as f32 / cols as f32);
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.0, grid_col));
    }
    painter.line_segment(
        [Pos2::new(rect.left(), rect.center().y), Pos2::new(rect.right(), rect.center().y)],
        Stroke::new(1.0, grid_col),
    );
    painter.line_segment(
        [Pos2::new(rect.left(), rect.bottom()), Pos2::new(rect.right(), rect.bottom())],
        Stroke::new(1.2, theme.grid_major()),
    );

    let t_end = sim_time.max(window_secs);
    let t_start = t_end - window_secs;

    // Shared or per-trace autoscale so traces fill the strip clearly
    let mut g_min = f64::INFINITY;
    let mut g_max = f64::NEG_INFINITY;
    for tr in traces {
        for &(t, v) in &tr.samples {
            if t >= t_start {
                g_min = g_min.min(v);
                g_max = g_max.max(v);
            }
        }
    }
    if !g_min.is_finite() || (g_max - g_min).abs() < 1e-6 {
        g_min = -1.0;
        g_max = 6.0;
    }
    let pad = (g_max - g_min) * 0.14;
    let y_min = g_min - pad;
    let y_max = g_max + pad;

    for tr in traces {
        let mut pts = Vec::new();
        for &(t, v) in &tr.samples {
            if t >= t_start - 0.1 {
                let nx = ((t - t_start) / window_secs).clamp(0.0, 1.0) as f32;
                let ny = ((v - y_min) / (y_max - y_min)).clamp(0.0, 1.0) as f32;
                let px = rect.left() + nx * rect.width();
                let py = rect.bottom() - 15.0 - ny * (rect.height() - 20.0);
                pts.push(Pos2::new(px, py));
            }
        }
        if pts.len() >= 2 {
            painter.add(egui::Shape::line(pts, Stroke::new(1.7, tr.color)));
        }
    }

    painter.text(
        rect.left_bottom() + Vec2::new(6.0, -3.0),
        Align2::LEFT_BOTTOM,
        format!("{window_secs:.1}s / {sim_time:.1}s"),
        FontId::proportional(11.0),
        theme.text(),
    );

    if resp.hovered() {
        painter.text(
            rect.right_top() + Vec2::new(-8.0, 4.0),
            Align2::RIGHT_TOP,
            "Open Scope",
            FontId::proportional(10.5),
            Color32::from_rgb(76, 148, 232),
        );
    }

    resp
}

pub fn draw_fullscreen_scope(
    ui: &mut egui::Ui,
    rect: Rect,
    traces: &[ScopeTrace],
    sim_time: f64,
    window_secs: &mut f64,
    paused: &mut bool,
    recording: &mut bool,
    cursor_frac: &mut Option<f32>,
) -> bool {
    let mut close_scope = false;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(12, 12, 12));

    let plot_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 18.0, rect.top() + 16.0),
        Pos2::new(rect.right() - 18.0, rect.bottom() - 110.0),
    );
    painter.rect_filled(plot_rect, 0.0, Color32::from_rgb(8, 8, 8));

    // Scope gridlines
    let grid_stroke = Stroke::new(1.0, Color32::from_rgb(36, 36, 36));
    for i in 0..=10 {
        let y = plot_rect.top() + plot_rect.height() * (i as f32 / 10.0);
        painter.line_segment([Pos2::new(plot_rect.left(), y), Pos2::new(plot_rect.right(), y)], grid_stroke);
    }
    for i in 0..=16 {
        let x = plot_rect.left() + plot_rect.width() * (i as f32 / 16.0);
        painter.line_segment([Pos2::new(x, plot_rect.top()), Pos2::new(x, plot_rect.bottom())], grid_stroke);
    }

    // Plot each trace cleanly in stacked or shared view (shared like pic 3)
    let t_end = sim_time.max(*window_secs);
    let t_start = t_end - *window_secs;
    let mut g_min = f64::INFINITY;
    let mut g_max = f64::NEG_INFINITY;
    for tr in traces {
        for &(t, v) in &tr.samples {
            if t >= t_start {
                g_min = g_min.min(v);
                g_max = g_max.max(v);
            }
        }
    }
    if !g_min.is_finite() || (g_max - g_min).abs() < 1e-6 {
        g_min = -5.0;
        g_max = 10.0;
    }
    let pad = (g_max - g_min) * 0.15;
    let y_min = g_min - pad;
    let y_max = g_max + pad;

    for tr in traces {
        let mut pts = Vec::new();
        for &(t, v) in &tr.samples {
            if t >= t_start - 0.1 {
                let nx = ((t - t_start) / *window_secs).clamp(0.0, 1.0) as f32;
                let ny = ((v - y_min) / (y_max - y_min)).clamp(0.0, 1.0) as f32;
                pts.push(Pos2::new(
                    plot_rect.left() + nx * plot_rect.width(),
                    plot_rect.bottom() - ny * plot_rect.height(),
                ));
            }
        }
        if pts.len() >= 2 {
            painter.add(egui::Shape::line(pts, Stroke::new(2.0, tr.color)));
        }
    }

    // Interactive click-to-pause / scrub cursor matching pic 3
    let plot_resp = ui.interact(plot_rect, ui.id().with("full_scope_plot"), Sense::click_and_drag());
    if plot_resp.clicked() {
        *paused = !*paused;
    }
    if plot_resp.dragged() {
        if let Some(p) = plot_resp.interact_pointer_pos() {
            let f = ((p.x - plot_rect.left()) / plot_rect.width()).clamp(0.0, 1.0);
            *cursor_frac = Some(f);
        }
    }

    // Pause icon in center when paused (like pic 3!)
    if *paused {
        let c = plot_rect.center();
        painter.rect_filled(
            Rect::from_center_size(c - Vec2::new(9.0, 0.0), Vec2::new(8.0, 32.0)),
            2.0,
            Color32::from_rgba_premultiplied(180, 180, 180, 120),
        );
        painter.rect_filled(
            Rect::from_center_size(c + Vec2::new(9.0, 0.0), Vec2::new(8.0, 32.0)),
            2.0,
            Color32::from_rgba_premultiplied(180, 180, 180, 120),
        );
    }

    // Vertical cursor line with t = ... and value callout pills (pic 3)
    let cf = cursor_frac.unwrap_or(0.82);
    let cx = plot_rect.left() + cf * plot_rect.width();
    let ct = t_start + (cf as f64) * (*window_secs);
    painter.line_segment(
        [Pos2::new(cx, plot_rect.top()), Pos2::new(cx, plot_rect.bottom())],
        Stroke::new(1.5, Color32::from_rgb(130, 130, 130)),
    );
    let t_pill = Rect::from_center_size(Pos2::new(cx, plot_rect.top() + 12.0), Vec2::new(82.0, 18.0));
    painter.rect_filled(t_pill, 3.0, Color32::from_rgb(20, 20, 20));
    painter.rect_stroke(t_pill, 3.0, Stroke::new(1.0, Color32::from_rgb(160, 160, 160)), egui::StrokeKind::Middle);
    painter.text(
        t_pill.center(),
        Align2::CENTER_CENTER,
        format!("t = {ct:.3}"),
        FontId::proportional(11.0),
        Color32::WHITE,
    );

    for tr in traces {
        if let Some(&(_, v)) = tr
            .samples
            .iter()
            .min_by(|a, b| (a.0 - ct).abs().total_cmp(&(b.0 - ct).abs()))
        {
            let ny = ((v - y_min) / (y_max - y_min)).clamp(0.0, 1.0) as f32;
            let py = plot_rect.bottom() - ny * plot_rect.height();
            let pill = Rect::from_center_size(Pos2::new(cx, py - 14.0), Vec2::new(92.0, 18.0));
            painter.rect_filled(pill, 3.0, Color32::from_rgb(20, 20, 20));
            painter.rect_stroke(pill, 3.0, Stroke::new(1.2, tr.color), egui::StrokeKind::Middle);
            painter.text(
                pill.center(),
                Align2::CENTER_CENTER,
                format!("{} = {v:.3}", tr.channel),
                FontId::proportional(10.5),
                Color32::WHITE,
            );
        }
    }

    // Top-left circular back button (←) matching pic 3
    let back_center = Pos2::new(rect.left() + 38.0, rect.top() + 34.0);
    let back_rect = Rect::from_center_size(back_center, Vec2::splat(36.0));
    let back_resp = ui.interact(back_rect, ui.id().with("scope_back_btn"), Sense::click());
    painter.circle_filled(back_center, 17.0, Color32::from_rgb(38, 38, 38));
    painter.circle_stroke(back_center, 17.0, Stroke::new(1.5, Color32::from_rgb(200, 200, 200)));
    painter.text(
        back_center,
        Align2::CENTER_CENTER,
        "←",
        FontId::proportional(18.0),
        Color32::WHITE,
    );
    if back_resp.clicked() {
        close_scope = true;
    }

    // Bottom toolbar & RMS / P-P / Freq / Val / Min / Max / Avg table (pic 3)
    let bar_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 18.0, plot_rect.bottom() + 6.0),
        Pos2::new(rect.right() - 18.0, rect.bottom() - 6.0),
    );
    painter.rect_filled(bar_rect, 0.0, Color32::from_rgb(24, 24, 24));

    let rec_rect = Rect::from_min_size(Pos2::new(bar_rect.left() + 8.0, bar_rect.top() + 6.0), Vec2::new(72.0, 22.0));
    let rec_resp = ui.interact(rec_rect, ui.id().with("scope_record_btn"), Sense::click());
    if rec_resp.clicked() {
        *recording = !*recording;
    }
    painter.rect_filled(
        rec_rect,
        3.0,
        if *recording {
            Color32::from_rgb(175, 48, 48)
        } else {
            Color32::from_rgb(64, 64, 64)
        },
    );
    painter.text(
        rec_rect.center(),
        Align2::CENTER_CENTER,
        if *recording { "● RECORD" } else { "RECORD" },
        FontId::proportional(10.5),
        Color32::WHITE,
    );

    // Time window slider
    let win_rect = Rect::from_min_size(Pos2::new(rec_rect.right() + 14.0, bar_rect.top() + 6.0), Vec2::new(220.0, 22.0));
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(win_rect), |ui| {
        ui.add(egui::Slider::new(window_secs, 0.5..=20.0).suffix("s"));
    });

    // Columns header
    let cols_x = [140.0, 230.0, 320.0, 420.0, 510.0, 600.0, 690.0];
    let headers = ["RMS", "P-P", "Freq", "Val", "Min", "Max", "Avg"];
    let hy = bar_rect.top() + 38.0;
    for (i, h) in headers.iter().enumerate() {
        painter.text(
            Pos2::new(bar_rect.left() + cols_x[i], hy),
            Align2::CENTER_CENTER,
            *h,
            FontId::proportional(11.0),
            Color32::from_rgb(160, 160, 160),
        );
    }

    for (r_idx, tr) in traces.iter().take(3).enumerate() {
        let ry = hy + 18.0 + (r_idx as f32) * 18.0;
        let st = tr.stats();
        painter.circle_filled(Pos2::new(bar_rect.left() + 18.0, ry), 4.0, tr.color);
        painter.text(
            Pos2::new(bar_rect.left() + 28.0, ry),
            Align2::LEFT_CENTER,
            &tr.channel,
            FontId::proportional(11.5),
            Color32::WHITE,
        );
        let vals = [
            format!("{:.2}", st.rms),
            format!("{:.2}", st.pp),
            format_si(st.freq, "Hz"),
            format!("{:.2}", st.val),
            format!("{:.2}", st.min),
            format!("{:.2}", st.max),
            format!("{:.2}", st.avg),
        ];
        for (i, v) in vals.iter().enumerate() {
            painter.text(
                Pos2::new(bar_rect.left() + cols_x[i], ry),
                Align2::CENTER_CENTER,
                v,
                FontId::proportional(11.5),
                tr.color,
            );
        }
    }

    close_scope
}
