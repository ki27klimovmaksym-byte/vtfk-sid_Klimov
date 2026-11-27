#[derive(Debug, PartialEq)]
pub enum NodeState {
    Idle,
    Alert(u8),
    Locked(String),
}

pub struct GuardNode {
    pub id: String,
    pub state: NodeState,
    pub sensor: Option<SensorReading>,
}

pub fn describe(node: &GuardNode) -> String {
    match &node.state {
        NodeState::Idle => format!("Вузол {} неактивний.", node.id),
        NodeState::Alert(level) => format!("Вузол {} у тривозі, рівень {level}.", node.id),
        NodeState::Locked(code) => format!("Вузол {} заблокований, код {code}.", node.id),
    }
}

impl GuardNode {
    pub fn escalate(&mut self) {
        match &mut self.state {
            NodeState::Idle => self.state = NodeState::Alert(10),
            NodeState::Alert(level) => *level = level.saturating_add(20).min(100),
            NodeState::Locked(_) => {}
        }
    }

    pub fn lock(&mut self, code: String) {
        self.state = NodeState::Locked(code);
    }
}

pub struct SensorReading {
    /// Відсотковий показник: фізично допустимий діапазон 0..=100.
    pub value: f64,
    pub ts: u64,
    pub calibration: Option<Calibration>,
}

pub struct Calibration {
    pub offset: f64,
}

pub fn sensor_summary(node: &GuardNode) -> String {
    match &node.sensor {
        None => "Сенсор не підключений".into(),
        Some(reading) => {
            if !reading.value.is_finite() || !(0.0..=100.0).contains(&reading.value) {
                return "Некоректний показник сенсора".into();
            }
            let calib = match &reading.calibration {
                Some(c) => {
                    if !c.offset.is_finite() {
                        return "Некоректне калібрування сенсора".into();
                    }
                    format!(", калібр {:+.1}", c.offset)
                }
                None => String::new(),
            };
            if reading.value > 90.0 {
                format!("КРИТИЧНО: {:.1} о {}{}", reading.value, reading.ts, calib)
            } else {
                format!("Показник {:.1} о {}{}", reading.value, reading.ts, calib)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn describe_reports_state() {
        let idle = GuardNode {
            id: "PX-01".into(),
            state: NodeState::Idle,
            sensor: None,
        };
        assert_eq!(describe(&idle), "Вузол PX-01 неактивний.");
        let alert = GuardNode {
            id: "PX-02".into(),
            state: NodeState::Alert(42),
            sensor: None,
        };
        assert_eq!(describe(&alert), "Вузол PX-02 у тривозі, рівень 42.");
        let locked = GuardNode {
            id: "PX-03".into(),
            state: NodeState::Locked("L-9".into()),
            sensor: None,
        };
        assert_eq!(describe(&locked), "Вузол PX-03 заблокований, код L-9.");
    }

    fn node(state: NodeState) -> GuardNode {
        GuardNode {
            id: "PX-07".into(),
            state,
            sensor: None,
        }
    }
    #[test]
    fn transitions_and_limits() {
        let mut n = node(NodeState::Idle);
        n.escalate();
        assert_eq!(n.state, NodeState::Alert(10));
        n.state = NodeState::Alert(55);
        n.escalate();
        assert_eq!(n.state, NodeState::Alert(75));
        n.escalate();
        n.escalate();
        assert_eq!(n.state, NodeState::Alert(100));
        n.state = NodeState::Alert(255);
        n.escalate();
        assert_eq!(n.state, NodeState::Alert(100));
        for state in [
            NodeState::Idle,
            NodeState::Alert(55),
            NodeState::Locked("old".into()),
        ] {
            n.state = state;
            n.lock("L-9".into());
            n.escalate();
            assert_eq!(n.state, NodeState::Locked("L-9".into()));
        }
    }
    #[test]
    fn nested_options_and_sensor_boundaries() {
        let mut n = node(NodeState::Idle);
        assert_eq!(sensor_summary(&n), "Сенсор не підключений");
        n.sensor = Some(SensorReading {
            value: 90.0,
            ts: 7,
            calibration: None,
        });
        assert_eq!(sensor_summary(&n), "Показник 90.0 о 7");
        n.sensor = Some(SensorReading {
            value: 91.0,
            ts: 8,
            calibration: Some(Calibration { offset: -1.0 }),
        });
        assert_eq!(sensor_summary(&n), "КРИТИЧНО: 91.0 о 8, калібр -1.0");
        for value in [-1.0, 101.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            n.sensor = Some(SensorReading {
                value,
                ts: 0,
                calibration: None,
            });
            assert_eq!(sensor_summary(&n), "Некоректний показник сенсора");
        }
        for value in [0.0, 100.0] {
            n.sensor = Some(SensorReading {
                value,
                ts: 0,
                calibration: None,
            });
            assert!(!sensor_summary(&n).starts_with("Некоректний"));
        }
        n.sensor = Some(SensorReading {
            value: 50.0,
            ts: 0,
            calibration: Some(Calibration { offset: f64::NAN }),
        });
        assert_eq!(sensor_summary(&n), "Некоректне калібрування сенсора");
    }
}
