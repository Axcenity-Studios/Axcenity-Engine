//! The computer a report was measured on: operating system, processor and
//! memory. Read without `unsafe` (the workspace denies it): `/proc` on
//! Linux, `reg` and PowerShell on Windows, `sysctl` and `sw_vers` on macOS.
//! Anything that couldn't be read is `None`, never a guess.

use std::process::Command;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// The computer, as far as it could be read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Machine {
    /// "linux", "windows" or "macos".
    pub os: String,
    /// The system's own name and version, e.g. "Fedora Linux 45, kernel
    /// 7.3.4".
    #[serde(default)]
    pub os_version: Option<String>,
    /// The processor's name, e.g. "AMD Ryzen 9 9950X3D 16-Core Processor".
    #[serde(default)]
    pub cpu: Option<String>,
    /// Physical cores, where the system says: `/proc/cpuinfo` on Linux,
    /// `Win32_Processor` on Windows, `hw.physicalcpu` on macOS.
    #[serde(default)]
    pub cpu_cores: Option<u32>,
    /// Threads the process may run at once: fewer than the computer's
    /// while it is pinned to some of them (`taskset`).
    pub cpu_threads: u32,
    /// The computer's threads (logical processors), where the system says:
    /// `/proc/cpuinfo` on Linux, `NUMBER_OF_PROCESSORS` on Windows,
    /// `hw.logicalcpu` on macOS.
    #[serde(default)]
    pub cpu_logical: Option<u32>,
    /// The computer's memory in bytes.
    #[serde(default)]
    pub memory_bytes: Option<u64>,
}

impl Machine {
    /// This computer. Read once a run (a Windows read starts PowerShell),
    /// then kept.
    pub fn current() -> Machine {
        static MACHINE: OnceLock<Machine> = OnceLock::new();
        MACHINE.get_or_init(read).clone()
    }

    /// "16 cores, 32 threads", with the threads this run had where it was
    /// pinned to fewer: "16 cores, 32 threads (16 for this run)".
    pub fn cores_and_threads(&self) -> String {
        let threads = self.cpu_logical.unwrap_or(self.cpu_threads);
        let mut text = match self.cpu_cores {
            Some(cores) => format!("{cores} cores, {threads} threads"),
            None => format!("{threads} threads"),
        };
        if threads != self.cpu_threads {
            text.push_str(&format!(" ({} for this run)", self.cpu_threads));
        }
        text
    }

    /// The computer as Markdown lines (no heading).
    pub fn markdown(&self) -> String {
        let unknown = || "not known".to_owned();
        let cpu = format!(
            "{}, {}",
            self.cpu.clone().unwrap_or_else(unknown),
            self.cores_and_threads()
        );
        format!(
            "- System: {}\n- CPU: {cpu}\n- Memory: {}\n",
            self.os_version.clone().unwrap_or_else(|| self.os.clone()),
            self.memory_bytes
                .map(crate::gpu::gib)
                .unwrap_or_else(unknown)
        )
    }
}

