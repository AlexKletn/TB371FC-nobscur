use super::parse;

#[test]
fn extracts_the_primary_address_from_qualcomm_text() {
    assert_eq!(
        parse("Intf0MacAddress=021A2b3C4d5E\r\nIntf1MacAddress=FFFFFFFFFFFF\nEND\0").unwrap(),
        [0x02, 0x1a, 0x2b, 0x3c, 0x4d, 0x5e],
    );
}

#[test]
fn rejects_missing_malformed_zero_and_multicast_addresses() {
    for value in [
        "Intf1MacAddress=021A2B3C4D5E",
        "Intf0MacAddress=021A2B3C4D5Z",
        "Intf0MacAddress=000000000000",
        "Intf0MacAddress=011A2B3C4D5E",
    ] {
        assert_eq!(
            parse(value).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
    }
}
