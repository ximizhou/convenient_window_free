use crate::config::{GestureMode, GesturePoint, GestureTemplate, MouseGestureConfig};
use crate::platform::{Point, Rect};

const SAMPLE_COUNT: usize = 64;

#[derive(Clone, Debug)]
pub struct GestureMatch<'a> {
    pub gesture: &'a GestureTemplate,
    pub score: f32,
    pub region: Option<Rect>,
}

// The immutable configuration snapshot and its prepared samples stay together.
// Rebuild only after receiving a new configuration, never during a pointer frame.
pub struct GestureRecognizer {
    config: MouseGestureConfig,
    samples: Vec<PreparedSample>,
}

struct PreparedSample {
    gesture_index: usize,
    points: Vec<GesturePoint>,
    efficiency: f32,
}

impl GestureRecognizer {
    pub fn new(config: MouseGestureConfig) -> Self {
        let mut samples = Vec::new();
        for (gesture_index, gesture) in config.gestures.iter().enumerate() {
            if !gesture.enabled || gesture.mode != GestureMode::Action {
                continue;
            }
            for sample in &gesture.samples {
                if let Some(points) = normalize(sample) {
                    samples.push(PreparedSample {
                        gesture_index,
                        points,
                        efficiency: path_efficiency(sample),
                    });
                }
            }
        }
        Self { config, samples }
    }

    pub fn recognize(&self, points: &[Point]) -> Option<GestureMatch<'_>> {
        let config = &self.config;
        if points.len() < 2 || path_length_pixels(points) < config.min_distance as f32 {
            return None;
        }

        if let Some(region) = rectangle_region(points) {
            if let Some(gesture) = config
                .gestures
                .iter()
                .find(|gesture| gesture.enabled && gesture.mode == GestureMode::RegionScreenshot)
            {
                return Some(GestureMatch {
                    gesture,
                    score: 1.0,
                    region: Some(region),
                });
            }
        }

        if is_circle(points) {
            if let Some(gesture) = config
                .gestures
                .iter()
                .find(|gesture| gesture.enabled && gesture.id == "gesture-circle")
            {
                return Some(GestureMatch {
                    gesture,
                    score: 0.98,
                    region: None,
                });
            }
        }

        let candidate_points = points
            .iter()
            .map(|point| GesturePoint {
                x: point.x as f32,
                y: point.y as f32,
            })
            .collect::<Vec<_>>();
        let candidate = normalize(&candidate_points)?;
        let candidate_efficiency = path_efficiency(&candidate_points);
        let mut best: Option<GestureMatch<'_>> = None;
        for sample in &self.samples {
            let gesture = &config.gestures[sample.gesture_index];
            let template = &sample.points;
            let distance = candidate
                .iter()
                .zip(template.iter())
                .map(|(left, right)| {
                    ((left.x - right.x).powi(2) + (left.y - right.y).powi(2)).sqrt()
                })
                .sum::<f32>()
                / SAMPLE_COUNT as f32;
            let efficiency_penalty = (candidate_efficiency - sample.efficiency).abs() * 0.45;
            let score =
                (1.0 - distance / std::f32::consts::SQRT_2 - efficiency_penalty).clamp(0.0, 1.0);
            if best.as_ref().is_none_or(|current| score > current.score) {
                best = Some(GestureMatch {
                    gesture,
                    score,
                    region: None,
                });
            }
        }
        // UI sensitivity maps to a deliberately conservative similarity floor. The
        // default 72 therefore requires 0.86, leaving unknown strokes cancelled.
        let threshold = 0.5 + config.sensitivity as f32 / 200.0;
        best.filter(|result| result.score >= threshold)
    }
}

pub fn path_length_pixels(points: &[Point]) -> f32 {
    points
        .windows(2)
        .map(|pair| distance_i32(pair[0], pair[1]))
        .sum()
}

