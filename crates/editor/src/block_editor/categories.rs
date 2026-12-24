//! Which category each block and reporter belongs to, with its colour,
//! name and icon: what the category list and every block's paint use.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Category {
    Events,
    Control,
    Motion,
    Looks,
    Sound,
    Operators,
    Variables,
    Sensing,
    /// An Animator's parameters and states.
    Animation,
    /// Properties moving smoothly (`TweenService`).
    Tweens,
    /// Data tables, save slots, checkpoints and debug print.
    DataAndSaves,
    /// Levels, data layers, streaming, cloning and destroying instances.
    WorldAndLevels,
    /// Hosting, joining, network ownership and chat.
    MultiplayerAndChat,
    /// Grey blocks of Lua that have no blocks, from a script switched from
    /// Code. Not in the palette.
    Lua,
}

impl Category {
    pub(super) const ALL: [Category; 13] = [
        Category::Events,
        Category::Control,
        Category::Motion,
        Category::Looks,
        Category::Sound,
        Category::Operators,
        Category::Variables,
        Category::Sensing,
        Category::Animation,
        Category::Tweens,
        Category::DataAndSaves,
        Category::WorldAndLevels,
        Category::MultiplayerAndChat,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Category::Events => tr("Events"),
            Category::Control => tr("Control"),
            Category::Motion => tr("Motion"),
            Category::Looks => tr("Looks"),
            Category::Sound => tr("Sound"),
            Category::Operators => tr("Operators"),
            Category::Variables => tr("Variables"),
            Category::Sensing => tr("Sensing"),
            Category::Animation => tr("Animation"),
            Category::Tweens => tr("Tweens"),
            Category::DataAndSaves => tr("Data & Saves"),
            Category::WorldAndLevels => tr("World & Levels"),
            Category::MultiplayerAndChat => tr("Multiplayer & Chat"),
            Category::Lua => "Lua",
        }
    }

    /// Short label for the narrow category rail on the left.
    pub(super) fn short_name(self) -> &'static str {
        match self {
            Category::DataAndSaves => tr("Data"),
            Category::WorldAndLevels => tr("World"),
            Category::MultiplayerAndChat => tr("Network"),
            other => other.name(),
        }
    }

    /// The category's colour, darkened with Increase contrast until its
    /// white labels reach 4.5:1.
    pub(super) fn fill(self, palette: &theme::Palette) -> Color32 {
        self.hue().fill(palette)
    }

    /// Axcenity's category colours, shared with the rest of the editor as
    /// the kit's [`theme::Hue`]s: warm for what starts and steers a script,
    /// cool for what it moves and shows, green for values.
    pub(super) fn hue(self) -> theme::Hue {
        match self {
            Category::Events => theme::Hue::Amber,
            Category::Control => theme::Hue::Orange,
            Category::Variables => theme::Hue::Red,
            Category::Sound => theme::Hue::Magenta,
            Category::DataAndSaves => theme::Hue::Purple,
            Category::Looks => theme::Hue::Violet,
            Category::Tweens => theme::Hue::Indigo,
            Category::Motion => theme::Hue::Blue,
            Category::Sensing => theme::Hue::Cyan,
            Category::Animation => theme::Hue::Teal,
            Category::Operators => theme::Hue::Green,
            Category::WorldAndLevels => theme::Hue::Olive,
            Category::MultiplayerAndChat => theme::Hue::Bronze,
            Category::Lua => theme::Hue::Slate,
        }
    }

    /// The category's colour before Increase contrast.
    #[cfg(test)]
    pub(super) fn base_fill(self) -> Color32 {
        self.hue().base()
    }

    /// The darker shade under a block (its edge and the shadow it casts),
    /// and the background of menus on the block.
    pub(super) fn edge(self, palette: &theme::Palette) -> Color32 {
        self.hue().edge(palette)
    }

    /// What the category's blocks are for, drawn white on its swatch in
    /// the category list and at the start of its hat blocks.
    pub(super) fn icon(self) -> &'static str {
        match self {
            Category::Events => icons::LIGHTNING,
            Category::Control => icons::FLOW_ARROW,
            Category::Motion => icons::ARROWS_OUT_CARDINAL,
            Category::Looks => icons::EYE,
            Category::Sound => icons::SPEAKER_HIGH,
            Category::Operators => icons::PLUS_MINUS,
            Category::Variables => icons::BRACKETS_CURLY,
            Category::Sensing => icons::HAND_POINTING,
            Category::Animation => icons::PERSON_SIMPLE_RUN,
            Category::Tweens => icons::WAVE_SINE,
            Category::DataAndSaves => icons::DATABASE,
            Category::WorldAndLevels => icons::GLOBE,
            Category::MultiplayerAndChat => icons::USERS,
            Category::Lua => icons::CODE,
        }
    }
}

