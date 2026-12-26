// SPDX-License-Identifier: GPL-2.0-or-later
//! The previews of the dither patterns: one small gradient with a circle, in black and white.
use cairo::{Format, ImageSurface};

const W: usize = 64;
const H: usize = 36;
const B8: [u8; 64] = [
    0, 32, 8, 40, 2, 34, 10, 42, 48, 16, 56, 24, 50, 18, 58, 26, 12, 44, 4, 36, 14, 46, 6, 38, 60, 28, 52, 20, 62, 30, 54, 22,
    3, 35, 11, 43, 1, 33, 9, 41, 51, 19, 59, 27, 49, 17, 57, 25, 15, 47, 7, 39, 13, 45, 5, 37, 63, 31, 55, 23, 61, 29, 53, 21,
];

fn picture() -> Vec<f64> {
    let (w, h) = (W as f64, H as f64);
    (0..W * H).map(|i| {
        let (x, y) = ((i % W) as f64, (i / W) as f64);
        let (dx, dy) = ((x - w * 0.7) / (h * 0.42), (y - h * 0.48) / (h * 0.42));
        let d = (dx * dx + dy * dy).sqrt();
        (x / (w - 1.0) * 0.9 + if d < 1.0 { (1.0 - d * d) * 0.45 } else { 0.0 }).clamp(0.0, 1.0)
    }).collect()
}

/// error diffusion in a shuffled order, always the same one
fn dizzy(val: &[f64]) -> Vec<bool> {
    let n = W * H;
    let (mut v, mut out, mut done) = (val.to_vec(), vec![false; n], vec![false; n]);
    let (mut order, mut r): (Vec<usize>, u64) = ((0..n).collect(), 7);
    for i in (1..n).rev() {
        r = r * 16807 % 2147483647;
        order.swap(i, (r as f64 / 2147483647.0 * (i + 1) as f64) as usize);
    }
    for p in order {
        let (x, y) = ((p % W) as i32, (p / W) as i32);
        out[p] = v[p] >= 0.5;
        done[p] = true;
        let e = v[p] - f64::from(out[p]);
        let near: Vec<usize> = (-1..=1).flat_map(|oy| (-1..=1).map(move |ox| (x + ox, y + oy)))
            .filter(|&(a, b)| (0..W as i32).contains(&a) && (0..H as i32).contains(&b))
            .map(|(a, b)| b as usize * W + a as usize).filter(|&q| !done[q]).collect();
        for &q in &near {
            v[q] += e / near.len() as f64;
        }
    }
    out
}

fn surface(bits: &[bool]) -> Option<ImageSurface> {
    let mut s = ImageSurface::create(Format::Rgb24, W as i32, H as i32).ok()?;
    let stride = s.stride() as usize;
    {
        let mut d = s.data().ok()?;
        for (i, b) in bits.iter().enumerate() {
            d[(i / W) * stride + (i % W) * 4..][..3].fill(if *b { 255 } else { 17 });
        }
    }
    Some(s)
}

/// off, Bayer, blue, dizzy; made once
pub fn previews() -> Vec<ImageSurface> {
    thread_local!(static MADE: Vec<ImageSurface> = {
        let val = picture();
        let fr = |v: f64| v - v.floor();
        let mk = |th: &dyn Fn(usize, usize) -> f64| (0..W * H).map(|i| val[i] > th(i % W, i / W)).collect::<Vec<_>>();
        [mk(&|_, _| 0.5), mk(&|x, y| (f64::from(B8[(y % 8) * 8 + x % 8]) + 0.5) / 64.0),
            mk(&|x, y| { let (x, y) = (x as f64, y as f64); fr(0.7548776662 * x + 0.56984029 * y + 0.37 * fr((x * 12.9898 + y * 78.233).sin() * 43758.5453)) }),
            dizzy(&val)].iter().filter_map(|b| surface(b)).collect()
    });
    MADE.with(|m| m.clone())
}
