use crate::model::{
    CircuitDoc, Kind, MeterReading, Part, PartLiveState, SimSnapshot, Waveform, Wire,
};
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Debug, Default)]
struct PartInternalState {
    cap_v: f64,
    ind_i: f64,
    motor_omega: f64,
    motor_i: f64,
    motor_angle: f32,
    diode_on: bool,
    zener_rev: bool,
    transistor_on: f64, // 0..1 conduction
    ff_q: bool,
    prev_clk: bool,
    t555_q: bool,
    counter_val: u8,
}

#[derive(Default)]
pub struct SimEngine {
    pub sim_time: f64,
    states: HashMap<usize, PartInternalState>,
}

impl SimEngine {
    pub fn reset(&mut self) {
        self.sim_time = 0.0;
        self.states.clear();
    }

    pub fn step(&mut self, doc: &CircuitDoc, frame_dt: f64) -> SimSnapshot {
        let mut snap = SimSnapshot::default();
        if doc.parts.is_empty() {
            snap.sim_time = self.sim_time;
            return snap;
        }

        // 1. Build geometric grid netlist (including T-junctions on orthogonal wires)
        let net_build = build_nets(&doc.parts, &doc.wires);
        let num_nets = net_build.num_nets;

        // 2. Check for zero-resistance voltage loops ("Wire loop with no resistance!")
        if let Some((err_msg, part_id)) = detect_voltage_loop(&doc.parts, &net_build) {
            snap.sim_time = self.sim_time;
            snap.error = Some(err_msg);
            snap.error_part_id = Some(part_id);
            for p in &doc.parts {
                let mut st = PartLiveState::default();
                for (pt, _) in p.terminals_grid() {
                    let net = net_build.net_of_point(pt);
                    st.terminal_nodes.push(net);
                    st.terminal_voltages.push(0.0);
                }
                snap.part_states.insert(p.id, st);
            }
            return snap;
        }

        // 3. Determine simulation sub-step size
        let max_freq = doc
            .parts
            .iter()
            .filter(|p| p.kind == Kind::SignalSource)
            .map(|p| p.frequency.abs())
            .fold(0.5_f64, f64::max);

        let bw = if doc.settings.auto_sim_bandwidth {
            (max_freq * 64.0).clamp(128.0, 4096.0)
        } else {
            doc.settings.sim_bandwidth_hz.clamp(16.0, 20000.0)
        };

        let clamped_frame_dt = frame_dt.clamp(1.0 / 240.0, 0.05);
        let substeps = ((clamped_frame_dt * bw).ceil() as usize).clamp(1, 32);
        let dt = clamped_frame_dt / (substeps as f64);

        let mut last_node_v = vec![0.0; num_nets];
        let mut last_part_currents: HashMap<usize, Vec<f64>> = HashMap::new();

        for _ in 0..substeps {
            self.sim_time += dt;
            let (node_v, part_currents) =
                self.solve_substep(doc, &net_build, dt, self.sim_time);
            last_node_v = node_v;
            last_part_currents = part_currents;
        }

        snap.sim_time = self.sim_time;
        for (pt, &net) in &net_build.point_to_net {
            let v = last_node_v.get(net).copied().unwrap_or(0.0);
            snap.point_voltages.insert(*pt, v);
        }

        // 4. Populate live part states & meter readings
        for p in &doc.parts {
            let terms = p.terminals_grid();
            let mut st = PartLiveState::default();
            for (pt, _) in &terms {
                let net = net_build.net_of_point(*pt);
                let v = last_node_v.get(net).copied().unwrap_or(0.0);
                st.terminal_nodes.push(net);
                st.terminal_voltages.push(v);
            }

            let v0 = st.terminal_voltages.first().copied().unwrap_or(0.0);
            let v1 = st.terminal_voltages.get(1).copied().unwrap_or(0.0);
            let vd = v0 - v1;
            let p_currents = last_part_currents
                .get(&p.id)
                .cloned()
                .unwrap_or_else(|| vec![0.0; terms.len()]);
            let i_main = p_currents.first().copied().unwrap_or(0.0);
            st.vd = vd;
            st.current = i_main;
            st.power = (vd * i_main).abs();

            let ist = self.states.entry(p.id).or_default();

            match p.kind {
                Kind::DcMotor => {
                    let r = p.motor.resistance();
                    let kemf = p.motor.kemf();
                    let emf = kemf * ist.motor_omega;
                    let i_m = ist.motor_i;
                    let torque_nm = kemf * i_m;
                    let rpm = ist.motor_omega * 60.0 / (2.0 * std::f64::consts::PI);
                    let power_w = (vd * i_m).abs();
                    st.current = i_m;
                    st.power = power_w;
                    st.motor_emf = emf;
                    st.motor_torque_nm = torque_nm;
                    st.motor_rpm = rpm;
                    st.motor_angle = ist.motor_angle;

                    st.readings = vec![
                        MeterReading {
                            label: "Kemf".into(),
                            value: kemf,
                            unit: "".into(),
                            plottable: false,
                            channel_id: String::new(),
                        },
                        MeterReading {
                            label: "R".into(),
                            value: r,
                            unit: "Ω".into(),
                            plottable: false,
                            channel_id: String::new(),
                        },
                        MeterReading {
                            label: "Vd".into(),
                            value: vd,
                            unit: "V".into(),
                            plottable: true,
                            channel_id: "Vd".into(),
                        },
                        MeterReading {
                            label: "EMF".into(),
                            value: emf,
                            unit: "V".into(),
                            plottable: true,
                            channel_id: "EMF".into(),
                        },
                        MeterReading {
                            label: "I".into(),
                            value: i_m,
                            unit: "A".into(),
                            plottable: true,
                            channel_id: "I".into(),
                        },
                        MeterReading {
                            label: "Torque".into(),
                            value: torque_nm,
                            unit: "Nm".into(),
                            plottable: true,
                            channel_id: "Torque".into(),
                        },
                        MeterReading {
                            label: "Speed".into(),
                            value: rpm,
                            unit: "RPM".into(),
                            plottable: true,
                            channel_id: "Speed".into(),
                        },
                        MeterReading {
                            label: "P".into(),
                            value: power_w,
                            unit: "W".into(),
                            plottable: true,
                            channel_id: "P".into(),
                        },
                    ];
                }
                Kind::Led => {
                    let bright = ((i_main.abs() - 0.0005) / 0.015).clamp(0.0, 1.0) as f32;
                    st.led_brightness = bright;
                    st.readings = standard_two_pin_readings(vd, i_main, st.power);
                }
                Kind::Lamp => {
                    st.led_brightness = (st.power / 1.0).clamp(0.0, 1.0) as f32;
                    st.readings = standard_two_pin_readings(vd, i_main, st.power);
                }
                Kind::Bcd7Seg => {
                    let mut val = 0u8;
                    for (bit, &v) in st.terminal_voltages.iter().enumerate() {
                        if v >= 2.5 {
                            val |= 1 << bit;
                        }
                    }
                    st.bcd_digit = Some(val);
                    st.readings = vec![MeterReading {
                        label: "Digit".into(),
                        value: val as f64,
                        unit: "".into(),
                        plottable: false,
                        channel_id: String::new(),
                    }];
                }
                Kind::Ground | Kind::TextLabel => {}
                Kind::OpAmp => {
                    let vout = st.terminal_voltages.get(2).copied().unwrap_or(0.0);
                    st.vd = vout;
                    st.readings = vec![
                        MeterReading {
                            label: "V+".into(),
                            value: v0,
                            unit: "V".into(),
                            plottable: true,
                            channel_id: "V+".into(),
                        },
                        MeterReading {
                            label: "V-".into(),
                            value: v1,
                            unit: "V".into(),
                            plottable: true,
                            channel_id: "V-".into(),
                        },
                        MeterReading {
                            label: "Vout".into(),
                            value: vout,
                            unit: "V".into(),
                            plottable: true,
                            channel_id: "Vd".into(),
                        },
                    ];
                }
                _ => {
                    st.readings = standard_two_pin_readings(vd, i_main, st.power);
                }
            }

            snap.part_states.insert(p.id, st);
        }

        // 5. Solve wire segment currents per net using KCL nodal injections on split wire mesh
        snap.wire_currents = compute_wire_currents(
            &doc.parts,
            &doc.wires,
            &net_build,
            &last_part_currents,
        );

        snap
    }

