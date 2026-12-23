---
date: 2026-12-23
by: Claude
---
- **The Collaborate host's message handling reads one message at a time** (`crates/collab/src/host.rs`). `Host::receive`, which checks and handles everything a member's editor sends, was 245 lines; after its membership and rate checks it now hands each long message to a method of its own with a comment saying what is allowed: `submit` (edits, checked against the member's role, files and IDs), `update_presence`, `upload`, `fetch`, `lock`, `need_ids` and `send_audit_log`. Nothing it does changed.
