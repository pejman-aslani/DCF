use bollard::container::{MemoryStatsStats, Stats, StatsOptions};
use bollard::errors::Error as BollardError;
use bollard::Docker;
use iced::futures::StreamExt;
use iced::futures::SinkExt;
use iced::futures::channel::mpsc;
use iced::futures::stream::{self, BoxStream, Stream};
use std::pin::Pin;
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct ContainerSample {
    pub id: String,
    pub cpu_percent: f32,
    pub mem_used: u64,
    /// Raw limit kept for future displays; the UI derives percentages from it.
    #[allow(dead_code)]
    pub mem_limit: u64,
    pub mem_percent: f32,
    pub net_rx_bps: f64,
    pub net_tx_bps: f64,
    pub blk_read_bps: f64,
    pub blk_write_bps: f64,
    pub pids: u64,
}

impl ContainerSample {
    pub fn net_total_bps(&self) -> f64 {
        self.net_rx_bps + self.net_tx_bps
    }
}

type StatsStream = BoxStream<'static, Result<Stats, BollardError>>;

struct StatsState {
    docker: Docker,
    id: String,
    inner: Option<StatsStream>,
    prev_at_ms: Option<i64>,
    prev_rx: u64,
    prev_tx: u64,
    prev_blk_read: u64,
    prev_blk_write: u64,
}

impl StatsState {
    fn new(docker: Docker, id: String) -> Self {
        Self {
            docker,
            id,
            inner: None,
            prev_at_ms: None,
            prev_rx: 0,
            prev_tx: 0,
            prev_blk_read: 0,
            prev_blk_write: 0,
        }
    }

    fn sample(&mut self, stats: &Stats) -> ContainerSample {
        let cpu_percent = cpu_percent(
            stats.cpu_stats.cpu_usage.total_usage,
            stats.precpu_stats.cpu_usage.total_usage,
            stats.cpu_stats.system_cpu_usage,
            stats.precpu_stats.system_cpu_usage,
            stats.cpu_stats.online_cpus,
        );

        let mem_usage = stats.memory_stats.usage.unwrap_or(0);
        let mem_cache = memory_cache(stats);
        let mem_used = mem_usage.saturating_sub(mem_cache);
        let mem_limit = stats.memory_stats.limit.unwrap_or(0);
        let mem_percent = if mem_limit > 0 {
            (mem_used as f64 / mem_limit as f64 * 100.0) as f32
        } else {
            0.0
        };

        let (rx_total, tx_total) = network_totals(stats);
        let (blk_read_total, blk_write_total) = block_io_totals(stats);

        let now_ms = stats.read.timestamp_millis();
        let mut net_rx_bps = 0.0;
        let mut net_tx_bps = 0.0;
        let mut blk_read_bps = 0.0;
        let mut blk_write_bps = 0.0;

        if let Some(prev_at) = self.prev_at_ms {
            let dt = (now_ms - prev_at) as f64 / 1000.0;
            if dt > 0.0 && dt < 60.0 {
                net_rx_bps = delta_rate(rx_total, self.prev_rx, dt);
                net_tx_bps = delta_rate(tx_total, self.prev_tx, dt);
                blk_read_bps = delta_rate(blk_read_total, self.prev_blk_read, dt);
                blk_write_bps = delta_rate(blk_write_total, self.prev_blk_write, dt);
            }
        }

        self.prev_at_ms = Some(now_ms);
        self.prev_rx = rx_total;
        self.prev_tx = tx_total;
        self.prev_blk_read = blk_read_total;
        self.prev_blk_write = blk_write_total;

        ContainerSample {
            id: self.id.clone(),
            cpu_percent,
            mem_used,
            mem_limit,
            mem_percent,
            net_rx_bps,
            net_tx_bps,
            blk_read_bps,
            blk_write_bps,
            pids: stats.pids_stats.current.unwrap_or(0),
        }
    }
}

/// Docker's CPU formula: container delta relative to the whole-system delta,
/// scaled by the number of online CPUs.
fn cpu_percent(
    total_usage: u64,
    previous_total_usage: u64,
    system_usage: Option<u64>,
    previous_system_usage: Option<u64>,
    online_cpus: Option<u64>,
) -> f32 {
    let cpu_delta = total_usage.saturating_sub(previous_total_usage);
    let system_delta = system_usage
        .unwrap_or(0)
        .saturating_sub(previous_system_usage.unwrap_or(0));

    if system_delta == 0 {
        return 0.0;
    }

    let cpus = online_cpus.filter(|cpus| *cpus > 0).unwrap_or(1);
    (cpu_delta as f64 / system_delta as f64 * cpus as f64 * 100.0) as f32
}

