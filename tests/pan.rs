use std::{
    io::Write,
    process::{Command, Stdio},
};

// Each frame is a window onto one known, non-repeating illustration.
fn color(x: usize, y: usize) -> [u8; 3] {
    [
        (x * 3) as u8,
        (y * 5) as u8,
        ((x * 73 + y * 31 + x * y) % 251) as u8,
    ]
}

fn clip(positions: &[(usize, usize)]) -> tempfile::TempDir {
    render(positions, 96, 64, color)
}

fn render(
    positions: &[(usize, usize)],
    width: usize,
    height: usize,
    pixel: fn(usize, usize) -> [u8; 3],
) -> tempfile::TempDir {
    render_with_border(positions, (width, height), pixel, false)
}

fn render_with_border(
    positions: &[(usize, usize)],
    (width, height): (usize, usize),
    pixel: fn(usize, usize) -> [u8; 3],
    dark_border: bool,
) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let video = dir.path().join("test pan.mkv");
    let mut encoder = Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-s",
            &format!("{width}x{height}"),
            "-r",
            "10",
            "-i",
            "-",
            "-c:v",
            "ffv1",
        ])
        .arg(&video)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = encoder.stdin.take().unwrap();
    for &(left, top) in positions {
        let frame: Vec<_> = (top..top + height)
            .flat_map(|y| {
                (left..left + width).flat_map(move |x| {
                    let rgb = pixel(x, y);
                    if dark_border
                        && (x == left || y == top || x == left + width - 1 || y == top + height - 1)
                    {
                        rgb.map(|c| c.saturating_sub(13))
                    } else {
                        rgb
                    }
                })
            })
            .collect();
        input.write_all(&frame).unwrap();
    }
    drop(input);
    assert!(encoder.wait().unwrap().success());
    dir
}

fn check(positions: &[(usize, usize)]) {
    let dir = clip(positions);
    let video = dir.path().join("test pan.mkv");
    let result = range_command(&dir)
        .arg(video)
        .args(["0.1", "00:00:00.700"])
        .output()
        .unwrap();
    let (info, pixels) = read_result(result, dir.path().join("test pan-100-700.png"));
    let included = &positions[1..7];
    let left = included.iter().map(|p| p.0).min().unwrap();
    let top = included.iter().map(|p| p.1).min().unwrap();
    let width = included.iter().map(|p| p.0).max().unwrap() + 96 - left;
    let height = included.iter().map(|p| p.1).max().unwrap() + 64 - top;
    assert_eq!((info.width as usize, info.height as usize), (width, height));
    for (n, pixel) in pixels.as_chunks::<4>().0.iter().copied().enumerate() {
        let (x, y) = (n % width + left, n / width + top);
        if included
            .iter()
            .any(|&(a, b)| (a..a + 96).contains(&x) && (b..b + 64).contains(&y))
        {
            let [r, g, b] = color(x, y);
            assert_eq!(pixel, [r, g, b, 255]);
        } else {
            assert_eq!(pixel, [0; 4]);
        }
    }
}

#[test]
fn frame_borders_do_not_leave_lines_in_the_interior() {
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1)] {
        let steps = [0, 1, 1, 5, 12, 21].map(|step| {
            let at = |direction: i32| (21 + direction * step) as usize;
            (at(dx), at(dy))
        });
        let dir = render_with_border(&steps, (96, 64), color, true);
        let result = Command::new(env!("CARGO_BIN_EXE_pstitch"))
            .arg(dir.path().join("test pan.mkv"))
            .args(["0", "0.6"])
            .env("HOME", dir.path())
            .env("XDG_CONFIG_HOME", dir.path())
            .output()
            .unwrap();
        let path = String::from_utf8_lossy(&result.stdout).trim().into();
        let (info, pixels) = read_result(result, path);
        let (w, h) = (info.width as usize, info.height as usize);
        assert_eq!(
            (w, h),
            (
                96 + 21 * dx.unsigned_abs() as usize,
                64 + 21 * dy.unsigned_abs() as usize
            )
        );
        let (left, top) = (steps[0].0.min(steps[5].0), steps[0].1.min(steps[5].1));
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                // Only a pixel seen inside a frame has a clean source.
                if !steps.iter().any(|&(a, b)| {
                    (a + 1..a + 95).contains(&(left + x)) && (b + 1..b + 63).contains(&(top + y))
                }) {
                    continue;
                }
                let i = 4 * (y * w + x);
                assert_eq!(
                    pixels[i..i + 3],
                    color(left + x, top + y),
                    "at {x},{y} for {dx},{dy}"
                );
            }
        }
    }
}

#[test]
fn stitches_a_vertical_pan_with_a_hold_and_uneven_steps() {
    check(&[0, 2, 2, 7, 15, 19, 30, 33].map(|y| (0, y)));
}

#[test]
fn reverse_diagonal_leaves_unseen_corners_transparent() {
    check(&[
        (0, 50),
        (5, 47),
        (8, 43),
        (16, 36),
        (25, 27),
        (25, 27),
        (39, 16),
        (50, 5),
    ]);
}

