use std::{env, fs, net::Ipv4Addr, path::PathBuf, process::Command};

pub(crate) struct SshStatus {
    pub address: Option<Ipv4Addr>,
    pub password: Option<String>,
}

impl SshStatus {
    pub fn demo() -> Self {
        Self {
            address: None,
            password: Some("a1b2c3d4".into()),
        }
    }

    pub fn read() -> Self {
        let password = env::var_os("CREDENTIALS_DIRECTORY")
            .map(|path| PathBuf::from(path).join("ssh-password"))
            .and_then(|path| fs::read_to_string(path).ok())
            .map(|value| value.trim().to_owned())
            .filter(|value| value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_hexdigit()));
        let address = Command::new("ip")
            .args(["-o", "-4", "address", "show", "up", "scope", "global"])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| {
                let text = String::from_utf8_lossy(&output.stdout);
                text.lines().find_map(|line| {
                    let address = line.split_whitespace().nth(3)?.split_once('/')?.0;
                    address.parse().ok()
                })
            });
        Self { address, password }
    }
}
