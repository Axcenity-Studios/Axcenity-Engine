//! What each block looks like as a node: its title, its pins and the names
//! on them. The pieces come from the block's own `sections` (or a
//! reporter's `reporter_parts`), so a node always has the same inputs and
//! menus as its block; this file only names them.

use super::*;
use axcenity_locale::{tr_args, tr_ctx};

/// The exec outputs a block's node has, with their names, top to bottom.
/// Events have one (what runs when it happens); C-shaped blocks one per
/// mouth and then Completed; blocks that never finish have no Then.
pub(super) fn exec_outs(kind: &BlockKind) -> Vec<(Out, &'static str)> {
    let mut outs = own_exec_outs(kind);
    // A function in one of its values is one more place blocks run from,
    // before Completed.
    let own = outs
        .iter()
        .filter(|(out, _)| matches!(out, Out::Body(_)))
        .count();
    let at = if matches!(outs.last(), Some((Out::Then, _))) {
        outs.len() - 1
    } else {
        outs.len()
    };
    for mouth in (own..kind.bodies().len()).rev() {
        outs.insert(at, (Out::Body(mouth), tr("Function")));
    }
    outs
}

const SEQUENCE_LABELS: [&str; 12] = [
    tr_key("Then 0"),
    tr_key("Then 1"),
    tr_key("Then 2"),
    tr_key("Then 3"),
    tr_key("Then 4"),
    tr_key("Then 5"),
    tr_key("Then 6"),
    tr_key("Then 7"),
    tr_key("Then 8"),
    tr_key("Then 9"),
    tr_key("Then 10"),
    tr_key("Then 11"),
];

fn own_exec_outs(kind: &BlockKind) -> Vec<(Out, &'static str)> {
    match kind {
        BlockKind::Unattached { .. }
        | BlockKind::TopCode { .. }
        | BlockKind::StopScript
        | BlockKind::DestroyScript
        | BlockKind::Break
        | BlockKind::Continue
        | BlockKind::Return { .. } => Vec::new(),
        kind if kind.is_event() => vec![(Out::Body(0), "")],
        BlockKind::Repeat { .. }
        | BlockKind::RepeatUntil { .. }
        | BlockKind::ForRange { .. }
        | BlockKind::ForEachInList { .. }
        | BlockKind::ForEachTagged { .. }
        | BlockKind::ForEachRow { .. }
        | BlockKind::ForEachChild { .. }
        | BlockKind::ForEachPartInRadius { .. }
        | BlockKind::ForEachPartTouching { .. }
        | BlockKind::While { .. }
        | BlockKind::RepeatLoop { .. }
        | BlockKind::NumericFor { .. }
        | BlockKind::GenericFor { .. } => {
            vec![
                (Out::Body(0), tr("Loop Body")),
                (Out::Then, tr("Completed")),
            ]
        }
        BlockKind::Sequence { branches } => (0..branches.len())
            .map(|i| {
                (
                    Out::Body(i),
                    SEQUENCE_LABELS.get(i).map_or(tr("Then"), |label| tr(label)),
                )
            })
            .collect(),
        BlockKind::CooldownGate { .. } => {
            vec![(Out::Body(0), tr("Allowed")), (Out::Then, tr("Completed"))]
        }
        BlockKind::SpawnAsync { .. } => {
            vec![
                (Out::Body(0), tr("Async Body")),
                (Out::Then, tr("Completed")),
            ]
        }
        BlockKind::SlideTo { .. }
        | BlockKind::RotateTo { .. }
        | BlockKind::TweenProperty { .. }
        | BlockKind::Tween { .. }
        | BlockKind::SlideIn { .. }
        | BlockKind::SlideOut { .. }
        | BlockKind::FadeIn { .. }
        | BlockKind::FadeOut { .. }
        | BlockKind::TweenPivot { .. } => {
            vec![(Out::Then, ""), (Out::Body(0), tr("Completed"))]
        }
        BlockKind::Connect { .. } => {
            vec![(Out::Body(0), tr("On Event")), (Out::Then, tr("Completed"))]
        }
        BlockKind::DefineFunction { .. } | BlockKind::DoBlock { .. } => {
            vec![
                (Out::Body(0), tr_ctx("graph", "Body")),
                (Out::Then, tr("Completed")),
            ]
        }
        BlockKind::Forever { .. } => vec![(Out::Body(0), tr("Loop Body"))],
        // An if is a Branch whose False isn't wired yet.
        BlockKind::If { .. } | BlockKind::IfElse { .. } => vec![
            (Out::Body(0), tr("True")),
            (Out::Body(1), tr("False")),
            (Out::Then, tr("Completed")),
        ],
        _ => vec![(Out::Then, "")],
    }
}

/// Whether a block's node has an exec input: every block in a stack.
pub(super) fn has_exec_in(kind: &BlockKind) -> bool {
    !kind.is_event()
}

