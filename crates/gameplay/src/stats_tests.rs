use super::*;

fn setup() -> (World, InstanceId, Place, InstanceId, InstanceId) {
    let mut world = World::new();
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    world
        .set_attribute(model, "Strength", Some(Value::Number(10.0)))
        .unwrap();
    let buff = world.create(ClassName::Effect).unwrap();
    let curse = world.create(ClassName::Effect).unwrap();
    let place = Place::Attribute(model, "Strength".to_owned());
    (world, model, place, buff, curse)
}

fn attribute(world: &World, id: InstanceId, name: &str) -> Option<f64> {
    world
        .get(id)
        .unwrap()
        .attribute(name)
        .and_then(Value::as_number)
}

#[test]
fn add_and_multiply_come_off_in_either_order_and_give_the_base_back() {
    for buff_first in [true, false] {
        let (mut world, model, place, buff, curse) = setup();
        let mut stats = Stats::default();
        stats.set_modifier(&mut world, &place, buff, Modify::Add(5.0));
        stats.set_modifier(&mut world, &place, curse, Modify::Multiply(0.5));
        // (10 + 5) × 0.5, whichever came first.
        assert_eq!(read(&world, &place), Some(7.5));
        assert_eq!(attribute(&world, model, "StrengthBase"), Some(10.0));
        let (first, second) = if buff_first {
            (buff, curse)
        } else {
            (curse, buff)
        };
        stats.remove_modifier(&mut world, &place, first);
        let expected = if buff_first { 5.0 } else { 15.0 };
        assert_eq!(read(&world, &place), Some(expected));
        stats.remove_modifier(&mut world, &place, second);
        assert_eq!(read(&world, &place), Some(10.0));
        // The saved base goes with the last modifier.
        assert_eq!(attribute(&world, model, "StrengthBase"), None);
    }
}

#[test]
fn another_write_changes_the_base_and_override_wins() {
    let (mut world, model, place, buff, curse) = setup();
    let mut stats = Stats::default();
    stats.set_modifier(&mut world, &place, buff, Modify::Add(50.0));
    assert_eq!(read(&world, &place), Some(60.0));
    // A cost of 20 spent from the current value.
    write(&mut world, &place, 40.0);
    stats.sync(&mut world);
    assert_eq!(stats.base(&world, &place), Some(-10.0));
    assert_eq!(attribute(&world, model, "StrengthBase"), Some(-10.0));
    stats.set_modifier(&mut world, &place, curse, Modify::Override(1.0));
    assert_eq!(read(&world, &place), Some(1.0));
    assert_eq!(attribute(&world, model, "StrengthBase"), Some(-10.0));
    stats.remove_modifier(&mut world, &place, curse);
    assert_eq!(read(&world, &place), Some(40.0));
    stats.remove_modifier(&mut world, &place, buff);
    assert_eq!(read(&world, &place), Some(-10.0));
}

#[test]
fn a_base_set_under_modifiers_shows_through_them() {
    let (mut world, _, place, buff, _) = setup();
    let mut stats = Stats::default();
    stats.set_modifier(&mut world, &place, buff, Modify::Multiply(2.0));
    stats.set_base(&mut world, &place, 12.0);
    assert_eq!(read(&world, &place), Some(24.0));
    assert_eq!(stats.base(&world, &place), Some(12.0));
    // Changing a source's modifier (a new stack) replaces it.
    stats.set_modifier(&mut world, &place, buff, Modify::Multiply(3.0));
    assert_eq!(read(&world, &place), Some(36.0));
    stats.remove_modifier(&mut world, &place, buff);
    assert_eq!(read(&world, &place), Some(12.0));
    // With no modifiers, setting the base sets the value.
    stats.set_base(&mut world, &place, 7.0);
    assert_eq!(read(&world, &place), Some(7.0));
}

#[test]
fn a_world_saved_mid_effect_starts_from_its_saved_base() {
    let (mut world, model, place, buff, _) = setup();
    // As saved: the current value 15 and the base 10 beside it.
    world
        .set_attribute(model, "Strength", Some(Value::Number(15.0)))
        .unwrap();
    world
        .set_attribute(model, "StrengthBase", Some(Value::Number(10.0)))
        .unwrap();
    let mut stats = Stats::default();
    // A player's device reads the replicated base.
    assert_eq!(stats.base(&world, &place), Some(10.0));
    stats.set_modifier(&mut world, &place, buff, Modify::Add(5.0));
    assert_eq!(read(&world, &place), Some(15.0));
    stats.remove_modifier(&mut world, &place, buff);
    assert_eq!(read(&world, &place), Some(10.0));
}
