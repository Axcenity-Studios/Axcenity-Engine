use super::*;

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-pipeline-cache-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = fs::remove_dir_all(&folder);
    folder
}

#[test]
fn a_file_reads_back_only_for_its_writer_and_whole() {
    let file = encode("engine 1", b"driver data");
    assert_eq!(decode(&file, "engine 1"), Ok(&b"driver data"[..]));
    assert_eq!(decode(&file, "engine 2"), Err(Found::Stale));
    // Every cut, and every flipped byte, is caught before the driver sees it.
    for end in 0..file.len() {
        assert!(decode(&file[..end], "engine 1").is_err(), "cut at {end}");
    }
    for at in 0..file.len() {
        let mut damaged = file.clone();
        damaged[at] ^= 0x10;
        assert!(decode(&damaged, "engine 1").is_err(), "byte {at}");
    }
    let mut longer = file.clone();
    longer.push(0);
    assert_eq!(decode(&longer, "engine 1"), Err(Found::Damaged));
    // An older header layout is started again, not misread.
    let mut older = file;
    older[8..12].copy_from_slice(&0u32.to_le_bytes());
    assert_eq!(decode(&older, "engine 1"), Err(Found::Stale));
}

#[test]
fn reading_says_why_nothing_was_handed_over() {
    let folder = scratch("read");
    let path = folder.join("card");
    assert_eq!(read(&path, "a"), Err(Found::Missing));
    write_whole(&path, &encode("a", b"data")).unwrap();
    assert_eq!(read(&path, "a"), Ok(b"data".to_vec()));
    assert_eq!(read(&path, "b"), Err(Found::Stale));
    fs::write(&path, b"not a cache").unwrap();
    assert_eq!(read(&path, "a"), Err(Found::Damaged));
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn writes_leave_whole_files_even_from_many_writers() {
    let folder = scratch("writers");
    let path = folder.join("card");
    std::thread::scope(|scope| {
        for writer in 0..8u8 {
            let path = &path;
            scope.spawn(move || {
                for _ in 0..20 {
                    write_whole(path, &encode("a", &[writer; 4096])).unwrap();
                }
            });
        }
    });
    let data = read(&path, "a").unwrap();
    assert!(data.iter().all(|&byte| byte == data[0]) && data.len() == 4096);
    let names: Vec<_> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["card"], "nothing half-written is left");
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn the_folder_follows_the_platform_and_can_be_turned_off() {
    let cache = || Some(PathBuf::from("/c/axcenity"));
    assert_eq!(folder_with(Some("off".into()), cache), None);
    assert_eq!(
        folder_with(Some("/somewhere".into()), cache),
        Some(PathBuf::from("/somewhere"))
    );
    // Unset or empty: the platform's cache folder (`axcenity_platform`'s
    // tests pin each OS's), with this OS's subfolder name.
    let pipelines = axcenity_platform::folder_name("Pipelines");
    for env in [None, Some("".into())] {
        assert_eq!(
            folder_with(env, cache),
            Some(PathBuf::from("/c/axcenity").join(&pipelines))
        );
    }
    if cfg!(target_os = "linux") {
        assert_eq!(pipelines, "pipelines");
    }
    assert_eq!(folder_with(None, || None), None);
}

/// A device with the pipeline cache, or `None` where the card has none
/// (only Vulkan does; lavapipe, Mesa's software Vulkan, has it).
fn cache_device() -> Option<(wgpu::Device, wgpu::AdapterInfo)> {
    let instance = crate::adapters::instance();
    let adapter = pollster::block_on(crate::adapters::adapter(&instance, None)).ok()?;
    let mut descriptor = wgpu::DeviceDescriptor::default();
    if !adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
        return None;
    }
    descriptor.required_features |= wgpu::Features::PIPELINE_CACHE;
    let (device, _queue) = pollster::block_on(adapter.request_device(&descriptor)).ok()?;
    Some((device, adapter.get_info()))
}

fn build_a_pipeline(device: &wgpu::Device) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl("@compute @workgroup_size(1) fn main() { }".into()),
    });
    let cache = of(device);
    let _pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: cache.as_ref(),
    });
}

#[test]
fn a_cache_is_kept_between_runs_and_a_damaged_one_started_again() {
    let Some((device, info)) = cache_device() else {
        return;
    };
    let folder = scratch("gpu");
    let mut first = DiskPipelineCache::open_in(&device, &info, &folder).unwrap();
    assert_eq!(first.stats().found, Found::Missing);
    assert!(of(&device).is_some());
    // A device of another instance, as a TextureRenderer opens, without the
    // feature: never handed this cache, though it may compare equal (both
    // the first device of their instance).
    let instance = crate::adapters::instance();
    let adapter = pollster::block_on(crate::adapters::adapter(&instance, None)).unwrap();
    let (plain, _) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    assert!(of(&plain).is_none(), "another instance's device");
    build_a_pipeline(&plain);
    build_a_pipeline(&device);
    first.save();
    first.finish_saving();
    let saved = first.stats();
    assert_eq!((saved.saves, saved.failed_saves), (1, 0));
    assert!(saved.saved_bytes > 0);
    drop(first);
    assert!(of(&device).is_none(), "closed caches aren't handed out");

    let second = DiskPipelineCache::open_in(&device, &info, &folder).unwrap();
    assert_eq!(second.stats().found, Found::Loaded);
    assert_eq!(second.stats().loaded_bytes, saved.saved_bytes);
    build_a_pipeline(&device);
    drop(second);

    let path = folder.join(wgpu::util::pipeline_cache_key(&info).unwrap());
    let mut file = fs::read(&path).unwrap();
    let last = file.len() - 1;
    file[last] ^= 0xff;
    fs::write(&path, &file).unwrap();
    let third = DiskPipelineCache::open_in(&device, &info, &folder).unwrap();
    assert_eq!(third.stats().found, Found::Damaged);
    build_a_pipeline(&device);
    drop(third);
    // The damaged file was written over with a whole one.
    let fourth = DiskPipelineCache::open_in(&device, &info, &folder).unwrap();
    assert_eq!(fourth.stats().found, Found::Loaded);
    drop(fourth);
    let _ = fs::remove_dir_all(&folder);
}
