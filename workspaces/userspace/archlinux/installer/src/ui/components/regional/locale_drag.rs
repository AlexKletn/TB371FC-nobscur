use std::{cell::RefCell, rc::Rc};

use obscur_kit::{
    App,
    identity::{InternedSymbol, NodeId},
    interaction::{
        event::UiEvent,
        pointer::{PointerEventKind, PointerId},
    },
    motion::{track::Easing, transition::SharedElementKey},
    runtime::{UiRuntime, frame::FrameReason},
    view::view::{
        SHARED_ELEMENT_KEY, TEST_ID, View, ViewFragment, ViewNode, ViewProperty, ViewValue,
    },
};

use super::Regional;

struct LocaleDrag {
    pointer: PointerId,
    locale: String,
    centers: Vec<f32>,
    rows: Vec<NodeId>,
    start_y: f32,
    from: usize,
}

impl LocaleDrag {
    fn destination(&self, y: f32) -> usize {
        let center = self.centers[self.from] + y - self.start_y;
        self.centers
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (*a - center).abs().total_cmp(&(*b - center).abs()))
            .map_or(self.from, |(index, _)| index)
    }

    fn preview(&self, y: f32) -> (usize, usize, f32, f32) {
        let direction = if self.from + 1 < self.centers.len() {
            self.from + 1
        } else {
            self.from - 1
        };
        let spacing = (self.centers[direction] - self.centers[self.from]).abs();
        (self.from, self.destination(y), y - self.start_y, spacing)
    }

    fn drop_destination(&self, kind: PointerEventKind, y: f32) -> Option<usize> {
        (kind == PointerEventKind::Up).then(|| self.destination(y))
    }
}

pub(super) fn bind(app: App, regional: &Rc<Regional>) -> App {
    let drag = Rc::new(RefCell::<Option<LocaleDrag>>::new(None));
    let start = Rc::clone(&drag);
    let movement = Rc::clone(&drag);
    let control = app.control();
    let move_control = control.clone();
    let regional = Rc::clone(regional);
    let order = Rc::clone(&regional);
    let finish = Rc::clone(&regional);
    let end_control = control.clone();
    app.on_command(
        InternedSymbol::named("locale_drag_start"),
        move |event: &mut UiEvent| {
            let (Some(pointer), Some(target)) = (event.pointer(), event.target()) else {
                return;
            };
            event.prevent_default();
            let start = Rc::clone(&start);
            let regional = Rc::clone(&regional);
            control.with_runtime(move |runtime| {
                if start.borrow().is_some() {
                    return;
                }
                let Some((row, id)) = sortable_ancestor(runtime, target) else {
                    return;
                };
                let Some(list) = runtime
                    .tree()
                    .get(row)
                    .and_then(|row| row.logical_parent().parent())
                else {
                    return;
                };
                let scroll = runtime.scroll_top(list);
                let Some(list) = runtime.tree().get(list) else {
                    return;
                };
                let rows = list.child_nodes().to_vec();
                let centers: Vec<_> = rows
                    .iter()
                    .filter_map(|child| runtime.layout_boxes().get(child))
                    .map(|bounds| bounds.origin().y + bounds.size().height / 2.0 - scroll)
                    .collect();
                let selection = regional.selection.borrow();
                let Some(from) = selection.ordered().iter().position(|locale| *locale == id) else {
                    return;
                };
                if centers.len() != selection.ordered().len() || centers.len() < 2 {
                    return;
                }
                drop(selection);
                if runtime.capture_pointer(pointer.pointer(), target) {
                    start.replace(Some(LocaleDrag {
                        pointer: pointer.pointer(),
                        locale: id,
                        centers,
                        rows,
                        start_y: pointer.position().y,
                        from,
                    }));
                    regional.publish_drag_preview(Some((from, from, 0.0, 0.0)));
                    runtime.request_frame(FrameReason::UiCommit);
                }
            });
        },
    )
    .on_command(
        InternedSymbol::named("locale_drag_move"),
        move |event: &mut UiEvent| {
            let Some(pointer) = event.pointer() else {
                return;
            };
            let drag = movement.borrow();
            let Some(drag) = drag
                .as_ref()
                .filter(|drag| drag.pointer == pointer.pointer())
            else {
                return;
            };
            let y = pointer.position().y;
            order.publish_drag_preview(Some(drag.preview(y)));
            move_control.with_runtime(|runtime| {
                runtime.request_frame(FrameReason::UiCommit);
            });
        },
    )
    .on_command(
        InternedSymbol::named("locale_drag_end"),
        move |event: &mut UiEvent| {
            let Some(pointer) = event.pointer() else {
                return;
            };
            if !drag
                .borrow()
                .as_ref()
                .is_some_and(|drag| drag.pointer == pointer.pointer())
            {
                return;
            }
            let active = drag.take().expect("matching drag");
            let previous_order = finish.selection.borrow().ordered().to_vec();
            if let Some(to) = active.drop_destination(pointer.kind(), pointer.position().y) {
                finish.selection.borrow_mut().move_to(&active.locale, to);
            }
            finish.publish_selected_locales();
            end_control.with_runtime(move |runtime| {
                let motion_enabled = runtime
                    .computed_style(active.rows[active.from])
                    .and_then(|style| {
                        style.custom_property(InternedSymbol::named("--locale-settle"))
                    })
                    .is_some();
                if motion_enabled {
                    for (row, locale) in active.rows.into_iter().zip(previous_order) {
                        let Some(surface) = runtime
                            .tree()
                            .get(row)
                            .and_then(|row| row.child_nodes().first().copied())
                        else {
                            continue;
                        };
                        let key = format!("locale-sort:{locale}");
                        runtime.queue_shared_element(
                            surface,
                            SharedElementKey::new(key),
                            0.15,
                            Easing::EaseOut,
                        );
                    }
                }
                runtime.release_pointer_capture(pointer.pointer());
                runtime.request_frame(FrameReason::UiCommit);
            });
        },
    )
}

pub(super) fn mark_rows(view: View) -> View {
    View::from_fragment(mark_fragment(view.into_fragment()))
}

fn mark_fragment(fragment: ViewFragment) -> ViewFragment {
    ViewFragment::from_nodes(
        fragment
            .into_nodes()
            .into_iter()
            .map(|mut node| {
                if let ViewNode::Element {
                    props, children, ..
                } = &mut node
                {
                    if let Some(key) = props.iter().find_map(|prop| {
                        if prop.name() == TEST_ID
                            && let ViewValue::Text(value) = prop.value()
                        {
                            return value.starts_with("locale-sort:").then(|| value.clone());
                        }
                        None
                    }) {
                        props.push(ViewProperty::new(SHARED_ELEMENT_KEY, ViewValue::Text(key)));
                    } else {
                        *children = mark_fragment(std::mem::take(children));
                    }
                }
                node
            })
            .collect(),
    )
}

fn sortable_ancestor(runtime: &UiRuntime, mut target: NodeId) -> Option<(NodeId, String)> {
    loop {
        let node = runtime.tree().get(target)?;
        if let Some(locale) = node.props().iter().find_map(|prop| {
            if prop.name() == TEST_ID
                && let ViewValue::Text(value) = prop.value()
            {
                return value.strip_prefix("locale-sort:");
            }
            None
        }) {
            return Some((target, locale.into()));
        }
        target = node.logical_parent().parent()?;
    }
}

#[cfg(test)]
#[path = "locale_drag.tests.rs"]
mod tests;
