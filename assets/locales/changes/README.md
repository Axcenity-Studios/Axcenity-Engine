# Translation changes

One file per pull request, `{code: {english: text}}` for every language, laid over the catalogs in `assets/locales/<code>.json` when the editor reads them (`crates/locale/build.rs`). `python scripts/i18n/strings.py add FILE.json` writes it here; `fold`, in a pull request of its own, moves them all into the catalogs. See `docs/editor/translations.md`.
