use super::*;

#[test]
fn android_shares_userdata_capacity_with_arch() {
    let storage = Storage::new(&Localizer::default(), true).unwrap();
    storage.set_android(true);
    assert_eq!(
        storage.summary().as_deref(),
        Some("userdata · F2FS · 223.64 GiB · /userspace/archlinux · /userspace/android"),
    );
    storage.set_android(false);
    assert_eq!(
        storage.summary().as_deref(),
        Some("userdata · F2FS · 223.64 GiB · /userspace/archlinux"),
    );
    assert!(format!("{:?}", storage.view()).contains("boot_b"));
}