/// A block's node title, and the names of its menus and inputs in the
/// order its parts show them (labels and icons aside).
pub(super) fn block_names(kind: &BlockKind) -> (&'static str, Vec<&'static str>) {
    match kind {
        BlockKind::WhenStarted { .. } => (tr("When Script Starts"), vec![]),
        BlockKind::WhenTouched { .. } => (
            tr("When Touched"),
            vec![tr("Part"), tr_ctx("graph", "Filter")],
        ),
        BlockKind::WhenTouchEnds { .. } => (
            tr("When Touch Ends"),
            vec![tr("Part"), tr_ctx("graph", "Filter")],
        ),
        BlockKind::WhenStreamedIn { .. } => (tr("When Streamed In"), vec![tr("Object")]),
        BlockKind::WhenStreamedOut { .. } => (tr("When Streamed Out"), vec![tr("Object")]),
        BlockKind::WhenKeyPressed { .. } => (tr("When Key Pressed"), vec![tr("Key")]),
        BlockKind::WhenKeyReleased { .. } => (tr("When Key Released"), vec![tr("Key")]),
        BlockKind::WhenPlayerJoins { .. } => (tr("When Player Joins"), vec![]),
        BlockKind::WhenPlayerLeaves { .. } => (tr("When Player Leaves"), vec![]),
        BlockKind::WhenCharacterSpawns { .. } => (tr("When Character Spawns"), vec![]),
        BlockKind::WhenPlayerDies { .. } => (tr("When Player Dies"), vec![]),
        BlockKind::WhenChildAdded { .. } => (tr("When Child Added"), vec![tr("Object")]),
        BlockKind::WhenChildRemoved { .. } => (tr("When Child Removed"), vec![tr("Object")]),
        BlockKind::WhenTagAdded { .. } => (tr("When Tag Added"), vec![tr("Tag")]),
        BlockKind::WhenTagRemoved { .. } => (tr("When Tag Removed"), vec![tr("Tag")]),
        BlockKind::WhenRemoteFires { .. } => (
            tr("When Remote Fires"),
            vec![tr("Remote"), tr_ctx("graph", "Side")],
        ),
        BlockKind::Disconnect { .. } => (tr("Disconnect"), vec![tr("Connection")]),
        BlockKind::WhenClicked { .. } => (tr("When Button Clicked"), vec![tr("Button")]),
        BlockKind::WhenMouseEnters { .. } => (tr("When Mouse Enters"), vec![tr("Element")]),
        BlockKind::WhenMouseLeaves { .. } => (tr("When Mouse Leaves"), vec![tr("Element")]),
        BlockKind::WhenValueChanged { .. } => (tr("When Value Changes"), vec![tr("Widget")]),
        BlockKind::EveryFrame { .. } => (tr("Every Frame"), vec![]),
        BlockKind::BeforePhysics { .. } => (tr("Before Physics"), vec![]),
        BlockKind::BeforeRender { .. } => (tr("Before Drawing"), vec![]),
        BlockKind::WhenEventFired { .. } => (tr("When Event Fires"), vec![tr("Event")]),
        BlockKind::FireEvent { .. } => (tr("Fire Event"), vec![tr("Event")]),
        BlockKind::DestroyAfter { .. } => (tr("Destroy After"), vec![tr("Object"), tr("Seconds")]),
        BlockKind::WhenSoundEnded { .. } => (tr("When Sound Ends"), vec![tr("Sound")]),
        BlockKind::WhenCutsceneFinished { .. } => {
            (tr("When Cutscene Finishes"), vec![tr("Sequence")])
        }
        BlockKind::WhenStateChanged { .. } => (tr("When State Changes"), vec![tr("Animator")]),
        BlockKind::WhenAnimationEvent { .. } => (
            tr("When Animation Event"),
            vec![tr("Animator"), tr("Event")],
        ),
        BlockKind::WhenAnimationFinished { .. } => (
            tr("When Animation Finishes"),
            vec![tr("Animation"), tr("Animator")],
        ),
        BlockKind::WhenAgentSenses { .. } => (
            tr("When Agent Senses Player"),
            vec![tr("Agent"), tr("Sense")],
        ),
        BlockKind::WhenAgentLosesPlayer { .. } => (
            tr("When Agent Loses Player"),
            vec![tr("Agent"), tr("Sense")],
        ),
        BlockKind::WhenAgentArrives { .. } => (tr("When Agent Arrives"), vec![tr("Agent")]),
        BlockKind::WhenSplineReached { .. } => (
            tr("When Spline End Reached"),
            vec![tr("Follower"), tr("End")],
        ),
        BlockKind::WhenSeatOccupied { .. } => (tr("When Someone Sits"), vec![tr("Seat")]),
        BlockKind::WhenSeatVacated { .. } => (tr("When Someone Leaves Seat"), vec![tr("Seat")]),
        BlockKind::WhenLayerChanged { .. } => (tr("When Layer Changes"), vec![tr("Layer")]),
        BlockKind::WhenPropertyChanged { .. } => (
            tr("When Property Changes"),
            vec![tr("Property"), tr("Object")],
        ),
        BlockKind::WhenAttributeChanged { .. } => (
            tr("When Attribute Changes"),
            vec![tr("Attribute"), tr("Object")],
        ),
        BlockKind::WhenPromptTriggered { .. } => (tr("When Prompt Triggered"), vec![tr("Prompt")]),
        BlockKind::WhenPartClicked { .. } => (tr("When Part Clicked"), vec![tr("Click Detector")]),
        BlockKind::WhenCommandRun { .. } => {
            (tr("When Command Run"), vec![tr("Command"), tr("Help")])
        }
        BlockKind::Unattached { .. } => (tr("Loose Blocks"), vec![]),
        BlockKind::TopCode { .. } => (tr("Lua (runs first)"), vec![tr("Code")]),
        BlockKind::Wait { .. } => (tr("Wait"), vec![tr("Seconds")]),
        BlockKind::WaitUntil { .. } => (tr("Wait Until"), vec![tr("Condition")]),
        BlockKind::Repeat { .. } => (tr("Repeat"), vec![tr("Times")]),
        BlockKind::Forever { .. } => (tr("Forever"), vec![]),
        BlockKind::RepeatUntil { .. } => (tr("Repeat Until"), vec![tr("Condition")]),
        BlockKind::If { .. } | BlockKind::IfElse { .. } => (tr("Branch"), vec![tr("Condition")]),
        BlockKind::StopScript => (tr("Stop This Script"), vec![]),
        BlockKind::DestroyScript => (tr("Destroy / Stop Script"), vec![]),
        BlockKind::ForRange { .. } => (
            tr("For Loop (Range)"),
            vec![tr("Start"), tr("End"), tr("Step")],
        ),
        BlockKind::ForEachInList { .. } => (tr("For Each In List"), vec![tr("List")]),
        BlockKind::ForEachTagged { .. } => (tr("For Each Tagged"), vec![tr("Tag")]),
        BlockKind::Sequence { .. } => (tr("Sequence"), vec![]),
        BlockKind::CooldownGate { .. } => (tr("Do Once / Cooldown Gate"), vec![tr("Cooldown (s)")]),
        BlockKind::SpawnAsync { .. } => (tr("Spawn / Delay (Async)"), vec![tr("Delay (s)")]),
        BlockKind::ForEachChild { .. } => {
            (tr("For Each Child"), vec![tr("Variable"), tr("Object")])
        }
        BlockKind::ForEachPartInRadius { .. } => (
            tr("For Each Part In Radius"),
            vec![tr("Variable"), tr("Radius"), tr("Center")],
        ),
        BlockKind::ForEachPartTouching { .. } => (
            tr("For Each Part Touching"),
            vec![tr("Variable"), tr("Part")],
        ),
        BlockKind::WaitForChild { .. } => (tr("Wait For Child"), vec![tr("Name"), tr("Object")]),
        BlockKind::WaitForEvent { .. } => (tr("Wait For Event"), vec![tr("Object"), tr("Event")]),
        BlockKind::CloneInto { .. } => (tr("Clone"), vec![tr("Object"), tr("Into")]),
        BlockKind::MoveTo { .. } => (tr("Move To"), vec![tr("Part"), tr("Position")]),
        BlockKind::MoveBy { .. } => (tr("Move By"), vec![tr("Part"), tr("Offset")]),
        BlockKind::LookAt { .. } => (tr("Look At"), vec![tr("Part"), tr("Position")]),
        BlockKind::SetCameraType { .. } => (tr("Set Camera Type"), vec![tr("Camera Type")]),
        BlockKind::PointCameraAt { .. } => (tr("Point Camera At"), vec![tr("Position")]),
        BlockKind::ShakeCamera { .. } => (tr("Shake Camera"), vec![tr("Intensity"), tr("Seconds")]),
        BlockKind::SpawnDecal { .. } => (
            tr("Spawn Decal"),
            vec![
                tr("Texture"),
                tr("Position"),
                tr("Facing"),
                tr("Size"),
                tr("Seconds"),
            ],
        ),
        BlockKind::MoveForward { .. } => (tr("Move Forward"), vec![tr("Part"), tr("Distance")]),
        BlockKind::TurnTo { .. } => (tr("Turn To"), vec![tr("Part"), tr("Orientation")]),
        BlockKind::TurnBy { .. } => (tr("Turn By"), vec![tr("Part"), tr("Rotation"), tr("Space")]),
        BlockKind::SlideTo { .. } => (
            tr("Slide To"),
            vec![tr("Object"), tr("Position"), tr("Duration"), tr("Easing")],
        ),
        BlockKind::RotateTo { .. } => (
            tr("Rotate To"),
            vec![tr("Object"), tr("Rotation"), tr("Duration"), tr("Easing")],
        ),
        BlockKind::SetGravity { .. } => (tr("Set Gravity"), vec![tr("Part"), tr("Multiplier")]),
        BlockKind::SetAngularVelocity { .. } => {
            (tr("Set Angular Velocity"), vec![tr("Part"), tr("Velocity")])
        }
        BlockKind::LaunchPart { .. } => (
            tr("Launch Part"),
            vec![tr("Part"), tr("Direction"), tr("Speed")],
        ),
        BlockKind::SetAnchored { .. } => (tr("Set Anchored"), vec![tr("Part"), tr("Anchored")]),
        BlockKind::PushWithForce { .. } => (tr("Push"), vec![tr("Part"), tr("Force")]),
        BlockKind::SetPartVelocity { .. } => {
            (tr("Set Part Velocity"), vec![tr("Part"), tr("Velocity")])
        }
        BlockKind::SetFriction { .. } => (tr("Set Friction"), vec![tr("Part"), tr("Friction")]),
        BlockKind::SetDestination { .. } => (tr("Walk To"), vec![tr("Agent"), tr("Destination")]),
        BlockKind::FollowTarget { .. } => (
            tr("Follow Target"),
            vec![tr("Agent"), tr_ctx("graph", "Target")],
        ),
        BlockKind::StopAgent { .. } => (tr("Stop Agent"), vec![tr("Agent")]),
        BlockKind::SetVelocity { .. } => {
            (tr("Set Agent Velocity"), vec![tr("Agent"), tr("Velocity")])
        }
        BlockKind::SitInSeat { .. } => (tr("Sit In Seat"), vec![tr("Seat"), tr("Controller")]),
        BlockKind::LeaveSeat { .. } => (tr("Leave Seat"), vec![tr("Controller")]),
        BlockKind::ControlSpline { .. } => {
            (tr("Control Spline"), vec![tr("Action"), tr("Follower")])
        }
        BlockKind::SetSplineSpeed { .. } => {
            (tr("Set Spline Speed"), vec![tr("Follower"), tr("Speed")])
        }
        BlockKind::SetColor { .. } => (tr("Set Color"), vec![tr("Object"), tr("Color")]),
        BlockKind::SetText { .. } => (tr("Set Text"), vec![tr("Object"), tr("Text")]),
        BlockKind::Show { .. } => (tr("Show"), vec![tr("Object")]),
        BlockKind::Hide { .. } => (tr("Hide"), vec![tr("Object")]),
        BlockKind::ToggleVisibility { .. } => (tr("Toggle Visibility"), vec![tr("Object")]),
        BlockKind::SetTransparency { .. } => (
            tr("Set Transparency"),
            vec![tr("Object"), tr("Transparency")],
        ),
        BlockKind::SetMaterial { .. } => (tr("Set Material"), vec![tr("Part"), tr("Material")]),
        BlockKind::EmitParticles { .. } => (tr("Emit Particles"), vec![tr("Emitter"), tr("Count")]),
        BlockKind::SetEffectEnabled { .. } => {
            (tr("Set Effect Enabled"), vec![tr("Effect"), tr("Enabled")])
        }
        BlockKind::SetLightingProperty { .. } => (
            tr("Set Lighting Property"),
            vec![tr("Property"), tr("Value")],
        ),
        BlockKind::SetPostProcessing { .. } => (
            tr("Set Post-Processing"),
            vec![tr("Effect"), tr("Property"), tr("Value")],
        ),
        BlockKind::TweenProperty { .. } => (
            tr("Tween Property"),
            vec![
                tr("Property"),
                tr("Object"),
                tr("Value"),
                tr("Duration"),
                tr("Easing"),
            ],
        ),
        BlockKind::SetImage { .. } => (tr("Set Image"), vec![tr("Object"), tr("Image")]),
        BlockKind::ShowPage { .. } => (tr("Show Page"), vec![tr("Page"), tr("Layout")]),
        BlockKind::ScrollTo { .. } => (
            tr("Scroll To"),
            vec![tr_ctx("graph", "Frame"), tr("X"), tr("Y")],
        ),
        BlockKind::SetValue { .. } => (tr("Set Value"), vec![tr("Widget"), tr("Value")]),
        BlockKind::SetProperty { .. } => (
            tr("Set Property"),
            vec![tr("Property"), tr("Object"), tr("Value")],
        ),
        BlockKind::SetAttribute { .. } => (
            tr("Set Attribute"),
            vec![tr("Attribute"), tr("Object"), tr("Value")],
        ),
        BlockKind::PlaySound { .. } => (tr("Play Sound"), vec![tr("Sound")]),
        BlockKind::PlaySoundAtPosition { .. } => (
            tr("Play Sound At Position"),
            vec![tr("Sound"), tr("Position")],
        ),
        BlockKind::StopSound { .. } => (tr("Stop Sound"), vec![tr("Sound")]),
        BlockKind::PauseSound { .. } => (tr("Pause Sound"), vec![tr("Sound")]),
        BlockKind::ResumeSound { .. } => (tr("Resume Sound"), vec![tr("Sound")]),
        BlockKind::SetVolume { .. } => (tr("Set Volume"), vec![tr("Sound"), tr("Volume")]),
        BlockKind::FadeVolume { .. } => (
            tr("Fade Volume"),
            vec![tr("Sound"), tr("Volume"), tr("Duration")],
        ),
        BlockKind::SetSoundPitch { .. } => (tr("Set Sound Pitch"), vec![tr("Sound"), tr("Pitch")]),
        BlockKind::SetSoundLooping { .. } => {
            (tr("Set Sound Looping"), vec![tr("Sound"), tr("Looped")])
        }
        BlockKind::SetSoundTime { .. } => (tr("Set Sound Time"), vec![tr("Sound"), tr("Time (s)")]),
        BlockKind::SetAnimatorBool { .. } => (
            tr("Set Bool"),
            vec![tr("Parameter"), tr("Animator"), tr("Value")],
        ),
        BlockKind::SetAnimatorNumber { .. } => (
            tr("Set Number"),
            vec![tr("Parameter"), tr("Animator"), tr("Value")],
        ),
        BlockKind::SetAnimatorLayerWeight { .. } => (
            tr("Set Layer Weight"),
            vec![tr("Layer"), tr("Animator"), tr("Weight"), tr("Seconds")],
        ),
        BlockKind::SetAnimatorTrigger { .. } => {
            (tr("Set Trigger"), vec![tr("Trigger"), tr("Animator")])
        }
        BlockKind::ResetAnimatorTrigger { .. } => {
            (tr("Reset Trigger"), vec![tr("Trigger"), tr("Animator")])
        }
        BlockKind::PlayAnimatorState { .. } => {
            (tr("Play State"), vec![tr("State"), tr("Animator")])
        }
        BlockKind::PlayAnimation { .. } => {
            (tr("Play Animation"), vec![tr("Animation"), tr("Animator")])
        }
        BlockKind::StopAnimation { .. } => (tr("Stop Animation"), vec![tr("Animator")]),
        BlockKind::SetAnimatorSpeed { .. } => {
            (tr("Set Animator Speed"), vec![tr("Animator"), tr("Speed")])
        }
        BlockKind::SetIkTarget { .. } => (
            tr("Set IK Target"),
            vec![tr("IK Control"), tr_ctx("graph", "Target")],
        ),
        BlockKind::SetRagdollEnabled { .. } => (
            tr("Set Ragdoll Enabled"),
            vec![tr("Ragdoll"), tr("Enabled")],
        ),
        BlockKind::PlayCutscene { .. } => (tr("Play Cutscene"), vec![tr("Sequence")]),
        BlockKind::PauseCutscene { .. } => (tr("Pause Cutscene"), vec![tr("Sequence")]),
        BlockKind::ResumeCutscene { .. } => (tr("Resume Cutscene"), vec![tr("Sequence")]),
        BlockKind::StopCutscene { .. } => (tr("Stop Cutscene"), vec![tr("Sequence")]),
        BlockKind::Patrol { .. } => (tr("Patrol"), vec![tr("Agent"), tr("Spline")]),
        BlockKind::PlaceOnSpline { .. } => (
            tr("Put On Spline"),
            vec![tr("Object"), tr("Spline"), tr("Distance")],
        ),
        BlockKind::Tween { .. } => (
            tr("Tween"),
            vec![
                tr("Property"),
                tr("Object"),
                tr("Value"),
                tr("Seconds"),
                tr("Style"),
                tr("Direction"),
            ],
        ),
        BlockKind::SlideIn { .. } => (
            tr("Slide In"),
            vec![tr("Object"), tr_ctx("graph", "From"), tr("Seconds")],
        ),
        BlockKind::SlideOut { .. } => (
            tr("Slide Out"),
            vec![tr("Object"), tr_ctx("graph", "To"), tr("Seconds")],
        ),
        BlockKind::FadeIn { .. } => (tr("Fade In"), vec![tr("Object"), tr("Seconds")]),
        BlockKind::FadeOut { .. } => (tr("Fade Out"), vec![tr("Object"), tr("Seconds")]),
        BlockKind::TweenPivot { .. } => (
            tr("Tween Model / Pivot"),
            vec![
                tr("Object"),
                tr("Position"),
                tr("Duration"),
                tr("Easing"),
                tr("Direction"),
            ],
        ),
        BlockKind::PulseScale { .. } => (
            tr("Pulse / Pop Scale"),
            vec![tr("Object"), tr_ctx("graph", "Scale"), tr("Duration")],
        ),
        BlockKind::CancelTween { .. } => (tr("Cancel Tween"), vec![tr("Tween")]),
        BlockKind::SetVariable { .. } => (tr("Set Variable"), vec![tr("Variable"), tr("Value")]),
        BlockKind::ChangeVariable { .. } => (
            tr("Change Variable"),
            vec![tr("Variable"), tr_ctx("graph", "By")],
        ),
        BlockKind::ListCreate { .. } => (tr("Create List"), vec![]),
        BlockKind::ListAdd { .. } => (tr("Add to List"), vec![tr("Value"), tr("List")]),
        BlockKind::ListInsert { .. } => (
            tr("Insert in List"),
            vec![tr("Value"), tr("Index"), tr("List")],
        ),
        BlockKind::ListRemoveIndex { .. } => (tr("Remove Index"), vec![tr("Index"), tr("List")]),
        BlockKind::ListRemoveValue { .. } => (tr("Remove Value"), vec![tr("Value"), tr("List")]),
        BlockKind::ListClear { .. } => (tr("Clear List"), vec![tr("List")]),
        BlockKind::Print { .. } => (tr("Print"), vec![tr("Value")]),
        BlockKind::Destroy { .. } => (tr("Destroy"), vec![tr("Object")]),
        BlockKind::SaveSlot { .. } => (tr("Save Slot"), vec![tr("Slot")]),
        BlockKind::LoadSlot { .. } => (tr("Load Slot"), vec![tr("Slot")]),
        BlockKind::DeleteSlot { .. } => (tr("Delete Slot"), vec![tr("Slot")]),
        BlockKind::ForEachRow { .. } => (tr("For Each Row"), vec![tr("Table")]),
        BlockKind::SetCheckpoint { .. } => (tr("Set Checkpoint"), vec![tr("Checkpoint")]),
        BlockKind::RestoreCheckpoint => (tr("Restore Checkpoint"), vec![]),
        BlockKind::SetToneMapping { .. } => (tr("Set Tone Mapping"), vec![tr("Tone Mapping")]),
        BlockKind::SetClockTime { .. } => (tr("Set Time of Day"), vec![tr("Hours")]),
        BlockKind::SetAtmosphere { .. } => {
            (tr("Set Atmosphere"), vec![tr("Property"), tr("Value")])
        }
        BlockKind::ApplyWeatherPreset { .. } => (tr("Apply Weather Preset"), vec![tr("Preset")]),
        BlockKind::TransitionEnvironment { .. } => (tr("Change Environment"), vec![tr("Preset")]),
        BlockKind::ShapeTerrain { .. } => (
            tr("Shape Terrain"),
            vec![tr("Operation"), tr("Position"), tr("Radius"), tr("Amount")],
        ),
        BlockKind::EditTerrainArea { .. } => (
            tr("Edit Terrain Area"),
            vec![tr("Operation"), tr("Position"), tr("Radius")],
        ),
        BlockKind::SetLanguage { .. } => (tr("Set Language"), vec![tr("Language")]),
        BlockKind::LoadLevel { .. } => (
            tr("Load Level"),
            vec![tr("Level"), tr_ctx("graph", "Spawn")],
        ),
        BlockKind::AddLevel { .. } => (tr("Add Level"), vec![tr("Level")]),
        BlockKind::RemoveLevel { .. } => (tr("Remove Level"), vec![tr("Level")]),
        BlockKind::HostGame { .. } => (tr("Host Game"), vec![tr("Port")]),
        BlockKind::JoinGame { .. } => (tr("Join Game"), vec![tr("Address")]),
        BlockKind::LeaveGame => (tr("Leave Game"), vec![]),
        BlockKind::InviteSteamFriends => (tr("Invite Steam Friends"), vec![]),
        BlockKind::SetNetworkOwner { .. } => {
            (tr("Set Network Owner"), vec![tr("Owner"), tr("Part")])
        }
        BlockKind::SetNetworkOwnershipAuto { .. } => {
            (tr("Network Ownership Auto"), vec![tr("Part")])
        }
        BlockKind::KickPlayer { .. } => (tr("Kick Player"), vec![tr("Player"), tr("Reason")]),
        BlockKind::RequestStreamAround { .. } => {
            (tr("Load Around Player"), vec![tr("Player"), tr("Position")])
        }
        BlockKind::SendChatMessage { .. } => (tr("Send Chat Message"), vec![tr("Text")]),
        BlockKind::ShowSystemMessage { .. } => (tr("Show System Message"), vec![tr("Text")]),
        BlockKind::SetLayerActive { .. } => {
            (tr("Set Layer Active"), vec![tr("Layer"), tr("Active")])
        }
        BlockKind::WhenConnectionFails { .. } => (tr("When Connection Fails"), vec![]),
        BlockKind::WhenClock { .. } => (tr("When Clock Reaches"), vec![tr("Moment"), tr("Hour")]),
        BlockKind::WhenChatMessageReceived { .. } => (tr("When Chat Message Received"), vec![]),
        BlockKind::SetGraphicsQuality { .. } => (tr("Set Graphics Quality"), vec![tr("Quality")]),
        BlockKind::SetGraphicsOption { .. } => {
            (tr("Set Graphics Option"), vec![tr("Setting"), tr("Choice")])
        }
        BlockKind::SetGraphicsNumber { .. } => {
            (tr("Set Graphics Number"), vec![tr("Setting"), tr("Value")])
        }
        BlockKind::Code { .. } => (tr("Lua"), vec![tr("Code")]),
        // Their inputs vary: see `block_pin_names`.
        BlockKind::RunScript { .. } => (tr("Script Runs"), vec![]),
        BlockKind::OnSignal { .. } => (
            tr("On Signal"),
            vec![tr("Signal"), tr("Method"), tr("Parameters")],
        ),
        BlockKind::Connect { .. } => (
            tr("Connect"),
            vec![tr("Signal"), tr("Method"), tr("Parameters")],
        ),
        BlockKind::Comment { .. } => (tr_ctx("graph", "Comment"), vec![tr("Text")]),
        BlockKind::Local { .. } => (tr("Local Variable"), vec![]),
        BlockKind::Assign { .. } => (tr("Set"), vec![]),
        BlockKind::CompoundAssign { .. } => (
            tr("Change"),
            vec![tr_ctx("graph", "Target"), tr("Operator"), tr("Value")],
        ),
        BlockKind::CallFunction { .. } => (tr("Call"), vec![]),
        BlockKind::CallMethod { .. } => (tr("Call Method"), vec![]),
        BlockKind::DefineFunction { .. } => (tr("Function"), vec![tr("Name"), tr("Parameters")]),
        BlockKind::While { .. } => (tr("While"), vec![tr("Condition")]),
        BlockKind::RepeatLoop { .. } => (tr("Repeat Until"), vec![tr("Condition")]),
        BlockKind::NumericFor { .. } => (tr("For"), vec![]),
        BlockKind::GenericFor { .. } => (tr("For Each"), vec![]),
        BlockKind::DoBlock { .. } => (tr("Do"), vec![]),
        BlockKind::Break => (tr("Break Loop"), vec![]),
        BlockKind::Continue => (tr("Continue"), vec![]),
        BlockKind::Return { .. } => (tr("Return"), vec![]),
    }
}

