# `editor-advisor`

- View > Panels > Performance Advisor (PI-5): `rules.rs` (one function a rule), `watch.rs` (which unanchored parts a Play test never moved), `panel.rs` (asks with `AdvisorAction`; the editor's `app/advisor.rs` applies). Open `docs/editor/performance-advisor.md`.
- Keep measured findings (`Basis::Measured`) apart from rules of thumb, and never state a gain that wasn't measured. A fix is `Change`s with the value each replaces; the editor skips any that changed since.
- A new rule needs a `Rule` variant, a heading in `documentation/reference/performance-advisor.md` (a test checks) and a row in the topic file. Never depend on `editor`.