fn read() -> Machine {
    let threads = std::thread::available_parallelism()
        .map(|count| count.get() as u32)
        .unwrap_or(1);
    let mut machine = Machine {
        os: std::env::consts::OS.to_owned(),
        cpu_threads: threads,
        ..Machine::default()
    };
    match std::env::consts::OS {
        "linux" => {
            let cpuinfo =
                axcenity_platform::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
            machine.cpu = linux_cpu_name(&cpuinfo);
            machine.cpu_cores = linux_cores(&cpuinfo);
            machine.cpu_logical = linux_threads(&cpuinfo);
            machine.memory_bytes = axcenity_platform::fs::read_to_string("/proc/meminfo")
                .ok()
                .and_then(|text| linux_memory(&text));
            let release =
                axcenity_platform::fs::read_to_string("/etc/os-release").unwrap_or_default();
            let kernel = axcenity_platform::fs::read_to_string("/proc/sys/kernel/osrelease").ok();
            machine.os_version = linux_version(&release, kernel.as_deref());
        }
        "windows" => {
            machine.cpu = run(
                "reg",
                &[
                    "query",
                    r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0",
                    "/v",
                    "ProcessorNameString",
                ],
            )
            .and_then(|text| registry_value(&text, "ProcessorNameString"));
            // One PowerShell for both, as each start takes a while.
            let (memory, cores) = run(
                "powershell",
                &["-NoProfile", "-Command", WINDOWS_MEMORY_AND_CORES],
            )
            .map_or((None, None), |text| windows_memory_and_cores(&text));
            machine.memory_bytes = memory;
            machine.cpu_cores = cores;
            machine.cpu_logical = std::env::var("NUMBER_OF_PROCESSORS")
                .ok()
                .and_then(|text| text.trim().parse().ok())
                .filter(|&threads| threads > 0);
            machine.os_version = run("cmd", &["/C", "ver"])
                .map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty());
        }
        "macos" => {
            machine.cpu = run("sysctl", &["-n", "machdep.cpu.brand_string"])
                .map(|text| text.trim().to_owned());
            machine.memory_bytes =
                run("sysctl", &["-n", "hw.memsize"]).and_then(|text| text.trim().parse().ok());
            machine.cpu_cores = run("sysctl", &["-n", "hw.physicalcpu"])
                .and_then(|text| text.trim().parse().ok())
                .filter(|&cores| cores > 0);
            machine.cpu_logical = run("sysctl", &["-n", "hw.logicalcpu"])
                .and_then(|text| text.trim().parse().ok())
                .filter(|&threads| threads > 0);
            machine.os_version =
                run("sw_vers", &["-productVersion"]).map(|text| format!("macOS {}", text.trim()));
        }
        _ => {}
    }
    machine
}

/// The memory in bytes, then the physical cores of every processor, one a
/// line.
const WINDOWS_MEMORY_AND_CORES: &str = "(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory; \
     (Get-CimInstance Win32_Processor | Measure-Object -Property NumberOfCores -Sum).Sum";

/// [`WINDOWS_MEMORY_AND_CORES`]'s two lines; either can be missing.
fn windows_memory_and_cores(output: &str) -> (Option<u64>, Option<u32>) {
    let mut lines = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let memory = lines.next().and_then(|line| line.parse().ok());
    let cores = lines
        .next()
        .and_then(|line| line.parse().ok())
        .filter(|&cores| cores > 0);
    (memory, cores)
}

/// A command's output, or `None` if it couldn't run or failed.
fn run(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn linux_cpu_name(cpuinfo: &str) -> Option<String> {
    cpuinfo
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once(':')?;
            matches!(key.trim(), "model name" | "Model" | "Hardware").then(|| value.trim())
        })
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

/// Distinct (package, core) pairs: the physical cores.
fn linux_cores(cpuinfo: &str) -> Option<u32> {
    let mut cores = std::collections::BTreeSet::new();
    for block in cpuinfo.split("\n\n") {
        let field = |name: &str| {
            block.lines().find_map(|line| {
                let (key, value) = line.split_once(':')?;
                (key.trim() == name).then(|| value.trim().to_owned())
            })
        };
        if let (Some(package), Some(core)) = (field("physical id"), field("core id")) {
            cores.insert((package, core));
        }
    }
    (!cores.is_empty()).then_some(cores.len() as u32)
}

/// The `processor` entries: every logical processor, whatever the
/// process is pinned to.
fn linux_threads(cpuinfo: &str) -> Option<u32> {
    let count = cpuinfo
        .lines()
        .filter(|line| {
            line.split_once(':')
                .is_some_and(|(key, _)| key.trim() == "processor")
        })
        .count();
    (count > 0).then_some(count as u32)
}

fn linux_memory(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|line| line.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib * 1024)
}

fn linux_version(os_release: &str, kernel: Option<&str>) -> Option<String> {
    let name = os_release.lines().find_map(|line| {
        let value = line.strip_prefix("PRETTY_NAME=")?;
        Some(value.trim_matches('"').to_owned())
    });
    let kernel = kernel.map(str::trim).filter(|kernel| !kernel.is_empty());
    match (name, kernel) {
        (Some(name), Some(kernel)) => Some(format!("{name}, kernel {kernel}")),
        (Some(name), None) => Some(name),
        (None, Some(kernel)) => Some(format!("Linux, kernel {kernel}")),
        (None, None) => None,
    }
}

