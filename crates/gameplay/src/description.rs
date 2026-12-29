//! The Character Runtime's applier (Character Studio overhaul CO3,
//! `docs/development/character-studio/architecture.md` sections 3, 7 and
//! 17): makes a character in the World look like a description.
//!
//! [`apply_description`] resolves a description against the project's
//! character library (`assets/characters/`, [`library`]) and writes the
//! result onto the character:
//!
//! - its `Body` MeshPart draws the base model's own body, and every part
//!   its own base model: one shared mesh each (refinement R2a, ADR-0041).
//!   The description's **identity** (shape weights and bone changes) is
//!   worn **live**: it is registered in `Assets` and each MeshPart names it
//!   by its key ([`axcenity_anim::IDENTITY`]); `anim` puts it on every
//!   pose. A part's identity is the body's plus its item's own parameters'
//!   shapes. Changing a parameter changes the key, nothing else. [`bake`]
//!   turns a character's identity into derived models (ADR-0038's
//!   mechanism), an optional optimization nothing does by default;
//! - the **parts** it wears are MeshParts inside the `Body` (the base
//!   model's eyes, teeth, brows and lashes, then one per item), which
//!   follow its pose and live shapes (`anim`'s followers); a part on a
//!   socket hangs from it (`anim`'s sockets); a top or a bottom gets a
//!   `ClothSimulation` named `Cloth` if it has none, so it folds and swings
//!   as cloth ([`CLOTH_SLOTS`]);
//! - **attributes** on the `Body` (`BodyHeight`, …) are `anim`'s body
//!   sliders; a `Body` with no Animator gets one, which poses it at rest
//!   so its parts are placed on it even when nothing plays;
//! - **material values** are attributes on the part whose model has the
//!   material (`core::material_value_attribute`), which the scene reads;
//! - the description itself is kept as a `HumanoidDescription` inside the
//!   character's Humanoid, which is what `GetAppliedDescription` reads and
//!   what [`DescriptionSync`] applies again wherever the world is loaded
//!   or replicated: each device builds the meshes itself.
//!
//! Plain World functions: the script API (`description_system.rs`), Character
//! Studio's preview and the visual QA capture all call them.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use axcenity_assets::Assets;
use axcenity_avatar::{
    Description, LIBRARY_FOLDER, Library, MaterialValue, MaterialValues, PartFit, Problem,
    ResolvedPart,
};
use axcenity_core::{
    ClassName, Color3, InstanceId, MATERIAL_COLOUR_AMOUNT, MATERIAL_COLOUR_MAP,
    MATERIAL_COLOUR_TOWARD, MATERIAL_VALUE_PREFIX, Value, World, material_value_attribute,
};

/// The attribute on a MeshPart the applier owns: on a part inside a
/// `Body`, the item it is (an ID such as `axcenity/tee`) or, for the base
/// model's own parts and the `Body` itself, `base:` and its model in the
/// library. Parts without it are the creator's own and are left alone.
pub const DESCRIPTION_PART: &str = "DescriptionPart";

/// What an applied description is called when its character has no
/// Humanoid to hold it.
pub const APPLIED_DESCRIPTION: &str = "AppliedDescription";

/// What [`apply_description`] did.
#[derive(Clone, Debug, PartialEq)]
pub struct Applied {
    /// The character's skinned body.
    pub body: InstanceId,
    /// The parts it wears now, in the description's order.
    pub parts: Vec<InstanceId>,
    /// The HumanoidDescription kept in the character.
    pub description: InstanceId,
    /// What was left out and why (items that can't be worn).
    pub problems: Vec<Problem>,
}

