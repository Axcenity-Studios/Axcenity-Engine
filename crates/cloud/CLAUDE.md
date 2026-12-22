# `cloud`

- An Axcenity account in the editor: signing in to axcenity.com by a code the member approves in the browser (`signin.rs`), the token kept in Git's credential store like GitHub's (`account.rs`, through `axcenity-repo`), the Hub's API (`client.rs` over `http::Http`), and syncing a project folder with a cloud project (`sync.rs`; `state.rs` is `.axcenity/cloud.json`, `scan.rs` the folder walk). Topic `docs/editor/cloud-sync.md`; the Hub's side is its `docs/architecture/cloud.md`.
- No engine, egui or editor dependency. Never log, print or write a token: it's a `Secret`, sent only in the `Authorization` header.
- Never trust a path from the Hub: `scan::safe_path` checks every one before a file is written. Tests answer over `testing::FakeHub` (in memory), never the network.
