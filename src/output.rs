use crate::Args;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    env, fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Copy, Default, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Filename {
    /// Unix time in microseconds
    #[default]
    Timestamp,
    /// Input filename without its extension
    Video,
    /// Input stem followed by the start and end in milliseconds
    VideoRange,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    output_dir: Option<PathBuf>,
    filename: Filename,
}

fn load(home: &Path) -> Result<Settings> {
    let path = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
        .join("pstitch/config.toml");
    match fs::read_to_string(&path) {
        Ok(contents) => toml::from_str(&contents)
            .with_context(|| format!("invalid configuration in {}", path.display())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
    }
}

pub fn destination(args: &Args) -> Result<PathBuf> {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .context("set HOME to an absolute directory")?;
    let settings = load(&home)?;
    let dir = args
        .output_dir
        .as_ref()
        .or(settings.output_dir.as_ref())
        .map_or_else(
            || home.join("Pictures/PureStitch"),
            |dir| match dir.strip_prefix("~").or_else(|_| dir.strip_prefix("$HOME")) {
                Ok(rest) => home.join(rest),
                Err(_) => dir.clone(),
            },
        );
    ensure!(
        !dir.as_os_str().is_empty(),
        "output directory cannot be empty"
    );
    let mode = args.filename.unwrap_or(settings.filename);
    let mut name = match mode {
        Filename::Timestamp => SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)?
            .as_micros()
            .to_string()
            .into(),
        Filename::Video | Filename::VideoRange => args
            .video
            .file_stem()
            .context("missing filename")?
            .to_owned(),
    };
    if matches!(mode, Filename::VideoRange) {
        name.push(format!("-{}-{}", args.start, args.end));
    }
    name.push(".png");
    Ok(dir.join(name))
}