/// The project's character library (`assets/characters/` in `assets`'
/// folder), read once and again when its catalogue changes. Empty when the
/// project has none.
pub fn library(assets: &Assets) -> Arc<Library> {
    type Kept = HashMap<PathBuf, (Option<SystemTime>, Arc<Library>)>;
    static LIBRARIES: OnceLock<Mutex<Kept>> = OnceLock::new();
    let Some(folder) = assets.folder() else {
        return Arc::default();
    };
    let root = folder.join(LIBRARY_FOLDER);
    let stamp = axcenity_platform::fs::metadata(root.join("catalogue.json"))
        .and_then(|file| file.modified())
        .ok();
    let libraries = LIBRARIES.get_or_init(Mutex::default);
    let mut kept = libraries.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((kept_stamp, library)) = kept.get(&root)
        && *kept_stamp == stamp
    {
        return Arc::clone(library);
    }
    let library = match stamp {
        Some(_) => Arc::new(Library::read(&root).0),
        None => Arc::default(),
    };
    kept.insert(root, (stamp, Arc::clone(&library)));
    library
}

/// The skinned body of `character`: `character` itself if it's a MeshPart,
/// else the MeshPart named `Body` inside it, else the first MeshPart
/// inside it that holds an Animator.
pub fn body_of(world: &World, character: InstanceId) -> Option<InstanceId> {
    let instance = world.get(character)?;
    if instance.class() == ClassName::MeshPart {
        return Some(character);
    }
    let is_mesh_part = |id: InstanceId| {
        world
            .get(id)
            .is_some_and(|child| child.class() == ClassName::MeshPart)
    };
    world
        .find_first_child(character, "Body")
        .filter(|body| is_mesh_part(*body))
        .or_else(|| {
            instance.children().iter().copied().find(|child| {
                is_mesh_part(*child)
                    && world.get(*child).is_some_and(|part| {
                        part.children().iter().any(|inside| {
                            world
                                .get(*inside)
                                .is_some_and(|inside| inside.class() == ClassName::Animator)
                        })
                    })
            })
        })
}

/// The Humanoid of `character` (a Model), if it has one.
fn humanoid_of(world: &World, character: InstanceId) -> Option<InstanceId> {
    world.get(character)?.children().iter().copied().find(|id| {
        world
            .get(*id)
            .is_some_and(|child| child.class() == ClassName::Humanoid)
    })
}

/// The HumanoidDescription `character` has applied: the one inside its
/// Humanoid, or the one named [`APPLIED_DESCRIPTION`] inside the character
/// when it has no Humanoid.
pub fn applied_instance(world: &World, character: InstanceId) -> Option<InstanceId> {
    let is_description = |id: &InstanceId| {
        world
            .get(*id)
            .is_some_and(|child| child.class() == ClassName::HumanoidDescription)
    };
    match humanoid_of(world, character) {
        Some(humanoid) => world
            .get(humanoid)?
            .children()
            .iter()
            .copied()
            .find(is_description),
        None => world
            .find_first_child(character, APPLIED_DESCRIPTION)
            .filter(is_description),
    }
}

