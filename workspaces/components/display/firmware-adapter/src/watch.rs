use std::{fs, io, path::Path, thread, time::Duration};

use crate::{request, routes};

pub(crate) fn serve(map: &Path, socket: &Path, root: &Path) -> io::Result<()> {
    loop {
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            let directory = entry.path();
            if !directory.join("loading").exists() {
                continue;
            }
            let firmware = entry.file_name().to_string_lossy().replace('!', "/");
            if let Some(route) = routes::lookup(map, &firmware)?
                && let Err(error) = request::deliver(socket, &route, &directory)
                && error.kind() != io::ErrorKind::NotFound
            {
                eprintln!("firmware-adapter: {firmware}: {error}");
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
}
