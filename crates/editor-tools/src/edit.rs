//! What the Properties panel and the panels built like it (the UI
//! Designer's inspector) hand the app: an [`Edit`] the user made, on a
//! [`Field`] of an Instance. The panels never change the world themselves.

use axcenity_core::{InstanceId, Value};
pub use axcenity_editor_kit::number_math::Change;

/// Something about an Instance that can be changed: its name or one property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Property(&'static str),
}

/// A change made in the Properties panel.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Name(String),
    Property(&'static str, Value),
    /// Sets several properties at once, as one undo step named `label`
    /// (a preset, or both ends of a range row). A drag that sends it each
    /// frame merges into one step, as a [`Edit::Property`] drag does;
    /// `whole` (a preset picked) makes it a step of its own.
    Properties {
        label: &'static str,
        values: Vec<(&'static str, Value)>,
        whole: bool,
    },
    /// Sets a Weather to one of the built-in weather presets
    /// (`core::weather::WEATHER_PRESETS`, by name) and the Workspace's wind
    /// to the preset's, as one undo step.
    WeatherPreset(&'static str),
    /// Changes a number, Vector2 or Vector3 property of each selected
    /// Instance from its own value, one axis at a time (X, Y, Z; a number
    /// uses X; `None` leaves that axis as each one has it), then keeps it
    /// within `range`. Typed math such as `+=5` with several selected
    /// (`number_math`); a set value changes only the axis it was typed in.
    Adjust {
        name: &'static str,
        axes: [Option<Change>; 3],
        range: (f64, f64),
    },
    /// Asks for a texture file for this map property (such as a
    /// SurfaceAppearance's `ColorMap`) with the file picker. The app does
    /// that, and sets the property.
    PickTexture(&'static str),
    /// Asks for a lookup table or palette file for this ColorCorrectionEffect
    /// property (`LookupTable` or `Palette`), like [`Edit::PickTexture`].
    PickGradingFile(&'static str),
    /// Asks for an audio file for the Sound's `SoundId`, like [`Edit::PickTexture`].
    PickAudio,
    /// Asks for a model file for a Rope's `LinkMesh`, like [`Edit::PickTexture`].
    PickLinkMesh,
    /// Asks for a state machine file for the Animator's `StateMachine`.
    PickController,
    /// Opens the Animator's state machine in the Animation tab.
    OpenController,
    /// Draws a part in a built-in material: sets its `Material` and clears
    /// its `MaterialVariant`, as one undo step.
    BuiltInMaterial(axcenity_core::Material),
    /// Draws a part in the project's material file at this path, as
    /// dropping the file on it does (its `MaterialVariant`; one undo step).
    UseMaterialFile(String),
    /// Opens the material file at this path in the Material tab.
    OpenMaterial(String),
    /// Asks for a clip file for an Animation's `Clip`.
    PickClip,
    /// Asks for a model file for the named property (a PlanRoof's
    /// `Brackets`, a PlanOpening's `Model`), copying one from outside the
    /// project into it first.
    PickModel(&'static str),
    /// Opens the Animation's clip in the Animation tab.
    OpenClip,
    /// Asks for a behavior tree file for a NavigationAgent's `BehaviorTree`.
    PickBehaviorTree,
    /// Opens the agent's behavior tree in the Behavior Tree tab.
    OpenBehaviorTree,
    /// Asks for the code file of a script inside an object (its
    /// `SourceFile`, G2), with the ending its class needs.
    PickSourceFile,
    /// Opens the script's `SourceFile` in a tab.
    OpenSourceFile,
    /// Rename or move the file a script inside an object takes its code
    /// from, pointing every script that uses it at the new path.
    MoveSourceFile,
    /// Asks for a sky image file for Lighting's `SkyImage` with the file
    /// picker, then asks whether to use it.
    PickSkyImage,
    /// Asks whether to use the sky image at this project path (dragged onto
    /// the row from the Assets panel).
    AskSkyImage(String),
    /// Lets the sky follow the time of day: clears Lighting's `SkyImage`
    /// and adds an Atmosphere to Lighting if it has none, for sunrises and
    /// sunsets as `ClockTime` changes.
    UseTimeOfDaySky,
    /// Animates the selected Part, Model or UI element: an Animator, a new
    /// clip and an Animation playing it, opened in the Animation tab.
    Animate,
    /// Plays the selected Sound in the editor, to hear it without pressing
    /// Play, or (false) stops that.
    PreviewSound(bool),
    /// Makes the selected Ragdoll's bodies and joints from its MeshPart's
    /// skeleton, replacing what was in it.
    BuildRagdoll,
    /// Shows the selected Mechanism open (true) or closed in the editor:
    /// its parts move there, and it starts that way in Play.
    MechanismOpen(bool),
    /// Gives the selected Mechanism a Pivot at a place on its part, by the
    /// place's name (`gameplay::mechanism::PivotPlace::name`), such as
    /// "LeftEdge" or "Front".
    MechanismPivot(&'static str),
    /// Places one Mechanism inside the selection this far open (0 to 1),
    /// from the assembly inspector's slider. A drag is one undo step.
    MechanismOpenness(InstanceId, f64),
    /// Locks or unlocks one Mechanism inside the selection, from the
    /// assembly inspector.
    MechanismLocked(InstanceId, bool),
    /// Opens (or closes) every Mechanism inside the selection.
    MechanismsAll(bool),
    /// Selects this Instance instead, such as a Mechanism named in the
    /// assembly inspector.
    Select(InstanceId),
    /// Sets a property of another Instance shown with the selection, such
    /// as a moving platform's Speed on its part's Properties.
    PropertyOf(InstanceId, &'static str, Value),
    /// Cuts the selected Fracture's part into its pieces and saves them.
    GenerateFracture,
    /// Turns what the selected SplineMesh or SplineScatter made into
    /// ordinary Instances (Phase 74).
    BakeSpline,
    /// Bakes the selected floor plan's whole building, then merges each
    /// level's parts into one MeshPart (Bake as Meshes).
    BakeAsMeshes,
    /// Bake every light probe volume and reflection probe (Bake Probes).
    BakeProbes,
    /// Flattens the Terrain under the selected Spline (or the one the
    /// selection is in), road-wide (Phase 74).
    FlattenTerrainAlong,
    /// Joins the selected railway into one track with another whose end
    /// lies close to one of its own (`app/roads.rs` `track_join_for`).
    JoinTracks,
    /// Takes out the points of the selected road's (or Spline's) curve it
    /// doesn't need, in one undo step (`app/fewer_points.rs`).
    FewerPoints,
    /// Flattens and paints the terrain under the selected TerrainPath
    /// (procedural worlds PW4).
    ApplyTerrainPath,
    /// Lays the selected TerrainPath's Spline over the terrain within its
    /// MaxGrade (PW4).
    RouteTerrainPath,
    /// Sets the selected TerrainPath up as a kind of road: the index of a
    /// `procedural::PathPreset` in `PathPreset::ALL` (Road, Street,
    /// Concrete Path, Footpath, Trail).
    TerrainPathPreset(usize),
    /// Opens the selected MeshPart's model in the Model Studio.
    OpenInModelStudio,
    /// Opens the selected MeshPart's `.glb` in Blender (R15.4).
    OpenInBlender,
    /// Opens the recipe the selected tree (a MeshPart grown from an
    /// `.axtree`) was grown from in the Tree Studio.
    OpenInTreeStudio,
    /// During Play, pins (true) or unpins a value edited during Play, so
    /// Stop copies it into the edit world (see `play::kept`).
    Keep(Field, bool),
    /// Sets an attribute, or removes it (`None`).
    Attribute(String, Option<Value>),
    AddTag(String),
    RemoveTag(String),
    /// Sets this overridden property of a placed prefab copy back to the
    /// prefab's value (Phase 49).
    RevertOverride(String),
    /// Writes this overridden property into the copy's prefab.
    ApplyOverride(String),
    /// Sets this property of each selected Instance back to its class's
    /// default (↺ with several selected).
    Reset(&'static str),
}

/// The value `value` becomes under [`Edit::Adjust`]'s `axes`, kept within
/// `range`; `None` if it isn't a number or vector.
pub fn adjusted(value: &Value, axes: &[Option<Change>; 3], range: (f64, f64)) -> Option<Value> {
    let change = |axis: usize, current: f64| match axes[axis] {
        Some(change) => change.apply(current).clamp(range.0, range.1),
        None => current,
    };
    Some(match value {
        Value::Number(number) => Value::Number(change(0, *number)),
        Value::Vector2(v) => {
            let mut v = *v;
            v.x = change(0, v.x as f64) as f32;
            v.y = change(1, v.y as f64) as f32;
            Value::Vector2(v)
        }
        Value::Vector3(v) => {
            let mut v = *v;
            v.x = change(0, v.x as f64) as f32;
            v.y = change(1, v.y as f64) as f32;
            v.z = change(2, v.z as f64) as f32;
            Value::Vector3(v)
        }
        _ => return None,
    })
}
