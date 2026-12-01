//! What wgpu's memory allocator holds, by name, for a performance report's
//! notes: the memory the renderer's own counts (`RenderStats::memory_note`)
//! leave out, such as ray tracing's acceleration structures, and how much
//! of the memory taken from the driver is in use.
//!
//! wgpu sub-allocates resources from big blocks of driver memory and gives
//! a block back only once all of it is free, so memory freed in the middle
//! of a block (an uncompacted BLAS after compaction, say) stays taken from
//! the driver: it's "reserved" here but not "allocated", and later
//! resources reuse it.

/// The allocator's totals, then the biggest names by memory, in MB, or
/// `None` where the backend doesn't report (GL, and the browser).
pub fn note(device: &wgpu::Device) -> Option<String> {
    device.generate_allocator_report().map(|report| of(&report))
}

/// How many names [`of`] lists, biggest first.
const NAMES: usize = 10;

fn of(report: &wgpu::AllocatorReport) -> String {
    let mb = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
    let mut names: Vec<(&str, u64, u32)> = Vec::new();
    for allocation in &report.allocations {
        let name = if allocation.name.is_empty() {
            "unnamed"
        } else {
            allocation.name.as_str()
        };
        match names.iter_mut().find(|(known, _, _)| *known == name) {
            Some((_, bytes, count)) => {
                *bytes += allocation.size;
                *count += 1;
            }
            None => names.push((name, allocation.size, 1)),
        }
    }
    // Biggest first; equal sizes by name, so a note reads the same each run.
    names.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let biggest: Vec<String> = names
        .iter()
        .take(NAMES)
        .map(|(name, bytes, count)| format!("{name} {:.1} ({count})", mb(*bytes)))
        .collect();
    format!(
        "GPU allocator {:.0} MB allocated in {:.0} MB reserved ({} blocks); biggest: {}",
        mb(report.total_allocated_bytes),
        mb(report.total_reserved_bytes),
        report.blocks.len(),
        biggest.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allocation(name: &str, size: u64) -> wgpu::wgt::AllocationReport {
        wgpu::wgt::AllocationReport {
            name: name.to_owned(),
            offset: 0,
            size,
        }
    }

    #[test]
    fn the_note_sums_each_name_biggest_first() {
        const MB: u64 = 1024 * 1024;
        let report = wgpu::AllocatorReport {
            allocations: vec![
                allocation("mesh BLAS", MB),
                allocation("", 3 * MB),
                allocation("mesh BLAS (compacted)", MB / 2),
                allocation("mesh BLAS", 3 * MB),
            ],
            blocks: Vec::new(),
            total_allocated_bytes: 7 * MB + MB / 2,
            total_reserved_bytes: 256 * MB,
        };
        assert_eq!(
            of(&report),
            "GPU allocator 8 MB allocated in 256 MB reserved (0 blocks); biggest: \
             mesh BLAS 4.0 (2), unnamed 3.0 (1), mesh BLAS (compacted) 0.5 (1)"
        );
    }
}
