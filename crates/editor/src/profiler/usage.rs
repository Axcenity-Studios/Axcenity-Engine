//! The Profiler's **Usage** tab: what the editor and the whole computer
//! use, in or out of Play: the CPU, memory, the GPU, video memory and the
//! disk, each as a graph of the last two minutes with the newest figures
//! under it. The readings come from `axcenity_usage::Monitor`, which reads
//! about once a second on its own thread, and only while the Profiler is
//! shown (`Profiler::show` watches it), so it costs the frame nothing.
//!
//! "Editor" is this process: the editor and, in Play, the game in it.
//! Where the system doesn't report a figure (the card's own video memory
//! on Windows, an NVIDIA card's per-process figures on Linux), it says so
//! instead of guessing.

use std::time::Duration;

use axcenity_usage::{HISTORY, INTERVAL, Pair, Reading};
use eframe::egui::{self, RichText};

use super::{Grid, Profiler, bytes, row};
use crate::responsive;
use crate::theme::{self, type_scale};

/// Each graph's height.
const CHART_HEIGHT: f32 = 52.0;
/// What a figure the system doesn't report reads as.
const NOT_REPORTED: &str = "not reported here";

impl Profiler {
    /// The graphics card the viewport draws with: for the GPU section's
    /// name, and to pick it out among several.
    pub(super) fn set_usage_card(&mut self, gpu: &axcenity_perf_report::Gpu) {
        self.usage.set_card(axcenity_usage::Card {
            name: format!("{} ({})", gpu.name, gpu.backend),
            vendor: gpu.vendor_id,
            device: gpu.device_id,
            memory: gpu.video_memory_bytes,
        });
    }

    /// The Usage tab.
    pub(super) fn usage_tab(&mut self, ui: &mut egui::Ui) {
        // The monitor reads once a second: show each new reading.
        ui.ctx().request_repaint_after(INTERVAL);
        let palette = theme::palette(ui.ctx());
        let readings = self.usage.readings();
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Editor is this app (and the game, in Play); Whole computer is every app. \
                 Read once a second while the Profiler is open; the last two minutes.",
            )
            .color(palette.text_weak)
            .size(type_scale::CAPTION),
        );
        legend(ui);
        let Some(newest) = readings.last().copied() else {
            ui.add_space(6.0);
            ui.label(RichText::new("Reading…").color(palette.text_secondary));
            return;
        };
        // What the renderer counts it holds, newest frame, while playing.
        let counted = self
            .samples
            .back()
            .filter(|_| self.is_live())
            .map(|sample| {
                let stats = &sample.render.stats;
                stats.texture_bytes + stats.mesh_bytes + stats.target_bytes + stats.buffer_bytes
            });
        let card = self.usage.card().name.clone();
        let series = |pick: fn(&Reading) -> Pair<f32>| -> [Vec<Option<f32>>; 2] {
            [
                readings.iter().map(|r| pick(r).engine).collect(),
                readings.iter().map(|r| pick(r).system).collect(),
            ]
        };
        let mut grid = Grid::default();
        let cpu = series(|r| r.cpu);
        grid.block("CPU", move |ui| {
            chart(ui, &cpu, Scale::Percent);
            responsive::form(ui, ("usage", "cpu"), |ui| {
                let editor = match (newest.cpu.engine, newest.engine_cores) {
                    (Some(share), Some(cores)) => format!("{share:.0}% ({cores:.1} cores)"),
                    (share, _) => percent(share),
                };
                row(ui, "Editor", editor);
                row(ui, "Whole computer", percent(newest.cpu.system));
            });
        });
        let memory = series(|r| as_f32(r.memory));
        let memory_total = newest.memory_total;
        grid.block("Memory", move |ui| {
            chart(ui, &memory, Scale::Bytes(memory_total));
            responsive::form(ui, ("usage", "memory"), |ui| {
                row(ui, "Editor", amount(newest.memory.engine));
                row(
                    ui,
                    "Whole computer",
                    of_total(newest.memory.system, newest.memory_total),
                );
            });
        });
        let gpu = series(|r| r.gpu);
        let gpu_card = card.clone();
        grid.block("GPU", move |ui| {
            chart(ui, &gpu, Scale::Percent);
            responsive::form(ui, ("usage", "gpu"), |ui| {
                row(ui, "Editor", percent(newest.gpu.engine));
                row(ui, "Whole card", percent(newest.gpu.system));
                if !gpu_card.is_empty() {
                    row(ui, "Card", gpu_card);
                }
            });
        });
        let video = series(|r| as_f32(r.video_memory));
        let video_total = newest.video_memory_total;
        grid.block("Video memory", move |ui| {
            chart(ui, &video, Scale::Bytes(video_total));
            responsive::form(ui, ("usage", "video memory"), |ui| {
                row(ui, "Editor", amount(newest.video_memory.engine));
                row(
                    ui,
                    "Counted by the renderer",
                    counted.map_or("during Play".to_owned(), |b| bytes(b as usize)),
                );
                let card = if cfg!(target_os = "macos") {
                    "shared with memory".to_owned()
                } else {
                    of_total(newest.video_memory.system, newest.video_memory_total)
                };
                row(ui, "Whole card", card);
            });
        });
        let disk = series(|r| {
            let sum = |a: Option<u64>, b: Option<u64>| a.zip(b).map(|(a, b)| (a + b) as f32);
            Pair {
                engine: sum(r.disk_read.engine, r.disk_write.engine),
                system: sum(r.disk_read.system, r.disk_write.system),
            }
        });
        grid.block("Disk", move |ui| {
            chart(ui, &disk, Scale::Rate);
            responsive::form(ui, ("usage", "disk"), |ui| {
                row(
                    ui,
                    "Editor",
                    read_write(newest.disk_read.engine, newest.disk_write.engine),
                );
                row(
                    ui,
                    "Whole computer",
                    read_write(newest.disk_read.system, newest.disk_write.system),
                );
            });
        });
        grid.show(ui);
    }
}

