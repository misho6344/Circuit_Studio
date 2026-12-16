mod circuits;
mod model;
mod panels;
mod render;
mod sim;

use circuits::{empty_circuit, export_spice_netlist, make_sample, sample_dc_motor, SampleId};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Key, Pos2, Rect, Sense, Stroke, Vec2,
};
use model::{
    grid_to_screen, point_to_segment_dist, screen_to_grid, Category, CircuitDoc, Kind, Part,
    ScopeTrace, SimSnapshot, Wire, GRID, SCOPE_PALETTE,
};
use panels::{
    draw_bottom_bar, draw_inspector_panel, draw_rotary_dial, draw_settings_panel,
    draw_top_toolbox, PanelAction,
};
use render::{draw_fullscreen_scope, draw_grid, draw_part, draw_top_scope_strip, draw_wires_and_dots};
use sim::SimEngine;
use std::collections::HashMap;
use std::path::PathBuf;

enum Selection {
    None,
    Part(usize), // part.id
    Wire(usize), // index in doc.wires
}

struct ICircuitApp {
    doc: CircuitDoc,
    sim: SimEngine,
    snap: SimSnapshot,
    traces: Vec<ScopeTrace>,
    selection: Selection,
    active_cat: Category,
    toolbox_search: String,
    active_tool: Option<Kind>,
    wiring_mode: bool,
    wire_start: Option<(i32, i32)>,
    dragging_part_id: Option<usize>,
    drag_checkpoint_saved: bool,
    clipboard_part: Option<Part>,
    undo_stack: Vec<CircuitDoc>,
    redo_stack: Vec<CircuitDoc>,

    // View & panel state
    pan_offset: Vec2,
    zoom: f32,
    show_toolbox: bool,
    show_settings: bool,
    show_inspector: bool,
    fullscreen_scope: bool,
    dial_open: bool,
    scope_paused: bool,
    scope_recording: bool,
    scope_window_secs: f64,
    scope_cursor_frac: Option<f32>,
    show_help: bool,
    show_open_modal: bool,
    status_toast: Option<(String, f64)>,

    // Text edit buffers
    prop_buffers: HashMap<String, String>,
    bw_buf: String,
    w_buf: String,
    h_buf: String,

    // Animation & screenshot automation
    anim_phase: f64,
    last_time: Option<f64>,
    frames: u32,
    screenshot_path: Option<PathBuf>,
    screenshot_requested: bool,
    screenshot_done: bool,
}

impl Default for ICircuitApp {
    fn default() -> Self {
        let doc = sample_dc_motor();
        let mut sim = SimEngine::default();
        // Warm up simulation slightly so initial frame has live waveforms & steady-ish motor dots
        let mut snap = SimSnapshot::default();
        let mut traces = vec![
            ScopeTrace {
                key: "3:Vd".into(),
                label: "DC Motor Vd".into(),
                part_id: 3,
                channel: "Vd".into(),
                unit: "V".into(),
                color: SCOPE_PALETTE[0],
                samples: Vec::new(),
            },
            ScopeTrace {
                key: "1:Vd".into(),
                label: "S1 Vd".into(),
                part_id: 1,
                channel: "Vd".into(),
                unit: "V".into(),
                color: SCOPE_PALETTE[1],
                samples: Vec::new(),
            },
        ];

        for _ in 0..96 {
            snap = sim.step(&doc, 1.0 / 30.0);
            record_traces(&mut traces, &snap, 5.0);
        }

        let bw_buf = format!("{}", doc.settings.sim_bandwidth_hz as i64);
        let w_buf = format!("{}", doc.settings.width);
        let h_buf = format!("{}", doc.settings.height);

        Self {
            doc,
            sim,
            snap,
            traces,
            selection: Selection::Part(3), // DC Motor selected matching pic 1
            active_cat: Category::Basic,
            toolbox_search: String::new(),
            active_tool: None,
            wiring_mode: false,
            wire_start: None,
            dragging_part_id: None,
            drag_checkpoint_saved: false,
            clipboard_part: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            pan_offset: Vec2::ZERO,
            zoom: 1.25,
            show_toolbox: true,
            show_settings: false,
            show_inspector: true,
            fullscreen_scope: false,
            dial_open: true,
            scope_paused: false,
            scope_recording: true,
            scope_window_secs: 5.0,
            scope_cursor_frac: Some(0.82),
            show_help: false,
            show_open_modal: false,
            status_toast: None,
            prop_buffers: HashMap::new(),
            bw_buf,
            w_buf,
            h_buf,
            anim_phase: 0.0,
            last_time: None,
            frames: 0,
            screenshot_path: None,
            screenshot_requested: false,
            screenshot_done: false,
        }
    }
}