pub(super) fn block_category(kind: &BlockKind) -> Category {
    match kind {
        BlockKind::WhenStarted { .. }
        | BlockKind::WhenTouched { .. }
        | BlockKind::WhenTouchEnds { .. }
        | BlockKind::WhenKeyPressed { .. }
        | BlockKind::WhenKeyReleased { .. }
        | BlockKind::WhenPlayerJoins { .. }
        | BlockKind::WhenPlayerLeaves { .. }
        | BlockKind::WhenCharacterSpawns { .. }
        | BlockKind::WhenPlayerDies { .. }
        | BlockKind::WhenChildAdded { .. }
        | BlockKind::WhenChildRemoved { .. }
        | BlockKind::WhenTagAdded { .. }
        | BlockKind::WhenTagRemoved { .. }
        | BlockKind::WhenRemoteFires { .. }
        | BlockKind::Disconnect { .. }
        | BlockKind::WhenClicked { .. }
        | BlockKind::WhenMouseEnters { .. }
        | BlockKind::WhenMouseLeaves { .. }
        | BlockKind::WhenValueChanged { .. }
        | BlockKind::EveryFrame { .. }
        | BlockKind::BeforePhysics { .. }
        | BlockKind::BeforeRender { .. }
        | BlockKind::WhenEventFired { .. }
        | BlockKind::FireEvent { .. }
        | BlockKind::WhenSoundEnded { .. }
        | BlockKind::WhenCutsceneFinished { .. }
        | BlockKind::WhenConnectionFails { .. }
        | BlockKind::WhenClock { .. }
        | BlockKind::WhenPromptTriggered { .. }
        | BlockKind::WhenPartClicked { .. }
        | BlockKind::WhenCommandRun { .. }
        | BlockKind::WhenPropertyChanged { .. }
        | BlockKind::WhenAttributeChanged { .. }
        | BlockKind::Unattached { .. }
        | BlockKind::RunScript { .. }
        | BlockKind::OnSignal { .. }
        | BlockKind::Connect { .. } => Category::Events,
        BlockKind::Wait { .. }
        | BlockKind::WaitUntil { .. }
        | BlockKind::Repeat { .. }
        | BlockKind::Forever { .. }
        | BlockKind::RepeatUntil { .. }
        | BlockKind::If { .. }
        | BlockKind::IfElse { .. }
        | BlockKind::StopScript
        | BlockKind::DestroyScript
        | BlockKind::ForRange { .. }
        | BlockKind::ForEachInList { .. }
        | BlockKind::ForEachTagged { .. }
        | BlockKind::Sequence { .. }
        | BlockKind::CooldownGate { .. }
        | BlockKind::SpawnAsync { .. }
        | BlockKind::ForEachChild { .. }
        | BlockKind::ForEachPartInRadius { .. }
        | BlockKind::ForEachPartTouching { .. }
        | BlockKind::WaitForChild { .. }
        | BlockKind::WaitForEvent { .. }
        | BlockKind::DestroyAfter { .. }
        | BlockKind::DefineFunction { .. }
        | BlockKind::While { .. }
        | BlockKind::RepeatLoop { .. }
        | BlockKind::NumericFor { .. }
        | BlockKind::GenericFor { .. }
        | BlockKind::DoBlock { .. }
        | BlockKind::Break
        | BlockKind::Continue
        | BlockKind::Return { .. } => Category::Control,
        BlockKind::MoveTo { .. }
        | BlockKind::MoveBy { .. }
        | BlockKind::LookAt { .. }
        | BlockKind::MoveForward { .. }
        | BlockKind::TurnTo { .. }
        | BlockKind::TurnBy { .. }
        | BlockKind::SlideTo { .. }
        | BlockKind::RotateTo { .. }
        | BlockKind::SetGravity { .. }
        | BlockKind::SetAngularVelocity { .. }
        | BlockKind::LaunchPart { .. }
        | BlockKind::SetAnchored { .. }
        | BlockKind::PushWithForce { .. }
        | BlockKind::SetPartVelocity { .. }
        | BlockKind::SetFriction { .. }
        | BlockKind::SetDestination { .. }
        | BlockKind::FollowTarget { .. }
        | BlockKind::StopAgent { .. }
        | BlockKind::SetVelocity { .. }
        | BlockKind::WhenAgentSenses { .. }
        | BlockKind::WhenAgentLosesPlayer { .. }
        | BlockKind::WhenAgentArrives { .. }
        | BlockKind::Patrol { .. }
        | BlockKind::PlaceOnSpline { .. }
        | BlockKind::ControlSpline { .. }
        | BlockKind::SetSplineSpeed { .. }
        | BlockKind::WhenSplineReached { .. }
        | BlockKind::WhenSeatOccupied { .. }
        | BlockKind::WhenSeatVacated { .. }
        | BlockKind::SitInSeat { .. }
        | BlockKind::LeaveSeat { .. }
        | BlockKind::SetCameraType { .. }
        | BlockKind::PointCameraAt { .. }
        | BlockKind::ShakeCamera { .. } => Category::Motion,
        BlockKind::SetColor { .. }
        | BlockKind::SetText { .. }
        | BlockKind::Show { .. }
        | BlockKind::Hide { .. }
        | BlockKind::ToggleVisibility { .. }
        | BlockKind::SetTransparency { .. }
        | BlockKind::SetMaterial { .. }
        | BlockKind::EmitParticles { .. }
        | BlockKind::SetEffectEnabled { .. }
        | BlockKind::SetLightingProperty { .. }
        | BlockKind::SetPostProcessing { .. }
        | BlockKind::TweenProperty { .. }
        | BlockKind::SetImage { .. }
        | BlockKind::ShowPage { .. }
        | BlockKind::ScrollTo { .. }
        | BlockKind::SetValue { .. }
        | BlockKind::SetProperty { .. }
        | BlockKind::SetToneMapping { .. }
        | BlockKind::SetClockTime { .. }
        | BlockKind::SetAtmosphere { .. }
        | BlockKind::ApplyWeatherPreset { .. }
        | BlockKind::TransitionEnvironment { .. }
        | BlockKind::ShapeTerrain { .. }
        | BlockKind::EditTerrainArea { .. }
        | BlockKind::SetLanguage { .. }
        | BlockKind::SetGraphicsQuality { .. }
        | BlockKind::SetGraphicsOption { .. }
        | BlockKind::SetGraphicsNumber { .. }
        | BlockKind::SpawnDecal { .. } => Category::Looks,
        BlockKind::PlaySound { .. }
        | BlockKind::PlaySoundAtPosition { .. }
        | BlockKind::StopSound { .. }
        | BlockKind::PauseSound { .. }
        | BlockKind::ResumeSound { .. }
        | BlockKind::SetVolume { .. }
        | BlockKind::FadeVolume { .. }
        | BlockKind::SetSoundPitch { .. }
        | BlockKind::SetSoundLooping { .. }
        | BlockKind::SetSoundTime { .. } => Category::Sound,
        BlockKind::WhenStateChanged { .. }
        | BlockKind::WhenAnimationEvent { .. }
        | BlockKind::WhenAnimationFinished { .. }
        | BlockKind::SetAnimatorBool { .. }
        | BlockKind::SetAnimatorNumber { .. }
        | BlockKind::SetAnimatorLayerWeight { .. }
        | BlockKind::SetAnimatorTrigger { .. }
        | BlockKind::ResetAnimatorTrigger { .. }
        | BlockKind::PlayAnimatorState { .. }
        | BlockKind::PlayAnimation { .. }
        | BlockKind::StopAnimation { .. }
        | BlockKind::SetAnimatorSpeed { .. }
        | BlockKind::SetIkTarget { .. }
        | BlockKind::SetRagdollEnabled { .. }
        | BlockKind::PlayCutscene { .. }
        | BlockKind::PauseCutscene { .. }
        | BlockKind::ResumeCutscene { .. }
        | BlockKind::StopCutscene { .. } => Category::Animation,
        BlockKind::Tween { .. }
        | BlockKind::SlideIn { .. }
        | BlockKind::SlideOut { .. }
        | BlockKind::FadeIn { .. }
        | BlockKind::FadeOut { .. }
        | BlockKind::TweenPivot { .. }
        | BlockKind::PulseScale { .. }
        | BlockKind::CancelTween { .. } => Category::Tweens,
        BlockKind::SetVariable { .. }
        | BlockKind::ChangeVariable { .. }
        | BlockKind::SetAttribute { .. }
        | BlockKind::ListCreate { .. }
        | BlockKind::ListAdd { .. }
        | BlockKind::ListInsert { .. }
        | BlockKind::ListRemoveIndex { .. }
        | BlockKind::ListRemoveValue { .. }
        | BlockKind::ListClear { .. }
        | BlockKind::Local { .. }
        | BlockKind::Assign { .. }
        | BlockKind::CompoundAssign { .. } => Category::Variables,
        BlockKind::Print { .. }
        | BlockKind::SaveSlot { .. }
        | BlockKind::LoadSlot { .. }
        | BlockKind::DeleteSlot { .. }
        | BlockKind::ForEachRow { .. }
        | BlockKind::SetCheckpoint { .. }
        | BlockKind::RestoreCheckpoint => Category::DataAndSaves,
        BlockKind::Destroy { .. }
        | BlockKind::CloneInto { .. }
        | BlockKind::LoadLevel { .. }
        | BlockKind::AddLevel { .. }
        | BlockKind::RemoveLevel { .. }
        | BlockKind::RequestStreamAround { .. }
        | BlockKind::WhenStreamedIn { .. }
        | BlockKind::WhenStreamedOut { .. }
        | BlockKind::WhenLayerChanged { .. }
        | BlockKind::SetLayerActive { .. } => Category::WorldAndLevels,
        BlockKind::HostGame { .. }
        | BlockKind::JoinGame { .. }
        | BlockKind::LeaveGame
        | BlockKind::InviteSteamFriends
        | BlockKind::SetNetworkOwner { .. }
        | BlockKind::SetNetworkOwnershipAuto { .. }
        | BlockKind::KickPlayer { .. }
        | BlockKind::WhenChatMessageReceived { .. }
        | BlockKind::SendChatMessage { .. }
        | BlockKind::ShowSystemMessage { .. } => Category::MultiplayerAndChat,
        BlockKind::Code { .. }
        | BlockKind::TopCode { .. }
        | BlockKind::Comment { .. }
        | BlockKind::CallFunction { .. }
        | BlockKind::CallMethod { .. } => Category::Lua,
    }
}

