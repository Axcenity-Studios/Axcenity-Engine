//! The hedges' leaf and inside maps (`assets/hedges/textures/`), embedded,
//! so a Hedge in a Spline is made anywhere (the editor, the player, a
//! server) without the project holding them; and its materials with them,
//! each map decoded once.

use std::sync::{Arc, OnceLock};

use axcenity_assets::{Channel, ChannelTexture, Image, ModelMaterial};

use super::{
    HedgeLook, deep_material, far_material, inside_material, leaf_material, side_material,
};

macro_rules! maps {
    ($($name:literal),* $(,)?) => {
        [$(($name, include_bytes!(concat!("../../../../assets/hedges/textures/", $name)) as &[u8])),*]
    };
}

/// Every map's file name and bytes.
pub const TEXTURES: [(&str, &[u8]); 27] = maps![
    "hedge_privet.png",
    "hedge_privet_normal.jpg",
    "hedge_privet_orm.jpg",
    "hedge_privet_inside.jpg",
    "hedge_privet_inside_normal.jpg",
    "hedge_privet_inside_orm.jpg",
    "hedge_privet_far.png",
    "hedge_privet_far_normal.jpg",
    "hedge_privet_far_orm.jpg",
    "hedge_boxwood.png",
    "hedge_boxwood_normal.jpg",
    "hedge_boxwood_orm.jpg",
    "hedge_boxwood_inside.jpg",
    "hedge_boxwood_inside_normal.jpg",
    "hedge_boxwood_inside_orm.jpg",
    "hedge_boxwood_far.png",
    "hedge_boxwood_far_normal.jpg",
    "hedge_boxwood_far_orm.jpg",
    "hedge_yew.png",
    "hedge_yew_normal.jpg",
    "hedge_yew_orm.jpg",
    "hedge_yew_inside.jpg",
    "hedge_yew_inside_normal.jpg",
    "hedge_yew_inside_orm.jpg",
    "hedge_yew_far.png",
    "hedge_yew_far_normal.jpg",
    "hedge_yew_far_orm.jpg",
];

/// A look's materials, textured: its inside, its sides, its hollows, its
/// sprigs and its simpler copies'.
pub struct Textured {
    pub inside: ModelMaterial,
    pub side: ModelMaterial,
    pub deep: ModelMaterial,
    pub leaves: ModelMaterial,
    /// The simpler copies': inside and sprigs in one.
    pub far: ModelMaterial,
}

/// `look`'s materials with their maps, decoded the first time a look is
/// asked for. A map that won't decode is left off (the material keeps its
/// plain colour).
pub fn textured(look: HedgeLook) -> &'static Textured {
    static MADE: [OnceLock<Textured>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let index = HedgeLook::ALL.iter().position(|&l| l == look).unwrap_or(0);
    MADE[index].get_or_init(|| {
        let [inside, side, deep] = [
            inside_material(look),
            side_material(look),
            deep_material(look),
        ]
        .map(|material| with_maps(material, &look.inside_maps()));
        Textured {
            inside,
            side,
            deep,
            leaves: with_maps(leaf_material(look), &look.leaf_maps()),
            far: with_maps(far_material(look), &look.far_maps()),
        }
    })
}

/// `material` with the colour, normal and ORM (occlusion red, roughness
/// green, as glTF packs them) maps named `files`.
fn with_maps(mut material: ModelMaterial, files: &[String; 3]) -> ModelMaterial {
    let [color, normal, orm] = files.each_ref().map(|file| decoded(file));
    material.base_color_texture = color;
    material.normal_texture = normal;
    if let Some(orm) = orm {
        material.occlusion_texture = Some(ChannelTexture::new(orm.clone(), Channel::Red));
        material.roughness_texture = Some(ChannelTexture::new(orm, Channel::Green));
    }
    material
}

/// The embedded map `file`, decoded (once: the inside and the hollows
/// share theirs).
fn decoded(file: &str) -> Option<Arc<Image>> {
    type Decoded = std::sync::Mutex<Vec<(String, Arc<Image>)>>;
    static DECODED: OnceLock<Decoded> = OnceLock::new();
    let cache = DECODED.get_or_init(Default::default);
    let mut cache = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((_, image)) = cache.iter().find(|(name, _)| name == file) {
        return Some(image.clone());
    }
    let (_, bytes) = TEXTURES.iter().find(|(name, _)| *name == file)?;
    let image = Arc::new(axcenity_assets::decode_texture(bytes, file).ok()?);
    cache.push((file.to_owned(), image.clone()));
    Some(image)
}