impl ICircuitApp {
    fn checkpoint(&mut self) {
        self.undo_stack.push(self.doc.clone());
        if self.undo_stack.len() > 60 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.doc.clone());
            self.doc = prev;
            self.prop_buffers.clear();
            self.sync_settings_buffers();
            self.set_toast("Undid change");
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.doc.clone());
            self.doc = next;
            self.prop_buffers.clear();
            self.sync_settings_buffers();
            self.set_toast("Redid change");
        }
    }

    fn sync_settings_buffers(&mut self) {
        self.bw_buf = format!("{}", self.doc.settings.sim_bandwidth_hz as i64);
        self.w_buf = format!("{}", self.doc.settings.width);
        self.h_buf = format!("{}", self.doc.settings.height);
    }

    fn set_toast(&mut self, msg: impl Into<String>) {
        self.status_toast = Some((msg.into(), self.sim.sim_time + 2.5));
    }

    fn load_sample(&mut self, sid: SampleId) {
        self.checkpoint();
        let current_theme = self.doc.settings.theme;
        self.doc = make_sample(sid, Some(current_theme));
        self.sim.reset();
        self.traces.clear();
        self.prop_buffers.clear();
        self.sync_settings_buffers();
        self.pan_offset = Vec2::ZERO;

        // Auto-attach 2 scope traces for immediate top-strip visualization
        let mut attached = 0usize;
        for p in &self.doc.parts {
            if matches!(p.kind, Kind::DcMotor | Kind::OpAmp | Kind::SignalSource | Kind::Inductor | Kind::Timer555) {
                let col = SCOPE_PALETTE[attached % SCOPE_PALETTE.len()];
                self.traces.push(ScopeTrace {
                    key: format!("{}:Vd", p.id),
                    label: format!("{} Vd", p.display_name()),
                    part_id: p.id,
                    channel: "Vd".into(),
                    unit: "V".into(),
                    color: col,
                    samples: Vec::new(),
                });
                attached += 1;
                if attached >= 2 {
                    break;
                }
            }
        }
        self.selection = self
            .doc
            .parts
            .iter()
            .find(|p| p.kind != Kind::Ground)
            .map(|p| Selection::Part(p.id))
            .unwrap_or(Selection::None);
        self.show_inspector = !matches!(self.selection, Selection::None);
        for _ in 0..80 {
            self.snap = self.sim.step(&self.doc, 1.0 / 30.0);
            record_traces(&mut self.traces, &self.snap, self.scope_window_secs);
        }
    }

    fn selected_part_id(&self) -> Option<usize> {
        match self.selection {
            Selection::Part(id) => Some(id),
            _ => None,
        }
    }

    fn handle_panel_action(&mut self, action: PanelAction, ctx: &egui::Context) {
        match action {
            PanelAction::None => {}
            PanelAction::CloseInspector => {
                self.show_inspector = false;
                self.selection = Selection::None;
            }
            PanelAction::CloseSettings => {
                self.show_settings = false;
            }
            PanelAction::DeleteSelected => {
                self.delete_selected();
            }
            PanelAction::RotateSelected => {
                if let Some(pid) = self.selected_part_id() {
                    self.checkpoint();
                    if let Some(p) = self.doc.parts.iter_mut().find(|p| p.id == pid) {
                        p.rotation = (p.rotation + 1) % 4;
                    }
                }
            }
            PanelAction::CopySelected => {
                if let Some(pid) = self.selected_part_id() {
                    if let Some(p) = self.doc.parts.iter().find(|p| p.id == pid) {
                        self.clipboard_part = Some(p.clone());
                        self.set_toast("Component copied");
                    }
                }
            }
            PanelAction::PastePart => {
                if let Some(mut p) = self.clipboard_part.clone() {
                    self.checkpoint();
                    p.id = self.doc.next_id;
                    self.doc.next_id += 1;
                    p.gx += 2;
                    p.gy += 2;
                    let new_id = p.id;
                    self.doc.parts.push(p);
                    self.selection = Selection::Part(new_id);
                    self.show_inspector = true;
                }
            }
            PanelAction::ToggleScopeChannel {
                part_id,
                channel,
                unit,
            } => {
                let key = format!("{part_id}:{channel}");
                if let Some(idx) = self.traces.iter().position(|t| t.key == key) {
                    self.traces.remove(idx);
                } else {
                    let color = SCOPE_PALETTE[self.traces.len() % SCOPE_PALETTE.len()];
                    let name = self
                        .doc
                        .parts
                        .iter()
                        .find(|p| p.id == part_id)
                        .map(|p| p.display_name())
                        .unwrap_or_else(|| format!("Part {part_id}"));
                    self.traces.push(ScopeTrace {
                        key,
                        label: format!("{name} {channel}"),
                        part_id,
                        channel,
                        unit,
                        color,
                        samples: Vec::new(),
                    });
                }
            }
            PanelAction::LoadSample(sid) => {
                self.load_sample(sid);
                self.show_settings = false;
            }
            PanelAction::NewCircuit => {
                self.checkpoint();
                let theme = self.doc.settings.theme;
                self.doc = empty_circuit(theme);
                self.sim.reset();
                self.snap = SimSnapshot::default();
                self.traces.clear();
                self.selection = Selection::None;
                self.show_inspector = false;
                self.set_toast("Started new circuit");
            }
            PanelAction::OpenCircuit => {
                self.show_open_modal = true;
            }
            PanelAction::SaveCircuit => {
                let dir = PathBuf::from("saves");
                let _ = std::fs::create_dir_all(&dir);
                let safe_name: String = self
                    .doc
                    .title
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .collect();
                let path = dir.join(format!("{}.icircuit.json", safe_name));
                if let Ok(json) = serde_json::to_string_pretty(&self.doc) {
                    if std::fs::write(&path, json).is_ok() {
                        self.set_toast(format!("Saved {}", path.display()));
                    }
                }
            }
            PanelAction::ExportSpice => {
                let netlist = export_spice_netlist(&self.doc);
                ctx.copy_text(netlist.clone());
                let dir = PathBuf::from("saves");
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(dir.join("export.cir"), netlist);
                self.set_toast("SPICE netlist copied & saved to saves/export.cir");
            }
            PanelAction::ToggleWiring => {
                self.wiring_mode = !self.wiring_mode;
                self.wire_start = None;
                if self.wiring_mode {
                    self.active_tool = None;
                }
            }
            PanelAction::ToggleScopeView => {
                self.fullscreen_scope = !self.fullscreen_scope;
            }
            PanelAction::ToggleSettings => {
                self.show_settings = !self.show_settings;
                if self.show_settings {
                    self.sync_settings_buffers();
                }
            }
            PanelAction::ToggleHelp => {
                self.show_help = !self.show_help;
            }
            PanelAction::Undo => self.undo(),
            PanelAction::Redo => self.redo(),
            PanelAction::SelectTool(tool) => {
                self.active_tool = tool;
                if tool.is_some() {
                    self.wiring_mode = false;
                    self.wire_start = None;
                }
            }
            PanelAction::ToggleToolbox => {
                self.show_toolbox = !self.show_toolbox;
            }
        }
    }

    fn delete_selected(&mut self) {
        match self.selection {
            Selection::Part(pid) => {
                self.checkpoint();
                self.doc.parts.retain(|p| p.id != pid);
                self.traces.retain(|t| t.part_id != pid);
                self.selection = Selection::None;
                self.show_inspector = false;
            }
            Selection::Wire(idx) => {
                if idx < self.doc.wires.len() {
                    self.checkpoint();
                    self.doc.wires.remove(idx);
                    self.selection = Selection::None;
                }
            }
            Selection::None => {}
        }
    }

    fn add_orthogonal_wire(&mut self, a: (i32, i32), b: (i32, i32)) {
        if a == b {
            return;
        }
        if a.0 == b.0 || a.1 == b.1 {
            let w = Wire::new(a, b);
            if !self.doc.wires.contains(&w) {
                self.doc.wires.push(w);
            }
        } else {
            let corner = (b.0, a.1);
            let w1 = Wire::new(a, corner);
            let w2 = Wire::new(corner, b);
            if w1.a != w1.b && !self.doc.wires.contains(&w1) {
                self.doc.wires.push(w1);
            }
            if w2.a != w2.b && !self.doc.wires.contains(&w2) {
                self.doc.wires.push(w2);
            }
        }
    }
}

