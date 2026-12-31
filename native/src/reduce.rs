use std::sync::{Arc, Mutex};

/// Decoder output is immutable. A proxy cannot outlive the cached frame
/// unless a render is still using it. No DCP, crop or Look is baked in.
pub struct Decoded {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
    offset: usize,
    proxy: Mutex<Option<(u32, u32, Arc<Vec<u8>>)>>,
}
impl Decoded {
    pub fn parse(bytes: Vec<u8>, modern: bool) -> std::io::Result<Self> {
        let (magic, offset) = if modern { (b"RAW2", 44) } else { (b"RAW1", 24) };
        if bytes.len() < offset || &bytes[..4] != magic {
            return Err(std::io::Error::other("RAW 解码头异常"));
        }
        let width = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        let height = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        let count = u64::from(width) * u64::from(height);
        if !(1..=110_000_000).contains(&count) || bytes.len() != offset + count as usize * 6 {
            return Err(std::io::Error::other("RAW 尺寸或数据长度异常"));
        }
        Ok(Self {
            width,
            height,
            bytes,
            offset,
            proxy: Mutex::new(None),
        })
    }
    pub fn pixels(&self) -> &[u8] {
        &self.bytes[self.offset..]
    }
    pub fn proxy(&self, w: u32, h: u32, budget: usize) -> Arc<Vec<u8>> {
        let mut slot = self.proxy.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((dw, dh, buf)) = slot.as_ref()
            && (*dw, *dh) == (w, h)
        {
            return Arc::clone(buf);
        }
        slot.take();
        let buf = Arc::new(linear(self.pixels(), self.width, self.height, w, h));
        if buf.len() <= 32 << 20 && self.bytes.len() + buf.len() <= budget {
            *slot = Some((w, h, Arc::clone(&buf)));
        }
        buf
    }
}

#[test]
fn rejects_truncated_and_mismatched_frames() {
    for (modern, magic, len) in [(true, b"RAW2", 44), (false, b"RAW1", 24)] {
        let mut b = vec![0; len + 6];
        b[..4].copy_from_slice(magic);
        assert!(Decoded::parse(b.clone(), modern).is_err());
        b[4] = 1;
        b[8] = 1;
        assert!(Decoded::parse(b.clone(), modern).is_ok());
        assert!(Decoded::parse(b.clone(), !modern).is_err());
        b.pop();
        assert!(Decoded::parse(b, modern).is_err());
    }
}

#[test]
fn shares_only_matching_proxies_and_respects_budget() {
    let mut bytes = vec![0; 44];
    bytes[..4].copy_from_slice(b"RAW2");
    bytes[4] = 7;
    bytes[8] = 5;
    bytes.extend(0..210u8);
    let second = Decoded::parse(bytes.clone(), true).unwrap();
    let frame = Decoded::parse(bytes, true).unwrap();
    let a = frame.proxy(3, 2, 1024);
    assert_eq!(*a, linear(frame.pixels(), 7, 5, 3, 2));
    assert!(Arc::ptr_eq(&a, &frame.proxy(3, 2, 1024)));
    assert!(!Arc::ptr_eq(&a, &second.proxy(3, 2, 1024)));
    assert_eq!(frame.proxy(2, 1, 1024).len(), 12);
    assert!(!Arc::ptr_eq(&a, &frame.proxy(3, 2, 1024)));
    assert!(!Arc::ptr_eq(&frame.proxy(2, 1, 0), &frame.proxy(2, 1, 0)));
}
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
