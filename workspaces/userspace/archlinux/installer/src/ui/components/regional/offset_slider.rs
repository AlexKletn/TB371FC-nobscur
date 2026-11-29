use obscur_kit::{
    ScreenRow,
    view::view::{TEST_ID, View, ViewFragment, ViewNode, ViewValue},
    widgets::slider::Slider,
};

pub(super) fn paint(view: View, position: f32, maximum: usize) -> View {
    let slider = Slider::new(position).over(0.0, maximum as f32);
    let mut nodes = view.into_fragment().into_nodes();
    paint_control(&mut nodes, &slider);
    View::from_fragment(ViewFragment::from_nodes(nodes))
}

fn paint_control(nodes: &mut [ViewNode], slider: &Slider) -> bool {
    for node in nodes {
        let ViewNode::Element {
            props, children, ..
        } = node
        else {
            continue;
        };
        if props.iter().any(|prop| {
            prop.name() == TEST_ID
                && matches!(prop.value(), ViewValue::Text(id) if id.as_ref() == "timezone-offset-slider")
        }) {
            *children = slider.contents();
            return true;
        }
        let mut nested = std::mem::take(children).into_nodes();
        let painted = paint_control(&mut nested, slider);
        *children = ViewFragment::from_nodes(nested);
        if painted {
            return true;
        }
    }
    false
}

pub(super) fn marks(offsets: &[i32], utc: usize) -> Vec<ScreenRow> {
    let last = offsets.len().saturating_sub(1);
    let labeled = [0, utc / 2, utc, utc + (last - utc) / 2, last];
    offsets
        .iter()
        .enumerate()
        .map(|(index, &offset)| {
            let major = labeled.contains(&index);
            let class = if index == 0 {
                "regional-offset-label regional-offset-label-first"
            } else if index == last {
                "regional-offset-label regional-offset-label-last"
            } else {
                "regional-offset-label"
            };
            let position = 100.0 * index as f64 / last.max(1) as f64;
            [
                ("id".into(), ViewValue::Int(index as i64)),
                (
                    "position".into(),
                    ViewValue::from(format!("left: {position:.4}%;")),
                ),
                ("major".into(), ViewValue::from(major)),
                (
                    "mark".into(),
                    ViewValue::from(if major {
                        "regional-offset-tick regional-offset-tick-major"
                    } else {
                        "regional-offset-tick"
                    }),
                ),
                ("label_class".into(), ViewValue::from(class)),
                (
                    "label".into(),
                    ViewValue::from(super::catalog::utc_label(offset)),
                ),
            ]
            .into_iter()
            .collect()
        })
        .collect()
}
