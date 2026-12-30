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
    fn lift(&self, prior: f32) -> f32 {
        (self.picks as f32 - prior * self.views as f32) / (self.views as f32 + 12.)
    }
    pub fn adjustment(&self, scene: &Self, total: &Self) -> f32 {
        let prior = (total.picks as f32 + 1.) / (total.views as f32 + 2.);
        0.06 * self.lift(prior) + 0.09 * scene.lift(prior)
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
    assert!(p.adjustment(&p, &total) > 0. && p.adjustment(&p, &total) < 0.15);
    total.add(10);
    assert!(p.adjustment(&p, &total) > 0.);
}
