use super::*;

#[test]
fn strips_only_a_numeric_ucm_instance_prefix() {
    assert_eq!(unprefixed_pcm("_ucm0001.hw:Example,2"), "hw:Example,2");
    assert_eq!(unprefixed_pcm("hw:Example,2"), "hw:Example,2");
    assert_eq!(
        unprefixed_pcm("_ucmfoo.hw:Example,2"),
        "_ucmfoo.hw:Example,2"
    );
}

#[test]
fn detects_a_channel_mismatch() {
    let error = require_match("CaptureChannels", "1", "2").unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(error.to_string().contains("CaptureChannels"));
}