const ARGUMENTS: [&str; 12] = [
    tr_key("Arg 1"),
    tr_key("Arg 2"),
    tr_key("Arg 3"),
    tr_key("Arg 4"),
    tr_key("Arg 5"),
    tr_key("Arg 6"),
    tr_key("Arg 7"),
    tr_key("Arg 8"),
    tr_key("Arg 9"),
    tr_key("Arg 10"),
    tr_key("Arg 11"),
    tr_key("Arg 12"),
];

/// `count` names for arguments.
fn arguments(count: usize) -> impl Iterator<Item = &'static str> {
    (0..count).map(|index| ARGUMENTS.get(index).map_or(tr("Arg"), |label| tr(label)))
}

/// The names of a block's menus and inputs, in the order its parts show them.
pub(super) fn block_pin_names(kind: &BlockKind) -> Vec<&'static str> {
    match kind {
        BlockKind::WhenTouched {
            filter_value,
            cooldown,
            ..
        } => {
            let mut names = vec![tr("Part"), tr_ctx("graph", "Filter")];
            if filter_value.is_some() {
                names.push(tr("Tag / Name"));
            }
            if cooldown.is_some() {
                names.push(tr("Cooldown (s)"));
            }
            names
        }
        BlockKind::WhenTouchEnds { filter_value, .. } => {
            let mut names = vec![tr("Part"), tr_ctx("graph", "Filter")];
            if filter_value.is_some() {
                names.push(tr("Tag / Name"));
            }
            names
        }
        BlockKind::WhenPromptTriggered { cooldown, .. } => {
            let mut names = vec![tr("Prompt")];
            if cooldown.is_some() {
                names.push(tr("Cooldown (s)"));
            }
            names
        }
        BlockKind::WhenPartClicked { cooldown, .. } => {
            let mut names = vec![tr("Click Detector")];
            if cooldown.is_some() {
                names.push(tr("Cooldown (s)"));
            }
            names
        }
        BlockKind::WhenCommandRun { admin_only, .. } => {
            let mut names = vec![tr("Command"), tr("Help")];
            if admin_only.is_some() {
                names.push(tr("Admin Only"));
            }
            names
        }
        BlockKind::FireEvent { data, .. } => {
            let mut names = vec![tr("Event")];
            if data.is_some() {
                names.push(tr("Data"));
            }
            names
        }
        BlockKind::WaitForChild { timeout, .. } => {
            let mut names = vec![tr("Name"), tr("Object")];
            if timeout.is_some() {
                names.push(tr("Timeout (s)"));
            }
            names
        }
        BlockKind::ForEachPartInRadius { ignore, .. } => {
            let mut names = vec![tr("Variable"), tr("Radius"), tr("Center")];
            if ignore.is_some() {
                names.push(tr("Ignore"));
            }
            names
        }
        BlockKind::ForEachPartTouching { ignore, .. } => {
            let mut names = vec![tr("Variable"), tr("Part")];
            if ignore.is_some() {
                names.push(tr("Ignore"));
            }
            names
        }
        BlockKind::SetClockTime { duration, .. } => {
            let mut names = vec![tr("Hours")];
            if duration.is_some() {
                names.push(tr("Duration (s)"));
            }
            names
        }
        BlockKind::SetAtmosphere { duration, .. } => {
            let mut names = vec![tr("Property"), tr("Value")];
            if duration.is_some() {
                names.push(tr("Duration (s)"));
            }
            names
        }
        BlockKind::ApplyWeatherPreset { duration, .. }
        | BlockKind::TransitionEnvironment { duration, .. } => {
            let mut names = vec![tr("Preset")];
            if duration.is_some() {
                names.push(tr("Duration (s)"));
            }
            names
        }
        BlockKind::SetGraphicsOption { setting, .. } => {
            if axcenity_blocks::GRAPHICS_NUMBERS.contains(&setting.as_str()) {
                vec![tr("Setting"), tr("Value")]
            } else {
                vec![tr("Setting"), tr("Choice")]
            }
        }
        BlockKind::PlaySound { pitch, .. } => {
            let mut names = vec![tr("Sound")];
            if pitch.is_some() {
                names.push(tr("Pitch"));
            }
            names
        }
        BlockKind::PlaySoundAtPosition { volume, pitch, .. } => {
            let mut names = vec![tr("Sound"), tr("Position")];
            if volume.is_some() {
                names.push(tr("Volume"));
            }
            if pitch.is_some() {
                names.push(tr("Pitch"));
            }
            names
        }
        BlockKind::PlayAnimation {
            fade_time,
            speed,
            weight,
            ..
        } => {
            let mut names = vec![tr("Animation"), tr("Animator")];
            if fade_time.is_some() {
                names.push(tr("Fade (s)"));
            }
            if speed.is_some() {
                names.push(tr("Speed"));
            }
            if weight.is_some() {
                names.push(tr("Weight"));
            }
            names
        }
        BlockKind::StopAnimation {
            animation,
            fade_time,
            ..
        } => {
            let mut names = Vec::new();
            if animation.is_some() {
                names.push(tr("Animation"));
            }
            names.push(tr("Animator"));
            if fade_time.is_some() {
                names.push(tr("Fade (s)"));
            }
            names
        }
        BlockKind::SetIkTarget { weight, .. } => {
            let mut names = vec![tr("IK Control"), tr_ctx("graph", "Target")];
            if weight.is_some() {
                names.push(tr("Weight"));
            }
            names
        }
        BlockKind::Tween { repeat_count, .. } => {
            let mut names = vec![
                tr("Property"),
                tr("Object"),
                tr("Value"),
                tr("Seconds"),
                tr("Style"),
                tr("Direction"),
            ];
            if repeat_count.is_some() {
                names.push(tr("Repeat"));
            }
            names
        }
        BlockKind::Local { names, values } => {
            let label = if names.contains(',') {
                tr("Names")
            } else {
                tr("Name")
            };
            std::iter::once(label)
                .chain(values.iter().map(|_| tr("Value")))
                .collect()
        }
        BlockKind::ListCreate { items, .. } => std::iter::once(tr("List"))
            .chain(items.iter().map(|_| tr("Item")))
            .collect(),
        // The hour only for a time of day.
        BlockKind::WhenClock { moment, .. } if moment != "Time" => vec![tr("Moment")],
        BlockKind::CloneInto {
            count,
            position,
            offset_per_clone,
            per_clone_positions,
            ..
        } => {
            let mut names = vec![tr("Object"), tr("Into")];
            if count.is_some() {
                names.push(tr("Count"));
            }
            if position.is_some() {
                names.push(tr("Position"));
            }
            if offset_per_clone.is_some() {
                names.push(tr("Offset"));
            }
            if per_clone_positions.is_some() {
                names.push(tr("Positions"));
            }
            names
        }
        BlockKind::Assign { targets, values } => targets
            .iter()
            .map(|_| tr_ctx("graph", "Target"))
            .chain(values.iter().map(|_| tr("Value")))
            .collect(),
        BlockKind::CallFunction { args, .. } => std::iter::once(tr("Function"))
            .chain(arguments(args.len()))
            .collect(),
        BlockKind::CallMethod { args, .. } => [tr("Object"), tr("Method")]
            .into_iter()
            .chain(arguments(args.len()))
            .collect(),
        BlockKind::NumericFor { step, .. } => {
            let mut names = vec![tr("Variable"), tr("Start"), tr_ctx("graph", "Stop")];
            if step.is_some() {
                names.push(tr("Step"));
            }
            names
        }
        BlockKind::GenericFor { values, .. } => std::iter::once(tr("Names"))
            .chain(values.iter().map(|_| tr("Values")))
            .collect(),
        BlockKind::Return { values } => values.iter().map(|_| tr("Value")).collect(),
        kind => block_names(kind).1,
    }
}

