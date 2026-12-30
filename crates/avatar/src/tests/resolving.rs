//! What parameter values do to the body's shapes.

use crate::fixtures;
use crate::{
    Colour, Description, MaterialValue, PartFit, WornItem, body_shape_weights, parameter_values,
    resolve, span,
};

#[track_caller]
fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-5, "{a} != {b}");
}

#[test]
fn a_span_maps_and_clamps() {
    close(span(0.25, [0.0, 1.0], None), 0.25);
    close(span(1.7, [0.0, 1.0], None), 1.0);
    close(span(-0.4, [0.0, 1.0], None), 0.0);
    // Downwards: slim is the negative side of build.
    close(span(-0.4, [0.0, -1.0], Some([0.0, 1.0])), 0.4);
    close(span(0.5, [0.0, -1.0], Some([0.0, 1.0])), 0.0);
    // A bipolar shape keeps its sign.
    close(span(-0.6, [-1.0, 1.0], None), -0.6);
    // Onto another span.
    close(span(1.0, [0.5, 1.5], Some([0.0, 2.0])), 1.0);
    // An empty span gives its start rather than dividing by zero.
    close(span(3.0, [1.0, 1.0], Some([0.2, 0.9])), 0.2);
}

#[test]
fn parameters_take_their_defaults_clamp_and_keep_to_their_limits() {
    let base = fixtures::base();
    let mut description = Description::new("Ada", "test/body");
    let values = parameter_values(&base, &description);
    assert_eq!(values.len(), base.parameters.len());
    close(values["height"], 1.0);
    close(values["frame"], 0.0);
    description.parameters.insert("build".to_owned(), -3.0);
    description.parameters.insert("fat".to_owned(), 1.0);
    description.parameters.insert("muscle".to_owned(), 1.0);
    description.parameters.insert("unknown".to_owned(), 1.0);
    let values = parameter_values(&base, &description);
    close(values["build"], -1.0);
    // fat + muscle ≤ 1.5: both scaled down in proportion.
    close(values["fat"], 0.75);
    close(values["muscle"], 0.75);
    assert!(!values.contains_key("unknown"));
}

#[test]
fn shapes_take_their_drivers_corners_and_hidden_regions() {
    let base = fixtures::base();
    let library = fixtures::library();
    let mut description = Description::new("Ada", "test/body");
    description.parameters.insert("frame".to_owned(), 0.5);
    description.parameters.insert("fat".to_owned(), 0.4);
    description.parameters.insert("build".to_owned(), -0.3);
    description
        .parameters
        .insert("eye_size_left".to_owned(), -0.5);
    let weights = body_shape_weights(&base, &description, &library);
    close(weights["Frame_Feminine"], 0.5);
    close(weights["Fat"], 0.4);
    close(weights["Heavy"], 0.0);
    close(weights["Slim"], 0.3);
    close(weights["Eye_Size_Left"], -0.5);
    close(weights["Eye_Size_Right"], 0.0);
    close(weights["Feminine_Fat"], 0.2); // 0.5 × 0.4
    close(weights["Mask_Torso"], 0.0); // nothing worn
    // Every shape the manifest names is there, used or not.
    assert_eq!(weights.len(), 9);
    // The T-shirt hides the torso; an item the library lacks is skipped.
    description.items = vec![WornItem::new("test/tee"), WornItem::new("test/cape")];
    let weights = body_shape_weights(&base, &description, &library);
    close(weights["Mask_Torso"], 1.0);
}

fn layer_of<'a>(resolved: &'a crate::Resolved, shape: &str) -> &'a axcenity_assets::IdentityLayer {
    resolved
        .identity
        .layers
        .iter()
        .find(|layer| layer.shapes.iter().any(|(name, _)| name == shape))
        .unwrap_or_else(|| panic!("no layer has `{shape}`"))
}

