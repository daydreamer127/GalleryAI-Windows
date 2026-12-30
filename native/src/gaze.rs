// Margin curve adapted from GalleryAI cc55bc5 CompositionRules.gazeSpaceScore.
// Infer head direction only when all three landmarks belong to one face.
pub fn direction(
    faces: &[(f32, f32, f32)],
    points: &[(usize, f32, f32)],
    w: u32,
    h: u32,
) -> Option<(f32, f32)> {
    let &[(cx, cy, size)] = faces else {
        return None;
    };
    let mut locations = [None; 3];
    for &(i, x, y) in points {
        if i > 2 {
            continue;
        }
        if (x - cx * w as f32).abs() > size * 0.5
            || (y - cy * h as f32).abs() > size * 0.5
            || locations[i].replace(x).is_some()
        {
            return None;
        }
    }
    let [Some(nose), Some(a), Some(b)] = locations else {
        return None;
    };
    let span = (a - b).abs();
    let shift = nose - (a + b) * 0.5;
    if span < 0.12 * size || shift.abs() < 0.2 * span {
        return None;
    }
    let sign = shift.signum();
    Some((cx * w as f32 + sign * size * 0.5, sign))
}
pub fn bonus(head: Option<(f32, f32)>, x: u32, width: u32) -> f32 {
    let Some((edge, sign)) = head else { return 0. };
    let u = (edge - x as f32) / width.max(1) as f32;
    let front = if sign < 0. { u } else { 1. - u };
    let value = if front < 0.2 {
        0.1 + 6. * (front - 0.05).max(0.)
    } else {
        1. - 1.5 * (front - 0.4).clamp(0., 0.3)
    };
    4. * (value - 0.5)
}
#[test]
fn margins() {
    let face = [(0.5, 0.5, 40.)];
    let mut p = [(0, 55., 50.), (1, 44., 45.), (2, 56., 45.)];
    let right = direction(&face, &p, 100, 100);
    assert!(bonus(right, 0, 100) > bonus(right, 0, 72));
    p[0].1 = 45.;
    assert_eq!(
        bonus(direction(&face, &p, 100, 100), 28, 72),
        bonus(right, 0, 72)
    );
    p[0].1 = 50.;
    assert_eq!(direction(&face, &p, 100, 100), None);
    assert_eq!(direction(&face, &p[..2], 100, 100), None);
}