/// A block's node title: a method call is named after its method.
pub(super) fn block_title(kind: &BlockKind) -> String {
    match kind {
        BlockKind::CallMethod { method, .. } => method.clone(),
        BlockKind::CallFunction {
            function: Expression::Name { name },
            ..
        } => name.clone(),
        BlockKind::Local { names, .. } => {
            let trimmed = names.trim();
            if trimmed.is_empty() {
                tr("Local Variable").to_owned()
            } else {
                tr_args("Local: {names}", &[("names", &trimmed)])
            }
        }
        BlockKind::DefineFunction { name, .. } => tr_args("Function {name}", &[("name", name)]),
        kind => block_names(kind).0.to_owned(),
    }
}

/// A value node's title, and the names of its menus and inputs.
pub(super) fn value_names(expression: &Expression) -> (String, Vec<&'static str>) {
    let (title, names): (&str, Vec<&'static str>) = match expression {
        // A variable's node is named after it, as in Unreal's getters.
        Expression::Variable { name } => return (tr_args("Get {name}", &[("name", name)]), vec![]),
        Expression::BlockOutput { name, .. } => return (name.clone(), vec![]),
        Expression::ObjectPath { path } => {
            let label = if path.is_empty() {
                "Workspace"
            } else {
                path.as_str()
            };
            return (label.to_owned(), vec![]);
        }
        Expression::ListItem { .. } => (tr("Item of List"), vec![tr("Index"), tr("List")]),
        Expression::ListLength { .. } => (tr("Length of List"), vec![tr("List")]),
        Expression::ListContains { .. } => (tr("List Contains"), vec![tr("List"), tr("Value")]),
        Expression::Math { .. } => (tr("Math"), vec!["A", tr("Operator"), "B"]),
        Expression::Function { .. } => (tr("Math Function"), vec![tr("Function"), tr("Value")]),
        Expression::Random { .. } => (tr("Random Integer"), vec![tr("Min"), tr("Max")]),
        Expression::RandomNumber { .. } => (tr("Random Decimal"), vec![tr("Min"), tr("Max")]),
        Expression::Lerp { .. } => (
            tr("Lerp"),
            vec![tr_ctx("graph", "From"), tr_ctx("graph", "To"), tr("Alpha")],
        ),
        Expression::MakeVector3 { .. } => (tr("Vector (X, Y, Z)"), vec![tr("X"), tr("Y"), tr("Z")]),
        Expression::VectorAxis { .. } => (tr("Vector Axis"), vec![tr("Axis"), tr("Vector")]),
        Expression::Distance { .. } => (
            tr("Distance Between"),
            vec![tr_ctx("graph", "From"), tr_ctx("graph", "To")],
        ),
        Expression::Direction { .. } => (
            tr("Direction A to B"),
            vec![tr_ctx("graph", "From"), tr_ctx("graph", "To")],
        ),
        Expression::Magnitude { .. } => (tr("Magnitude"), vec![tr("Vector")]),
        Expression::Clamp { .. } => (tr("Clamp"), vec![tr("Value"), tr("Min"), tr("Max")]),
        Expression::MinMax { .. } => (tr("Min / Max"), vec![tr("Op"), "A", "B"]),
        Expression::StringLength { .. } => (tr("Length of Text"), vec![tr("Text")]),
        Expression::StringContains { .. } => {
            (tr("Text Contains"), vec![tr("Text"), tr("Substring")])
        }
        Expression::FormatNumber { .. } => (tr("Format Number"), vec![tr("Value"), tr("Decimals")]),
        Expression::MakeColorRgb { .. } => (tr("RGB Color"), vec!["R", "G", "B"]),
        Expression::MakeColorHsv { .. } => (tr("HSV Color"), vec!["H", "S", "V"]),
        Expression::AnimatorNewState => (tr("New State"), vec![]),
        Expression::AnimatorPreviousState => (tr("Previous State"), vec![]),
        Expression::AnimationEventName => (tr("Event Name"), vec![]),
        Expression::ConnectionFailureReason => (tr("Failure Reason"), vec![]),
        Expression::ChangedLayerName => (tr("Layer Name"), vec![]),
        Expression::ChangedLayerActive => (tr("Layer Is Active"), vec![]),
        Expression::ChatMessageText => (tr("Chat Message"), vec![]),
        Expression::ChatMessageSender => (tr("Chat Sender"), vec![]),
        Expression::IsHost => (tr("Is Host"), vec![]),
        Expression::IsConnected => (tr("Is Connected"), vec![]),
        Expression::SlotExists { .. } => (tr("Slot Exists"), vec![tr("Slot")]),
        Expression::DataTableRowCount { .. } => (tr("Row Count"), vec![tr("Table")]),
        Expression::Join { .. } => (tr("Join Text"), vec!["A", "B"]),
        Expression::Compare { .. } => (tr("Compare"), vec!["A", tr("Operator"), "B"]),
        Expression::Logic { .. } => (tr("And / Or"), vec!["A", tr("Operator"), "B"]),
        Expression::Not { .. } => (tr("Not"), vec![tr("Value")]),
        Expression::Property { .. } => (tr("Get Property"), vec![tr("Property"), tr("Object")]),
        Expression::Attribute { .. } => (tr("Get Attribute"), vec![tr("Attribute"), tr("Object")]),
        Expression::SoundProperty { .. } => {
            (tr("Sound Property"), vec![tr("Property"), tr("Sound")])
        }
        Expression::Raycast { ignore, .. } => {
            if ignore.is_some() {
                (
                    tr("Raycast"),
                    vec![tr("Output"), tr("Origin"), tr("Direction"), tr("Ignore")],
                )
            } else {
                (
                    tr("Raycast"),
                    vec![tr("Output"), tr("Origin"), tr("Direction")],
                )
            }
        }
        Expression::RaycastIgnoring { .. } => (
            tr("Raycast Ignoring"),
            vec![tr("Origin"), tr("Direction"), tr("Ignore")],
        ),
        Expression::TouchingPart => (tr("Touching Part"), vec![]),
        Expression::TriggeringPlayer => (tr("Triggering Player"), vec![]),
        Expression::CommandArgs => (tr("Command Args"), vec![]),
        Expression::DeltaTime => (tr("Delta Time"), vec![]),
        Expression::PartUnderMouse => (tr("Part Under Mouse"), vec![]),
        Expression::MouseHitPosition => (tr("Mouse Hit Position"), vec![]),
        Expression::CameraPosition => (tr("Camera Position"), vec![]),
        Expression::CameraLookDirection => (tr("Camera Look Direction"), vec![]),
        Expression::NearestPlayerTo { .. } => (tr("Nearest Player To"), vec![tr("Position")]),
        Expression::PlayerOfPart { .. } => (tr("Player of Part"), vec![tr("Part")]),
        Expression::PlayerIsAlive { .. } => (tr("Player Is Alive"), vec![tr("Player")]),
        Expression::ParentOf { .. } => (tr("Parent Of"), vec![tr("Object")]),
        Expression::ChildOf { .. } => (tr("Find Child"), vec![tr("Name"), tr("Object")]),
        Expression::HasTag { .. } => (tr("Has Tag"), vec![tr("Object"), tr("Tag")]),
        Expression::GameTime => (tr("Game Time"), vec![]),
        Expression::KeyDown { .. } => (tr("Is Key Down"), vec![tr("Key")]),
        Expression::LayerActive { .. } => (tr("Is Layer Active"), vec![tr("Layer")]),
        Expression::IsA { .. } => (tr("Is A"), vec![tr("Object"), tr("Class")]),
        Expression::IsStreamedIn { .. } => (tr("Is Streamed In"), vec![tr("Object")]),
        Expression::AnimatorBool { .. } => (tr("Get Bool"), vec![tr("Parameter"), tr("Animator")]),
        Expression::AnimatorNumber { .. } => {
            (tr("Get Number"), vec![tr("Parameter"), tr("Animator")])
        }
        Expression::AnimatorLayerWeight { .. } => {
            (tr("Layer Weight"), vec![tr("Layer"), tr("Animator")])
        }
        Expression::DataRow { .. } => (tr("Get Row"), vec![tr("Key"), tr("Table")]),
        Expression::SplinePosition { .. } => (tr("Point Along Spline"), vec!["T", tr("Spline")]),
        Expression::SplineClosestDistance { .. } => (
            tr("Distance Along Spline"),
            vec![tr("Spline"), tr("Position")],
        ),
        Expression::DataValue { .. } => (tr("Get Column"), vec![tr("Column"), tr("Row")]),
        Expression::Code { .. } => (tr("Lua"), vec![tr("Code")]),
        Expression::Number { .. } => (tr("Number"), vec![]),
        Expression::Text { .. } => (tr("Text"), vec![]),
        Expression::Boolean { .. } => (tr("True or False"), vec![]),
        Expression::Vector3 { .. } => ("Vector3", vec![]),
        Expression::Color3 { .. } => (tr("Color"), vec![]),
        Expression::Nil => ("Nil", vec![]),
        Expression::Vararg => (tr("Arguments"), vec![]),
        Expression::Name { name } => return (tr_args("Get {name}", &[("name", name)]), vec![]),
        Expression::Closure { .. } => (tr("Function"), vec![]),
        Expression::Field { name, .. } => {
            return (
                tr_args("Get {name}", &[("name", name)]),
                vec![tr("Object"), tr("Name")],
            );
        }
        Expression::Index { .. } => (tr("Look Up"), vec![tr("Table"), tr("Key")]),
        Expression::Call {
            function: boxed, ..
        } => match &**boxed {
            Expression::Name { name } => return (name.clone(), vec![]),
            _ => (tr("Call"), vec![]),
        },
        Expression::MethodCall { method, .. } => return (method.clone(), vec![]),
        Expression::Table { .. } => (tr("Make Table"), vec![]),
        Expression::Binary { op, .. } => {
            return (format!("A {op} B"), vec!["A", tr("Operator"), "B"]);
        }
        Expression::Unary { op, .. } => {
            return (format!("{op} Value"), vec![tr("Operator"), tr("Value")]);
        }
        Expression::Paren { .. } => (tr("First Value"), vec![tr("Value")]),
        Expression::Interpolated { .. } => (tr("Format Text"), vec![]),
        Expression::IfValue { .. } => (tr("If Value"), vec![]),
        Expression::Cast { .. } => (tr("Cast"), vec![tr("Value"), tr("Type")]),
    };
    (title.to_owned(), names)
}

