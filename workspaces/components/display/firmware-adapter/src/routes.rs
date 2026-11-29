use std::{fs, io, path::Path};

pub(crate) enum Route {
    Reject,
    File(String),
    QcomMac(String),
}

pub(crate) fn lookup(map: &Path, firmware: &str) -> io::Result<Option<Route>> {
    let contents = fs::read_to_string(map)?;
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split_ascii_whitespace();
        let route = match (fields.next(), fields.next(), fields.next(), fields.next()) {
            (Some(name), Some("-"), None, None) => (name, Route::Reject),
            (Some(name), Some(key), None, None) => (name, Route::File(key.to_owned())),
            (Some(name), Some(key), Some("qcom-mac"), None) => {
                (name, Route::QcomMac(key.to_owned()))
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "expected firmware name, key and optional qcom-mac format",
                ));
            }
        };
        if route.0 == firmware {
            return Ok(Some(route.1));
        }
    }
    Ok(None)
}