/// The description a HumanoidDescription Instance holds: its `Data`, or
/// the default character of its `Base` when `Data` is empty.
pub fn description_of(
    world: &World,
    instance: InstanceId,
    library: &Library,
) -> Result<Description, String> {
    let held = world
        .get(instance)
        .filter(|held| held.class() == ClassName::HumanoidDescription)
        .ok_or("that isn't an AvatarLook")?;
    let text = |name| {
        held.property(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    let data = text("Data");
    if !data.trim().is_empty() {
        return Description::from_json(data).map_err(|err| err.to_string());
    }
    let base = text("Base");
    let base = if base.is_empty() {
        library.default_base()
    } else {
        base
    };
    Ok(default_description(library, base))
}

/// A new character on the base model `base`: its default items, and
/// every parameter at its default but those the base starts a new
/// character away from it (`Defaults::parameters`: the human base's hand
/// size).
pub fn default_description(library: &Library, base: &str) -> Description {
    let mut description = Description::new("New Character", base);
    if let Some(manifest) = library.base(base) {
        description.items = manifest
            .defaults
            .items
            .iter()
            .map(axcenity_avatar::WornItem::new)
            .collect();
        description.parameters = manifest.defaults.parameters.clone();
    }
    description
}

/// Writes `description` into the HumanoidDescription `instance` (`Base`
/// and `Data`), changing only what differs.
pub fn write_description(world: &mut World, instance: InstanceId, description: &Description) {
    for (name, text) in [
        ("Base", description.base.clone()),
        ("Data", description.to_json()),
    ] {
        let same = world
            .get(instance)
            .and_then(|held| held.property(name))
            .and_then(Value::as_str)
            == Some(text.as_str());
        if !same {
            let _ = world.set_property(instance, name, Value::String(text));
        }
    }
}

/// Makes `character` (a character's Model, or its skinned MeshPart) look
/// like `description`, resolved against the project's character library:
/// see the module documentation. Applying the same description again
/// changes nothing. Fails, changing nothing, when the character has no
/// skinned body or the library hasn't the description's base model.
pub fn apply_description(
    world: &mut World,
    assets: &Assets,
    character: InstanceId,
    description: &Description,
) -> Result<Applied, String> {
    let library = library(assets);
    let body = body_of(world, character)
        .ok_or("the character has no skinned body: a MeshPart named `Body` inside its Model")?;
    // What a parameter's choices wear (the human body's underwear) is
    // always on, and the kept description says so.
    let mut dressed = description.clone();
    axcenity_avatar::wear_choices(&mut dressed, &library);
    let description = &dressed;
    let resolved = axcenity_avatar::resolve(&library, description).map_err(|problem| {
        if library.bases.is_empty() {
            format!(
                "the project has no character library (`{LIBRARY_FOLDER}/catalogue.json`), so `{}` can't be found; Insert > Character in the editor adds it",
                description.base
            )
        } else {
            problem.message
        }
    })?;
    let base = library
        .base(&resolved.base)
        .ok_or("the base model is gone")?;
    // Every MeshPart draws its base model and wears the identity live:
    // registered here, named by its key on the part.
    let identity = Arc::new(resolved.identity.clone());
    let body_key = assets.register_identity(&identity);
    let key_of = |part: &ResolvedPart| -> Option<u64> {
        if part.shapes.is_empty() {
            return body_key;
        }
        // An item's own parameters: a layer of its own, on its part only.
        let mut own = resolved.identity.clone();
        own.layers.push(axcenity_assets::IdentityLayer {
            shapes: part
                .shapes
                .iter()
                .map(|(name, weight)| (name.clone(), *weight))
                .collect(),
            bones: Vec::new(),
        });
        assets.register_identity(&Arc::new(own))
    };
    let mesh_id = |model: &str| format!("{LIBRARY_FOLDER}/{model}");

    // The body: its model, kept where the old one's skeleton stood, with
    // the regions its items cover left out (CO9).
    let wanted = hidden_body(
        assets,
        &library,
        base,
        mesh_id(&resolved.body.model),
        &resolved.hidden_regions,
        &resolved.covers,
    );
    let current = text_property(world, body, "MeshId");
    if current != wanted {
        // A baked body's derived model has its base's fit: ask the base,
        // so nothing is baked here.
        let fit = |mesh_id: &str| {
            assets
                .model_blocking(axcenity_assets::split_derived(mesh_id).0)
                .and_then(|model| model.rig.as_ref().map(|rig| rig.fit))
        };
        if let (Some(old), Some(new)) = (fit(&current), fit(&wanted)) {
            axcenity_anim::ragdoll::refit(world, body, old, new);
        }
        let _ = world.set_property(body, "MeshId", Value::String(wanted));
    }
    axcenity_anim::set_identity_key(world, body, body_key);
    set_marker(world, body, &resolved.body);

    // Body sliders, and the lids' placement. One at its rest (1 for a
    // body slider, 0 for a lid) changes nothing, so it isn't written
    // unless it has to undo an earlier value; one this base doesn't drive
    // (left by another base model) goes back to its rest.
    let rest = |name: &str| {
        if axcenity_anim::LID_ATTRIBUTES.contains(&name) {
            0.0
        } else {
            1.0
        }
    };
    let mut sliders = resolved.attributes.clone();
    for name in axcenity_anim::BODY_SLIDERS
        .into_iter()
        .chain(axcenity_anim::LID_ATTRIBUTES)
    {
        let set = world
            .get(body)
            .is_some_and(|instance| instance.attribute(name).is_some());
        if set {
            sliders.entry(name.to_owned()).or_insert(rest(name) as f32);
        }
    }
    for (name, value) in &sliders {
        let now = world
            .get(body)
            .and_then(|instance| instance.attribute(name))
            .and_then(Value::as_number);
        let value = f64::from(*value);
        let neutral = (value - rest(name)).abs() < 1e-6;
        match now {
            Some(now) if (now - value).abs() < 1e-6 => {}
            None if neutral => {}
            _ => {
                let _ = world.set_attribute(body, name, Some(Value::Number(value)));
            }
        }
    }

    // Something must pose the body for its parts to be placed on it: an
    // Animator, which poses it at rest when it has nothing to play.
    let animated = children_of(world, body).into_iter().any(|child| {
        world
            .get(child)
            .is_some_and(|child| child.class() == ClassName::Animator)
    });
    if !animated && let Ok(animator) = world.create(ClassName::Animator) {
        let _ = world.set_name(animator, "Animator");
        let _ = world.set_parent(animator, Some(body));
    }

    // Sockets the base model has and the body hasn't yet.
    for socket in &base.sockets {
        if world.find_first_child(body, &socket.name).is_none()
            && let Ok(attachment) = world.create(ClassName::Attachment)
        {
            let _ = world.set_name(attachment, &socket.name);
            let _ = world.set_attribute(
                attachment,
                axcenity_anim::SOCKET_BONE,
                Some(Value::String(socket.bone.clone())),
            );
            let _ = world.set_parent(attachment, Some(body));
        }
    }

    // The parts: the ones already worn are kept (and keep their pose),
    // the others go, new ones are put on.
    let known = known_part_names(&library, &resolved.base);
    let mut worn: Vec<(InstanceId, String)> = Vec::new();
    for child in children_of(world, body) {
        let Some(instance) = world.get(child) else {
            continue;
        };
        if instance.class() != ClassName::MeshPart {
            continue;
        }
        match instance.attribute(DESCRIPTION_PART).and_then(Value::as_str) {
            Some(key) => worn.push((child, key.to_owned())),
            // A part put on by hand that is one of the library's (the
            // default humanoid's own parts) is taken over.
            None if known.contains(instance.name()) => {
                worn.push((child, format!("name:{}", instance.name())));
            }
            None => {}
        }
    }
    let mut parts = Vec::with_capacity(resolved.parts.len());
    for part in &resolved.parts {
        let key = part_key(part);
        let by_name = format!("name:{}", part.name);
        let found = worn
            .iter()
            .position(|(_, worn_key)| *worn_key == key)
            .or_else(|| worn.iter().position(|(_, worn_key)| *worn_key == by_name));
        let instance = match found {
            Some(index) => worn.remove(index).0,
            None => match new_part(world, body) {
                Some(instance) => instance,
                None => continue,
            },
        };
        // A garment worn under another leaves out its cloth under it
        // (ADR-0045).
        let wanted = if part.under.is_empty() {
            mesh_id(&part.model)
        } else {
            assets.hide_regions(
                &mesh_id(&part.model),
                &Arc::new(axcenity_assets::RegionHiding {
                    map: String::new(),
                    hidden: Vec::new(),
                    covers: part.under.iter().map(|map| mesh_id(map)).collect(),
                    whole: part.tucked_into.iter().map(|map| mesh_id(map)).collect(),
                    garment: true,
                    // One made on the body by its package (the underwear)
                    // has no skin coordinates: it borrows the body's.
                    skin: mesh_id(&resolved.body.model),
                }),
            )
        };
        if text_property(world, instance, "MeshId") != wanted {
            let _ = world.set_property(instance, "MeshId", Value::String(wanted));
        }
        axcenity_anim::set_identity_key(world, instance, key_of(part));
        if world.get(instance).map(|held| held.name()) != Some(part.name.as_str()) {
            let _ = world.set_name(instance, &part.name);
        }
        set_marker(world, instance, part);
        if let PartFit::Socket(socket) = &part.fit
            && world.find_first_child(instance, socket).is_none()
            && let Ok(attachment) = world.create(ClassName::Attachment)
        {
            let _ = world.set_name(attachment, socket);
            let _ = world.set_parent(attachment, Some(instance));
        }
        if wears_cloth(part) {
            give_cloth(world, instance);
        }
        set_wearing_order(world, instance, part);
        parts.push(instance);
    }
    for (leftover, _) in worn {
        let _ = world.destroy(leftover);
    }

    // Material values: the base model's on the body and its own parts
    // (whichever has the material reads it), each item's on its part.
    for (index, part) in resolved.parts.iter().enumerate() {
        let Some(instance) = parts.get(index) else {
            continue;
        };
        // The base's colour maps go with its values: on the body and its
        // own parts, never on an item.
        let (values, maps) = if part.item.is_some() {
            (&part.materials, None)
        } else {
            (
                &resolved.materials,
                Some((&resolved.colour_maps, &resolved.colour_blends)),
            )
        };
        set_material_values(world, *instance, values, maps);
    }
    set_material_values(
        world,
        body,
        &resolved.materials,
        Some((&resolved.colour_maps, &resolved.colour_blends)),
    );

    // What's applied, kept in the character.
    let holder = humanoid_of(world, character).unwrap_or(character);
    let kept = match applied_instance(world, character) {
        Some(kept) => kept,
        None => {
            let kept = world
                .create(ClassName::HumanoidDescription)
                .map_err(|err| err.to_string())?;
            let name = if holder == character {
                APPLIED_DESCRIPTION
            } else {
                "AvatarLook"
            };
            let _ = world.set_name(kept, name);
            let _ = world.set_parent(kept, Some(holder));
            kept
        }
    };
    write_description(world, kept, description);
    Ok(Applied {
        body,
        parts,
        description: kept,
        problems: resolved.problems,
    })
}

/// Bakes the identity `character` wears live into its meshes: the
/// optional optimization of ADR-0041 for a character a game won't change
/// again (a crowd of NPCs), for an export or for LODs. Each MeshPart the
/// applier owns (the `Body` and its parts) that wears an identity
/// ([`axcenity_anim::IDENTITY`]) gets the derived `MeshId` of its base
/// model with that identity baked in (`Assets::derive`, ADR-0038's
/// mechanism) and stops wearing it live, so it draws the same and morphs
/// fewer shapes. Applying a description again makes it live again.
/// Returns how many MeshParts were baked. Fails, changing nothing, when
/// the character has no skinned body.
pub fn bake(world: &mut World, assets: &Assets, character: InstanceId) -> Result<usize, String> {
    let body = body_of(world, character)
        .ok_or("the character has no skinned body: a MeshPart named `Body` inside its Model")?;
    let mut owned = vec![body];
    owned.extend(children_of(world, body).into_iter().filter(|child| {
        world
            .get(*child)
            .is_some_and(|part| part.attribute(DESCRIPTION_PART).is_some())
    }));
    let mut baked = 0;
    for part in owned {
        let Some(key) = axcenity_anim::identity_key(world, part) else {
            continue;
        };
        let Some(identity) = assets.identity(key) else {
            continue;
        };
        let mesh_id = text_property(world, part, "MeshId");
        let derived = assets.derive(&mesh_id, &identity);
        if derived != mesh_id {
            let _ = world.set_property(part, "MeshId", Value::String(derived));
        }
        axcenity_anim::set_identity_key(world, part, None);
        baked += 1;
    }
    Ok(baked)
}

/// Whether `character`'s body draws a baked (derived) model ([`bake`]).
pub fn is_baked(world: &World, character: InstanceId) -> bool {
    body_of(world, character).is_some_and(|body| {
        axcenity_assets::split_derived(&text_property(world, body, "MeshId"))
            .1
            .is_some()
    })
}

/// The body's `MeshId` with the map regions in `hidden` and the skin
/// under the worn garments' cover maps `covers` (library paths,
/// ADR-0045) left out (CO9, `axcenity_assets::RegionHiding`): its base's
/// own when nothing worn hides any of it.
fn hidden_body(
    assets: &Assets,
    library: &Library,
    base: &axcenity_avatar::BaseManifest,
    body: String,
    hidden: &[String],
    covers: &[String],
) -> String {
    let indices: Vec<u8> = hidden
        .iter()
        .filter_map(|id| base.region(id).and_then(|region| region.map_index))
        .collect();
    let map = base
        .model
        .regions_map
        .as_deref()
        .and_then(|map| library.path_of(&base.id, map));
    let covers: Vec<String> = covers
        .iter()
        .map(|cover| format!("{LIBRARY_FOLDER}/{cover}"))
        .collect();
    let (map, indices) = match map {
        Some(map) if !indices.is_empty() => (format!("{LIBRARY_FOLDER}/{map}"), indices),
        _ => (String::new(), Vec::new()),
    };
    assets.hide_regions(
        &body,
        &Arc::new(axcenity_assets::RegionHiding {
            map,
            hidden: indices,
            covers,
            whole: Vec::new(),
            garment: false,
            skin: String::new(),
        }),
    )
}

/// How a worn part is told apart from the others: its item, or its model
/// for the base's own parts.
fn part_key(part: &ResolvedPart) -> String {
    match &part.item {
        Some(item) => item.clone(),
        None => format!("base:{}", part.model),
    }
}

fn set_marker(world: &mut World, instance: InstanceId, part: &ResolvedPart) {
    let key = part_key(part);
    let same = world
        .get(instance)
        .and_then(|held| held.attribute(DESCRIPTION_PART))
        .and_then(Value::as_str)
        == Some(key.as_str());
    if !same {
        let _ = world.set_attribute(instance, DESCRIPTION_PART, Some(Value::String(key)));
    }
}

/// The names of every part the library has for `base`: its own parts and
/// its items' models.
fn known_part_names(library: &Library, base: &str) -> BTreeSet<String> {
    let last = |path: &str| path.rsplit('/').next().unwrap_or(path).to_owned();
    let mut names = BTreeSet::new();
    if let Some(manifest) = library.base(base) {
        names.extend(manifest.model.parts.iter().map(|part| last(part)));
    }
    for item in library.items.values() {
        if !item.bases.iter().any(|fits| fits == base) {
            continue;
        }
        for model in item.models() {
            names.insert(match &model.object {
                Some(object) => last(object),
                None => last(&item.id),
            });
        }
    }
    names
}

fn children_of(world: &World, parent: InstanceId) -> Vec<InstanceId> {
    world
        .get(parent)
        .map(|instance| instance.children().to_vec())
        .unwrap_or_default()
}

fn text_property(world: &World, instance: InstanceId, name: &str) -> String {
    world
        .get(instance)
        .and_then(|held| held.property(name))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// A MeshPart inside `body` for a worn part: it takes its pose and place
/// from the body, and doesn't collide, so the controller's root part stays
/// the body.
/// The slots whose garments are simulated as cloth ([`give_cloth`]): the
/// ones that fold and swing as the body moves. Underwear, legwear, shoes,
/// gloves, hats and hair only follow the body.
pub const CLOTH_SLOTS: &[&str] = &["top", "bottom"];

/// Whether `part` is a garment of [`CLOTH_SLOTS`].
fn wears_cloth(part: &ResolvedPart) -> bool {
    part.item.is_some()
        && part
            .slot
            .as_deref()
            .is_some_and(|slot| CLOTH_SLOTS.contains(&slot))
}

/// Puts a `ClothSimulation` named `Cloth` in `garment` if it has none, so
/// it folds and swings as the character moves (`anim`'s `garment_cloth`).
/// One already in it is left as it is: unticking its Enabled is how a
/// game turns it off.
fn give_cloth(world: &mut World, garment: InstanceId) {
    let has = children_of(world, garment).into_iter().any(|child| {
        world
            .get(child)
            .is_some_and(|child| child.class() == ClassName::ClothSimulation)
    });
    if !has && let Ok(cloth) = world.create(ClassName::ClothSimulation) {
        let _ = world.set_name(cloth, "Cloth");
        let _ = world.set_parent(cloth, Some(garment));
    }
}

/// Writes how far out `part` is worn on its MeshPart `instance` (its
/// layer, then its slot: `anim`'s [`WEARING_ORDER`]), so its cloth is kept
/// outside the garments worn under it; takes it off what isn't a garment.
///
/// [`WEARING_ORDER`]: axcenity_anim::garment_layers::WEARING_ORDER
fn set_wearing_order(world: &mut World, instance: InstanceId, part: &ResolvedPart) {
    use axcenity_anim::garment_layers::WEARING_ORDER;
    let wanted = part
        .wearing
        .map(|(layer, slot)| Value::Number(f64::from(layer) * 10.0 + f64::from(slot)));
    let held = world
        .get(instance)
        .and_then(|held| held.attribute(WEARING_ORDER))
        .cloned();
    if held != wanted {
        let _ = world.set_attribute(instance, WEARING_ORDER, wanted);
    }
}

fn new_part(world: &mut World, body: InstanceId) -> Option<InstanceId> {
    let part = world.create(ClassName::MeshPart).ok()?;
    for name in ["CanCollide", "CanQuery", "CanTouch"] {
        let _ = world.set_property(part, name, Value::Bool(false));
    }
    let _ = world.set_property(part, "Massless", Value::Bool(true));
    world.set_parent(part, Some(body)).ok()?;
    Some(part)
}

/// A base's colour maps for a part (ADR-0048): by material slot, each
/// one's library path, and what each fades toward with its share.
type ColourMaps<'a> = (
    &'a BTreeMap<String, String>,
    &'a BTreeMap<String, (String, f32)>,
);

/// Sets `instance`'s material value attributes to `values` (by material
/// slot) and to the colour maps `maps`, removing the ones it had that
/// aren't among them.
fn set_material_values(
    world: &mut World,
    instance: InstanceId,
    values: &BTreeMap<String, MaterialValues>,
    maps: Option<ColourMaps>,
) {
    let mut wanted: BTreeMap<String, Value> = BTreeMap::new();
    if let Some((maps, blends)) = maps {
        for (slot, map) in maps {
            wanted.insert(
                material_value_attribute(slot, MATERIAL_COLOUR_MAP),
                Value::String(format!("{LIBRARY_FOLDER}/{map}")),
            );
        }
        // The map a slot's own fades toward, and how far (ADR-0048).
        for (slot, (toward, amount)) in blends {
            wanted.insert(
                material_value_attribute(slot, MATERIAL_COLOUR_TOWARD),
                Value::String(format!("{LIBRARY_FOLDER}/{toward}")),
            );
            wanted.insert(
                material_value_attribute(slot, MATERIAL_COLOUR_AMOUNT),
                Value::Number(f64::from(*amount)),
            );
        }
    }
    for (slot, values) in values {
        for (name, value) in values {
            let value = match value {
                MaterialValue::Number(number) => Value::Number(f64::from(*number)),
                MaterialValue::Colour(colour) => {
                    let [r, g, b] = colour.0.map(|channel| f32::from(channel) / 255.0);
                    Value::Color3(Color3::new(r, g, b))
                }
            };
            wanted.insert(material_value_attribute(slot, name), value);
        }
    }
    let Some(held) = world.get(instance) else {
        return;
    };
    let stale: Vec<String> = held
        .attributes()
        .keys()
        .filter(|name| name.starts_with(MATERIAL_VALUE_PREFIX) && !wanted.contains_key(*name))
        .cloned()
        .collect();
    let changed: Vec<(String, Value)> = wanted
        .into_iter()
        .filter(|(name, value)| held.attribute(name) != Some(value))
        .collect();
    for name in stale {
        let _ = world.set_attribute(instance, &name, None);
    }
    for (name, value) in changed {
        let _ = world.set_attribute(instance, &name, Some(value));
    }
}

/// Applies each character's kept description wherever it hasn't been in
/// this run, or has changed since: after a world is loaded, when a
/// character is replicated to this device, when a script or the editor
/// changes a kept description's `Data`. Hosts step it once a frame.
#[derive(Default)]
pub struct DescriptionSync {
    /// Each kept HumanoidDescription and what it held when it was applied.
    applied: HashMap<InstanceId, (String, String)>,
}

impl DescriptionSync {
    /// Notes that `description` (a kept HumanoidDescription) is applied as
    /// it is now, so [`step`](Self::step) doesn't apply it again.
    pub fn note(&mut self, world: &World, description: InstanceId) {
        self.applied.insert(
            description,
            (
                text_property(world, description, "Base"),
                text_property(world, description, "Data"),
            ),
        );
    }

    /// Forgets that `description` was applied, so the next
    /// [`step`](Self::step) applies it again: for a host that sees what
    /// applying it put on is gone though its `Base` and `Data` are the same
    /// (the editor's undo putting back a world from before it was applied).
    pub fn forget(&mut self, description: InstanceId) {
        self.applied.remove(&description);
    }

    /// Applies what isn't applied yet. Returns what went wrong, each as a
    /// sentence.
    pub fn step(&mut self, world: &mut World, assets: &Assets) -> Vec<String> {
        let kept = world.all_below(world.workspace(), |class| {
            class == ClassName::HumanoidDescription
        });
        let mut errors = Vec::new();
        let mut alive = BTreeSet::new();
        for description in kept {
            let Some(parent) = world.get(description).and_then(|held| held.parent()) else {
                continue;
            };
            let Some(holder) = world.get(parent) else {
                continue;
            };
            // Only a description kept in a character is applied: one
            // inside its Humanoid, or named `AppliedDescription`.
            let character = if holder.class() == ClassName::Humanoid {
                holder.parent()
            } else if world.get(description).map(|held| held.name()) == Some(APPLIED_DESCRIPTION) {
                Some(parent)
            } else {
                None
            };
            let Some(character) = character else {
                continue;
            };
            alive.insert(description);
            let now = (
                text_property(world, description, "Base"),
                text_property(world, description, "Data"),
            );
            if self.applied.get(&description) == Some(&now) {
                continue;
            }
            let library = library(assets);
            // A character baked for good (a finished NPC) stays baked
            // where it's loaded or replicated.
            let baked = is_baked(world, character);
            let result = description_of(world, description, &library)
                .and_then(|read| apply_description(world, assets, character, &read))
                .and_then(|_| {
                    if baked {
                        bake(world, assets, character)?;
                    }
                    Ok(())
                });
            if let Err(why) = result {
                let name = world.full_name(description).unwrap_or_default();
                errors.push(format!("The AvatarLook `{name}` wasn't applied: {why}."));
            }
            // Noted either way, so a description that can't be applied is
            // said once, not every frame. Applying wrote `Data` in its
            // canonical form.
            self.note(world, description);
        }
        self.applied.retain(|id, _| alive.contains(id));
        errors
    }
}

/// Loads every model a player's character is made of, as the
/// StarterCharacter is once its look is applied (its body, the clothes and
/// hair the look picks, and the StarterCharacter's other MeshParts), and
/// returns their `MeshId`s, each once. `world` is a copy to work on: the
/// look is applied to its StarterCharacter there. A dedicated server
/// calls this on a thread of its own as it starts, so the first player to
/// join doesn't wait while they load (production readiness P5: a second
/// on a debug build). Parts of one file are read together.
pub fn load_starter_character_models(mut world: World, assets: &Assets) -> Vec<String> {
    let starter_player = world.starter_player();
    let Some(character) = world.find_first_child(starter_player, axcenity_core::STARTER_CHARACTER)
    else {
        return Vec::new();
    };
    // A look is applied to a character in the Workspace, as a spawned one.
    let workspace = world.workspace();
    if world.set_parent(character, Some(workspace)).is_err() {
        return Vec::new();
    }
    let _ = DescriptionSync::default().step(&mut world, assets);
    let mut seen = BTreeSet::new();
    let models: Vec<String> = world
        .descendants_iter(character)
        .filter(|&id| world.get(id).map(|part| part.class()) == Some(ClassName::MeshPart))
        .map(|part| text_property(&world, part, "MeshId"))
        .filter(|mesh_id| !mesh_id.is_empty() && seen.insert(mesh_id.clone()))
        .collect();
    let mut by_file: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for mesh_id in &models {
        let file = mesh_id.split('#').next().unwrap_or(mesh_id);
        by_file.entry(file).or_default().push(mesh_id);
    }
    for mesh_ids in by_file.values() {
        assets.models_blocking(mesh_ids);
    }
    models
}
