//! The Sketch view's paper: which of the papers it draws on, or the user's
//! own paper and line colours. The viewport bar's paper menu picks it and
//! the app saves it between runs (see `docs/rendering/performance.md#sketch-view`).

use axcenity_locale::{tr, tr_args};
use axcenity_render::SketchStyle;
use eframe::egui;

use crate::theme;

/// Below this contrast between the lines and the paper the menu says the
/// lines will be hard to see (WCAG's large-text floor).
pub const HARD_TO_SEE: f32 = 3.0;

/// The paper the Sketch view draws on.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Paper {
    White,
    /// A softer, warm paper: the default, easier on the eyes than white.
    #[default]
    Warm,
    Grey,
    /// White lines on blue.
    Blueprint,
    /// Light lines on charcoal.
    Dark,
    /// The user's own paper and line colours (sRGB).
    Custom {
        paper: [f32; 3],
        ink: [f32; 3],
    },
}

impl Paper {
    /// The ready-made papers, in the menu's order.
    pub const READY: [Paper; 5] = [
        Paper::Warm,
        Paper::White,
        Paper::Grey,
        Paper::Blueprint,
        Paper::Dark,
    ];

    /// Its name in the menu, translated.
    pub fn name(self) -> &'static str {
        match self {
            Self::White => tr("White"),
            Self::Warm => tr("Warm paper"),
            Self::Grey => tr("Grey"),
            Self::Blueprint => tr("Blueprint"),
            Self::Dark => tr("Dark"),
            Self::Custom { .. } => tr("Your own colours"),
        }
    }

    /// What it looks like, for the menu's hover text, translated.
    pub fn description(self) -> &'static str {
        match self {
            Self::White => tr("Dark lines on bright white paper"),
            Self::Warm => tr("Dark lines on a soft, warm paper: easier on the eyes than white"),
            Self::Grey => tr("Black lines on mid grey"),
            Self::Blueprint => tr("White lines on blue, like a blueprint"),
            Self::Dark => tr("Light lines on charcoal"),
            Self::Custom { .. } => tr("Pick the paper's colour and the lines' colour yourself"),
        }
    }

    /// The paper and ink the renderer draws with.
    pub fn style(self) -> SketchStyle {
        match self {
            Self::White => SketchStyle::WHITE,
            Self::Warm => SketchStyle::WARM,
            Self::Grey => SketchStyle::GREY,
            Self::Blueprint => SketchStyle::BLUEPRINT,
            Self::Dark => SketchStyle::DARK,
            Self::Custom { paper, ink } => SketchStyle { paper, ink },
        }
    }

    /// Your own colours, starting from this paper's.
    pub fn custom(self) -> Self {
        let style = self.style();
        Self::Custom {
            paper: style.paper,
            ink: style.ink,
        }
    }

    pub fn is_custom(self) -> bool {
        matches!(self, Self::Custom { .. })
    }

    /// How it's saved: a name, or "custom" and six numbers.
    pub fn key(self) -> String {
        match self {
            Self::White => "white".to_owned(),
            Self::Warm => "warm".to_owned(),
            Self::Grey => "grey".to_owned(),
            Self::Blueprint => "blueprint".to_owned(),
            Self::Dark => "dark".to_owned(),
            Self::Custom { paper, ink } => {
                let numbers: Vec<String> = paper.iter().chain(&ink).map(f32::to_string).collect();
                format!("custom {}", numbers.join(" "))
            }
        }
    }

    /// The paper [`key`](Self::key) saved, or `None` for anything else.
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "white" => Some(Self::White),
            "warm" => Some(Self::Warm),
            "grey" => Some(Self::Grey),
            "blueprint" => Some(Self::Blueprint),
            "dark" => Some(Self::Dark),
            _ => {
                let numbers: Vec<f32> = key
                    .strip_prefix("custom ")?
                    .split(' ')
                    .map(|n| n.parse::<f32>().ok().filter(|n| (0.0..=1.0).contains(n)))
                    .collect::<Option<_>>()?;
                let [r, g, b, ir, ig, ib] = numbers[..] else {
                    return None;
                };
                Some(Self::Custom {
                    paper: [r, g, b],
                    ink: [ir, ig, ib],
                })
            }
        }
    }

    /// The paper's name, for a file name or a command line (`--paper`):
    /// the same as [`key`](Self::key) for the ready-made ones.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::READY
            .into_iter()
            .find(|paper| paper.key() == name.trim().to_lowercase())
    }

    /// Whether its lines will be hard to see on its paper or its clay.
    pub fn hard_to_see(self) -> bool {
        self.style().ink_contrast() < HARD_TO_SEE
    }
}