pub fn rectangle_region(points: &[Point]) -> Option<Rect> {
    if points.len() < 5 {
        return None;
    }
    let left = points.iter().map(|point| point.x).min()?;
    let top = points.iter().map(|point| point.y).min()?;
    let right = points.iter().map(|point| point.x).max()?;
    let bottom = points.iter().map(|point| point.y).max()?;
    let width = right - left;
    let height = bottom - top;
    if width < 40 || height < 40 {
        return None;
    }
    let diagonal = ((width * width + height * height) as f32).sqrt();
    if distance_i32(points[0], *points.last()?) > diagonal * 0.24 {
        return None;
    }
    let perimeter = (2 * (width + height)) as f32;
    let length = path_length_pixels(points);
    if !(perimeter * 0.72..=perimeter * 1.45).contains(&length) {
        return None;
    }

    let corner_radius = diagonal * 0.14;
    let corners = [
        Point { x: left, y: top },
        Point { x: right, y: top },
        Point {
            x: right,
            y: bottom,
        },
        Point { x: left, y: bottom },
    ];
    if !corners.iter().all(|corner| {
        points
            .iter()
            .any(|point| distance_i32(*corner, *point) <= corner_radius)
    }) {
        return None;
    }

    Some(Rect {
        left,
        top,
        right: right + 1,
        bottom: bottom + 1,
    })
}

fn is_circle(points: &[Point]) -> bool {
    if points.len() < 8 {
        return false;
    }
    let left = points.iter().map(|point| point.x).min().unwrap_or_default();
    let top = points.iter().map(|point| point.y).min().unwrap_or_default();
    let right = points.iter().map(|point| point.x).max().unwrap_or_default();
    let bottom = points.iter().map(|point| point.y).max().unwrap_or_default();
    let width = (right - left) as f32;
    let height = (bottom - top) as f32;
    if width < 36.0 || height < 36.0 || width / height < 0.62 || width / height > 1.62 {
        return false;
    }
    let diagonal = (width * width + height * height).sqrt();
    if distance_i32(points[0], *points.last().unwrap_or(&points[0])) > diagonal * 0.28 {
        return false;
    }
    let expected = std::f32::consts::PI * (width + height) / 2.0;
    let ratio = path_length_pixels(points) / expected.max(1.0);
    (0.82..=1.18).contains(&ratio)
}

fn normalize(points: &[GesturePoint]) -> Option<Vec<GesturePoint>> {
    let resampled = resample(points, SAMPLE_COUNT)?;
    let min_x = resampled
        .iter()
        .map(|point| point.x)
        .fold(f32::INFINITY, f32::min);
    let max_x = resampled
        .iter()
        .map(|point| point.x)
        .fold(f32::NEG_INFINITY, f32::max);
    let min_y = resampled
        .iter()
        .map(|point| point.y)
        .fold(f32::INFINITY, f32::min);
    let max_y = resampled
        .iter()
        .map(|point| point.y)
        .fold(f32::NEG_INFINITY, f32::max);
    let scale = (max_x - min_x).max(max_y - min_y);
    if !scale.is_finite() || scale <= f32::EPSILON {
        return None;
    }
    let center_x = resampled.iter().map(|point| point.x).sum::<f32>() / resampled.len() as f32;
    let center_y = resampled.iter().map(|point| point.y).sum::<f32>() / resampled.len() as f32;
    Some(
        resampled
            .into_iter()
            .map(|point| GesturePoint {
                x: (point.x - center_x) / scale,
                y: (point.y - center_y) / scale,
            })
            .collect(),
    )
}

fn resample(points: &[GesturePoint], count: usize) -> Option<Vec<GesturePoint>> {
    if points.len() < 2
        || points
            .iter()
            .any(|point| !point.x.is_finite() || !point.y.is_finite())
    {
        return None;
    }
    let lengths: Vec<f32> = points
        .windows(2)
        .map(|pair| ((pair[1].x - pair[0].x).powi(2) + (pair[1].y - pair[0].y).powi(2)).sqrt())
        .collect();
    let total: f32 = lengths.iter().sum();
    if total <= f32::EPSILON {
        return None;
    }
    let mut output = Vec::with_capacity(count);
    let mut segment = 0usize;
    let mut traversed = 0.0;
    for index in 0..count {
        let target = total * index as f32 / (count - 1) as f32;
        while segment + 1 < points.len() - 1 && traversed + lengths[segment] < target {
            traversed += lengths[segment];
            segment += 1;
        }
        let segment_length = lengths[segment].max(f32::EPSILON);
        let ratio = ((target - traversed) / segment_length).clamp(0.0, 1.0);
        output.push(GesturePoint {
            x: points[segment].x + (points[segment + 1].x - points[segment].x) * ratio,
            y: points[segment].y + (points[segment + 1].y - points[segment].y) * ratio,
        });
    }
    Some(output)
}

