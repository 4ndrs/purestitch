mod canvas;
mod motion;
mod output;
mod video;

use anyhow::{Context, Result, ensure};
use clap::Parser;
use std::path::{Path, PathBuf};
use tempfile::NamedTempFile;
use video::Crop;

#[derive(Parser)]
#[command(version, about = "Stitch a continuous anime camera pan into a PNG")]
struct Args {
    /// Local video file
    video: PathBuf,
    /// First included time (seconds, MM:SS or HH:MM:SS, optional milliseconds)
    #[arg(value_parser = timestamp)]
    start: u64,
    /// Exclusive end time, in the same format
    #[arg(value_parser = timestamp)]
    end: u64,
    /// Crop each frame before alignment
    #[arg(long, value_name="W:H:X:Y", value_parser=crop)]
    crop: Option<Crop>,
    /// Directory for PNGs (default ~/Pictures/PureStitch)
    #[arg(long)]
    output_dir: Option<PathBuf>,
    /// Naming scheme (default timestamp)
    #[arg(long, value_enum)]
    filename: Option<output::Filename>,
}

fn crop(value: &str) -> Result<Crop> {
    let parts = value
        .split(':')
        .map(str::parse)
        .collect::<Result<Vec<usize>, _>>()?;
    let [width, height, x, y]: [usize; 4] = parts
        .try_into()
        .map_err(|_| anyhow::anyhow!("expected W:H:X:Y"))?;
    Ok(Crop {
        width,
        height,
        x,
        y,
    })
}

fn timestamp(value: &str) -> Result<u64> {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    let fields: Vec<_> = whole.split(':').collect();
    ensure!(
        fields.len() <= 3 && fraction.len() <= 3 && !value.ends_with('.'),
        "expected [HH:]MM:SS[.mmm] or seconds"
    );
    let mut seconds = 0u64;
    for (i, field) in fields.iter().enumerate() {
        ensure!(
            field.bytes().all(|c| c.is_ascii_digit()),
            "invalid timestamp"
        );
        let n = field.parse::<u32>()? as u64;
        ensure!(i == 0 || n < 60, "minutes and seconds must be below 60");
        seconds = seconds * 60 + n;
    }
    ensure!(
        fraction.bytes().all(|c| c.is_ascii_digit()) && seconds < u32::MAX as u64,
        "invalid timestamp"
    );
    Ok(seconds * 1000 + format!("{fraction:0<3}").parse::<u64>()?)
}

fn main() -> Result<()> {
    let args = Args::parse();
    ensure!(args.end > args.start, "end must follow start");
    let output = output::destination(&args)?;
    ensure!(!output.try_exists()?, "{} already exists", output.display());
    let canvas = stitch(&args)?;
    let directory = output.parent().context("missing output directory")?;
    std::fs::create_dir_all(directory)
        .with_context(|| format!("cannot create {}", directory.display()))?;
    save_png(canvas, &output)?;
    println!("{}", output.display());
    Ok(())
}

fn stitch(args: &Args) -> Result<canvas::Canvas> {
    let mut reference_frame: Option<motion::Pyramid> = None;
    let mut moved = false;
    let mut origin = (0, 0);
    let mut canvas = canvas::Canvas::default();
    video::decode(&args.video, args.start, args.end, |frame| {
        let frame = match args.crop {
            Some(rect) => frame.crop(rect)?,
            None => frame,
        };
        let current = motion::Pyramid::from(&frame);
        let (dx, dy) = match &reference_frame {
            Some(reference) => reference.locate(&current)?,
            None => (0, 0),
        };
        let position = (origin.0 + dx, origin.1 + dy);
        moved |= (dx, dy) != (0, 0);
        canvas.place(&frame, position.0, position.1)?;
        // Compare slow subpixel motion against a stable frame until enough
        // travel accumulates to need a new reference.
        if reference_frame.is_none()
            || dx.unsigned_abs() as usize * 8 >= frame.width
            || dy.unsigned_abs() as usize * 8 >= frame.height
        {
            reference_frame = Some(current);
            origin = position;
        }
        Ok(())
    })?;
    ensure!(reference_frame.is_some(), "no frames in range");
    ensure!(moved, "no pan detected in the marked range");
    Ok(canvas)
}

fn save_png(canvas: canvas::Canvas, output: &Path) -> Result<()> {
    let mut tmp = NamedTempFile::new_in(output.parent().unwrap())?;
    let mut encoder = png::Encoder::new(&mut tmp, canvas.width() as u32, canvas.height() as u32);
    let pixels = canvas.pixels();
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels)?;
    writer.finish()?;
    tmp.persist_noclobber(output)?;
    Ok(())
}