    fn solve_substep(
        &mut self,
        doc: &CircuitDoc,
        net_build: &NetBuild,
        dt: f64,
        t: f64,
    ) -> (Vec<f64>, HashMap<usize, Vec<f64>>) {
        let num_nets = net_build.num_nets;

        // Collect parts that add an MNA voltage-source auxiliary row
        let mut aux_parts: Vec<(usize, usize)> = Vec::new(); // (part_idx, aux_var_idx)
        let mut part_to_aux: HashMap<usize, usize> = HashMap::new();
        for (idx, p) in doc.parts.iter().enumerate() {
            if matches!(
                p.kind,
                Kind::VoltageSource | Kind::SignalSource | Kind::DcRail | Kind::DependentVoltage
            ) {
                let aux = num_nets + aux_parts.len();
                aux_parts.push((idx, aux));
                part_to_aux.insert(p.id, aux);
            }
        }

        let total_vars = num_nets + aux_parts.len();
        if total_vars == 0 {
            return (Vec::new(), HashMap::new());
        }

        // Run up to 4 Newton iterations for diodes/transistors
        let has_nonlinear = doc.parts.iter().any(|p| {
            matches!(
                p.kind,
                Kind::Diode
                    | Kind::ZenerDiode
                    | Kind::Led
                    | Kind::BjtNpn
                    | Kind::BjtPnp
                    | Kind::Nmos
                    | Kind::Pmos
            )
        });
        let nr_iters = if has_nonlinear { 4 } else { 1 };
        let mut sol = vec![0.0; total_vars];

        for _iter in 0..nr_iters {
            let mut mat = vec![vec![0.0; total_vars]; total_vars];
            let mut rhs = vec![0.0; total_vars];

            // Ground constraint: net 0 == 0 V
            mat[0][0] = 1.0;
            rhs[0] = 0.0;

            // Gmin on non-ground nets to prevent floating-island singularities
            for n in 1..num_nets {
                mat[n][n] += 1e-9;
            }

            for p in &doc.parts {
                let terms = p.terminals_grid();
                let nets: Vec<usize> = terms
                    .iter()
                    .map(|(pt, _)| net_build.net_of_point(*pt))
                    .collect();
                let ist = self.states.entry(p.id).or_default();

                match p.kind {
                    Kind::Ground | Kind::TextLabel => {}
                    Kind::Resistor | Kind::Lamp => {
                        if nets.len() >= 2 {
                            let r = p.value.max(0.01);
                            stamp_conductance(&mut mat, nets[0], nets[1], 1.0 / r);
                        }
                    }
                    Kind::Potentiometer => {
                        if nets.len() >= 3 {
                            let total_r = p.value.max(0.1);
                            let pos = p.position.clamp(0.01, 0.99);
                            let r1 = (1.0 - pos) * total_r;
                            let r2 = pos * total_r;
                            stamp_conductance(&mut mat, nets[0], nets[2], 1.0 / r1.max(0.01));
                            stamp_conductance(&mut mat, nets[2], nets[1], 1.0 / r2.max(0.01));
                        }
                    }
                    Kind::Capacitor => {
                        if nets.len() >= 2 {
                            let c = p.value.max(1e-12);
                            let g = c / dt;
                            let ieq = g * ist.cap_v;
                            stamp_conductance(&mut mat, nets[0], nets[1], g);
                            stamp_current(&mut rhs, nets[0], nets[1], -ieq);
                        }
                    }
                    Kind::Inductor => {
                        if nets.len() >= 2 {
                            let l = p.value.max(1e-9);
                            let r_esr = 0.02;
                            let g = dt / (l + r_esr * dt);
                            stamp_conductance(&mut mat, nets[0], nets[1], g);
                            stamp_current(&mut rhs, nets[0], nets[1], ist.ind_i);
                        }
                    }
                    Kind::Switch => {
                        if nets.len() >= 2 {
                            let g = if p.switch_on { 20.0 } else { 1e-8 };
                            stamp_conductance(&mut mat, nets[0], nets[1], g);
                        }
                    }
                    Kind::SpdtSwitch => {
                        if nets.len() >= 3 {
                            let (on_net, off_net) = if p.switch_on {
                                (nets[2], nets[1])
                            } else {
                                (nets[1], nets[2])
                            };
                            stamp_conductance(&mut mat, nets[0], on_net, 20.0);
                            stamp_conductance(&mut mat, nets[0], off_net, 1e-8);
                        }
                    }
                    Kind::CurrentSource => {
                        if nets.len() >= 2 {
                            stamp_current(&mut rhs, nets[1], nets[0], p.value);
                        }
                    }
                    Kind::VoltageSource => {
                        if nets.len() >= 2 {
                            let aux = part_to_aux[&p.id];
                            stamp_voltage_source(&mut mat, &mut rhs, nets[0], nets[1], aux, p.value);
                        }
                    }
                    Kind::DcRail => {
                        if !nets.is_empty() {
                            let aux = part_to_aux[&p.id];
                            stamp_voltage_source(&mut mat, &mut rhs, nets[0], 0, aux, p.value);
                        }
                    }
                    Kind::SignalSource => {
                        if nets.len() >= 2 {
                            let aux = part_to_aux[&p.id];
                            let v = eval_signal_source(p, t);
                            stamp_voltage_source(&mut mat, &mut rhs, nets[0], nets[1], aux, v);
                        }
                    }
                    Kind::DependentVoltage => {
                        if nets.len() >= 4 {
                            let aux = part_to_aux[&p.id];
                            let in_p = nets[0];
                            let in_m = nets[1];
                            let out_p = nets[2];
                            let out_m = nets[3];
                            if out_p != 0 {
                                mat[out_p][aux] += 1.0;
                                mat[aux][out_p] += 1.0;
                            }
                            if out_m != 0 {
                                mat[out_m][aux] -= 1.0;
                                mat[aux][out_m] -= 1.0;
                            }
                            if in_p != 0 {
                                mat[aux][in_p] -= p.value;
                            }
                            if in_m != 0 {
                                mat[aux][in_m] += p.value;
                            }
                        }
                    }
                    Kind::OpAmp => {
                        if nets.len() >= 3 {
                            // High-gain differential amplifier with rail clamping via Norton driver
                            let vp = sol.get(nets[0]).copied().unwrap_or(0.0);
                            let vm = sol.get(nets[1]).copied().unwrap_or(0.0);
                            let gain = p.value.clamp(100.0, 1e6);
                            let r_out = 2.0;
                            let g_out = 1.0 / r_out;
                            let raw_v = gain * (vp - vm);
                            if raw_v.abs() <= 15.0 {
                                // Linear regime: stamp VCVS directly as Norton: Iout = g_out * gain * (Vp - Vm)
                                stamp_conductance(&mut mat, nets[2], 0, g_out);
                                if nets[2] != 0 {
                                    if nets[0] != 0 {
                                        mat[nets[2]][nets[0]] -= g_out * gain;
                                    }
                                    if nets[1] != 0 {
                                        mat[nets[2]][nets[1]] += g_out * gain;
                                    }
                                }
                            } else {
                                let v_sat = raw_v.clamp(-15.0, 15.0);
                                stamp_conductance(&mut mat, nets[2], 0, g_out);
                                stamp_current(&mut rhs, 0, nets[2], v_sat * g_out);
                            }
                            // Input bias resistance (10 MOhm)
                            stamp_conductance(&mut mat, nets[0], nets[1], 1e-7);
                        }
                    }
                    Kind::DcMotor => {
                        if nets.len() >= 2 {
                            let r = p.motor.resistance();
                            let l = p.motor.inductance_h.max(1e-6);
                            let kemf = p.motor.kemf();
                            let r_eff = r + l / dt;
                            let g = 1.0 / r_eff;
                            let v_oc = kemf * ist.motor_omega - (l / dt) * ist.motor_i;
                            stamp_conductance(&mut mat, nets[0], nets[1], g);
                            stamp_current(&mut rhs, 0, nets[0], v_oc * g);
                            stamp_current(&mut rhs, nets[1], 0, v_oc * g);
                        }
                    }
                    Kind::Diode | Kind::Led => {
                        if nets.len() >= 2 {
                            let vf = if p.kind == Kind::Led {
                                p.value.clamp(1.2, 3.6)
                            } else {
                                p.value.clamp(0.3, 1.2)
                            };
                            let g = if ist.diode_on { 0.5 } else { 1e-7 };
                            stamp_conductance(&mut mat, nets[0], nets[1], g);
                            if ist.diode_on {
                                stamp_current(&mut rhs, nets[0], nets[1], -vf * g);
                            }
                        }
                    }
                    Kind::ZenerDiode => {
                        if nets.len() >= 2 {
                            let vf = 0.7;
                            let vz = p.value.abs().max(1.8);
                            if ist.diode_on {
                                let g = 0.5;
                                stamp_conductance(&mut mat, nets[0], nets[1], g);
                                stamp_current(&mut rhs, nets[0], nets[1], -vf * g);
                            } else if ist.zener_rev {
                                let g = 0.5;
                                stamp_conductance(&mut mat, nets[0], nets[1], g);
                                stamp_current(&mut rhs, nets[0], nets[1], vz * g);
                            } else {
                                stamp_conductance(&mut mat, nets[0], nets[1], 1e-7);
                            }
                        }
                    }
                    Kind::BjtNpn | Kind::BjtPnp | Kind::Nmos | Kind::Pmos => {
                        if nets.len() >= 3 {
                            // nets: [B/G, C/D, E/S]
                            let g_ce = 1e-6 + ist.transistor_on * 0.25;
                            stamp_conductance(&mut mat, nets[1], nets[2], g_ce);
                            if matches!(p.kind, Kind::BjtNpn | Kind::BjtPnp) {
                                // Base-emitter junction
                                let g_be = 1e-4 + ist.transistor_on * 0.02;
                                stamp_conductance(&mut mat, nets[0], nets[2], g_be);
                            } else {
                                // Gate capacitance leakage
                                stamp_conductance(&mut mat, nets[0], nets[2], 1e-8);
                            }
                        }
                    }
                    Kind::LogicInput => {
                        if !nets.is_empty() {
                            let v_out = if p.switch_on { 5.0 } else { 0.0 };
                            let g = 1.0 / 50.0;
                            stamp_conductance(&mut mat, nets[0], 0, g);
                            stamp_current(&mut rhs, 0, nets[0], v_out * g);
                        }
                    }
                    Kind::LogicOutput => {
                        if !nets.is_empty() {
                            stamp_conductance(&mut mat, nets[0], 0, 1e-6);
                        }
                    }
                    Kind::Inverter => {
                        if nets.len() >= 2 {
                            let va = sol.get(nets[0]).copied().unwrap_or(0.0);
                            let out = if va < 2.5 { 5.0 } else { 0.0 };
                            let g = 1.0 / 50.0;
                            stamp_conductance(&mut mat, nets[1], 0, g);
                            stamp_current(&mut rhs, 0, nets[1], out * g);
                        }
                    }
                    Kind::LogicAnd
                    | Kind::LogicNand
                    | Kind::LogicOr
                    | Kind::LogicNor
                    | Kind::LogicXor => {
                        if nets.len() >= 3 {
                            let a = sol.get(nets[0]).copied().unwrap_or(0.0) >= 2.5;
                            let b = sol.get(nets[1]).copied().unwrap_or(0.0) >= 2.5;
                            let high = match p.kind {
                                Kind::LogicAnd => a && b,
                                Kind::LogicNand => !(a && b),
                                Kind::LogicOr => a || b,
                                Kind::LogicNor => !(a || b),
                                Kind::LogicXor => a ^ b,
                                _ => false,
                            };
                            let out = if high { 5.0 } else { 0.0 };
                            let g = 1.0 / 50.0;
                            stamp_conductance(&mut mat, nets[2], 0, g);
                            stamp_current(&mut rhs, 0, nets[2], out * g);
                        }
                    }
                    Kind::DFlipFlop => {
                        if nets.len() >= 3 {
                            let out = if ist.ff_q { 5.0 } else { 0.0 };
                            let g = 1.0 / 50.0;
                            stamp_conductance(&mut mat, nets[2], 0, g);
                            stamp_current(&mut rhs, 0, nets[2], out * g);
                        }
                    }
                    Kind::JkFlipFlop => {
                        if nets.len() >= 5 {
                            let q = if ist.ff_q { 5.0 } else { 0.0 };
                            let nq = if ist.ff_q { 0.0 } else { 5.0 };
                            let g = 1.0 / 50.0;
                            stamp_conductance(&mut mat, nets[3], 0, g);
                            stamp_current(&mut rhs, 0, nets[3], q * g);
                            stamp_conductance(&mut mat, nets[4], 0, g);
                            stamp_current(&mut rhs, 0, nets[4], nq * g);
                        }
                    }
                    Kind::Timer555 => {
                        // nets: 0=DIS, 1=THR, 2=TRIG, 3=VCC, 4=GND, 5=OUT
                        if nets.len() >= 6 {
                            let vcc = sol.get(nets[3]).copied().unwrap_or(5.0);
                            let vgnd = sol.get(nets[4]).copied().unwrap_or(0.0);
                            let v_out = if ist.t555_q { vcc } else { vgnd };
                            let g_out = 1.0 / 50.0;
                            stamp_conductance(&mut mat, nets[5], nets[4], g_out);
                            stamp_current(&mut rhs, nets[4], nets[5], (v_out - vgnd) * g_out);
                            if !ist.t555_q {
                                // Discharge transistor pulls DIS to GND
                                stamp_conductance(&mut mat, nets[0], nets[4], 1.0 / 10.0);
                            }
                        }
                    }
                    Kind::Counter | Kind::Adc | Kind::Dac => {
                        if nets.len() >= 5 {
                            let val = match p.kind {
                                Kind::Counter => ist.counter_val,
                                Kind::Adc => {
                                    let vin = sol.get(nets[0]).copied().unwrap_or(0.0);
                                    ((vin / 5.0) * 7.0).round().clamp(0.0, 7.0) as u8
                                }
                                Kind::Dac => {
                                    let b0 = (sol.get(nets[0]).copied().unwrap_or(0.0) >= 2.5) as u8;
                                    let b1 = (sol.get(nets[1]).copied().unwrap_or(0.0) >= 2.5) as u8;
                                    b0 | (b1 << 1)
                                }
                                _ => 0,
                            };
                            let g = 1.0 / 50.0;
                            if p.kind == Kind::Dac {
                                let v_dac = (val as f64) * (5.0 / 3.0);
                                stamp_conductance(&mut mat, nets[3], 0, g);
                                stamp_current(&mut rhs, 0, nets[3], v_dac * g);
                            } else {
                                for bit in 0..3 {
                                    let v_bit = if (val >> bit) & 1 == 1 { 5.0 } else { 0.0 };
                                    stamp_conductance(&mut mat, nets[2 + bit], 0, g);
                                    stamp_current(&mut rhs, 0, nets[2 + bit], v_bit * g);
                                }
                            }
                        }
                    }
                    Kind::Bcd7Seg => {
                        for &n in &nets {
                            stamp_conductance(&mut mat, n, 0, 1e-6);
                        }
                    }
                    Kind::Accelerometer => {
                        if nets.len() >= 3 {
                            let vx = 2.5 + p.value.clamp(-2.0, 2.0) * 1.0;
                            let vy = 2.5;
                            let vz = 3.5;
                            let g = 1.0 / 100.0;
                            for (idx, v) in [vx, vy, vz].into_iter().enumerate() {
                                stamp_conductance(&mut mat, nets[idx], 0, g);
                                stamp_current(&mut rhs, 0, nets[idx], v * g);
                            }
                        }
                    }
                }
            }

            if let Ok(next_sol) = gaussian_solve(mat, rhs) {
                sol = next_sol;
            }

            // Update nonlinear conduction states for next NR pass
            if nr_iters > 1 {
                for p in &doc.parts {
                    let terms = p.terminals_grid();
                    let nets: Vec<usize> = terms
                        .iter()
                        .map(|(pt, _)| net_build.net_of_point(*pt))
                        .collect();
                    let ist = self.states.entry(p.id).or_default();
                    match p.kind {
                        Kind::Diode | Kind::Led => {
                            if nets.len() >= 2 {
                                let vf = if p.kind == Kind::Led {
                                    p.value.clamp(1.2, 3.6)
                                } else {
                                    p.value.clamp(0.3, 1.2)
                                };
                                let vd = sol[nets[0]] - sol[nets[1]];
                                ist.diode_on = vd > vf;
                            }
                        }
                        Kind::ZenerDiode => {
                            if nets.len() >= 2 {
                                let vz = p.value.abs().max(1.8);
                                let vd = sol[nets[0]] - sol[nets[1]];
                                ist.diode_on = vd > 0.7;
                                ist.zener_rev = vd < -vz;
                            }
                        }
                        Kind::BjtNpn => {
                            if nets.len() >= 3 {
                                let vbe = sol[nets[0]] - sol[nets[2]];
                                ist.transistor_on = ((vbe - 0.65) / 0.25).clamp(0.0, 1.0);
                            }
                        }
                        Kind::BjtPnp => {
                            if nets.len() >= 3 {
                                let veb = sol[nets[2]] - sol[nets[0]];
                                ist.transistor_on = ((veb - 0.65) / 0.25).clamp(0.0, 1.0);
                            }
                        }
                        Kind::Nmos => {
                            if nets.len() >= 3 {
                                let vgs = sol[nets[0]] - sol[nets[2]];
                                let vth = p.value.clamp(0.5, 4.0);
                                ist.transistor_on = ((vgs - vth) / 1.5).clamp(0.0, 1.0);
                            }
                        }
                        Kind::Pmos => {
                            if nets.len() >= 3 {
                                let vsg = sol[nets[2]] - sol[nets[0]];
                                let vth = p.value.clamp(0.5, 4.0);
                                ist.transistor_on = ((vsg - vth) / 1.5).clamp(0.0, 1.0);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        // Advance reactive states & compute exact terminal currents (positive = leaving component into net? Wait: let's define positive = flowing INTO terminal 0 from net, so wire current flows towards terminal 0!)
        let mut part_currents: HashMap<usize, Vec<f64>> = HashMap::new();
        for p in &doc.parts {
            let terms = p.terminals_grid();
            let nets: Vec<usize> = terms
                .iter()
                .map(|(pt, _)| net_build.net_of_point(*pt))
                .collect();
            let v = |i: usize| sol.get(nets[i]).copied().unwrap_or(0.0);
            let ist = self.states.entry(p.id).or_default();

            let currs: Vec<f64> = match p.kind {
                Kind::Resistor | Kind::Lamp => {
                    let i = (v(0) - v(1)) / p.value.max(0.01);
                    vec![i, -i]
                }
                Kind::Potentiometer => {
                    let total_r = p.value.max(0.1);
                    let pos = p.position.clamp(0.01, 0.99);
                    let r1 = ((1.0 - pos) * total_r).max(0.01);
                    let r2 = (pos * total_r).max(0.01);
                    let i_top = (v(0) - v(2)) / r1;
                    let i_bot = (v(1) - v(2)) / r2;
                    let i_wip = -(i_top + i_bot);
                    vec![i_top, i_bot, i_wip]
                }
                Kind::Capacitor => {
                    let c = p.value.max(1e-12);
                    let vd = v(0) - v(1);
                    let i = c * (vd - ist.cap_v) / dt;
                    ist.cap_v = vd;
                    vec![i, -i]
                }
                Kind::Inductor => {
                    let l = p.value.max(1e-9);
                    let r_esr = 0.02;
                    let vd = v(0) - v(1);
                    let g = dt / (l + r_esr * dt);
                    let i = ist.ind_i + g * (vd - r_esr * ist.ind_i);
                    ist.ind_i = i;
                    vec![i, -i]
                }
                Kind::Switch => {
                    let g = if p.switch_on { 20.0 } else { 1e-8 };
                    let i = (v(0) - v(1)) * g;
                    vec![i, -i]
                }
                Kind::SpdtSwitch => {
                    let (g1, g2) = if p.switch_on {
                        (1e-8, 20.0)
                    } else {
                        (20.0, 1e-8)
                    };
                    let i1 = (v(0) - v(1)) * g1;
                    let i2 = (v(0) - v(2)) * g2;
                    vec![i1 + i2, -i1, -i2]
                }
                Kind::VoltageSource | Kind::SignalSource => {
                    let aux = part_to_aux[&p.id];
                    let i_mna = sol.get(aux).copied().unwrap_or(0.0);
                    // For MNA voltage source, aux current is current leaving positive terminal into net[0]? Wait:
                    // KCL row[p]: +i_aux = 0 => i_aux leaves node p into source!
                    // So current entering terminal 0 from net is +i_aux, leaving terminal 1 is -i_aux.
                    vec![i_mna, -i_mna]
                }
                Kind::DcRail => {
                    let aux = part_to_aux[&p.id];
                    let i_mna = sol.get(aux).copied().unwrap_or(0.0);
                    vec![i_mna]
                }
                Kind::CurrentSource => {
                    vec![-p.value, p.value]
                }
                Kind::DcMotor => {
                    let vd = v(0) - v(1);
                    let r = p.motor.resistance();
                    let l = p.motor.inductance_h.max(1e-6);
                    let kemf = p.motor.kemf();
                    let j = p.motor.inertia.max(1e-7);
                    let b = p.motor.viscous_damping();

                    let r_eff = r + l / dt;
                    let v_oc = kemf * ist.motor_omega - (l / dt) * ist.motor_i;
                    let i_m = (vd - v_oc) / r_eff;
                    let torque = kemf * i_m;
                    let omega_next = (ist.motor_omega + (dt / j) * torque) / (1.0 + (dt / j) * b);

                    ist.motor_i = i_m;
                    ist.motor_omega = omega_next;
                    ist.motor_angle =
                        (ist.motor_angle + (omega_next * dt) as f32).rem_euclid(std::f32::consts::TAU);
                    vec![i_m, -i_m]
                }
                Kind::Diode | Kind::Led => {
                    let vf = if p.kind == Kind::Led {
                        p.value.clamp(1.2, 3.6)
                    } else {
                        p.value.clamp(0.3, 1.2)
                    };
                    let vd = v(0) - v(1);
                    let i = if ist.diode_on {
                        (vd - vf) * 0.5
                    } else {
                        vd * 1e-7
                    };
                    vec![i, -i]
                }
                Kind::ZenerDiode => {
                    let vz = p.value.abs().max(1.8);
                    let vd = v(0) - v(1);
                    let i = if ist.diode_on {
                        (vd - 0.7) * 0.5
                    } else if ist.zener_rev {
                        (vd + vz) * 0.5
                    } else {
                        vd * 1e-7
                    };
                    vec![i, -i]
                }
                Kind::BjtNpn | Kind::BjtPnp | Kind::Nmos | Kind::Pmos => {
                    let g_ce = 1e-6 + ist.transistor_on * 0.25;
                    let ic = (v(1) - v(2)) * g_ce;
                    vec![0.0, ic, -ic]
                }
                Kind::OpAmp => {
                    let vp = v(0);
                    let vm = v(1);
                    let gain = p.value.clamp(100.0, 1e6);
                    let target = (gain * (vp - vm)).clamp(-15.0, 15.0);
                    let i_out = (v(2) - target) / 2.0;
                    vec![0.0, 0.0, i_out]
                }
                Kind::Timer555 => {
                    let thr = v(1);
                    let trig = v(2);
                    let vcc = v(3).max(1.0);
                    let vgnd = v(4);
                    if trig < vgnd + (vcc - vgnd) / 3.0 {
                        ist.t555_q = true;
                    } else if thr > vgnd + 2.0 * (vcc - vgnd) / 3.0 {
                        ist.t555_q = false;
                    }
                    let v_out = if ist.t555_q { vcc } else { vgnd };
                    let i_out = (v(5) - v_out) / 50.0;
                    vec![0.0, 0.0, 0.0, -i_out.min(0.0), 0.0, i_out]
                }
                Kind::DFlipFlop => {
                    let d = v(0) >= 2.5;
                    let clk = v(1) >= 2.5;
                    if clk && !ist.prev_clk {
                        ist.ff_q = d;
                    }
                    ist.prev_clk = clk;
                    let i_out = (v(2) - if ist.ff_q { 5.0 } else { 0.0 }) / 50.0;
                    vec![0.0, 0.0, i_out]
                }
                Kind::JkFlipFlop => {
                    let j = v(0) >= 2.5;
                    let clk = v(1) >= 2.5;
                    let k = v(2) >= 2.5;
                    if clk && !ist.prev_clk {
                        ist.ff_q = match (j, k) {
                            (false, false) => ist.ff_q,
                            (true, false) => true,
                            (false, true) => false,
                            (true, true) => !ist.ff_q,
                        };
                    }
                    ist.prev_clk = clk;
                    vec![0.0; terms.len()]
                }
                Kind::Counter => {
                    let clk = v(0) >= 2.5;
                    let rst = v(1) >= 2.5;
                    if rst {
                        ist.counter_val = 0;
                    } else if clk && !ist.prev_clk {
                        ist.counter_val = (ist.counter_val + 1) & 0x07;
                    }
                    ist.prev_clk = clk;
                    vec![0.0; terms.len()]
                }
                _ => vec![0.0; terms.len()],
            };
            part_currents.insert(p.id, currs);
        }

        (sol[..num_nets].to_vec(), part_currents)
    }
}

pub fn eval_signal_source(p: &Part, t: f64) -> f64 {
    let phase = (t * p.frequency).rem_euclid(1.0);
    let amp = p.value;
    let ac = match p.waveform {
        Waveform::Sine => amp * (phase * std::f64::consts::TAU).sin(),
        Waveform::Square => {
            if phase < 0.5 {
                amp
            } else {
                -amp
            }
        }
        Waveform::Triangle => {
            if phase < 0.25 {
                amp * (phase * 4.0)
            } else if phase < 0.75 {
                amp * (2.0 - phase * 4.0)
            } else {
                amp * (phase * 4.0 - 4.0)
            }
        }
    };
    p.offset + ac
}

fn standard_two_pin_readings(vd: f64, i: f64, power: f64) -> Vec<MeterReading> {
    vec![
        MeterReading {
            label: "Vd".into(),
            value: vd,
            unit: "V".into(),
            plottable: true,
            channel_id: "Vd".into(),
        },
        MeterReading {
            label: "I".into(),
            value: i,
            unit: "A".into(),
            plottable: true,
            channel_id: "I".into(),
        },
        MeterReading {
            label: "P".into(),
            value: power,
            unit: "W".into(),
            plottable: true,
            channel_id: "P".into(),
        },
    ]
}

struct NetBuild {
    num_nets: usize,
    point_to_net: HashMap<(i32, i32), usize>,
    split_segments: Vec<((i32, i32), (i32, i32), usize)>, // (p0, p1, orig_wire_idx)
}

impl NetBuild {
    fn net_of_point(&self, pt: (i32, i32)) -> usize {
        self.point_to_net.get(&pt).copied().unwrap_or(0)
    }
}

fn point_on_orthogonal_wire(pt: (i32, i32), w: &Wire) -> bool {
    if w.a.0 == w.b.0 && pt.0 == w.a.0 {
        let min_y = w.a.1.min(w.b.1);
        let max_y = w.a.1.max(w.b.1);
        pt.1 > min_y && pt.1 < max_y
    } else if w.a.1 == w.b.1 && pt.1 == w.a.1 {
        let min_x = w.a.0.min(w.b.0);
        let max_x = w.a.0.max(w.b.0);
        pt.0 > min_x && pt.0 < max_x
    } else {
        false
    }
}

fn build_nets(parts: &[Part], wires: &[Wire]) -> NetBuild {
    let mut points: BTreeSet<(i32, i32)> = BTreeSet::new();
    for w in wires {
        points.insert(w.a);
        points.insert(w.b);
    }
    for p in parts {
        for (pt, _) in p.terminals_grid() {
            points.insert(pt);
        }
    }

    let pts_vec: Vec<(i32, i32)> = points.iter().copied().collect();
    let mut pt_idx: HashMap<(i32, i32), usize> = HashMap::new();
    for (i, &pt) in pts_vec.iter().enumerate() {
        pt_idx.insert(pt, i);
    }

    let mut dsu: Vec<usize> = (0..pts_vec.len()).collect();

    // Split wires at any intermediate terminal/junction point so T-junctions connect & compute current accurately
    let mut split_segments = Vec::new();
    for (w_idx, w) in wires.iter().enumerate() {
        let mut cuts = vec![w.a, w.b];
        for &pt in &pts_vec {
            if point_on_orthogonal_wire(pt, w) {
                cuts.push(pt);
            }
        }
        if w.a.0 == w.b.0 {
            let dir = if w.b.1 >= w.a.1 { 1 } else { -1 };
            cuts.sort_by_key(|p| p.1 * dir);
        } else if w.a.1 == w.b.1 {
            let dir = if w.b.0 >= w.a.0 { 1 } else { -1 };
            cuts.sort_by_key(|p| p.0 * dir);
        }
        cuts.dedup();
        for pair in cuts.windows(2) {
            let p0 = pair[0];
            let p1 = pair[1];
            dsu_union(&mut dsu, pt_idx[&p0], pt_idx[&p1]);
            split_segments.push((p0, p1, w_idx));
        }
    }

    // Choose reference ground root
    let mut ground_roots: Vec<usize> = Vec::new();
    for p in parts {
        if p.kind == Kind::Ground {
            for (pt, _) in p.terminals_grid() {
                ground_roots.push(dsu_find(&mut dsu, pt_idx[&pt]));
            }
        }
    }
    if ground_roots.is_empty() {
        // Implicit ground on negative terminal of first voltage/signal source
        if let Some(src) = parts.iter().find(|p| {
            matches!(p.kind, Kind::VoltageSource | Kind::SignalSource)
        }) {
            let terms = src.terminals_grid();
            if let Some((pt, _)) = terms.get(1) {
                ground_roots.push(dsu_find(&mut dsu, pt_idx[pt]));
            }
        }
    }

    let primary_gnd = ground_roots.first().copied();
    if let Some(g0) = primary_gnd {
        for &gr in &ground_roots[1..] {
            dsu_union(&mut dsu, g0, gr);
        }
    }

    let gnd_rep = primary_gnd.map(|g| dsu_find(&mut dsu, g));
    let mut rep_to_net: HashMap<usize, usize> = HashMap::new();
    if let Some(gr) = gnd_rep {
        rep_to_net.insert(gr, 0);
    }
    let mut next_net = 1usize;
    let mut point_to_net = HashMap::new();
    for (i, &pt) in pts_vec.iter().enumerate() {
        let rep = dsu_find(&mut dsu, i);
        let net = if let Some(&existing) = rep_to_net.get(&rep) {
            existing
        } else {
            let n = next_net;
            next_net += 1;
            rep_to_net.insert(rep, n);
            n
        };
        point_to_net.insert(pt, net);
    }

    NetBuild {
        num_nets: next_net.max(1),
        point_to_net,
        split_segments,
    }
}

fn detect_voltage_loop(parts: &[Part], net_build: &NetBuild) -> Option<(String, usize)> {
    let mut v_dsu: Vec<usize> = (0..net_build.num_nets).collect();
    for p in parts {
        let terms = p.terminals_grid();
        match p.kind {
            Kind::VoltageSource | Kind::SignalSource => {
                if terms.len() >= 2 {
                    let n0 = net_build.net_of_point(terms[0].0);
                    let n1 = net_build.net_of_point(terms[1].0);
                    let r0 = dsu_find(&mut v_dsu, n0);
                    let r1 = dsu_find(&mut v_dsu, n1);
                    if r0 == r1 {
                        return Some(("Wire loop with no resistance!".into(), p.id));
                    }
                    dsu_union(&mut v_dsu, r0, r1);
                }
            }
            Kind::DcRail => {
                if !terms.is_empty() {
                    let n0 = net_build.net_of_point(terms[0].0);
                    let r0 = dsu_find(&mut v_dsu, n0);
                    let r1 = dsu_find(&mut v_dsu, 0);
                    if r0 == r1 {
                        return Some(("Wire loop with no resistance!".into(), p.id));
                    }
                    dsu_union(&mut v_dsu, r0, r1);
                }
            }
            _ => {}
        }
    }
    None
}

fn compute_wire_currents(
    parts: &[Part],
    wires: &[Wire],
    net_build: &NetBuild,
    part_currents: &HashMap<usize, Vec<f64>>,
) -> Vec<f64> {
    let mut result = vec![0.0; wires.len()];
    if wires.is_empty() {
        return result;
    }

    // Group split segments by electrical net
    let mut net_edges: HashMap<usize, Vec<((i32, i32), (i32, i32), usize)>> = HashMap::new();
    for &(p0, p1, orig_idx) in &net_build.split_segments {
        let net = net_build.net_of_point(p0);
        net_edges.entry(net).or_default().push((p0, p1, orig_idx));
    }

    // Terminal current injections at each grid point (positive = current leaving component into wire point)
    let mut pt_injection: HashMap<(i32, i32), f64> = HashMap::new();
    for p in parts {
        if let Some(currs) = part_currents.get(&p.id) {
            for ((pt, _), &i_into_part) in p.terminals_grid().iter().zip(currs.iter()) {
                // i_into_part > 0 means current leaves the wire into the component,
                // so injection into the wire mesh is -i_into_part.
                *pt_injection.entry(*pt).or_insert(0.0) -= i_into_part;
            }
        }
    }

    // For each net, solve tiny resistive mesh Laplacian to get exact current on each wire segment
    let mut orig_accum: Vec<(f64, usize)> = vec![(0.0, 0); wires.len()];
    for (_net, edges) in net_edges {
        let mut pts: Vec<(i32, i32)> = Vec::new();
        let mut map: HashMap<(i32, i32), usize> = HashMap::new();
        for &(a, b, _) in &edges {
            if !map.contains_key(&a) {
                map.insert(a, pts.len());
                pts.push(a);
            }
            if !map.contains_key(&b) {
                map.insert(b, pts.len());
                pts.push(b);
            }
        }
        let n = pts.len();
        if n < 2 {
            continue;
        }
        let mut mat = vec![vec![0.0; n]; n];
        let mut rhs = vec![0.0; n];
        for (i, pt) in pts.iter().enumerate() {
            rhs[i] = pt_injection.get(pt).copied().unwrap_or(0.0);
        }
        for &(a, b, _) in &edges {
            let ia = map[&a];
            let ib = map[&b];
            let dx = (b.0 - a.0) as f64;
            let dy = (b.1 - a.1) as f64;
            let len = (dx * dx + dy * dy).sqrt().max(0.25);
            let g = 100.0 / len;
            mat[ia][ia] += g;
            mat[ib][ib] += g;
            mat[ia][ib] -= g;
            mat[ib][ia] -= g;
        }
        // Pin vertex 0 as local reference 0V
        for j in 0..n {
            mat[0][j] = 0.0;
        }
        mat[0][0] = 1.0;
        rhs[0] = 0.0;

        if let Ok(pot) = gaussian_solve(mat, rhs) {
            for &(a, b, orig_idx) in &edges {
                let ia = map[&a];
                let ib = map[&b];
                let dx = (b.0 - a.0) as f64;
                let dy = (b.1 - a.1) as f64;
                let len = (dx * dx + dy * dy).sqrt().max(0.25);
                let g = 100.0 / len;
                let seg_curr = (pot[ia] - pot[ib]) * g;
                // Align sign with original wire direction a -> b
                let w = &wires[orig_idx];
                let dir_dot = ((b.0 - a.0) * (w.b.0 - w.a.0) + (b.1 - a.1) * (w.b.1 - w.a.1)) as f64;
                let signed = if dir_dot < 0.0 { -seg_curr } else { seg_curr };
                orig_accum[orig_idx].0 += signed;
                orig_accum[orig_idx].1 += 1;
            }
        }
    }

    for (idx, (sum, cnt)) in orig_accum.into_iter().enumerate() {
        if cnt > 0 {
            result[idx] = sum / (cnt as f64);
        }
    }
    result
}

fn dsu_find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

fn dsu_union(parent: &mut [usize], a: usize, b: usize) {
    let ra = dsu_find(parent, a);
    let rb = dsu_find(parent, b);
    if ra != rb {
        parent[rb] = ra;
    }
}

fn stamp_conductance(mat: &mut [Vec<f64>], a: usize, b: usize, g: f64) {
    if a != 0 {
        mat[a][a] += g;
    }
    if b != 0 {
        mat[b][b] += g;
    }
    if a != 0 && b != 0 {
        mat[a][b] -= g;
        mat[b][a] -= g;
    }
}

fn stamp_current(rhs: &mut [f64], from: usize, to: usize, i: f64) {
    if from != 0 {
        rhs[from] -= i;
    }
    if to != 0 {
        rhs[to] += i;
    }
}

fn stamp_voltage_source(
    mat: &mut [Vec<f64>],
    rhs: &mut [f64],
    pos: usize,
    neg: usize,
    aux: usize,
    v: f64,
) {
    if pos != 0 {
        mat[pos][aux] += 1.0;
        mat[aux][pos] += 1.0;
    }
    if neg != 0 {
        mat[neg][aux] -= 1.0;
        mat[aux][neg] -= 1.0;
    }
    rhs[aux] += v;
}

fn gaussian_solve(mut mat: Vec<Vec<f64>>, mut rhs: Vec<f64>) -> Result<Vec<f64>, String> {
    let n = rhs.len();
    for col in 0..n {
        let mut pivot = col;
        let mut max_val = mat[col][col].abs();
        for row in (col + 1)..n {
            let cand = mat[row][col].abs();
            if cand > max_val {
                max_val = cand;
                pivot = row;
            }
        }
        if max_val < 1e-14 {
            continue;
        }
        if pivot != col {
            mat.swap(col, pivot);
            rhs.swap(col, pivot);
        }
        let div = mat[col][col];
        for j in col..n {
            mat[col][j] /= div;
        }
        rhs[col] /= div;

        for row in 0..n {
            if row != col {
                let factor = mat[row][col];
                if factor.abs() > 1e-16 {
                    for j in col..n {
                        mat[row][j] -= factor * mat[col][j];
                    }
                    rhs[row] -= factor * rhs[col];
                }
            }
        }
    }
    Ok(rhs)
}