pub(super) fn reporter_category(expression: &Expression) -> Category {
    match expression {
        Expression::Variable { .. }
        | Expression::BlockOutput { .. }
        | Expression::Attribute { .. }
        | Expression::ListItem { .. }
        | Expression::ListLength { .. }
        | Expression::ListContains { .. } => Category::Variables,
        Expression::Property { property, .. } if property == "CurrentState" => Category::Animation,
        Expression::Property { .. }
        | Expression::ObjectPath { .. }
        | Expression::TouchingPart
        | Expression::TriggeringPlayer
        | Expression::CommandArgs
        | Expression::DeltaTime
        | Expression::PartUnderMouse
        | Expression::MouseHitPosition
        | Expression::CameraPosition
        | Expression::CameraLookDirection
        | Expression::NearestPlayerTo { .. }
        | Expression::PlayerOfPart { .. }
        | Expression::PlayerIsAlive { .. }
        | Expression::ParentOf { .. }
        | Expression::ChildOf { .. }
        | Expression::HasTag { .. }
        | Expression::GameTime
        | Expression::KeyDown { .. }
        | Expression::Raycast { .. }
        | Expression::RaycastIgnoring { .. }
        | Expression::IsA { .. }
        | Expression::IsStreamedIn { .. }
        | Expression::SplinePosition { .. }
        | Expression::SplineClosestDistance { .. } => Category::Sensing,
        Expression::AnimatorBool { .. }
        | Expression::AnimatorNumber { .. }
        | Expression::AnimatorLayerWeight { .. }
        | Expression::AnimatorNewState
        | Expression::AnimatorPreviousState
        | Expression::AnimationEventName => Category::Animation,
        Expression::SoundProperty { .. } => Category::Sound,
        Expression::DataRow { .. }
        | Expression::DataValue { .. }
        | Expression::SlotExists { .. }
        | Expression::DataTableRowCount { .. } => Category::DataAndSaves,
        Expression::LayerActive { .. }
        | Expression::ChangedLayerName
        | Expression::ChangedLayerActive => Category::WorldAndLevels,
        Expression::ConnectionFailureReason
        | Expression::ChatMessageText
        | Expression::ChatMessageSender
        | Expression::IsHost
        | Expression::IsConnected => Category::MultiplayerAndChat,
        Expression::Code { .. }
        | Expression::Call { .. }
        | Expression::MethodCall { .. }
        | Expression::Field { .. }
        | Expression::Index { .. }
        | Expression::Table { .. }
        | Expression::Cast { .. } => Category::Lua,
        _ => Category::Operators,
    }
}

