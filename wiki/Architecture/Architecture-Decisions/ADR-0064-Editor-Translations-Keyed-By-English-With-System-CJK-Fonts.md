---
title: "ADR-0064: The editor is translated through English-keyed catalogs, with Chinese, Japanese and Korean drawn in fonts already on the computer"
type: adr
adr: 64
adr_status: Accepted
date: 2026-12-22
supersedes:
superseded_by:
affects: [locale, editor-kit, editor, editor-tools]
source: [crates/locale/src/lib.rs, crates/editor-kit/src/theme.rs, scripts/i18n/strings.py]
docs: [docs/editor/translations.md]
tags: [adr, editor, translations]
---

# ADR-0064: The editor is translated through English-keyed catalogs, with Chinese, Japanese and Korean drawn in fonts already on the computer

- **Status:** Accepted (Paul asked on 2026-12-22 for translations "in a variety of languages" for worldwide users; the language set was left to the recommendation)
- **Date:** 2026-12-22
- **Affected systems:** the editor's interface text, its fonts, the settings search

## Context and problem

Every string in the editor was an English literal in egui calls, spread over hundreds of files. The bundled fonts (Axcenity Sans from Inter, JetBrains Mono) cover Latin and Cyrillic but no Chinese, Japanese or Korean, and egui doesn't shape right-to-left or joined scripts. Settings search and outlining match rows by their English names.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| Fluent (`fluent-rs`) with message IDs | Plurals and grammar rules per language | Every string needs an invented ID and an `.ftl` entry in English too; more machinery than labels need now |
| **gettext-style catalogs keyed by the English text, `tr()` at draw time** | The code still reads in English; a missing entry falls back to it; JSON is easy to review and fill | No plural rules; the same English word with two meanings needs a context (`tr_ctx`) |
| Ship Noto CJK fonts | Always renders | About 20 MB per script in every download |
| **Use a CJK font installed on the computer (`fontdb`), stay English if none** | No download growth; Windows, macOS and most Linux desktops have one | Rare Linux installs without one stay English until a font is installed |

## Decision

A `locale` crate with no egui holds the languages and the catalogs (`assets/locales/<code>.json`, embedded, keyed by English) and `tr`, `tr_args`, `tr_ctx` and `tr_key`. The editor kit sets the language from Settings › Appearance (default: the computer's) and adds a system font for Chinese, Japanese and Korean. Stored keys (settings rows, search) stay English and are translated where drawn.

## Reasons

- Translation can go panel by panel: what isn't wrapped yet stays English without breaking anything.
- `scripts/i18n/strings.py check` keeps every catalog in step with the code.

## Consequences

- New interface text should be wrapped in `tr` (and its translations added, or `check` fails); `tr_key` for literals stored and drawn later.
- Plural-sensitive text built with `format!` isn't translated yet; if counts need real plural rules, revisit Fluent for those strings.
- Arabic, Hebrew and Indic languages wait for text shaping in egui.

## Implementation references

- `crates/locale/src/lib.rs` (languages, `best_fit`, `tr*`), `crates/locale/src/tests.rs`
- `crates/editor-kit/src/theme.rs`: `Appearance.language`, `interface_language`, `system_font`, `system_font_families`, `fonts_for`
- `crates/editor/src/app/settings/appearance.rs` (`language_row`), `app/settings/search.rs`, `app/search.rs`
- `scripts/i18n/strings.py`, `scripts/i18n/rust_strings.py`
