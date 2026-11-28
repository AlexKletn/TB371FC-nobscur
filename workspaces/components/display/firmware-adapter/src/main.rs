// SPDX-License-Identifier: GPL-2.0-only

mod request;

use std::{env, io, path::Path, process::ExitCode};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("firmware-adapter: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [socket, key, directory] = args.as_slice() else {
        return Err(io::Error::other("expected SOCKET KEY REQUEST_DIRECTORY"));
    };
    let key = key
        .to_str()
        .ok_or_else(|| io::Error::other("firmware key must be UTF-8"))?;
    request::load(Path::new(socket), key, Path::new(directory))
}
