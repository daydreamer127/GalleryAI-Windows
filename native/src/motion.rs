use std::{cell::Cell, time::Instant};

#[derive(Clone, Copy)]
struct Slide {
    from: f32,
    to: f32,
    start: Instant,
}

impl Slide {
    fn sample(self, now: Instant) -> f32 {
        let t = now.duration_since(self.start).as_secs_f32();
        // Closed form of a critically damped spring. No overshoot into the next slot.
        if t >= 0.245 {
            return self.to;
        }
        let x = t * 36.;
        self.to + (self.from - self.to) * (1. + x) * (-x).exp()
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Group {
    Workspace,
    Editor,
    Display,
    Ratios,
    Engines,
}

#[derive(Default)]
pub struct Track(Cell<Option<Slide>>, Cell<usize>);

impl Track {
    // Store positions in slots so resizing a rail never invalidates the animation.
    pub fn slot(&self, index: usize, columns: usize, now: Instant) -> (f32, bool) {
        let row = index / columns;
        if self.1.replace(row) != row {
            self.0.set(None);
        }
        self.position(index % columns, now)
    }

    fn position(&self, index: usize, now: Instant) -> (f32, bool) {
        let to = index as f32;
        let mut slide = self.0.get().unwrap_or(Slide {
            from: to,
            to,
            start: now,
        });
        let current = slide.sample(now);
        if slide.to != to {
            slide = Slide {
                from: current,
                to,
                start: now,
            };
        }
        self.0.set(Some(slide));
        if (to - current).abs() < 0.001 {
            (to, false)
        } else {
            (current, true)
        }
    }
}

#[test]
fn first_frame_and_reversal_are_continuous() {
    let track = Track::default();
    let t = Instant::now();
    assert_eq!(track.position(2, t), (2., false));
    assert_eq!(track.position(0, t), (2., true));
    let mid = t + std::time::Duration::from_millis(75);
    let x = track.position(0, mid);
    assert!(x.0 > 0. && x.0 < 2.);
    assert_eq!(track.position(1, mid), x);
    assert_eq!(
        track.position(1, mid + std::time::Duration::from_millis(250)),
        (1., false)
    );
}

#[test]
fn crossing_rows_snaps_then_slides_within_the_new_row() {
    let track = Track::default();
    let t = Instant::now();
    assert_eq!(track.slot(2, 3, t), (2., false));
    assert_eq!(track.slot(3, 3, t), (0., false));
    assert_eq!(track.slot(4, 3, t), (0., true));
}

pub fn hit_slot(x: f32, width: f32, count: usize) -> usize {
    ((x / width * count as f32) as usize).min(count - 1)
}

#[test]
fn shared_track_includes_padding_and_respects_fractional_width() {
    for (x, slot) in [
        (-2., 0),
        (66.8, 0),
        (66.9, 1),
        (133., 1),
        (134., 2),
        (204., 2),
    ] {
        assert_eq!(hit_slot(x, 200.5, 3), slot);
    }
    assert_eq!(hit_slot(120., 240., 2), 1);
}

#[derive(Default)]
pub struct Feedback {
    pub hover: Option<(usize, Instant)>,
    pub leave: Option<(usize, Instant, f32)>,
    pub press: Option<(usize, Instant)>,
}
impl Feedback {
    pub fn enter(&mut self, id: usize, inside: bool) {
        let now = Instant::now();
        if inside {
            self.hover = Some((id, now));
        } else if self.hover.is_some_and(|(n, _)| n == id) {
            self.leave = Some((id, now, self.amount(id).0));
            self.hover = None;
        }
    }
    pub fn amount(&self, id: usize) -> (f32, f32) {
        let progress = |t: Instant, ms: f32| (t.elapsed().as_secs_f32() * 1000. / ms).min(1.);
        let lift = if let Some((_, t)) = self.hover.filter(|v| v.0 == id) {
            1. - (1. - progress(t, 120.)).powi(3)
        } else if let Some((_, t, v)) = self.leave.filter(|v| v.0 == id) {
            v * (1. - progress(t, 120.)).powi(2)
        } else {
            0.
        };
        let down = self.press.filter(|v| v.0 == id).map_or(0., |(_, t)| {
            let t = progress(t, 160.);
            4. * t * (1. - t)
        });
        (lift, down)
    }
    pub fn moving(&self) -> bool {
        self.hover.is_some_and(|v| v.1.elapsed().as_millis() < 120)
            || self.leave.is_some_and(|v| v.1.elapsed().as_millis() < 120)
            || self.press.is_some_and(|v| v.1.elapsed().as_millis() < 160)
    }
}

#[test]
fn spring_stays_in_bounds_and_settles() {
    let t = Instant::now();
    let track = Track::default();
    track.position(0, t);
    track.position(2, t);
    let mut last = 0.;
    for i in 0..=250 {
        let (x, _) = track.position(2, t + std::time::Duration::from_millis(i));
        assert!(x >= last && x <= 2.);
        last = x;
    }
    assert_eq!(last, 2.);
}

// Stretch symmetrically between detents. This depends only on position so
// a reversal never resets width or changes the track's hit targets.
pub fn indicator(position: f32, count: f32) -> (f32, f32) {
    let p = position.clamp(0., (count - 1.).max(0.));
    let half = (p.fract() * (1. - p.fract()) * 0.32)
        .min(p)
        .min(count - 1. - p);
    ((p - half) / count, (1. + 2. * half) / count)
}

#[test]
fn indicator_stays_inside_track_at_every_refresh_rate() {
    for n in 1..=5 {
        for i in 0..=(n - 1) * 1000 {
            let (x, w) = indicator(i as f32 / 1000., n as f32);
            assert!(x >= 0. && x + w <= 1.000001);
            if i % 1000 == 0 {
                assert_eq!(w, 1. / n as f32);
            }
        }
    }
}
