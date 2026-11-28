use super::AudioTarget;

#[test]
fn reads_named_card_and_mixer_control() {
    let target = AudioTarget::parse(
        "alsa_card = Example\nalsa_control = Main Volume\npipewire_node = filter-input",
    )
    .unwrap();
    assert_eq!(target.alsa_card.as_deref(), Some("Example"));
    assert_eq!(target.alsa_control.as_deref(), Some("Main Volume"));
    assert_eq!(target.pipewire_node, "filter-input");
}

#[test]
fn rejects_missing_values_and_unknown_keys() {
    assert!(AudioTarget::parse("alsa_card = ").is_err());
    assert!(AudioTarget::parse("asla_card = Example").is_err());
}

#[test]
fn mixer_is_optional_but_requires_both_fields() {
    let target = AudioTarget::parse("").unwrap();
    assert!(target.alsa_card.is_none());
    assert!(target.alsa_control.is_none());
    assert!(AudioTarget::parse("alsa_card = Example").is_err());
    assert!(AudioTarget::parse("alsa_control = Main").is_err());
}
