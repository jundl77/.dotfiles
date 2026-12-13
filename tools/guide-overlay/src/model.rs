use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const MAX_MARKERS: usize = 64;

/// Convert an observed window image into physical desktop coordinates.
/// Screen captures can be downscaled; this is independent of application UI scale.
pub fn map_capture(shape: Shape, image: [i32; 2], window: [i32; 4]) -> Result<Shape, &'static str> {
    if image.iter().any(|v| *v <= 0) || window[2] <= 0 || window[3] <= 0 {
        return Err("Invalid image or window size");
    }
    let sx = f64::from(window[2]) / f64::from(image[0]);
    let sy = f64::from(window[3]) / f64::from(image[1]);
    let point = |x: i32, y: i32| {
        (
            (f64::from(window[0]) + f64::from(x) * sx).round() as i32,
            (f64::from(window[1]) + f64::from(y) * sy).round() as i32,
        )
    };
    Ok(match shape {
        Shape::Circle { x, y, radius } => {
            if (sx - sy).abs() > 0.01 {
                return Err("Use a rectangle for a nonuniformly scaled capture");
            }
            let (x, y) = point(x, y);
            Shape::Circle {
                x,
                y,
                radius: (f64::from(radius) * sx).round() as i32,
            }
        }
        Shape::Rect { x, y, x2, y2 } => {
            let (x, y) = point(x, y);
            let (x2, y2) = point(x2, y2);
            Shape::Rect { x, y, x2, y2 }
        }
        Shape::Arrow { x, y, x2, y2 } => {
            let (x, y) = point(x, y);
            let (x2, y2) = point(x2, y2);
            Shape::Arrow { x, y, x2, y2 }
        }
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    Circle { x: i32, y: i32, radius: i32 },
    Rect { x: i32, y: i32, x2: i32, y2: i32 },
    Arrow { x: i32, y: i32, x2: i32, y2: i32 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marker {
    pub shape: Shape,
    pub label: String,
    pub color: u32,
    pub seconds: f64,
}

impl Marker {
    pub fn validate(&self) -> Result<(), &'static str> {
        let valid_point = |x: i32, y: i32| x.abs_diff(0) <= 100_000 && y.abs_diff(0) <= 100_000;
        let valid_shape = match self.shape {
            Shape::Circle { x, y, radius } => valid_point(x, y) && (1..=10_000).contains(&radius),
            Shape::Rect { x, y, x2, y2 } => {
                valid_point(x, y) && valid_point(x2, y2) && x < x2 && y < y2
            }
            Shape::Arrow { x, y, x2, y2 } => {
                valid_point(x, y) && valid_point(x2, y2) && (x != x2 || y != y2)
            }
        };
        if !valid_shape {
            return Err("Invalid shape geometry");
        }
        if !self.seconds.is_finite() || !(0.0..=3600.0).contains(&self.seconds) {
            return Err("Duration must be 0 to 3600 seconds");
        }
        if self.label.chars().count() > 120 || self.label.chars().any(char::is_control) {
            return Err("Label must be at most 120 printable characters");
        }
        if self.color > 0xffffff || self.color == 0x010203 {
            return Err("Invalid or transparent color");
        }
        Ok(())
    }

    pub fn bounds(&self) -> [i32; 4] {
        let (x, y, x2, y2) = match self.shape {
            Shape::Circle { x, y, radius } => (x - radius, y - radius, x + radius, y + radius),
            Shape::Rect { x, y, x2, y2 } | Shape::Arrow { x, y, x2, y2 } => {
                (x.min(x2), y.min(y2), x.max(x2), y.max(y2))
            }
        };
        // Labels extend horizontally from the shape's left edge.
        [
            x - 22,
            y - 32,
            x2.max(x + self.label.chars().count() as i32 * 18) + 22,
            y2 + 22,
        ]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Add { marker: Marker },
    Clear,
    Halo { enabled: bool },
    Quit,
}

pub struct Entry {
    pub marker: Marker,
    pub expires: Option<Instant>,
}

#[derive(Default)]
pub struct Scene {
    pub entries: Vec<Entry>,
    pub halo: bool,
}

impl Scene {
    pub fn add(&mut self, marker: Marker, now: Instant) -> Result<(), &'static str> {
        marker.validate()?;
        self.expire(now);
        if self.entries.len() >= MAX_MARKERS {
            return Err("Marker limit reached; clear first");
        }
        let expires = if marker.seconds == 0.0 {
            None
        } else {
            Some(now + Duration::from_secs_f64(marker.seconds))
        };
        self.entries.push(Entry { marker, expires });
        Ok(())
    }

    pub fn expire(&mut self, now: Instant) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|entry| entry.expires.is_none_or(|t| t > now));
        self.entries.len() != before
    }

    pub fn next_wake(&self, now: Instant) -> Option<Duration> {
        if self.halo {
            return Some(Duration::from_millis(16));
        }
        self.entries
            .iter()
            .filter_map(|entry| entry.expires)
            .min()
            .map(|deadline| deadline.saturating_duration_since(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn screenshot_mapping_handles_150_percent_scale_and_negative_monitor_origins() {
        let shape = Shape::Rect {
            x: 100,
            y: 200,
            x2: 200,
            y2: 300,
        };
        let mapped = map_capture(shape, [2560, 1440], [-3840, -2160, 3840, 2160]).unwrap();
        assert!(matches!(
            mapped,
            Shape::Rect {
                x: -3690,
                y: -1860,
                x2: -3540,
                y2: -1710
            }
        ));
        let circle = map_capture(
            Shape::Circle {
                x: 800,
                y: 490,
                radius: 50,
            },
            [2560, 1440],
            [0, 0, 3840, 2160],
        )
        .unwrap();
        assert!(matches!(
            circle,
            Shape::Circle {
                x: 1200,
                y: 735,
                radius: 75
            }
        ));
    }
    fn marker(seconds: f64) -> Marker {
        Marker {
            shape: Shape::Rect {
                x: -200,
                y: 30,
                x2: -20,
                y2: 90,
            },
            color: 0x39ffbe,
            label: "Frame".into(),
            seconds,
        }
    }
    #[test]
    fn mixed_lifetimes_expire_exactly_and_leave_idle_runtime_asleep() {
        let now = Instant::now();
        let mut scene = Scene::default();
        scene.add(marker(0.0), now).unwrap();
        scene.add(marker(2.0), now).unwrap();
        scene.add(marker(5.0), now).unwrap();
        assert_eq!(scene.next_wake(now), Some(Duration::from_secs(2)));
        assert!(!scene.expire(now + Duration::from_millis(1999)));
        assert!(scene.expire(now + Duration::from_secs(2)));
        assert_eq!(scene.entries.len(), 2);
        scene.expire(now + Duration::from_secs(5));
        assert_eq!(scene.entries.len(), 1);
        assert_eq!(scene.next_wake(now), None);
        scene.halo = true;
        assert_eq!(scene.next_wake(now), Some(Duration::from_millis(16)));
        scene.halo = false;
        assert_eq!(scene.next_wake(now), None);
    }
    #[test]
    fn invalid_commands_leave_scene_unchanged() {
        let now = Instant::now();
        let mut scene = Scene::default();
        scene.add(marker(0.0), now).unwrap();
        for seconds in [f64::NAN, f64::INFINITY, -1.0, 3601.0] {
            assert!(scene.add(marker(seconds), now).is_err());
        }
        let mut bad = marker(1.0);
        bad.shape = Shape::Circle {
            x: i32::MIN,
            y: 0,
            radius: 5,
        };
        assert!(scene.add(bad, now).is_err());
        assert_eq!(scene.entries.len(), 1);
    }
    #[test]
    fn capacity_is_bounded_and_expired_entries_release_capacity() {
        let now = Instant::now();
        let mut scene = Scene::default();
        for _ in 0..MAX_MARKERS {
            scene.add(marker(1.0), now).unwrap();
        }
        assert!(scene.add(marker(1.0), now).is_err());
        assert!(scene.add(marker(1.0), now + Duration::from_secs(1)).is_ok());
        assert_eq!(scene.entries.len(), 1);
    }
}
