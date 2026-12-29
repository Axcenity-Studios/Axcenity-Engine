---
date: 2026-12-25
---
- **macOS: closing a window no longer aborts the editor** (`vendor/accesskit_macos` `subclass.rs`): eframe 0.36's screen reader adapter (accesskit_macos 0.26.3) set the window view's class back when a window closed, under the subclass AppKit's Touch Bar key-value observers had put on it, and AppKit then raised `NSRangeException` (`_NSTouchBarFinderObservation`, `nextResponder`, `WinitView`). The patched copy carries upstream's fix from 0.27.2 (AccessKit #835) until eframe builds on it. Seen on Paul's MacBook, 2026-12-25. `vendor/README.md`.
