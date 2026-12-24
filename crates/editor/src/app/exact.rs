//! A number typed into the status bar's Measurements box straight after a
//! drag changes that drag exactly, in its own undo step
//! (`viewport/exact.rs`, `docs/editor/transforms.md`).

use axcenity_locale::tr;

use super::*;

impl EditorApp {
    /// Once a drag is let go: notes the undo step it made, so the box only
    /// changes the drag while nothing else has been done since.
    pub(super) fn note_exact_step(&mut self) {
        let newest = self.history.step_numbers().0.first().copied();
        if let Some(last) = self.viewport.exact.last.as_mut()
            && last.step.is_none()
        {
            last.step = newest;
        }
    }

    /// The drag let go last, if the box can still change it: it made the
    /// newest undo step and the game isn't playing. Forgets it otherwise.
    pub(super) fn exact_redo_ready(&mut self) -> bool {
        let Some(last) = self.viewport.exact.last.as_ref() else {
            return false;
        };
        let Some(step) = last.step else {
            // Let go this frame; noted once the frame's step is sealed.
            return !self.viewport.is_dragging();
        };
        let newest = self.history.step_numbers().0.first().copied();
        if self.playing() || newest != Some(step) {
            self.viewport.exact.last = None;
            return false;
        }
        true
    }

    /// Redoes the drag let go last for the typed `text` (a distance, size
    /// or angle, see `exact::amount_of`), in that drag's undo step.
    pub(super) fn exact_redo(&mut self, text: &str) {
        if !self.exact_redo_ready() {
            return;
        }
        let Some(last) = self.viewport.exact.last.as_mut() else {
            return;
        };
        let measure = last.redo.measure();
        let Some(amount) = viewport::exact::amount_of(measure, text) else {
            self.output.warning(tr(
                "Measurements: type a number, such as 2.5, 3m or 12ft 6in, or 45 for an angle.",
            ));
            return;
        };
        let Some((kind, mut parts)) = last.redo.values(amount) else {
            self.output
                .warning(tr("Measurements: a size or a scale must be more than 0."));
            return;
        };
        let step = last.step;
        crate::constraints::localize(&self.world, &mut parts);
        viewport::drop_free_sizes(&self.world, &mut parts);
        if let Some(step) = step {
            self.history.reopen(step);
        }
        self.apply_drag(DragEdit { kind, parts });
        // Still a step of its own, unless it went back where it started.
        let kept = self.history.is_open();
        self.history.seal();
        let newest = self.history.step_numbers().0.first().copied();
        match self.viewport.exact.last.as_mut() {
            Some(last) if kept => last.step = newest,
            _ => self.viewport.exact.last = None,
        }
        self.generate_frame();
    }
}
