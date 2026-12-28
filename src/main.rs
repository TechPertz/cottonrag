mod backlight;
mod daemon;
mod hypr;
mod look;
mod session;
mod shader;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const HELP: &str = "\
cottonrag - make your screen look like paper

  cottonrag toggle              paper on or off
  cottonrag on [MODE] | off
  cottonrag mode MODE           a mode name, or auto to follow the schedule
  cottonrag next                step through the modes
  cottonrag modes               list modes
  cottonrag brightness 70|+5|-5 dim in software (10-100)
  cottonrag texture 0-100       strength of the paper grain
  cottonrag levels N            gray levels, 2-64 (16 is e-ink); 0 for smooth
  cottonrag invert              swap light and dark, for dark themes
  cottonrag reset               forget the changes above and use the config
  cottonrag status [--json]
  cottonrag reload              read the config again
  cottonrag restore             put the screen back if anything went wrong
  cottonrag daemon              run in the foreground (normally automatic)

Config: ~/.config/cottonrag/config.toml";

pub fn dir(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback))
}

pub fn runtime_root() -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", unsafe { libc::getuid() })))
}

pub fn runtime() -> PathBuf {
    runtime_root().join("cottonrag")
}

pub fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let go = || {
        std::fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)
    };
    go().map_err(|e: std::io::Error| format!("{}: {e}", path.display()))
}

fn run(args: &[String]) -> Result<String, String> {
    match args.first().map(String::as_str) {
        None | Some("help" | "-h" | "--help") => Ok(HELP.into()),
        Some("-V" | "--version") => Ok(concat!("cottonrag ", env!("CARGO_PKG_VERSION")).into()),
        Some("daemon") => daemon::run().map(|_| String::new()),
        Some("restore") => {
            // A running daemon would put the look straight back, so switch it off first.
            let _ = daemon::send(&["off".into()]);
            session::restore()?;
            Ok("Screen restored".into())
        }
        Some("modes") => {
            let c = look::Config::load()?;
            Ok(c.modes.iter().map(|(n, m)| format!("{n:<10}{}", m.about)).collect::<Vec<_>>().join("\n"))
        }
        Some(_) => match daemon::send(args) {
            Some(r) => r,
            None if matches!(args[0].as_str(), "off" | "status" | "reload") => Err("cottonrag is not running".into()),
            None => {
                start()?;
                daemon::send(args).unwrap_or_else(|| Err("the daemon stopped unexpectedly".into()))
            }
        },
    }
}

fn start() -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    look::Config::load()?; // report config mistakes here, where they can be seen
    let mut c = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    c.arg("daemon").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        if daemon::send(&["ping".into()]).is_some() {
            return Ok(());
        }
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
    }
    Err("the daemon did not start; run `cottonrag daemon` to see why".into())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(s) => {
            if !s.is_empty() {
                println!("{s}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("cottonrag: {e}");
            ExitCode::FAILURE
        }
    }
}
