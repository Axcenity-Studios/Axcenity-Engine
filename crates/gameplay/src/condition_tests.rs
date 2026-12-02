use super::*;
use axcenity_core::ClassName;

fn model(world: &mut World) -> InstanceId {
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    model
}

fn number(world: &mut World, id: InstanceId, name: &str, n: f64) {
    world
        .set_attribute(id, name, Some(Value::Number(n)))
        .unwrap();
}

#[test]
fn tags_and_attributes_combine_with_all_any_and_not() {
    let mut world = World::new();
    let mage = model(&mut world);
    number(&mut world, mage, "Mana", 30.0);
    world
        .set_attribute(mage, "Class", Some(Value::String("Mage".to_owned())))
        .unwrap();
    let condition = Condition::parse(
        r#"{ "all": [
            { "tag": "Status", "not": true },
            { "attribute": "Mana", "atLeast": 20 },
            { "any": [
                { "attribute": "Class", "equals": "Mage" },
                { "attribute": "Class", "equals": "Priest" }
            ] }
        ] }"#,
    )
    .unwrap();
    assert_eq!(condition.check(&world, mage, None), Ok(()));

    world.add_tag(mage, "Status.Stunned").unwrap();
    assert_eq!(
        condition.check(&world, mage, None),
        Err("it has the tag Status".to_owned())
    );
    world.remove_tag(mage, "Status.Stunned").unwrap();

    number(&mut world, mage, "Mana", 10.0);
    assert_eq!(
        condition.check(&world, mage, None),
        Err("its Mana is 10, below 20".to_owned())
    );
}

#[test]
fn a_missing_number_counts_as_zero_and_other_reads_the_second_model() {
    let mut world = World::new();
    let buyer = model(&mut world);
    let keeper = model(&mut world);
    world.add_tag(keeper, "Shop.Open").unwrap();
    let at_most = Condition::parse(r#"{ "attribute": "Debt", "atMost": 0 }"#).unwrap();
    assert_eq!(at_most.check(&world, buyer, None), Ok(()));

    let open = Condition::parse(r#"{ "tag": "Shop", "of": "other" }"#).unwrap();
    assert_eq!(open.check(&world, buyer, Some(keeper)), Ok(()));
    assert_eq!(
        open.check(&world, buyer, None),
        Err("it reads the other, and none was given".to_owned())
    );
    assert_eq!(
        open.check(&world, keeper, Some(buyer)),
        Err("the other hasn't the tag Shop".to_owned())
    );
}

#[test]
fn a_bad_condition_says_which_part_is_wrong() {
    let error = |text| Condition::parse(text).unwrap_err();
    assert!(error("{").starts_with("isn't JSON"));
    assert_eq!(
        error(r#"{ "attribute": "Mana" }"#),
        "the attribute Mana needs `atLeast`, `atMost` or `equals`"
    );
    assert_eq!(
        error(r#"{ "colour": "red" }"#),
        "a condition needs one of all, any, not, tag, attribute, faction or relation; this one has colour"
    );
    assert_eq!(
        error(r#"{ "all": { "tag": "A" } }"#),
        r#"`all` is a list of conditions, not {"tag":"A"}"#
    );
    assert_eq!(
        error(r#"{ "tag": "A", "of": "them" }"#),
        r#"`of` is "subject" or "other", not "them""#
    );
}

#[test]
fn scripts_check_a_condition_given_as_text_or_a_table() {
    use axcenity_script::OutputKind;
    let mut world = World::new();
    let hero = model(&mut world);
    world.set_name(hero, "Hero").unwrap();
    number(&mut world, hero, "Mana", 5.0);
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let mut runtime = crate::script_runtime();
    runtime.start_script(
        &mut world,
        script,
        "scripts/Check.server.lua",
        r#"
local gameplay = game:GetService("GameplayService")
print(gameplay:Check('{"attribute": "Mana", "atLeast": 20}', world.Hero))
print(gameplay:Check({ all = { { tag = "Status", ["not"] = true }, { attribute = "Mana", atMost = 5 } } }, world.Hero))
print(pcall(function() return gameplay:Check({ colour = "red" }, world.Hero) end))
"#,
    );
    let lines: Vec<String> = runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text.replace('\t', " "),
            _ => format!("{:?}: {}", line.kind, line.text),
        })
        .collect();
    assert_eq!(lines[0], "false its Mana is 5, below 20");
    assert_eq!(lines[1], "true");
    assert!(
        lines[2].starts_with("false") && lines[2].contains("a condition needs one of"),
        "{lines:?}"
    );
}
