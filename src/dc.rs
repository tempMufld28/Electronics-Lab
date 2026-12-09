// Modified nodal analysis: ideal voltage sources, resistors and piecewise-linear diodes.
use crate::model::{Circuit, Point, is_resistor};
use std::collections::{HashMap, HashSet};
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}
fn solve(mut a: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let n = a.len();
    for k in 0..n {
        let pivot = (k..n).max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))?;
        if a[pivot][k].abs() < 1e-15 {
            return None;
        }
        a.swap(k, pivot);
        let d = a[k][k];
        for val in &mut a[k][k..=n] {
            *val /= d;
        }
        for i in 0..n {
            if i == k {
                continue;
            }
            let d = a[i][k];
            for j in k..=n {
                a[i][j] -= d * a[k][j]
            }
        }
    }
    Some(a.iter().map(|r| r[n]).collect())
}
#[derive(Default)]
pub struct Readings {
    pub volts: HashMap<u64, f64>,
    pub amps: HashMap<u64, f64>,
    pub relays: HashSet<u64>,
    pub meter_errors: HashMap<u64, String>,
}

#[cfg(test)]
pub fn measure(c: &Circuit) -> Result<Readings, String> {
    measure_at(c, 0.)
}

pub fn measure_at(c: &Circuit, time: f64) -> Result<Readings, String> {
    let mut relays = HashSet::new();
    for _ in 0..32 {
        let mut readings = solve_contacts(c, &relays, time)?;
        let next = c
            .components
            .iter()
            .filter(|p| {
                p.kind.starts_with("Relevador") && {
                    let v = readings.volts[&p.id];
                    (if p.schematic_pins && p.kind.contains("estado sólido") {
                        v
                    } else {
                        v.abs()
                    }) >= p.value.abs().max(0.001)
                }
            })
            .map(|p| p.id)
            .collect();
        if relays == next {
            readings.relays = relays;
            return Ok(readings);
        }
        relays = next;
    }
    Err("Los contactos del relevador no alcanzan un estado estable".into())
}

