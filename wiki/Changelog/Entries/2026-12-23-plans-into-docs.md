---
date: 2026-12-23
history: Repository structure, System inventory and Terminology point at docs/plans/ and docs/prd/; the wiki check no longer lists plans/ and prd/ as their own path roots
pages: Architecture/Repository-Structure, Architecture/System-Inventory, Reference/Terminology, Getting-Started/Wiki-Guide
by: Claude
---
- **Plans and PRDs moved under `docs/`** (`docs/plans/`, `docs/prd/`). The seven phased plans and two PRDs were two more folders at the top of the repository; they now sit with the other developer documents. Every link and path that named them was updated (59 files), and the implement skill's `plan.py` reads them from the new place. Inside the moved files only links and path mentions changed. Older history entries keep the old path, and `scripts/check-wiki.py` no longer treats `plans/` and `prd/` as path roots, so those entries still pass. No code changed.
