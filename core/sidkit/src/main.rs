pub mod guard;
pub mod intel;
pub mod logscan;

fn generate_key(seed: &str) -> String {
    seed.as_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if !paths.is_empty() {
        let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        let journal = concat!(env!("CARGO_MANIFEST_DIR"), "/incidents.log");
        println!(
            "Прочитано {}/{} файлів",
            intel::process_all(&refs, journal),
            refs.len()
        );
        for path in &paths {
            match intel::decode_log(path) {
                Ok(lines) => {
                    for line in lines {
                        println!("{line}");
                    }
                }
                Err(err) => eprintln!("{path}: {err:?}"),
            }
        }
        return;
    }
    let mut node = guard::GuardNode {
        id: "PX-07".into(),
        state: guard::NodeState::Alert(55),
        sensor: Some(guard::SensorReading {
            value: 95.0,
            ts: 7,
            calibration: Some(guard::Calibration { offset: 0.5 }),
        }),
    };
    node.escalate();
    println!("{}", guard::describe(&node));
    println!("{}", guard::sensor_summary(&node));
    println!(
        "{}",
        logscan::decode_fragment(String::from("sector-a4-hotel"))
    );
    println!("{}", logscan::pick_longer_coordinate("50.45N", "30.5234E"));
    let key = generate_key("sidkit test seed");
    println!("{key}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generate_key_is_deterministic() {
        assert_eq!(generate_key("same seed"), generate_key("same seed"));
        assert_ne!(generate_key("same seed"), generate_key("different seed"));
    }

    #[test]
    fn generate_key_hex_encodes_seed_bytes() {
        assert_eq!(generate_key("abc"), "616263");
    }
}
