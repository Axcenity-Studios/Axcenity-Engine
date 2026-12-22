use super::*;
use axcenity_locale::tr;

/// A dialog's title, with an optional line under it.
/// The name over a field in a dialog.
pub(super) fn field_label(ui: &mut egui::Ui, palette: &Palette, text: &str) {
    ui.label(
        RichText::new(text)
            .family(theme::medium_family())
            .size(type_scale::SMALL)
            .color(palette.text_secondary),
    );
    ui.add_space(theme::space::XXS);
}

/// The height kept under the New Project dialog's fields for its status
/// lines: the folder it makes and a one-line error.
const STATUS_LINES_HEIGHT: f32 = 46.0;

/// A problem with what was typed, in red, with what to do about it.
pub(super) fn error_line(ui: &mut egui::Ui, palette: &Palette, error: Option<&str>) {
    if let Some(error) = error {
        ui.add_space(8.0);
        ui.add(
            egui::Label::new(
                RichText::new(theme::with_icon(icons::WARNING_CIRCLE, error)).color(palette.error),
            )
            .wrap(),
        );
    }
}

/// A dialog's buttons at its bottom right: Cancel, and the main one (its
/// icon, label, kind and whether it can be pressed) right of it. Returns
/// whether each was picked.
pub(super) fn dialog_buttons(
    ui: &mut egui::Ui,
    (icon, label, kind, enabled): (&'static str, &str, dialog::Kind, bool),
    enter: dialog::Enter,
) -> (bool, bool) {
    let picked = dialog::buttons(
        ui,
        &[
            dialog::Button::cancel(),
            dialog::Button::new(icon, label, kind).enabled(enabled),
        ],
        enter,
    );
    (picked == Some(1), picked == Some(0))
}

/// How big a template's tile is in the New Project dialog.
pub(super) const TEMPLATE_TILE: egui::Vec2 = vec2(148.0, 128.0);

/// A template to pick in the New Project dialog: its picture (or its icon,
/// for the blank templates), its name and a line of what it is.
pub(super) fn template_choice(
    ui: &mut egui::Ui,
    palette: &Palette,
    template: Template,
    picked: bool,
    picture: Option<&egui::TextureHandle>,
) -> egui::Response {
    tile_choice(
        ui,
        palette,
        (
            template.name(),
            template.description(),
            template_icon(template),
        ),
        picked,
        picture,
    )
}

/// A template's tile in the New Project dialog, by its name, its line of
/// description and the icon shown without a picture: a built-in template
/// ([`template_choice`]) or one of the user's own.
pub(super) fn tile_choice(
    ui: &mut egui::Ui,
    palette: &Palette,
    (name, description, icon): (&str, &str, &'static str),
    picked: bool,
    picture: Option<&egui::TextureHandle>,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(TEMPLATE_TILE, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, picked, name)
    });
    let hover = theme::ease(ui.ctx(), response.id.with("hover"), response.hovered());
    let fill = if picked {
        palette.accent_soft
    } else {
        palette.control.gamma_multiply(hover)
    };
    let stroke = if picked {
        palette.accent
    } else {
        theme::mix(palette.border, palette.border_strong, hover)
    };
    ui.painter().rect(
        rect,
        8,
        fill,
        Stroke::new(1.0_f32, stroke),
        egui::StrokeKind::Inside,
    );
    if response.has_focus() && !picked {
        ui.painter().rect_stroke(
            rect,
            8,
            Stroke::new(1.0_f32, palette.accent),
            egui::StrokeKind::Inside,
        );
    }
    let inner = rect.shrink(5.0);
    let image = Rect::from_min_size(inner.min, vec2(inner.width(), inner.width() * 9.0 / 16.0));
    template_picture(
        ui,
        palette,
        icon,
        image,
        picture,
        CornerRadius::same(5),
        hover,
        egui::Vec2::ZERO,
    );
    let color = if picked {
        palette.accent_text
    } else {
        palette.text_strong
    };
    ui.painter().text(
        pos2(inner.left() + 2.0, image.bottom() + 12.0),
        egui::Align2::LEFT_CENTER,
        name,
        FontId::new(type_scale::BODY, theme::medium_family()),
        color,
    );
    let line = widgets::elided(
        ui,
        description,
        FontId::proportional(type_scale::CAPTION),
        palette.text_weak,
        inner.width() - 4.0,
        1,
    );
    ui.painter().galley(
        pos2(inner.left() + 2.0, image.bottom() + 22.0),
        line,
        palette.text_weak,
    );
    let hint = if description.is_empty() {
        name
    } else {
        description
    };
    response
        .on_hover_text(hint)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A template's picture in `rect`: the built-in screenshot of a genre
/// template, or a tile with the template's icon.
/// A template's picture, or its icon on a tile when it has none. `float`
/// is the hover's parallax: the picture pans inside its frame (zoomed in a
/// little so no edge shows) and the icon drifts, both toward the pointer.
#[allow(clippy::too_many_arguments)]
pub(super) fn template_picture(
    ui: &egui::Ui,
    palette: &Palette,
    icon: &str,
    rect: Rect,
    picture: Option<&egui::TextureHandle>,
    radius: CornerRadius,
    hover: f32,
    float: egui::Vec2,
) {
    match picture {
        Some(texture) => {
            let zoom = 1.0 + 0.06 * hover;
            let half = 0.5 / zoom;
            let room = 0.5 - half;
            let pan = -float / rect.size() / zoom;
            let center = egui::pos2(
                0.5 + pan.x.clamp(-room, room),
                0.5 + pan.y.clamp(-room, room),
            );
            egui::Image::new(texture)
                .corner_radius(radius)
                .uv(Rect::from_center_size(center, vec2(2.0 * half, 2.0 * half)))
                .paint_at(ui, rect);
        }
        None => {
            ui.painter().rect(
                rect,
                radius,
                theme::mix(palette.surface, palette.control_hover, hover),
                Stroke::new(1.0_f32, palette.border),
                egui::StrokeKind::Inside,
            );
            icon_glow(
                ui,
                rect.center() + float * 2.0,
                rect.height() * 0.45,
                hover,
                palette,
            );
            ui.painter().text(
                rect.center() + float * 2.0,
                egui::Align2::CENTER_CENTER,
                icon,
                FontId::proportional(rect.height() * (0.36 + 0.03 * hover)),
                theme::mix(palette.text_secondary, palette.text_strong, hover),
            );
        }
    }
}

pub(super) fn template_icon(template: Template) -> &'static str {
    match template {
        Template::Ground => icons::SQUARE,
        Template::Empty => icons::FILE_DASHED,
        Template::FirstPerson => icons::CROSSHAIR,
        Template::ThirdPerson => icons::PERSON_SIMPLE_RUN,
        Template::Vehicle => icons::CAR_PROFILE,
        Template::TopDown => icons::MAP_TRIFOLD,
        Template::Arena => icons::USERS_THREE,
        Template::VrStarter => icons::VIRTUAL_REALITY,
    }
}