#[test]
fn a_description_resolves_to_its_body_parts_and_items() {
    let library = fixtures::library();
    let mut description = Description::new("Ada", "test/body");
    description.items = vec![
        WornItem::new("test/hair"),
        WornItem::new("test/tee"),
        WornItem::new("test/watch"),
    ];
    let resolved = resolve(&library, &description).expect("the base is in the library");
    assert_eq!(resolved.base, "test/body");
    assert_eq!(resolved.body.name, "Body");
    assert_eq!(resolved.body.model, "test/Body.glb#Rig/Body");
    assert_eq!(resolved.body.item, None);
    let parts: Vec<(&str, &str)> = resolved
        .parts
        .iter()
        .map(|part| (part.name.as_str(), part.model.as_str()))
        .collect();
    assert_eq!(
        parts,
        [
            // The base model's own parts first, then the items as worn.
            ("Eyes", "test/Body.glb#Rig/Eyes"),
            ("Cards", "test/items/Hair.glb#Cards"),
            ("Tee", "test/items/Tee.glb#Rig/Tee"),
            // A whole file is named after its item.
            ("watch", "test/items/Watch.glb"),
        ]
    );
    assert_eq!(resolved.parts[1].item.as_deref(), Some("test/hair"));
    assert_eq!(resolved.parts[1].slot.as_deref(), Some("hair"));
    assert_eq!(resolved.parts[2].fit, PartFit::Skinned);
    assert_eq!(
        resolved.parts[3].fit,
        PartFit::Socket("LeftWristSocket".to_owned())
    );
    assert!(resolved.problems.is_empty(), "{:?}", resolved.problems);
}

#[test]
fn items_that_cannot_be_worn_are_left_out_and_said() {
    let mut library = fixtures::library();
    let mut other = fixtures::item(fixtures::TEE);
    other.id = "test/tee-two".to_owned();
    library.add_item("test/items/tee-two.item.json", other);
    let mut foreign = fixtures::item(fixtures::TEE);
    foreign.id = "test/foreign".to_owned();
    foreign.bases = vec!["test/other-body".to_owned()];
    library.add_item("test/items/foreign.item.json", foreign);
    let mut description = Description::new("Ada", "test/body");
    description.items = vec![
        WornItem::new("test/tee"),
        WornItem::new("test/cape"),
        WornItem::new("test/foreign"),
        // The top slot holds one item: the later one is worn.
        WornItem::new("test/tee-two"),
        // The wrist slot holds several.
        WornItem::new("test/watch"),
        WornItem::new("test/watch"),
    ];
    let resolved = resolve(&library, &description).unwrap();
    let items: Vec<&str> = resolved
        .parts
        .iter()
        .filter_map(|part| part.item.as_deref())
        .collect();
    assert_eq!(items, ["test/tee-two", "test/watch", "test/watch"]);
    let said: Vec<&str> = resolved
        .problems
        .iter()
        .map(|problem| problem.at.as_str())
        .collect();
    assert_eq!(said, ["items[0]", "items[1]", "items[2]"]);
    // An unknown base can't be resolved at all.
    let nobody = Description::new("Ada", "test/nobody");
    assert_eq!(resolve(&library, &nobody).unwrap_err().at, "base");
}