/// How a graph's values read and how high it goes.
#[derive(Clone, Copy)]
enum Scale {
    /// 0 to 100%.
    Percent,
    /// Bytes, up to the total where known, else the largest value.
    Bytes(Option<u64>),
    /// Bytes a second, up to the largest value.
    Rate,
}

impl Scale {
    fn top(self, series: &[Vec<Option<f32>>; 2]) -> f32 {
        let largest = series
            .iter()
            .flatten()
            .flatten()
            .copied()
            .fold(0.0_f32, f32::max);
        match self {
            Scale::Percent => 100.0,
            Scale::Bytes(Some(total)) => (total as f32).max(largest),
            // Some room over the largest, and never a flat line at zero.
            Scale::Bytes(None) | Scale::Rate => (largest * 1.25).max(1024.0 * 1024.0),
        }
    }

    fn text(self, value: f32) -> String {
        match self {
            Scale::Percent => format!("{value:.0}%"),
            Scale::Bytes(_) => bytes(value as usize),
            Scale::Rate => format!("{}/s", bytes(value as usize)),
        }
    }
}

/// The two series' colours: the editor's (filled) and the computer's.
fn colors(ui: &egui::Ui) -> [egui::Color32; 2] {
    let palette = theme::palette(ui.ctx());
    [palette.accent, palette.text_secondary]
}

/// The key to the graphs' two lines.
fn legend(ui: &mut egui::Ui) {
    let [editor, computer] = colors(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        super::legend_key(ui, "Editor", editor);
        super::legend_key(ui, "Whole computer", computer);
    });
}

/// A graph of the last [`HISTORY`] readings, the newest at the right: the
/// editor's as a filled area, the computer's as a line over it. A reading
/// the system didn't give leaves a gap. Hovering shows that second's
/// figures.
fn chart(ui: &mut egui::Ui, series: &[Vec<Option<f32>>; 2], scale: Scale) {
    let palette = theme::palette(ui.ctx());
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, CHART_HEIGHT), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, palette.inset);
    let top = scale.top(series).max(f32::MIN_POSITIVE);
    let count = series[0].len().max(series[1].len());
    let step = rect.width() / (HISTORY - 1).max(1) as f32;
    let x_of = |index: usize| rect.right() - step * (count - 1 - index) as f32;
    let y_of = |value: f32| rect.bottom() - rect.height() * (value / top).clamp(0.0, 1.0);
    let colors = colors(ui);
    if series
        .iter()
        .all(|values| values.iter().all(Option::is_none))
    {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Not reported on this computer",
            egui::FontId::proportional(type_scale::CAPTION),
            palette.text_weak,
        );
        return;
    }
    for (index, values) in series.iter().enumerate() {
        let color = colors[index];
        // Each unbroken stretch of readings.
        for run in runs(values) {
            let points: Vec<egui::Pos2> = run
                .iter()
                .map(|&(at, value)| egui::pos2(x_of(at), y_of(value)))
                .collect();
            if index == 0 {
                // The editor's, filled: one quad a step (egui fills only
                // convex shapes).
                for pair in points.windows(2) {
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            pair[0],
                            pair[1],
                            egui::pos2(pair[1].x, rect.bottom()),
                            egui::pos2(pair[0].x, rect.bottom()),
                        ],
                        color.gamma_multiply(0.25),
                        egui::Stroke::NONE,
                    ));
                }
            }
            if points.len() == 1 {
                painter.circle_filled(points[0], 1.5, color);
            } else {
                painter.add(egui::Shape::line(points, egui::Stroke::new(1.5_f32, color)));
            }
        }
    }
    painter.text(
        rect.left_top() + egui::vec2(4.0, 2.0),
        egui::Align2::LEFT_TOP,
        scale.text(top),
        egui::FontId::proportional(type_scale::CAPTION),
        palette.text_weak,
    );
    let hovered = response
        .hover_pos()
        .map(|pointer| ((pointer.x - x_of(0)) / step).round())
        .filter(|&index| index >= 0.0 && (index as usize) < count)
        .map(|index| index as usize);
    if let Some(index) = hovered {
        painter.vline(
            x_of(index),
            rect.y_range(),
            egui::Stroke::new(1.0_f32, palette.border_strong),
        );
        let ago = Duration::from_secs((count - 1 - index) as u64) * INTERVAL.as_secs() as u32;
        let value = |values: &Vec<Option<f32>>| {
            values
                .get(index)
                .copied()
                .flatten()
                .map_or(NOT_REPORTED.to_owned(), |value| scale.text(value))
        };
        response.on_hover_ui_at_pointer(|ui| {
            let when = match ago.as_secs() {
                0 => "Now".to_owned(),
                seconds => format!("{seconds} s ago"),
            };
            ui.label(RichText::new(when).strong());
            ui.label(RichText::new(format!("Editor: {}", value(&series[0]))).color(colors[0]));
            ui.label(
                RichText::new(format!("Whole computer: {}", value(&series[1]))).color(colors[1]),
            );
        });
    }
}