/// How tall a blank template's card is.
pub(super) const BLANK_CARD_HEIGHT: f32 = 92.0;

/// A card to start a new project from a blank template (Ground or
/// Empty): a small drawn scene of what the world starts with, the name and
/// a line about it.
pub(super) fn template_card(ui: &mut egui::Ui, template: Template, width: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, BLANK_CARD_HEIGHT), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, template.name()));
    let palette = theme::palette(ui.ctx());
    let lean = tilt::lean(ui, rect, response.id, response.hovered());
    let hover = lean.hover;
    tilt::leaning(ui, rect, CARD_RADIUS, lean, |ui| {
        card_surface(ui, rect, &response, hover, &palette);
        // The scene, 16:9, inset like a genre card's picture; narrower on a
        // narrow card so the words keep room.
        let height = BLANK_CARD_HEIGHT - 16.0;
        let picture = Rect::from_min_size(
            rect.min + vec2(8.0, 8.0),
            vec2((height * 16.0 / 9.0).min(width * 0.42).round(), height),
        );
        previews::blank_preview(
            ui,
            template,
            picture,
            CornerRadius::same(6),
            hover,
            lean.drift(3.0),
            &palette,
        );
        let left = picture.right() + 16.0;
        let middle = rect.center().y;
        ui.painter().text(
            pos2(left, middle - 12.0),
            egui::Align2::LEFT_CENTER,
            template.name(),
            FontId::new(type_scale::BODY + 0.5, theme::medium_family()),
            palette.text_strong,
        );
        let description = widgets::elided(
            ui,
            template.description(),
            FontId::proportional(type_scale::SMALL),
            palette.text_secondary,
            rect.right() - left - 14.0,
            2,
        );
        ui.painter().galley(
            pos2(left, middle - 1.0),
            description,
            palette.text_secondary,
        );
    });
    response
        .on_hover_text(format!("New project: {}", template.details()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A card to start a new project from a genre template: its picture, its
/// name and what it is.
pub(super) fn game_template_card(
    ui: &mut egui::Ui,
    template: Template,
    picture: Option<&egui::TextureHandle>,
    width: f32,
) -> egui::Response {
    let image_height = (width - 16.0) * 9.0 / 16.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, image_height + 74.0), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, template.name()));
    let palette = theme::palette(ui.ctx());
    let lean = tilt::lean(ui, rect, response.id, response.hovered());
    let hover = lean.hover;
    tilt::leaning(ui, rect, CARD_RADIUS, lean, |ui| {
        card_surface(ui, rect, &response, hover, &palette);
        let image =
            Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(width - 16.0, image_height));
        template_picture(
            ui,
            &palette,
            template_icon(template),
            image,
            picture,
            CornerRadius::same(6),
            hover,
            lean.drift(4.0),
        );
        let left = rect.left() + 12.0;
        ui.painter().text(
            pos2(left, image.bottom() + 18.0),
            egui::Align2::LEFT_CENTER,
            template.name(),
            FontId::new(type_scale::BODY, theme::medium_family()),
            palette.text_strong,
        );
        let description = widgets::elided(
            ui,
            template.description(),
            FontId::proportional(type_scale::SMALL),
            palette.text_secondary,
            rect.right() - left - 12.0,
            2,
        );
        ui.painter().galley(
            pos2(left, image.bottom() + 30.0),
            description,
            palette.text_secondary,
        );
    });
    response
        .on_hover_text(format!("New project: {}", template.details()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl StartScreen {
    /// Draws the open dialog, if any. Returns the folder of a project that
    /// was just created, to open it.
    pub(super) fn dialogs(
        &mut self,
        ctx: &egui::Context,
        projects: &mut Vec<ProjectLink>,
    ) -> Option<PathBuf> {
        // The pictures first: the dialog borrows `self.dialog` from here on.
        let new_open = matches!(self.dialog, Some(Dialog::New { .. }));
        let pictures: Vec<_> = if new_open {
            Template::ALL
                .into_iter()
                .map(|template| self.picture(ctx, template))
                .collect()
        } else {
            Vec::new()
        };
        let user_pictures: Vec<_> = if new_open {
            (0..self.user_templates.len())
                .map(|index| self.user_picture(ctx, index))
                .collect()
        } else {
            Vec::new()
        };
        // The project's picture as the start screen has it, for Settings.
        let mut pictured = None;
        let current_picture = match &self.dialog {
            Some(Dialog::Settings { folder, .. }) => {
                let folder = folder.clone();
                self.thumbnail(ctx, &folder)
            }
            _ => None,
        };
        let user_templates = self.user_templates.clone();
        let templates_folder = self.templates_folder.clone();
        let mut imported = false;
        let progress = self.join.clone();
        let dialog = self.dialog.as_mut()?;
        let palette = theme::palette(ctx);
        let mut close = false;
        let mut created = None;
        let mut deleted = None;
        let mut picked_parent = None;
        let mut restored = None;
        let mut join = None;
        let ((), dismissed) = dialog::modal(ctx, "start dialog", 400.0, |ui| {
            match dialog {
                Dialog::New {
                    name,
                    parent,
                    template,
                    user_template,
                    error,
                } => {
                    let columns = 4.0;
                    ui.set_width(TEMPLATE_TILE.x * columns + 8.0 * (columns - 1.0));
                    dialog::header(
                        ui,
                        icons::PLUS,
                        dialog::Tone::Question,
                        tr("New Project"),
                        None,
                    );
                    field_label(ui, &palette, tr("Template"));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                        for (choice, picture) in Template::ALL.into_iter().zip(&pictures) {
                            let picked = user_template.is_none() && *template == choice;
                            if template_choice(ui, &palette, choice, picked, picture.as_ref())
                                .clicked()
                            {
                                *template = choice;
                                *user_template = None;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        field_label(ui, &palette, tr("Your templates"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if let Some(folder) = &templates_folder {
                                if ui
                                    .small_button(icons::FOLDER_OPEN)
                                    .on_hover_text(tr("Show your templates folder"))
                                    .clicked()
                                {
                                    let _ = std::fs::create_dir_all(folder);
                                    let _ = reveal(folder);
                                }
                                if ui
                                    .small_button(theme::with_icon(
                                        icons::DOWNLOAD_SIMPLE,
                                        tr("Import…"),
                                    ))
                                    .on_hover_text(tr(
                                        "Add a template file (.axtemplate) someone gave you",
                                    ))
                                    .clicked()
                                    && let Some(file) = rfd::FileDialog::new()
                                        .set_title("Choose a template")
                                        .add_filter(
                                            "Axcenity template",
                                            &[axcenity_project::TEMPLATE_EXTENSION],
                                        )
                                        .pick_file()
                                {
                                    match import_template(folder, &file) {
                                        Ok(path) => {
                                            *user_template = Some(path);
                                            imported = true;
                                        }
                                        Err(why) => *error = Some(why),
                                    }
                                }
                            }
                        });
                    });
                    if user_templates.is_empty() {
                        ui.label(
                            RichText::new(tr(
                                "None yet. In a project, File > Save as Template… keeps it as \
                                 a starting point here.",
                            ))
                            .size(type_scale::SMALL)
                            .color(palette.text_weak),
                        );
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                            for (choice, picture) in user_templates.iter().zip(&user_pictures) {
                                let picked = user_template.as_ref() == Some(&choice.file);
                                let label = (
                                    choice.info.name.as_str(),
                                    choice.info.description.as_str(),
                                    icons::COPY_SIMPLE,
                                );
                                if tile_choice(ui, &palette, label, picked, picture.as_ref())
                                    .clicked()
                                {
                                    *user_template = Some(choice.file.clone());
                                }
                            }
                        });
                    }
                    let picked_user = user_template
                        .as_ref()
                        .and_then(|file| user_templates.iter().find(|t| t.file == *file));
                    let description = match picked_user {
                        Some(chosen) if chosen.info.description.is_empty() => {
                            format!("Your template \"{}\".", chosen.info.name)
                        }
                        Some(chosen) => chosen.info.description.clone(),
                        None => template.details().to_owned(),
                    };
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(description)
                            .size(type_scale::SMALL)
                            .color(palette.text_weak),
                    );
                    ui.add_space(10.0);
                    field_label(ui, &palette, tr("Name"));
                    let name_field = ui.add(dialog::text_field(name).hint_text(tr("My Game")));
                    if name.is_empty() && !name_field.has_focus() && error.is_none() {
                        name_field.request_focus();
                    }
                    ui.add_space(10.0);
                    field_label(ui, &palette, tr("Location"));
                    // Typed or browsed: a folder can be typed where the
                    // system's folder picker isn't available (a Linux desktop
                    // without a portal or zenity, where Browse does nothing).
                    ui.horizontal(|ui| {
                        if ui
                            .add(widgets::button(
                                Role::Secondary,
                                Some(icons::FOLDER_OPEN),
                                tr("Browse…"),
                                &palette,
                            ))
                            .clicked()
                        {
                            let mut picker = rfd::FileDialog::new()
                                .set_title("Choose where to make the project");
                            if let Some(start) = parent.as_deref().filter(|p| p.is_dir()) {
                                picker = picker.set_directory(start);
                            }
                            if let Some(folder) = picker.pick_folder() {
                                *parent = Some(folder);
                            }
                        }
                        let mut typed = parent
                            .as_ref()
                            .map(|parent| parent.display().to_string())
                            .unwrap_or_default();
                        if ui
                            .add(
                                dialog::text_field(&mut typed)
                                    .hint_text(tr("The folder to make the project in")),
                            )
                            .changed()
                        {
                            *parent = (!typed.is_empty()).then(|| PathBuf::from(typed));
                        }
                    });
                    let location = parent
                        .as_deref()
                        .map(project_location)
                        .filter(|folder| !folder.as_os_str().is_empty());
                    let ready = location.is_some() && !name.trim().is_empty();
                    // The lines under the fields keep one height whichever show
                    // (the folder it makes, what's missing, a one-line error),
                    // so the centred dialog doesn't move its buttons from under
                    // the pointer (QA-008).
                    ui.vertical(|ui| {
                        ui.set_min_height(STATUS_LINES_HEIGHT);
                        if let Some(parent) = &location
                            && !name.trim().is_empty()
                        {
                            ui.label(
                                RichText::new(format!(
                                    "Makes a new folder: {}",
                                    parent.join(name.trim()).display()
                                ))
                                .size(type_scale::SMALL)
                                .color(palette.text_weak),
                            );
                        }
                        error_line(ui, &palette, error.as_deref());
                        // Say why Create Project can't be pressed yet.
                        if !ready && error.is_none() {
                            let missing = if name.trim().is_empty() {
                                "Type a name for the project."
                            } else {
                                "Choose or type where to make it."
                            };
                            ui.label(
                                RichText::new(missing)
                                    .size(type_scale::SMALL)
                                    .color(palette.text_weak),
                            );
                        }
                    });
                    // The name is the only thing typed, so Enter there creates.
                    let (create, cancel) = dialog_buttons(
                        ui,
                        (icons::PLUS, "Create Project", dialog::Kind::Main, ready),
                        dialog::Enter::FromField,
                    );
                    if create && let Some(parent) = location.as_deref() {
                        let made = match user_template {
                            Some(file) => axcenity_project::create_project_from_template_file(
                                parent, name, file,
                            )
                            .map_err(|err| {
                                let exists = err.already_exists();
                                (exists, format!("{:#}", anyhow::Error::new(err)))
                            }),
                            None => axcenity_project::create_project_from(parent, name, *template)
                                .map_err(|err| {
                                    (err.already_exists(), format!("{err}: {}", err.source))
                                }),
                        };
                        match made {
                            Ok(folder) => {
                                picked_parent = Some(parent.to_owned());
                                created = Some(folder);
                                close = true;
                            }
                            Err((true, _)) => {
                                *error = Some(
                                    "A folder with that name is already there. Pick \
                                         another name or location."
                                        .into(),
                                );
                            }
                            Err((false, why)) => *error = Some(why),
                        }
                    }
                    close |= cancel;
                }
                Dialog::Settings {
                    folder,
                    name,
                    description,
                    show_splash,
                    loading_gui,
                    chosen_picture,
                    picture,
                    error,
                } => {
                    dialog::header(
                        ui,
                        icons::GEAR_SIX,
                        dialog::Tone::Question,
                        tr("Project Settings"),
                        Some(&folder.display().to_string()),
                    );
                    field_label(ui, &palette, tr("Name"));
                    ui.add(dialog::text_field(name));
                    ui.add_space(10.0);
                    field_label(ui, &palette, tr("Description"));
                    ui.add(
                        egui::TextEdit::multiline(description)
                            .desired_rows(3)
                            .margin(theme::space::margin(theme::space::S, 6.0))
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(10.0);
                    field_label(ui, &palette, tr("Picture"));
                    picture_section(
                        ui,
                        &palette,
                        current_picture.as_ref(),
                        *chosen_picture,
                        picture,
                        error,
                    );
                    ui.add_space(10.0);
                    ui.checkbox(show_splash, tr("Show the Axcenity splash in built games"));
                    if !loading_gui.is_empty() {
                        ui.label(
                            egui::RichText::new(format!(
                                "Built games show the Screen \"{loading_gui}\" as their \
                                     loading screen instead (File > Build Game in the editor)."
                            ))
                            .color(palette.text_weak),
                        );
                    }
                    error_line(ui, &palette, error.as_deref());
                    let (save, cancel) = dialog_buttons(
                        ui,
                        (
                            icons::FLOPPY_DISK,
                            "Save",
                            dialog::Kind::Main,
                            !name.trim().is_empty(),
                        ),
                        dialog::Enter::Main,
                    );
                    if save {
                        let saved = axcenity_project::set_name(folder, name)
                            .and_then(|()| axcenity_project::set_description(folder, description))
                            .and_then(|()| axcenity_project::set_show_splash(folder, *show_splash))
                            .map_err(|err| format!("{err}: {}", err.source))
                            .and_then(|()| picture.apply(folder));
                        if !matches!(picture, PictureEdit::Unchanged) {
                            pictured = Some(folder.clone());
                        }
                        match saved {
                            Ok(()) => {
                                if let Some(link) =
                                    projects.iter_mut().find(|link| link.folder == *folder)
                                {
                                    link.name = name.trim().to_owned();
                                    link.description = description.clone();
                                }
                                close = true;
                            }
                            Err(err) => *error = Some(err),
                        }
                    }
                    close |= cancel;
                }
                Dialog::Delete { link, error } => {
                    let message = format!(
                        "\"{}\" and everything in its folder will be permanently \
                             deleted. This can't be undone.",
                        link.name
                    );
                    dialog::header(
                        ui,
                        icons::TRASH,
                        dialog::Tone::Danger,
                        tr("Delete project?"),
                        Some(&message),
                    );
                    ui.label(
                        RichText::new(link.folder.display().to_string())
                            .size(type_scale::SMALL)
                            .color(palette.text_weak),
                    );
                    error_line(ui, &palette, error.as_deref());
                    let (delete, cancel) = dialog_buttons(
                        ui,
                        (icons::TRASH, "Delete Project", dialog::Kind::Danger, true),
                        dialog::Enter::Main,
                    );
                    if delete {
                        match delete_project(&link.folder) {
                            Ok(()) => {
                                deleted = Some(link.folder.clone());
                                close = true;
                            }
                            Err(err) => *error = Some(err),
                        }
                    }
                    close |= cancel;
                }
                Dialog::Join {
                    link,
                    error,
                    waiting,
                } => {
                    dialog::header(
                        ui,
                        icons::SIGN_IN,
                        dialog::Tone::Question,
                        tr("Join a Collaborate session"),
                        Some(
                            "Paste the invite link someone sent you. The session's files are \
                             kept in a folder of their own on this computer.",
                        ),
                    );
                    match (&progress, *waiting) {
                        (Some(progress), true) => {
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.add(egui::Label::new(progress.describe()).wrap());
                            });
                            ui.add_space(8.0);
                            let cancel = dialog::buttons(
                                ui,
                                &[dialog::Button::cancel()],
                                dialog::Enter::Main,
                            );
                            if cancel.is_some() {
                                join = Some(StartAction::CancelJoin);
                                close = true;
                            }
                        }
                        // The session opened as a project, or ended.
                        (None, true) => close = true,
                        (_, false) => {
                            field_label(ui, &palette, tr("Invite link"));
                            let field = ui.add(
                                dialog::text_field(link).hint_text("axcenity://collaborate/join?…"),
                            );
                            if link.is_empty() && !field.has_focus() && error.is_none() {
                                field.request_focus();
                            }
                            // Whose session it is, before anything connects:
                            // a link can arrive from anywhere.
                            if let Ok(invite) = axcenity_collab::access::Invite::parse(link.trim())
                            {
                                let what = match &invite.name {
                                    Some(name) => format!("“{name}”, hosted by {}", invite.host),
                                    None => format!("A session hosted by {}", invite.host),
                                };
                                ui.add_space(4.0);
                                ui.label(RichText::new(what).strong());
                                let tailscale = if axcenity_collab::tailscale::is_tailscale_host(
                                    &invite.host,
                                ) {
                                    " It's reached over Tailscale, so Tailscale must be on here."
                                } else {
                                    ""
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "Join only if you expected this invite.{tailscale}"
                                        ))
                                        .color(palette.text_weak),
                                    )
                                    .wrap(),
                                );
                            }
                            error_line(ui, &palette, error.as_deref());
                            let (picked, cancel) = dialog_buttons(
                                ui,
                                (
                                    icons::SIGN_IN,
                                    "Join",
                                    dialog::Kind::Main,
                                    !link.trim().is_empty(),
                                ),
                                dialog::Enter::FromField,
                            );
                            if picked {
                                match axcenity_collab::access::Invite::parse(link.trim()) {
                                    Ok(invite) => {
                                        *error = None;
                                        *waiting = true;
                                        join = Some(StartAction::Join(invite));
                                    }
                                    Err(problem) => *error = Some(problem.to_string()),
                                }
                            }
                            close |= cancel;
                        }
                    }
                }
                Dialog::History {
                    folder,
                    error,
                    notice,
                    confirm,
                } => {
                    ui.set_width(460.0);
                    dialog::header(
                        ui,
                        icons::CLOCK_COUNTER_CLOCKWISE,
                        dialog::Tone::Question,
                        tr("Version History"),
                        Some(
                            "Each save keeps the world, scripts and styles; pinned ones are \
                                 never dropped. Restoring puts that version back and keeps the \
                                 current files as a version first. Assets and the project name \
                                 stay as they are.",
                        ),
                    );
                    let versions = axcenity_project::list_versions(folder);
                    if versions.is_empty() {
                        ui.label(
                            RichText::new(tr(
                                "No versions yet. Open the project and save it to keep one.",
                            ))
                            .color(palette.text_weak),
                        );
                    }
                    egui::Frame::new()
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(8)
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .max_height(280.0)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    for (index, version) in versions.iter().enumerate() {
                                        if index > 0 {
                                            widgets::divider(ui);
                                        }
                                        egui::Frame::new()
                                            .inner_margin(egui::Margin::symmetric(12, 8))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.vertical(|ui| {
                                                        let label = if version.pinned {
                                                            theme::with_icon(
                                                                theme::filled_icons::PUSH_PIN,
                                                                &version.label,
                                                            )
                                                        } else {
                                                            version.label.clone()
                                                        };
                                                        ui.label(
                                                            RichText::new(label)
                                                                .family(theme::medium_family()),
                                                        );
                                                        ui.label(
                                                            RichText::new(crate::app::local_when(
                                                                version,
                                                            ))
                                                            .size(type_scale::SMALL)
                                                            .color(palette.text_weak),
                                                        );
                                                    });
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            let restore = ui.add(widgets::button(
                                                                Role::Secondary,
                                                                Some(
                                                                    icons::CLOCK_COUNTER_CLOCKWISE,
                                                                ),
                                                                tr("Restore"),
                                                                &palette,
                                                            ));
                                                            if restore.clicked() {
                                                                *confirm = Some(version.id.clone());
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                    }
                                });
                        });
                    // Restore asks first.
                    if let Some(version) = confirm
                        .clone()
                        .and_then(|id| versions.iter().find(|version| version.id == id).cloned())
                    {
                        ui.add_space(8.0);
                        ui.label(format!(
                            "Restore \"{}\" ({})? The current files are kept first as a \
                                 pinned version named \"Before restore\".",
                            version.label,
                            crate::app::local_when(&version)
                        ));
                        ui.horizontal(|ui| {
                            if ui
                                .add(widgets::button(
                                    Role::Primary,
                                    Some(icons::CLOCK_COUNTER_CLOCKWISE),
                                    tr("Restore"),
                                    &palette,
                                ))
                                .clicked()
                            {
                                *confirm = None;
                                match axcenity_project::restore_version(folder, &version.id) {
                                    Ok(()) => {
                                        *notice = Some(format!(
                                            "Restored the version from {}.",
                                            crate::app::local_when(&version)
                                        ));
                                        *error = None;
                                        restored = Some(folder.clone());
                                    }
                                    Err(err) => *error = Some(err.to_string()),
                                }
                            }
                            if ui
                                .add(widgets::button(
                                    Role::Secondary,
                                    None,
                                    tr("Cancel"),
                                    &palette,
                                ))
                                .clicked()
                            {
                                *confirm = None;
                            }
                        });
                    }
                    if let Some(notice) = notice {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(theme::with_icon(icons::CHECK_CIRCLE, notice))
                                .color(palette.success),
                        );
                    }
                    error_line(ui, &palette, error.as_deref());
                    close |= dialog::buttons(
                        ui,
                        &[dialog::Button::new(
                            icons::X,
                            tr("Close"),
                            dialog::Kind::Plain,
                        )],
                        dialog::Enter::Main,
                    )
                    .is_some();
                }
            }
        });
        if imported {
            self.reload_user_templates();
        }
        if let Some(parent) = picked_parent {
            self.last_parent = Some(parent);
        }
        if let Some(folder) = deleted {
            self.thumbnails.remove(&folder);
            projects.retain(|link| link.folder != folder);
        }
        if let Some(folder) = restored {
            self.edited.remove(&folder);
        }
        if let Some(folder) = pictured {
            self.thumbnails.remove(&folder);
        }
        if dismissed && matches!(self.dialog, Some(Dialog::Join { waiting: true, .. })) {
            join = Some(StartAction::CancelJoin);
        }
        if close || dismissed {
            self.dialog = None;
        }
        self.join_asked = join;
        created
    }
}

