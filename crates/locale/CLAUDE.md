# `locale`

- Interface translations: `LANGUAGES`, the catalogs in `assets/locales/<code>.json` (embedded), the chosen language (`set_language`) and `tr` / `tr_args` / `tr_key`. Open `docs/editor/translations.md`.
- No egui here: the editor kit loads the fonts a language needs (`theme::fonts_for`).
- Catalogs are keyed by the English text. `python scripts/i18n/strings.py check` must pass: every `tr("…")` literal has an entry in every catalog.
- Never edit `assets/locales/<code>.json` in a feature PR: `strings.py add <change>.json` keeps new text in `assets/locales/changes/` (read with the catalogs, `build.rs`); `fold` runs in its own PR.
