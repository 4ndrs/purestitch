use crate::video::Frame;
use anyhow::{Result, ensure};

struct Level {
    w: i32,
    h: i32,
    gray: Vec<u8>,
}

impl Level {
    fn at(&self, x: i32, y: i32) -> u8 {
        self.gray[(y * self.w + x) as usize]
    }

    fn half(&self) -> Self {
        let w = self.w / 2;
        let h = self.h / 2;
        let mut gray = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let (i, j) = (2 * x, 2 * y);
                let sum = self.at(i, j) as u16
                    + self.at(i + 1, j) as u16
                    + self.at(i, j + 1) as u16
                    + self.at(i + 1, j + 1) as u16;
                gray.push((sum / 4) as u8);
            }
        }
        Self { w, h, gray }
    }

    // Keep an edge from each block. A regular sampling grid can miss an
    // entire line in an otherwise flat cel.
    fn samples(&self) -> Vec<(i32, i32)> {
        let mut points = Vec::new();
        let sx = (self.w / 48).max(1);
        let sy = (self.h / 40).max(1);
        for row in (0..self.h).step_by(sy as usize) {
            for col in (0..self.w).step_by(sx as usize) {
                let mut best = (col, row);
                let mut contrast = 0;
                for y in row..(row + sy).min(self.h - 1) {
                    for x in col..(col + sx).min(self.w - 1) {
                        let c = self.at(x, y);
                        let delta = c.abs_diff(self.at(x + 1, y)) as u16
                            + c.abs_diff(self.at(x, y + 1)) as u16;
                        if delta > contrast {
                            contrast = delta;
                            best = (x, y);
                        }
                    }
                }
                points.push(best);
            }
        }
        points
    }

    fn cost(&self, new: &Self, points: &[(i32, i32)], dx: i32, dy: i32) -> f64 {
        let mut sum = 0u32;
        let mut count = 0u32;
        for &(x, y) in points {
            if (0..self.w).contains(&(x - dx)) && (0..self.h).contains(&(y - dy)) {
                sum += self.at(x, y).abs_diff(new.at(x - dx, y - dy)) as u32;
                count += 1;
            }
        }
        sum as f64 / count as f64
    }
}

pub struct Pyramid(Vec<Level>);

impl Pyramid {
    pub fn from(frame: &Frame) -> Self {
        let mut levels = vec![Level {
            w: frame.width as i32,
            h: frame.height as i32,
            gray: frame
                .rgb
                .as_chunks::<3>()
                .0
                .iter()
                .map(|p| ((77 * p[0] as u16 + 150 * p[1] as u16 + 29 * p[2] as u16) / 256) as u8)
                .collect(),
        }];
        while let Some(last) = levels.last() {
            if last.w.max(last.h) <= 96 || last.w.min(last.h) < 32 {
                break;
            }
            levels.push(last.half());
        }
        Self(levels)
    }

    pub fn locate(&self, new: &Self) -> Result<(i32, i32)> {
        let mut offset = (0i32, 0i32);
        let mut error = 0.;
        for (i, (a, b)) in self.0.iter().zip(&new.0).rev().enumerate() {
            let (cx, cy) = (offset.0 * 2, offset.1 * 2);
            let rx = if i == 0 { (a.w / 3).min(32) } else { 2 };
            let ry = if i == 0 { (a.h / 3).min(32) } else { 2 };
            let points = a.samples();
            error = a.cost(b, &points, 0, 0);
            offset = (0, 0);
            for y in (cy - ry).max(-a.h / 2)..=(cy + ry).min(a.h / 2) {
                for x in (cx - rx).max(-a.w / 2)..=(cx + rx).min(a.w / 2) {
                    let cost = a.cost(b, &points, x, y);
                    if cost < error {
                        offset = (x, y);
                        error = cost;
                    }
                }
            }
        }
        ensure!(
            error < 24.,
            "frames do not match. Check for cuts or large jumps"
        );
        Ok(offset)
    }
}