/// The names of a value node's menus and inputs.
pub(super) fn value_pin_names(expression: &Expression) -> Vec<&'static str> {
    match expression {
        Expression::Call { args, .. } => std::iter::once(tr("Function"))
            .chain(arguments(args.len()))
            .collect(),
        Expression::MethodCall { args, .. } => [tr("Object"), tr("Method")]
            .into_iter()
            .chain(arguments(args.len()))
            .collect(),
        Expression::Table { fields, .. } => fields
            .iter()
            .flat_map(|field| match field {
                TableField::Named { .. } => vec![tr("Name"), tr("Value")],
                TableField::Keyed { .. } => vec![tr("Key"), tr("Value")],
                TableField::Item { .. } => vec![tr("Item")],
            })
            .collect(),
        Expression::Interpolated { parts, values } => {
            let mut names = Vec::new();
            for index in 0..parts.len() {
                names.push(tr("Text"));
                if index < values.len() {
                    names.push(tr("Value"));
                }
            }
            names
        }
        Expression::IfValue { parts } => {
            let count = parts.len();
            (0..count)
                .map(|index| {
                    if index + 1 == count {
                        tr("Else")
                    } else if index % 2 == 0 {
                        tr("Condition")
                    } else {
                        tr("Then")
                    }
                })
                .collect()
        }
        expression => value_names(expression).1,
    }
}

