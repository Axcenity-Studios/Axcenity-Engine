//! What a model's materials look like at a glance, for the editor
//! Advisor's look checks (`docs/editor/performance-advisor.md`): each
//! material's average colour, roughness and whether a map varies it. Read
//! from what the model already holds (a cooked texture's stored average),
//! so nothing is decoded.

use super::{AlphaMode, Model, ModelMaterial, ModelShading};

/// One distinct material of a model.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialLook {
    /// Its name in the file, or "" if it has none.
    pub name: String,
    /// Its average albedo in linear light: the base colour factor times its
    /// texture's average (sRGB, decoded), each 0 to 1.
    pub albedo: [f32; 3],
    pub metalness: f32,
    /// Its roughness factor (a roughness map multiplies it).
    pub roughness: f32,
    /// Whether a map varies its roughness over the surface: its own
    /// roughness map, or a built-in surface's maps.
    pub roughness_map: bool,
    /// Whether it has a base colour texture (else one flat colour).
    pub textured: bool,
    /// Cut out or see-through (leaf cards, glass), whose average colour
    /// counts its holes too.
    pub see_through: bool,
    /// A leaf (it lets light through) or lit by a model of its own (skin,
    /// hair, cloth), whose colour follows other rules.
    pub special: bool,
    /// Gives off light of its own.
    pub glowing: bool,
}

/// Every distinct material of a model, by name, in the order first used.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LookReport {
    pub materials: Vec<MaterialLook>,
}

impl LookReport {
    /// The report for `model`.
    pub fn of(model: &Model) -> Self {
        let mut materials: Vec<MaterialLook> = Vec::new();
        for primitive in &model.primitives {
            let material = &primitive.material;
            if materials.iter().any(|seen| seen.name == material.name) {
                continue;
            }
            materials.push(look_of(material));
        }
        Self { materials }
    }
}

fn look_of(material: &ModelMaterial) -> MaterialLook {
    let texture = material
        .base_color_texture
        .as_ref()
        .map_or([1.0; 3], |image| {
            let [r, g, b, _] = image.sampled_average();
            [r, g, b].map(|value| srgb_to_linear(f32::from(value) / 255.0))
        });
    let factor = material.base_color;
    MaterialLook {
        name: material.name.clone(),
        albedo: std::array::from_fn(|c| (factor[c] * texture[c]).clamp(0.0, 1.0)),
        metalness: material.metalness,
        roughness: material.roughness,
        roughness_map: material.roughness_texture.is_some() || !material.surface.is_empty(),
        textured: material.base_color_texture.is_some(),
        see_through: material.alpha_mode != AlphaMode::Opaque,
        special: material.translucency > 0.0
            || material.flutter > 0.0
            || !matches!(material.shading, ModelShading::Standard),
        glowing: material.emissive.iter().any(|&value| value > 0.0),
    }
}

/// An sRGB-encoded value (0 to 1) in linear light.
pub fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::{Image, Primitive};
    use super::*;

    fn primitive(material: ModelMaterial) -> Primitive {
        Primitive::new(
            vec![[0.0; 3]; 3],
            vec![[0.0, 1.0, 0.0]; 3],
            vec![[0.0; 2]; 3],
            vec![0, 1, 2],
            material,
        )
    }

    #[test]
    fn a_material_is_reported_once_with_its_texture_in_its_colour() {
        let mut brick = ModelMaterial {
            name: "Brick".to_owned(),
            base_color: [1.0, 0.5, 1.0, 1.0],
            roughness: 0.8,
            ..ModelMaterial::default()
        };
        // Mid grey in sRGB (188) is about half in linear light.
        brick.base_color_texture = Some(Arc::new(Image::new(2, 2, vec![188; 16])));
        let model = Model::from_primitives(vec![
            primitive(brick.clone()),
            primitive(brick),
            primitive(ModelMaterial {
                name: "Leaves".to_owned(),
                alpha_mode: AlphaMode::Mask { cutoff: 0.5 },
                translucency: 0.42,
                ..ModelMaterial::default()
            }),
        ])
        .unwrap();
        let report = LookReport::of(&model);
        assert_eq!(report.materials.len(), 2);
        let brick = &report.materials[0];
        assert!((brick.albedo[0] - 0.497).abs() < 0.01, "{:?}", brick.albedo);
        assert!((brick.albedo[1] - 0.248).abs() < 0.01, "{:?}", brick.albedo);
        assert!(brick.textured && !brick.roughness_map && !brick.see_through);
        let leaves = &report.materials[1];
        assert!(leaves.see_through && leaves.special && !leaves.textured);
    }
}
