//! What a building file (IFC and the like) says about each element it
//! holds, carried beside the `.glb` and given to the imported parts as
//! Attributes (engineering toolkit M10). No converter fills it yet, and
//! the import doesn't read it until one does.

/// One building element: a wall, a slab, a door.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ElementInfo {
    /// The name of the `.glb` node the element became, as the Import
    /// dialog's Objects tab shows it.
    pub node: String,
    /// The file's own lasting ID for it (IFC's GlobalId), which stays the
    /// same when the file is exported again.
    pub id: String,
    /// What it is in the file's terms, such as `IfcWall`.
    pub kind: String,
    /// The storey (level) it stands on, by name, if the file says.
    pub storey: Option<String>,
    /// Its property sets, in the file's order.
    pub properties: Vec<PropertySet>,
}

/// A named group of an element's properties (IFC's `Pset_WallCommon`),
/// each value as text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PropertySet {
    pub name: String,
    pub values: Vec<(String, String)>,
}

impl ElementInfo {
    /// The Attributes the imported part gets, by name: `ElementId`,
    /// `ElementType`, `Storey` and one `<set>_<property>` a property.
    /// Names hold only letters, digits and underscores (what an Attribute
    /// name may), at most 100 of them; empty values are left out.
    pub fn attributes(&self) -> Vec<(String, String)> {
        let mut attributes = Vec::new();
        let mut add = |name: String, value: &str| {
            if !value.is_empty() {
                attributes.push((attribute_name(&name), value.to_owned()));
            }
        };
        add("ElementId".into(), &self.id);
        add("ElementType".into(), &self.kind);
        if let Some(storey) = &self.storey {
            add("Storey".into(), storey);
        }
        for set in &self.properties {
            for (name, value) in &set.values {
                add(format!("{}_{name}", set.name), value);
            }
        }
        attributes
    }
}

/// `name` with what an Attribute name can't hold made `_`, cut to 100
/// characters, and `_` in front of one that would start with `RBX`.
fn attribute_name(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if out.to_ascii_uppercase().starts_with("RBX") {
        out.insert(0, '_');
    }
    out.truncate(100);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_elements_attributes_are_its_id_type_storey_and_properties() {
        let wall = ElementInfo {
            node: "Wall 1".into(),
            id: "2O2Fr$t4X7Zf8NOew3FLOH".into(),
            kind: "IfcWall".into(),
            storey: Some("Ground Floor".into()),
            properties: vec![PropertySet {
                name: "Pset_WallCommon".into(),
                values: vec![
                    ("FireRating".into(), "REI 60".into()),
                    ("Is External".into(), "true".into()),
                    ("Reference".into(), String::new()),
                ],
            }],
        };
        assert_eq!(
            wall.attributes(),
            [
                ("ElementId", "2O2Fr$t4X7Zf8NOew3FLOH"),
                ("ElementType", "IfcWall"),
                ("Storey", "Ground Floor"),
                ("Pset_WallCommon_FireRating", "REI 60"),
                ("Pset_WallCommon_Is_External", "true"),
            ]
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
        );
    }

    #[test]
    fn attribute_names_keep_to_what_an_attribute_may_be_called() {
        assert_eq!(
            attribute_name("Pset.Fire-Rating (EN)"),
            "Pset_Fire_Rating__EN_"
        );
        assert_eq!(attribute_name("rbxThing"), "_rbxThing");
        assert_eq!(attribute_name(&"a".repeat(140)).len(), 100);
    }
}
