// SPDX-License-Identifier: GPL-2.0-only

use std::io;

#[cfg(test)]
#[path = "qcom_mac.tests.rs"]
mod tests;

pub(crate) fn parse(value: &str) -> io::Result<[u8; 6]> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "invalid factory Wi-Fi MAC");
    let raw = value
        .trim_matches(|character: char| character == '\0' || character.is_ascii_whitespace())
        .lines()
        .find_map(|line| line.trim().strip_prefix("Intf0MacAddress="))
        .filter(|address| {
            address.len() == 12 && address.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .ok_or_else(invalid)?;

    let mut address = [0; 6];
    for (index, byte) in address.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&raw[index * 2..index * 2 + 2], 16).map_err(|_| invalid())?;
    }
    if address == [0; 6] || address[0] & 1 != 0 {
        return Err(invalid());
    }
    Ok(address)
}
