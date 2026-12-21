//! Turns raw pointer positions into map gestures. Fed with "these fingers are down now"
//! snapshots, so it does not depend on any platform's event vocabulary. Times are seconds.

pub type Point = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// First finger landed.
    Press(Point),
    Tap(Point),
    DoubleTap(Point),
    /// One-finger pan by a delta.
    Drag(f32, f32),
    /// The panning finger lifted with this velocity (px/s).
    Release(f32, f32),
    Pinch { focus: Point, scale: f32, dx: f32, dy: f32 },
    /// Double-tap, keep the finger down and slide: one-thumb zoom about `focus`.
    ZoomDrag { focus: Point, scale: f32 },
    /// The finger rested without moving.
    LongPress(Point),
    /// Finger movement after a long press, and its release.
    Hold(Point),
    HoldEnd(Point),
    Cancel,
}

#[derive(Clone, Copy, Debug)]
enum State {
    Idle,
    Pressed { start: Point, since: f64, second_tap: bool },
    Dragging { last: Point },
    ZoomDragging { focus: Point, last_y: f32 },
    Pinching { a: Point, b: Point },
    Holding { last: Point },
}

const LONG_PRESS_S: f64 = 0.45;
const DOUBLE_TAP_S: f64 = 0.3;
/// Sliding the thumb this many slop lengths doubles or halves the zoom.
const ZOOM_DRAG_SLOPS: f32 = 12.0;

pub struct Recognizer {
    /// Movement below this many px still counts as a tap.
    slop: f32,
    state: State,
    last_tap: Option<(Point, f64)>,
    /// Recent drag positions for the fling velocity.
    trail: Vec<(Point, f64)>,
}