fn solve_contacts(c: &Circuit, relays: &HashSet<u64>, time: f64) -> Result<Readings, String> {
    let mut ids = HashMap::<Point, usize>::new();
    for p in c
        .components
        .iter()
        .flat_map(|c| c.terminals())
        .chain(c.wires.iter().flat_map(|w| w.path()))
    {
        let n = ids.len();
        ids.entry(p).or_insert(n);
    }
    let mut parent: Vec<_> = (0..ids.len()).collect();
    let mut join = |a: Point, b: Point| {
        let x = root(&mut parent, ids[&a]);
        let y = root(&mut parent, ids[&b]);
        parent[x] = y;
    };
    for w in &c.wires {
        for p in w.path() {
            join(w.a, p);
        }
    }
    let mut grounds = None;
    for part in &c.components {
        let k = part.kind.to_lowercase();
        let (a, _) = part.pins();
        if k.contains("tierra") {
            if let Some(g) = grounds {
                join(g, a)
            }
            grounds = Some(a);
        }
        let pins = part.terminals();
        if k.contains("relevador") {
            if relays.contains(&part.id) {
                join(pins[2], pins[3]);
            } else if let Some(nc) = pins.get(4) {
                join(pins[2], *nc);
            }
        } else if k.contains("dpdt") {
            join(pins[3], pins[if part.enabled { 4 } else { 5 }]);
            if !part.enabled {
                join(a, pins[2]);
            }
        } else if k.contains("spdt") && !part.enabled {
            join(a, pins[2]);
        } else if k.contains("dpst") && part.enabled {
            join(pins[2], pins[3]);
        }
    }
    let mut pin_count = HashMap::new();
    for pin in c.components.iter().flat_map(|p| p.terminals()) {
        *pin_count
            .entry(root(&mut parent, ids[&pin]))
            .or_insert(0usize) += 1;
    }
    let mut meter_errors = HashMap::new();
    let mut nets = HashMap::new();
    let mut edges = Vec::new();
    let mut transistors = Vec::new();
    let mut digital = Vec::new();
    let mut sources = 0;
    let mut reference = None;
    for part in &c.components {
        let k = part.kind.to_lowercase();
        if k.contains("tierra") {
            continue;
        }
        let (a, mut b) = part.pins();
        let rail = k.starts_with("terminal");
        if rail {
            b = grounds.ok_or("Conecta una referencia GND para las terminales de alimentación")?;
        }
        if matches!(k.as_str(), "voltímetro" | "amperímetro" | "osciloscopio") {
            let first = root(&mut parent, ids[&a]);
            let second = root(&mut parent, ids[&b]);
            let message = if k == "amperímetro" && first == second {
                Some("Puenteado por un cable. Insértalo en serie.")
            } else if pin_count[&first] < 2 || pin_count[&second] < 2 {
                Some("Falta conectar una o ambas puntas.")
            } else {
                None
            };
            if let Some(message) = message {
                meter_errors.insert(part.id, message.to_owned());
                continue;
            }
        }
        let mut net = |p| {
            let r = root(&mut parent, ids[&p]);
            let n = nets.len();
            *nets.entry(r).or_insert(n)
        };
        let gate = crate::logic::gate_name(&part.kind);
        if gate.is_some() || part.chip.is_some() {
            let pins = part.terminals();
            let output = if let Some(chip) = &part.chip {
                if chip.inputs.len() > 12 || chip.values.len() != 1usize << chip.inputs.len() {
                    return Err(format!("Definición inválida de {}", part.label));
                }
                chip.inputs.len()
            } else {
                1
            };
            let inputs = pins
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != output)
                .map(|(_, p)| net(*p))
                .collect::<Vec<_>>();
            let out = pins[output];
            digital.push((part, inputs, net(out)));
            continue;
        }
        if k.starts_with("bjt ") {
            let pins = part.terminals();
            transistors.push((
                part.id,
                net(pins[0]),
                net(pins[1]),
                net(pins[2]),
                if k.contains("pnp") { -1. } else { 1. },
            ));
            continue;
        }
        if !rail
            && !k.contains("interruptor")
            && !k.contains("relevador")
            && part.terminals().len() != 2
        {
            return Err(format!("Sin modelo de CC para {}", part.kind));
        }
        let (a, b) = (net(a), net(b));
        let (kind, v) = if part.kind == crate::model::AC_GENERATOR {
            sources += 1;
            reference.get_or_insert(b);
            (0, part.ac.unwrap_or_default().voltage(part.value, time)?)
        } else if k.contains("batería") || rail {
            sources += 1;
            reference.get_or_insert(b);
            (
                0,
                if k.contains("negativo") {
                    -part.value.abs()
                } else {
                    part.value
                },
            )
        } else if is_resistor(&k) && part.value > 0. {
            (1, part.value)
        } else if k.starts_with("led ") {
            (2, 1.8)
        } else if k.starts_with("diodo schottky") {
            (2, 0.3)
        } else if matches!(
            k.as_str(),
            "diodo rectificador" | "diodo de señal" | "diodo de conmutación rápida"
        ) {
            (2, 0.7)
        } else if k.contains("relevador") {
            let r = part.control_ohms.unwrap_or(400.);
            if !r.is_finite() || r <= 0. {
                return Err(format!("Resistencia de control inválida en {}", part.label));
            }
            (1, r)
        } else if k.starts_with("interruptor") || k.starts_with("pulsador") {
            if part.enabled != k.contains("(nc)") {
                (1, 0.001)
            } else {
                (3, 0.)
            }
        } else if k == "amperímetro" {
            sources += 1;
            (0, 0.)
        } else if k == "voltímetro" || k == "osciloscopio" {
            (3, 0.)
        } else {
            return Err(format!("Sin modelo de CC para {}", part.kind));
        };
        edges.push((part.id, a, b, kind, v));
    }
    let ground = grounds.and_then(|p| {
        let r = root(&mut parent, ids[&p]);
        if digital.is_empty() {
            nets.get(&r).copied()
        } else {
            let n = nets.len();
            Some(*nets.entry(r).or_insert(n))
        }
    });
    let g = if let Some(g) = ground.or(reference) {
        g
    } else if !digital.is_empty() {
        let n = nets.len();
        nets.insert(usize::MAX, n);
        n
    } else {
        return Err("Se necesita una fuente de tensión o una referencia GND".into());
    };
    let n = nets.len() + sources;
    if n > 512 {
        return Err("Red demasiado grande para el cálculo de CC".into());
    }
    let mut active = vec![false; edges.len()];
    let mut junctions = vec![[false; 2]; transistors.len()];
    let mut levels = vec![false; digital.len()];
    for _ in 0..64 + digital.len() {
        let mut m = vec![vec![0.; n + 1]; n];
        let mut j = nets.len();
        for (i, &(_, a, b, k, v)) in edges.iter().enumerate() {
            if k == 0 {
                m[a][j] += 1.;
                m[b][j] -= 1.;
                m[j][a] += 1.;
                m[j][b] -= 1.;
                m[j][n] = v;
                j += 1;
            } else {
                let cond = match k {
                    1 => 1. / v,
                    2 if active[i] => 0.1,
                    2 => 1e-12,
                    _ => 0.,
                };
                m[a][a] += cond;
                m[b][b] += cond;
                m[a][b] -= cond;
                m[b][a] -= cond;
                if k == 2 && active[i] {
                    m[a][n] += cond * v;
                    m[b][n] -= cond * v;
                }
            }
        }
        // Piecewise-linear Ebers-Moll branches, with forward beta 100 and reverse beta 1.
        for (i, &(_, base, col, emit, sign)) in transistors.iter().enumerate() {
            for (j, (terminal, other, alpha)) in [(emit, col, 100. / 101.), (col, emit, 0.5)]
                .into_iter()
                .enumerate()
            {
                let on = junctions[i][j];
                let conductance = if on { 0.1 } else { 1e-12 };
                for (row, weight) in [(base, 1. - alpha), (terminal, -1.), (other, alpha)] {
                    m[row][base] += weight * conductance;
                    m[row][terminal] -= weight * conductance;
                    if on {
                        m[row][n] += weight * conductance * sign * 0.7;
                    }
                }
            }
        }
        for (i, (_, inputs, out)) in digital.iter().enumerate() {
            // Each logic input has a weak pull-down; Y drives through 50 ohms.
            for &input in inputs {
                m[input][input] += 1e-6;
                m[input][g] -= 1e-6;
                m[g][input] -= 1e-6;
                m[g][g] += 1e-6;
            }
            let conductance = 1. / 50.;
            m[*out][*out] += conductance;
            m[*out][g] -= conductance;
            m[g][*out] -= conductance;
            m[g][g] += conductance;
            if levels[i] {
                m[*out][n] += 5. * conductance;
                m[g][n] -= 5. * conductance;
            }
        }
        m[g].fill(0.);
        m[g][g] = 1.;
        let x = solve(m).ok_or("Red flotante o fuentes incompatibles: revisa las conexiones")?;
        let mut changed = false;
        let mut values = Readings::default();
        let mut source_index = nets.len();
        for (i, &(id, a, b, k, v)) in edges.iter().enumerate() {
            let dv = x[a] - x[b];
            if !dv.is_finite() {
                return Err("Resultado fuera de rango".into());
            }
            values.volts.insert(id, dv);
            let current = match k {
                0 => {
                    source_index += 1;
                    x[source_index - 1]
                }
                1 => dv / v,
                2 if active[i] => (dv - v) * 0.1,
                2 => dv * 1e-12,
                _ => 0.,
            };
            values.amps.insert(id, current);
            if k == 2 && (dv - v).abs() > 1e-9 && active[i] != (dv > v) {
                active[i] = dv > v;
                changed = true
            }
        }
        for (i, &(id, base, col, emit, sign)) in transistors.iter().enumerate() {
            values.volts.insert(id, x[col] - x[emit]);
            for (j, terminal) in [emit, col].into_iter().enumerate() {
                let excess = sign * (x[base] - x[terminal]) - 0.7;
                if excess.abs() > 1e-9 && junctions[i][j] != (excess > 0.) {
                    junctions[i][j] = excess > 0.;
                    changed = true;
                }
            }
        }
        for (i, (part, inputs, out)) in digital.iter().enumerate() {
            let bits = inputs.iter().map(|&pin| x[pin] - x[g] >= 2.5);
            let next = if let Some(chip) = &part.chip {
                chip.evaluate(bits)
                    .ok_or_else(|| format!("Función inválida en {}", part.label))?
            } else {
                crate::logic::gate_value(crate::logic::gate_name(&part.kind).unwrap(), bits)
            };
            changed |= next != levels[i];
            levels[i] = next;
            values.volts.insert(part.id, x[*out] - x[g]);
        }
        if !changed {
            values.meter_errors = meter_errors;
            return Ok(values);
        }
    }
    Err("El cálculo de CC no convergió".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Wire;
    #[test]
    fn divider_and_meter() {
        let mut c = Circuit::default();
        for (i, k) in ["Batería", "Película metálica", "Bobinada", "Voltímetro"]
            .iter()
            .enumerate()
        {
            c.add(
                k.to_string(),
                Point {
                    x: 0,
                    y: 3 * i as i32,
                },
            );
        }
        let pins: Vec<_> = c.components.iter().map(|p| p.pins()).collect();
        for (a, b) in [
            (pins[0].0, pins[1].0),
            (pins[1].1, pins[2].0),
            (pins[2].1, pins[0].1),
            (pins[3].0, pins[2].0),
            (pins[3].1, pins[2].1),
        ] {
            c.wires.push(Wire {
                a,
                b,
                corners: vec![],
                color: [0; 3],
            });
        }
        c.components[0].value = 12.;
        c.components[2].value = 2000.;
        for polarity in [1., -1.] {
            c.components[0].value = polarity * 12.;
            let r = measure(&c).unwrap();
            assert!((r.volts[&4] - polarity * 8.).abs() < 1e-9);
            assert!((r.amps[&2] - polarity * 0.004).abs() < 1e-12);
            assert!((r.amps[&1] + polarity * 0.004).abs() < 1e-12);
        }
    }
    #[test]
    fn relay_switches_load_between_contacts() {
        let mut c = Circuit::default();
        for (i, name) in [
            "Batería",
            "Relevador electromecánico",
            "Bobinada",
            "Bobinada",
        ]
        .iter()
        .enumerate()
        {
            c.add(
                name.to_string(),
                Point {
                    x: 0,
                    y: i as i32 * 4,
                },
            );
        }
        let t: Vec<_> = c.components.iter().map(|c| c.terminals()).collect();
        for (a, b) in [
            (t[0][0], t[1][0]),
            (t[0][1], t[1][1]),
            (t[0][0], t[1][2]),
            (t[1][3], t[2][0]),
            (t[1][4], t[3][0]),
            (t[0][1], t[2][1]),
            (t[0][1], t[3][1]),
        ] {
            c.wires.push(Wire {
                a,
                b,
                corners: vec![],
                color: [0; 3],
            });
        }
        for (voltage, energized) in [(4., false), (6., true)] {
            c.components[0].value = voltage;
            let r = measure(&c).unwrap();
            assert_eq!(r.relays.contains(&2), energized);
            assert!((r.amps[&3] - if energized { voltage / 1000. } else { 0. }).abs() < 1e-10);
            assert!((r.amps[&4] - if energized { 0. } else { voltage / 1000. }).abs() < 1e-10);
        }
    }
    #[test]
    fn meters_on_branched_wires() {
        let p = |x, y| Point { x, y };
        let wire = |a, b| Wire {
            a,
            b,
            corners: vec![],
            color: [0; 3],
        };
        let mut c = Circuit::default();
        c.add("Batería".into(), p(0, 0));
        c.add("Bobinada".into(), p(0, 8));
        c.wires = vec![wire(p(-1, 8), p(-1, 0)), wire(p(1, 0), p(1, 8))];
        c.place("Amperímetro".into(), p(-1, 2));
        c.add("Voltímetro".into(), p(6, 5));
        for (tap, end) in [(p(-1, 5), p(5, 5)), (p(1, 6), p(7, 5))] {
            c.tap_wire(tap, None);
            let mut branch = wire(tap, end);
            branch.keep_orthogonal();
            c.wires.push(branch);
        }
        c.add("Voltímetro".into(), p(10, 10));
        let json = serde_json::to_string(&c).unwrap();
        let mut loaded: Circuit = serde_json::from_str(&json).unwrap();
        for sign in [1., -1.] {
            loaded.components[0].value = 9. * sign;
            let readings = measure(&loaded).unwrap();
            assert!((readings.amps[&3] - 0.009 * sign).abs() < 1e-10);
            assert!((readings.volts[&4] - 9. * sign).abs() < 1e-10);
            assert!(readings.meter_errors.contains_key(&5));
        }
    }
    #[test]
    fn solid_state_relay_needs_positive_control_and_preserves_legacy_pins() {
        let mut c = Circuit::default();
        for (i, kind) in ["Batería", "Relevador de estado sólido (SSR)", "Bobinada"]
            .iter()
            .enumerate()
        {
            c.add(
                (*kind).into(),
                Point {
                    x: 0,
                    y: 4 * i as i32,
                },
            );
        }
        let p: Vec<_> = c.components.iter().map(|c| c.terminals()).collect();
        assert_eq!(p[1].len(), 4);
        for (a, b) in [
            (p[0][0], p[1][0]),
            (p[0][1], p[1][1]),
            (p[0][0], p[1][2]),
            (p[1][3], p[2][0]),
            (p[2][1], p[0][1]),
        ] {
            c.wires.push(Wire {
                a,
                b,
                corners: vec![],
                color: [0; 3],
            });
        }
        c.components[1].control_ohms = Some(800.);
        for (voltage, on) in [(4., false), (6., true), (-6., false)] {
            c.components[0].value = voltage;
            let r = measure(&c).unwrap();
            assert_eq!(r.relays.contains(&2), on);
            assert!((r.amps[&2] - voltage / 800.).abs() < 1e-9);
            assert!((r.amps[&3] - if on { voltage / 1000. } else { 0. }).abs() < 1e-9);
        }
        c.components[1].schematic_pins = false;
        assert_eq!(c.components[1].terminals().len(), 5);
        assert_eq!(c.components[1].pin_labels()[4], "NC");
    }
}
