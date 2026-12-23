//! Update Scripts: the project's Lua and block scripts with old names
//! (`docs/research/naming.md`) changed to the names now, as a plan the
//! editor makes as one undo step. The old names keep working, so nothing
//! has to be updated; this only tidies scripts. Nothing here writes.

use axcenity_platform::fs;
use std::path::Path;

use axcenity_blocks_runtime::BlockScript;
use axcenity_core::renames::{self, NameChange};
use serde_json::Value;

use crate::FileWrite;

/// One script file whose names [`plan_script_update`] would change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptUpdate {
    /// The file, relative to the project folder.
    pub path: String,
    /// Each name it changes. A block script's are on line 0.
    pub changes: Vec<NameChange>,
    /// Old names kept because the script declares a variable by that name
    /// or by the name now.
    pub kept: Vec<String>,
    pub before: String,
    pub after: String,
}

/// Everything Update Scripts would change in a project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptUpdatePlan {
    pub updates: Vec<ScriptUpdate>,
    /// Old names kept somewhere, with the file: (`path`, `name`).
    pub kept: Vec<(String, String)>,
    /// Files that couldn't be read or updated, with why.
    pub problems: Vec<String>,
}

impl ScriptUpdatePlan {
    /// How many names the plan changes.
    pub fn change_count(&self) -> usize {
        self.updates.iter().map(|update| update.changes.len()).sum()
    }

    /// The file writes that make the plan, for one undo step.
    pub fn files(&self) -> Vec<FileWrite> {
        self.updates
            .iter()
            .map(|update| FileWrite {
                path: update.path.clone(),
                before: Some(update.before.clone().into_bytes()),
                after: Some(update.after.clone().into_bytes()),
            })
            .collect()
    }
}

/// What Update Scripts would change in the project in `folder`: every
/// script in `scripts/` and every script file under `objects/`, as saved.
pub fn plan_script_update(folder: &Path) -> ScriptUpdatePlan {
    let mut problems = Vec::new();
    let files = crate::asset_refs::script_files(folder)
        .into_iter()
        .filter_map(|path| match fs::read_to_string(folder.join(&path)) {
            Ok(text) => Some((path, text)),
            Err(err) => {
                problems.push(format!("Could not read `{path}`: {err}."));
                None
            }
        });
    let mut plan = plan_script_update_of(files.collect::<Vec<_>>());
    plan.problems.splice(0..0, problems);
    plan
}

/// What Update Scripts would change in `files`, each a script's path
/// (`.lua` or `.blocks.json`) and its text, such as the editor has them.
pub fn plan_script_update_of(
    files: impl IntoIterator<Item = (String, String)>,
) -> ScriptUpdatePlan {
    let mut plan = ScriptUpdatePlan::default();
    for (path, text) in files {
        let updated = if crate::is_block_script(&path) {
            update_block_script(&text)
        } else {
            let update = renames::update_lua(&text);
            Ok((update.source, update.changes, update.kept))
        };
        match updated {
            Ok((after, changes, kept)) => {
                plan.kept
                    .extend(kept.iter().map(|name| (path.clone(), name.clone())));
                if !changes.is_empty() && after != text {
                    plan.updates.push(ScriptUpdate {
                        path,
                        changes,
                        kept,
                        before: text,
                        after,
                    });
                }
            }
            Err(err) => plan
                .problems
                .push(format!("Left `{path}` as it is: {err}.")),
        }
    }
    plan
}

/// The block script `text` with the names now, written as block scripts
/// are saved, with what changed and the old names kept.
pub fn update_block_script(text: &str) -> Result<(String, Vec<NameChange>, Vec<String>), String> {
    let mut value: Value =
        serde_json::from_str(text).map_err(|err| format!("could not read it: {err}"))?;
    let mut changes = Vec::new();
    let mut kept = Vec::new();
    update_value(&mut value, &mut changes, &mut kept);
    if changes.is_empty() {
        return Ok((text.to_owned(), changes, kept));
    }
    let script: BlockScript = serde_json::from_value(value).map_err(|err| err.to_string())?;
    let after = serde_json::to_string_pretty(&script).map_err(|err| err.to_string())?;
    Ok((after, changes, kept))
}

/// Lua kept word for word in a block (`code`), and the parts of a Luau
/// block written as Lua (`params: T`, `-> T`, `<T>`, `:: T`).
const LUA_KEYS: &[&str] = &["code", "params", "returns", "generics", "annotation"];

/// Keys of the blocks' object slots (`ObjectRef`s), each saved as a dotted
/// path under the Workspace when it holds one.
const OBJECT_KEYS: &[&str] = &[
    "agent",
    "animation",
    "animator",
    "button",
    "checkpoint",
    "controller",
    "detector",
    "element",
    "follower",
    "ignore",
    "ik_control",
    "layout",
    "parent",
    "part",
    "player",
    "prompt",
    "ragdoll",
    "remote",
    "seat",
    "sequence",
    "sound",
    "spline",
    "target",
    "tween",
    "widget",
];

fn update_value(value: &mut Value, changes: &mut Vec<NameChange>, kept: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            let kind = map
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            for (key, item) in map.iter_mut() {
                let Value::String(text) = item else {
                    update_value(item, changes, kept);
                    continue;
                };
                let new = if LUA_KEYS.contains(&key.as_str()) {
                    let update = renames::update_lua(text);
                    for name in update.kept {
                        if !kept.contains(&name) {
                            kept.push(name);
                        }
                    }
                    changes.extend(
                        update
                            .changes
                            .into_iter()
                            .map(|change| NameChange { line: 0, ..change }),
                    );
                    *text = update.source;
                    continue;
                } else {
                    block_string_now(&kind, key, text)
                };
                if let Some(new) = new.filter(|new| new != text) {
                    changes.push(NameChange {
                        line: 0,
                        old: std::mem::replace(text, new.clone()),
                        new,
                    });
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                update_value(item, changes, kept);
            }
        }
        _ => {}
    }
}

/// The name now of the string `text` under `key` in a block or value of
/// type `kind`, where the key says what it names.
fn block_string_now(kind: &str, key: &str, text: &str) -> Option<String> {
    let child = |name: &str| {
        renames::CHILDREN
            .iter()
            .find(|(old, _)| *old == name)
            .map(|&(_, new)| new)
    };
    match (kind, key) {
        (_, "class") => renames::class(text).map(|class| class.as_str().to_owned()),
        // `event` is also a BindableEvent's path; only a whole old member
        // name changes.
        (_, "property" | "method" | "event") => renames::any_member(text).map(str::to_owned),
        // A dotted path under the Workspace, such as `Player.Humanoid`: an
        // `ObjectRef` is saved as its path.
        _ if (kind == "object_path" && key == "path") || OBJECT_KEYS.contains(&key) => {
            let parts: Vec<&str> = text.split('.').collect();
            parts.iter().any(|part| child(part).is_some()).then(|| {
                parts
                    .iter()
                    .map(|part| child(part).unwrap_or(part))
                    .collect::<Vec<_>>()
                    .join(".")
            })
        }
        ("wait_for_child", "name") => child(text).map(str::to_owned),
        ("variable", "name") => renames::global(text).map(str::to_owned),
        ("text", "value") if text == "leaderstats" => Some("scoreboard".to_owned()),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