fn record_traces(traces: &mut [ScopeTrace], snap: &SimSnapshot, window_secs: f64) {
    let t = snap.sim_time;
    for tr in traces.iter_mut() {
        let Some(st) = snap.part_states.get(&tr.part_id) else {
            continue;
        };
        let val = match tr.channel.as_str() {
            "Vd" => st.vd,
            "EMF" => st.motor_emf,
            "I" => st.current,
            "Torque" => st.motor_torque_nm,
            "Speed" => st.motor_rpm,
            "P" => st.power,
            "V+" => st.terminal_voltages.first().copied().unwrap_or(0.0),
            "V-" => st.terminal_voltages.get(1).copied().unwrap_or(0.0),
            _ => st.vd,
        };
        tr.samples.push((t, val));
        let keep_since = t - window_secs.max(10.0) * 1.5;
        while tr.samples.len() > 2400 || tr.samples.first().is_some_and(|s| s.0 < keep_since) {
            tr.samples.remove(0);
        }
    }
}

impl eframe::App for ICircuitApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Screenshot automation (capture after ~120 frames without stealing focus)
        self.frames += 1;
        if let Some(ref path) = self.screenshot_path {
            if self.frames >= 120 && !self.screenshot_requested {
                self.screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::UserData::default(),
                ));
            }
            let image = ctx.input(|i| {
                i.events.iter().find_map(|event| match event {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = image {
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let rgba = image::RgbaImage::from_raw(
                    img.size[0] as u32,
                    img.size[1] as u32,
                    img.as_raw().to_vec(),
                );
                if let Some(buf) = rgba {
                    let _ = buf.save(path);
                }
                self.screenshot_done = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }

        // Advance simulation continuously in real time
        let now = ctx.input(|i| i.time);
        let dt = self
            .last_time
            .map(|prev| (now - prev).clamp(1.0 / 240.0, 0.04))
            .unwrap_or(1.0 / 60.0);
        self.last_time = Some(now);

        if !self.scope_paused {
            self.snap = self.sim.step(&self.doc, dt);
            self.anim_phase += dt as f64;
            if self.scope_recording {
                record_traces(&mut self.traces, &self.snap, self.scope_window_secs);
            }
        }
        ctx.request_repaint();

        // Global shortcuts
        if !ctx.wants_keyboard_input() {
            ctx.input(|i| {
                if i.modifiers.ctrl && i.key_pressed(Key::Z) {
                    // handled below
                }
            });
            let ctrl = ctx.input(|i| i.modifiers.ctrl);
            let shift = ctx.input(|i| i.modifiers.shift);
            if ctrl && shift && ctx.input(|i| i.key_pressed(Key::Z)) {
                self.redo();
            } else if ctrl && ctx.input(|i| i.key_pressed(Key::Y)) {
                self.redo();
            } else if ctrl && ctx.input(|i| i.key_pressed(Key::Z)) {
                self.undo();
            } else if ctx.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
                self.delete_selected();
            } else if ctx.input(|i| i.key_pressed(Key::R)) {
                self.handle_panel_action(PanelAction::RotateSelected, ctx);
            } else if ctx.input(|i| i.key_pressed(Key::W)) {
                self.handle_panel_action(PanelAction::ToggleWiring, ctx);
            } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.active_tool = None;
                self.wiring_mode = false;
                self.wire_start = None;
                self.fullscreen_scope = false;
            }
        }

        // Fullscreen Scope View (reference/picture-3.png)
        if self.fullscreen_scope {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let rect = ui.max_rect();
                    let close = draw_fullscreen_scope(
                        ui,
                        rect,
                        &self.traces,
                        self.snap.sim_time,
                        &mut self.scope_window_secs,
                        &mut self.scope_paused,
                        &mut self.scope_recording,
                        &mut self.scope_cursor_frac,
                    );
                    if close {
                        self.fullscreen_scope = false;
                    }
                });
            return;
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let full = ui.max_rect();
                let top_h = if self.show_toolbox { 86.0 } else { 0.0 };
                let bot_h = 54.0;
                let right_w = if self.show_settings || (self.show_inspector && self.selected_part_id().is_some()) {
                    320.0
                } else {
                    0.0
                };

                let top_rect = Rect::from_min_size(full.min, Vec2::new(full.width(), top_h));
                let bot_rect = Rect::from_min_size(
                    Pos2::new(full.left(), full.bottom() - bot_h),
                    Vec2::new(full.width(), bot_h),
                );
                let right_rect = Rect::from_min_max(
                    Pos2::new(full.right() - right_w, top_rect.bottom()),
                    Pos2::new(full.right(), bot_rect.top()),
                );

                let scope_h = 52.0;
                let scope_rect = Rect::from_min_size(
                    Pos2::new(full.left(), top_rect.bottom()),
                    Vec2::new(full.width() - right_w, scope_h),
                );
                let canvas_rect = Rect::from_min_max(
                    Pos2::new(full.left(), scope_rect.bottom()),
                    Pos2::new(full.right() - right_w, bot_rect.top()),
                );

                // 1. Top Oscilloscope Strip (pic 1, 2, 4, 7)
                let scope_resp = draw_top_scope_strip(
                    ui,
                    scope_rect,
                    &self.traces,
                    self.snap.sim_time,
                    self.scope_window_secs,
                    self.doc.settings.theme,
                );
                if scope_resp.clicked() {
                    self.fullscreen_scope = true;
                }

                // 2. Main Grid Canvas & Schematic Rendering
                let origin = canvas_rect.center() + self.pan_offset;
                let canvas_painter = ui.painter_at(canvas_rect);
                draw_grid(
                    &canvas_painter,
                    canvas_rect,
                    origin,
                    self.zoom,
                    self.doc.settings.theme,
                );

                let selected_wire = match self.selection {
                    Selection::Wire(i) => Some(i),
                    _ => None,
                };
                draw_wires_and_dots(
                    &canvas_painter,
                    &self.doc,
                    &self.snap,
                    origin,
                    self.zoom,
                    self.anim_phase,
                    selected_wire,
                );

                let sel_pid = self.selected_part_id();
                for p in &self.doc.parts {
                    let live = self.snap.part_states.get(&p.id);
                    let is_err = self.snap.error_part_id == Some(p.id);
                    draw_part(
                        &canvas_painter,
                        p,
                        live,
                        self.doc.settings.theme,
                        self.doc.settings.use_iec_symbols,
                        self.doc.settings.voltage_color,
                        origin,
                        self.zoom,
                        sel_pid == Some(p.id),
                        is_err,
                        self.wiring_mode,
                    );
                }

                // Preview active wire or placement ghost
                if let Some(hover) = ui.input(|i| i.pointer.hover_pos()) {
                    if canvas_rect.contains(hover) {
                        let (hgx, hgy) = screen_to_grid(hover, origin, self.zoom);
                        if let Some(start) = self.wire_start {
                            let pa = grid_to_screen(start.0, start.1, origin, self.zoom);
                            let pc = grid_to_screen(hgx, start.1, origin, self.zoom);
                            let pb = grid_to_screen(hgx, hgy, origin, self.zoom);
                            let wire_preview = Stroke::new(2.4, Color32::from_rgb(76, 152, 240));
                            canvas_painter.line_segment([pa, pc], wire_preview);
                            canvas_painter.line_segment([pc, pb], wire_preview);
                        } else if let Some(kind) = self.active_tool {
                            let mut ghost = Part::new(0, kind, hgx, hgy);
                            ghost.name = String::new();
                            draw_part(
                                &canvas_painter,
                                &ghost,
                                None,
                                self.doc.settings.theme,
                                self.doc.settings.use_iec_symbols,
                                false,
                                origin,
                                self.zoom,
                                true,
                                false,
                                true,
                            );
                        }
                    }
                }

                // Error toast banner at bottom-center of canvas (matching reference/picture-6.png!)
                if let Some(ref err_msg) = self.snap.error {
                    let banner = Rect::from_center_size(
                        Pos2::new(canvas_rect.center().x, canvas_rect.bottom() - 42.0),
                        Vec2::new(230.0, 44.0),
                    );
                    canvas_painter.rect_filled(
                        banner,
                        CornerRadius::same(8),
                        Color32::from_rgba_premultiplied(228, 74, 74, 238),
                    );
                    canvas_painter.text(
                        Pos2::new(banner.center().x, banner.top() + 14.0),
                        Align2::CENTER_CENTER,
                        "Error",
                        FontId::proportional(14.0),
                        Color32::WHITE,
                    );
                    canvas_painter.text(
                        Pos2::new(banner.center().x, banner.bottom() - 13.0),
                        Align2::CENTER_CENTER,
                        err_msg,
                        FontId::proportional(12.0),
                        Color32::from_rgb(255, 242, 242),
                    );
                } else if let Some((ref msg, until)) = self.status_toast {
                    if self.sim.sim_time < until {
                        let pill = Rect::from_center_size(
                            Pos2::new(canvas_rect.center().x, canvas_rect.bottom() - 28.0),
                            Vec2::new(290.0, 28.0),
                        );
                        canvas_painter.rect_filled(
                            pill,
                            CornerRadius::same(6),
                            Color32::from_rgba_premultiplied(36, 40, 48, 220),
                        );
                        canvas_painter.text(
                            pill.center(),
                            Align2::CENTER_CENTER,
                            msg,
                            FontId::proportional(12.0),
                            Color32::WHITE,
                        );
                    }
                }

                // 3. Bottom-Left Rotary Value Dial (drawn above canvas, handles its own pointer input)
                let dial_part_id = self.selected_part_id();
                let dial_changed = if let Some(pid) = dial_part_id {
                    let mut changed = false;
                    if let Some(p) = self.doc.parts.iter_mut().find(|p| p.id == pid) {
                        changed = draw_rotary_dial(
                            ui,
                            canvas_rect,
                            Some(p),
                            &mut self.dial_open,
                            self.doc.settings.theme,
                        );
                    }
                    changed
                } else {
                    draw_rotary_dial(
                        ui,
                        canvas_rect,
                        None,
                        &mut self.dial_open,
                        self.doc.settings.theme,
                    )
                };
                if dial_changed {
                    self.prop_buffers.clear();
                }

                // 4. Canvas Pointer Interaction (pan, zoom, place, wire, drag, select, toggle switch)
                let canvas_resp = ui.interact(
                    canvas_rect,
                    ui.id().with("circuit_canvas"),
                    Sense::click_and_drag(),
                );

                // Zoom with scroll wheel
                if canvas_resp.hovered() {
                    let scroll = ui.input(|i| i.raw_scroll_delta.y);
                    if scroll.abs() > 1.0 {
                        let factor = if scroll > 0.0 { 1.1 } else { 0.91 };
                        self.zoom = (self.zoom * factor).clamp(0.45, 2.8);
                    }
                }

                // Middle / Right drag pans canvas
                if canvas_resp.dragged_by(egui::PointerButton::Middle)
                    || canvas_resp.dragged_by(egui::PointerButton::Secondary)
                {
                    self.pan_offset += canvas_resp.drag_delta();
                }

                // Left click / drag on canvas
                if let Some(pointer_pos) = canvas_resp.interact_pointer_pos() {
                    let (gx, gy) = screen_to_grid(pointer_pos, origin, self.zoom);

                    if canvas_resp.clicked() {
                        if let Some(kind) = self.active_tool {
                            self.checkpoint();
                            let id = self.doc.next_id;
                            self.doc.next_id += 1;
                            let part = Part::new(id, kind, gx, gy);
                            self.doc.parts.push(part);
                            self.selection = Selection::Part(id);
                            self.show_inspector = true;
                            if !ui.input(|i| i.modifiers.shift) {
                                self.active_tool = None;
                            }
                        } else if self.wiring_mode {
                            if let Some(start) = self.wire_start {
                                self.checkpoint();
                                self.add_orthogonal_wire(start, (gx, gy));
                                self.wire_start = None;
                            } else {
                                self.wire_start = Some((gx, gy));
                            }
                        } else {
                            // Hit test parts first
                            let hit_part = self.doc.parts.iter().rev().find(|p| {
                                let c = grid_to_screen(p.gx, p.gy, origin, self.zoom);
                                pointer_pos.distance(c) < 1.8 * GRID * self.zoom
                            });
                            if let Some(p) = hit_part {
                                let pid = p.id;
                                self.selection = Selection::Part(pid);
                                self.show_inspector = true;
                                if matches!(
                                    p.kind,
                                    Kind::Switch | Kind::SpdtSwitch | Kind::LogicInput
                                ) {
                                    self.checkpoint();
                                    if let Some(pm) = self.doc.parts.iter_mut().find(|x| x.id == pid) {
                                        pm.switch_on = !pm.switch_on;
                                    }
                                }
                            } else {
                                // Hit test wires
                                let hit_wire = self.doc.wires.iter().position(|w| {
                                    let pa = grid_to_screen(w.a.0, w.a.1, origin, self.zoom);
                                    let pb = grid_to_screen(w.b.0, w.b.1, origin, self.zoom);
                                    point_to_segment_dist(pointer_pos, pa, pb) < 9.0
                                });
                                if let Some(wi) = hit_wire {
                                    self.selection = Selection::Wire(wi);
                                    self.show_inspector = false;
                                } else {
                                    self.selection = Selection::None;
                                    self.show_inspector = false;
                                }
                            }
                        }
                    }

                    if canvas_resp.drag_started_by(egui::PointerButton::Primary) && !self.wiring_mode && self.active_tool.is_none() {
                        // Check if starting on a terminal to auto-wire, else drag part
                        let mut started_wire = false;
                        if self.doc.settings.autowire {
                            for p in &self.doc.parts {
                                for (pt, _) in p.terminals_grid() {
                                    let tp = grid_to_screen(pt.0, pt.1, origin, self.zoom);
                                    if pointer_pos.distance(tp) < 11.0 {
                                        self.wire_start = Some(pt);
                                        started_wire = true;
                                        break;
                                    }
                                }
                                if started_wire {
                                    break;
                                }
                            }
                        }
                        if !started_wire {
                            if let Some(p) = self.doc.parts.iter().rev().find(|p| {
                                let c = grid_to_screen(p.gx, p.gy, origin, self.zoom);
                                pointer_pos.distance(c) < 1.8 * GRID * self.zoom
                            }) {
                                self.dragging_part_id = Some(p.id);
                                self.drag_checkpoint_saved = false;
                                self.selection = Selection::Part(p.id);
                                self.show_inspector = true;
                            }
                        }
                    }

                    if canvas_resp.dragged_by(egui::PointerButton::Primary) {
                        if let Some(pid) = self.dragging_part_id {
                            if !self.drag_checkpoint_saved {
                                self.checkpoint();
                                self.drag_checkpoint_saved = true;
                            }
                            if let Some(p) = self.doc.parts.iter_mut().find(|p| p.id == pid) {
                                p.gx = gx;
                                p.gy = gy;
                            }
                        }
                    }
                }

                if canvas_resp.drag_stopped() {
                    if let Some(start) = self.wire_start.take() {
                        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                            let end = screen_to_grid(pos, origin, self.zoom);
                            if start != end {
                                self.checkpoint();
                                self.add_orthogonal_wire(start, end);
                            }
                        }
                    }
                    self.dragging_part_id = None;
                    self.drag_checkpoint_saved = false;
                }

                // 5. Right-Side Panel (Settings OR Component Inspector & Meter)
                if right_w > 0.0 {
                    let act = if self.show_settings {
                        draw_settings_panel(
                            ui,
                            right_rect,
                            &mut self.doc,
                            &mut self.bw_buf,
                            &mut self.w_buf,
                            &mut self.h_buf,
                        )
                    } else if let Some(pid) = self.selected_part_id() {
                        let live = self.snap.part_states.get(&pid).cloned();
                        if let Some(part) = self.doc.parts.iter_mut().find(|p| p.id == pid) {
                            let (a, _edited) = draw_inspector_panel(
                                ui,
                                right_rect,
                                part,
                                live.as_ref(),
                                &self.traces,
                                &mut self.prop_buffers,
                            );
                            a
                        } else {
                            PanelAction::None
                        }
                    } else {
                        PanelAction::None
                    };
                    self.handle_panel_action(act, ctx);
                }

                // 6. Top Component Toolbox Bar (matching pic 5)
                if self.show_toolbox {
                    let act = draw_top_toolbox(
                        ui,
                        top_rect,
                        &mut self.active_cat,
                        &mut self.toolbox_search,
                        self.active_tool,
                        self.wiring_mode,
                    );
                    self.handle_panel_action(act, ctx);
                }

                // 7. Bottom Action Bar (matching pic 5)
                let bot_act = draw_bottom_bar(
                    ui,
                    bot_rect,
                    self.wiring_mode,
                    !matches!(self.selection, Selection::None),
                    self.clipboard_part.is_some(),
                    !self.undo_stack.is_empty(),
                    !self.redo_stack.is_empty(),
                    self.show_settings,
                    self.show_toolbox,
                );
                self.handle_panel_action(bot_act, ctx);
            });

        // Open / Sample Circuits Modal
        if self.show_open_modal {
            let mut open = self.show_open_modal;
            egui::Window::new("Open Circuit")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Built-in Sample Circuits:");
                    ui.add_space(6.0);
                    for (sid, name) in SampleId::ALL {
                        if ui.button(name).clicked() {
                            self.load_sample(sid);
                            self.show_open_modal = false;
                        }
                    }
                    ui.add_space(8.0);
                    if let Ok(entries) = std::fs::read_dir("saves") {
                        let files: Vec<PathBuf> = entries
                            .flatten()
                            .map(|e| e.path())
                            .filter(|p| p.extension().is_some_and(|e| e == "json"))
                            .collect();
                        if !files.is_empty() {
                            ui.separator();
                            ui.label("Saved Files:");
                            for f in files {
                                let label = f
                                    .file_name()
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("circuit");
                                if ui.button(label).clicked() {
                                    if let Ok(txt) = std::fs::read_to_string(&f) {
                                        if let Ok(doc) = serde_json::from_str::<CircuitDoc>(&txt) {
                                            self.checkpoint();
                                            self.doc = doc;
                                            self.sim.reset();
                                            self.traces.clear();
                                            self.sync_settings_buffers();
                                            self.show_open_modal = false;
                                        }
                                    }
                                }
                            }
                        }
                    }
                });
            self.show_open_modal = open;
        }

        // Help Modal
        if self.show_help {
            let mut open = self.show_help;
            egui::Window::new("iCircuit Help")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("• Select a part from the top Basic / Analog / Silicon / Digital bar, then click the grid to place it.");
                    ui.label("• Drag from any terminal dot (or toggle Wiring Mode / press W) to draw orthogonal wires.");
                    ui.label("• Click any part to inspect properties, see live Meter readings, and toggle Scope channels.");
                    ui.label("• Drag the bottom-left circular dial to adjust values smoothly in real time (click center or scroll to change decade).");
                    ui.label("• Click the top Oscilloscope strip (or Scope button) to open the full-screen Oscilloscope with cursor & RMS/Freq stats.");
                    ui.label("• Press R to rotate, Delete to remove, Ctrl+Z / Ctrl+Y to undo/redo, middle-drag to pan, scroll to zoom.");
                });
            self.show_help = open;
        }
    }
}

