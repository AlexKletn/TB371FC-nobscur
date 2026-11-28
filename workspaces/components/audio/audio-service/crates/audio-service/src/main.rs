use std::{env, path::PathBuf, process::ExitCode};

use audio_topology::Topology;

mod mixer;
mod pcm;
mod ucm;

const USAGE: &str =
    "Usage: audio-service (--check-topology | --check-ucm | --check-pcm | --apply-topology) [FILE]";

fn main() -> ExitCode {
    let mut arguments = env::args_os().skip(1);
    let operation: fn(&Topology) -> std::io::Result<()> = match arguments
        .next()
        .as_deref()
        .and_then(std::ffi::OsStr::to_str)
    {
        Some("--check-topology") => |_| Ok(()),
        Some("--check-ucm") => ucm::Session::check_topology,
        Some("--check-pcm") => pcm::Device::check_topology,
        Some("--apply-topology") => ucm::Session::apply,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let path = arguments
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/etc/audio-service/topology.toml"));
    if arguments.next().is_some() {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    }
    let result = Topology::load(&path).and_then(|topology| operation(&topology));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}: {error}", path.display());
            ExitCode::FAILURE
        }
    }
}