#[test]
fn bones_attributes_and_materials_take_the_same_spans_as_shapes() {
    let library = fixtures::library();
    let mut description = Description::new("Ada", "test/body");
    description.parameters.insert("frame".to_owned(), 0.5);
    description.parameters.insert("height".to_owned(), 1.2);
    description.parameters.insert("tone".to_owned(), -0.4);
    let resolved = resolve(&library, &description).unwrap();
    // Offsets scale with the mapped weight; scales go from 1 toward theirs.
    let hips = &resolved.bones["Hips"];
    close(hips.offset[1], 0.035);
    close(hips.offset[2], 0.005);
    close(hips.scale, 1.0);
    let eye = &resolved.bones["LeftEye"];
    assert_eq!(eye.offset, [0.0; 3]);
    close(eye.scale, 1.06);
    close(resolved.attributes["BodyHeight"], 1.2);
    let MaterialValue::Number(melanin) = resolved.materials["Skin"]["melanin"] else {
        panic!("melanin is a number");
    };
    close(melanin, -0.4);
    // The description's own values go over what parameters drive, and
    // values no parameter drives are kept.
    description.materials.insert(
        "Skin".to_owned(),
        [
            ("melanin".to_owned(), MaterialValue::Number(0.25)),
            (
                "tint".to_owned(),
                MaterialValue::Colour(Colour::parse("#ffeedd").unwrap()),
            ),
        ]
        .into(),
    );
    let resolved = resolve(&library, &description).unwrap();
    assert_eq!(
        resolved.materials["Skin"]["melanin"],
        MaterialValue::Number(0.25)
    );
    assert!(resolved.materials["Skin"].contains_key("tint"));
    // At their defaults nothing is driven: a bone that doesn't move isn't
    // listed, and an attribute at its neutral 1 still is (it's set back).
    let plain = resolve(&library, &Description::new("Ada", "test/body")).unwrap();
    assert!(plain.bones.is_empty(), "{:?}", plain.bones);
    close(plain.attributes["BodyHeight"], 1.0);
}

#[test]
fn the_identity_has_a_layer_per_cause_so_each_mesh_reseats_or_is_carried() {
    let library = fixtures::library();
    let mut description = Description::new("Ada", "test/body");
    description.parameters.insert("frame".to_owned(), 1.0);
    description.parameters.insert("fat".to_owned(), 0.5);
    description.items = vec![WornItem::new("test/tee")];
    let resolved = resolve(&library, &description).unwrap();
    // The frame's layer: its shape and its bones together.
    let frame = layer_of(&resolved, "Frame_Feminine");
    assert_eq!(frame.shapes, [("Frame_Feminine".to_owned(), 1.0)]);
    let bones: Vec<&str> = frame.bones.iter().map(|bone| bone.bone.as_str()).collect();
    assert_eq!(bones, ["Hips", "LeftEye"]);
    // A corner is its own layer, with no bones.
    let corner = layer_of(&resolved, "Feminine_Fat");
    assert_eq!(corner.shapes, [("Feminine_Fat".to_owned(), 0.5)]);
    assert!(corner.bones.is_empty());
    // A hidden region's mask is baked at 1, a shown one's at 0.
    assert_eq!(layer_of(&resolved, "Mask_Torso").shapes[0].1, 1.0);
    // Every shape the manifest names is an identity shape, used or not,
    // and the layers add up to the body's shape weights.
    let mut summed: std::collections::BTreeMap<String, f32> = Default::default();
    for (name, weight) in resolved.identity.layers.iter().flat_map(|l| &l.shapes) {
        *summed.entry(name.clone()).or_default() += weight;
    }
    assert_eq!(summed, resolved.shapes);
    assert_eq!(
        resolved.shapes,
        body_shape_weights(&fixtures::base(), &description, &library)
    );
    // The same description gives the same identity key.
    let again = resolve(&library, &description).unwrap();
    assert_eq!(again.identity.key(), resolved.identity.key());
    description.parameters.insert("fat".to_owned(), 0.6);
    let changed = resolve(&library, &description).unwrap();
    assert_ne!(changed.identity.key(), resolved.identity.key());
}

#[test]
fn a_worn_items_values_go_over_its_variants() {
    let library = fixtures::library();
    let mut description = Description::new("Ada", "test/body");
    let mut tee = WornItem::new("test/tee");
    tee.variant = Some("navy".to_owned());
    description.items = vec![tee.clone()];
    let resolved = resolve(&library, &description).unwrap();
    let navy = MaterialValue::Colour(Colour::parse("#1a2340").unwrap());
    assert_eq!(resolved.parts[1].materials["Shirt"]["tint"], navy);
    tee.materials.insert(
        "Shirt".to_owned(),
        [("roughness_scale".to_owned(), MaterialValue::Number(1.2))].into(),
    );
    description.items = vec![tee];
    let resolved = resolve(&library, &description).unwrap();
    assert_eq!(resolved.parts[1].materials["Shirt"]["tint"], navy);
    assert_eq!(
        resolved.parts[1].materials["Shirt"]["roughness_scale"],
        MaterialValue::Number(1.2)
    );
}