/// Semantic vector icon for each block, shown in both the Blocks and Graph
/// palettes and node/block headers.
pub(crate) fn block_icon(kind: &BlockKind) -> &'static str {
    match kind {
        BlockKind::WhenStarted { .. } | BlockKind::RunScript { .. } => icons::PLAY,
        BlockKind::WhenTouched { .. } | BlockKind::WhenTouchEnds { .. } => icons::HAND_POINTING,
        BlockKind::WhenKeyPressed { .. } | BlockKind::WhenKeyReleased { .. } => icons::KEYBOARD,
        BlockKind::WhenPlayerJoins { .. }
        | BlockKind::WhenPlayerLeaves { .. }
        | BlockKind::WhenCharacterSpawns { .. }
        | BlockKind::WhenPlayerDies { .. } => icons::USER,
        BlockKind::WhenChildAdded { .. } | BlockKind::WhenChildRemoved { .. } => icons::FLOW_ARROW,
        BlockKind::WhenTagAdded { .. }
        | BlockKind::WhenTagRemoved { .. }
        | BlockKind::ForEachTagged { .. } => icons::TAG,
        BlockKind::WhenRemoteFires { .. } => icons::BROADCAST,
        BlockKind::Disconnect { .. } => icons::LINK_BREAK,
        BlockKind::WhenClicked { .. } | BlockKind::WhenPartClicked { .. } => icons::CURSOR_CLICK,
        BlockKind::WhenMouseEnters { .. } | BlockKind::WhenMouseLeaves { .. } => icons::CURSOR,
        BlockKind::WhenValueChanged { .. }
        | BlockKind::WhenPropertyChanged { .. }
        | BlockKind::WhenAttributeChanged { .. } => icons::SLIDERS_HORIZONTAL,
        BlockKind::EveryFrame { .. }
        | BlockKind::BeforePhysics { .. }
        | BlockKind::BeforeRender { .. } => icons::TIMER,
        BlockKind::WhenEventFired { .. } | BlockKind::FireEvent { .. } => icons::BROADCAST,
        BlockKind::WhenSoundEnded { .. } => icons::SPEAKER_HIGH,
        BlockKind::WhenCutsceneFinished { .. } => icons::FILM_STRIP,
        BlockKind::WhenConnectionFails { .. } => icons::CLOUD_WARNING,
        BlockKind::WhenClock { .. } => icons::SUN_HORIZON,
        BlockKind::WhenPromptTriggered { .. } => icons::LIGHTNING,
        BlockKind::WhenCommandRun { .. } => icons::TERMINAL_WINDOW,
        BlockKind::OnSignal { .. } | BlockKind::Connect { .. } => icons::LINK,
        BlockKind::Unattached { .. } => icons::DOTS_THREE,
        BlockKind::Wait { .. }
        | BlockKind::WaitUntil { .. }
        | BlockKind::WaitForChild { .. }
        | BlockKind::WaitForEvent { .. } => icons::CLOCK,
        BlockKind::Repeat { .. }
        | BlockKind::Forever { .. }
        | BlockKind::RepeatUntil { .. }
        | BlockKind::While { .. }
        | BlockKind::RepeatLoop { .. }
        | BlockKind::NumericFor { .. }
        | BlockKind::GenericFor { .. }
        | BlockKind::ForEachChild { .. }
        | BlockKind::ForEachPartInRadius { .. }
        | BlockKind::ForEachPartTouching { .. }
        | BlockKind::ForRange { .. }
        | BlockKind::ForEachInList { .. } => icons::REPEAT,
        BlockKind::If { .. } | BlockKind::IfElse { .. } | BlockKind::Sequence { .. } => {
            icons::GIT_BRANCH
        }
        BlockKind::CooldownGate { .. } => icons::SHIELD,
        BlockKind::SpawnAsync { .. } => icons::LIGHTNING,
        BlockKind::StopScript
        | BlockKind::DestroyScript
        | BlockKind::Break
        | BlockKind::Continue
        | BlockKind::Return { .. } => icons::STOP,
        BlockKind::DestroyAfter { .. } | BlockKind::Destroy { .. } => icons::TRASH,
        BlockKind::DoBlock { .. } | BlockKind::DefineFunction { .. } => icons::FLOW_ARROW,
        BlockKind::MoveTo { .. }
        | BlockKind::MoveBy { .. }
        | BlockKind::MoveForward { .. }
        | BlockKind::SlideTo { .. }
        | BlockKind::PlaceOnSpline { .. } => icons::ARROWS_OUT_CARDINAL,
        BlockKind::TurnTo { .. }
        | BlockKind::TurnBy { .. }
        | BlockKind::RotateTo { .. }
        | BlockKind::SetAngularVelocity { .. }
        | BlockKind::LookAt { .. } => icons::ARROWS_CLOCKWISE,
        BlockKind::SetAnchored { .. } | BlockKind::SetGravity { .. } => icons::ANCHOR,
        BlockKind::PushWithForce { .. }
        | BlockKind::SetPartVelocity { .. }
        | BlockKind::LaunchPart { .. }
        | BlockKind::SetFriction { .. } => icons::ARROW_RIGHT,
        BlockKind::SetDestination { .. }
        | BlockKind::FollowTarget { .. }
        | BlockKind::SetVelocity { .. }
        | BlockKind::Patrol { .. } => icons::PERSON_SIMPLE_RUN,
        BlockKind::StopAgent { .. } => icons::STOP,
        BlockKind::ControlSpline { .. } | BlockKind::SetSplineSpeed { .. } => icons::PLAY_CIRCLE,
        BlockKind::WhenSeatOccupied { .. }
        | BlockKind::WhenSeatVacated { .. }
        | BlockKind::SitInSeat { .. }
        | BlockKind::LeaveSeat { .. } => icons::USER,
        BlockKind::WhenAgentSenses { .. } | BlockKind::WhenAgentLosesPlayer { .. } => icons::EYES,
        BlockKind::WhenAgentArrives { .. } | BlockKind::WhenSplineReached { .. } => {
            icons::FLAG_CHECKERED
        }
        BlockKind::SetCameraType { .. }
        | BlockKind::PointCameraAt { .. }
        | BlockKind::ShakeCamera { .. } => icons::CAMERA,
        BlockKind::SetColor { .. }
        | BlockKind::SetTransparency { .. }
        | BlockKind::SetMaterial { .. } => icons::PALETTE,
        BlockKind::SetText { .. } | BlockKind::SetLanguage { .. } => icons::PENCIL_SIMPLE,
        BlockKind::Show { .. } | BlockKind::ToggleVisibility { .. } => icons::EYE,
        BlockKind::Hide { .. } => icons::EYE_SLASH,
        BlockKind::ShowPage { .. }
        | BlockKind::ScrollTo { .. }
        | BlockKind::SetValue { .. }
        | BlockKind::SetProperty { .. } => icons::SLIDERS,
        BlockKind::SetImage { .. } => icons::IMAGE,
        BlockKind::EmitParticles { .. } | BlockKind::SetEffectEnabled { .. } => icons::SPARKLE,
        BlockKind::TweenProperty { .. } => icons::WAVE_SINE,
        BlockKind::SetAttribute { .. } => icons::TAG,
        BlockKind::SetToneMapping { .. }
        | BlockKind::SetClockTime { .. }
        | BlockKind::SetLightingProperty { .. }
        | BlockKind::SetPostProcessing { .. } => icons::SUN,
        BlockKind::SetAtmosphere { .. } | BlockKind::TransitionEnvironment { .. } => {
            icons::CLOUD_SUN
        }
        BlockKind::ApplyWeatherPreset { .. } => icons::CLOUD_LIGHTNING,
        BlockKind::ShapeTerrain { .. } => icons::MOUNTAINS,
        BlockKind::EditTerrainArea { .. } => icons::SHOVEL,
        BlockKind::SetGraphicsQuality { .. }
        | BlockKind::SetGraphicsOption { .. }
        | BlockKind::SetGraphicsNumber { .. } => icons::SLIDERS_HORIZONTAL,
        BlockKind::SpawnDecal { .. } => icons::SPARKLE,
        BlockKind::PlaySound { .. } | BlockKind::PlaySoundAtPosition { .. } => icons::SPEAKER_HIGH,
        BlockKind::StopSound { .. } => icons::SPEAKER_SLASH,
        BlockKind::PauseSound { .. } => icons::PAUSE,
        BlockKind::ResumeSound { .. } => icons::PLAY_CIRCLE,
        BlockKind::SetVolume { .. }
        | BlockKind::FadeVolume { .. }
        | BlockKind::SetSoundPitch { .. }
        | BlockKind::SetSoundLooping { .. }
        | BlockKind::SetSoundTime { .. } => icons::WAVEFORM,
        BlockKind::SetAnimatorTrigger { .. }
        | BlockKind::ResetAnimatorTrigger { .. }
        | BlockKind::SetAnimatorBool { .. }
        | BlockKind::SetAnimatorNumber { .. }
        | BlockKind::SetAnimatorLayerWeight { .. }
        | BlockKind::PlayAnimatorState { .. }
        | BlockKind::PlayAnimation { .. }
        | BlockKind::StopAnimation { .. }
        | BlockKind::SetAnimatorSpeed { .. }
        | BlockKind::SetIkTarget { .. }
        | BlockKind::SetRagdollEnabled { .. }
        | BlockKind::WhenStateChanged { .. }
        | BlockKind::WhenAnimationEvent { .. }
        | BlockKind::WhenAnimationFinished { .. } => icons::PERSON_SIMPLE_RUN,
        BlockKind::PlayCutscene { .. }
        | BlockKind::PauseCutscene { .. }
        | BlockKind::ResumeCutscene { .. }
        | BlockKind::StopCutscene { .. } => icons::FILM_STRIP,
        BlockKind::Tween { .. }
        | BlockKind::SlideIn { .. }
        | BlockKind::SlideOut { .. }
        | BlockKind::FadeIn { .. }
        | BlockKind::FadeOut { .. }
        | BlockKind::TweenPivot { .. }
        | BlockKind::PulseScale { .. }
        | BlockKind::CancelTween { .. } => icons::WAVE_SINE,
        BlockKind::SetVariable { .. }
        | BlockKind::ChangeVariable { .. }
        | BlockKind::Local { .. }
        | BlockKind::Assign { .. }
        | BlockKind::CompoundAssign { .. } => icons::BRACKETS_CURLY,
        BlockKind::ListCreate { .. }
        | BlockKind::ListAdd { .. }
        | BlockKind::ListInsert { .. }
        | BlockKind::ListRemoveIndex { .. }
        | BlockKind::ListRemoveValue { .. }
        | BlockKind::ListClear { .. } => icons::LIST,
        BlockKind::Print { .. } => icons::TERMINAL_WINDOW,
        BlockKind::CloneInto { .. } => icons::COPY,
        BlockKind::SaveSlot { .. } => icons::FLOPPY_DISK,
        BlockKind::LoadSlot { .. } => icons::FOLDER_OPEN,
        BlockKind::DeleteSlot { .. } => icons::TRASH,
        BlockKind::ForEachRow { .. } => icons::TABLE,
        BlockKind::SetCheckpoint { .. } | BlockKind::RestoreCheckpoint => icons::FLAG,
        BlockKind::LoadLevel { .. }
        | BlockKind::AddLevel { .. }
        | BlockKind::RemoveLevel { .. } => icons::MAP_TRIFOLD,
        BlockKind::WhenLayerChanged { .. } | BlockKind::SetLayerActive { .. } => icons::STACK,
        BlockKind::RequestStreamAround { .. }
        | BlockKind::WhenStreamedIn { .. }
        | BlockKind::WhenStreamedOut { .. } => icons::GLOBE,
        BlockKind::HostGame { .. }
        | BlockKind::JoinGame { .. }
        | BlockKind::LeaveGame
        | BlockKind::SetNetworkOwner { .. }
        | BlockKind::SetNetworkOwnershipAuto { .. } => icons::USERS,
        BlockKind::InviteSteamFriends => icons::USER_PLUS,
        BlockKind::KickPlayer { .. } => icons::USER_MINUS,
        BlockKind::WhenChatMessageReceived { .. }
        | BlockKind::SendChatMessage { .. }
        | BlockKind::ShowSystemMessage { .. } => icons::CHAT_CIRCLE_TEXT,
        BlockKind::Code { .. }
        | BlockKind::TopCode { .. }
        | BlockKind::CallFunction { .. }
        | BlockKind::CallMethod { .. } => icons::CODE,
        BlockKind::Comment { .. } => icons::NOTE_PENCIL,
    }
}

