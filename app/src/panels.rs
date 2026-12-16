use crate::circuits::SampleId;
use crate::model::{
    format_meter, format_si, parse_si, split_mantissa_decade, Category, CircuitDoc,
    CurrentDotsMode, Kind, Part, PartLiveState, ScopeTrace, Theme, Waveform, SCOPE_PALETTE,
};
use crate::render::draw_toolbox_icon;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use std::collections::BTreeSet;

pub enum PanelAction {
    None,
    CloseInspector,
    DeleteSelected,
    RotateSelected,
    CopySelected,
    ToggleScopeChannel { part_id: usize, channel: String, unit: String },
    CloseSettings,
    LoadSample(SampleId),
    NewCircuit,
    OpenCircuit,
    SaveCircuit,
    ExportSpice,
    ToggleWiring,
    PastePart,
    ToggleScopeView,
    ToggleSettings,
    ToggleHelp,
    Undo,
    Redo,
    SelectTool(Option<Kind>),
    ToggleToolbox,
}

fn purple_toggle(ui: &mut egui::Ui, value: &mut bool) -> bool {
    let desired = Vec2::new(42.0, 20.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *value = !*value;
    }
    let painter = ui.painter();
    let track_col = if *value {
        Color32::from_rgb(91, 75, 180)
    } else {
        Color32::from_rgb(72, 72, 76)
    };
    painter.rect_filled(rect, 3.0, Color32::from_rgb(235, 235, 235));
    let inner = rect.shrink(2.0);
    if *value {
        painter.rect_filled(
            Rect::from_min_max(inner.min, Pos2::new(inner.center().x + 8.0, inner.max.y)),
            2.0,
            track_col,
        );
        let knob = Rect::from_min_max(
            Pos2::new(inner.center().x + 6.0, rect.top()),
            Pos2::new(rect.right(), rect.bottom()),
        );
        painter.rect_filled(knob, 2.0, Color32::WHITE);
    } else {
        painter.rect_filled(inner, 2.0, Color32::from_rgb(30, 30, 34));
        let knob = Rect::from_min_max(
            rect.min,
            Pos2::new(inner.center().x - 6.0, rect.bottom()),
        );
        painter.rect_filled(knob, 2.0, Color32::WHITE);
    }
    resp.clicked()
}

fn gray_input_line(ui: &mut egui::Ui, id_salt: impl std::hash::Hash, text: &mut String, width: f32) -> bool {
    let mut changed = false;
    ui.scope(|ui| {
        let vis = ui.visuals_mut();
        vis.extreme_bg_color = Color32::from_rgb(202, 202, 204);
        vis.override_text_color = Some(Color32::from_rgb(18, 18, 18));
        vis.selection.bg_fill = Color32::from_rgb(66, 133, 212);
        let resp = ui.add_sized(
            Vec2::new(width, 22.0),
            egui::TextEdit::singleline(text)
                .id_salt(id_salt)
                .frame(true),
        );
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            changed = true;
        }
        if resp.lost_focus() {
            changed = true;
        }
    });
    changed
}

