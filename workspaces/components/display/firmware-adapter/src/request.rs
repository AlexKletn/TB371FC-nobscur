// SPDX-License-Identifier: GPL-2.0-only

use std::{
    fs::{File, OpenOptions},
    io::{self, Write},
    path::Path,
    thread,
    time::{Duration, Instant},
};

use hharvester_storage::StorageReader;
use host_harvester::SocketReader;

pub(crate) fn load(socket: &Path, key: &str, directory: &Path) -> io::Result<()> {
    let loading = directory.join("loading");
    let result = stream_firmware(socket, key, directory, &loading);
    if result.is_err() {
        let _ = write_state(&loading, b"-1");
    }
    result
}

fn stream_firmware(socket: &Path, key: &str, directory: &Path, loading: &Path) -> io::Result<()> {
    let mut firmware = receive_firmware(socket, key)?;
    write_state(loading, b"1")?;
    let mut data = OpenOptions::new()
        .write(true)
        .open(directory.join("data"))?;
    if io::copy(&mut firmware, &mut data)? == 0 {
        return Err(io::Error::other("host-harvester returned empty firmware"));
    }
    drop(data);
    write_state(loading, b"0")
}

fn receive_firmware(socket: &Path, key: &str) -> io::Result<File> {
    let reader = SocketReader::new(socket);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match reader.file_descriptor(key) {
            Ok(descriptor) => return Ok(File::from(descriptor)),
            Err(error)
                if Instant::now() < deadline
                    && (error.kind() == io::ErrorKind::ConnectionRefused
                        || (error.kind() == io::ErrorKind::NotFound && !socket.exists())) =>
            {
                thread::sleep(Duration::from_millis(200));
            }
            Err(error) => return Err(error),
        }
    }
}

fn write_state(path: &Path, state: &[u8]) -> io::Result<()> {
    OpenOptions::new().write(true).open(path)?.write_all(state)
}
