pub fn next(
    selected: usize,
    visible: std::ops::Range<usize>,
    len: usize,
    missing: impl Fn(usize) -> bool,
) -> Option<usize> {
    std::iter::once(selected)
        .chain(visible)
        .chain(0..len)
        .find(|&i| i < len && missing(i))
}

#[test]
fn selection_then_viewport_then_background() {
    let mut ready = [false; 7];
    for expected in [6, 2, 3, 4, 5, 0, 1] {
        let i = next(6, 2..6, 7, |n| !ready[n]).unwrap();
        assert_eq!(i, expected);
        ready[i] = true;
    }
    assert_eq!(next(6, 6..8, 7, |n| !ready[n]), None);
}
#[test]
fn switching_to_shorter_list_is_bounded() {
    assert_eq!(next(83, 76..90, 3, |i| i == 2), Some(2));
    assert_eq!(next(0, 0..1, 0, |_| panic!()), None);
}

pub fn jtl_edge(scale: f32) -> u32 {
    if scale <= 1.25 { 256 } else { 512 }
}
#[test]
fn jtl_uses_native_proxy_sizes() {
    assert_eq!(
        [1., 1.25, 1.5, 1.75, 2.].map(jtl_edge),
        [256, 256, 512, 512, 512]
    );
}
