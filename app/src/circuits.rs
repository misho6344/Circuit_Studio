use crate::model::{CircuitDoc, Kind, MotorParams, Part, SimSettings, Waveform, Wire};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleId {
    DcMotor,
    OpAmp,
    RlcResonator,
    Timer555,
    ShortLoopError,
    DigitalCounter,
}

impl SampleId {
    pub const ALL: [(SampleId, &'static str); 6] = [
        (SampleId::DcMotor, "DC Motor & Potentiometer"),
        (SampleId::OpAmp, "Op-Amp Amplifier"),
        (SampleId::RlcResonator, "RLC Resonator"),
        (SampleId::Timer555, "555 Timer Blinker"),
        (SampleId::DigitalCounter, "Digital Counter & 7-Seg"),
        (SampleId::ShortLoopError, "Wire Loop Error Demo"),
    ];
}

pub fn make_sample(id: SampleId, theme_keep: Option<crate::model::Theme>) -> CircuitDoc {
    let mut doc = match id {
        SampleId::DcMotor => sample_dc_motor(),
        SampleId::OpAmp => sample_opamp_amplifier(),
        SampleId::RlcResonator => sample_rlc_resonator(),
        SampleId::Timer555 => sample_555_blinker(),
        SampleId::DigitalCounter => sample_digital_counter(),
        SampleId::ShortLoopError => sample_shorted_loop(),
    };
    if let Some(t) = theme_keep {
        doc.settings.theme = t;
    }
    doc
}

pub fn empty_circuit(theme: crate::model::Theme) -> CircuitDoc {
    let mut settings = SimSettings::default();
    settings.theme = theme;
    CircuitDoc {
        title: "Untitled".into(),
        parts: vec![],
        wires: vec![],
        settings,
        next_id: 1,
    }
}

pub fn sample_dc_motor() -> CircuitDoc {
    let mut sig = Part::new(1, Kind::SignalSource, -4, 0);
    sig.name = "S1".into();
    sig.waveform = Waveform::Square;
    sig.frequency = 0.25; // 250mHz
    sig.value = 3.6;
    sig.offset = 3.6; // 0..7.2V square wave

    let mut pot = Part::new(2, Kind::Potentiometer, 1, -3);
    pot.name = "POT1".into();
    pot.value = 100.0;
    pot.position = 0.25; // 250m

    let mut motor = Part::new(3, Kind::DcMotor, 5, 1);
    motor.name = "DC Motor".into();
    motor.motor = MotorParams::default();

    let mut gnd = Part::new(4, Kind::Ground, -4, 6);
    gnd.name = "GND1".into();

    // Terminals:
    // sig: ( -4, -2 ) and ( -4, 2 )
    // pot: top ( 1, -5 ), bot ( 1, -1 ), wiper ( 3, -3 )
    // motor: top ( 5, -1 ), bot ( 5, 3 )
    // gnd: ( -4, 5 )
    let wires = vec![
        Wire::new((-4, -2), (-4, -6)),
        Wire::new((-4, -6), (1, -6)),
        Wire::new((1, -6), (1, -5)),
        Wire::new((3, -3), (5, -3)),
        Wire::new((5, -3), (5, -1)),
        Wire::new((1, -1), (1, 4)),
        Wire::new((-4, 2), (-4, 4)),
        Wire::new((-4, 4), (1, 4)),
        Wire::new((1, 4), (5, 4)),
        Wire::new((5, 3), (5, 4)),
        Wire::new((-4, 4), (-4, 5)),
    ];

    CircuitDoc {
        title: "DC Motor".into(),
        parts: vec![sig, pot, motor, gnd],
        wires,
        settings: SimSettings::default(),
        next_id: 5,
    }
}

pub fn sample_opamp_amplifier() -> CircuitDoc {
    let mut sig = Part::new(1, Kind::SignalSource, -7, 0);
    sig.waveform = Waveform::Sine;
    sig.frequency = 0.5; // 500mHz
    sig.value = 2.0;

    let mut r_in = Part::new(2, Kind::Resistor, -4, -4);
    r_in.value = 1000.0;

    let op = Part::new(3, Kind::OpAmp, 1, -3);

    let mut r_fb = Part::new(4, Kind::Resistor, 1, 2);
    r_fb.value = 1000.0;

    let mut r_gnd = Part::new(5, Kind::Resistor, -4, 4);
    r_gnd.rotation = 1; // vertical
    r_gnd.value = 1000.0;

    let mut r_load = Part::new(6, Kind::Resistor, 6, 0);
    r_load.rotation = 1; // vertical
    r_load.value = 1000.0;

    let g1 = Part::new(7, Kind::Ground, -7, 4);
    let g2 = Part::new(8, Kind::Ground, -4, 8);
    let g3 = Part::new(9, Kind::Ground, 6, 4);

    // Terminals:
    // sig: (-7, -2), (-7, 2)
    // r_in: (-6, -4), (-2, -4)
    // op: +(-2, -4), -(-2, -2), out(4, -3)
    // r_fb: (-1, 2), (3, 2)
    // r_gnd (rot 1): ( -4, 2 ), ( -4, 6 )
    // r_load (rot 1): ( 6, -2 ), ( 6, 2 )
    // g1: (-7, 3), g2: (-4, 7), g3: (6, 3)
    let wires = vec![
        Wire::new((-7, -2), (-7, -4)),
        Wire::new((-7, -4), (-6, -4)),
        Wire::new((-7, 2), (-7, 3)),
        Wire::new((-2, -2), (-4, -2)),
        Wire::new((-4, -2), (-4, 2)),
        Wire::new((-4, 2), (-1, 2)),
        Wire::new((3, 2), (5, 2)),
        Wire::new((5, 2), (5, -3)),
        Wire::new((4, -3), (6, -3)),
        Wire::new((6, -3), (6, -2)),
        Wire::new((-4, 6), (-4, 7)),
        Wire::new((6, 2), (6, 3)),
    ];

    let mut settings = SimSettings::default();
    settings.theme = crate::model::Theme::Black;
    CircuitDoc {
        title: "Amplifier".into(),
        parts: vec![sig, r_in, op, r_fb, r_gnd, r_load, g1, g2, g3],
        wires,
        settings,
        next_id: 10,
    }
}

pub fn sample_rlc_resonator() -> CircuitDoc {
    let mut sig = Part::new(1, Kind::SignalSource, -4, 0);
    sig.waveform = Waveform::Square;
    sig.frequency = 1.0; // 1Hz
    sig.value = 5.0;

    let mut r = Part::new(2, Kind::Resistor, 2, -4);
    r.rotation = 1; // vertical: (2,-6) to (2,-2)
    r.value = 1000.0;

    let mut l = Part::new(3, Kind::Inductor, 2, 0);
    l.rotation = 1; // vertical: (2,-2) to (2,2)
    l.value = 100.0;

    let mut c = Part::new(4, Kind::Capacitor, 2, 4);
    c.rotation = 1; // vertical: (2,2) to (2,6)
    c.value = 100e-6;

    let wires = vec![
        Wire::new((-4, -2), (-4, -6)),
        Wire::new((-4, -6), (2, -6)),
        Wire::new((-4, 2), (-4, 6)),
        Wire::new((-4, 6), (2, 6)),
    ];

    let mut settings = SimSettings::default();
    settings.theme = crate::model::Theme::Cream;
    CircuitDoc {
        title: "RLC Resonator".into(),
        parts: vec![sig, r, l, c],
        wires,
        settings,
        next_id: 5,
    }
}

pub fn sample_555_blinker() -> CircuitDoc {
    let mut rail = Part::new(1, Kind::DcRail, 0, -5);
    rail.rotation = 2; // pin pointing down to (0, -6)? wait: local (0, 1), rot 2 -> (0, -1) up, rot 0 -> (0, 1) down!
    rail.rotation = 0;
    rail.value = 5.0;

    let t555 = Part::new(2, Kind::Timer555, 0, 0);
    // terminals: DIS(-3,-1), THR(-3,0), TRIG(-3,1), VCC(0,-2), GND(0,2), OUT(3,0)

    let mut ra = Part::new(3, Kind::Resistor, -6, -3);
    ra.rotation = 1; // (-6,-5) to (-6,-1)
    ra.value = 4700.0;

    let mut rb = Part::new(4, Kind::Resistor, -6, 1);
    rb.rotation = 1; // (-6,-1) to (-6,3)
    rb.value = 10_000.0;

    let mut cap = Part::new(5, Kind::Capacitor, -6, 5);
    cap.rotation = 1; // (-6,3) to (-6,7)
    cap.value = 47e-6;

    let mut r_led = Part::new(6, Kind::Resistor, 5, 0);
    r_led.value = 220.0; // (3,0) to (7,0)

    let mut led = Part::new(7, Kind::Led, 7, 3);
    led.rotation = 1; // (7,1) to (7,5)

    let g1 = Part::new(8, Kind::Ground, 0, 4);
    let g2 = Part::new(9, Kind::Ground, -6, 8);
    let g3 = Part::new(10, Kind::Ground, 7, 6);

    let wires = vec![
        Wire::new((0, -4), (0, -2)),
        Wire::new((0, -4), (-6, -4)),
        Wire::new((-6, -4), (-6, -5)),
        Wire::new((-6, -1), (-3, -1)),
        Wire::new((-6, 3), (-3, 0)),
        Wire::new((-3, 0), (-3, 1)),
        Wire::new((0, 2), (0, 3)),
        Wire::new((7, 0), (7, 1)),
    ];

    CircuitDoc {
        title: "555 Timer Blinker".into(),
        parts: vec![rail, t555, ra, rb, cap, r_led, led, g1, g2, g3],
        wires,
        settings: SimSettings::default(),
        next_id: 11,
    }
}

pub fn sample_digital_counter() -> CircuitDoc {
    let mut clk = Part::new(1, Kind::SignalSource, -7, -1);
    clk.waveform = Waveform::Square;
    clk.frequency = 1.0;
    clk.value = 2.5;
    clk.offset = 2.5;

    let cnt = Part::new(2, Kind::Counter, -1, 0);
    // cnt inputs: (-3,-1), (-3,1); outputs: (1,-1), (1,0), (1,1)

    let disp = Part::new(3, Kind::Bcd7Seg, 5, 0);
    // disp inputs: (3,-2), (3,-1), (3,1), (3,2)

    let g1 = Part::new(4, Kind::Ground, -7, 3);

    let wires = vec![
        Wire::new((-7, -3), (-3, -3)),
        Wire::new((-3, -3), (-3, -1)),
        Wire::new((-7, 1), (-7, 2)),
        Wire::new((1, -1), (3, -1)),
        Wire::new((1, 0), (2, 0)),
        Wire::new((2, 0), (2, -2)),
        Wire::new((2, -2), (3, -2)),
        Wire::new((1, 1), (3, 1)),
    ];

    CircuitDoc {
        title: "Digital Counter".into(),
        parts: vec![clk, cnt, disp, g1],
        wires,
        settings: SimSettings::default(),
        next_id: 5,
    }
}

pub fn sample_shorted_loop() -> CircuitDoc {
    let mut v = Part::new(1, Kind::VoltageSource, -5, 0);
    v.value = 5.0;

    let mut r1 = Part::new(2, Kind::Resistor, 1, 0);
    r1.rotation = 1;
    r1.value = 1000.0;

    let mut r2 = Part::new(3, Kind::Resistor, 4, 0);
    r2.rotation = 1;
    r2.value = 1000.0;

    let g = Part::new(4, Kind::Ground, -5, 5);

    let wires = vec![
        Wire::new((-5, -2), (-5, -4)),
        Wire::new((-5, -4), (6, -4)),
        Wire::new((6, -4), (6, 3)),
        Wire::new((6, 3), (-5, 3)),
        Wire::new((-5, 2), (-5, 3)),
        Wire::new((-5, 3), (-5, 4)),
        Wire::new((1, -2), (1, -4)),
        Wire::new((1, 2), (1, 3)),
        Wire::new((4, -2), (4, -4)),
        Wire::new((4, 2), (4, 3)),
    ];

    CircuitDoc {
        title: "Shorted Loop".into(),
        parts: vec![v, r1, r2, g],
        wires,
        settings: SimSettings::default(),
        next_id: 5,
    }
}

pub fn export_spice_netlist(doc: &CircuitDoc) -> String {
    let mut out = format!("* iCircuit Clone SPICE Netlist - {}\n", doc.title);
    for p in &doc.parts {
        let name = p.display_name().replace(' ', "_");
        let terms = p.terminals_grid();
        let node_str: Vec<String> = terms
            .iter()
            .map(|((x, y), _)| format!("N_{}_{}", x, y))
            .collect();
        match p.kind {
            Kind::Ground => {}
            Kind::Resistor => {
                out.push_str(&format!("{name} {} {} {}\n", node_str[0], node_str[1], p.value));
            }
            Kind::Capacitor => {
                out.push_str(&format!("{name} {} {} {}\n", node_str[0], node_str[1], p.value));
            }
            Kind::Inductor => {
                out.push_str(&format!("{name} {} {} {}\n", node_str[0], node_str[1], p.value));
            }
            Kind::VoltageSource => {
                out.push_str(&format!("{name} {} {} DC {}\n", node_str[0], node_str[1], p.value));
            }
            Kind::SignalSource => {
                out.push_str(&format!(
                    "{name} {} {} SIN({} {} {})\n",
                    node_str[0], node_str[1], p.offset, p.value, p.frequency
                ));
            }
            Kind::CurrentSource => {
                out.push_str(&format!("{name} {} {} DC {}\n", node_str[0], node_str[1], p.value));
            }
            _ => {
                out.push_str(&format!("* {name} ({}) {}\n", p.kind.title(), node_str.join(" ")));
            }
        }
    }
    out.push_str(".tran 1ms 1s\n.end\n");
    out
}
