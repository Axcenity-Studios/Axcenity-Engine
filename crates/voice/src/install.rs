//! Setting the add-on up on this computer, all inside its folder
//! ([`Layout`]):
//!
//! 1. `uv`, from its wheel on PyPI (pinned by SHA-256), which makes a
//!    Python 3.13 of the add-on's own.
//! 2. For Qwen3: PyTorch for the graphics card it finds (NVIDIA: CUDA;
//!    AMD on Linux: ROCm; Apple: Metal; otherwise the CPU build), then
//!    `qwen-tts` and its libraries at pinned versions, then the helper.
//! 3. Each model's files from Hugging Face, checked against [`models`].
//! 4. For ZONOS3: its source at a pinned commit, built with CMake
//!    (Vulkan when the Vulkan SDK is there, Metal on a Mac, else the CPU),
//!    keeping only the server program.
//!
//! Every step's output goes to `install.log` in the folder; a failure
//! answers with its last lines. Each step is skipped when it's already
//! done, so pressing Install again carries on where a failed or stopped
//! install left off.
//!
//! [`models`]: crate::models

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use axcenity_release::publish::Artifact;
use axcenity_updater::download::{self, HttpFetch};

use crate::{Layout, Model, exe};

/// What the install is doing.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// Getting `uv`.
    Tools,
    /// Making the Python.
    Python,
    /// Installing PyTorch.
    Torch,
    /// Installing Qwen3's libraries.
    Packages,
    /// Downloading a model's files: bytes so far and in all.
    Download { model: Model, done: u64, total: u64 },
    /// Getting ZONOS3's source.
    Source,
    /// Building ZONOS3's server.
    Build,
    /// Trying what was installed.
    Check,
}

/// The `uv` the add-on uses, from PyPI: (platform, wheel address, size, SHA-256).
const UV: &[(&str, &str, u64, &str)] = &[
    (
        "linux-x86_64",
        "https://files.pythonhosted.org/packages/82/2e/71128f4d8235d7d82560f0c9ab305f26880a2122e4402f464dff7aae14f1/uv-0.14.0-py3-none-manylinux2014_x86_64.manylinux_2_17_x86_64.whl",
        17_846_710,
        "db600d1278ae358b79cad74f956e1e147a9d234303dbf67c2749bb9f0446bb66",
    ),
    (
        "linux-aarch64",
        "https://files.pythonhosted.org/packages/c3/9c/539451da25a0501c0512317f41678d73a97601e29693ea0737a4b3967c24/uv-0.14.0-py3-none-manylinux2014_aarch64.manylinux_2_17_aarch64.musllinux_1_1_aarch64.whl",
        18_352_234,
        "8e0f49f43a6b8dffa1101e53543e751f8ef2b89e2554b820dfd556bc4a4ae3c3",
    ),
    (
        "windows-x86_64",
        "https://files.pythonhosted.org/packages/bf/58/06a44d31faa6c149eb8ff52b5f8788a1a7ab49a99600d648c49c96d0f53d/uv-0.14.0-py3-none-win_amd64.whl",
        15_904_029,
        "bf2aa77b0798ddc74520593c4a89f37deca603761eec08a792587a934f42ecb3",
    ),
    (
        "windows-aarch64",
        "https://files.pythonhosted.org/packages/e6/65/a1ecdbc0a69e69aaa5774e78c91db1574936e6a0c28de130b3e23f28ca23/uv-0.14.0-py3-none-win_arm64.whl",
        16_127_779,
        "f16a8c333b11056609b5827f2ea7fe863fd73b6110cc8626bcb4ff1e848f34c5",
    ),
    (
        "macos-aarch64",
        "https://files.pythonhosted.org/packages/4f/b6/53273f03693939d28b735d44d37dadd578187efefab8f91e1b3fdfb5dbfe/uv-0.14.0-py3-none-macosx_11_0_arm64.whl",
        14_868_923,
        "facb765f1064d5831935155ff350e181a691aeb57671edac3df03e4fc19c43ee",
    ),
    (
        "macos-x86_64",
        "https://files.pythonhosted.org/packages/cc/44/25800c67dc2bfc113b878c51d46efb9de2db785315106197530caa393fdf/uv-0.14.0-py3-none-macosx_10_12_x86_64.whl",
        17_877_333,
        "278b26679b8213678e50c675d44fe374086ae4451c10503021fba1745af1317f",
    ),
];

