# Known test failures

Tests that fail on a known machine for a known reason, kept in the repository so nobody has to rediscover them (engineering audit EA08-4, plan R22.2). Any failure **not** listed here is caused by your change until shown otherwise. Keep the list short (at most 5): fix a test rather than add it here, and take it off the list in the same change that fixes it.

`cargo nextest run --workspace` (`.config/nextest.toml`) retries the tests marked *retried* up to twice, so a run under load still passes; each still has to pass on its own.

| QA ID | Test | Fails | Why | Owner | Handling |
|---|---|---|---|---|---|
| QA-025 | `collab` `handoff_tests::everyone_hears_the_same_successors_backup_first_then_longest_connected` (`crates/collab/src/handoff_tests.rs`) | Under load, on any machine (`[2, 1]` against `[2, 3]`) | Members' connect times are too close together to order them | Collaborate | Retried |
| QA-028 | `editor` `character_workspace::handle_tests::the_overlay_is_drawn_only_where_the_feature_shows` (`crates/editor/src/character_workspace/handle_tests.rs`) | On lavapipe (the cloud), and under load on a GPU ("1 of 4 handles behind the skin") | A handle's depth test against the skin is too tight for software rasterizing | Character Studio | Listed; passes alone on the RX 9070 XT |
| QA-029 | `net` `tests::a_join_by_code_punches_a_direct_path_when_it_can` (`crates/net/src/tests.rs`) | Under load ("a free port: Address already in use") | A port is chosen free and bound later, and another test takes it in between | Networking | Retried |
| — | `editor` `movie::tests::ffmpeg_encodes_every_format_it_offers` (`crates/editor/src/movie/tests.rs`) | In the cloud container only | The container's `ffmpeg` rejects an AV1 parameter; the Linux computer's passes | Render Movie | Listed |

Fixed and taken off: `every_tutorial_sample_opens_and_plays_in_the_editor` failed wherever there was no audio device; Play now runs silent with one warning (EA08-18, R22.11).

GPU tests skip without a graphics adapter unless `AXCENITY_REQUIRE_GPU=1` ([development.md](../development.md#checking-another-platform)).
