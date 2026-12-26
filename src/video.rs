use anyhow::{Context, Result, ensure};
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
};

pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

#[derive(Clone, Copy)]
pub struct Crop {
    pub width: usize,
    pub height: usize,
    pub x: usize,
    pub y: usize,
}

pub fn decode(
    path: &Path,
    start: u64,
    end: u64,
    visit: impl FnMut(Frame) -> Result<()>,
) -> Result<()> {
    let path = path.canonicalize().context("cannot open video")?;
    ensure!(path.is_file(), "expected a local video file");
    // PPM carries dimensions with each RGB frame, so no separate probe is needed.
    let mut child = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-xerror",
            "-ss",
            &format!("{start}ms"),
            "-t",
            &format!("{}ms", end - start),
            "-i",
        ])
        .arg(path)
        .args([
            "-map",
            "0:V:0",
            "-fps_mode",
            "passthrough",
            "-pix_fmt",
            "rgb24",
            "-c:v",
            "ppm",
            "-f",
            "image2pipe",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .spawn()
        .context("could not start ffmpeg")?;
    let input = BufReader::new(child.stdout.take().unwrap());
    let result = read_frames(input, visit);
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    result?;
    ensure!(status.success(), "ffmpeg failed ({status})");
    Ok(())
}

fn read_frames(mut input: impl BufRead, mut visit: impl FnMut(Frame) -> Result<()>) -> Result<()> {
    let mut size = None;
    while !input.fill_buf()?.is_empty() {
        let mut magic = String::new();
        let mut dimensions = String::new();
        let mut depth = String::new();
        input.read_line(&mut magic)?;
        input.read_line(&mut dimensions)?;
        input.read_line(&mut depth)?;
        ensure!(magic == "P6\n" && depth == "255\n", "invalid PPM header");
        let (w, h) = dimensions
            .trim()
            .split_once(' ')
            .context("missing frame dimensions")?;
        let (width, height) = (w.parse::<usize>()?, h.parse::<usize>()?);
        ensure!(
            (1..=16384).contains(&width)
                && (1..=16384).contains(&height)
                && width * height <= 40_000_000,
            "unsupported frame size"
        );
        ensure!(
            *size.get_or_insert((width, height)) == (width, height),
            "video dimensions changed"
        );
        let mut rgb = vec![0; width * height * 3];
        input.read_exact(&mut rgb)?;
        visit(Frame { width, height, rgb })?;
    }
    Ok(())
}

impl Frame {
    pub fn crop(
        self,
        Crop {
            width,
            height,
            x,
            y,
        }: Crop,
    ) -> Result<Self> {
        ensure!(
            width > 0
                && height > 0
                && width <= self.width
                && height <= self.height
                && x <= self.width - width
                && y <= self.height - height,
            "crop must fit within {}x{}",
            self.width,
            self.height
        );
        let mut rgb = Vec::with_capacity(width * height * 3);
        for row in self.rgb.chunks_exact(self.width * 3).skip(y).take(height) {
            rgb.extend_from_slice(&row[x * 3..(x + width) * 3]);
        }
        Ok(Self { width, height, rgb })
    }
}