/// Qwen3's libraries, at the versions the add-on was tried with.
/// `qwen-tts` itself goes in without its own requirements, which pull in
/// a web UI the add-on doesn't use.
const QWEN_PACKAGE: &str = "qwen-tts==0.1.1";
const QWEN_LIBRARIES: &[&str] = &[
    "transformers==4.57.3",
    "accelerate==1.12.0",
    "librosa==1.1.0",
    "soundfile==0.14.0",
    "einops==0.8.2",
    "onnxruntime==1.32.0",
    "sox==1.5.0",
];

/// ZONOS3's source: its repository and the commit the add-on was tried with.
const ZONOS_REPO: &str = "https://github.com/Zyphra/ZONOS3.git";
const ZONOS_COMMIT: &str = "afa8e4b23138a195817116ac0ae2dc572f5e0131";
/// The parts of it the server build needs.
const ZONOS_SUBMODULES: &[&str] = &["servers/ggml/ggml", "third_party/zyphra-textnorm"];

/// The helper the Qwen3 models run in.
pub const HELPER: &str = include_str!("../helper/axcenity_voice.py");

/// The graphics card PyTorch is picked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gpu {
    Nvidia,
    /// AMD on Linux (ROCm).
    Amd,
    Apple,
    /// None found: the CPU.
    None,
}

/// Looks for a graphics card PyTorch can use.
pub fn detect_gpu() -> Gpu {
    if cfg!(target_os = "macos") {
        return Gpu::Apple;
    }
    let nvidia = Command::new("nvidia-smi")
        .arg("-L")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if nvidia {
        Gpu::Nvidia
    } else if cfg!(target_os = "linux") && Path::new("/dev/kfd").exists() {
        Gpu::Amd
    } else {
        Gpu::None
    }
}

/// The package indexes PyTorch is tried from, in order (`None`: PyPI
/// itself). `AXCENITY_VOICE_TORCH_INDEX` (an address, or `pypi`) goes
/// first when set.
pub fn torch_indexes(gpu: Gpu) -> Vec<Option<String>> {
    let pytorch = |name: &str| Some(format!("https://download.pytorch.org/whl/{name}"));
    let mut indexes = match gpu {
        Gpu::Nvidia => vec![pytorch("cu128"), None],
        Gpu::Amd => vec![
            pytorch("rocm7.1"),
            pytorch("rocm7.0"),
            pytorch("rocm6.4"),
            pytorch("cpu"),
            None,
        ],
        Gpu::Apple => vec![None],
        Gpu::None => vec![pytorch("cpu"), None],
    };
    if let Ok(chosen) = std::env::var("AXCENITY_VOICE_TORCH_INDEX") {
        let chosen = (chosen != "pypi").then_some(chosen);
        indexes.retain(|index| *index != chosen);
        indexes.insert(0, chosen);
    }
    indexes
}