fn distance(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

impl Recognizer {
    pub fn new(slop: f32) -> Self {
        Self { slop, state: State::Idle, last_tap: None, trail: Vec::new() }
    }

    /// When `poll` should be called even if no touch event arrives.
    pub fn deadline(&self) -> Option<f64> {
        match self.state {
            State::Pressed { since, second_tap: false, .. } => Some(since + LONG_PRESS_S),
            _ => None,
        }
    }

    pub fn poll(&mut self, time: f64) -> Option<Gesture> {
        let State::Pressed { start, .. } = self.state else { return None };
        (time >= self.deadline()?).then(|| {
            self.state = State::Holding { last: start };
            Gesture::LongPress(start)
        })
    }

    pub fn cancel(&mut self) -> Gesture {
        self.state = State::Idle;
        Gesture::Cancel
    }

    /// `points` are the fingers on the screen after the event, in stable order.
    pub fn touch(&mut self, points: &[Point], time: f64) -> Option<Gesture> {
        let (gesture, next) = match (self.state, points) {
            (State::Idle, []) => (None, State::Idle),
            (State::Pressed { start, second_tap: false, .. }, []) => {
                self.last_tap = Some((start, time));
                (Some(Gesture::Tap(start)), State::Idle)
            }
            (State::Pressed { start, second_tap: true, .. }, []) => (Some(Gesture::DoubleTap(start)), State::Idle),
            (State::Dragging { .. }, []) => {
                let (vx, vy) = self.velocity(time);
                (Some(Gesture::Release(vx, vy)), State::Idle)
            }
            (State::Holding { last }, []) => (Some(Gesture::HoldEnd(last)), State::Idle),
            (_, []) => (None, State::Idle),

            (State::Idle, [p]) => {
                let second_tap = self.last_tap.take().is_some_and(|(at, t)| time - t < DOUBLE_TAP_S && distance(at, *p) < 4.0 * self.slop);
                (Some(Gesture::Press(*p)), State::Pressed { start: *p, since: time, second_tap })
            }
            (State::Pressed { start, second_tap, .. }, [p]) if distance(start, *p) > self.slop => {
                if second_tap {
                    (None, State::ZoomDragging { focus: start, last_y: p.1 })
                } else {
                    self.trail.clear();
                    self.trail.push((*p, time));
                    (Some(Gesture::Drag(p.0 - start.0, p.1 - start.1)), State::Dragging { last: *p })
                }
            }
            (State::Pressed { .. }, [_]) => (None, self.state),
            (State::Dragging { last }, [p]) => {
                self.trail.push((*p, time));
                self.trail.retain(|(_, t)| time - t < 0.1);
                (Some(Gesture::Drag(p.0 - last.0, p.1 - last.1)), State::Dragging { last: *p })
            }
            (State::ZoomDragging { focus, last_y }, [p]) => {
                let scale = 2f32.powf((p.1 - last_y) / (ZOOM_DRAG_SLOPS * self.slop));
                (Some(Gesture::ZoomDrag { focus, scale }), State::ZoomDragging { focus, last_y: p.1 })
            }
            // One finger of a pinch lifted: carry on panning from where the other one is.
            (State::Pinching { .. }, [p]) => {
                self.trail.clear();
                (None, State::Dragging { last: *p })
            }
            (State::Holding { .. }, [p, ..]) => (Some(Gesture::Hold(*p)), State::Holding { last: *p }),

            (State::Pinching { a, b }, [p, q, ..]) => {
                let (old, new) = (((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0));
                let scale = distance(*p, *q).max(1.0) / distance(a, b).max(1.0);
                (Some(Gesture::Pinch { focus: new, scale, dx: new.0 - old.0, dy: new.1 - old.1 }), State::Pinching { a: *p, b: *q })
            }
            (_, [p, q, ..]) => (None, State::Pinching { a: *p, b: *q }),
        };
        self.state = next;
        gesture
    }

    fn velocity(&self, time: f64) -> (f32, f32) {
        match (self.trail.first(), self.trail.last()) {
            (Some((from, t0)), Some((to, t1))) if t1 - t0 > 0.01 && time - t1 < 0.05 => {
                let dt = (t1 - t0) as f32;
                ((to.0 - from.0) / dt, (to.1 - from.1) / dt)
            }
            _ => (0.0, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Gesture::*;
    use super::*;

    fn run(events: &[(&[Point], f64)]) -> Vec<Gesture> {
        let mut r = Recognizer::new(10.0);
        events.iter().filter_map(|(points, time)| r.poll(*time).or(r.touch(points, *time))).collect()
    }

    #[test]
    fn tap_tolerates_a_little_jitter() {
        let p = (100.0, 200.0);
        assert_eq!(run(&[(&[p], 0.0), (&[(104.0, 203.0)], 0.05), (&[], 0.1)]), [Press(p), Tap(p)]);
    }

    #[test]
    fn two_quick_taps_are_a_double_tap_but_slow_or_distant_ones_are_not() {
        let p = (100.0, 200.0);
        assert_eq!(run(&[(&[p], 0.0), (&[], 0.05), (&[p], 0.2), (&[], 0.25)]), [Press(p), Tap(p), Press(p), DoubleTap(p)]);
        assert_eq!(run(&[(&[p], 0.0), (&[], 0.05), (&[p], 0.6), (&[], 0.65)]), [Press(p), Tap(p), Press(p), Tap(p)]);
        let far = (300.0, 200.0);
        assert_eq!(run(&[(&[p], 0.0), (&[], 0.05), (&[far], 0.2), (&[], 0.25)]), [Press(p), Tap(p), Press(far), Tap(far)]);
    }

    #[test]
    fn drag_reports_every_pixel_and_ends_with_a_fling_velocity() {
        let gestures = run(&[(&[(0.0, 0.0)], 0.0), (&[(30.0, 0.0)], 0.02), (&[(60.0, 0.0)], 0.04), (&[(90.0, 0.0)], 0.06), (&[], 0.07)]);
        assert_eq!(gestures[..4], [Press((0.0, 0.0)), Drag(30.0, 0.0), Drag(30.0, 0.0), Drag(30.0, 0.0)]);
        let Release(vx, vy) = gestures[4] else { panic!("{gestures:?}") };
        assert!((vx - 1500.0).abs() < 1.0 && vy == 0.0);
    }

    #[test]
    fn a_finger_that_stops_before_lifting_does_not_fling() {
        let gestures = run(&[(&[(0.0, 0.0)], 0.0), (&[(50.0, 0.0)], 0.02), (&[(90.0, 0.0)], 0.04), (&[], 0.5)]);
        assert_eq!(gestures.last(), Some(&Release(0.0, 0.0)));
    }

    #[test]
    fn pinch_scales_about_the_midpoint_then_hands_over_to_one_finger() {
        let gestures = run(&[
            (&[(100.0, 100.0)], 0.0),
            (&[(100.0, 100.0), (200.0, 100.0)], 0.01),
            (&[(50.0, 120.0), (250.0, 120.0)], 0.02),
            (&[(250.0, 120.0)], 0.03),
            (&[(260.0, 120.0)], 0.04),
        ]);
        assert_eq!(gestures, [Press((100.0, 100.0)), Pinch { focus: (150.0, 120.0), scale: 2.0, dx: 0.0, dy: 20.0 }, Drag(10.0, 0.0)]);
    }

    #[test]
    fn resting_finger_becomes_a_hold_that_tracks_until_release() {
        let p = (100.0, 200.0);
        let gestures = run(&[(&[p], 0.0), (&[p], 0.5), (&[(150.0, 200.0)], 0.6), (&[], 0.7)]);
        assert_eq!(gestures, [Press(p), LongPress(p), Hold((150.0, 200.0)), HoldEnd((150.0, 200.0))]);
    }

    #[test]
    fn double_tap_and_slide_zooms_with_one_thumb() {
        let p = (100.0, 200.0);
        let gestures = run(&[(&[p], 0.0), (&[], 0.05), (&[p], 0.2), (&[(100.0, 215.0)], 0.25), (&[(100.0, 335.0)], 0.3), (&[], 0.35)]);
        assert_eq!(gestures, [Press(p), Tap(p), Press(p), ZoomDrag { focus: p, scale: 2.0 }]);
    }

    #[test]
    fn deadline_exists_only_while_a_first_press_rests() {
        let mut r = Recognizer::new(10.0);
        assert_eq!(r.deadline(), None);
        r.touch(&[(0.0, 0.0)], 1.0);
        assert_eq!(r.deadline(), Some(1.45));
        r.touch(&[(50.0, 0.0)], 1.1);
        assert_eq!(r.deadline(), None);
    }
}