/// The kind of value a value node gives, for its output pin's colour.
pub(super) fn value_type(expression: &Expression) -> SlotKind {
    match expression {
        _ if expression.shape() == BlockShape::Boolean
            && !expression.is_untyped()
            && !matches!(expression, Expression::Code { .. }) =>
        {
            SlotKind::Truth
        }
        Expression::Number { .. }
        | Expression::Math { .. }
        | Expression::Function { .. }
        | Expression::Random { .. }
        | Expression::RandomNumber { .. }
        | Expression::VectorAxis { .. }
        | Expression::Distance { .. }
        | Expression::Magnitude { .. }
        | Expression::Clamp { .. }
        | Expression::MinMax { .. }
        | Expression::StringLength { .. }
        | Expression::ListLength { .. }
        | Expression::DeltaTime
        | Expression::GameTime
        | Expression::AnimatorNumber { .. }
        | Expression::AnimatorLayerWeight { .. }
        | Expression::DataTableRowCount { .. } => SlotKind::Number,
        Expression::ObjectPath { .. }
        | Expression::ParentOf { .. }
        | Expression::ChildOf { .. }
        | Expression::ChatMessageSender => SlotKind::Object(Filter::Any),
        Expression::Text { .. }
        | Expression::Join { .. }
        | Expression::FormatNumber { .. }
        | Expression::AnimatorNewState
        | Expression::AnimatorPreviousState
        | Expression::AnimationEventName
        | Expression::ConnectionFailureReason
        | Expression::ChangedLayerName
        | Expression::ChatMessageText
        | Expression::Interpolated { .. } => SlotKind::Text,
        Expression::Vector3 { .. }
        | Expression::MakeVector3 { .. }
        | Expression::Direction { .. }
        | Expression::MouseHitPosition
        | Expression::CameraPosition
        | Expression::CameraLookDirection => SlotKind::Vector,
        Expression::PlayerIsAlive { .. } | Expression::HasTag { .. } => SlotKind::Truth,
        Expression::Color3 { .. }
        | Expression::MakeColorRgb { .. }
        | Expression::MakeColorHsv { .. } => SlotKind::Color,
        _ => SlotKind::Any,
    }
}

/// Unreal-like pin colours: green numbers, pink text, red true or false,
/// gold vectors, blue colours, grey for anything.
pub(super) fn pin_color(kind: SlotKind) -> Color32 {
    match kind {
        SlotKind::Number => Color32::from_rgb(140, 220, 70),
        SlotKind::Text => Color32::from_rgb(240, 90, 210),
        SlotKind::Condition | SlotKind::Truth => Color32::from_rgb(220, 50, 50),
        SlotKind::Vector => Color32::from_rgb(245, 195, 40),
        SlotKind::Color => Color32::from_rgb(70, 140, 255),
        SlotKind::Object(_) => Color32::from_rgb(65, 195, 220),
        SlotKind::Any => Color32::from_rgb(170, 170, 178),
    }
}

