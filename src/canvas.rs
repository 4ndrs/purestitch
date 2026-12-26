use crate::video::Frame;
use anyhow::{Result, ensure};

// Save newly exposed strips and a narrow overlap. This avoids
// reallocating a growing canvas on each step, even for leftward pans.
struct Strip {
    x: i32,
    y: i32,
    width: usize,
    // Source rectangle in the decoded frame, used to rank overlapping samples.
    source_x: usize,
    source_y: usize,
    rgb: Vec<u8>,
}

#[derive(Default)]
pub struct Canvas {
    frame_size: (usize, usize),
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
        self.frame_size = (frame.width, frame.height);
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
        // Move each join a few pixels into the overlap. Otherwise a dark
        // outer row or column is repeated at every step of the pan.
        let top = strip_size(py - y, h);
        let bottom = h - strip_size(y - py, h);
        let left = strip_size(px - x, w);
        let right = w - strip_size(x - px, w);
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
                source_x: xs.start as usize,
                source_y: ys.start as usize,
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
        // Until compositing is done, use the alpha byte for the distance
        // from the closest frame edge. Zero means no frame covers this pixel.
        let (w, h) = self.frame_size;
        for strip in self.strips {
            let offset = (strip.y - self.top) as usize * width + (strip.x - self.left) as usize;
            for (row, source) in strip.rgb.chunks_exact(strip.width * 3).enumerate() {
                let start = (offset + row * width) * 4;
                let dest = &mut pixels[start..start + strip.width * 4];
                let y = strip.source_y + row;
                let vertical = y.min(h - 1 - y);
                for (col, (pixel, rgb)) in dest
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(source.as_chunks::<3>().0)
                    .enumerate()
                {
                    let x = strip.source_x + col;
                    let quality = 1 + x.min(w - 1 - x).min(vertical).min(OVERLAP as usize) as u8;
                    if quality >= pixel[3] {
                        *pixel = [rgb[0], rgb[1], rgb[2], quality];
                    }
                }
            }
        }
        for alpha in pixels.iter_mut().skip(3).step_by(4) {
            if *alpha != 0 {
                *alpha = 255;
            }
        }
        pixels
    }
}

const OVERLAP: i32 = 4;

fn strip_size(travel: i32, extent: i32) -> i32 {
    if travel <= 0 {
        return 0;
    }
    // Leave at least half the overlap untouched even for small crops.
    travel + OVERLAP.min((extent - travel) / 2)
}