/// The Sketch view's paper: a swatch of it that opens the papers to pick
/// from, and your own paper and line colours.
pub fn menu(ui: &mut egui::Ui, paper: &mut Paper) {
    let size = ui.spacing().interact_size.y;
    let (rect, swatch) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    let swatch = swatch.on_hover_text(tr_args(
        "Sketch paper: {paper}. Click to choose another, or your own colours.",
        &[("paper", &paper.name())],
    ));
    swatch.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            tr("Sketch paper"),
        )
    });
    crate::widgets::paint_hover(ui, rect, &swatch, false, theme::radius::CONTROL);
    paint(ui.painter(), rect.shrink(4.0), *paper);
    egui::Popup::menu(&swatch)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.label(
                egui::RichText::new(tr("Sketch paper"))
                    .size(theme::type_scale::SMALL)
                    .weak(),
            );
            for ready in Paper::READY.into_iter().chain([paper.custom()]) {
                let chosen = ready.is_custom() == paper.is_custom()
                    && (ready.is_custom() || ready == *paper);
                let row = ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover());
                    paint(ui.painter(), rect, ready);
                    ui.add(crate::widgets::menu_choice(chosen, ready.name()))
                        .on_hover_text(ready.description())
                });
                if row.inner.clicked() && !chosen {
                    *paper = ready;
                }
            }
            if let Paper::Custom { paper: back, ink } = paper {
                ui.separator();
                for (label, color) in [(tr("Paper"), back), (tr("Lines"), ink)] {
                    ui.horizontal(|ui| {
                        let mut bytes = color.map(|c| (c * 255.0).round() as u8);
                        if crate::color_palette::edit_srgb(ui, &mut bytes).changed() {
                            *color = bytes.map(|b| f32::from(b) / 255.0);
                        }
                        ui.label(label);
                    });
                }
                if paper.hard_to_see() {
                    let palette = theme::palette(ui.ctx());
                    ui.label(
                        egui::RichText::new(tr("The lines will be hard to see on this paper."))
                            .size(theme::type_scale::SMALL)
                            .color(palette.warning),
                    );
                }
            }
        });
}