/// A right-side data output pin on a block node (e.g. `Cloned Object` on
/// `Clone`, or `Value` on `Local`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BlockValueOut {
    pub(super) label: String,
    pub(super) kind: SlotKind,
    pub(super) lua_name: String,
}

/// The right-side data output pins a block node exposes.
pub(super) fn block_value_outs(
    kind: &BlockKind,
    block_id: u64,
    clone_ids: &HashMap<u64, (String, String)>,
) -> Vec<BlockValueOut> {
    match kind {
        BlockKind::Local { names, .. } => names
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(|raw| {
                // Strip optional Luau type annotation (`x: number` -> `x`).
                let ident = raw.split(':').next().unwrap_or(raw).trim();
                BlockValueOut {
                    label: ident.to_owned(),
                    kind: SlotKind::Any,
                    lua_name: ident.to_owned(),
                }
            })
            .collect(),
        BlockKind::CloneInto {
            target,
            count,
            offset_per_clone,
            per_clone_positions,
            ..
        } => {
            let (single, array) = clone_ids.get(&block_id).cloned().unwrap_or_else(|| {
                let base = axcenity_blocks::clone_base_name(target);
                (format!("{base}_cloned"), format!("{base}_clones"))
            });
            let mut outs = vec![BlockValueOut {
                label: single.clone(),
                kind: SlotKind::Object(Filter::Any),
                lua_name: single,
            }];
            let is_batch = per_clone_positions.is_some()
                || offset_per_clone.is_some()
                || matches!(count, Some(expr) if !matches!(expr, Expression::Number { value } if (*value - 1.0).abs() < f64::EPSILON));
            if is_batch {
                outs.push(BlockValueOut {
                    label: array.clone(),
                    kind: SlotKind::Any,
                    lua_name: array,
                });
            }
            outs
        }
        BlockKind::ListCreate { name, .. } if !name.trim().is_empty() => vec![BlockValueOut {
            label: name.clone(),
            kind: SlotKind::Any,
            lua_name: name.clone(),
        }],
        BlockKind::SpawnDecal { .. } => vec![BlockValueOut {
            label: tr("Decal").to_owned(),
            kind: SlotKind::Object(Filter::Any),
            lua_name: "decal".to_owned(),
        }],
        BlockKind::TweenProperty { .. }
        | BlockKind::Tween { .. }
        | BlockKind::SlideIn { .. }
        | BlockKind::SlideOut { .. }
        | BlockKind::FadeIn { .. }
        | BlockKind::FadeOut { .. }
        | BlockKind::TweenPivot { .. }
        | BlockKind::PulseScale { .. } => vec![BlockValueOut {
            label: tr("Tween").to_owned(),
            kind: SlotKind::Object(Filter::Any),
            lua_name: "tween".to_owned(),
        }],
        BlockKind::PlayAnimation { .. } => vec![BlockValueOut {
            label: tr("Track").to_owned(),
            kind: SlotKind::Object(Filter::Any),
            lua_name: "track".to_owned(),
        }],
        BlockKind::WhenStateChanged { .. } => vec![
            BlockValueOut {
                label: tr("New State").to_owned(),
                kind: SlotKind::Text,
                lua_name: "state".to_owned(),
            },
            BlockValueOut {
                label: tr("Previous State").to_owned(),
                kind: SlotKind::Text,
                lua_name: "previous".to_owned(),
            },
        ],
        BlockKind::WhenAnimationEvent { .. } => vec![BlockValueOut {
            label: tr("Event Name").to_owned(),
            kind: SlotKind::Text,
            lua_name: "name".to_owned(),
        }],
        // Events (§3.1) output pins.
        BlockKind::WhenTouched { .. } | BlockKind::WhenTouchEnds { .. } => vec![
            BlockValueOut {
                label: tr("Other Part").to_owned(),
                kind: SlotKind::Object(Filter::Any),
                lua_name: "otherPart".to_owned(),
            },
            BlockValueOut {
                label: tr("Player").to_owned(),
                kind: SlotKind::Any,
                lua_name: "player".to_owned(),
            },
        ],
        BlockKind::WhenSeatOccupied { .. } | BlockKind::WhenSeatVacated { .. } => vec![
            BlockValueOut {
                label: tr("Occupant").to_owned(),
                kind: SlotKind::Object(Filter::Any),
                lua_name: "occupant".to_owned(),
            },
            BlockValueOut {
                label: tr("Player").to_owned(),
                kind: SlotKind::Any,
                lua_name: "player".to_owned(),
            },
        ],
        BlockKind::WhenAgentSenses { .. } | BlockKind::WhenAgentLosesPlayer { .. } => vec![
            BlockValueOut {
                label: tr("Player").to_owned(),
                kind: SlotKind::Any,
                lua_name: "player".to_owned(),
            },
            BlockValueOut {
                label: tr("Character").to_owned(),
                kind: SlotKind::Object(Filter::Any),
                lua_name: "character".to_owned(),
            },
        ],
        BlockKind::WhenSplineReached { .. } => vec![BlockValueOut {
            label: tr("Which").to_owned(),
            kind: SlotKind::Text,
            lua_name: "which".to_owned(),
        }],
        BlockKind::WhenPromptTriggered { .. }
        | BlockKind::WhenPartClicked { .. }
        | BlockKind::WhenPlayerJoins { .. }
        | BlockKind::WhenPlayerLeaves { .. } => vec![BlockValueOut {
            label: tr("Player").to_owned(),
            kind: SlotKind::Any,
            lua_name: "player".to_owned(),
        }],
        BlockKind::WhenCharacterSpawns { .. } => vec![
            BlockValueOut {
                label: tr("Character").to_owned(),
                kind: SlotKind::Object(Filter::Any),
                lua_name: "character".to_owned(),
            },
            BlockValueOut {
                label: tr("Player").to_owned(),
                kind: SlotKind::Any,
                lua_name: "player".to_owned(),
            },
        ],
        BlockKind::WhenPlayerDies { .. } => vec![
            BlockValueOut {
                label: tr("Player").to_owned(),
                kind: SlotKind::Any,
                lua_name: "player".to_owned(),
            },
            BlockValueOut {
                label: tr("Character").to_owned(),
                kind: SlotKind::Object(Filter::Any),
                lua_name: "character".to_owned(),
            },
        ],
        BlockKind::WhenKeyPressed { .. } | BlockKind::WhenKeyReleased { .. } => vec![
            BlockValueOut {
                label: "KeyCode".to_owned(),
                kind: SlotKind::Any,
                lua_name: "keyCode".to_owned(),
            },
            BlockValueOut {
                label: "GameProcessed".to_owned(),
                kind: SlotKind::Truth,
                lua_name: "gameProcessed".to_owned(),
            },
        ],
        BlockKind::WhenChildAdded { .. } | BlockKind::WhenChildRemoved { .. } => {
            vec![BlockValueOut {
                label: tr("Child").to_owned(),
                kind: SlotKind::Object(Filter::Any),
                lua_name: "child".to_owned(),
            }]
        }
        BlockKind::WhenTagAdded { .. } | BlockKind::WhenTagRemoved { .. } => vec![BlockValueOut {
            label: tr("Instance").to_owned(),
            kind: SlotKind::Object(Filter::Any),
            lua_name: "instance".to_owned(),
        }],
        BlockKind::WhenRemoteFires { side, .. } => {
            if side.starts_with("Client") {
                vec![BlockValueOut {
                    label: tr("Data").to_owned(),
                    kind: SlotKind::Any,
                    lua_name: "data".to_owned(),
                }]
            } else {
                vec![
                    BlockValueOut {
                        label: tr("Player").to_owned(),
                        kind: SlotKind::Any,
                        lua_name: "player".to_owned(),
                    },
                    BlockValueOut {
                        label: tr("Data").to_owned(),
                        kind: SlotKind::Any,
                        lua_name: "data".to_owned(),
                    },
                ]
            }
        }
        BlockKind::WhenValueChanged { .. }
        | BlockKind::WhenPropertyChanged { .. }
        | BlockKind::WhenAttributeChanged { .. } => vec![BlockValueOut {
            label: tr("New Value").to_owned(),
            kind: SlotKind::Any,
            lua_name: "newValue".to_owned(),
        }],
        BlockKind::EveryFrame { .. } | BlockKind::BeforeRender { .. } => vec![BlockValueOut {
            label: tr("Delta Time").to_owned(),
            kind: SlotKind::Number,
            lua_name: "deltaTime".to_owned(),
        }],
        BlockKind::BeforePhysics { .. } => vec![
            BlockValueOut {
                label: tr("Time").to_owned(),
                kind: SlotKind::Number,
                lua_name: "time".to_owned(),
            },
            BlockValueOut {
                label: tr("Delta Time").to_owned(),
                kind: SlotKind::Number,
                lua_name: "deltaTime".to_owned(),
            },
        ],
        BlockKind::WhenCommandRun { .. } => vec![
            BlockValueOut {
                label: tr("Player").to_owned(),
                kind: SlotKind::Any,
                lua_name: "player".to_owned(),
            },
            BlockValueOut {
                label: tr("Args").to_owned(),
                kind: SlotKind::Any,
                lua_name: "args".to_owned(),
            },
        ],
        BlockKind::WhenEventFired { .. } => vec![BlockValueOut {
            label: tr("Data").to_owned(),
            kind: SlotKind::Any,
            lua_name: "data".to_owned(),
        }],
        BlockKind::OnSignal { params, .. } | BlockKind::Connect { params, .. } => {
            let mut outs: Vec<BlockValueOut> = params
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(|raw| {
                    let ident = raw.split(':').next().unwrap_or(raw).trim();
                    BlockValueOut {
                        label: ident.to_owned(),
                        kind: SlotKind::Any,
                        lua_name: ident.to_owned(),
                    }
                })
                .collect();
            outs.push(BlockValueOut {
                label: tr("Connection").to_owned(),
                kind: SlotKind::Any,
                lua_name: format!("conn_{block_id}"),
            });
            outs
        }
        // Control Flow (§3.2) output pins.
        BlockKind::Wait { .. } => vec![BlockValueOut {
            label: tr("Actual Elapsed").to_owned(),
            kind: SlotKind::Number,
            lua_name: format!("elapsed_{block_id}"),
        }],
        BlockKind::WaitForChild { .. } => vec![BlockValueOut {
            label: tr("Child").to_owned(),
            kind: SlotKind::Object(Filter::Any),
            lua_name: format!("child_{block_id}"),
        }],
        BlockKind::WaitForEvent { event, .. } => {
            let label = match event.as_str() {
                "Touched" | "TouchEnded" => tr("Other Part"),
                "ChildAdded" | "ChildRemoved" => tr("Child"),
                "Triggered" | "MouseClick" => tr("Player"),
                _ => tr("Result"),
            };
            vec![BlockValueOut {
                label: label.to_owned(),
                kind: SlotKind::Any,
                lua_name: format!("event_{block_id}"),
            }]
        }
        BlockKind::Repeat { .. } | BlockKind::ForRange { .. } => vec![BlockValueOut {
            label: tr("Index").to_owned(),
            kind: SlotKind::Number,
            lua_name: format!("i_{block_id}"),
        }],
        BlockKind::ForEachChild { variable, .. } => vec![
            BlockValueOut {
                label: tr("Child").to_owned(),
                kind: SlotKind::Object(Filter::Any),
                lua_name: variable.clone(),
            },
            BlockValueOut {
                label: tr("Index").to_owned(),
                kind: SlotKind::Number,
                lua_name: format!("i_{block_id}"),
            },
        ],
        BlockKind::ForEachPartInRadius { variable, .. }
        | BlockKind::ForEachPartTouching { variable, .. } => vec![
            BlockValueOut {
                label: tr("Part").to_owned(),
                kind: SlotKind::Object(Filter::Any),
                lua_name: variable.clone(),
            },
            BlockValueOut {
                label: tr("Index").to_owned(),
                kind: SlotKind::Number,
                lua_name: format!("i_{block_id}"),
            },
        ],
        BlockKind::ForEachInList { .. } => vec![
            BlockValueOut {
                label: tr("Item").to_owned(),
                kind: SlotKind::Any,
                lua_name: format!("item_{block_id}"),
            },
            BlockValueOut {
                label: tr("Index").to_owned(),
                kind: SlotKind::Number,
                lua_name: format!("i_{block_id}"),
            },
        ],
        BlockKind::ForEachTagged { .. } => vec![
            BlockValueOut {
                label: tr("Instance").to_owned(),
                kind: SlotKind::Object(Filter::Any),
                lua_name: format!("tagged_{block_id}"),
            },
            BlockValueOut {
                label: tr("Index").to_owned(),
                kind: SlotKind::Number,
                lua_name: format!("i_{block_id}"),
            },
        ],
        BlockKind::ForEachRow { .. } => vec![
            BlockValueOut {
                label: tr("Row").to_owned(),
                kind: SlotKind::Any,
                lua_name: format!("row_{block_id}"),
            },
            BlockValueOut {
                label: tr("Index").to_owned(),
                kind: SlotKind::Number,
                lua_name: format!("i_{block_id}"),
            },
        ],
        BlockKind::WhenConnectionFails { .. } => vec![BlockValueOut {
            label: tr("Reason").to_owned(),
            kind: SlotKind::Text,
            lua_name: "reason".to_owned(),
        }],
        BlockKind::WhenLayerChanged { .. } => vec![
            BlockValueOut {
                label: tr("Layer Name").to_owned(),
                kind: SlotKind::Text,
                lua_name: "layerName".to_owned(),
            },
            BlockValueOut {
                label: tr("Is Active").to_owned(),
                kind: SlotKind::Truth,
                lua_name: "active".to_owned(),
            },
        ],
        BlockKind::WhenChatMessageReceived { .. } => vec![
            BlockValueOut {
                label: tr("Message").to_owned(),
                kind: SlotKind::Text,
                lua_name: "message.Text".to_owned(),
            },
            BlockValueOut {
                label: tr("Sender").to_owned(),
                kind: SlotKind::Object(Filter::Any),
                lua_name: "message.Player".to_owned(),
            },
        ],
        _ => Vec::new(),
    }
}

