use crate::model::{Circuit, Point};
use std::collections::{HashMap, HashSet, VecDeque};

fn connect(graph: &mut HashMap<Point, Vec<Point>>, a: Point, b: Point) {
    graph.entry(a).or_default().push(b);
    graph.entry(b).or_default().push(a);
}

fn connect_forward(graph: &mut HashMap<Point, Vec<Point>>, from: Point, to: Point) {
    graph.entry(from).or_default().push(to);
}

fn reachable(graph: &HashMap<Point, Vec<Point>>, from: Point, to: Point) -> bool {
    let mut seen = HashSet::new();
    let mut queue = VecDeque::from([from]);
    while let Some(p) = queue.pop_front() {
        if p == to {
            return true;
        }
        if seen.insert(p) {
            queue.extend(graph.get(&p).into_iter().flatten().copied());
        }
    }
    false
}

/// Idealized first-stage indicator model. LEDs are directed from their left
/// pin (anode) to their right pin (cathode), so series strings can light fully.
pub fn led_states(circuit: &Circuit) -> HashMap<u64, bool> {
    let mut graph = HashMap::new();
    for wire in &circuit.wires {
        for segment in wire.path().windows(2) {
            connect(&mut graph, segment[0], segment[1]);
        }
    }
    for c in &circuit.components {
        let name = c.kind.to_lowercase();
        let (a, b) = c.pins();
        if name.contains("interruptor") || name.contains("pulsador") {
            let pins = c.terminals();
            if name.contains("spdt") || name.contains("dpdt") {
                connect(&mut graph, a, pins[if c.enabled { 1 } else { 2 }]);
                if name.contains("dpdt") {
                    connect(&mut graph, pins[3], pins[if c.enabled { 4 } else { 5 }]);
                }
            } else if c.enabled != name.contains("(nc)") {
                connect(&mut graph, a, b);
                if name.contains("dpst") {
                    connect(&mut graph, pins[2], pins[3]);
                }
            }
        } else if crate::model::is_resistor(&c.kind) {
            connect(&mut graph, a, b);
        } else if name.starts_with("led ")
            || matches!(
                name.as_str(),
                "diodo rectificador"
                    | "diodo de señal"
                    | "diodo de conmutación rápida"
                    | "diodo schottky"
            )
        {
            connect_forward(&mut graph, a, b);
        }
    }
    let sources: Vec<_> = circuit
        .components
        .iter()
        .filter(|c| {
            let n = c.kind.to_lowercase();
            n.contains("batería") || n.contains("bateria")
        })
        .map(|c| c.pins())
        .collect();
    let mut states = HashMap::new();
    for led in circuit
        .components
        .iter()
        .filter(|c| c.kind.to_lowercase().starts_with("led "))
    {
        let (anode, cathode) = led.pins();
        let lit = sources.iter().any(|(positive, negative)| {
            reachable(&graph, *positive, anode) && reachable(&graph, cathode, *negative)
        });
        states.insert(led.id, lit);
    }
    states
}