/// Installs `models` (and what they need) into `layout`. `report` hears
/// each stage; setting `cancel` stops at the next chance.
pub fn install(
    layout: &Layout,
    models: &[Model],
    report: &mut dyn FnMut(Stage),
    cancel: &AtomicBool,
) -> Result<(), String> {
    fs::create_dir_all(layout.root.join("ready"))
        .map_err(|err| format!("could not make the voices folder: {err}"))?;
    let _lock = lock(layout)?;
    let log = Log::open(layout)?;
    let run = Runner {
        layout,
        log,
        cancel,
    };

    let build_zonos3 = models.contains(&Model::Zonos) && !layout.marker("zonos3-server").is_file();
    if build_zonos3 {
        let missing = missing_build_tools();
        if !missing.is_empty() {
            return Err(format!(
                "ZONOS3 is built on this computer, which needs {} first",
                missing.join(", ")
            ));
        }
    }

    report(Stage::Tools);
    get_uv(layout, cancel)?;

    report(Stage::Python);
    if !layout.python().is_file() {
        run.uv(&["venv", "--python", "3.13"], Some(&layout.python_env()))?;
    }

    if models.iter().any(|model| model.uses_python_models()) && !layout.marker("python").is_file() {
        report(Stage::Torch);
        install_torch(&run, detect_gpu())?;
        report(Stage::Packages);
        run.pip(&["--no-deps", QWEN_PACKAGE])?;
        run.pip(QWEN_LIBRARIES)?;
        fs::write(layout.helper(), HELPER)
            .map_err(|err| format!("could not write the voice helper: {err}"))?;
        report(Stage::Check);
        let device = run.output(
            Command::new(layout.python())
                .arg(layout.helper())
                .arg("check"),
        )?;
        let device = device
            .lines()
            .rev()
            .find(|line| line.starts_with('{'))
            .ok_or("the voice helper didn't say which device it uses")?;
        write_marker(layout, "python", device)?;
    }

    for &model in models {
        let total = model.download_size();
        let mut before = 0;
        for file in model.files() {
            let to = layout.model_dir(model).join(file.path);
            let artifact = Artifact {
                file: file.path.to_owned(),
                sha256: file.sha256.to_owned(),
                size: file.size,
            };
            let mut progress = |done: u64, _: u64| {
                report(Stage::Download {
                    model,
                    done: before + done,
                    total,
                })
            };
            download::download(
                &fetch(),
                &model.url(file),
                &artifact,
                &to,
                &mut progress,
                cancel,
            )
            .map_err(|err| format!("{}: {err}", file.path))?;
            before += file.size;
        }
    }

    if build_zonos3 {
        report(Stage::Source);
        get_zonos_source(&run)?;
        report(Stage::Build);
        build_zonos(&run)?;
    }

    for &model in models {
        write_marker(
            layout,
            model.id(),
            &format!("{{\"revision\":\"{}\"}}", model.revision()),
        )?;
    }
    Ok(())
}

/// Holds the add-on's folder for one install or removal at a time (two
/// editors open, say): the lock goes when the file is dropped.
fn lock(layout: &Layout) -> Result<fs::File, String> {
    let file = fs::File::create(layout.root.join("install.lock"))
        .map_err(|err| format!("could not use the voices folder: {err}"))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(fs::TryLockError::WouldBlock) => {
            Err("another install of the voices is running (in another editor?)".into())
        }
        Err(fs::TryLockError::Error(err)) => Err(format!("could not use the voices folder: {err}")),
    }
}

/// Removes `model`; with nothing left installed, removes the whole add-on.
pub fn remove(layout: &Layout, model: Model) -> Result<(), String> {
    if !layout.root.is_dir() {
        return Ok(());
    }
    let lock = lock(layout)?;
    let _ = fs::remove_file(layout.marker(model.id()));
    remove_dir(&layout.model_dir(model))?;
    if model == Model::Zonos {
        let _ = fs::remove_file(layout.marker("zonos3-server"));
        let _ = fs::remove_file(layout.root.join("bin").join(exe("zonos3-server")));
    }
    let left = Model::ALL
        .iter()
        .any(|model| layout.marker(model.id()).is_file());
    if !left {
        // The lock's file goes with the folder (Windows won't delete it open).
        drop(lock);
        remove_dir(&layout.root)?;
    }
    Ok(())
}

fn remove_dir(dir: &Path) -> Result<(), String> {
    match fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("could not remove {}: {err}", dir.display())),
    }
}

fn write_marker(layout: &Layout, part: &str, json: &str) -> Result<(), String> {
    fs::write(layout.marker(part), json).map_err(|err| format!("could not save {part}: {err}"))
}

fn fetch() -> HttpFetch {
    HttpFetch::new(concat!("axcenity-voice/", env!("CARGO_PKG_VERSION")))
}

/// This computer's entry in [`UV`].
fn uv_wheel() -> Option<&'static (&'static str, &'static str, u64, &'static str)> {
    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    let platform = format!("{os}-{}", std::env::consts::ARCH);
    UV.iter().find(|(name, ..)| *name == platform)
}

