use std::collections::HashMap;
use std::fs;

/// Tracks per-process CPU usage and kills processes exceeding the threshold.
pub struct ResourceMonitor {
    /// CPU usage threshold as percentage (e.g., 80.0 means 80%)
    pub cpu_threshold: f64,
    /// Previous CPU time readings per PID for delta calculation
    prev_cpu_times: HashMap<u32, u64>,
    /// Previous total system time for delta calculation
    prev_total_time: u64,
}

#[derive(Debug, Clone)]
pub struct ProcessStats {
    pub pid: u32,
    pub cpu_percent: f64,
    pub memory_kb: u64,
}

impl ResourceMonitor {
    pub fn new(cpu_threshold: f64) -> Self {
        ResourceMonitor {
            cpu_threshold,
            prev_cpu_times: HashMap::new(),
            prev_total_time: 0,
        }
    }

    /// Read total CPU time from /proc/stat (sum of all fields on first line).
    fn read_total_cpu_time() -> u64 {
        if let Ok(stat) = fs::read_to_string("/proc/stat") {
            if let Some(line) = stat.lines().next() {
                return line
                    .split_whitespace()
                    .skip(1) // skip "cpu"
                    .filter_map(|s| s.parse::<u64>().ok())
                    .sum();
            }
        }
        0
    }

    /// Read process CPU time (utime + stime) from /proc/[pid]/stat.
    fn read_process_cpu_time(pid: u32) -> Option<u64> {
        let path = format!("/proc/{}/stat", pid);
        let data = fs::read_to_string(path).ok()?;
        let fields: Vec<&str> = data.split_whitespace().collect();
        if fields.len() < 15 {
            return None;
        }
        // Field 14 = utime, field 15 = stime (0-indexed: 13, 14)
        let utime: u64 = fields[13].parse().ok()?;
        let stime: u64 = fields[14].parse().ok()?;
        Some(utime + stime)
    }

    /// Read process RSS from /proc/[pid]/statm.
    fn read_process_memory_kb(pid: u32) -> u64 {
        let path = format!("/proc/{}/statm", pid);
        if let Ok(data) = fs::read_to_string(path) {
            if let Some(rss_pages) = data.split_whitespace().nth(1) {
                if let Ok(pages) = rss_pages.parse::<u64>() {
                    return pages * 4; // page size is typically 4KB
                }
            }
        }
        0
    }

    /// Sample CPU/memory for the given PIDs. Returns stats and list of PIDs over threshold.
    pub fn check_processes(&mut self, pids: &[u32]) -> (Vec<ProcessStats>, Vec<u32>) {
        let total_time = Self::read_total_cpu_time();
        let total_delta = total_time.saturating_sub(self.prev_total_time);

        let mut stats = Vec::with_capacity(pids.len());
        let mut over_threshold = Vec::new();

        let num_cpus = num_cpus();

        for &pid in pids {
            let proc_time = match Self::read_process_cpu_time(pid) {
                Some(t) => t,
                None => continue,
            };

            let prev = self.prev_cpu_times.get(&pid).copied().unwrap_or(0);
            let proc_delta = proc_time.saturating_sub(prev);

            let cpu_percent = if total_delta > 0 {
                (proc_delta as f64 / total_delta as f64) * 100.0 * num_cpus as f64
            } else {
                0.0
            };

            let memory_kb = Self::read_process_memory_kb(pid);

            self.prev_cpu_times.insert(pid, proc_time);

            let ps = ProcessStats {
                pid,
                cpu_percent,
                memory_kb,
            };

            if cpu_percent > self.cpu_threshold {
                over_threshold.push(pid);
            }

            stats.push(ps);
        }

        self.prev_total_time = total_time;
        (stats, over_threshold)
    }

    /// Kill a process by PID using SIGKILL.
    pub fn kill_process(pid: u32) -> bool {
        libc_kill(pid as i32, 9) == 0
    }

    pub fn remove_pid(&mut self, pid: u32) {
        self.prev_cpu_times.remove(&pid);
    }
}

fn num_cpus() -> usize {
    if let Ok(stat) = fs::read_to_string("/proc/stat") {
        stat.lines()
            .filter(|l| l.starts_with("cpu") && l.as_bytes().get(3).map_or(false, |c| c.is_ascii_digit()))
            .count()
    } else {
        1
    }
}

fn libc_kill(pid: i32, sig: i32) -> i32 {
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    unsafe { kill(pid, sig) }
}
