---
title: Changelog entries
type: reference
status: current
verified: 2026-12-23
tags: [history, meta]
---

# Changelog entries

One file per change, waiting to be folded into the [Engineering changelog](../Engineering-Changelog.md) and [Documentation history](../Documentation-History.md). A pull request adds its own file here instead of editing those pages, so two pull requests never change the same lines.

Name it `<YYYY-MM-DD>-<words-with-dashes>.md` (the day it merges, or the day you write it):

```markdown
---
date: 2026-12-24
history: One line for Documentation history, when the change edits wiki pages
pages: Engine-Systems/Networking, Roadmap/Known-Limitations
by: Claude
---
- **What changed, as a title** (`crate` `file.rs` `name`): what it does now and why. **Decision:** … `docs/topic.md`.
```

- The body is the Engineering changelog bullet, as it would read on the day's page. Leave it out for a wiki-only edit.
- `history`, `pages` and `by` make the Documentation history row. Leave them out when no wiki page changed.
- Links are relative to this folder (`../../Performance/Optimization-Log.md`); folding rewrites them for the page they land on.

`python scripts/changelog.py show` prints the entries waiting here, newest day first. `python scripts/changelog.py fold` moves them into the pages (and Home's five newest rows) and deletes them: it runs in a pull request of its own, never in a feature pull request. `python scripts/check-wiki.py` checks every entry.