/// Downloads `uv` (once) into the folder's `bin/`.
fn get_uv(layout: &Layout, cancel: &AtomicBool) -> Result<(), String> {
    let program = layout.uv();
    if program.is_file() {
        return Ok(());
    }
    let (_, url, size, sha256) =
        uv_wheel().ok_or("voices can't be installed on this kind of computer yet")?;
    let wheel = layout.root.join("downloads").join("uv.whl");
    let artifact = Artifact {
        file: "uv.whl".into(),
        sha256: (*sha256).into(),
        size: *size,
    };
    download::download(&fetch(), url, &artifact, &wheel, &mut |_, _| {}, cancel)
        .map_err(|err| format!("uv: {err}"))?;
    let file = fs::File::open(&wheel).map_err(|err| err.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|err| format!("uv: {err}"))?;
    let inside = format!("uv-0.14.0.data/scripts/{}", exe("uv"));
    let mut entry = archive
        .by_name(&inside)
        .map_err(|err| format!("uv: {inside}: {err}"))?;
    let mut bytes = Vec::new();
    entry
        .read_to_end(&mut bytes)
        .map_err(|err| format!("uv: {err}"))?;
    fs::create_dir_all(program.parent().unwrap_or(&layout.root)).map_err(|err| err.to_string())?;
    fs::write(&program, bytes).map_err(|err| format!("uv: {err}"))?;
    make_runnable(&program)?;
    let _ = fs::remove_file(&wheel);
    Ok(())
}

#[cfg(unix)]
fn make_runnable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|err| err.to_string())
}

#[cfg(not(unix))]
fn make_runnable(_: &Path) -> Result<(), String> {
    Ok(())
}

/// Installs PyTorch from the first index that has it for this computer.
fn install_torch(run: &Runner, gpu: Gpu) -> Result<(), String> {
    let mut last = String::new();
    for index in torch_indexes(gpu) {
        // Not torchaudio: Qwen3's 12 Hz models never use it, and its last
        // release no longer matches new PyTorch (the helper stands in for it).
        let mut args = vec!["torch"];
        if let Some(index) = &index {
            args.extend(["--index-url", index.as_str()]);
        }
        match run.pip(&args) {
            Ok(()) => return Ok(()),
            Err(err) if run.cancel.load(Ordering::Relaxed) => return Err(err),
            Err(err) => last = err,
        }
    }
    Err(format!("PyTorch couldn't be installed: {last}"))
}

/// Gets ZONOS3's source at [`ZONOS_COMMIT`] with the parts the build needs.
fn get_zonos_source(run: &Runner) -> Result<(), String> {
    let source = run.layout.zonos_source();
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        command.arg("-C").arg(&source).args(args);
        run.run(&mut command)
    };
    if !source.join(".git").exists() {
        fs::create_dir_all(&source).map_err(|err| err.to_string())?;
        git(&["init", "--quiet"])?;
        git(&["remote", "add", "origin", ZONOS_REPO])?;
    }
    git(&["fetch", "--depth", "1", "origin", ZONOS_COMMIT])?;
    git(&["checkout", "--force", "--quiet", "FETCH_HEAD"])?;
    let mut args = vec!["submodule", "update", "--init", "--depth", "1"];
    args.extend(ZONOS_SUBMODULES);
    if git(&args).is_err() {
        // A pinned submodule commit that isn't its branch's tip needs the history.
        let mut args = vec!["submodule", "update", "--init"];
        args.extend(ZONOS_SUBMODULES);
        git(&args)?;
    }
    Ok(())
}

/// The programs building ZONOS3 needs that this computer lacks (CMake
/// isn't one: the add-on's Python gets it when there's none).
pub fn missing_build_tools() -> Vec<&'static str> {
    let runs = |program: &Path| {
        Command::new(program)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
    };
    let mut missing = Vec::new();
    if !runs(Path::new("git")) {
        missing.push("Git");
    }
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".cargo")));
    let cargo_there = cargo_home.is_some_and(|home| runs(&home.join("bin").join(exe("cargo"))));
    if !runs(Path::new("cargo")) && !cargo_there {
        missing.push("Rust (cargo)");
    }
    // CMake finds Visual Studio's compiler on Windows by itself.
    if !cfg!(windows)
        && !["c++", "g++", "clang++"]
            .iter()
            .any(|cxx| runs(Path::new(cxx)))
    {
        missing.push("a C++ compiler");
    }
    missing
}