/// Semantic vector icon for each reporter/value node.
pub(crate) fn reporter_icon(expression: &Expression) -> &'static str {
    match expression {
        Expression::Variable { .. } | Expression::Name { .. } | Expression::BlockOutput { .. } => {
            icons::BRACKETS_CURLY
        }
        Expression::ListItem { .. }
        | Expression::ListLength { .. }
        | Expression::ListContains { .. } => icons::LIST,
        Expression::ObjectPath { .. } => icons::CUBE,
        Expression::Property { .. } => icons::SLIDERS,
        Expression::Attribute { .. } => icons::TAG,
        Expression::TouchingPart => icons::HAND_POINTING,
        Expression::TriggeringPlayer
        | Expression::NearestPlayerTo { .. }
        | Expression::PlayerOfPart { .. }
        | Expression::PlayerIsAlive { .. } => icons::USER,
        Expression::CommandArgs => icons::TERMINAL_WINDOW,
        Expression::DeltaTime | Expression::GameTime => icons::CLOCK,
        Expression::PartUnderMouse | Expression::MouseHitPosition => icons::CURSOR_CLICK,
        Expression::CameraPosition | Expression::CameraLookDirection => icons::CAMERA,
        Expression::ParentOf { .. } | Expression::ChildOf { .. } => icons::TREE_STRUCTURE,
        Expression::HasTag { .. } => icons::TAG,
        Expression::KeyDown { .. } => icons::KEYBOARD,
        Expression::Raycast { .. } | Expression::RaycastIgnoring { .. } => icons::CROSSHAIR,
        Expression::IsA { .. } => icons::INFO,
        Expression::IsStreamedIn { .. } => icons::GLOBE,
        Expression::SplinePosition { .. } | Expression::SplineClosestDistance { .. } => {
            icons::RULER
        }
        Expression::AnimatorBool { .. }
        | Expression::AnimatorNumber { .. }
        | Expression::AnimatorLayerWeight { .. }
        | Expression::AnimatorNewState
        | Expression::AnimatorPreviousState
        | Expression::AnimationEventName => icons::PERSON_SIMPLE_RUN,
        Expression::DataRow { .. }
        | Expression::DataValue { .. }
        | Expression::DataTableRowCount { .. } => icons::TABLE,
        Expression::SlotExists { .. } => icons::FLOPPY_DISK,
        Expression::SoundProperty { .. } => icons::WAVEFORM,
        Expression::LayerActive { .. }
        | Expression::ChangedLayerName
        | Expression::ChangedLayerActive => icons::STACK,
        Expression::ConnectionFailureReason => icons::CLOUD_WARNING,
        Expression::ChatMessageText | Expression::ChatMessageSender => icons::CHAT_CIRCLE_TEXT,
        Expression::IsHost | Expression::IsConnected => icons::USERS,
        Expression::Random { .. } | Expression::RandomNumber { .. } => icons::SHUFFLE,
        Expression::Lerp { .. } => icons::WAVE_SINE,
        Expression::MakeColorRgb { .. } | Expression::MakeColorHsv { .. } => icons::PALETTE,
        Expression::MakeVector3 { .. }
        | Expression::VectorAxis { .. }
        | Expression::Distance { .. }
        | Expression::Direction { .. }
        | Expression::Magnitude { .. } => icons::COMPASS,
        Expression::Code { .. }
        | Expression::Call { .. }
        | Expression::MethodCall { .. }
        | Expression::Field { .. }
        | Expression::Index { .. }
        | Expression::Table { .. }
        | Expression::Cast { .. } => icons::CODE,
        _ => icons::PLUS_MINUS,
    }
}
