use std::process::Command;

#[derive(Debug, Clone, Default)]
pub struct HostMetrics {
    pub cpu_total: u64,
    pub cpu_idle: u64,
    pub cpu_percent: f32,
    pub memory_total: u64,
    pub memory_used: u64,
    pub disk_total: u64,
    pub disk_used: u64,
}

pub fn sample() -> HostMetrics {
    let mut result=HostMetrics::default();
    if let Ok(stat)=std::fs::read_to_string("/proc/stat") {
        if let Some(line)=stat.lines().find(|line|line.starts_with("cpu ")) {
            let values:Vec<u64>=line.split_whitespace().skip(1).filter_map(|v|v.parse().ok()).collect();
            result.cpu_total=values.iter().sum(); result.cpu_idle=values.get(3).copied().unwrap_or(0)+values.get(4).copied().unwrap_or(0);
        }
    }
    if let Ok(mem)=std::fs::read_to_string("/proc/meminfo") {
        let value=|key:&str|->u64 { mem.lines().find(|line|line.starts_with(key)).and_then(|line|line.split_whitespace().nth(1)).and_then(|n|n.parse::<u64>().ok()).unwrap_or(0)*1024 };
        result.memory_total=value("MemTotal:"); let available=value("MemAvailable:"); result.memory_used=result.memory_total.saturating_sub(available);
    }
    if let Ok(output)=Command::new("df").args(["-P","-B1","/"]).output() {
        if output.status.success() { if let Some(line)=String::from_utf8_lossy(&output.stdout).lines().nth(1) { let values:Vec<u64>=line.split_whitespace().skip(1).take(3).filter_map(|v|v.parse().ok()).collect(); result.disk_total=values.first().copied().unwrap_or(0); result.disk_used=values.get(1).copied().unwrap_or(0); } }
    }
    result
}