/// A swatch of `paper`: its colour with a stroke of its ink across it.
pub fn paint(painter: &egui::Painter, rect: egui::Rect, paper: Paper) {
    let style = paper.style();
    let color = |c: [f32; 3]| {
        let [r, g, b] = c.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        egui::Color32::from_rgb(r, g, b)
    };
    let ink = color(style.ink);
    painter.rect_filled(rect, 3.0, color(style.paper));
    painter.rect_stroke(
        rect,
        3.0,
        egui::Stroke::new(1.0, ink.gamma_multiply(0.6)),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink(rect.width() * 0.25);
    painter.line_segment(
        [inner.left_bottom(), inner.right_top()],
        egui::Stroke::new(1.5, ink),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_paper_is_saved_and_read_back() {
        let own = Paper::Custom {
            paper: [0.2, 0.25, 0.3],
            ink: [1.0, 0.5, 0.0],
        };
        for paper in Paper::READY.into_iter().chain([own]) {
            assert_eq!(Paper::from_key(&paper.key()), Some(paper));
        }
        assert_eq!(Paper::from_key("sepia"), None);
        assert_eq!(Paper::from_key("custom 1 2"), None);
        assert_eq!(Paper::from_key("custom 0 0 0 0 0 7"), None);
    }

    #[test]
    fn the_warm_paper_is_the_default() {
        assert_eq!(Paper::default(), Paper::Warm);
        assert_eq!(Paper::default().style(), SketchStyle::default());
    }

    #[test]
    fn your_own_colours_start_from_the_paper_in_use() {
        let own = Paper::Blueprint.custom();
        assert_eq!(own.style(), SketchStyle::BLUEPRINT);
        assert!(own.is_custom());
    }

    #[test]
    fn only_lines_close_to_the_paper_are_hard_to_see() {
        assert!(Paper::READY.into_iter().all(|paper| !paper.hard_to_see()));
        let faint = Paper::Custom {
            paper: [0.9, 0.9, 0.9],
            ink: [0.75, 0.75, 0.75],
        };
        assert!(faint.hard_to_see());
    }

    #[test]
    fn a_paper_is_found_by_its_name() {
        assert_eq!(Paper::from_name("Blueprint"), Some(Paper::Blueprint));
        assert_eq!(Paper::from_name("warm"), Some(Paper::Warm));
        assert_eq!(Paper::from_name("custom"), None);
    }

    /// One frame of the paper menu alone, `events` in it.
    fn frame(
        ctx: &egui::Context,
        clock: &mut f64,
        paper: &mut Paper,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        *clock += 0.05;
        ctx.enable_accesskit();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 500.0),
            )),
            events,
            time: Some(*clock),
            ..Default::default()
        };
        crate::theme::run(ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| menu(ui, paper));
        })
    }

    /// Clicks the widget labelled `label` as the next frame draws it.
    fn click(ctx: &egui::Context, clock: &mut f64, paper: &mut Paper, label: &str) {
        let output = frame(ctx, clock, paper, Vec::new());
        let update = output
            .platform_output
            .accesskit_update
            .expect("accesskit is on");
        let bounds = update
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(label))
            .and_then(|(_, node)| node.bounds())
            .unwrap_or_else(|| panic!("{label} is drawn"));
        let ppp = f64::from(ctx.pixels_per_point());
        let at = egui::pos2(
            ((bounds.x0 + bounds.x1) / 2.0 / ppp) as f32,
            ((bounds.y0 + bounds.y1) / 2.0 / ppp) as f32,
        );
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![egui::Event::PointerMoved(at)],
            vec![press(true)],
            vec![press(false)],
            Vec::new(),
        ] {
            frame(ctx, clock, paper, events);
        }
    }

    #[test]
    fn the_swatch_opens_the_papers_and_your_own_colours() {
        let ctx = crate::theme::test_context();
        let mut clock = 0.0;
        let mut paper = Paper::default();
        click(&ctx, &mut clock, &mut paper, "Sketch paper");
        click(&ctx, &mut clock, &mut paper, "Blueprint");
        assert_eq!(paper, Paper::Blueprint);
        // The menu stays open, so your own colours are a click away and
        // start from Blueprint's.
        click(&ctx, &mut clock, &mut paper, "Your own colours");
        assert_eq!(paper.style(), SketchStyle::BLUEPRINT);
        assert!(paper.is_custom());
        let output = frame(&ctx, &mut clock, &mut paper, Vec::new());
        let labels: Vec<String> = output
            .platform_output
            .accesskit_update
            .expect("accesskit is on")
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label().map(str::to_owned))
            .collect();
        // The paper's and the lines' colour buttons, at Blueprint's colours.
        for label in ["Color #173D78", "Color #EDF5FF"] {
            assert!(labels.iter().any(|l| l == label), "{label} in {labels:?}");
        }
    }
}