pub fn draw_top_toolbox(
    ui: &mut egui::Ui,
    rect: Rect,
    active_cat: &mut Category,
    search: &mut String,
    active_tool: Option<Kind>,
    wiring_mode: bool,
) -> PanelAction {
    let mut action = PanelAction::None;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(31, 31, 33));
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0, Color32::from_rgb(60, 60, 64)),
    );

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.add_space(6.0);
        // Row 1: centered tabs [ Basic ] [ Analog ] [ Silicon ] [ Digital ] + search box
        ui.horizontal(|ui| {
            let total_w = rect.width();
            let tabs_w = 270.0;
            let search_w = 180.0;
            let start_x = ((total_w - tabs_w - search_w - 24.0) * 0.5).max(12.0);
            ui.add_space(start_x);

            for cat in Category::ALL {
                let selected = *active_cat == cat;
                let fill = if selected {
                    Color32::WHITE
                } else {
                    Color32::from_rgb(38, 38, 40)
                };
                let fg = if selected {
                    Color32::from_rgb(18, 18, 18)
                } else {
                    Color32::from_rgb(230, 230, 230)
                };
                let btn = egui::Button::new(egui::RichText::new(cat.label()).color(fg).size(12.5))
                    .fill(fill)
                    .stroke(Stroke::new(1.0, Color32::from_rgb(160, 160, 165)))
                    .corner_radius(2.0);
                if ui.add_sized(Vec2::new(62.0, 22.0), btn).clicked() {
                    *active_cat = cat;
                }
            }

            ui.add_space(12.0);
            ui.scope(|ui| {
                let vis = ui.visuals_mut();
                vis.extreme_bg_color = Color32::from_rgb(228, 228, 230);
                vis.override_text_color = Some(Color32::from_rgb(20, 20, 20));
                ui.add_sized(
                    Vec2::new(search_w, 22.0),
                    egui::TextEdit::singleline(search).hint_text("Search parts..."),
                );
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(10.0);
                if ui
                    .button(egui::RichText::new("▲").color(Color32::LIGHT_GRAY).size(11.0))
                    .on_hover_text("Hide toolbox")
                    .clicked()
                {
                    action = PanelAction::ToggleToolbox;
                }
            });
        });

        ui.add_space(4.0);

        // Row 2: horizontal scrollable white-outline component icons
        let items: Vec<Kind> = if search.trim().is_empty() {
            Kind::palette_for(*active_cat)
        } else {
            let q = search.trim().to_ascii_lowercase();
            Kind::all_kinds()
                .into_iter()
                .filter(|k| {
                    k.short_label().to_ascii_lowercase().contains(&q)
                        || k.title().to_ascii_lowercase().contains(&q)
                })
                .collect()
        };

        egui::ScrollArea::horizontal()
            .id_salt("toolbox_scroll")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    for kind in items {
                        let is_active = active_tool == Some(kind) && !wiring_mode;
                        let item_sz = Vec2::new(72.0, 50.0);
                        let (r, resp) = ui.allocate_exact_size(item_sz, Sense::click());
                        let p = ui.painter();
                        if is_active {
                            p.rect_filled(r, 4.0, Color32::from_rgb(56, 108, 182));
                        } else if resp.hovered() {
                            p.rect_filled(r, 4.0, Color32::from_rgb(48, 48, 52));
                        }
                        let icon_c = Pos2::new(r.center().x, r.top() + 18.0);
                        draw_toolbox_icon(p, icon_c, kind, Color32::WHITE);
                        p.text(
                            Pos2::new(r.center().x, r.bottom() - 8.0),
                            Align2::CENTER_CENTER,
                            kind.short_label(),
                            FontId::proportional(10.0),
                            Color32::from_rgb(225, 225, 228),
                        );
                        if resp.clicked() {
                            if is_active {
                                action = PanelAction::SelectTool(None);
                            } else {
                                action = PanelAction::SelectTool(Some(kind));
                            }
                        }
                    }
                    ui.add_space(10.0);
                });
            });
    });

    action
}

#[derive(Clone, Copy)]
enum BotIcon {
    New,
    Open,
    Save,
    Export,
    Wire,
    Rotate,
    Paste,
    Parts,
    Scope,
    Settings,
    Help,
    Undo,
    Redo,
}

