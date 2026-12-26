use crate::video::Frame;
use anyhow::{Result, ensure};

// Save only the strips newly exposed since the last frame. This avoids
// reallocating a growing canvas on each step, even for leftward pans.
struct Strip {
    x: i32,
    y: i32,
    width: usize,
    rgb: Vec<u8>,
}

#[derive(Default)]
pub struct Canvas {
    previous: Option<(i32, i32)>,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    strips: Vec<Strip>,
    stored: usize,
}

impl Canvas {
    pub fn place(&mut self, frame: &Frame, x: i32, y: i32) -> Result<()> {
        let (w, h) = (frame.width as i32, frame.height as i32);
        let (px, py) = self.previous.replace((x, y)).unwrap_or((x, y - h));
        self.left = self.left.min(x);
        self.top = self.top.min(y);
        self.right = self.right.max(x + w);
        self.bottom = self.bottom.max(y + h);
        ensure!(
            self.width() * self.height() <= 100_000_000,
            "pan exceeds 100 megapixels"
        );
        // A diagonal step exposes a horizontal strip and a vertical one.
        // Partition at the overlap so their shared corner is stored once.
        let top = (py - y).max(0);
        let bottom = h - (y - py).max(0);
        let left = (px - x).max(0);
        let right = w - (x - px).max(0);
        for (xs, ys) in [
            (0..w, 0..top),
            (0..w, bottom..h),
            (0..left, top..bottom),
            (right..w, top..bottom),
        ] {
            if xs.is_empty() || ys.is_empty() {
                continue;
            }
            let width = xs.len();
            let area = width * ys.len();
            self.stored += area;
            ensure!(self.stored <= 100_000_000, "too much motion for one pan");
            let mut strip = Strip {
                x: x + xs.start,
                y: y + ys.start,
                width,
                rgb: Vec::with_capacity(area * 3),
            };
            for row in ys {
                let start = (row * w + xs.start) as usize * 3;
                strip
                    .rgb
                    .extend_from_slice(&frame.rgb[start..start + width * 3]);
            }
            self.strips.push(strip);
        }
        Ok(())
    }

    pub fn width(&self) -> usize {
        (self.right - self.left) as usize
    }
    pub fn height(&self) -> usize {
        (self.bottom - self.top) as usize
    }

    pub fn pixels(self) -> Vec<u8> {
        let width = self.width();
        let mut pixels = vec![0; width * self.height() * 4];
        for strip in self.strips {
            let offset = (strip.y - self.top) as usize * width + (strip.x - self.left) as usize;
            for (row, source) in strip.rgb.chunks_exact(strip.width * 3).enumerate() {
                let start = (offset + row * width) * 4;
                let dest = &mut pixels[start..start + strip.width * 4];
                for (pixel, rgb) in dest
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(source.as_chunks::<3>().0)
                {
                    *pixel = [rgb[0], rgb[1], rgb[2], 255];
                }
            }
        }
        pixels
    }
}