/// Counter delta converted to a per-second rate. Stale or out-of-order
/// counters clamp to zero instead of underflowing.
fn delta_rate(current: u64, previous: u64, elapsed_secs: f64) -> f64 {
    if elapsed_secs <= 0.0 {
        return 0.0;
    }
    current.saturating_sub(previous) as f64 / elapsed_secs
}

fn memory_cache(stats: &Stats) -> u64 {
    match stats.memory_stats.stats {
        Some(MemoryStatsStats::V1(v1)) => v1.total_inactive_file.max(v1.inactive_file),
        Some(MemoryStatsStats::V2(v2)) => v2.inactive_file,
        None => 0,
    }
}

fn network_totals(stats: &Stats) -> (u64, u64) {
    let mut rx = 0u64;
    let mut tx = 0u64;

    if let Some(networks) = &stats.networks
        && !networks.is_empty()
    {
        for net in networks.values() {
            rx += net.rx_bytes;
            tx += net.tx_bytes;
        }
        return (rx, tx);
    }

    if let Some(net) = &stats.network {
        rx += net.rx_bytes;
        tx += net.tx_bytes;
    }

    (rx, tx)
}

fn block_io_totals(stats: &Stats) -> (u64, u64) {
    let mut read = 0u64;
    let mut write = 0u64;

    for entry in stats
        .blkio_stats
        .io_service_bytes_recursive
        .iter()
        .flatten()
    {
        match entry.op.to_ascii_lowercase().as_str() {
            "read" => read += entry.value,
            "write" => write += entry.value,
            _ => {}
        }
    }

    (read, write)
}

fn per_container_stream(docker: Docker, id: String) -> impl Stream<Item = ContainerSample> + Send {
    stream::unfold(StatsState::new(docker, id), |mut state| async move {
        loop {
            if state.inner.is_none() {
                let options = StatsOptions {
                    stream: true,
                    one_shot: false,
                };
                let stats: StatsStream = Box::pin(state.docker.stats(&state.id, Some(options)));
                state.inner = Some(stats);
            }

            let next = match state.inner.as_mut() {
                Some(inner) => inner.next().await,
                None => None,
            };

            match next {
                Some(Ok(stats)) => {
                    let sample = state.sample(&stats);
                    return Some((sample, state));
                }
                Some(Err(_)) | None => {
                    // The container may have restarted; retry quietly. The
                    // subscription is dropped as soon as the container exits
                    // the active set.
                    state.inner = None;
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            }
        }
    })
}

/// Merged live stats stream for the given active containers.
pub fn stream(
    docker: Docker,
    ids: Vec<String>,
) -> impl Stream<Item = ContainerSample> + Send + 'static {
    iced::stream::channel(128, move |mut output: mpsc::Sender<ContainerSample>| async move {
        let streams: Vec<Pin<Box<dyn Stream<Item = ContainerSample> + Send>>> = ids
            .into_iter()
            .map(|id| {
                Box::pin(per_container_stream(docker.clone(), id))
                    as Pin<Box<dyn Stream<Item = ContainerSample> + Send>>
            })
            .collect();

        let mut merged = stream::select_all(streams);

        while let Some(sample) = merged.next().await {
            if output.send(sample).await.is_err() {
                return;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_percent_matches_docker_formula() {
        // Half a core busy on a single-CPU host.
        assert_eq!(cpu_percent(500, 0, Some(1_000), Some(0), Some(1)), 50.0);
    }

    #[test]
    fn cpu_percent_scales_with_online_cpus() {
        assert_eq!(cpu_percent(500, 0, Some(1_000), Some(0), Some(4)), 200.0);
    }

    #[test]
    fn cpu_percent_is_zero_without_system_delta() {
        assert_eq!(cpu_percent(500, 0, Some(1_000), Some(1_000), Some(8)), 0.0);
        assert_eq!(cpu_percent(500, 0, None, None, Some(8)), 0.0);
    }

    #[test]
    fn cpu_percent_handles_counter_resets() {
        assert_eq!(cpu_percent(100, 500, Some(1_000), Some(2_000), Some(2)), 0.0);
    }

    #[test]
    fn delta_rate_converts_bytes_to_per_second() {
        assert_eq!(delta_rate(4_096, 0, 2.0), 2_048.0);
    }

    #[test]
    fn delta_rate_clamps_on_clock_skew_and_resets() {
        assert_eq!(delta_rate(4_096, 0, 0.0), 0.0);
        assert_eq!(delta_rate(4_096, 0, -1.0), 0.0);
        assert_eq!(delta_rate(100, 500, 1.0), 0.0);
    }
}
