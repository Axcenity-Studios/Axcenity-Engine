use super::*;
use axcenity_locale::{tr, tr_args};

pub(super) fn object_menu(
    ui: &mut egui::Ui,
    path: &mut String,
    filter: Filter,
    objects: &[ObjectInfo],
) {
    let mut any = false;
    egui::ScrollArea::vertical()
        .max_height(280.0)
        .show(ui, |ui| {
            if filter == Filter::Places {
                any = true;
                let text = theme::with_icon(theme::class_icon(ClassName::Workspace), "Workspace");
                if ui.selectable_label(path.is_empty(), text).clicked() {
                    path.clear();
                    ui.close();
                }
            }
            for object in objects.iter().filter(|object| filter.matches(object.class)) {
                any = true;
                let text = theme::with_icon(theme::class_icon(object.class), &object.path);
                if ui.selectable_label(*path == object.path, text).clicked() {
                    *path = object.path.clone();
                    ui.close();
                }
            }
        });
    if !any {
        ui.weak(tr("No objects of this kind in the World yet."));
    }
    ui.separator();
    ui.weak(tr("Or type its path (Model.Part):"));
    ui.text_edit_singleline(path);
}

pub(super) fn property_menu(ui: &mut egui::Ui, name: &mut String, class: Option<ClassName>) {
    let mut names: Vec<&'static str> = match class {
        Some(class) => class
            .default_properties()
            .into_iter()
            .map(|(name, _)| name)
            .collect(),
        None => vec![
            "Position",
            "Transform",
            "LookVector",
            "AssemblyLinearVelocity",
            "Size",
            "Orientation",
            "Color",
            "Anchored",
            "Visible",
        ],
    };
    // Include common runtime spatial/physics properties when the class has a Position.
    if class.is_some() && names.contains(&"Position") {
        for extra in [
            "Transform",
            "LookVector",
            "AssemblyLinearVelocity",
            "Size",
            "Color",
        ] {
            if !names.contains(&extra) {
                names.push(extra);
            }
        }
    }
    egui::ScrollArea::vertical()
        .max_height(280.0)
        .show(ui, |ui| {
            for property in names {
                if ui.selectable_label(name == property, property).clicked() {
                    *name = property.to_owned();
                    ui.close();
                }
            }
        });
    ui.separator();
    ui.text_edit_singleline(name);
}

pub(super) fn variable_menu(ui: &mut egui::Ui, name: &mut String, variables: &[String]) {
    for variable in variables {
        if ui.selectable_label(name == variable, variable).clicked() {
            *name = variable.clone();
            ui.close();
        }
    }
    ui.separator();
    ui.weak(tr("Rename:"));
    ui.text_edit_singleline(name);
    if !valid_identifier(name) {
        ui.colored_label(
            ui.visuals().error_fg_color,
            tr("Letters, digits and _ only, not starting with a digit"),
        );
    }
}

/// The names the Animator's controller has of this kind, and a box to type
/// another.
pub(super) fn name_menu(
    ui: &mut egui::Ui,
    name: &mut String,
    kind: NameKind,
    suggestions: &[String],
) {
    for suggestion in suggestions {
        if ui
            .selectable_label(name == suggestion, suggestion)
            .clicked()
        {
            *name = suggestion.clone();
            ui.close();
        }
    }
    if suggestions.is_empty() && kind == NameKind::Child {
        ui.weak(tr("Nothing is in there yet in the editor."));
    } else if suggestions.is_empty() && kind == NameKind::Bindable {
        ui.weak(tr(
            "SharedStorage has no ScriptEvent yet: insert one there.",
        ));
    } else if suggestions.is_empty() && kind == NameKind::Attribute {
        ui.weak(tr(
            "It has no attributes in the editor yet: add one in Properties, or type it.",
        ));
    } else if suggestions.is_empty() && kind == NameKind::Signal {
        ui.weak(tr("Pick the object first to see its events."));
    } else if suggestions.is_empty() && matches!(kind, NameKind::DataTable | NameKind::Column) {
        ui.weak(tr(
            "The project has no data tables yet: make one in the Assets panel.",
        ));
    } else if suggestions.is_empty() {
        ui.weak(tr_args(
            "Its state machine has no {what} yet (or pick the Animator first).",
            &[("what", &kind.what())],
        ));
    }
    ui.separator();
    ui.weak(tr_args(
        "Or type the {what}'s name:",
        &[("what", &kind.what())],
    ));
    ui.text_edit_singleline(name);
}

pub(super) fn key_menu(ui: &mut egui::Ui, key: &mut String) {
    egui::ScrollArea::vertical()
        .max_height(280.0)
        .show(ui, |ui| {
            for code in KeyCode::ALL
                .into_iter()
                .filter(|code| *code != KeyCode::Unknown)
            {
                let name = code.as_str();
                if ui.selectable_label(key == name, name).clicked() {
                    *key = name.to_owned();
                    ui.close();
                }
            }
        });
}
