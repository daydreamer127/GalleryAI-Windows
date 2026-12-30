// GalleryAI FeedbackMath.kt (MIT). One event per (file, image) in history.

#[derive(Default)]
pub struct Stats {
    views: u32,
    picks: u32,
    sum: u32,
}
impl Stats {
    pub fn add(&mut self, v: i32) {
        self.views += 1;
        if v >= 0 {
            self.picks += 1;
            self.sum += v.min(100) as u32;
        }
    }
    fn weight(&self, prior: f32) -> f32 {
        0.6 + 0.4 * (self.picks as f32 + 5. * prior) / (self.views as f32 + 5.)
    }
}
impl Stats {
    pub fn adjustment(&self, scene: &Self, total: &Self) -> f32 {
        if total.views < 200 {
            return 0.;
        }
        let prior = total.picks as f32 / total.views as f32;
        let bucket = if scene.views >= 8 { scene } else { self };
        (bucket.weight(prior) - (0.6 + 0.4 * prior)) * 0.4
    }
    pub fn amount(&self, limit: f32, near_clip: bool) -> i32 {
        let avg = (150. + self.sum as f32) / (3. + self.picks as f32);
        (avg * if near_clip { 0.7 } else { 1. })
            .clamp(1., limit * 100.)
            .round() as i32
    }
}
#[test]
fn prior_and_cold_start() {
    let mut p = Stats::default();
    assert_eq!(p.amount(1., false), 50);
    for _ in 0..10 {
        p.add(15);
    }
    assert_eq!(p.amount(1., false), 23);
    let mut total = Stats::default();
    for _ in 0..199 {
        total.add(-1)
    }
    assert_eq!(p.adjustment(&p, &total), 0.);
    total.add(10);
    assert!(p.adjustment(&p, &total) > 0.);
}
