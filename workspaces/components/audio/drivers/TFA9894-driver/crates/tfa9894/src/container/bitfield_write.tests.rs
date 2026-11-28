use super::*;

#[test]
fn preserves_unrelated_bits_for_the_container_register_update() {
    let field = BitfieldWrite::decode([0x02, 0, 0x41, 0x22]).unwrap();
    assert_eq!(field.register(), 0x22);
    assert_eq!(field.merge(0xffff), 0xffef);
}

#[test]
fn allows_full_width_and_rejects_out_of_register_fields() {
    let full = BitfieldWrite::decode([0x34, 0x12, 0x0f, 0x80]).unwrap();
    assert_eq!(full.merge(0xffff), 0x1234);
    assert_eq!(BitfieldWrite::decode([1, 0, 0xf1, 0x80]), None);
}
