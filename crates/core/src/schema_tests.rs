use super::*;
use crate::{ClassName, PropertyError, Value, World};

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

#[test]
fn every_enum_property_default_is_a_registered_item() {
    let mut used = Vec::new();
    for class in ClassName::ALL {
        for (name, value) in class.default_properties() {
            let Value::EnumItem(default) = value else {
                continue;
            };
            let items = enum_items(&default.enum_name).unwrap_or_else(|| {
                panic!(
                    "{class}.{name} holds {}, which core::schema doesn't register",
                    default.enum_name
                )
            });
            assert!(
                items.contains(&default.item.as_str()),
                "{class}.{name}'s default {}.{} isn't one of {items:?}",
                default.enum_name,
                default.item
            );
            used.push(default.enum_name);
        }
    }
    // And nothing is registered that no property holds.
    for registered in PROPERTY_ENUMS {
        assert!(
            used.iter().any(|name| name == registered.name),
            "no property holds {}",
            registered.name
        );
    }
}

#[test]
fn enum_names_and_items_are_unique() {
    for (i, e) in PROPERTY_ENUMS.iter().enumerate() {
        assert!(!e.items.is_empty(), "{} has no items", e.name);
        assert!(
            PROPERTY_ENUMS[i + 1..]
                .iter()
                .all(|other| other.name != e.name),
            "{} is registered twice",
            e.name
        );
        for (j, item) in e.items.iter().enumerate() {
            assert!(!e.items[j + 1..].contains(item), "{}.{item} twice", e.name);
        }
    }
}

#[test]
fn check_item_refuses_other_enums_and_unknown_items() {
    let motor = EnumItem {
        enum_name: "ActuatorType".to_owned(),
        item: "Motor".to_owned(),
    };
    assert_eq!(check_item("ActuatorType", &motor), Ok(()));
    assert!(matches!(
        check_item("FracturePattern", &motor),
        Err(EnumItemError::WrongEnum { .. })
    ));
    let rocket = EnumItem {
        item: "Rocket".to_owned(),
        ..motor
    };
    let error = check_item("ActuatorType", &rocket).unwrap_err();
    assert_eq!(
        error.to_string(),
        "ActuatorType has no item `Rocket`; it has None, Motor, Servo"
    );
    // An enum the registry doesn't know is taken as it is.
    let other = EnumItem {
        enum_name: "SomethingNew".to_owned(),
        item: "Anything".to_owned(),
    };
    assert_eq!(check_item("SomethingNew", &other), Ok(()));
}

#[test]
fn set_property_refuses_a_bad_enum_item_and_keeps_the_old_one() {
    let mut world = World::new();
    let hinge = world.create(ClassName::HingeConstraint).unwrap();

    world
        .set_property(hinge, "ActuatorType", item("ActuatorType", "Servo"))
        .unwrap();
    assert!(matches!(
        world.set_property(hinge, "ActuatorType", item("ActuatorType", "Rocket")),
        Err(PropertyError::BadEnumItem { .. })
    ));
    let error = world
        .set_property(hinge, "ActuatorType", item("FracturePattern", "Uniform"))
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "HingeConstraint.ActuatorType: expected an item of ActuatorType, not FracturePattern.Uniform"
    );
    assert_eq!(
        world.get(hinge).unwrap().property("ActuatorType"),
        Some(&item("ActuatorType", "Servo"))
    );
}
