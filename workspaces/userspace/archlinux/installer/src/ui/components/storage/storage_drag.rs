use std::{cell::Cell, rc::Rc};

use obscur_kit::{
    App,
    geometry::{Point, Rect},
    identity::InternedSymbol,
    interaction::{
        event::UiEvent,
        pointer::{PointerEventKind, PointerId},
    },
    runtime::{UiRuntime, frame::FrameReason},
    view::view::{TEST_ID, ViewValue},
};

use super::Storage;

#[derive(Clone, Copy)]
struct StorageDrag {
    pointer: PointerId,
    planned: Rect,
    origin: Point,
    existing: Option<Rect>,
}

pub(super) fn bind(mut app: App, storage: &Rc<Storage>) -> App {
    for (command, included) in [
        ("storage_add_android", true),
        ("storage_remove_android", false),
    ] {
        let storage = Rc::clone(storage);
        app = app.on_command(InternedSymbol::named(command), move || {
            storage.set_android(included)
        });
    }
    let drag = Rc::new(Cell::<Option<StorageDrag>>::new(None));
    {
        let state = Rc::clone(&drag);
        let storage = Rc::clone(storage);
        let control = app.control();
        app = app.on_command(
            InternedSymbol::named("storage_drag_android"),
            move |event: &mut UiEvent| {
                let (Some(pointer), Some(target)) = (event.pointer(), event.target()) else {
                    return;
                };
                if state.get().is_some() {
                    return;
                }
                event.prevent_default();
                let state = Rc::clone(&state);
                let storage = Rc::clone(&storage);
                control.with_runtime(move |runtime| {
                    if state.get().is_some() {
                        return;
                    }
                    let Some(plan_track) = bounds(runtime, "storage-plan-track") else {
                        return;
                    };
                    if plan_track.size.width <= 0.0 {
                        return;
                    }
                    let id = pointer.pointer();
                    if !runtime.capture_pointer(id, target) {
                        return;
                    }
                    storage.mark_drop(false, Some((0.0, 0.0)));
                    state.set(Some(StorageDrag {
                        pointer: id,
                        planned: plan_track,
                        origin: pointer.position(),
                        existing: bounds(runtime, "storage-current-userdata"),
                    }));
                    runtime.request_frame(FrameReason::UiCommit);
                });
            },
        );
    }
    let motion = Rc::clone(&drag);
    let move_storage = Rc::clone(storage);
    let end_storage = Rc::clone(storage);
    let move_control = app.control();
    let end_control = app.control();
    app.on_command(
        InternedSymbol::named("storage_drag_move"),
        move |event: &mut UiEvent| {
            let Some(pointer) = event.pointer() else {
                return;
            };
            let Some(active) = motion
                .get()
                .filter(|active| active.pointer == pointer.pointer())
            else {
                return;
            };
            let position = pointer.position();
            move_storage.mark_drop(
                over_userdata(active.planned, active.existing, position),
                Some((position.x - active.origin.x, position.y - active.origin.y)),
            );
            move_control.with_runtime(|runtime| {
                runtime.request_frame(FrameReason::UiCommit);
            });
        },
    )
    .on_command(
        InternedSymbol::named("storage_drag_end"),
        move |event: &mut UiEvent| {
            let Some(pointer) = event.pointer() else {
                return;
            };
            let Some(active) = drag
                .get()
                .filter(|active| active.pointer == pointer.pointer())
            else {
                return;
            };
            drag.set(None);
            let position = pointer.position();
            let tap = (position.x - active.origin.x).hypot(position.y - active.origin.y) < 5.0;
            if pointer.kind() == PointerEventKind::Up
                && (tap || over_userdata(active.planned, active.existing, position))
            {
                end_storage.set_android(true);
            }
            end_storage.mark_drop(false, None);
            end_control.with_runtime(move |runtime| {
                runtime.release_pointer_capture(pointer.pointer());
                runtime.request_frame(FrameReason::UiCommit);
            });
        },
    )
}

fn over_userdata(plan: Rect, existing: Option<Rect>, position: Point) -> bool {
    plan.contains(position) || existing.is_some_and(|bounds| bounds.contains(position))
}

fn bounds(runtime: &UiRuntime, test_id: &str) -> Option<Rect> {
    let (id, _) = runtime.tree().iter().find(|(_, node)| {
        node.props().iter().any(|prop| {
            prop.name() == TEST_ID
                && matches!(prop.value(), ViewValue::Text(value) if value.as_ref() == test_id)
        })
    })?;
    let bounds = runtime.presented_physical_bounds(id)?;
    let scale = runtime.device_scale();
    Some(Rect::new(
        Point::new(bounds.origin.x / scale, bounds.origin.y / scale),
        obscur_kit::geometry::Size::new(bounds.size.width / scale, bounds.size.height / scale),
    ))
}
