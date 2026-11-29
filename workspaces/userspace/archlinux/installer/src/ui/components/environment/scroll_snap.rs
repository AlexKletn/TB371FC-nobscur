use std::{cell::Cell, rc::Rc};

use obscur_kit::{
    App,
    geometry::Point,
    identity::{InternedSymbol, NodeId},
    interaction::{event::UiEvent, pointer::PointerEventKind},
    runtime::UiRuntime,
    view::view::{TEST_ID, ViewValue},
};

pub(super) fn bind(app: App) -> App {
    let control = app.control();
    let configured = Rc::new(Cell::new(None));
    let scrollbar_pressed = Rc::new(Cell::new(None));
    app.on_command(
        InternedSymbol::named("environment_snap"),
        move |event: &mut UiEvent| {
            let Some(target) = event.target() else {
                return;
            };
            let pointer = event.pointer();
            let wheel = event.wheel().is_some();
            let configured = Rc::clone(&configured);
            let scrollbar_pressed = Rc::clone(&scrollbar_pressed);
            control.with_runtime(move |runtime| {
                let Some(scroller) = scroller_for(runtime, target) else {
                    return;
                };
                let released_scrollbar = match pointer.map(|event| event.kind()) {
                    Some(PointerEventKind::Down) => {
                        scrollbar_pressed.set((target == scroller).then_some(scroller));
                        false
                    }
                    Some(PointerEventKind::Up) => scrollbar_pressed.take() == Some(scroller),
                    _ => false,
                };
                let geometry = (scroller, runtime.viewport());
                let changed = configured.get() != Some(geometry);
                if !changed && !released_scrollbar {
                    return;
                }
                let Some(candidates) = card_centers(runtime, scroller) else {
                    return;
                };
                if changed && runtime.set_scroll_snap_points(scroller, &candidates) {
                    configured.set(Some(geometry));
                }
                if released_scrollbar || wheel {
                    runtime.snap_scroll_to_nearest(scroller, &candidates, 0.18);
                }
            });
        },
    )
}

fn scroller_for(runtime: &UiRuntime, target: NodeId) -> Option<NodeId> {
    let mut current = Some(target);
    while let Some(id) = current {
        let node = runtime.tree().get(id)?;
        if node.props().iter().any(|prop|
            prop.name() == TEST_ID
                && matches!(prop.value(), ViewValue::Text(value) if value.as_ref() == "environment-scroll"))
        {
            return Some(id);
        }
        current = node.logical_parent().parent();
    }
    None
}

fn card_centers(runtime: &UiRuntime, scroller: NodeId) -> Option<Vec<Point>> {
    let boxes = runtime.layout_boxes();
    let viewport = boxes.get(&scroller)?;
    let track = runtime.tree().get(scroller)?.children().first()?;
    // The trailing spacer gives the final card room to reach the center.
    let (_, cards) = runtime.tree().get(*track)?.children().split_last()?;
    let viewport_center = viewport.origin().x + viewport.size().width / 2.0;
    let scroll = runtime.scroll_left(scroller);
    cards
        .iter()
        .map(|card| {
            let card = boxes.get(card)?;
            let center = card.origin().x + card.size().width / 2.0;
            Some(Point::new(center - viewport_center + scroll, 0.0))
        })
        .collect()
}
