---
date: 2026-12-24
by: Claude
---
- **Tests: one test's interface language no longer reaches the others** (`locale` `on_this_thread`; `editor` `settings/tests.rs`). `settings_window_fits_its_top_bar_on_every_page_in_every_language` sets each language through `theme::apply`, which set it for the whole process. Under `cargo test`, which runs tests side by side, the tests beside it now and then read Chinese or German: `the_texture_memory_row_says_where_its_budget_comes_from` saw "自动（4096 MB）", and the state machine tests missed the words they look for. That test now runs inside `axcenity_locale::on_this_thread`, where `set_language` changes only its own thread's language. New test: `a_language_on_one_thread_leaves_the_others_alone`.