/// One row item on a node's left (inputs) or right (outputs) side.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Item {
    ExecIn,
    ExecOut(Out, &'static str),
    /// Value slot `slot` (in slot order), fed by a wire or typed in.
    Input {
        slot: usize,
        part: usize,
        kind: SlotKind,
        name: &'static str,
    },
    /// A menu on the node (an object, a key, an operator), as part `part`.
    Field {
        part: usize,
        name: &'static str,
    },
    /// Grey Lua, shown across the node.
    Code {
        part: usize,
    },
    Output(SlotKind),
    /// A right-side data output pin on a block node.
    BlockOutput {
        index: usize,
        kind: SlotKind,
        name: String,
    },
}

/// A node's rows: what's on the left and on the right of each.
#[derive(Clone, Debug, Default)]
pub(super) struct Layout {
    pub(super) left: Vec<Item>,
    pub(super) right: Vec<Item>,
}

impl Layout {
    pub(super) fn rows(&self) -> usize {
        self.left.len().max(self.right.len())
    }
}

/// The items for `parts` named by `names`, after the exec input if any.
fn items(parts: &[Part], names: &[&'static str], left: &mut Vec<Item>) {
    let mut named = names.iter().copied();
    let mut slot = 0;
    for (part, item) in parts.iter().enumerate() {
        match item {
            Part::Label(_) | Part::Icon(_) => {}
            Part::Slot(_, kind) => {
                left.push(Item::Input {
                    slot,
                    part,
                    kind: *kind,
                    name: named.next().unwrap_or(""),
                });
                slot += 1;
            }
            Part::Code(_) => {
                named.next();
                left.push(Item::Code { part });
            }
            // Its blocks are an exec output, so it isn't wired, but it
            // counts as the slot it's in.
            Part::Params(_) => {
                left.push(Item::Field {
                    part,
                    name: named.next().unwrap_or(""),
                });
                slot += 1;
            }
            _ => left.push(Item::Field {
                part,
                name: named.next().unwrap_or(""),
            }),
        }
    }
}

/// A block's rows, from its parts (`sections` with the mouths left out).
pub(super) fn block_layout(
    kind: &BlockKind,
    block_id: u64,
    parts: &[Part],
    clone_ids: &HashMap<u64, (String, String)>,
) -> Layout {
    let mut layout = Layout::default();
    if has_exec_in(kind) {
        layout.left.push(Item::ExecIn);
    }
    items(parts, &block_pin_names(kind), &mut layout.left);
    layout.right = exec_outs(kind)
        .into_iter()
        .map(|(out, name)| Item::ExecOut(out, name))
        .collect();
    for (index, out) in block_value_outs(kind, block_id, clone_ids)
        .into_iter()
        .enumerate()
    {
        layout.right.push(Item::BlockOutput {
            index,
            kind: out.kind,
            name: out.label,
        });
    }
    layout
}

/// A value node's rows, from its `reporter_parts`.
pub(super) fn value_layout(expression: &Expression, parts: &[Part]) -> Layout {
    let mut layout = Layout::default();
    items(parts, &value_pin_names(expression), &mut layout.left);
    layout.right.push(Item::Output(value_type(expression)));
    layout
}

/// A block's parts on its rows, with its mouths left out (they're pins).
pub(super) fn block_parts<'a>(kind: &'a mut BlockKind, objects: &[ObjectInfo]) -> Vec<Part<'a>> {
    sections(kind, objects)
        .into_iter()
        .flat_map(|section| match section {
            Section::Row(parts) => parts,
            Section::Mouth(_) => Vec::new(),
        })
        .collect()
}
