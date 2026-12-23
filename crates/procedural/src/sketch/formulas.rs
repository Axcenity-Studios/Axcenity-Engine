//! Parameters and formulas (sketch modeling, stage 5): a sketch item's
//! `Formulas` setting, one line a setting (`Distance = Height * 2`,
//! `Size.X = Width - 2 * Wall`), worked out from parameters, the number
//! attributes of the item or any of its ancestors (the nearest wins), and
//! written into the settings before anything is made from them. Change a
//! parameter (in Properties, or `SetAttribute` from a script) and every
//! setting worked out from it follows, on every device.

use std::collections::HashMap;

use axcenity_core::formula::{self, Problem};
use axcenity_core::{ClassName, InstanceId, Value, World};

/// The classes that have a Formulas setting.
pub const FORMULA_CLASSES: [ClassName; 8] = [
    ClassName::Sketch,
    ClassName::SketchProfile,
    ClassName::SketchPoint,
    ClassName::Extrude,
    ClassName::SketchHole,
    ClassName::Sweep,
    ClassName::Revolve,
    ClassName::Loft,
];

/// The closest a value set by a formula may already be and be left alone.
const SAME: f64 = 1e-9;

/// One line of a Formulas setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Formula {
    /// The setting it sets, such as `Distance` or `Size`.
    pub property: String,
    /// The axis of a Vector2 or Vector3 it sets (0 X, 1 Y, 2 Z), or `None`
    /// for a number.
    pub axis: Option<usize>,
    /// The math, such as `Height * 2`.
    pub math: String,
}

impl Formula {
    /// What the line names: `Size.X` or `Distance`.
    pub fn target(&self) -> String {
        match self.axis {
            Some(axis) => format!("{}.{}", self.property, ["X", "Y", "Z"][axis]),
            None => self.property.clone(),
        }
    }
}

/// The lines of a Formulas setting, each read as a formula or why it
/// can't be. Blank lines and lines starting `--` (notes) are skipped.
pub fn read(text: &str) -> Vec<Result<Formula, String>> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("--"))
        .map(|line| {
            let (target, math) = line
                .split_once('=')
                .ok_or_else(|| format!("`{line}` needs a setting, `=`, then math"))?;
            let (target, math) = (target.trim(), math.trim());
            let (property, axis) = match target.rsplit_once('.') {
                Some((property, axis)) => {
                    let axis = match axis.to_ascii_uppercase().as_str() {
                        "X" => 0,
                        "Y" => 1,
                        "Z" => 2,
                        _ => return Err(format!("`{target}` ends in neither .X, .Y nor .Z")),
                    };
                    (property.trim(), Some(axis))
                }
                None => (target, None),
            };
            if property.is_empty() || math.is_empty() {
                return Err(format!("`{line}` needs a setting, `=`, then math"));
            }
            Ok(Formula {
                property: property.to_owned(),
                axis,
                math: math.to_owned(),
            })
        })
        .collect()
}

/// The text of `formulas` without the lines that set `property` (an
/// axis of it when `axis` is given), for when that setting is set by
/// hand. `None` when nothing would go.
pub fn without(formulas: &str, property: &str, axes: &[usize]) -> Option<String> {
    let mut dropped = false;
    let kept: Vec<&str> = formulas
        .lines()
        .filter(|line| {
            let goes = read(line).into_iter().any(|formula| {
                formula.is_ok_and(|f| {
                    f.property == property && f.axis.is_none_or(|axis| axes.contains(&axis))
                })
            });
            dropped |= goes;
            !goes
        })
        .collect();
    dropped.then(|| kept.join("\n"))
}

/// The value of the parameter `name` for `id`: its own number attribute
/// of that name, else its parent's, and so on up.
pub fn parameter(world: &World, id: InstanceId, name: &str) -> Option<f64> {
    let mut at = Some(id);
    while let Some(id) = at {
        let instance = world.get(id)?;
        if let Some(value) = instance.attribute(name).and_then(Value::as_number) {
            return Some(value);
        }
        at = instance.parent();
    }
    None
}

/// Every parameter `id` can use, nearest first, by name.
pub fn parameters(world: &World, id: InstanceId) -> Vec<(String, f64, InstanceId)> {
    let mut seen: Vec<(String, f64, InstanceId)> = Vec::new();
    let mut at = Some(id);
    while let Some(id) = at {
        let Some(instance) = world.get(id) else {
            break;
        };
        for (name, value) in instance.attributes() {
            if let Some(value) = value.as_number()
                && !seen.iter().any(|(n, ..)| n == name)
            {
                seen.push((name.clone(), value, id));
            }
        }
        at = instance.parent();
    }
    seen
}