fn draw_bot_icon(p: &egui::Painter, c: Pos2, icon: BotIcon, col: Color32) {
    let s = Stroke::new(1.5_f32, col);
    match icon {
        BotIcon::New => {
            let r = Rect::from_center_size(c, Vec2::new(10.0, 12.0));
            p.rect_stroke(r, 1.0_f32, s, egui::StrokeKind::Middle);
            p.line_segment([c + Vec2::new(-2.0, 0.0), c + Vec2::new(2.0, 0.0)], s);
            p.line_segment([c + Vec2::new(0.0, -2.0), c + Vec2::new(0.0, 2.0)], s);
        }
        BotIcon::Open => {
            let r = Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(12.0, 9.0));
            p.rect_stroke(r, 1.0_f32, s, egui::StrokeKind::Middle);
            p.line_segment([c + Vec2::new(-5.0, -3.5), c + Vec2::new(-1.0, -5.5)], s);
        }
        BotIcon::Save => {
            let r = Rect::from_center_size(c, Vec2::new(11.0, 11.0));
            p.rect_stroke(r, 1.0_f32, s, egui::StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(c + Vec2::new(0.0, -2.5), Vec2::new(6.0, 4.0)), 0.0_f32, s, egui::StrokeKind::Middle);
        }
        BotIcon::Export => {
            p.line_segment([c + Vec2::new(0.0, 5.0), c + Vec2::new(0.0, -5.0)], s);
            p.line_segment([c + Vec2::new(-4.0, -1.0), c + Vec2::new(0.0, -5.0)], s);
            p.line_segment([c + Vec2::new(4.0, -1.0), c + Vec2::new(0.0, -5.0)], s);
            p.line_segment([c + Vec2::new(-5.0, 5.0), c + Vec2::new(5.0, 5.0)], s);
        }
        BotIcon::Wire => {
            p.line_segment([c + Vec2::new(-5.0, 5.0), c + Vec2::new(4.0, -4.0)], s);
            p.line_segment([c + Vec2::new(-5.0, 5.0), c + Vec2::new(-2.0, 5.0)], s);
            p.line_segment([c + Vec2::new(2.0, -5.0), c + Vec2::new(5.0, -2.0)], s);
        }
        BotIcon::Rotate => {
            let mut pts = Vec::new();
            for i in 0..=10 {
                let a = -0.3 + (i as f32 / 10.0) * 4.5;
                pts.push(c + Vec2::new(a.cos(), a.sin()) * 5.5);
            }
            p.add(egui::Shape::line(pts, s));
            p.line_segment([c + Vec2::new(5.5, -2.0), c + Vec2::new(3.0, 0.5)], s);
        }
        BotIcon::Paste => {
            let r = Rect::from_center_size(c + Vec2::new(0.0, 1.0), Vec2::new(10.0, 11.0));
            p.rect_stroke(r, 1.0_f32, s, egui::StrokeKind::Middle);
            p.line_segment([c + Vec2::new(-3.0, -5.5), c + Vec2::new(3.0, -5.5)], s);
        }
        BotIcon::Parts => {
            for dx in [-3.5_f32, 3.5] {
                for dy in [-3.5_f32, 3.5] {
                    p.rect_stroke(Rect::from_center_size(c + Vec2::new(dx, dy), Vec2::splat(4.5)), 0.5_f32, s, egui::StrokeKind::Middle);
                }
            }
        }
        BotIcon::Scope => {
            let pts = vec![
                c + Vec2::new(-7.0, 2.0),
                c + Vec2::new(-3.5, -5.0),
                c + Vec2::new(0.0, 4.0),
                c + Vec2::new(3.5, -4.0),
                c + Vec2::new(7.0, 1.0),
            ];
            p.add(egui::Shape::line(pts, s));
        }
        BotIcon::Settings => {
            p.circle_stroke(c, 4.0_f32, s);
            for k in 0..6 {
                let a = (k as f32) * std::f32::consts::TAU / 6.0;
                p.line_segment([c + Vec2::new(a.cos(), a.sin()) * 4.5, c + Vec2::new(a.cos(), a.sin()) * 7.0], s);
            }
        }
        BotIcon::Help => {
            p.text(c, Align2::CENTER_CENTER, "?", FontId::proportional(14.0_f32), col);
        }
        BotIcon::Undo => {
            p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(4.0, 0.0)], s);
            p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(-1.0, -4.0)], s);
            p.line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(-1.0, 4.0)], s);
        }
        BotIcon::Redo => {
            p.line_segment([c + Vec2::new(-4.0, 0.0), c + Vec2::new(5.0, 0.0)], s);
            p.line_segment([c + Vec2::new(5.0, 0.0), c + Vec2::new(1.0, -4.0)], s);
            p.line_segment([c + Vec2::new(5.0, 0.0), c + Vec2::new(1.0, 4.0)], s);
        }
    }
}

pub fn draw_bottom_bar(
    ui: &mut egui::Ui,
    rect: Rect,
    wiring_mode: bool,
    has_selection: bool,
    has_clipboard: bool,
    can_undo: bool,
    can_redo: bool,
    show_settings: bool,
    show_toolbox: bool,
) -> PanelAction {
    let mut action = PanelAction::None;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(31, 31, 33));
    painter.line_segment(
        [rect.left_top(), rect.right_top()],
        Stroke::new(1.0_f32, Color32::from_rgb(60, 60, 64)),
    );

    let draw_circle_btn = |ui: &mut egui::Ui, icon: BotIcon, label: &str, active: bool, enabled: bool| -> bool {
        let (r, resp) = ui.allocate_exact_size(Vec2::new(58.0, 48.0), Sense::click());
        let p = ui.painter();
        let center = Pos2::new(r.center().x, r.top() + 17.0);
        let fg = if !enabled {
            Color32::from_rgb(100, 100, 105)
        } else if active {
            Color32::from_rgb(92, 168, 250)
        } else if resp.hovered() {
            Color32::WHITE
        } else {
            Color32::from_rgb(220, 220, 224)
        };
        if active {
            p.circle_filled(center, 13.5, Color32::from_rgba_premultiplied(54, 114, 192, 90));
        }
        p.circle_stroke(center, 13.5, Stroke::new(1.4_f32, fg));
        draw_bot_icon(p, center, icon, fg);
        p.text(
            Pos2::new(r.center().x, r.bottom() - 7.0),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(9.5_f32),
            fg,
        );
        enabled && resp.clicked()
    };

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.horizontal_centered(|ui| {
            ui.add_space(10.0);
            if draw_circle_btn(ui, BotIcon::New, "New", false, true) {
                action = PanelAction::NewCircuit;
            }
            if draw_circle_btn(ui, BotIcon::Open, "Open", false, true) {
                action = PanelAction::OpenCircuit;
            }
            if draw_circle_btn(ui, BotIcon::Save, "Save", false, true) {
                action = PanelAction::SaveCircuit;
            }
            if draw_circle_btn(ui, BotIcon::Export, "Export", false, true) {
                action = PanelAction::ExportSpice;
            }
            ui.add_space(8.0);
            if draw_circle_btn(ui, BotIcon::Wire, "Wiring Mode", wiring_mode, true) {
                action = PanelAction::ToggleWiring;
            }
            if draw_circle_btn(ui, BotIcon::Rotate, "Rotate", false, has_selection) {
                action = PanelAction::RotateSelected;
            }
            if draw_circle_btn(ui, BotIcon::Paste, "Paste", false, has_clipboard) {
                action = PanelAction::PastePart;
            }
            if !show_toolbox && draw_circle_btn(ui, BotIcon::Parts, "Parts", false, true) {
                action = PanelAction::ToggleToolbox;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(10.0);
                if draw_circle_btn(ui, BotIcon::Redo, "Redo", false, can_redo) {
                    action = PanelAction::Redo;
                }
                if draw_circle_btn(ui, BotIcon::Undo, "Undo", false, can_undo) {
                    action = PanelAction::Undo;
                }
                if draw_circle_btn(ui, BotIcon::Help, "Help", false, true) {
                    action = PanelAction::ToggleHelp;
                }
                if draw_circle_btn(ui, BotIcon::Settings, "Settings", show_settings, true) {
                    action = PanelAction::ToggleSettings;
                }
                if draw_circle_btn(ui, BotIcon::Scope, "Scope", false, true) {
                    action = PanelAction::ToggleScopeView;
                }
            });
        });
    });

    action
}

