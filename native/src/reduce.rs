pub fn linear(rgb: &[u8], w: u32, h: u32, dw: u32, dh: u32) -> Vec<u8> {
    let span = |i: u32, a: u32, b: u32| {
        let at = |x: u32| (x as u64 * a as u64 / b as u64) as u32;
        at(i)..at(i + 1)
    };
    let stride = dw as usize * 6;
    let mut reduced = vec![0; stride * dh as usize];
    let workers = if w as u64 * h as u64 > 4_000_000 {
        std::thread::available_parallelism().map_or(1, |v| v.get().min(8))
    } else {
        1
    };
    let rows = (dh as usize).div_ceil(workers);
    std::thread::scope(|scope| {
        for (block, slice) in reduced.chunks_mut(rows * stride).enumerate() {
            scope.spawn(move || {
                for (index, dst) in slice.chunks_exact_mut(stride).enumerate() {
                    let row = (block * rows + index) as u32;
                    for col in 0..dw {
                        let mut sum = [0u64; 3];
                        let mut count = 0;
                        for y in span(row, h, dh) {
                            for x in span(col, w, dw) {
                                let offset = ((y * w + x) * 6) as usize;
                                for (c, total) in sum.iter_mut().enumerate() {
                                    let i = offset + 2 * c;
                                    *total += u16::from_le_bytes([rgb[i], rgb[i + 1]]) as u64;
                                }
                                count += 1;
                            }
                        }
                        for (k, value) in sum.into_iter().enumerate() {
                            let offset = col as usize * 6 + k * 2;
                            dst[offset..offset + 2]
                                .copy_from_slice(&((value / count) as u16).to_le_bytes())
                        }
                    }
                }
            });
        }
    });
    reduced
}
#[test]
fn odd_edges() {
    let src: Vec<u8> = (1u16..=5).flat_map(|v| v.to_le_bytes().repeat(3)).collect();
    assert_eq!(
        linear(&src, 5, 1, 2, 1),
        [1, 0, 1, 0, 1, 0, 4, 0, 4, 0, 4, 0]
    );
}

#[test]
fn parallel_linear_matches_serial() {
    let (w, h, dw, dh) = (2049usize, 2001usize, 127usize, 96usize);
    let src: Vec<_> = (0..w * h * 6).map(|i| (i % 251) as u8).collect();
    let out = linear(&src, w as u32, h as u32, dw as u32, dh as u32);
    for row in 0..dh {
        for col in 0..dw {
            let mut sums = [0u64; 3];
            let mut n = 0;
            for y in row * h / dh..(row + 1) * h / dh {
                for x in col * w / dw..(col + 1) * w / dw {
                    for (c, sum) in sums.iter_mut().enumerate() {
                        let j = (y * w + x) * 6 + c * 2;
                        *sum += src[j] as u64 + 256 * src[j + 1] as u64;
                    }
                    n += 1;
                }
            }
            for (c, sum) in sums.iter().enumerate() {
                let i = (row * dw + col) * 6 + 2 * c;
                assert_eq!(&out[i..i + 2], &((sum / n) as u16).to_le_bytes());
            }
        }
    }
}