fn screenshot_path_arg() -> Option<PathBuf> {
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            return args.next().map(PathBuf::from);
        }
    }
    None
}

fn main() -> eframe::Result<()> {
    let screenshot = screenshot_path_arg();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([960.0, 620.0]);
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "iCircuit",
        options,
        Box::new(move |_| {
            let mut app = ICircuitApp::default();
            app.screenshot_path = screenshot;
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circuits::{sample_digital_counter, sample_opamp_amplifier, sample_shorted_loop};
    use crate::model::{format_meter, format_si, parse_si, MotorParams, Waveform};

    #[test]
    fn si_parsing_and_formatting_match_icircuit() {
        assert!((parse_si("250m").unwrap() - 0.25).abs() < 1e-9);
        assert!((parse_si("100uF").unwrap() - 100e-6).abs() < 1e-12);
        assert!((parse_si("1k").unwrap() - 1000.0).abs() < 1e-9);
        assert_eq!(format_si(0.25, "Hz"), "250mHz");
        assert_eq!(format_si(1000.0, ""), "1k");
        assert_eq!(format_meter(3.75, "Ω"), "3.750Ω");
    }

    #[test]
    fn dc_motor_constants_match_reference_picture_1() {
        let m = MotorParams::default();
        assert!((m.resistance() - 3.750).abs() < 1e-6);
        assert!((m.kemf() - 0.273945).abs() < 1e-5);
    }

    #[test]
    fn shorted_voltage_loop_reports_exact_error_message() {
        let doc = sample_shorted_loop();
        let mut sim = SimEngine::default();
        let snap = sim.step(&doc, 1.0 / 60.0);
        assert_eq!(snap.error.as_deref(), Some("Wire loop with no resistance!"));
        assert_eq!(snap.error_part_id, Some(1));
    }

    #[test]
    fn opamp_non_inverting_amplifier_has_2x_gain() {
        let mut doc = sample_opamp_amplifier();
        // Set source to DC-like low freq at t = 0.5s (sin(pi*0.5) = 1.0 -> 2.0V)
        doc.parts[0].waveform = Waveform::Square;
        doc.parts[0].value = 1.5;
        doc.parts[0].offset = 1.5; // +3V
        let mut sim = SimEngine::default();
        let snap = sim.step(&doc, 1.0 / 60.0);
        let op_state = &snap.part_states[&3];
        // V+ = 3.0V, gain = 1 + 1k/1k = 2 => Vout ~ 6.0V
        assert!((op_state.terminal_voltages[2] - 6.0).abs() < 0.05);
    }

    #[test]
    fn dc_motor_circuit_simulates_cleanly_with_current_dots() {
        let doc = sample_dc_motor();
        let mut sim = SimEngine::default();
        let mut snap = SimSnapshot::default();
        for _ in 0..100 {
            snap = sim.step(&doc, 1.0 / 60.0);
        }
        assert!(snap.error.is_none());
        let motor_state = &snap.part_states[&3];
        assert!(motor_state.vd.abs() > 0.1);
        assert!(motor_state.motor_rpm.abs() > 1.0);
        assert!(snap.wire_currents.iter().any(|c| c.abs() > 1e-4));
    }

    #[test]
    fn digital_counter_sample_advances_and_drives_7seg() {
        let doc = sample_digital_counter();
        let mut sim = SimEngine::default();
        let mut snap = SimSnapshot::default();
        for _ in 0..150 {
            snap = sim.step(&doc, 0.02);
        }
        assert!(snap.error.is_none());
        let disp = &snap.part_states[&3];
        assert!(disp.bcd_digit.is_some());
    }
}
