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
    #[cfg(windows)]
    {
        windows_sample()
    }
    #[cfg(not(windows))]
    {
        unix_sample()
    }
}

#[cfg(not(windows))]
fn unix_sample() -> HostMetrics {
    use std::process::Command;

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

#[cfg(windows)]
mod win {
    use super::HostMetrics;
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetSystemTimes;

    fn filetime_to_u64(time: &FILETIME) -> u64 {
        ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
    }

    pub fn sample() -> HostMetrics {
        let mut result = HostMetrics::default();

        // CPU: cumulative idle + (kernel + user) ticks in 100ns units. The app
        // derives cpu_percent from the delta between consecutive samples.
        let mut idle = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let mut kernel = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let mut user = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        // SAFETY: All three pointers refer to valid, writable FILETIME values.
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0 {
            result.cpu_idle = filetime_to_u64(&idle);
            result.cpu_total = filetime_to_u64(&kernel).saturating_add(filetime_to_u64(&user));
        }

        // Physical memory.
        // SAFETY: MEMORYSTATUSEX is a plain C struct; zeroed is a valid initial
        // state as long as dwLength is set before the call.
        unsafe {
            let mut status: MEMORYSTATUSEX = std::mem::zeroed();
            status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            if GlobalMemoryStatusEx(&mut status) != 0 {
                result.memory_total = status.ullTotalPhys;
                result.memory_used = status.ullTotalPhys.saturating_sub(status.ullAvailPhys);
            }
        }

        // Disk usage of the Windows system drive (e.g. "C:\").
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
        let root = format!("{drive}\\");
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        let mut total: u64 = 0;
        let mut free: u64 = 0;
        // SAFETY: The path is null-terminated UTF-16; total/free are valid out pointers.
        if unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), std::ptr::null_mut(), &mut total, &mut free) } != 0 {
            result.disk_total = total;
            result.disk_used = total.saturating_sub(free);
        }

        result
    }
}

#[cfg(windows)]
fn windows_sample() -> HostMetrics {
    win::sample()
}
