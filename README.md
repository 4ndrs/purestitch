# PureStitch

Turn one continuous anime camera pan into a full-resolution PNG. Mark the beginning and end of the shot. `pstitch` measures movement from the artwork, so the camera can speed up, slow down or pause. Horizontal, vertical and diagonal pans work in either direction.

## Install

On Linux or macOS, install stable Rust and FFmpeg 5.1 or newer. From the repository directory, run `cargo install --locked --path .`. Make sure `pstitch` and `ffmpeg` are on your PATH.

## From mpv

Install [PureMPV](https://github.com/4ndrs/PureMPV) in an mpv build with JavaScript support. Copy [pstitch-helper.js](pstitch-helper.js) into `~/.config/mpv/scripts/` and restart mpv.

1. With PureMode on, press **Ctrl+E** at the start of the pan and **Ctrl+E** again just past the last frame you want.
2. Optionally press **C** at two opposite corners to exclude borders or fixed graphics. The same rectangle is taken from each frame.
3. Press **Ctrl+J**. Playback can continue while stitching. mpv shows the saved path or an error.

Press Ctrl+E a third time to clear the marks. Clear the crop with C. PureMPV can keep selections across files. The helper asks you to reset inherited values before using a new file.

To change the shortcut or executable, create `~/.config/mpv/script-opts/pstitch-helper.conf` with these options. Use an absolute executable path if mpv cannot find `pstitch`.

```ini
keybinding=ctrl+j
executable=pstitch
```

## From the terminal

```sh
pstitch episode.mkv 12:33.500 12:37.200
pstitch episode.mkv 753.500 757.200 --crop 1920:800:0:140
```

Times accept seconds, MM:SS or HH:MM:SS with up to three decimal places. The end is exclusive. Crop order is width, height, x, y in decoded pixels from the top left.

Both examples target `episode-753500-757200.png` next to the video. The numbers are milliseconds. Move or rename the first result before retrying the same range. Existing files are protected.

## Choosing a shot

Look for a single drawing sliding past the camera with enough visible detail to match between frames. The CLI decodes the first regular video stream with FFmpeg, compares overlapping frames at several resolutions and copies newly visible strips into a transparent canvas. Diagonal corners outside the shot stay transparent.

- Use a local file in a writable directory. mpv filters, soft subtitles and player rotation overrides are excluded.
- Alignment uses whole pixels. Fractional motion and compression can leave small seams or drift. Large jumps, repeated patterns, low luminance contrast, moving characters, multiple layers, cuts and zooms can fail or produce incorrect results.
- Frame size is limited to 40 megapixels and 16384 pixels per side. The output and cumulative new strips are each limited to 100 megapixels. Every frame in the interval is decoded.
- Automatic boundary detection from a single timestamp is [future work](https://github.com/4ndrs/purestitch/issues/3).

## Development

Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` and `node --test tests/helper.test.cjs`. Tests use synthetic video and Node's built-in test runner.

CI runs the same checks on Ubuntu and macOS. For a manual check, mark a diagonal pan in mpv and confirm PureMPV shows both times. Press Ctrl+J and inspect the saved PNG for continuous outlines and transparent corners. Retry to confirm overwrite protection. Change the range, set a crop and check that the excluded border is gone.