/// What Project Settings' Save does to the project's picture.
#[derive(Default)]
pub(super) enum PictureEdit {
    #[default]
    Unchanged,
    /// An image the person chose, fitted to 16:9 (`thumbnail::fit`), and
    /// how it's shown in the dialog.
    Chosen {
        png: Vec<u8>,
        shown: egui::TextureHandle,
    },
    /// Back to a picture of the scene, taken at the next save.
    Scene,
}

impl PictureEdit {
    /// Writes the change to `folder`.
    pub(super) fn apply(&self, folder: &Path) -> Result<(), String> {
        let note = |chosen| {
            axcenity_project::set_chosen_picture(folder, chosen)
                .map_err(|err| format!("{err}: {}", err.source))
        };
        match self {
            PictureEdit::Unchanged => Ok(()),
            PictureEdit::Chosen { png, .. } => {
                crate::thumbnail::save(folder, png)?;
                note(true)
            }
            PictureEdit::Scene => note(false),
        }
    }
}

/// Project Settings' picture: what the start screen shows, where it comes
/// from, and buttons to choose an image or go back to the scene.
pub(super) fn picture_section(
    ui: &mut egui::Ui,
    palette: &Palette,
    current: Option<&egui::TextureHandle>,
    chosen: bool,
    edit: &mut PictureEdit,
    error: &mut Option<String>,
) {
    let width = ui.available_width();
    let size = vec2(width, (width * 9.0 / 16.0).round());
    let (shown, from_image) = match &*edit {
        PictureEdit::Chosen { shown, .. } => (Some(shown.clone()), true),
        PictureEdit::Scene => (current.cloned(), false),
        PictureEdit::Unchanged => (current.cloned(), chosen),
    };
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    match &shown {
        Some(texture) => {
            egui::Image::new((texture.id(), size))
                .corner_radius(theme::radius::CONTROL)
                .paint_at(ui, rect);
        }
        None => {
            ui.painter()
                .rect_filled(rect, theme::radius::CONTROL, palette.inset);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                icons::IMAGE,
                egui::FontId::proportional(theme::size::ICON_LARGE * 1.5),
                palette.text_weak,
            );
        }
    }
    ui.painter().rect_stroke(
        rect,
        theme::radius::CONTROL,
        Stroke::new(1.0_f32, palette.border),
        egui::StrokeKind::Inside,
    );
    ui.add_space(theme::space::XS);
    let caption = match (&*edit, from_image, shown.is_some()) {
        (PictureEdit::Scene, ..) => {
            "A picture of the scene from the editor's camera, taken the next time you save the \
             project, then at every save."
        }
        (_, true, _) => "An image you chose. Saving the project leaves it as it is.",
        (_, false, true) => {
            "A picture of the scene from the editor's camera, taken each time you save the \
             project. Frame the view you want before saving, or choose an image."
        }
        (_, false, false) => {
            "No picture yet: one of the scene is taken from the editor's camera the next \
             time you save the project. Or choose an image."
        }
    };
    ui.add(
        egui::Label::new(
            RichText::new(caption)
                .size(type_scale::SMALL)
                .color(palette.text_weak),
        )
        .wrap(),
    );
    ui.add_space(theme::space::XS);
    ui.horizontal(|ui| {
        if ui
            .add(widgets::button(
                widgets::Role::Secondary,
                Some(icons::IMAGE),
                tr("Choose Image…"),
                palette,
            ))
            .on_hover_text(tr(
                "Use a PNG, JPEG, BMP or TGA image, cut to 16:9 in its middle",
            ))
            .clicked()
        {
            let picked = rfd::FileDialog::new()
                .set_title("Choose the project's picture")
                .add_filter("Images", &["png", "jpg", "jpeg", "bmp", "tga"])
                .pick_file();
            if let Some(file) = picked {
                match std::fs::read(&file)
                    .map_err(|e| format!("couldn't read {}: {e}", file.display()))
                    .and_then(|bytes| crate::thumbnail::fit(&bytes))
                {
                    Ok(png) => match eframe::icon_data::from_png_bytes(&png) {
                        Ok(icon) => {
                            let image = egui::ColorImage::from_rgba_unmultiplied(
                                [icon.width as usize, icon.height as usize],
                                &icon.rgba,
                            );
                            let shown = ui.ctx().load_texture(
                                "chosen project picture",
                                image,
                                egui::TextureOptions::LINEAR,
                            );
                            *edit = PictureEdit::Chosen { png, shown };
                            *error = None;
                        }
                        Err(why) => *error = Some(format!("couldn't show the image: {why}")),
                    },
                    Err(why) => *error = Some(why),
                }
            }
        }
        let from_image = matches!(edit, PictureEdit::Chosen { .. })
            || (chosen && matches!(edit, PictureEdit::Unchanged));
        if from_image
            && ui
                .add(widgets::button(
                    widgets::Role::Secondary,
                    Some(icons::CAMERA),
                    tr("Use the Scene"),
                    palette,
                ))
                .on_hover_text(tr("Go back to a picture of the scene, taken at each save"))
                .clicked()
        {
            *edit = PictureEdit::Scene;
        }
    });
}

