# AXP1 Windows checks and the slow DirectX 12 start

The AXP1 hand checks on Windows, run 2026-12-02 in Paul's Windows 11 virtual machine on the Fedora PC, and what they found about starting a game on a small graphics card. Results only: nothing here is a claim about hardware that wasn't used.

## The machine

- Windows 11 Pro (build 26300) in a libvirt/QEMU virtual machine on the Fedora PC, driven through the QEMU guest agent, with programs started in Paul's desktop session.
- Processor: the host's Ryzen 9 9950X3D passed through (`-cpu host`), **8 of its 32 threads**, 16 GB of memory.
- Graphics: the processor's built-in **Radeon 610M** (2 compute units, 2 GB), passed through with VFIO; driver 32.0.13018.6. The RX 9070 XT stays with Fedora, so this machine gives **no B0 Windows record**: that still needs the 9070 XT under Windows.
- Checkout: `main` at c61b0741 (after #696), release build (thin LTO) in 9 min 58 s.
- wgpu chose the 610M on **DirectX 12**, through the statically linked DXC (`Using static DXC for shader compilation`; `d3dcompiler_47.dll` never loaded), not WARP.

## Hand checks

| Check | Result |
|---|---|
| Suspend soak, `part`, `AXCENITY_TEST_SUSPEND_EVERY=300`, 10 min | **Passed**: 606 s, 11 suspend/resume cycles evenly spaced, no error, warning, panic, device-lost or surface-outdated line; screenshots at 3, 5.5, 8 and 10 min show the world drawn correctly. About 6 fps (GPU-bound, see below). |
| Sound soak, `audio` (a looped ambient sound and a chime), 3 min | **Log clean**: 10 cycles, no audio stream errors or rebuilds around any suspend. Whether the loop was heard coming back is Paul's ear check, not answered yet, so D's "sound intact" stays open. |
| Build Game `--target windows` on `part`, then the built `Hello Part.exe` | **Passed**: exit 0 (1,151 s, almost all compiling the player with `--profile game`); the 94 MB program and its 3.2 KB `data\game.axgame` started, drew the world (window capture at 100 s) and closed on a close request. |
| Player launch options (C) | **All 16 passed**: `--help`, `--version`, `--version --json`, a project folder, a packed `.axgame`, `--size 1280x720` (client area exact), `--quality` Low, Medium, High and Ultra, `--graphics <file>`, `--watch`, `--dev`, two `--bench 300` runs, and a misspelled option and a `--bench` with no number (exit 1 with the expected message). |

Still for C and D: the same checks on the MacBook.

## Frame rate on the 610M

`part` at 1920×1080, `--bench 300`:

| Quality | fps | Frame (ms) | Waiting on the GPU (ms) |
|---|---|---|---|
| Automatic (High) | 6.4 | 157 | 155 |
| Low | 31.0 | 32 | 31 |

The CPU's stages came to about 1.9 ms. Automatic quality picked High on every real card, so #703 starts a card built into the processor that reports 2 GB or less on Low. Under Vulkan (`WGPU_BACKEND=vulkan`) the same card drew 5.0 and 23.3 fps: 20 to 25% slower than DirectX 12, the same direction as on the RX 9070 XT.

## Starting: 13 to 48 s before the first frame

`graphics pipelines ready` took **46.6 to 51.3 s** the first time each program ran and **13.0 to 13.7 s** every time after. On the RX 9070 XT the same step is about 0.9 s ([pipeline.md](../../rendering/pipeline.md)). The window was white and "(Not Responding)" the whole time and ignored its close button, since the device and pipelines were made on the window's thread. #706 moves them to a thread of their own.

A sampling profiler written for the purpose (xperf records no samples in this virtual machine) split it up:

| Phase | First start (48.4 s) | Later starts (13.7 s) |
|---|---|---|
| DXC (Microsoft's compiler, linked into the program) | about 10 s on all 8 threads (7.5 cores busy): LLVM's inliner, instruction combining, value numbering | the same 10 s: 90% of the samples |
| AMD's compiler (`amdxc64.dll`, DXIL to the card's code) | about 28 s on 3 threads | under 0.1% (AMD's cache in `AppData\Local\AMD\DxcCache`, keyed on the shaders, not the program's path) |
| One thread at the end | 3 to 8 s | about 3 s |

Vulkan on the same card: 27.4 s the first time, **0.2 s** after (the engine's pipeline cache, `pipeline_cache.rs`). Its `--quality Low` run still took 29 s to its first frame: the cache held the 4× MSAA pipelines and Low made them all again for 1×. #706 removes that second build, so the pipelines are made only for the starting settings.

## Why DirectX 12 starts are slow every time

- wgpu 30's DirectX 12 backend has no pipeline cache: `create_pipeline_cache` returns an empty object. Vulkan's is what makes its later starts 0.2 s.
- It keeps compiled shaders only in memory, per device (`ShaderCache`, keyed on the HLSL source naga writes, entry point, stage and shader model). Every launch runs naga and DXC again for every shader.
- Release builds give DXC no `-Od` (optimizations skipped). Only `InstanceFlags::DEBUG` (`WGPU_DEBUG=1`) does, together with debug information.
- The 0.9 s on the 9070 XT can't be explained by its 32 threads alone. 80 thread-seconds over 32 threads would still be 2.5 s, so DXC does much more work here than there. Which shaders, and how many, is the next check (step 8 below).

## Options

| Option | What it would save | Cost |
|---|---|---|
| **A. Keep DXC's output on disk** (DXIL keyed on a hash of the HLSL, entry point, stage, shader model and compiler version), through a small patch to wgpu-hal's `load_shader`, kept in `vendor/` as rapier and egui-wgpu are. A hit returns `CompiledShader::Precompiled`, which wgpu-hal already has | the 10 s of DXC on every later start (13.7 s to about 3 s on the 610M; most of 0.9 s on the 9070 XT) | a patch to carry through every wgpu upgrade, until it is offered upstream; a cache folder per card and driver, like Vulkan's |
| B. The same, offered to wgpu upstream, as the DirectX 12 side of `PipelineCache` | the same, with no patch to keep | time, and wgpu's review |
| C. Build DXIL ourselves and hand it to `create_shader_module_passthrough` (`Features::PASSTHROUGH_SHADERS`) | the same | reproduce wgpu's register mapping for every pipeline layout; breaks quietly when wgpu changes it. Not recommended |
| D. Vulkan on small built-in cards | 0.2 s later starts | 20 to 25% fewer frames; rejected as a default |
| E. Fewer or smaller shaders (entry points compiled for several pipelines, unused variants) | depends on step 8's count | per shader |

None of them shortens AMD's 28 s on a card's first start, which runs in the driver and only on 3 threads. #706 makes that wait a responsive window instead of a hung one.

**Recommendation**: A, then offer it upstream (B). It needs Paul's agreement to carry a wgpu-hal patch.

## Next on the PC (when it is free)

- Step 8: count the shaders DXC compiles at a start and how many entry points are compiled more than once (from the `wgpu_hal=debug` log kept on the Windows desktop), and time a start with `WGPU_DEBUG=1` (DXC `-Od`) and its frame rate at Low, to see whether skipping DXC's optimizer costs frames.
- Re-check #703 (Low on the 610M) and #706 (window answers, pipelines made once) on the 610M.
- The same DXC profile on the RX 9070 XT under Windows, with the B0 Windows record.

Logs and screenshots: `axp1-windows-checks` on the virtual machine's desktop (`s4` soak, `s4b` sound, `s5` Build Game, `s6` launch options, `s7` profile).
