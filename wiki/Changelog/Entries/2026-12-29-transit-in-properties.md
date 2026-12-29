---
date: 2026-12-29
---
- **The Transit panel at the top of Properties** (`editor` `app/tool_panel.rs`, `app/transit_lines.rs`): while a line or one of its stops is selected, or a step is going (drawing track, adding stops, a ferry route), the Transit panel's rows are in the shared tool-options frame at the top of Properties instead of a tab beside it; with Properties closed it is a tab as before. Making a train line now needs two places to look, the ribbon and Properties. Test `the_transit_panel_is_at_the_top_of_properties_while_a_line_is_edited`; overview moment `08-train-line` (101 clickables). `docs/editor/transit-lines.md`.
