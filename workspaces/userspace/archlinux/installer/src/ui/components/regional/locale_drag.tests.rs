use super::*;

#[test]
fn dragged_row_uses_its_center_and_only_commits_on_release() {
    let drag = LocaleDrag {
        pointer: PointerId::MOUSE,
        locale: "en_US.UTF-8".into(),
        centers: vec![100.0, 160.0, 220.0],
        rows: Vec::new(),
        start_y: 175.0,
        from: 1,
    };
    assert_eq!(drag.destination(190.0), 1);
    assert_eq!(drag.destination(206.0), 2);
    assert_eq!(drag.preview(206.0), (1, 2, 31.0, 60.0));
    assert_eq!(drag.destination(144.0), 0);
    assert_eq!(drag.drop_destination(PointerEventKind::Cancel, 206.0), None);
    assert_eq!(drag.drop_destination(PointerEventKind::Up, 206.0), Some(2));
}