/// A value from `reg query`'s output: `    Name    REG_SZ    value`.
fn registry_value(output: &str, name: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let rest = line.trim().strip_prefix(name)?;
        let value = rest.trim().split_once(char::is_whitespace)?.1.trim();
        (!value.is_empty()).then(|| value.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CPUINFO: &str = "processor\t: 0\nmodel name\t: AMD Ryzen 9 9950X3D 16-Core Processor\nphysical id\t: 0\ncore id\t\t: 0\n\nprocessor\t: 1\nmodel name\t: AMD Ryzen 9 9950X3D 16-Core Processor\nphysical id\t: 0\ncore id\t\t: 0\n\nprocessor\t: 2\nmodel name\t: AMD Ryzen 9 9950X3D 16-Core Processor\nphysical id\t: 0\ncore id\t\t: 1\n";

    #[test]
    fn linux_files_are_read() {
        assert_eq!(
            linux_cpu_name(CPUINFO).as_deref(),
            Some("AMD Ryzen 9 9950X3D 16-Core Processor")
        );
        assert_eq!(linux_cores(CPUINFO), Some(2));
        assert_eq!(linux_cores("processor : 0\n"), None);
        assert_eq!(linux_threads(CPUINFO), Some(3));
        assert_eq!(linux_threads(""), None);
        assert_eq!(
            linux_memory("MemTotal:       65536000 kB\nMemFree: 1 kB\n"),
            Some(65_536_000 * 1024)
        );
        assert_eq!(
            linux_version(
                "NAME=Fedora\nPRETTY_NAME=\"Fedora Linux 45\"\n",
                Some("7.3.4\n")
            )
            .as_deref(),
            Some("Fedora Linux 45, kernel 7.3.4")
        );
        assert_eq!(linux_version("", None), None);
    }

    #[test]
    fn a_registry_value_is_read_from_reg_query() {
        let output = "\r\nHKEY_LOCAL_MACHINE\\HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0\r\n    ProcessorNameString    REG_SZ    AMD Ryzen 9 9950X3D 16-Core Processor          \r\n\r\n";
        assert_eq!(
            registry_value(output, "ProcessorNameString").as_deref(),
            Some("AMD Ryzen 9 9950X3D 16-Core Processor")
        );
        assert_eq!(registry_value(output, "Missing"), None);
    }

    #[test]
    fn windows_memory_and_cores_come_from_one_powershell() {
        assert_eq!(
            windows_memory_and_cores("68496162816\r\n16\r\n"),
            (Some(68_496_162_816), Some(16))
        );
        assert_eq!(
            windows_memory_and_cores("68496162816\r\n"),
            (Some(68_496_162_816), None)
        );
        assert_eq!(windows_memory_and_cores("\r\n"), (None, None));
        assert_eq!(windows_memory_and_cores("x\r\n0\r\n"), (None, None));
    }

    /// A run pinned to half the computer (R6 on the desktop) said "16
    /// cores, 16 threads" of a 32-thread processor.
    #[test]
    fn a_pinned_run_names_the_computers_threads_and_its_own() {
        let machine = Machine {
            cpu_cores: Some(16),
            cpu_threads: 16,
            cpu_logical: Some(32),
            ..Machine::default()
        };
        assert_eq!(
            machine.cores_and_threads(),
            "16 cores, 32 threads (16 for this run)"
        );
        let unpinned = Machine {
            cpu_threads: 32,
            ..machine.clone()
        };
        assert_eq!(unpinned.cores_and_threads(), "16 cores, 32 threads");
        let old = Machine {
            cpu_cores: None,
            cpu_threads: 8,
            ..Machine::default()
        };
        assert_eq!(old.cores_and_threads(), "8 threads");
    }

    #[test]
    fn this_machine_has_at_least_its_system_and_threads() {
        let machine = Machine::current();
        assert_eq!(machine.os, std::env::consts::OS);
        assert!(machine.cpu_threads >= 1);
        if cfg!(target_os = "linux") {
            assert!(machine.memory_bytes.is_some_and(|bytes| bytes > 0));
        }
        assert!(machine.markdown().contains("- CPU: "));
    }
}
