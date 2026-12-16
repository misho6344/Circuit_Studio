use eframe::egui::{Color32, Pos2, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const GRID: f32 = 28.0;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Theme {
    #[default]
    White,
    Cream,
    Black,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::White, Theme::Cream, Theme::Black];

    pub fn label(self) -> &'static str {
        match self {
            Theme::White => "White",
            Theme::Cream => "Cream",
            Theme::Black => "Black",
        }
    }

    pub fn canvas_bg(self) -> Color32 {
        match self {
            Theme::White => Color32::WHITE,
            Theme::Cream => Color32::from_rgb(250, 248, 230),
            Theme::Black => Color32::from_rgb(6, 6, 6),
        }
    }

    pub fn grid_minor(self) -> Color32 {
        match self {
            Theme::White => Color32::from_rgb(236, 236, 236),
            Theme::Cream => Color32::from_rgb(236, 234, 212),
            Theme::Black => Color32::from_rgb(28, 28, 28),
        }
    }

    pub fn grid_major(self) -> Color32 {
        match self {
            Theme::White => Color32::from_rgb(220, 220, 220),
            Theme::Cream => Color32::from_rgb(222, 218, 188),
            Theme::Black => Color32::from_rgb(42, 42, 42),
        }
    }

    pub fn text(self) -> Color32 {
        match self {
            Theme::White => Color32::from_rgb(24, 24, 24),
            Theme::Cream => Color32::from_rgb(28, 28, 22),
            Theme::Black => Color32::from_rgb(238, 238, 238),
        }
    }

    pub fn neutral_wire(self) -> Color32 {
        match self {
            Theme::White => Color32::from_rgb(122, 116, 106),
            Theme::Cream => Color32::from_rgb(120, 114, 100),
            Theme::Black => Color32::from_rgb(138, 132, 120),
        }
    }

    pub fn symbol_stroke(self) -> Color32 {
        match self {
            Theme::White => Color32::from_rgb(64, 60, 56),
            Theme::Cream => Color32::from_rgb(64, 60, 54),
            Theme::Black => Color32::from_rgb(218, 218, 218),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum CurrentDotsMode {
    #[default]
    ConventionalFlow,
    ElectronFlow,
    Off,
}

impl CurrentDotsMode {
    pub const ALL: [CurrentDotsMode; 3] = [
        CurrentDotsMode::ConventionalFlow,
        CurrentDotsMode::ElectronFlow,
        CurrentDotsMode::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CurrentDotsMode::ConventionalFlow => "Conventional Flow",
            CurrentDotsMode::ElectronFlow => "Electron Flow",
            CurrentDotsMode::Off => "Off",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    Basic,
    Analog,
    Silicon,
    Digital,
}

impl Category {
    pub const ALL: [Category; 4] = [
        Category::Basic,
        Category::Analog,
        Category::Silicon,
        Category::Digital,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Basic => "Basic",
            Category::Analog => "Analog",
            Category::Silicon => "Silicon",
            Category::Digital => "Digital",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Waveform {
    #[default]
    Sine,
    Square,
    Triangle,
}

impl Waveform {
    pub const ALL: [Waveform; 3] = [Waveform::Sine, Waveform::Square, Waveform::Triangle];

    pub fn label(self) -> &'static str {
        match self {
            Waveform::Sine => "Sine",
            Waveform::Square => "Square",
            Waveform::Triangle => "Triangle",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Kind {
    // Basic
    Ground,
    Resistor,
    Potentiometer,
    Capacitor,
    Inductor,
    Switch,
    SpdtSwitch,
    Lamp,
    TextLabel,
    // Analog
    VoltageSource,
    DcRail,
    CurrentSource,
    SignalSource,
    OpAmp,
    DcMotor,
    DependentVoltage,
    Voltmeter,
    Ammeter,
    // Silicon
    Diode,
    ZenerDiode,
    Led,
    BjtNpn,
    BjtPnp,
    Nmos,
    Pmos,
    // Digital
    LogicInput,
    LogicOutput,
    LogicClock,
    Inverter,
    LogicAnd,
    LogicNand,
    LogicOr,
    LogicNor,
    LogicXor,
    LogicXnor,
    Timer555,
    SrLatch,
    JkFlipFlop,
    DFlipFlop,
    Counter,
    Bcd7Seg,
    Adc,
    Dac,
    Accelerometer,
}

impl Kind {
    pub fn palette_for(cat: Category) -> Vec<Kind> {
        use Kind::*;
        match cat {
            Category::Basic => vec![
                Ground,
                Resistor,
                Potentiometer,
                Capacitor,
                Inductor,
                Switch,
                SpdtSwitch,
                Lamp,
                TextLabel,
            ],
            Category::Analog => vec![
                VoltageSource,
                DcRail,
                CurrentSource,
                SignalSource,
                OpAmp,
                DcMotor,
                DependentVoltage,
                Voltmeter,
                Ammeter,
            ],
            Category::Silicon => vec![
                Diode,
                ZenerDiode,
                Led,
                BjtNpn,
                BjtPnp,
                Nmos,
                Pmos,
            ],
            Category::Digital => vec![
                Accelerometer,
                Adc,
                Dac,
                Inverter,
                LogicAnd,
                LogicNand,
                LogicOr,
                LogicNor,
                LogicXor,
                LogicXnor,
                Timer555,
                SrLatch,
                JkFlipFlop,
                DFlipFlop,
                Counter,
                Bcd7Seg,
                LogicInput,
                LogicOutput,
                LogicClock,
            ],
        }
    }

    pub fn all_kinds() -> Vec<Kind> {
        let mut out = Vec::new();
        for cat in Category::ALL {
            out.extend(Self::palette_for(cat));
        }
        out
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Kind::Ground => "Ground",
            Kind::Resistor => "Resistor",
            Kind::Potentiometer => "Potentiometer",
            Kind::Capacitor => "Capacitor",
            Kind::Inductor => "Inductor",
            Kind::Switch => "Switch",
            Kind::SpdtSwitch => "SPDT Switch",
            Kind::Lamp => "Lamp",
            Kind::TextLabel => "Text",
            Kind::VoltageSource => "DC Source",
            Kind::DcRail => "DC Rail",
            Kind::CurrentSource => "Current Src",
            Kind::SignalSource => "Signal Gen",
            Kind::OpAmp => "Op-Amp",
            Kind::DcMotor => "DC Motor",
            Kind::DependentVoltage => "Dep. Source",
            Kind::Voltmeter => "Voltmeter",
            Kind::Ammeter => "Ammeter",
            Kind::Diode => "Diode",
            Kind::ZenerDiode => "Zener",
            Kind::Led => "LED",
            Kind::BjtNpn => "NPN BJT",
            Kind::BjtPnp => "PNP BJT",
            Kind::Nmos => "N-MOSFET",
            Kind::Pmos => "P-MOSFET",
            Kind::LogicInput => "Logic In",
            Kind::LogicOutput => "Logic Out",
            Kind::LogicClock => "Clock",
            Kind::Inverter => "Inverter",
            Kind::LogicAnd => "AND Gate",
            Kind::LogicNand => "NAND Gate",
            Kind::LogicOr => "OR Gate",
            Kind::LogicNor => "NOR Gate",
            Kind::LogicXor => "XOR Gate",
            Kind::LogicXnor => "XNOR Gate",
            Kind::Timer555 => "555 Timer",
            Kind::SrLatch => "SR Latch",
            Kind::JkFlipFlop => "JK Flip-flop",
            Kind::DFlipFlop => "D Flip-flop",
            Kind::Counter => "Counter",
            Kind::Bcd7Seg => "BCD 7-Seg",
            Kind::Adc => "ADC",
            Kind::Dac => "DAC",
            Kind::Accelerometer => "Accelerometer",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Kind::Ground => "Ground",
            Kind::Resistor => "Resistor",
            Kind::Potentiometer => "Potentiometer",
            Kind::Capacitor => "Capacitor",
            Kind::Inductor => "Inductor",
            Kind::Switch => "Switch",
            Kind::SpdtSwitch => "SPDT Switch",
            Kind::Lamp => "Lamp",
            Kind::TextLabel => "Text Label",
            Kind::VoltageSource => "Voltage Source",
            Kind::DcRail => "DC Rail",
            Kind::CurrentSource => "Current Source",
            Kind::SignalSource => "Signal Generator",
            Kind::OpAmp => "Op-Amp",
            Kind::DcMotor => "DC Motor",
            Kind::DependentVoltage => "Dependent Voltage Source",
            Kind::Voltmeter => "Voltmeter",
            Kind::Ammeter => "Ammeter",
            Kind::Diode => "Diode",
            Kind::ZenerDiode => "Zener Diode",
            Kind::Led => "LED",
            Kind::BjtNpn => "NPN Transistor",
            Kind::BjtPnp => "PNP Transistor",
            Kind::Nmos => "N-Channel MOSFET",
            Kind::Pmos => "P-Channel MOSFET",
            Kind::LogicInput => "Logic Input",
            Kind::LogicOutput => "Logic Output",
            Kind::LogicClock => "Logic Clock",
            Kind::Inverter => "Inverter",
            Kind::LogicAnd => "AND Gate",
            Kind::LogicNand => "NAND Gate",
            Kind::LogicOr => "OR Gate",
            Kind::LogicNor => "NOR Gate",
            Kind::LogicXor => "XOR Gate",
            Kind::LogicXnor => "XNOR Gate",
            Kind::Timer555 => "555 Timer",
            Kind::SrLatch => "SR Latch",
            Kind::JkFlipFlop => "JK Flip-flop",
            Kind::DFlipFlop => "D Flip-flop",
            Kind::Counter => "4-Bit Counter",
            Kind::Bcd7Seg => "BCD 7-Seg Decoder",
            Kind::Adc => "4-Bit ADC",
            Kind::Dac => "4-Bit DAC",
            Kind::Accelerometer => "Accelerometer",
        }
    }

    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Ground => "GND",
            Kind::Resistor => "R",
            Kind::Potentiometer => "POT",
            Kind::Capacitor => "C",
            Kind::Inductor => "L",
            Kind::Switch => "S",
            Kind::SpdtSwitch => "SW",
            Kind::Lamp => "LAMP",
            Kind::TextLabel => "TXT",
            Kind::VoltageSource => "V",
            Kind::DcRail => "VCC",
            Kind::CurrentSource => "I",
            Kind::SignalSource => "S",
            Kind::OpAmp => "U",
            Kind::DcMotor => "M",
            Kind::DependentVoltage => "E",
            Kind::Voltmeter => "VM",
            Kind::Ammeter => "AM",
            Kind::Diode => "D",
            Kind::ZenerDiode => "DZ",
            Kind::Led => "LED",
            Kind::BjtNpn | Kind::BjtPnp => "Q",
            Kind::Nmos | Kind::Pmos => "M",
            Kind::LogicInput => "IN",
            Kind::LogicOutput => "OUT",
            Kind::LogicClock => "CLK",
            Kind::Inverter => "INV",
            Kind::LogicAnd => "AND",
            Kind::LogicNand => "NAND",
            Kind::LogicOr => "OR",
            Kind::LogicNor => "NOR",
            Kind::LogicXor => "XOR",
            Kind::LogicXnor => "XNOR",
            Kind::Timer555 => "U555",
            Kind::SrLatch => "SR",
            Kind::JkFlipFlop => "JK",
            Kind::DFlipFlop => "DFF",
            Kind::Counter => "CNT",
            Kind::Bcd7Seg => "DISP",
            Kind::Adc => "ADC",
            Kind::Dac => "DAC",
            Kind::Accelerometer => "ACC",
        }
    }

    pub fn dial_label(self) -> Option<&'static str> {
        match self {
            Kind::Resistor => Some("Resistance (Ω)"),
            Kind::Potentiometer => Some("Position"),
            Kind::Capacitor => Some("Capacitance (F)"),
            Kind::Inductor => Some("Inductance (H)"),
            Kind::VoltageSource | Kind::DcRail => Some("Voltage (V)"),
            Kind::CurrentSource => Some("Current (A)"),
            Kind::SignalSource => Some("Frequency (Hz)"),
            Kind::Lamp => Some("Resistance (Ω)"),
            Kind::DcMotor => Some("Nominal Voltage (V)"),
            Kind::DependentVoltage => Some("Gain"),
            Kind::LogicClock => Some("Frequency (Hz)"),
            Kind::Accelerometer => Some("Tilt X (g)"),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct MotorParams {
    pub nominal_voltage: f64,
    pub free_running_rpm: f64,
    pub free_running_current: f64,
    pub stall_current: f64,
    pub stall_torque_oz_in: f64,
    pub inductance_h: f64,
    pub inertia: f64,
}

impl Default for MotorParams {
    fn default() -> Self {
        Self {
            nominal_voltage: 6.0,
            free_running_rpm: 200.0,
            free_running_current: 0.070,
            stall_current: 1.6,
            stall_torque_oz_in: 45.0,
            inductance_h: 0.001,
            inertia: 0.0001,
        }
    }
}

impl MotorParams {
    pub fn resistance(&self) -> f64 {
        (self.nominal_voltage / self.stall_current.max(1e-6)).max(1e-3)
    }

    pub fn kemf(&self) -> f64 {
        let omega_nl = (self.free_running_rpm.max(1.0) * 2.0 * std::f64::consts::PI) / 60.0;
        let r = self.resistance();
        let e_nl = (self.nominal_voltage - self.free_running_current * r).max(1e-4);
        (e_nl / omega_nl).max(1e-5)
    }

    pub fn viscous_damping(&self) -> f64 {
        let omega_nl = (self.free_running_rpm.max(1.0) * 2.0 * std::f64::consts::PI) / 60.0;
        let kt = self.kemf();
        (kt * self.free_running_current / omega_nl).max(1e-7)
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum LogicLevel {
    Low,
    High,
    #[default]
    Unknown,
    HighZ,
}

impl LogicLevel {
    pub fn from_voltage(v: f64) -> Self {
        if !v.is_finite() {
            LogicLevel::Unknown
        } else if v >= 2.8 {
            LogicLevel::High
        } else if v <= 1.2 {
            LogicLevel::Low
        } else {
            LogicLevel::Unknown
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LogicLevel::Low => "0",
            LogicLevel::High => "1",
            LogicLevel::Unknown => "X",
            LogicLevel::HighZ => "Z",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Part {
    pub id: usize,
    pub kind: Kind,
    pub name: String,
    pub gx: i32,
    pub gy: i32,
    pub rotation: u8, // 0, 1, 2, 3 (* 90 deg CW)
    #[serde(default)]
    pub mirrored: bool,
    pub value: f64,
    pub frequency: f64,
    pub offset: f64,
    pub waveform: Waveform,
    pub position: f64, // Potentiometer wiper 0..1
    pub switch_on: bool,
    pub text: String,
    pub motor: MotorParams,
}

impl Part {
    pub fn new(id: usize, kind: Kind, gx: i32, gy: i32) -> Self {
        let value = match kind {
            Kind::Resistor => 1000.0,
            Kind::Potentiometer => 100.0,
            Kind::Capacitor => 100e-6,
            Kind::Inductor => 100.0,
            Kind::Lamp => 50.0,
            Kind::VoltageSource | Kind::DcRail => 5.0,
            Kind::CurrentSource => 0.01,
            Kind::SignalSource => 5.0,
            Kind::OpAmp => 100_000.0,
            Kind::DcMotor => 6.0,
            Kind::DependentVoltage => 2.0,
            Kind::Voltmeter => 1e9,
            Kind::Ammeter => 1e-3,
            Kind::LogicClock => 1.0,
            Kind::Diode | Kind::BjtNpn | Kind::BjtPnp => 0.7,
            Kind::ZenerDiode => 5.1,
            Kind::Led => 1.8,
            Kind::Nmos | Kind::Pmos => 2.0,
            Kind::Accelerometer => 0.5,
            _ => 0.0,
        };
        Self {
            id,
            kind,
            name: String::new(),
            gx,
            gy,
            rotation: 0,
            mirrored: false,
            value,
            frequency: if kind == Kind::LogicClock { 1.0 } else { 0.5 },
            offset: 0.0,
            waveform: Waveform::Sine,
            position: 0.25,
            switch_on: false,
            text: if kind == Kind::TextLabel {
                "Label".into()
            } else {
                String::new()
            },
            motor: MotorParams::default(),
        }
    }

    pub fn display_name(&self) -> String {
        if !self.name.trim().is_empty() {
            self.name.trim().to_string()
        } else {
            format!("{}{}", self.kind.prefix(), self.id)
        }
    }

    /// Local terminal offsets in grid units before rotation, plus pin labels
    pub fn local_terminals(&self) -> Vec<((i32, i32), &'static str)> {
        match self.kind {
            Kind::Ground => vec![((0, -1), "GND")],
            Kind::DcRail => vec![((0, 1), "V+")],
            Kind::TextLabel => vec![],
            Kind::VoltageSource | Kind::SignalSource | Kind::DcMotor => {
                vec![((0, -2), "+"), ((0, 2), "-")]
            }
            Kind::Resistor
            | Kind::Potentiometer
            | Kind::Capacitor
            | Kind::Inductor
            | Kind::Switch
            | Kind::Lamp
            | Kind::CurrentSource
            | Kind::Voltmeter
            | Kind::Ammeter
            | Kind::Diode
            | Kind::ZenerDiode
            | Kind::Led => match self.kind {
                Kind::Potentiometer => vec![((0, -2), "A"), ((0, 2), "B"), ((2, 0), "W")],
                Kind::Voltmeter | Kind::Ammeter => vec![((-2, 0), "+"), ((2, 0), "-")],
                _ => vec![((-2, 0), "A"), ((2, 0), "B")],
            },
            Kind::SpdtSwitch => vec![((-2, 0), "COM"), ((2, -1), "A"), ((2, 1), "B")],
            Kind::OpAmp => vec![((-3, -1), "+"), ((-3, 1), "-"), ((3, 0), "OUT")],
            Kind::BjtNpn | Kind::BjtPnp => vec![((-2, 0), "B"), ((1, -2), "C"), ((1, 2), "E")],
            Kind::Nmos | Kind::Pmos => vec![((-2, 0), "G"), ((1, -2), "D"), ((1, 2), "S")],
            Kind::DependentVoltage => {
                vec![((-2, -1), "IN+"), ((-2, 1), "IN-"), ((2, -1), "OUT+"), ((2, 1), "OUT-")]
            }
            Kind::LogicInput | Kind::LogicClock => vec![((2, 0), "OUT")],
            Kind::LogicOutput => vec![((-2, 0), "IN")],
            Kind::Inverter => vec![((-2, 0), "A"), ((2, 0), "Y")],
            Kind::LogicAnd
            | Kind::LogicNand
            | Kind::LogicOr
            | Kind::LogicNor
            | Kind::LogicXor
            | Kind::LogicXnor
            | Kind::DFlipFlop => vec![((-2, -1), "A"), ((-2, 1), "B"), ((2, 0), "Q")],
            Kind::SrLatch => vec![
                ((-2, -1), "S"),
                ((-2, 1), "R"),
                ((2, -1), "Q"),
                ((2, 1), "!Q"),
            ],
            Kind::JkFlipFlop => vec![
                ((-2, -1), "J"),
                ((-2, 0), "CLK"),
                ((-2, 1), "K"),
                ((2, -1), "Q"),
                ((2, 1), "!Q"),
            ],
            Kind::Timer555 => vec![
                ((-3, -1), "DIS"),
                ((-3, 0), "THR"),
                ((-3, 1), "TRIG"),
                ((0, -2), "VCC"),
                ((0, 2), "GND"),
                ((3, 0), "OUT"),
            ],
            Kind::Counter => vec![
                ((-2, -1), "CLK"),
                ((-2, 1), "RST"),
                ((2, -1), "Q0"),
                ((2, 0), "Q1"),
                ((2, 1), "Q2"),
                ((2, 2), "Q3"),
            ],
            Kind::Adc | Kind::Dac => vec![
                ((-2, -1), "IN0"),
                ((-2, 1), "IN1"),
                ((2, -1), "Q0"),
                ((2, 0), "Q1"),
                ((2, 1), "Q2"),
            ],
            Kind::Bcd7Seg => vec![
                ((-2, -2), "D0"),
                ((-2, -1), "D1"),
                ((-2, 1), "D2"),
                ((-2, 2), "D3"),
            ],
            Kind::Accelerometer => vec![
                ((2, -1), "X"),
                ((2, 0), "Y"),
                ((2, 1), "Z"),
            ],
        }
    }

    pub fn terminals_grid(&self) -> Vec<((i32, i32), &'static str)> {
        self.local_terminals()
            .into_iter()
            .map(|((dx, dy), lbl)| {
                let mx = if self.mirrored { -dx } else { dx };
                let (rx, ry) = rotate_grid(mx, dy, self.rotation);
                ((self.gx + rx, self.gy + ry), lbl)
            })
            .collect()
    }

    pub fn dial_value(&self) -> f64 {
        match self.kind {
            Kind::Potentiometer => self.position,
            Kind::SignalSource | Kind::LogicClock => self.frequency,
            Kind::DcMotor => self.motor.nominal_voltage,
            _ => self.value,
        }
    }

    pub fn set_dial_value(&mut self, v: f64) {
        match self.kind {
            Kind::Potentiometer => {
                self.position = v.clamp(0.01, 0.99);
            }
            Kind::SignalSource | Kind::LogicClock => {
                self.frequency = v.clamp(0.01, 1_000_000.0);
            }
            Kind::DcMotor => {
                self.motor.nominal_voltage = v.clamp(0.1, 100.0);
            }
            Kind::Resistor | Kind::Lamp => {
                self.value = v.clamp(0.1, 1e9);
            }
            Kind::Capacitor => {
                self.value = v.clamp(1e-12, 10.0);
            }
            Kind::Inductor => {
                self.value = v.clamp(1e-9, 10000.0);
            }
            Kind::Accelerometer => {
                self.value = v.clamp(-2.0, 2.0);
            }
            _ => {
                self.value = v.clamp(-1000.0, 1000.0);
            }
        }
    }
}

pub fn rotate_grid(dx: i32, dy: i32, rot: u8) -> (i32, i32) {
    match rot % 4 {
        0 => (dx, dy),
        1 => (-dy, dx),
        2 => (-dx, -dy),
        _ => (dy, -dx),
    }
}

pub fn grid_to_screen(gx: i32, gy: i32, origin: Pos2, zoom: f32) -> Pos2 {
    Pos2::new(
        origin.x + (gx as f32) * GRID * zoom,
        origin.y + (gy as f32) * GRID * zoom,
    )
}

pub fn screen_to_grid(pos: Pos2, origin: Pos2, zoom: f32) -> (i32, i32) {
    let gx = ((pos.x - origin.x) / (GRID * zoom)).round() as i32;
    let gy = ((pos.y - origin.y) / (GRID * zoom)).round() as i32;
    (gx, gy)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Wire {
    pub a: (i32, i32),
    pub b: (i32, i32),
}

impl Wire {
    pub fn new(a: (i32, i32), b: (i32, i32)) -> Self {
        Self { a, b }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SimSettings {
    pub sim_bandwidth_hz: f64,
    pub auto_sim_bandwidth: bool,
    pub voltage_color: bool,
    pub current_dots: CurrentDotsMode,
    pub theme: Theme,
    pub use_iec_symbols: bool,
    pub width: i32,
    pub height: i32,
    pub autowire: bool,
}

impl Default for SimSettings {
    fn default() -> Self {
        Self {
            sim_bandwidth_hz: 256.0,
            auto_sim_bandwidth: true,
            voltage_color: true,
            current_dots: CurrentDotsMode::ConventionalFlow,
            theme: Theme::White,
            use_iec_symbols: false,
            width: 2048,
            height: 2048,
            autowire: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CircuitDoc {
    pub title: String,
    pub parts: Vec<Part>,
    pub wires: Vec<Wire>,
    pub settings: SimSettings,
    pub next_id: usize,
}

#[derive(Clone, Debug)]
pub struct ScopeTrace {
    pub key: String,
    pub part_id: usize,
    pub channel: String,
    pub unit: String,
    pub color: Color32,
    pub visible: bool,
    pub samples: Vec<(f64, f64)>,
}

impl ScopeTrace {
    pub fn stats(&self) -> TraceStats {
        if self.samples.is_empty() {
            return TraceStats::default();
        }
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let mut sum = 0.0;
        let mut sq_sum = 0.0;
        for &(_, v) in &self.samples {
            if v < min {
                min = v;
            }
            if v > max {
                max = v;
            }
            sum += v;
            sq_sum += v * v;
        }
        let n = self.samples.len() as f64;
        let avg = sum / n;
        let rms = (sq_sum / n).sqrt();
        let val = self.samples.last().map(|s| s.1).unwrap_or(0.0);
        let pp = max - min;

        // Estimate frequency via rising crossings of midpoint
        let mid = 0.5 * (min + max);
        let mut crossings = Vec::new();
        let mut above_count = 0usize;
        if pp > 1e-5 {
            for &(_, v) in &self.samples {
                if v >= mid {
                    above_count += 1;
                }
            }
            for w in self.samples.windows(2) {
                let (t0, v0) = w[0];
                let (t1, v1) = w[1];
                if v0 <= mid && v1 > mid {
                    let frac = (mid - v0) / (v1 - v0).max(1e-12);
                    crossings.push(t0 + frac * (t1 - t0));
                }
            }
        }
        let freq = if crossings.len() >= 2 {
            let total_dt = crossings.last().unwrap() - crossings.first().unwrap();
            let periods = (crossings.len() - 1) as f64;
            if total_dt > 1e-9 {
                periods / total_dt
            } else {
                0.0
            }
        } else {
            0.0
        };
        let duty_cycle = if pp > 1e-5 && !self.samples.is_empty() {
            Some((above_count as f64 / self.samples.len() as f64) * 100.0)
        } else {
            None
        };

        TraceStats {
            rms,
            pp,
            freq,
            val,
            min,
            max,
            avg,
            duty_cycle,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TraceStats {
    pub rms: f64,
    pub pp: f64,
    pub freq: f64,
    pub val: f64,
    pub min: f64,
    pub max: f64,
    pub avg: f64,
    pub duty_cycle: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct MeterReading {
    pub label: String,
    pub value: f64,
    pub unit: String,
    pub plottable: bool,
    pub channel_id: String,
}

#[derive(Clone, Debug, Default)]
pub struct PartLiveState {
    pub terminal_nodes: Vec<usize>,
    pub terminal_voltages: Vec<f64>,
    pub terminal_logic: Vec<LogicLevel>,
    pub vd: f64,
    pub current: f64,
    pub power: f64,
    pub motor_emf: f64,
    pub motor_torque_nm: f64,
    pub motor_rpm: f64,
    pub motor_angle: f32,
    pub led_brightness: f32,
    pub bcd_digit: Option<u8>,
    pub readings: Vec<MeterReading>,
}

#[derive(Clone, Debug, Default)]
pub struct SimSnapshot {
    pub sim_time: f64,
    pub point_voltages: BTreeMap<(i32, i32), f64>,
    pub wire_currents: Vec<f64>, // current from wire.a -> wire.b
    pub part_states: BTreeMap<usize, PartLiveState>,
    pub error: Option<String>,
    pub error_part_id: Option<usize>,
    pub warnings: Vec<String>,
}

pub fn format_si(value: f64, unit: &str) -> String {
    if !value.is_finite() {
        return format!("0{unit}");
    }
    let abs = value.abs();
    if abs == 0.0 {
        return format!("0{unit}");
    }
    let (scaled, prefix) = if abs >= 1e9 {
        (value / 1e9, "G")
    } else if abs >= 1e6 {
        (value / 1e6, "M")
    } else if abs >= 1e3 {
        (value / 1e3, "k")
    } else if abs >= 1.0 {
        (value, "")
    } else if abs >= 1e-3 {
        (value * 1e3, "m")
    } else if abs >= 1e-6 {
        (value * 1e6, "u")
    } else if abs >= 1e-9 {
        (value * 1e9, "n")
    } else if abs >= 1e-12 {
        (value * 1e12, "p")
    } else {
        (value * 1e15, "f")
    };

    let rounded_int = scaled.round();
    let num = if (scaled - rounded_int).abs() < 1e-4 && rounded_int.abs() >= 1.0 {
        format!("{}", rounded_int as i64)
    } else if scaled.abs() >= 100.0 {
        format!("{scaled:.1}")
    } else if scaled.abs() >= 10.0 {
        format!("{scaled:.2}")
    } else {
        format!("{scaled:.3}")
    };
    let trimmed = if num.contains('.') {
        num.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        num
    };
    format!("{trimmed}{prefix}{unit}")
}

pub fn format_meter(value: f64, unit: &str) -> String {
    if !value.is_finite() {
        return format!("0.000{unit}");
    }
    let abs = value.abs();
    if abs < 1e-12 {
        return format!("0.000{unit}");
    }
    let (scaled, prefix) = if abs >= 1e6 {
        (value / 1e6, "M")
    } else if abs >= 1e3 {
        (value / 1e3, "k")
    } else if abs >= 1.0 {
        (value, "")
    } else if abs >= 1e-3 {
        (value * 1e3, "m")
    } else if abs >= 1e-6 {
        (value * 1e6, "u")
    } else if abs >= 1e-9 {
        (value * 1e9, "n")
    } else {
        (value * 1e12, "p")
    };
    format!("{scaled:.3}{prefix}{unit}")
}

pub fn parse_si(input: &str) -> Option<f64> {
    let cleaned = input
        .trim()
        .replace("Ω", "")
        .replace("ohm", "")
        .replace("Hz", "")
        .replace("hz", "")
        .replace('F', "")
        .replace('H', "")
        .replace('V', "")
        .replace('A', "");
    let s = cleaned.trim();
    if s.is_empty() {
        return None;
    }
    let bytes = s.as_bytes();
    let mut split = bytes.len();
    for i in (0..bytes.len()).rev() {
        let c = bytes[i];
        if c.is_ascii_digit() || c == b'.' {
            split = i + 1;
            break;
        }
    }
    let num_str = &s[..split];
    let suffix = s[split..].trim();
    let base: f64 = num_str.parse().ok()?;
    let mult = match suffix {
        "" => 1.0,
        "f" => 1e-15,
        "p" => 1e-12,
        "n" => 1e-9,
        "u" | "µ" => 1e-6,
        "m" => 1e-3,
        "k" | "K" => 1e3,
        "M" => 1e6,
        "g" | "G" => 1e9,
        _ => return None,
    };
    Some(base * mult)
}

pub fn voltage_color(v: f64, theme: Theme, enabled: bool) -> Color32 {
    if !enabled {
        return theme.neutral_wire();
    }
    let neutral = theme.neutral_wire();
    let pos = Color32::from_rgb(28, 224, 38);
    let neg = Color32::from_rgb(235, 68, 68);
    let mag = (v.abs() / 4.0).clamp(0.0, 1.0) as f32;
    if v.abs() < 0.05 {
        neutral
    } else if v > 0.0 {
        lerp_color(neutral, pos, 0.25 + 0.75 * mag)
    } else {
        lerp_color(neutral, neg, 0.25 + 0.75 * mag)
    }
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgb(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8,
    )
}

pub fn split_mantissa_decade(value: f64) -> (f64, i32) {
    let v = value.abs().max(1e-15);
    let exp = v.log10().floor() as i32;
    let mantissa = v / 10.0_f64.powi(exp);
    (mantissa.clamp(1.0, 9.9999), exp)
}

pub const SCOPE_PALETTE: [Color32; 6] = [
    Color32::from_rgb(225, 88, 72),   // Coral / Red (pic 1, 3)
    Color32::from_rgb(92, 138, 224),  // Blue (pic 1, 3)
    Color32::from_rgb(90, 212, 72),   // Green (pic 7)
    Color32::from_rgb(168, 108, 232), // Purple (pic 7)
    Color32::from_rgb(236, 200, 56),  // Yellow
    Color32::from_rgb(76, 208, 216),  // Cyan
];

pub fn point_to_segment_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq < 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    p.distance(proj)
}
