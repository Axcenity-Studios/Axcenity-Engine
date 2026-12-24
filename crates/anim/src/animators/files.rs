//! Reading animation files: clips (from a clip file or a model's own
//! animations), state machines and retarget profiles, and which changed
//! files make a runner bind again.

use super::*;

/// True for a `.gltf`, `.glb` or `.fbx` path.
pub(super) fn is_model_file(path: &str) -> bool {
    ModelFormat::of(std::path::Path::new(path)).is_some()
}

/// Whether a change to the file at `path` can change how any clip binds:
/// a model file (its takes and skeleton), a rig definition (its bone map,
/// for retargeting) or a retarget profile.
pub(super) fn rebinds_everything(path: &str) -> bool {
    is_model_file(path)
        || axcenity_assets::is_rig_definition(path)
        || crate::retarget::is_retarget_profile(path)
}

/// Reads the state machine file at `path`.
pub fn read_state_machine(assets: &Assets, path: &str) -> Result<StateMachineFile, String> {
    let bytes = assets.read_file(path)?;
    let text = String::from_utf8(bytes).map_err(|_| "it isn't text".to_owned())?;
    StateMachineFile::from_json(&text).map_err(|err| err.0)
}

/// A clip file read with what binding it needs: the takes of the model
/// file it's linked to (`None` if it isn't linked, or that file can't be
/// read), the project's rig definitions, and its link's retarget profile.
#[derive(Clone, Debug)]
pub struct LoadedClip {
    pub file: ClipFile,
    pub takes: Option<Arc<Vec<Take>>>,
    pub rigs: Arc<RigDefinitions>,
    pub profile: Option<Arc<RetargetProfile>>,
}

impl LoadedClip {
    /// A clip read from somewhere else (a test, an editor's open document),
    /// with no rig definitions or profile.
    pub fn new(file: ClipFile, takes: Option<Arc<Vec<Take>>>) -> Self {
        Self {
            file,
            takes,
            rigs: Arc::default(),
            profile: None,
        }
    }

    /// Binds it to `rig` ([`Clip::bind_with`]).
    pub fn bind(self, rig: Option<&Rig>) -> Result<Clip, String> {
        Clip::bind_with(
            self.file,
            self.takes,
            rig,
            &self.rigs,
            self.profile.as_deref(),
        )
    }
}

/// Reads the clip file at `path`, the takes of the model file it's
/// linked to, the project's rig definitions, and its retarget profile.
pub fn load_clip(assets: &Assets, path: &str) -> Result<LoadedClip, String> {
    let bytes = assets.read_file(path)?;
    let text = String::from_utf8(bytes).map_err(|_| "it isn't text".to_owned())?;
    let file = ClipFile::from_json(&text).map_err(|err| err.0)?;
    let takes = file
        .link
        .as_ref()
        .and_then(|link| assets.takes(&link.source));
    let profile = match file.link.as_ref().and_then(|link| link.retarget.as_deref()) {
        Some(path) => Some(Arc::new(read_retarget_profile(assets, path).map_err(
            |why| format!("its retarget profile `{path}` can't be read: {why}"),
        )?)),
        None => None,
    };
    Ok(LoadedClip {
        file,
        takes,
        rigs: assets.rig_definitions(),
        profile,
    })
}

/// Reads the retarget profile file at `path`.
pub fn read_retarget_profile(assets: &Assets, path: &str) -> Result<RetargetProfile, String> {
    let bytes = assets.read_file(path)?;
    let text = String::from_utf8(bytes).map_err(|_| "it isn't text".to_owned())?;
    RetargetProfile::from_json(&text)
}
