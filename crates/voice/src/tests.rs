use super::*;

fn choice(model: Model, voice: &str) -> VoiceChoice {
    VoiceChoice {
        model,
        voice: voice.into(),
    }
}

#[test]
fn stars_mark_the_stressed_words_and_are_taken_out() {
    let line = Line::from_marked(
        "I *told* you this would happen. And you went ahead *anyway*.",
        "Angry",
        choice(Model::Described, DEFAULT_DESCRIPTION),
    );
    assert_eq!(
        line.text,
        "I told you this would happen. And you went ahead anyway."
    );
    assert_eq!(line.stressed_words(), ["told", "anyway"]);
    // An unclosed star and an empty pair stress nothing.
    let line = Line::from_marked("No ** stress *here", "", choice(Model::Zonos, "Wyatt"));
    assert_eq!(line.text, "No  stress here");
    assert!(line.stressed.is_empty());
}

#[test]
fn every_model_is_pinned_file_by_file() {
    for model in Model::ALL {
        assert!(!model.files().is_empty());
        assert_eq!(model.revision().len(), 40, "{model:?}");
        for file in model.files() {
            assert_eq!(file.sha256.len(), 64, "{}", file.path);
            assert!(file.size > 0, "{}", file.path);
            assert!(model.url(file).starts_with("https://huggingface.co/"));
        }
    }
    // Qwen3 is about 4.5 GB a model, ZONOS3 about 1.2 GB.
    assert!(Model::Described.download_size() > 4_000_000_000);
    assert!(Model::Zonos.download_size() < 2_000_000_000);
    // ZONOS3's preset voices are all there.
    for voice in ZONOS_VOICES {
        let embedding = format!("gguf/voices/English/{}_", voice.name);
        assert!(
            Model::Zonos
                .files()
                .iter()
                .any(|file| file.path.starts_with(&embedding)
                    && file.path.ends_with(".embedding.npy")),
            "{}",
            voice.name
        );
    }
}

#[test]
fn status_reads_what_an_install_left() {
    let root = std::env::temp_dir().join(format!("axcenity-voice-status-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let layout = Layout::new(&root);
    assert_eq!(status(&layout).models, []);
    std::fs::create_dir_all(root.join("ready")).unwrap();
    // A model with no Python under it isn't ready.
    std::fs::write(layout.marker("qwen3-described"), "{}").unwrap();
    assert_eq!(status(&layout).models, []);
    std::fs::write(layout.marker("python"), r#"{"name":"cpu"}"#).unwrap();
    std::fs::write(layout.marker("zonos3"), "{}").unwrap();
    std::fs::write(layout.marker("zonos3-server"), r#"{"build":"vulkan"}"#).unwrap();
    let ready = status(&layout);
    assert_eq!(ready.models, [Model::Described, Model::Zonos]);
    assert_eq!(ready.python_device.as_deref(), Some("cpu"));
    assert_eq!(ready.zonos_build.as_deref(), Some("vulkan"));
    // Removing the last model removes the whole folder.
    install::remove(&layout, Model::Described).unwrap();
    assert!(root.is_dir());
    install::remove(&layout, Model::Zonos).unwrap();
    assert!(!root.exists());
}

#[test]
fn pytorch_is_picked_for_the_graphics_card() {
    let amd = install::torch_indexes(install::Gpu::Amd);
    assert!(amd[0].as_deref().unwrap().contains("rocm"));
    assert_eq!(amd.last(), Some(&None));
    let none = install::torch_indexes(install::Gpu::None);
    assert!(none[0].as_deref().unwrap().ends_with("/cpu"));
    assert_eq!(install::torch_indexes(install::Gpu::Apple), [None]);
}

#[test]
fn where_qwen3_runs_is_kept_and_shares_the_card_by_default() {
    let root = std::env::temp_dir().join(format!("axcenity-voice-runs-{}", std::process::id()));
    let layout = Layout::new(&root);
    assert_eq!(layout.runs_on(), RunsOn::CardShared);
    assert!(RunsOn::CardShared.card_share() < 1.0);
    layout.set_runs_on(RunsOn::Processor).unwrap();
    assert_eq!(layout.runs_on(), RunsOn::Processor);
    assert_eq!(RunsOn::CardFull.card_share(), 1.0);
    let _ = std::fs::remove_dir_all(&root);
}
