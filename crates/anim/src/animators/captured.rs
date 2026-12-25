//! What the clips playing on a character hold of its face (face capture
//! C3b): a clip that keys a FaceControls' controls, such as a face take's,
//! is a performance, and the face's own blinks, glances, brow and head
//! motion and lip sync step aside for the parts it moves.

use axcenity_core::face::{CaptureMask, CapturePart};

use super::*;
use crate::controller::Parameters;
use crate::files::PropertyName;
use crate::property_clip::resolve_target;

/// What the clips `running` plays on `owner` hold of its FaceControls
/// `face` (bound as `rig`): each part a clip keys a control of, by the
/// clip's weight, and the head too when that clip also keys the head or
/// neck bone. `None` when no clip keys the face.
pub(super) fn captured(
    world: &World,
    owner: InstanceId,
    face: InstanceId,
    rig: &FaceRig,
    running: &Running,
) -> Option<CaptureMask> {
    let mut mask = CaptureMask::default();
    let mut hold = |clip: &Clip, weight: f32| {
        // Tracks of one target come together: resolve each target once.
        let mut last: Option<(&str, bool)> = None;
        let mut keyed = false;
        for track in &clip.file().tracks {
            let PropertyName::Face(control) = track.property else {
                continue;
            };
            let on_face = match last {
                Some((target, on)) if target == track.target => on,
                _ => {
                    let on = resolve_target(world, owner, &track.target) == Some(face);
                    last = Some((&track.target, on));
                    on
                }
            };
            if let (true, Some(part)) = (on_face, CapturePart::of_control(control as usize)) {
                mask.hold(part, weight);
                keyed = true;
            }
        }
        if keyed && rig.life.head_and_neck().any(|bone| clip.tracks_bone(bone)) {
            mask.hold(CapturePart::Head, weight);
        }
    };
    if let Some(machine) = &running.machine {
        let none = Parameters::default();
        let parameters = running
            .animator
            .and_then(|id| world.animator(id))
            .map_or(&none, |live| &live.parameters);
        let state = machine.machine.current.state;
        if let Some(clip) = machine.compiled.main_clip(state, parameters) {
            hold(clip, 1.0);
        }
    }
    for layer in &running.layers {
        hold(&layer.clip, layer.weight);
    }
    (!mask.is_empty()).then_some(mask)
}