/// Whether the Vulkan SDK (headers and the shader compiler) is installed.
fn has_vulkan() -> bool {
    let glslc = Command::new("glslc")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    let headers = std::env::var_os("VULKAN_SDK").is_some()
        || Path::new("/usr/include/vulkan/vulkan.h").is_file()
        || Path::new("/usr/local/include/vulkan/vulkan.h").is_file();
    glslc && headers
}

/// Builds ZONOS3's server and keeps only the program (`bin/`) and the
/// English reading heads it needs; the source and the build go.
fn build_zonos(run: &Runner) -> Result<(), String> {
    let layout = run.layout;
    let cmake = find_cmake(run)?;
    let source = layout.zonos_source().join("servers").join("ggml");
    let build = layout.root.join("zonos3-build");
    let jobs = std::thread::available_parallelism()
        .map_or(2, |cores| (cores.get() / 2).max(1))
        .to_string();
    let attempt = |kind: &str| -> Result<(), String> {
        // A build cut short (a cancel, a closed editor) carries on where it
        // stopped, unless it was for another kind of graphics.
        let kind_file = build.join("axcenity-build-kind.txt");
        if fs::read_to_string(&kind_file).ok().as_deref() != Some(kind) {
            let _ = fs::remove_dir_all(&build);
            fs::create_dir_all(&build).map_err(|err| err.to_string())?;
            fs::write(&kind_file, kind).map_err(|err| err.to_string())?;
        }
        let mut configure = Command::new(&cmake);
        configure
            .arg("-S")
            .arg(&source)
            .arg("-B")
            .arg(&build)
            .args(["-DCMAKE_BUILD_TYPE=Release", "-DBUILD_SHARED_LIBS=OFF"]);
        if kind == "vulkan" {
            configure.arg("-DGGML_VULKAN=ON");
        }
        run.run(&mut configure)?;
        run.run(Command::new(&cmake).arg("--build").arg(&build).args([
            "--config",
            "Release",
            "--target",
            "zonos3-server",
            "-j",
            &jobs,
        ]))
    };
    let kind = if cfg!(target_os = "macos") {
        attempt("metal").map(|()| "metal")?
    } else if has_vulkan() {
        match attempt("vulkan") {
            Ok(()) => "vulkan",
            Err(_) if !run.cancel.load(Ordering::Relaxed) => attempt("cpu").map(|()| "cpu")?,
            Err(err) => return Err(err),
        }
    } else {
        attempt("cpu").map(|()| "cpu")?
    };
    let program = find_file(&build, &exe("zonos3-server"), 3)
        .ok_or("the ZONOS3 build finished without its server program")?;
    let bin = layout.root.join("bin");
    fs::create_dir_all(&bin).map_err(|err| err.to_string())?;
    let kept = bin.join(exe("zonos3-server"));
    fs::copy(&program, &kept).map_err(|err| format!("could not keep the ZONOS3 server: {err}"))?;
    make_runnable(&kept)?;
    let heads = layout
        .zonos_source()
        .join("assets/laci_heads/zonos3_mini_heads.json");
    fs::create_dir_all(layout.model_dir(Model::Zonos)).map_err(|err| err.to_string())?;
    fs::copy(&heads, zonos_heads(layout))
        .map_err(|err| format!("could not keep ZONOS3's reading heads: {err}"))?;
    let _ = fs::remove_dir_all(&build);
    let _ = fs::remove_dir_all(layout.zonos_source());
    write_marker(
        layout,
        "zonos3-server",
        &format!("{{\"build\":\"{kind}\"}}"),
    )
}

/// Where ZONOS3's English reading heads are kept.
pub(crate) fn zonos_heads(layout: &Layout) -> PathBuf {
    layout.model_dir(Model::Zonos).join("laci_heads_en.json")
}

