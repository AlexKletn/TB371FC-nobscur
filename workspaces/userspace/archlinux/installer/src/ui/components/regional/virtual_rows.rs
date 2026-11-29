use obscur_kit::view::view::{
    TEST_ID, VIRTUAL_COLLECTION, VIRTUAL_ROW_EXTENT, View, ViewFragment, ViewNode, ViewProperty,
    ViewValue,
};

pub(super) const ROW_HEIGHT_PX: i64 = 56;

pub(super) fn configure(view: View, cities_reset: u64, locales_reset: u64) -> View {
    View::from_fragment(configure_fragment(
        view.into_fragment(),
        [
            ("timezone-cities", cities_reset),
            ("regional-locales", locales_reset),
        ],
        None,
    ))
}

fn configure_fragment(
    fragment: ViewFragment,
    lists: [(&str, u64); 2],
    reset: Option<u64>,
) -> ViewFragment {
    ViewFragment::from_nodes(
        fragment
            .into_nodes()
            .into_iter()
            .map(|mut node| {
                if let ViewNode::Element {
                    component,
                    props,
                    children,
                    ..
                } = &mut node
                {
                    if *component == VIRTUAL_COLLECTION {
                        if let Some(token) = reset {
                            // Runtime-loaded VirtualFor uses a 24 px default for its scroll geometry.
                            if let Some(extent) = props
                                .iter_mut()
                                .find(|prop| prop.name() == VIRTUAL_ROW_EXTENT)
                            {
                                *extent = ViewProperty::new(
                                    VIRTUAL_ROW_EXTENT,
                                    ViewValue::Int(ROW_HEIGHT_PX),
                                );
                            }
                            return node.with_virtual_scroll_reset(token);
                        }
                    } else {
                        let container_reset = props.iter().find_map(|prop| {
                            if prop.name() == TEST_ID
                                && let ViewValue::Text(id) = prop.value()
                            {
                                return lists.iter().find_map(|(name, token)| {
                                    (id.as_ref() == *name).then_some(*token)
                                });
                            }
                            None
                        });
                        *children = configure_fragment(
                            std::mem::take(children),
                            lists,
                            container_reset.or(reset),
                        );
                    }
                }
                node
            })
            .collect(),
    )
}