fn prop_row_input(
    ui: &mut egui::Ui,
    part_id: usize,
    prop_buffers: &mut std::collections::HashMap<String, String>,
    label: &str,
    key: &str,
    current_val: String,
    width: f32,
) -> Option<String> {
    let mut committed = None;
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.add_sized(
            Vec2::new(146.0, 22.0),
            egui::Label::new(
                egui::RichText::new(label)
                    .color(Color32::from_rgb(205, 205, 210))
                    .size(11.5),
            ),
        );
        let buf = prop_buffers
            .entry(format!("{part_id}_{key}"))
            .or_insert_with(|| current_val.clone());
        let id = ui.make_persistent_id(format!("in_{part_id}_{key}"));
        if !ui.memory(|m| m.has_focus(id)) && *buf != current_val {
            *buf = current_val;
        }
        if gray_input_line(ui, format!("in_{part_id}_{key}"), buf, width) {
            committed = Some(buf.clone());
        }
    });
    ui.add_space(3.0);
    committed
}

pub fn draw_inspector_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    part: &mut Part,
    live: Option<&PartLiveState>,
    active_traces: &[ScopeTrace],
    prop_buffers: &mut std::collections::HashMap<String, String>,
) -> (PanelAction, bool) {
    let mut action = PanelAction::None;
    let mut edited = false;

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(26, 26, 28));

    // Header bar (#2C2C2E) with component title & [ Done ] button (pic 1)
    let header_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 44.0));
    painter.rect_filled(header_rect, 0.0, Color32::from_rgb(44, 44, 46));
    painter.text(
        Pos2::new(header_rect.left() + 14.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        part.kind.title(),
        FontId::proportional(15.5),
        Color32::WHITE,
    );
    let done_rect = Rect::from_min_size(
        Pos2::new(header_rect.right() - 78.0, header_rect.center().y - 12.0),
        Vec2::new(64.0, 24.0),
    );
    let done_resp = ui.interact(done_rect, ui.id().with("insp_done"), Sense::click());
    painter.rect_stroke(done_rect, 1.0, Stroke::new(1.4, Color32::WHITE), egui::StrokeKind::Middle);
    painter.text(
        done_rect.center(),
        Align2::CENTER_CENTER,
        "Done",
        FontId::proportional(12.5),
        Color32::WHITE,
    );
    if done_resp.clicked() {
        action = PanelAction::CloseInspector;
    }

    let body_rect = Rect::from_min_max(
        Pos2::new(rect.left(), header_rect.bottom()),
        rect.max,
    );

    let active_keys: BTreeSet<String> = active_traces
        .iter()
        .filter(|t| t.part_id == part.id)
        .map(|t| t.channel.clone())
        .collect();

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        egui::ScrollArea::vertical().id_salt("inspector_scroll").show(ui, |ui| {
            ui.add_space(8.0);
            let input_w = rect.width() - 178.0;
            let pid = part.id;

            let mut name_tmp = part.name.clone();
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.add_sized(
                    Vec2::new(146.0, 22.0),
                    egui::Label::new(
                        egui::RichText::new("Name")
                            .color(Color32::from_rgb(205, 205, 210))
                            .size(11.5),
                    ),
                );
                if gray_input_line(ui, format!("name_{pid}"), &mut name_tmp, input_w) {
                    part.name = name_tmp;
                    edited = true;
                }
            });
            ui.add_space(3.0);

            match part.kind {
                Kind::DcMotor => {
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Nominal Voltage", "nv", format_si(part.motor.nominal_voltage, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.motor.nominal_voltage = v.clamp(0.1, 200.0);
                            edited = true;
                        }
                    }
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Free Running RPM", "rpm", format_si(part.motor.free_running_rpm, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.motor.free_running_rpm = v.clamp(1.0, 100000.0);
                            edited = true;
                        }
                    }
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Free Running Current", "frc", format_si(part.motor.free_running_current, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.motor.free_running_current = v.clamp(1e-4, 50.0);
                            edited = true;
                        }
                    }
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Stall Current", "sc", format_si(part.motor.stall_current, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.motor.stall_current = v.clamp(1e-3, 500.0);
                            edited = true;
                        }
                    }
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Stall Torque (oz in)", "st", format_si(part.motor.stall_torque_oz_in, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.motor.stall_torque_oz_in = v.clamp(0.1, 10000.0);
                            edited = true;
                        }
                    }
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Inductance (H)", "ind", format_si(part.motor.inductance_h, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.motor.inductance_h = v.clamp(1e-6, 10.0);
                            edited = true;
                        }
                    }
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Inertia", "iner", format_si(part.motor.inertia, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.motor.inertia = v.clamp(1e-7, 10.0);
                            edited = true;
                        }
                    }
                }
                Kind::SignalSource => {
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Amplitude (V)", "amp", format_si(part.value, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.value = v.clamp(0.0, 1000.0);
                            edited = true;
                        }
                    }
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Frequency (Hz)", "freq", format_si(part.frequency, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.frequency = v.clamp(0.01, 1e6);
                            edited = true;
                        }
                    }
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Offset (V)", "off", format_si(part.offset, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.offset = v.clamp(-1000.0, 1000.0);
                            edited = true;
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.add_sized(
                            Vec2::new(146.0, 22.0),
                            egui::Label::new(
                                egui::RichText::new("Waveform")
                                    .color(Color32::from_rgb(205, 205, 210))
                                    .size(11.5),
                            ),
                        );
                        egui::ComboBox::from_id_salt(format!("wf_{pid}"))
                            .selected_text(part.waveform.label())
                            .show_ui(ui, |ui| {
                                for wf in Waveform::ALL {
                                    if ui.selectable_value(&mut part.waveform, wf, wf.label()).clicked() {
                                        edited = true;
                                    }
                                }
                            });
                    });
                }
                Kind::Potentiometer => {
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Resistance (Ω)", "res", format_si(part.value, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.value = v.clamp(0.1, 1e9);
                            edited = true;
                        }
                    }
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, "Position", "pos", format_si(part.position, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.position = v.clamp(0.01, 0.99);
                            edited = true;
                        }
                    }
                }
                Kind::Switch | Kind::SpdtSwitch | Kind::LogicInput => {
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.add_sized(
                            Vec2::new(146.0, 22.0),
                            egui::Label::new(
                                egui::RichText::new("State")
                                    .color(Color32::from_rgb(205, 205, 210))
                                    .size(11.5),
                            ),
                        );
                        if purple_toggle(ui, &mut part.switch_on) {
                            edited = true;
                        }
                    });
                }
                Kind::TextLabel => {
                    let mut t_tmp = part.text.clone();
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.add_sized(
                            Vec2::new(146.0, 22.0),
                            egui::Label::new(
                                egui::RichText::new("Text")
                                    .color(Color32::from_rgb(205, 205, 210))
                                    .size(11.5),
                            ),
                        );
                        if gray_input_line(ui, format!("txt_{pid}"), &mut t_tmp, input_w) {
                            part.text = t_tmp;
                            edited = true;
                        }
                    });
                }
                Kind::Ground | Kind::Inverter | Kind::LogicAnd | Kind::LogicNand | Kind::LogicOr | Kind::LogicNor | Kind::LogicXor | Kind::Timer555 | Kind::DFlipFlop | Kind::JkFlipFlop | Kind::Counter | Kind::Bcd7Seg | Kind::Adc | Kind::Dac | Kind::LogicOutput => {}
                _ => {
                    let label = part.kind.dial_label().unwrap_or("Value");
                    if let Some(s) = prop_row_input(ui, pid, prop_buffers, label, "val", format_si(part.value, ""), input_w) {
                        if let Some(v) = parse_si(&s) {
                            part.set_dial_value(v);
                            edited = true;
                        }
                    }
                }
            }

            // Quick action strip: Rotate / Copy / Delete
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                let dark_btn = |txt: &str, col: Color32| {
                    egui::Button::new(egui::RichText::new(txt).color(col).size(11.5))
                        .fill(Color32::from_rgb(42, 42, 46))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(78, 78, 84)))
                };
                if ui.add(dark_btn("Rotate 90°", Color32::WHITE)).clicked() {
                    action = PanelAction::RotateSelected;
                }
                if ui.add(dark_btn("Copy", Color32::WHITE)).clicked() {
                    action = PanelAction::CopySelected;
                }
                if ui.add(dark_btn("Delete", Color32::from_rgb(240, 105, 105))).clicked() {
                    action = PanelAction::DeleteSelected;
                }
            });

            // Live Meter Section (exact look of pic 1!)
            if let Some(st) = live {
                if !st.readings.is_empty() {
                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(6.0);

                    let mut plottable_idx = 0usize;
                    for rd in &st.readings {
                        let is_plotted = rd.plottable && active_keys.contains(&rd.channel_id);
                        let ch_col = if rd.plottable {
                            let c = active_traces
                                .iter()
                                .find(|t| t.part_id == part.id && t.channel == rd.channel_id)
                                .map(|t| t.color)
                                .unwrap_or(SCOPE_PALETTE[plottable_idx % SCOPE_PALETTE.len()]);
                            plottable_idx += 1;
                            c
                        } else {
                            Color32::from_rgb(190, 190, 195)
                        };

                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            if rd.plottable {
                                let (dot_r, dot_resp) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                                let p = ui.painter();
                                if is_plotted {
                                    p.circle_filled(dot_r.center(), 4.5, ch_col);
                                } else {
                                    p.circle_stroke(dot_r.center(), 4.5, Stroke::new(1.3, Color32::from_rgb(155, 155, 160)));
                                }
                                if dot_resp.clicked() {
                                    action = PanelAction::ToggleScopeChannel {
                                        part_id: part.id,
                                        channel: rd.channel_id.clone(),
                                        unit: rd.unit.clone(),
                                    };
                                }
                            } else {
                                ui.add_space(16.0);
                            }

                            ui.label(
                                egui::RichText::new(&rd.label)
                                    .color(if rd.plottable { ch_col } else { Color32::from_rgb(175, 175, 180) })
                                    .size(13.0),
                            );

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.add_space(14.0);
                                let formatted = format_meter(rd.value, &rd.unit);
                                ui.label(
                                    egui::RichText::new(formatted)
                                        .color(if rd.plottable { ch_col } else { Color32::from_rgb(235, 235, 240) })
                                        .size(19.0),
                                );
                            });
                        });
                        ui.add_space(2.0);
                    }
                }
            }
        });
    });

    (action, edited)
}

