use super::*;

#[test]
fn only_the_matching_f2fs_root_mount_counts() {
    let mounts = "31 1 8:15 / /mnt rw - f2fs /dev/sda15 rw\n32 1 8:2 / / rw - ext4 /dev/sda2 rw";
    assert!(!root_is_f2fs(mounts, "8:15"));
    assert!(!root_is_f2fs(mounts, "8:2"));
    assert!(root_is_f2fs("32 1 8:15 / / rw - f2fs /dev/root rw", "8:15"));
}