/// The stretches of `values` with no gap, each value with its index.
fn runs(values: &[Option<f32>]) -> Vec<Vec<(usize, f32)>> {
    let mut runs = Vec::new();
    let mut run = Vec::new();
    for (index, value) in values.iter().enumerate() {
        match value {
            Some(value) => run.push((index, *value)),
            None if !run.is_empty() => runs.push(std::mem::take(&mut run)),
            None => {}
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    runs
}

fn as_f32(pair: Pair<u64>) -> Pair<f32> {
    Pair {
        engine: pair.engine.map(|v| v as f32),
        system: pair.system.map(|v| v as f32),
    }
}

fn percent(value: Option<f32>) -> String {
    value.map_or(NOT_REPORTED.to_owned(), |value| format!("{value:.0}%"))
}

fn amount(value: Option<u64>) -> String {
    value.map_or(NOT_REPORTED.to_owned(), |value| bytes(value as usize))
}

/// "18.3 GB of 63.9 GB".
fn of_total(used: Option<u64>, total: Option<u64>) -> String {
    match (used, total) {
        (Some(used), Some(total)) => {
            format!("{} of {}", bytes(used as usize), bytes(total as usize))
        }
        (Some(used), None) => bytes(used as usize),
        (None, Some(total)) => format!("{NOT_REPORTED} (card has {})", bytes(total as usize)),
        (None, None) => NOT_REPORTED.to_owned(),
    }
}

/// "1.2 MB/s read, 0 KB/s written".
fn read_write(read: Option<u64>, written: Option<u64>) -> String {
    match (read, written) {
        (Some(read), Some(written)) => format!(
            "{}/s read, {}/s written",
            bytes(read as usize),
            bytes(written as usize)
        ),
        _ => NOT_REPORTED.to_owned(),
    }
}

/// A test's readings for the tab, never read from the computer.
#[cfg(test)]
pub(super) fn fixed_readings() -> Vec<Reading> {
    (0..90)
        .map(|second| {
            let wave = (second as f32 / 6.0).sin() * 0.5 + 0.5;
            let gb = 1u64 << 30;
            Reading {
                seconds: second as f64,
                cpu: Pair {
                    engine: Some(10.0 + 20.0 * wave),
                    system: Some(30.0 + 25.0 * wave),
                },
                engine_cores: Some(3.0 + 6.0 * wave),
                memory: Pair {
                    engine: Some(2 * gb),
                    system: Some(18 * gb),
                },
                memory_total: Some(64 * gb),
                gpu: Pair {
                    // The process's GPU isn't reported for a while.
                    engine: (second > 20).then_some(40.0 + 30.0 * wave),
                    system: Some(55.0 + 30.0 * wave),
                },
                video_memory: Pair {
                    engine: Some(2_560 << 20),
                    system: None,
                },
                video_memory_total: Some(16 * gb),
                disk_read: Pair {
                    engine: Some(((wave * 40.0) as u64) << 20),
                    system: Some(((wave * 90.0) as u64) << 20),
                },
                disk_write: Pair {
                    engine: Some(0),
                    system: Some(2 << 20),
                },
            }
        })
        .collect()
}