/// Works out each sketch item's formulas and writes the settings they
/// set, then solves path constraints. A problem is reported once, until it changes or goes.
#[derive(Default)]
pub struct Formulas {
    reported: HashMap<InstanceId, String>,
    /// Path points held by constraints, solved after the formulas.
    constraints: super::constraints::Constraints,
    unsolved: Vec<String>,
}

impl Formulas {
    /// Applies every formula in `world`; returns problems not reported
    /// before.
    pub fn update(&mut self, world: &mut World) -> Vec<String> {
        let mut items: Vec<InstanceId> = FORMULA_CLASSES
            .iter()
            .flat_map(|&class| world.all_of(class))
            .collect();
        // Sketches first, so a sketch moved by a formula is in place for
        // what's made in it (it changes nothing else here, though).
        items.sort_by_key(|&id| world.get(id).map(|i| i.class() != ClassName::Sketch));
        let mut problems = Vec::new();
        let mut still: HashMap<InstanceId, String> = HashMap::new();
        for id in items {
            let Some(text) = world
                .get(id)
                .and_then(|i| i.property("Formulas"))
                .and_then(Value::as_str)
                .filter(|t| !t.trim().is_empty())
                .map(str::to_owned)
            else {
                continue;
            };
            let mut why = Vec::new();
            for formula in read(&text) {
                if let Err(problem) = formula.and_then(|f| apply(world, id, &f)) {
                    why.push(problem);
                }
            }
            if why.is_empty() {
                continue;
            }
            let Some(instance) = world.get(id) else {
                continue;
            };
            let message = format!(
                "The formulas of {} `{}` can't all be worked out: {}.",
                instance.class().as_str(),
                instance.name(),
                why.join("; ")
            );
            if self.reported.get(&id) != Some(&message) {
                problems.push(message.clone());
            }
            still.insert(id, message);
        }
        self.reported = still;
        let unsolved = self.constraints.update(world);
        for name in &unsolved {
            if !self.unsolved.contains(name) {
                problems.push(format!(
                    "The constraints of the Path `{name}` can't all hold: it's as near as it can be. Free a Lock, a Length or a Fixed point."
                ));
            }
        }
        self.unsolved = unsolved;
        problems
    }
}

/// Works `formula` out for `id` and sets what it sets, if that changed.
fn apply(world: &mut World, id: InstanceId, formula: &Formula) -> Result<(), String> {
    let target = formula.target();
    let value = formula::evaluate_with(&formula.math, &|name| parameter(world, id, name)).map_err(
        |problem| match problem {
            Problem::Unknown(name) => format!("{target}: there's no parameter named {name}"),
            Problem::NotMath => format!("{target}: `{}` isn't math", formula.math),
        },
    )?;
    let instance = world.get(id).ok_or("it's gone")?;
    let Some(current) = instance.property(&formula.property) else {
        return Err(format!("{target}: it has no setting {}", formula.property));
    };
    let new = match (current, formula.axis) {
        (Value::Number(old), None) => ((old - value).abs() > SAME).then_some(Value::Number(value)),
        (Value::Vector2(v), Some(axis @ (0 | 1))) => {
            let mut v = *v;
            if axis == 0 {
                v.x = value as f32;
            } else {
                v.y = value as f32;
            }
            (Value::Vector2(v) != *current).then_some(Value::Vector2(v))
        }
        (Value::Vector2(_), Some(_)) => {
            return Err(format!("{target}: {} has only X and Y", formula.property));
        }
        (Value::Vector3(v), Some(axis)) => {
            let mut v = *v;
            let slot = match axis {
                0 => &mut v.x,
                1 => &mut v.y,
                _ => &mut v.z,
            };
            *slot = value as f32;
            (Value::Vector3(v) != *current).then_some(Value::Vector3(v))
        }
        (Value::Vector2(_) | Value::Vector3(_), None) => {
            return Err(format!("{target}: name its axis, such as {target}.X"));
        }
        _ => return Err(format!("{target}: it isn't a number setting")),
    };
    if let Some(new) = new {
        world
            .set_property(id, &formula.property, new)
            .map_err(|err| format!("{target}: {err}"))?;
    }
    Ok(())
}
