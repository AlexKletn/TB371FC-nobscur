// SPDX-License-Identifier: GPL-2.0-only

mod qcom_mac;
mod request;
mod routes;
mod watch;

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
    if let [mode, map, socket, directory] = args.as_slice()
        && mode == "--watch"
    {
        return watch::serve(Path::new(map), Path::new(socket), Path::new(directory));
    }
    if let [mode, map, firmware, socket, directory] = args.as_slice()
        && mode == "--map"
    {
        let firmware = firmware
            .to_str()
            .ok_or_else(|| io::Error::other("firmware name must be UTF-8"))?;
        if let Some(route) = routes::lookup(Path::new(map), firmware)? {
            request::deliver(Path::new(socket), &route, Path::new(directory))?;
        }
        return Ok(());
    }
    let [socket, key, directory] = args.as_slice() else {
        return Err(io::Error::other(
            "expected SOCKET KEY REQUEST_DIRECTORY, --map MAP FIRMWARE SOCKET REQUEST_DIRECTORY, or --watch MAP SOCKET REQUEST_ROOT",
        ));
    };
    let key = key
        .to_str()
        .ok_or_else(|| io::Error::other("firmware key must be UTF-8"))?;
    request::deliver(
        Path::new(socket),
        &routes::Route::File(key.to_owned()),
        Path::new(directory),
    )
}