/// Copies the template file `file` into the user's templates `folder`
/// (under a free name if one of that name is there), after checking it's a
/// template. Returns the copy.
pub(super) fn import_template(folder: &Path, file: &Path) -> Result<PathBuf, String> {
    let template = axcenity_project::read_template(file)
        .map_err(|err| format!("{:#}", anyhow::Error::new(err)))?;
    if file.parent() == Some(folder) {
        return Ok(file.to_owned());
    }
    std::fs::create_dir_all(folder).map_err(|err| err.to_string())?;
    let name = axcenity_project::template_file_name(&template.info.name);
    let mut copy = folder.join(&name);
    let mut n = 2;
    while copy.exists() {
        let stem = name.trim_end_matches(&format!(".{}", axcenity_project::TEMPLATE_EXTENSION));
        copy = folder.join(format!(
            "{stem} {n}.{}",
            axcenity_project::TEMPLATE_EXTENSION
        ));
        n += 1;
    }
    std::fs::copy(file, &copy).map_err(|err| err.to_string())?;
    Ok(copy)
}

/// The folder New Project offers before one is picked: "Axcenity Projects"
/// in the user's Documents folder, or in their home folder when there's no
/// Documents. It's made when the first project is.
pub(super) fn default_projects_folder() -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)?;
    let documents = home.join("Documents");
    let base = if documents.is_dir() { documents } else { home };
    Some(base.join("Axcenity Projects"))
}

/// A typed location as a folder: surrounding spaces dropped, and a
/// leading `~` as the home folder.
pub(super) fn project_location(typed: &Path) -> PathBuf {
    let text = typed.to_string_lossy();
    let text = text.trim();
    let home = || std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    if text == "~" {
        if let Some(home) = home() {
            return PathBuf::from(home);
        }
    } else if let Some(rest) = text.strip_prefix("~/").or_else(|| text.strip_prefix("~\\"))
        && let Some(home) = home()
    {
        return PathBuf::from(home).join(rest);
    }
    PathBuf::from(text)
}