/// ADR-0045: what is worn over a garment hides it. The body leaves out
/// the skin under every worn garment's cover map; a garment leaves out
/// its cloth under the cover maps of the garments worn over it, by layer
/// and then by slot (a top over the bottoms of its layer), never under
/// its own or one worn beneath it.
#[test]
fn a_garment_is_hidden_under_the_ones_worn_over_it() {
    let mut library = fixtures::rich_library();
    // The tee, the skirt and the hood each with a cover map beside
    // their manifest; the watch (no garment) with none.
    for (id, file, map) in [
        ("test/tee", "tee", "Tee.cover.png"),
        ("test/skirt", "skirt", "Skirt.cover.png"),
        ("test/hood", "hood", "Hood.cover.png"),
    ] {
        let mut item = library.item(id).expect("in the fixtures").clone();
        item.cover_map = Some(map.to_owned());
        assert!(item.validate().is_empty(), "{:?}", item.validate());
        library.add_item(format!("test/items/{file}.item.json"), item);
    }
    let mut description = Description::new("Ada", "test/body");
    // Put on outside in: the order worn doesn't decide what is over what.
    for id in ["test/hood", "test/tee", "test/skirt", "test/watch"] {
        description.items.push(WornItem::new(id));
    }
    let resolved = resolve(&library, &description).expect("it resolves");
    assert!(resolved.problems.is_empty(), "{:?}", resolved.problems);
    let covers = |paths: &[String]| -> Vec<String> {
        let mut names: Vec<String> = paths
            .iter()
            .map(|path| path.rsplit('/').next().unwrap_or(path).to_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(
        covers(&resolved.covers),
        ["Hood.cover.png", "Skirt.cover.png", "Tee.cover.png"]
    );
    assert!(
        resolved
            .covers
            .iter()
            .all(|path| path.starts_with("test/items/"))
    );
    let under = |item: &str| {
        let part = resolved
            .parts
            .iter()
            .find(|part| part.item.as_deref() == Some(item))
            .expect("worn");
        covers(&part.under)
    };
    // The skirt (bottoms) is under the tee (a top of its layer) and the
    // hood (outerwear, a layer further out).
    assert_eq!(under("test/skirt"), ["Hood.cover.png", "Tee.cover.png"]);
    assert_eq!(under("test/tee"), ["Hood.cover.png"]);
    assert!(under("test/hood").is_empty());
    // An accessory is no garment: nothing hides it.
    assert!(under("test/watch").is_empty());
    assert!(resolved.body.under.is_empty());
    // Nothing is tucked in: the tee hangs over the skirt.
    assert!(
        resolved
            .parts
            .iter()
            .all(|part| part.tucked_into.is_empty())
    );
    // Hung over it, it doesn't wear its tucked-in shape.
    assert!(
        resolved
            .parts
            .iter()
            .all(|part| !part.shapes.contains_key(axcenity_assets::TUCKED_IN_SHAPE))
    );

    // The tee a layer down (0, a top that lies on the body) is worn under
    // the skirt, and is tucked into it: hidden under its cover map whole.
    let mut tee = library.item("test/tee").expect("in the fixtures").clone();
    tee.layer = Some(0);
    library.add_item("test/items/tee.item.json", tee);
    let resolved = resolve(&library, &description).expect("it resolves");
    let part = |item: &str| {
        resolved
            .parts
            .iter()
            .find(|part| part.item.as_deref() == Some(item))
            .expect("worn")
    };
    assert_eq!(
        covers(&part("test/tee").under),
        ["Hood.cover.png", "Skirt.cover.png"]
    );
    assert_eq!(covers(&part("test/tee").tucked_into), ["Skirt.cover.png"]);
    assert_eq!(covers(&part("test/skirt").under), ["Hood.cover.png"]);
    assert!(part("test/skirt").tucked_into.is_empty());
    // ADR-0046: Shrink_Under activates live only when worn under a higher layer.
    assert_eq!(
        part("test/tee").shapes.get(crate::fit::SHRINK_UNDER_SHAPE),
        Some(&1.0)
    );
    assert_eq!(
        part("test/skirt")
            .shapes
            .get(crate::fit::SHRINK_UNDER_SHAPE),
        Some(&1.0)
    );
    // Tucked in, the tee wears its tucked-in shape; the skirt isn't.
    assert_eq!(
        part("test/tee")
            .shapes
            .get(axcenity_assets::TUCKED_IN_SHAPE),
        Some(&1.0)
    );
    assert_eq!(
        part("test/skirt")
            .shapes
            .get(axcenity_assets::TUCKED_IN_SHAPE),
        None
    );
    // Nothing is over the hood, so it names no shape of its own and wears
    // the body's identity.
    assert_eq!(
        part("test/hood").shapes.get(crate::fit::SHRINK_UNDER_SHAPE),
        None
    );
}

/// A slot can say another slot's item takes its own off the character
/// (`Slot::hidden_by`, the human base's cut underwear under a top or a
/// bottom): it stays worn, with no problem, but has no part, hides no
/// region and covers nothing; it is drawn again when the other goes.
#[test]
fn an_item_in_a_slot_hidden_by_another_is_worn_but_not_drawn() {
    let mut library = fixtures::rich_library();
    let mut base = fixtures::rich_base();
    let top = base.slots.iter_mut().find(|slot| slot.id == "top").unwrap();
    top.hidden_by = vec!["outerwear".to_owned()];
    assert!(base.validate().is_empty(), "{:?}", base.validate());
    library.add_base("test/Body.base.json", base);
    let mut tee = library.item("test/tee").expect("in the fixtures").clone();
    tee.cover_map = Some("Tee.cover.png".to_owned());
    library.add_item("test/items/tee.item.json", tee);

    let mut description = Description::new("Ada", "test/body");
    description.items.push(WornItem::new("test/tee"));
    let alone = resolve(&library, &description).expect("it resolves");
    let drawn = |resolved: &crate::Resolved, id: &str| {
        resolved
            .parts
            .iter()
            .any(|part| part.item.as_deref() == Some(id))
    };
    assert!(drawn(&alone, "test/tee"));
    assert!(alone.hidden_regions.contains(&"torso".to_owned()));
    assert_eq!(alone.covers.len(), 1);

    description.items.push(WornItem::new("test/hood"));
    let under = resolve(&library, &description).expect("it resolves");
    assert!(under.problems.is_empty(), "{:?}", under.problems);
    assert!(drawn(&under, "test/hood"));
    assert!(!drawn(&under, "test/tee"));
    assert!(!under.hidden_regions.contains(&"torso".to_owned()));
    assert!(under.covers.is_empty(), "{:?}", under.covers);
}

#[test]
fn garments_are_worn_in_order_of_layer_then_slot() {
    let order = |text: &str| fixtures::item(text).wearing_order();
    assert!(order(fixtures::SKIRT) < order(fixtures::TEE));
    assert!(order(fixtures::TEE) < order(fixtures::HOOD));
    assert_eq!(order(fixtures::WATCH), None);
    assert_eq!(order(fixtures::HAIR), None);
    // A layer counts before a slot: bottoms of the mid layer (overalls)
    // go over a top of the base layer.
    let mut overalls = fixtures::item(fixtures::SKIRT);
    overalls.layer = Some(2);
    assert!(overalls.wearing_order() > order(fixtures::TEE));
}

/// Three skins for the test body: by frame (0 or 1) and by tone (-1 to 1).
fn skins() -> Vec<crate::MaterialMap> {
    let map = |file: &str, frame: f32, tone: f32| crate::MaterialMap {
        material: "Skin".to_owned(),
        colour_map: file.to_owned(),
        at: [("frame".to_owned(), frame), ("tone".to_owned(), tone)].into(),
        blend: None,
    };
    vec![
        map("skins/light_masculine.jpg", 0.0, -1.0),
        map("skins/light_feminine.jpg", 1.0, -1.0),
        map("skins/dark_masculine.jpg", 0.0, 1.0),
    ]
}

/// ADR-0048: of the colour maps a base offers for a material, a character
/// draws the one made nearest its values, as a library path; a base with
/// none draws its model file's own.
#[test]
fn a_material_draws_the_colour_map_nearest_the_characters_values() {
    let mut library = fixtures::library();
    let mut description = Description::new("Ada", "test/body");
    let resolved = resolve(&library, &description).expect("it resolves");
    assert!(resolved.colour_maps.is_empty(), "the file's own");

    let mut base = fixtures::base();
    base.material_maps = skins();
    assert_eq!(base.validate(), Vec::new());
    library.add_base("test/Body.base.json", base);
    assert_eq!(library.validate(), Vec::new());
    let skin = |description: &Description| {
        let resolved = resolve(&library, description).expect("it resolves");
        assert_eq!(resolved.colour_maps.len(), 1, "only Skin has maps");
        resolved.colour_maps["Skin"].clone()
    };
    // The defaults (frame 0, tone 0) are as near the light masculine skin
    // as the dark one: the first of equals.
    assert_eq!(skin(&description), "test/skins/light_masculine.jpg");
    description.parameters.insert("tone".to_owned(), 0.2);
    assert_eq!(skin(&description), "test/skins/dark_masculine.jpg");
    description.parameters.insert("tone".to_owned(), -0.6);
    description.parameters.insert("frame".to_owned(), 0.7);
    assert_eq!(skin(&description), "test/skins/light_feminine.jpg");
    // No dark feminine skin was made. A distance is a share of the
    // parameter's range, so a character at frame 1 and tone 0.9 is 0.95
    // of `tone` from the light feminine skin and the whole of `frame`
    // from the dark masculine one: the light feminine skin is nearer.
    description.parameters.insert("tone".to_owned(), 0.9);
    description.parameters.insert("frame".to_owned(), 1.0);
    assert_eq!(skin(&description), "test/skins/light_feminine.jpg");
    description.parameters.insert("frame".to_owned(), 0.6);
    assert_eq!(skin(&description), "test/skins/dark_masculine.jpg");
}

/// ADR-0048: a map that names a `blend` parameter fades into its
/// neighbour along it, the one at the same values of every other
/// parameter, on the side the character's value lies; without one, or
/// with no neighbour there, one map gives way to the next at once.
#[test]
fn a_colour_map_fades_toward_its_neighbour_along_its_blend_parameter() {
    let mut base = fixtures::base();
    base.material_maps = skins();
    let values = |frame: f32, tone: f32| -> std::collections::BTreeMap<String, f32> {
        [("frame".to_owned(), frame), ("tone".to_owned(), tone)].into()
    };
    let toward = |base: &crate::BaseManifest, frame: f32, tone: f32| {
        let values = values(frame, tone);
        let nearest = base.material_maps_for(&values)["Skin"];
        base.material_blend_for(nearest, &values)
            .map(|(map, amount)| (map.colour_map.clone(), amount))
    };
    assert_eq!(toward(&base, 0.0, -0.5), None, "no map names a blend");
    for map in &mut base.material_maps {
        map.blend = Some("tone".to_owned());
    }
    assert_eq!(base.validate(), Vec::new());
    // Light masculine at tone -1, dark masculine at 1: a quarter of the
    // way is a quarter of the dark one.
    let (other, amount) = toward(&base, 0.0, -0.5).expect("between two");
    assert_eq!(other, "skins/dark_masculine.jpg");
    close(amount, 0.25);
    assert_eq!(toward(&base, 0.0, -1.0), None, "at its own value");
    // Past the middle the dark one is the nearest and fades to the light.
    let (other, amount) = toward(&base, 0.0, 0.5).expect("between two");
    assert_eq!(other, "skins/light_masculine.jpg");
    close(amount, 0.25);
    // The light feminine skin has no dark neighbour on its frame.
    assert_eq!(toward(&base, 1.0, -0.5), None);
    // A blend along a parameter the map isn't at is a mistake.
    base.material_maps[0].blend = Some("height".to_owned());
    assert_eq!(base.validate().len(), 1, "{:?}", base.validate());

    // Resolving gives the second map as a library path with its share.
    let mut library = fixtures::library();
    let mut base = fixtures::base();
    base.material_maps = skins();
    for map in &mut base.material_maps {
        map.blend = Some("tone".to_owned());
    }
    library.add_base("test/Body.base.json", base);
    let mut description = Description::new("Ada", "test/body");
    description.parameters.insert("tone".to_owned(), 0.6);
    let resolved = resolve(&library, &description).expect("it resolves");
    assert_eq!(
        resolved.colour_maps["Skin"],
        "test/skins/dark_masculine.jpg"
    );
    let (other, amount) = &resolved.colour_blends["Skin"];
    assert_eq!(other, "test/skins/light_masculine.jpg");
    close(*amount, 0.2);
}

/// An item the library no longer has is worn as the items that say they
/// replace it (the human base's outfits, split into their pieces on
/// 2026-12-23): in its place, each once, with the old item's material
/// values for the materials of the same name. An unknown item nothing
/// replaces stays; a library that still has the item changes nothing.
#[test]
fn a_replaced_item_is_worn_as_what_replaces_it() {
    let mut library = fixtures::rich_library();
    for id in ["test/tee", "test/skirt"] {
        let mut piece = library.item(id).expect("in the fixtures").clone();
        piece.replaces = vec!["test/outfit".to_owned()];
        library.add_item(format!("test/items/{id}.item.json"), piece);
    }
    assert!(
        library
            .validate()
            .iter()
            .all(|p| !p.at.contains("replaces"))
    );
    let mut description = Description::new("Ada", "test/body");
    description.items.push(WornItem::new("test/hair"));
    let mut outfit = WornItem::new("test/outfit");
    outfit
        .materials
        .insert("Cloth".to_owned(), Default::default());
    outfit.variant = Some("navy".to_owned());
    description.items.push(outfit);
    description.items.push(WornItem::new("test/gone"));
    description.items.push(WornItem::new("test/tee"));

    let mut upgraded = description.clone();
    assert!(library.replace_items(&mut upgraded));
    let ids: Vec<&str> = upgraded.items.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["test/hair", "test/skirt", "test/tee", "test/gone"]);
    assert!(upgraded.items[1].materials.contains_key("Cloth"));
    assert!(upgraded.items[1].variant.is_none());
    assert!(
        upgraded.items[2].materials.is_empty(),
        "the tee has no `Cloth`"
    );
    assert!(
        !library.replace_items(&mut upgraded),
        "nothing left to replace"
    );

    let resolved = resolve(&library, &description).expect("it resolves");
    for id in ["test/tee", "test/skirt"] {
        assert!(
            resolved
                .parts
                .iter()
                .any(|part| part.item.as_deref() == Some(id)),
            "{id}"
        );
    }

    // The library still has the old item: it is worn as it was, and the
    // check says nothing would replace it.
    library.add_item("test/items/outfit.item.json", {
        let mut old = fixtures::item(fixtures::DRESS);
        old.id = "test/outfit".to_owned();
        old
    });
    let mut kept = description.clone();
    kept.items.retain(|w| w.id != "test/tee");
    assert!(!library.replace_items(&mut kept));
    assert!(
        library
            .validate()
            .iter()
            .any(|p| p.at.contains("replaces") && p.message.contains("test/outfit"))
    );
}