pub fn draw_settings_panel(
    ui: &mut egui::Ui,
    rect: Rect,
    doc: &mut CircuitDoc,
    bw_buf: &mut String,
    w_buf: &mut String,
    h_buf: &mut String,
) -> PanelAction {
    let mut action = PanelAction::None;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::BLACK);

    // Signature Blue Header (#2C6DB3) matching picture-4.png!
    let header_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 46.0));
    painter.rect_filled(header_rect, 0.0, Color32::from_rgb(44, 109, 179));

    let back_rect = Rect::from_min_size(
        Pos2::new(header_rect.left() + 10.0, header_rect.center().y - 14.0),
        Vec2::splat(28.0),
    );
    let back_resp = ui.interact(back_rect, ui.id().with("settings_back"), Sense::click());
    painter.circle_stroke(back_rect.center(), 11.5, Stroke::new(1.5, Color32::WHITE));
    painter.text(back_rect.center(), Align2::CENTER_CENTER, "←", FontId::proportional(14.0), Color32::WHITE);
    if back_resp.clicked() {
        action = PanelAction::CloseSettings;
    }

    painter.text(
        Pos2::new(back_rect.right() + 10.0, header_rect.center().y),
        Align2::LEFT_CENTER,
        &doc.title,
        FontId::proportional(16.0),
        Color32::WHITE,
    );
    painter.text(
        Pos2::new(header_rect.right() - 22.0, header_rect.center().y),
        Align2::CENTER_CENTER,
        "⚙",
        FontId::proportional(16.0),
        Color32::from_rgb(220, 232, 248),
    );

    let body_rect = Rect::from_min_max(Pos2::new(rect.left(), header_rect.bottom()), rect.max);
    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body_rect), |ui| {
        egui::ScrollArea::vertical().id_salt("settings_scroll").show(ui, |ui| {
            ui.add_space(12.0);
            let label_w = 138.0;

            let row_label = |ui: &mut egui::Ui, text: &str| {
                ui.add_space(14.0);
                ui.add_sized(
                    Vec2::new(label_w, 22.0),
                    egui::Label::new(
                        egui::RichText::new(text).color(Color32::WHITE).size(12.0),
                    ),
                );
            };

            ui.horizontal(|ui| {
                row_label(ui, "Sim Bandwidth (Hz)");
                if gray_input_line(ui, "set_bw", bw_buf, 110.0) {
                    if let Ok(v) = bw_buf.trim().parse::<f64>() {
                        doc.settings.sim_bandwidth_hz = v.clamp(16.0, 20000.0);
                    }
                }
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                row_label(ui, "Auto Sim Bandwidth");
                purple_toggle(ui, &mut doc.settings.auto_sim_bandwidth);
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                row_label(ui, "Voltage Color");
                purple_toggle(ui, &mut doc.settings.voltage_color);
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                row_label(ui, "Current Dots");
                egui::ComboBox::from_id_salt("set_dots")
                    .selected_text(doc.settings.current_dots.label())
                    .width(126.0)
                    .show_ui(ui, |ui| {
                        for m in CurrentDotsMode::ALL {
                            ui.selectable_value(&mut doc.settings.current_dots, m, m.label());
                        }
                    });
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                row_label(ui, "Theme");
                egui::ComboBox::from_id_salt("set_theme")
                    .selected_text(doc.settings.theme.label())
                    .width(126.0)
                    .show_ui(ui, |ui| {
                        for t in Theme::ALL {
                            ui.selectable_value(&mut doc.settings.theme, t, t.label());
                        }
                    });
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                row_label(ui, "Use IEC Symbols");
                purple_toggle(ui, &mut doc.settings.use_iec_symbols);
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                row_label(ui, "Width");
                if gray_input_line(ui, "set_w", w_buf, 110.0) {
                    if let Ok(v) = w_buf.trim().parse::<i32>() {
                        doc.settings.width = v.clamp(512, 8192);
                    }
                }
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                row_label(ui, "Height");
                if gray_input_line(ui, "set_h", h_buf, 110.0) {
                    if let Ok(v) = h_buf.trim().parse::<i32>() {
                        doc.settings.height = v.clamp(512, 8192);
                    }
                }
            });
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                row_label(ui, "Autowire");
                purple_toggle(ui, &mut doc.settings.autowire);
            });

            ui.add_space(18.0);
            ui.separator();
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(14.0);
                ui.label(
                    egui::RichText::new("Sample Circuits")
                        .color(Color32::from_rgb(160, 185, 225))
                        .size(13.0),
                );
            });
            ui.add_space(6.0);
            for (sid, name) in SampleId::ALL {
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    if ui
                        .add_sized(
                            Vec2::new(rect.width() - 28.0, 26.0),
                            egui::Button::new(egui::RichText::new(name).color(Color32::WHITE).size(12.0))
                                .fill(Color32::from_rgb(32, 34, 40)),
                        )
                        .clicked()
                    {
                        action = PanelAction::LoadSample(sid);
                    }
                });
                ui.add_space(3.0);
            }
        });
    });

    action
}

