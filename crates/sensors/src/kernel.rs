use crate::Values;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// The readings the kernel offers in `/proc` and `/sys`.
pub struct Kernel {
    root: PathBuf,
    previous: Option<(u64, u64)>,
}

impl Kernel {
    /// Reads `proc` and `sys` below `root`, which is `/` except in tests.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), previous: None }
    }

    /// The current readings. `cpu.load` needs two readings, so the first one lacks it.
    pub fn read(&mut self) -> Values {
        let mut values = Values::new();
        self.cpu_load(&mut values);
        self.memory(&mut values);
        self.chips(&mut values);
        values
    }

    fn cpu_load(&mut self, values: &mut Values) {
        let Some((busy, total)) =
            fs::read_to_string(self.root.join("proc/stat")).ok().as_deref().and_then(cpu_times)
        else {
            return;
        };
        if let Some((old_busy, old_total)) = self.previous.replace((busy, total))
            && total > old_total
        {
            let busy = busy.saturating_sub(old_busy) as f64;
            put(values, "cpu.load", (100.0 * busy / (total - old_total) as f64).min(100.0));
        }
    }

    fn memory(&self, values: &mut Values) {
        let Ok(text) = fs::read_to_string(self.root.join("proc/meminfo")) else { return };
        let field = |name: &str| -> Option<f64> {
            let line = text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))?;
            line.split_whitespace().next()?.parse().ok()
        };
        if let (Some(total), Some(available)) = (field("MemTotal"), field("MemAvailable"))
            && total > 0.0
        {
            put(values, "memory.used", 100.0 * (total - available) / total);
        }
    }

    /// Looks the chips up by name every time, because their numbers change between boots and a
    /// driver can come and go.
    fn chips(&self, values: &mut Values) {
        let Ok(folders) = fs::read_dir(self.root.join("sys/class/hwmon")) else { return };
        let mut best_gpu = None;
        for folder in folders.flatten().map(|f| f.path()) {
            let Ok(name) = fs::read_to_string(folder.join("name")) else { continue };
            match name.trim() {
                "k10temp" | "zenpower" | "coretemp" => {
                    copy(values, "cpu.temperature", &folder.join("temp1_input"), 1e3);
                }
                "corsairpsu" => {
                    copy(values, "psu.power", &folder.join("power1_input"), 1e6);
                    copy(values, "psu.temperature", &folder.join("temp2_input"), 1e3);
                }
                "amdgpu" => {
                    // With more than one, show the card with the most memory.
                    let memory = number(&folder.join("device/mem_info_vram_total")).unwrap_or(0.0);
                    if best_gpu.as_ref().is_none_or(|(most, _)| memory > *most) {
                        best_gpu = Some((memory, folder));
                    }
                }
                _ => {}
            }
        }
        if let Some((total, folder)) = best_gpu {
            copy(values, "gpu.temperature", &folder.join("temp1_input"), 1e3);
            copy(values, "gpu.hotspot", &folder.join("temp2_input"), 1e3);
            copy(values, "gpu.memory.temperature", &folder.join("temp3_input"), 1e3);
            copy(values, "gpu.fan.speed", &folder.join("fan1_input"), 1.0);
            copy(values, "gpu.power", &folder.join("power1_average"), 1e6);
            copy(values, "gpu.load", &folder.join("device/gpu_busy_percent"), 1.0);
            if let Some(used) = number(&folder.join("device/mem_info_vram_used"))
                && total > 0.0
            {
                put(values, "gpu.memory.used", 100.0 * used / total);
            }
        }
    }
}

/// Busy and total time from the first line of `/proc/stat`.
fn cpu_times(stat: &str) -> Option<(u64, u64)> {
    let line = stat.lines().next()?.strip_prefix("cpu ")?;
    // Guest time, after the first eight fields, is already part of user time.
    let times: Vec<u64> =
        line.split_whitespace().take(8).map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let total = times.iter().try_fold(0u64, |sum, t| sum.checked_add(*t))?;
    let idle = times.get(3)?.checked_add(*times.get(4)?)?;
    Some((total - idle, total))
}

fn number(file: &Path) -> Option<f64> {
    fs::read_to_string(file).ok()?.trim().parse().ok()
}

fn copy(values: &mut Values, name: &str, file: &Path, divisor: f64) {
    if let Some(value) = number(file) {
        put(values, name, value / divisor);
    }
}

fn put(values: &mut Values, name: &str, value: f64) {
    if value.is_finite() {
        values.insert(name.to_owned(), value);
    }
}