#[test]
fn crop_is_applied_to_every_frame_of_a_leftward_pan() {
    let dir = clip(&[(37, 0), (31, 0), (20, 0), (13, 0), (8, 0), (0, 0)]);
    let result = range_command(&dir)
        .args(["test pan.mkv", "0", "0.6", "--crop", "80:50:7:5"])
        .output()
        .unwrap();
    let (info, pixels) = read_result(result, dir.path().join("test pan-0-600.png"));
    assert_eq!((info.width, info.height), (117, 50));
    for (n, pixel) in pixels.as_chunks::<4>().0.iter().copied().enumerate() {
        let [r, g, b] = color(n % 117 + 7, n / 117 + 5);
        assert_eq!(pixel, [r, g, b, 255]);
    }
}

#[test]
fn rejects_empty_or_stationary_pans_without_leaving_a_png() {
    let dir = clip(&[(0, 0); 3]);
    for args in [
        vec!["0", "0.3"],
        vec!["2", "3"],
        vec!["1", "0"],
        vec!["0", "0.2", "--crop", "96:64:1:0"],
    ] {
        let result = range_command(&dir)
            .arg("test pan.mkv")
            .args(&args)
            .output()
            .unwrap();
        assert!(!result.status.success(), "accepted {args:?}");
    }
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn never_replaces_an_existing_output() {
    let dir = clip(&[(0, 0), (3, 0)]);
    let output = dir.path().join("test pan-0-200.png");
    std::fs::write(&output, b"existing file").unwrap();
    let result = range_command(&dir)
        .args(["test pan.mkv", "0", "0.2"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert_eq!(std::fs::read(output).unwrap(), b"existing file");
}

fn read_result(
    result: std::process::Output,
    path: std::path::PathBuf,
) -> (png::OutputInfo, Vec<u8>) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let bytes = std::fs::read(path).expect("expected PNG next to the video");
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    (info, pixels)
}

#[test]
fn aligns_fine_offsets_in_a_large_red_and_blue_drawing() {
    fn drawing(x: usize, y: usize) -> [u8; 3] {
        let v = ((x / 11 * 17 + y / 7 * 31 + x / 11 * (y / 7)) % 256) as u8;
        [v, 0, 255 - v]
    }
    let dir = render(&[(0, 0), (7, 0), (16, 0), (27, 0)], 384, 216, drawing);
    let result = range_command(&dir)
        .args(["test pan.mkv", "0", "0.4"])
        .output()
        .unwrap();
    let (info, pixels) = read_result(result, dir.path().join("test pan-0-400.png"));
    assert_eq!((info.width, info.height), (411, 216));
    for (n, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        let [r, g, b] = drawing(n % 411, n / 411);
        assert_eq!(*pixel, [r, g, b, 255]);
    }
}

fn range_command(dir: &tempfile::TempDir) -> Command {
    let mut cmd = pstitch(dir);
    cmd.args(["--filename", "video-range", "--output-dir", "."]);
    cmd
}

fn pstitch(dir: &tempfile::TempDir) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_pstitch"));
    cmd.current_dir(dir.path())
        .env("HOME", dir.path())
        .env_remove("XDG_CONFIG_HOME");
    cmd
}

#[test]
fn default_name_uses_unix_microseconds_in_pictures() {
    let dir = clip(&[(0, 0), (4, 0)]);
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_micros()
    };
    let before = now();
    for _ in 0..2 {
        let out = pstitch(&dir)
            .args(["test pan.mkv", "0", "0.2"])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let path = std::path::PathBuf::from(String::from_utf8(out.stdout).unwrap().trim());
        assert_eq!(
            path.parent().unwrap(),
            dir.path().join("Pictures/PureStitch")
        );
        assert!(path.is_file());
        assert_eq!(path.extension().unwrap(), "png");
        let timestamp = path
            .file_stem()
            .unwrap()
            .to_str()
            .unwrap()
            .parse::<u128>()
            .unwrap();
        assert!((before..=now()).contains(&timestamp));
    }
    assert_eq!(
        std::fs::read_dir(dir.path().join("Pictures/PureStitch"))
            .unwrap()
            .count(),
        2
    );
}

#[test]
fn configured_video_name_expands_home_and_respects_cli_overrides() {
    let dir = clip(&[(0, 0), (5, 0)]);
    let config = dir.path().join(".config/pstitch");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("config.toml"),
        "output_dir = '~/My Stitches'\nfilename = 'video'\n",
    )
    .unwrap();
    let run = |extra: &[&str]| {
        pstitch(&dir)
            .args(extra)
            .args(["--", "test pan.mkv", "0", "0.2"])
            .output()
            .unwrap()
    };
    let configured = run(&[]);
    assert!(configured.status.success());
    assert!(dir.path().join("My Stitches/test pan.png").is_file());
    assert!(!run(&[]).status.success());
    let explicit = run(&["--output-dir", "$HOME/Other", "--filename", "video-range"]);
    assert!(explicit.status.success());
    assert!(dir.path().join("Other/test pan-0-200.png").is_file());
}

#[test]
fn invalid_xdg_config_reports_the_path_before_writing() {
    let dir = clip(&[(0, 0), (3, 0)]);
    let root = dir.path().join("settings");
    std::fs::create_dir_all(root.join("pstitch")).unwrap();
    let config = root.join("pstitch/config.toml");
    std::fs::write(&config, "filename = 'typo'").unwrap();
    let out = pstitch(&dir)
        .env("XDG_CONFIG_HOME", &root)
        .args(["test pan.mkv", "0", "0.2"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains(config.to_str().unwrap()));
    assert!(!dir.path().join("Pictures").exists());
}