pub fn draw_rotary_dial(
    ui: &mut egui::Ui,
    canvas_rect: Rect,
    part: Option<&mut Part>,
    dial_open: &mut bool,
    theme: Theme,
) -> bool {
    let mut changed = false;
    let painter = ui.painter_at(canvas_rect);

    // Small circular toggle button at bottom-left corner (matching pic 1, 2, 7)
    let toggle_center = Pos2::new(canvas_rect.left() + 26.0, canvas_rect.bottom() - 26.0);
    let toggle_rect = Rect::from_center_size(toggle_center, Vec2::splat(30.0));
    let toggle_resp = ui.interact(toggle_rect, ui.id().with("dial_toggle"), Sense::click());
    if toggle_resp.clicked() {
        *dial_open = !*dial_open;
    }
    painter.circle_filled(toggle_center, 12.0, Color32::WHITE);
    painter.circle_filled(toggle_center, 10.0, Color32::from_rgb(56, 124, 198));
    painter.circle_stroke(toggle_center, 12.5, Stroke::new(1.5, Color32::from_rgb(56, 124, 198)));

    let Some(part) = part else {
        return false;
    };
    let Some(param_label) = part.kind.dial_label() else {
        return false;
    };
    if !*dial_open {
        return false;
    }

    let dial_center = Pos2::new(canvas_rect.left() + 124.0, canvas_rect.bottom() - 122.0);
    let outer_r = 104.0;
    let ring_r = 74.0;
    let inner_r = 34.0;

    let (ring_bg, ring_border, center_bg, num_col) = match theme {
        Theme::Black => (
            Color32::from_rgba_premultiplied(24, 34, 48, 220),
            Color32::from_rgb(66, 128, 196),
            Color32::from_rgb(18, 20, 24),
            Color32::from_rgb(130, 178, 228),
        ),
        _ => (
            Color32::from_rgba_premultiplied(238, 246, 252, 232),
            Color32::from_rgb(76, 138, 206),
            Color32::WHITE,
            Color32::from_rgb(68, 122, 182),
        ),
    };

    // Outer faint guide circle & dial rings
    painter.circle_stroke(dial_center, outer_r, Stroke::new(1.0, Color32::from_rgba_premultiplied(150, 165, 180, 75)));
    painter.circle_filled(dial_center, ring_r, ring_bg);
    painter.circle_stroke(dial_center, ring_r, Stroke::new(1.8, ring_border));
    painter.circle_filled(dial_center, inner_r, center_bg);

    let val = part.dial_value();
    let (mantissa, exp) = split_mantissa_decade(val);

    // Angle mapping: 9 at top (-90 deg), 1 at -50 deg, ..., 8 at -130 deg (40 deg per step!)
    let digit_to_angle = |d: f32| -> f32 {
        let norm = (d % 9.0) / 9.0; // 9 -> 0, 1 -> 1/9, ...
        -std::f32::consts::FRAC_PI_2 + norm * std::f32::consts::TAU
    };

    for d in 1..=9 {
        let ang = digit_to_angle(d as f32);
        let pos = dial_center + Vec2::new(ang.cos(), ang.sin()) * ((ring_r + inner_r) * 0.52);
        let active_digit = (mantissa.round() as i32).clamp(1, 9) == d;
        painter.text(
            pos,
            Align2::CENTER_CENTER,
            format!("{d}"),
            FontId::proportional(if active_digit { 15.0 } else { 13.5 }),
            if active_digit { theme.text() } else { num_col },
        );
    }

    // Blue pointer wedge sticking outside the ring at current mantissa angle (pic 1, 2, 7!)
    let ptr_ang = digit_to_angle(mantissa as f32);
    let tangent = Vec2::new(-ptr_ang.sin(), ptr_ang.cos());
    let radial = Vec2::new(ptr_ang.cos(), ptr_ang.sin());
    let tip = dial_center + radial * (ring_r + 22.0);
    let b1 = dial_center + radial * (ring_r + 2.0) + tangent * 13.0;
    let b2 = dial_center + radial * (ring_r + 2.0) - tangent * 13.0;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, b1, b2],
        Color32::from_rgb(56, 124, 198),
        Stroke::NONE,
    ));

    // Center value & parameter label underneath
    painter.text(
        dial_center,
        Align2::CENTER_CENTER,
        format_si(val, ""),
        FontId::proportional(14.5),
        theme.text(),
    );
    painter.text(
        Pos2::new(dial_center.x, dial_center.y + ring_r + 14.0),
        Align2::CENTER_CENTER,
        param_label,
        FontId::proportional(12.0),
        theme.text(),
    );

    // Drag interaction around dial ring
    let dial_rect = Rect::from_center_size(dial_center, Vec2::splat(outer_r * 2.0));
    let dial_resp = ui.interact(dial_rect, ui.id().with("rotary_dial_drag"), Sense::click_and_drag());
    if dial_resp.dragged() || dial_resp.clicked() {
        if let Some(p) = dial_resp.interact_pointer_pos() {
            let d = p - dial_center;
            if d.length() > inner_r * 0.6 {
                let mut ang = d.y.atan2(d.x) + std::f32::consts::FRAC_PI_2;
                if ang < 0.0 {
                    ang += std::f32::consts::TAU;
                }
                let mut new_m = (ang / std::f32::consts::TAU) * 9.0;
                if new_m < 1.0 {
                    new_m += 9.0;
                }
                let new_val = (new_m as f64) * 10.0_f64.powi(exp);
                part.set_dial_value(new_val);
                changed = true;
            } else if dial_resp.clicked() {
                // Click center to step decade x10 (or shift-click /10)
                let shift = ui.input(|i| i.modifiers.shift);
                let factor = if shift { 0.1 } else { 10.0 };
                part.set_dial_value(val * factor);
                changed = true;
            }
        }
    }
    if dial_resp.hovered() {
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll.abs() > 1.0 {
            let factor = if scroll > 0.0 { 10.0 } else { 0.1 };
            part.set_dial_value(val * factor);
            changed = true;
        }
    }

    changed
}
