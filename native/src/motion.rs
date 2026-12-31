use std::{cell::Cell, time::Instant};

#[derive(Clone, Copy)]
struct Slide {
    from: f32,
    to: f32,
    start: Instant,
}

impl Slide {
    fn sample(self, now: Instant) -> f32 {
        let t = (now.duration_since(self.start).as_secs_f32() / 0.245).min(1.);
        self.from + (self.to - self.from) * t * t * (3. - 2. * t)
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
