use serde_json::Value;
use serde_json::json;

pub(super) const TOPIC: &str = "hypr.rise";
const EVENT: &[u8] = b"smoothierise>>";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RiseEvent {
    serial: u64,
    fingers: u32,
    with_super: bool,
    travel_mm: f64,
    lifted_at_mm_s: Option<f64>,
}

impl RiseEvent {
    pub(super) fn heard(line: &[u8]) -> Option<RiseEvent> {
        let said = str::from_utf8(line.strip_prefix(EVENT)?).ok()?.trim_end();
        let fields: Vec<&str> = said.split(',').collect();
        let (serial, fingers, with_super, travel, speed) = match fields[..] {
            ["move", serial, fingers, with_super, travel] => {
                (serial, fingers, with_super, travel, None)
            }
            ["end", serial, fingers, with_super, travel, speed] => {
                (serial, fingers, with_super, travel, Some(speed))
            }
            _ => return None,
        };
        Some(RiseEvent {
            serial: serial.parse().ok()?,
            fingers: fingers.parse().ok()?,
            with_super: with_super == "1",
            travel_mm: travel.parse().ok()?,
            lifted_at_mm_s: speed.map(str::parse).transpose().ok()?,
        })
    }

    pub(super) fn replaces(&self, earlier: &RiseEvent) -> bool {
        self.serial == earlier.serial
            && self.lifted_at_mm_s.is_none()
            && earlier.lifted_at_mm_s.is_none()
    }

    pub(super) fn json(&self) -> Value {
        let phase = if self.lifted_at_mm_s.is_some() {
            "end"
        } else {
            "move"
        };
        json!({
            "phase": phase,
            "fingers": self.fingers,
            "travel": self.travel_mm,
            "speed": self.lifted_at_mm_s,
            "super": self.with_super,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(line: &str) -> RiseEvent {
        RiseEvent::heard(line.as_bytes()).expect("a smoothierise line")
    }

    #[test]
    fn a_move_says_how_far_the_fingers_went() {
        assert_eq!(
            heard("smoothierise>>move,3,4,0,12.250\n").json(),
            json!({"phase": "move", "fingers": 4, "travel": 12.25, "speed": null, "super": false})
        );
    }

    #[test]
    fn an_end_says_how_fast_they_left() {
        assert_eq!(
            heard("smoothierise>>end,3,4,1,-30.000,-140.5").json(),
            json!({"phase": "end", "fingers": 4, "travel": -30.0, "speed": -140.5, "super": true})
        );
    }

    #[test]
    fn lines_that_say_something_else_are_not_heard() {
        for line in [
            "smoothierise>>move,3,4,0,far",
            "smoothierise>>move,3,4,0",
            "smoothierise>>end,3,4,0,12.0",
            "smoothierise>>spin,3,4,0,12.0",
            "smoothieswipe>>end,eDP-1",
        ] {
            assert_eq!(RiseEvent::heard(line.as_bytes()), None, "{line}");
        }
    }

    #[test]
    fn only_a_move_of_the_same_rise_replaces_a_move() {
        let first = heard("smoothierise>>move,3,4,0,1.0");
        assert!(heard("smoothierise>>move,3,4,0,2.0").replaces(&first));
        assert!(!heard("smoothierise>>move,4,4,0,2.0").replaces(&first));
        assert!(!heard("smoothierise>>end,3,4,0,2.0,9.0").replaces(&first));
    }
}
