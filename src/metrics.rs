//! Numbers for Prometheus and Grafana: `metrics-address` in server.properties turns on a small
//! web page at http://<address>/metrics with players, tick times, memory and time per plugin.

use crate::players::Server;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The page: Prometheus text format.
fn page(s: &Server) -> String {
    let mut out = String::new();
    let mut gauge = |name: &str, help: &str, v: f64| out += &format!("# HELP rusted_{name} {help}\n# TYPE rusted_{name} gauge\nrusted_{name} {v}\n");
    let (p50, p95, p99, max) = crate::perf::tick_percentiles();
    gauge("players_online", "Players on the server now", s.all().len() as f64);
    gauge("players_max", "Player limit", crate::commands::max_players() as f64);
    gauge("tps", "Game ticks in the last second (20 is full speed)", crate::perf::tps() as f64);
    gauge("tick_ms_p50", "Tick work in ms over the last minute, median", p50 as f64);
    gauge("tick_ms_p95", "Tick work in ms over the last minute, 95th percentile", p95 as f64);
    gauge("tick_ms_p99", "Tick work in ms over the last minute, 99th percentile", p99 as f64);
    gauge("tick_ms_max", "Tick work in ms over the last minute, slowest", max as f64);
    gauge("mobs", "Mobs loaded", s.mobs.count() as f64);
    gauge("chunks_edited", "Chunks changed by players, kept in memory", s.world.edited_chunks() as f64);
    gauge("memory_bytes", "Memory in use", crate::perf::memory_mb().unwrap_or(0.0) * 1_048_576.0);
    out += "# HELP rusted_part_ms Time spent in each part of the server in the last second\n# TYPE rusted_part_ms gauge\n";
    for (name, ms) in crate::perf::parts() {
        out += &format!("rusted_part_ms{{part=\"{}\"}} {ms}\n", label(name));
    }
    out += "# HELP rusted_plugin_ms_total Time each plugin has spent in events\n# TYPE rusted_plugin_ms_total counter\n";
    for (name, ms) in s.plugins.spent_ms() {
        out += &format!("rusted_plugin_ms_total{{plugin=\"{}\"}} {ms}\n", label(name));
    }
    out
}

fn label(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

/// Starts the page if an address is set.
pub fn start(server: Server) {
    let addr = crate::config::get().metrics_address.clone();
    if addr.is_empty() {
        return;
    }
    tokio::spawn(async move {
        let listener = match tokio::net::TcpListener::bind(&addr).await {
            Ok(l) => l,
            Err(e) => return println!("Metrics couldn't listen on {addr}: {e}"),
        };
        println!("Metrics at http://{addr}/metrics");
        loop {
            let Ok((mut sock, _)) = listener.accept().await else { continue };
            let server = server.clone();
            tokio::spawn(async move {
                let answer = async {
                    // Only the first line matters, and it comes in the first read.
                    let mut buf = [0u8; 1024];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let ok = buf[..n].starts_with(b"GET /metrics ") || buf[..n].starts_with(b"GET / ");
                    let (status, body) = if ok { ("200 OK", page(&server)) } else { ("404 Not Found", "Try /metrics\n".to_string()) };
                    let head = format!("HTTP/1.1 {status}\r\nContent-Type: text/plain; version=0.0.4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = sock.write_all((head + &body).as_bytes()).await;
                    let _ = sock.shutdown().await;
                };
                let _ = tokio::time::timeout(std::time::Duration::from_secs(5), answer).await;
            });
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn page_is_valid_prometheus_text() {
        let text = super::page(&crate::players::Server::new());
        assert!(text.contains("\nrusted_players_online 0\n") && text.contains("rusted_tps "));
        for l in text.lines().filter(|l| !l.starts_with('#')) {
            let (name, v) = l.rsplit_once(' ').unwrap();
            assert!(name.starts_with("rusted_") && v.parse::<f64>().is_ok_and(f64::is_finite), "{l}");
        }
        assert_eq!(super::label("a\"b"), "a\\\"b");
    }
}
