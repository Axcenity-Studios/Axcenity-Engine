//! The queue lock (`gpu_lock.rs`): wgpu-core 30 deadlocks when one thread
//! compacts a BLAS while another submits, and the lock keeps them apart.
//! The Assets panel's picture thread submitting while the Scene View
//! compacted froze the editor on Overgrown Street's loading screen.

use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use wgpu::util::DeviceExt;

/// How long both threads may go without a step before they're taken to
/// be stuck.
const STUCK: Duration = Duration::from_secs(10);

/// One thread builds and compacts a one-triangle BLAS over and over while
/// another submits empty command buffers, for `run`, each through the
/// queue lock when `locked`. Whether both kept going: on a deadlock they
/// stop (and are left stuck, to end with the test's process).
fn compact_while_submitting(
    device: wgpu::Device,
    queue: wgpu::Queue,
    locked: bool,
    run: Duration,
) -> bool {
    let stop = Arc::new(AtomicBool::new(false));
    let steps = Arc::new(AtomicUsize::new(0));
    let compactions = Arc::new(AtomicUsize::new(0));
    let submit = move |queue: &wgpu::Queue, commands: wgpu::CommandBuffer| {
        if locked {
            crate::gpu_lock::submit(queue, [commands]);
        } else {
            queue.submit([commands]);
        }
    };
    let compactor = {
        let (device, queue) = (device.clone(), queue.clone());
        let (stop, steps, compactions) = (stop.clone(), steps.clone(), compactions.clone());
        std::thread::spawn(move || {
            let corners: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
            let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("queue lock test triangle"),
                contents: bytemuck::cast_slice(&corners),
                usage: wgpu::BufferUsages::BLAS_INPUT,
            });
            let size = wgpu::BlasTriangleGeometrySizeDescriptor {
                vertex_format: wgpu::VertexFormat::Float32x3,
                vertex_count: 3,
                index_format: None,
                index_count: None,
                flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE,
            };
            while !stop.load(Ordering::Relaxed) {
                let blas = device.create_blas(
                    &wgpu::CreateBlasDescriptor {
                        label: Some("queue lock test BLAS"),
                        flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE
                            | wgpu::AccelerationStructureFlags::ALLOW_COMPACTION,
                        update_mode: wgpu::AccelerationStructureUpdateMode::Build,
                    },
                    wgpu::BlasGeometrySizeDescriptors::Triangles {
                        descriptors: vec![size.clone()],
                    },
                );
                let mut encoder = device.create_command_encoder(&Default::default());
                let entry = wgpu::BlasBuildEntry {
                    blas: &blas,
                    geometry: wgpu::BlasGeometries::TriangleGeometries(vec![
                        wgpu::BlasTriangleGeometry {
                            size: &size,
                            vertex_buffer: &vertices,
                            first_vertex: 0,
                            vertex_stride: 12,
                            index_buffer: None,
                            first_index: None,
                            transform_buffer: None,
                            transform_buffer_offset: None,
                        },
                    ]),
                };
                encoder.build_acceleration_structures([&entry], None);
                submit(&queue, encoder.finish());
                blas.prepare_compaction_async(|_| {});
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
                if blas.ready_for_compaction() {
                    let _compacted = if locked {
                        crate::gpu_lock::compact_blas(&queue, &blas)
                    } else {
                        queue.compact_blas(&blas)
                    };
                    compactions.fetch_add(1, Ordering::Relaxed);
                }
                steps.fetch_add(1, Ordering::Relaxed);
            }
        })
    };
    let submitter = {
        let (stop, steps) = (stop.clone(), steps.clone());
        std::thread::spawn(move || {
            let mut count = 0_u32;
            while !stop.load(Ordering::Relaxed) {
                let encoder = device.create_command_encoder(&Default::default());
                submit(&queue, encoder.finish());
                count += 1;
                if count.is_multiple_of(64) {
                    let _ = device.poll(wgpu::PollType::Poll);
                }
                steps.fetch_add(1, Ordering::Relaxed);
            }
        })
    };
    let started = Instant::now();
    let (mut last, mut moved) = (0, Instant::now());
    while started.elapsed() < run {
        std::thread::sleep(Duration::from_millis(50));
        let now = steps.load(Ordering::Relaxed);
        if now != last {
            (last, moved) = (now, Instant::now());
        } else if moved.elapsed() > STUCK {
            eprintln!(
                "stuck after {:.1} s, {} compactions",
                started.elapsed().as_secs_f32(),
                compactions.load(Ordering::Relaxed)
            );
            return false;
        }
    }
    stop.store(true, Ordering::Relaxed);
    compactor.join().unwrap();
    submitter.join().unwrap();
    let compacted = compactions.load(Ordering::Relaxed);
    eprintln!("{compacted} compactions in {:.1} s", run.as_secs_f32());
    assert!(compacted > 0, "the driver compacted nothing");
    true
}

#[test]
fn compacting_while_another_thread_submits_never_deadlocks() {
    let Some((device, queue)) = ray_test_device() else {
        eprintln!("skipped: no GPU with hardware ray tracing on this machine");
        return;
    };
    assert!(compact_while_submitting(
        device,
        queue,
        true,
        Duration::from_secs(20)
    ));
}

/// Without the lock wgpu-core 30 deadlocks (`Queue::compact_blas` takes
/// the pending writes then the command indices, a submit the other way
/// round). Ignored: it leaves two threads stuck. Run it with `--ignored`
/// after a wgpu update: once it fails, wgpu takes its locks in one order
/// and `gpu_lock` can go.
#[test]
#[ignore = "leaves two threads deadlocked; shows why gpu_lock exists"]
fn without_the_lock_compacting_while_another_thread_submits_deadlocks() {
    let Some((device, queue)) = ray_test_device() else {
        eprintln!("skipped: no GPU with hardware ray tracing on this machine");
        return;
    };
    assert!(
        !compact_while_submitting(device, queue, false, Duration::from_secs(120)),
        "no deadlock in two minutes: wgpu may have fixed its lock order"
    );
}
