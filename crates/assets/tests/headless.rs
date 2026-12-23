//! A process that draws nothing loads models without their images
//! (`leave_out_model_images`, production readiness P5). Its own test
//! binary, since the switch is for the whole process.

use std::path::{Path, PathBuf};

use axcenity_assets::{Assets, MODEL_CACHE_FOLDER, Model};

/// Every file under `folder`, relative to it.
fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().map_while(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                found.push(path.strip_prefix(folder).unwrap().to_path_buf());
            }
        }
    }
    found.sort();
    found
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().map_while(Result::ok) {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The sizes of every image `model`'s primitives draw with.
fn image_sizes(model: &Model) -> Vec<(u32, u32)> {
    model
        .primitives
        .iter()
        .flat_map(|primitive| primitive.images())
        .map(|image| (image.width, image.height))
        .collect()
}

#[test]
fn with_images_left_out_models_load_with_stand_ins_and_cook_nothing() {
    let project = std::env::temp_dir().join(format!("axcenity-headless-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/humanoid");
    copy(&sample, &project);
    let mesh = "assets/models/Humanoid/Humanoid.glb";
    let models = |project: &Path| -> Vec<PathBuf> {
        files(project)
            .into_iter()
            .filter(|file| file.starts_with(MODEL_CACHE_FOLDER))
            .collect()
    };

    // Drawn as usual first: its real images.
    let drawn = Assets::new(&project).model_blocking(mesh).unwrap();
    let sizes = image_sizes(&drawn);
    assert!(sizes.iter().any(|&size| size != (1, 1)), "{sizes:?}");

    // Then left out: the same shape, every image a stand-in, and no cooked
    // copy written, which the editor and the player would read back.
    axcenity_assets::leave_out_model_images();
    assert!(axcenity_assets::model_images_left_out());
    let headless = Assets::new(&project).model_blocking(mesh).unwrap();
    assert_eq!(headless.primitives.len(), drawn.primitives.len());
    assert_eq!(headless.size, drawn.size);
    assert_eq!(
        headless.morph_targets.len(),
        drawn.morph_targets.len(),
        "blend shapes are kept"
    );
    let sizes = image_sizes(&headless);
    assert_eq!(sizes.len(), image_sizes(&drawn).len());
    assert!(sizes.iter().all(|&size| size == (1, 1)), "{sizes:?}");
    assert_eq!(models(&project), Vec::<PathBuf>::new(), "nothing cooked");
    let _ = std::fs::remove_dir_all(&project);
}