fn distance_i32(left: Point, right: Point) -> f32 {
    let dx = (left.x - right.x) as f32;
    let dy = (left.y - right.y) as f32;
    (dx * dx + dy * dy).sqrt()
}

fn path_efficiency(points: &[GesturePoint]) -> f32 {
    let Some((first, rest)) = points.split_first() else {
        return 0.0;
    };
    let Some(last) = rest.last() else { return 0.0 };
    let displacement = ((last.x - first.x).powi(2) + (last.y - first.y).powi(2)).sqrt();
    let length = points
        .windows(2)
        .map(|pair| ((pair[1].x - pair[0].x).powi(2) + (pair[1].y - pair[0].y).powi(2)).sqrt())
        .sum::<f32>();
    if length <= f32::EPSILON {
        0.0
    } else {
        displacement / length
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MouseGestureConfig;

    #[test]
    fn prepared_templates_preserve_exact_results_across_configuration_changes() {
        let base = MouseGestureConfig::default();
        let mut traces: Vec<Vec<Point>> = vec![vec![], vec![Point { x: 0, y: 0 }]];
        for gesture in &base.gestures {
            for sample in &gesture.samples {
                traces.push(
                    sample
                        .iter()
                        .map(|p| Point {
                            x: (p.x * 400.0) as i32 - 600,
                            y: (p.y * 400.0) as i32 + 100,
                        })
                        .collect(),
                );
            }
        }
        traces.push(vec![
            Point { x: -800, y: 100 },
            Point { x: -200, y: 102 },
            Point { x: -198, y: 500 },
            Point { x: -802, y: 498 },
            Point { x: -800, y: 100 },
        ]);
        traces.push(
            (0..=40)
                .map(|i| {
                    let angle = std::f32::consts::TAU * i as f32 / 40.0;
                    Point {
                        x: (300.0 + angle.cos() * 100.0) as i32,
                        y: (300.0 + angle.sin() * 100.0) as i32,
                    }
                })
                .collect(),
        );
        for seed in 0..160 {
            traces.push(
                (0..(2 + seed % 63))
                    .map(|i| Point {
                        x: i * (3 + seed % 17) - 250,
                        y: (i * (11 + seed) % 71) * (seed % 5) - i * 9,
                    })
                    .collect(),
            );
        }
        for revision in 0..16 {
            let mut config = base.clone();
            config.sensitivity = [0, 20, 50, 72, 100][revision % 5];
            config.min_distance = [5, 30, 100, 400][revision % 4];
            if revision & 1 != 0 {
                config.gestures.reverse();
            }
            if revision & 2 != 0 {
                for (i, gesture) in config.gestures.iter_mut().enumerate() {
                    gesture.enabled = i % 2 == 0;
                }
            }
            if revision & 4 != 0 {
                for gesture in &mut config.gestures {
                    gesture.samples.extend([
                        vec![],
                        vec![GesturePoint { x: 0.0, y: 0.0 }; 3],
                        vec![
                            GesturePoint {
                                x: f32::NAN,
                                y: 1.0
                            };
                            2
                        ],
                        vec![
                            GesturePoint {
                                x: f32::INFINITY,
                                y: 1.0
                            };
                            2
                        ],
                    ]);
                }
            }
            if revision & 8 != 0 {
                let mut tied = config.gestures[0].clone();
                tied.id = "same-sample-later".into();
                tied.name = "Tie must keep the first configured gesture".into();
                config.gestures.push(tied);
            }
            let recognizer = GestureRecognizer::new(config.clone());
            for trace in &traces {
                let expected = recognize_reference(trace, &config);
                let actual = recognizer.recognize(trace);
                assert_eq!(
                    actual
                        .as_ref()
                        .map(|m| (&m.gesture.id, m.score.to_bits(), m.region)),
                    expected
                        .as_ref()
                        .map(|m| (&m.gesture.id, m.score.to_bits(), m.region)),
                    "revision={revision}, trace={trace:?}"
                );
                if let (Some(actual), Some(expected)) = (actual, expected) {
                    assert_eq!(
                        serde_json::to_value(actual.gesture).unwrap(),
                        serde_json::to_value(expected.gesture).unwrap()
                    );
                }
            }
        }
    }

    #[test]
    fn rebuilding_snapshot_applies_sample_order_threshold_enablement_and_actions() {
        let mut config = MouseGestureConfig::default();
        let up = [Point { x: 400, y: 500 }, Point { x: 400, y: 260 }];
        let old = GestureRecognizer::new(config.clone());
        let original = old.recognize(&up).unwrap();
        let mut updated = original.gesture.clone();
        updated.id = "replacement".into();
        updated.name = "Updated action".into();
        updated.action.kind = crate::config::ActionKind::ToggleFloatingStash;
        config.gestures = vec![updated];
        let changed = GestureRecognizer::new(config.clone());
        assert_eq!(changed.recognize(&up).unwrap().gesture.id, "replacement");
        assert_eq!(
            changed.recognize(&up).unwrap().gesture.action.kind,
            crate::config::ActionKind::ToggleFloatingStash
        );
        assert_eq!(old.recognize(&up).unwrap().gesture.id, "gesture-up");
        config.gestures[0].enabled = false;
        assert!(GestureRecognizer::new(config.clone())
            .recognize(&up)
            .is_none());
        config.gestures[0].enabled = true;
        config.gestures[0].samples = vec![vec![
            GesturePoint { x: 0.0, y: 0.0 },
            GesturePoint { x: 0.0, y: 1.0 },
        ]];
        assert!(GestureRecognizer::new(config.clone())
            .recognize(&up)
            .is_none());
        config.gestures = MouseGestureConfig::default().gestures;
        config.min_distance = 500;
        assert!(GestureRecognizer::new(config).recognize(&up).is_none());
    }

    // Frozen uncached algorithm: differential coverage protects exact scoring,
    // precedence and tie-breaking while the production path prepares templates.
    fn recognize_reference<'a>(
        points: &[Point],
        config: &'a MouseGestureConfig,
    ) -> Option<GestureMatch<'a>> {
        if points.len() < 2 || path_length_pixels(points) < config.min_distance as f32 {
            return None;
        }

        if let Some(region) = rectangle_region(points) {
            if let Some(gesture) = config
                .gestures
                .iter()
                .find(|gesture| gesture.enabled && gesture.mode == GestureMode::RegionScreenshot)
            {
                return Some(GestureMatch {
                    gesture,
                    score: 1.0,
                    region: Some(region),
                });
            }
        }

        if is_circle(points) {
            if let Some(gesture) = config
                .gestures
                .iter()
                .find(|gesture| gesture.enabled && gesture.id == "gesture-circle")
            {
                return Some(GestureMatch {
                    gesture,
                    score: 0.98,
                    region: None,
                });
            }
        }

        let candidate_points = points
            .iter()
            .map(|point| GesturePoint {
                x: point.x as f32,
                y: point.y as f32,
            })
            .collect::<Vec<_>>();
        let candidate = normalize(&candidate_points)?;
        let candidate_efficiency = path_efficiency(&candidate_points);
        let mut best: Option<GestureMatch<'a>> = None;
        for gesture in config
            .gestures
            .iter()
            .filter(|gesture| gesture.enabled && gesture.mode == GestureMode::Action)
        {
            for sample in &gesture.samples {
                let Some(template) = normalize(sample) else {
                    continue;
                };
                let distance = candidate
                    .iter()
                    .zip(template.iter())
                    .map(|(left, right)| {
                        ((left.x - right.x).powi(2) + (left.y - right.y).powi(2)).sqrt()
                    })
                    .sum::<f32>()
                    / SAMPLE_COUNT as f32;
                let efficiency_penalty =
                    (candidate_efficiency - path_efficiency(sample)).abs() * 0.45;
                let score = (1.0 - distance / std::f32::consts::SQRT_2 - efficiency_penalty)
                    .clamp(0.0, 1.0);
                if best.as_ref().is_none_or(|current| score > current.score) {
                    best = Some(GestureMatch {
                        gesture,
                        score,
                        region: None,
                    });
                }
            }
        }
        // UI sensitivity maps to a deliberately conservative similarity floor. The
        // default 72 therefore requires 0.86, leaving unknown strokes cancelled.
        let threshold = 0.5 + config.sensitivity as f32 / 200.0;
        best.filter(|result| result.score >= threshold)
    }

    fn recognize(
        points: &[Point],
        config: &MouseGestureConfig,
    ) -> Option<(String, f32, Option<Rect>)> {
        GestureRecognizer::new(config.clone())
            .recognize(points)
            .map(|m| (m.gesture.id.clone(), m.score, m.region))
    }

    #[test]
    fn directional_templates_keep_their_direction() {
        let config = MouseGestureConfig::default();
        let up = [
            Point { x: 400, y: 500 },
            Point { x: 402, y: 390 },
            Point { x: 399, y: 260 },
        ];
        let down = [
            Point { x: 400, y: 260 },
            Point { x: 398, y: 390 },
            Point { x: 401, y: 500 },
        ];
        assert_eq!(recognize(&up, &config).unwrap().0, "gesture-up");
        assert_eq!(recognize(&down, &config).unwrap().0, "gesture-down");
    }

    #[test]
    fn short_or_unknown_strokes_do_not_execute() {
        let config = MouseGestureConfig::default();
        assert!(recognize(&[Point { x: 0, y: 0 }, Point { x: 4, y: 3 }], &config).is_none());
        let zigzag = [
            Point { x: 0, y: 0 },
            Point { x: 100, y: 10 },
            Point { x: 0, y: 20 },
            Point { x: 100, y: 30 },
            Point { x: 0, y: 40 },
        ];
        assert!(recognize(&zigzag, &config).is_none());
        let downward_zigzag = [
            Point { x: 620, y: 400 },
            Point { x: 760, y: 420 },
            Point { x: 620, y: 440 },
            Point { x: 760, y: 460 },
            Point { x: 620, y: 480 },
        ];
        assert!(recognize(&downward_zigzag, &config).is_none());
    }

    #[test]
    fn closed_rectangle_returns_signed_screen_bounds() {
        let points = [
            Point { x: -800, y: 100 },
            Point { x: -200, y: 102 },
            Point { x: -198, y: 500 },
            Point { x: -802, y: 498 },
            Point { x: -800, y: 100 },
        ];
        assert_eq!(
            rectangle_region(&points),
            Some(Rect {
                left: -802,
                top: 100,
                right: -197,
                bottom: 501
            })
        );
        let config = MouseGestureConfig::default();
        let recognizer = GestureRecognizer::new(config);
        let result = recognizer.recognize(&points).unwrap();
        assert_eq!(result.gesture.mode, GestureMode::RegionScreenshot);
        assert!(result.region.is_some());
    }

    #[test]
    fn a_circle_is_not_misclassified_as_a_rectangle() {
        let points: Vec<_> = (0..=40)
            .map(|index| {
                let angle = std::f32::consts::TAU * index as f32 / 40.0;
                Point {
                    x: (300.0 + angle.cos() * 100.0) as i32,
                    y: (300.0 + angle.sin() * 100.0) as i32,
                }
            })
            .collect();
        assert!(rectangle_region(&points).is_none());
        assert_eq!(
            recognize(&points, &MouseGestureConfig::default())
                .unwrap()
                .0,
            "gesture-circle"
        );
    }
}