/// CMake: the installed one, else one put in the add-on's Python.
fn find_cmake(run: &Runner) -> Result<PathBuf, String> {
    let system = Command::new("cmake")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if system {
        return Ok(PathBuf::from("cmake"));
    }
    run.pip(&["cmake"])?;
    let scripts = run
        .layout
        .python()
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    Ok(scripts.join(exe("cmake")))
}

/// The first file named `name` in `dir`, at most `depth` folders down.
fn find_file(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.is_file() {
        return Some(direct);
    }
    if depth == 0 {
        return None;
    }
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .find_map(|entry| find_file(&entry.path(), name, depth - 1))
}

/// `install.log`, which every command's output goes to.
struct Log {
    path: PathBuf,
}

impl Log {
    fn open(layout: &Layout) -> Result<Log, String> {
        let path = layout.root.join("install.log");
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|err| format!("could not write the install log: {err}"))?;
        Ok(Log { path })
    }

    fn file(&self) -> Result<fs::File, String> {
        fs::OpenOptions::new()
            .append(true)
            .open(&self.path)
            .map_err(|err| err.to_string())
    }

    /// Its last `lines` lines.
    fn tail(&self, lines: usize) -> String {
        let text = fs::read_to_string(&self.path).unwrap_or_default();
        let all: Vec<&str> = text.lines().collect();
        all[all.len().saturating_sub(lines)..].join("\n")
    }
}

/// Runs the install's commands, logged and stoppable.
struct Runner<'a> {
    layout: &'a Layout,
    log: Log,
    cancel: &'a AtomicBool,
}

impl Runner<'_> {
    /// `uv` with the add-on's own Python and caches, inside its folder.
    fn uv_command(&self) -> Command {
        let mut command = Command::new(self.layout.uv());
        command
            .env(
                "UV_PYTHON_INSTALL_DIR",
                self.layout.root.join("python-installs"),
            )
            .env("UV_PYTHON_PREFERENCE", "only-managed")
            .env("UV_NO_CACHE", "1")
            .env("UV_NO_CONFIG", "1");
        command
    }

    fn uv(&self, args: &[&str], path: Option<&Path>) -> Result<(), String> {
        let mut command = self.uv_command();
        command.args(args);
        if let Some(path) = path {
            command.arg(path);
        }
        self.run(&mut command)
    }

    /// `uv pip install` into the add-on's Python.
    fn pip(&self, args: &[&str]) -> Result<(), String> {
        let mut command = self.uv_command();
        command
            .args(["pip", "install", "--python"])
            .arg(self.layout.python())
            .args(args);
        self.run(&mut command)
    }

    /// Runs `command`, its output into the log; stops it when cancelled.
    fn run(&self, command: &mut Command) -> Result<(), String> {
        self.spawn(command, false).map(|_| ())
    }

    /// As [`Runner::run`], answering with what it printed.
    fn output(&self, command: &mut Command) -> Result<String, String> {
        self.spawn(command, true)
    }

    fn spawn(&self, command: &mut Command, keep: bool) -> Result<String, String> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err("the install was stopped".into());
        }
        let mut file = self.log.file()?;
        let _ = writeln!(file, "\n$ {command:?}");
        let out = if keep {
            Stdio::piped()
        } else {
            Stdio::from(self.log.file()?)
        };
        let mut child = command
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(Stdio::from(self.log.file()?))
            .spawn()
            .map_err(|err| format!("could not run {:?}: {err}", command.get_program()))?;
        let reader = child.stdout.take().map(|mut stdout| {
            std::thread::spawn(move || {
                let mut text = String::new();
                let _ = stdout.read_to_string(&mut text);
                text
            })
        });
        let status = loop {
            if let Some(status) = child.try_wait().map_err(|err| err.to_string())? {
                break status;
            }
            if self.cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("the install was stopped".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let text = reader
            .and_then(|reader| reader.join().ok())
            .unwrap_or_default();
        let _ = file.write_all(text.as_bytes());
        if status.success() {
            Ok(text)
        } else {
            Err(format!(
                "{:?} failed ({status}):\n{}",
                command.get_program(),
                self.log.tail(12)
            ))
        }
    }
}
