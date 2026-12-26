# PureStitch

Turn one continuous anime camera pan into a full-resolution PNG. Mark the beginning and end of the shot. `pstitch` measures movement from the artwork, so the camera can speed up, slow down or pause. Horizontal, vertical and diagonal pans work in either direction.

## Example

This shot pans upward. Both frames are 1920 × 1080. PureStitch uses the frames in between to reconstruct the full 1920 × 2361 image.

| Start of the pan | End of the pan |
| :---: | :---: |
| ![First frame showing the lower part of a white apron](docs/images/start.png) | ![Last frame showing the face and upper part of the apron](docs/images/end.png) |

<p align="center">
  <a href="docs/images/stitch.png"><img src="docs/images/stitch.png" width="560" alt="The full vertical stitch from head to skirt against a green background"></a>
</p>

## Install on Linux or macOS

### From source

Install stable Rust and FFmpeg 5.1 or newer. From a checkout or the unpacked [testing release](https://github.com/4ndrs/purestitch/releases/tag/v0.2.0), run the following commands.

```sh
cargo install --locked --path .
pstitch --version
```

Make sure `pstitch` and `ffmpeg` are on the PATH used by mpv. Cargo normally installs the executable in `~/.cargo/bin/`.

### Homebrew on macOS

Install the [source formula](https://github.com/4ndrs/homebrew-apps). Homebrew supplies Rust and FFmpeg.

```sh
brew install --formula --build-from-source 4ndrs/apps/purestitch
```

### Gentoo

[Register the 4ndrs overlay](https://github.com/4ndrs/gentoo-overlay#register-and-sync) if needed. On stable amd64, add this line to `/etc/portage/package.accept_keywords` or a file inside that directory.

```text
=media-video/purestitch-0.2.0::4ndrs ~amd64
```

As root, sync the overlay and install the testing version.

```sh
emaint sync -r 4ndrs
emerge --ask =media-video/purestitch-0.2.0::4ndrs
```

## From mpv

Install [PureMPV](https://github.com/4ndrs/PureMPV#installation) in an mpv build with JavaScript support. On Gentoo, enable the `javascript` USE flag for `media-video/mpv`. The CLI works independently of mpv.

As your normal user, install the helper from the source directory or the folder containing the downloaded [pstitch-helper.js](pstitch-helper.js).

```sh
install -Dm644 pstitch-helper.js ~/.config/mpv/scripts/pstitch-helper.js
```

For the Gentoo package, use the installed copy instead.

```sh
install -Dm644 /usr/share/purestitch/pstitch-helper.js ~/.config/mpv/scripts/pstitch-helper.js
```

For Homebrew, link the packaged helper so upgrades pick up the new version. Skip this step if you already installed a copy.

```sh
mkdir -p ~/.config/mpv/scripts
ln -s "$(brew --prefix purestitch)/share/purestitch/pstitch-helper.js" ~/.config/mpv/scripts/pstitch-helper.js
```

Restart mpv and open a local video.

1. With PureMode on, press **Ctrl+E** at the start of the pan and **Ctrl+E** again just past the last frame you want.
2. Optionally press **C** at two opposite corners to exclude borders or fixed graphics. The same rectangle is taken from each frame.
3. Press **Ctrl+J**. Playback can continue while stitching. mpv shows the saved path or an error.

Press Ctrl+E a third time to clear the marks. Clear the crop with C. PureMPV can keep selections across files. The helper asks you to reset inherited values before using a new file.

To change the shortcut or executable, create `~/.config/mpv/script-opts/pstitch-helper.conf` with these options. Use an absolute executable path if mpv cannot find `pstitch`.

```ini
keybinding=ctrl+j
executable=pstitch
```

### Using pwebm-helper alongside PureStitch

Both helpers read the same PureMPV marks and crop. You can keep both scripts in the mpv scripts directory. [pwebm-helper](https://github.com/4ndrs/pwebm-helper#installation) requires [pwebm](https://github.com/4ndrs/pwebm) for video exports. PureStitch only needs `pstitch-helper.js` and PureMPV for mpv integration.

| Default shortcut | Helper | Output |
| --- | --- | --- |
| Ctrl+J | `pstitch-helper.js` | Stitched PNG |
| Ctrl+O | `pwebm-helper.js` | WebM clip |
| Ctrl+Shift+O | `pwebm-helper.js` | MKV clip |

## From the terminal

```sh
pstitch episode.mkv 12:33.500 12:37.200
pstitch episode.mkv 753.500 757.200 --crop 1920:800:0:140
```

Times accept seconds, MM:SS or HH:MM:SS with up to three decimal places. The end is exclusive. Crop order is width, height, x, y in decoded pixels from the top left.

## Saving stitches

By default, the CLI and mpv helper save to `~/Pictures/PureStitch/`. Each PNG uses the current Unix time in microseconds, e.g. `1741140729397902.png`. The time comes from the system clock when you start the stitch. Clock precision depends on the system. The directory is created as needed. Existing files are never overwritten.

To change the defaults, create `~/.config/pstitch/config.toml` (or `$XDG_CONFIG_HOME/pstitch/config.toml` if set to an absolute path). Either setting can be omitted.

```toml
output_dir = "~/Pictures/PureStitch"
filename = "timestamp"
```

| Filename setting | Example output for `episode.mkv` |
| --- | --- |
| `timestamp` | `1741140729397902.png` |
| `video` | `episode.png` |
| `video-range` | `episode-753500-757200.png` (marks in milliseconds) |

Paths starting with `~/` or `$HOME/` expand to your home directory. Relative paths start at the working directory of the process. Use an absolute path or a home prefix for consistent results from mpv.

Override either setting for a single run with `--output-dir` or `--filename`. For example, save beside a video in the current directory with the original naming scheme.

```sh
pstitch episode.mkv 12:33.500 12:37.200 --output-dir . --filename video-range
```

## Choosing a shot

Look for a single drawing sliding past the camera with enough visible detail to match between frames. The CLI decodes the first regular video stream with FFmpeg, compares overlapping frames at several resolutions and copies newly visible strips into a transparent canvas. It replaces up to four pixels along each join with overlapping interior pixels to prevent frame borders from repeating as lines. Diagonal corners outside the shot stay transparent.

- Use a local video file and a writable output directory. mpv filters, soft subtitles and player rotation overrides are excluded.
- Alignment uses whole pixels. Fractional motion and compression can leave small seams or drift. Large jumps, repeated patterns, low luminance contrast, moving characters, multiple layers, cuts and zooms can fail or produce incorrect results.
- Frame size is limited to 40 megapixels and 16384 pixels per side. The output and cumulative new strips are each limited to 100 megapixels. Every frame in the interval is decoded.
- Automatic boundary detection from a single timestamp is [future work](https://github.com/4ndrs/purestitch/issues/3).

## Development

Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` and `node --test tests/helper.test.cjs`. Tests use synthetic video and Node's built-in test runner.

CI runs the same checks on Ubuntu and macOS. For a manual check, mark a diagonal pan in mpv and confirm PureMPV shows both times. Press Ctrl+J and inspect the saved PNG for continuous outlines and transparent corners. Retry with the same range and `video-range` naming to confirm overwrite protection. Change the range, set a crop and check that the excluded border is gone.

## License

PureStitch and `pstitch-helper.js` are licensed under the [GNU General Public License, version 3 or later](LICENSE). The example images are excluded from the software license. Third-party dependencies and separate mpv scripts retain their own licenses.
