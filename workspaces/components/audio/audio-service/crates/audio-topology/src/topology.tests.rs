use super::Topology;

#[test]
fn loads_configured_channel_counts() {
    let topology = Topology::parse(
        r#"
card = "Example"
verb = "HiFi"

[playback]
device = "Headphones"
pcm = 2
channels = 2

[capture]
device = "Mic"
pcm = 5
channels = 1
"#,
    )
    .unwrap();

    assert_eq!(topology.playback.unwrap().channels.get(), 2);
    assert_eq!(topology.capture.unwrap().pcm, 5);
}

#[test]
fn rejects_an_endpoint_without_channels() {
    let config =
        "card = 'Example'\nverb = 'HiFi'\n[capture]\ndevice = 'Mic'\npcm = 0\nchannels = 0";
    assert!(Topology::parse(config).is_err());
}
