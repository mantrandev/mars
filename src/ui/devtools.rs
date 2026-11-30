use std::time::Instant;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

pub const MAX_ENTRIES: usize = 500;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DevTab {
    Console,
    Network,
    Performance,
}

impl DevTab {
    pub const ALL: [DevTab; 3] = [DevTab::Console, DevTab::Network, DevTab::Performance];

    pub fn label(self) -> &'static str {
        match self {
            DevTab::Console => "Console",
            DevTab::Network => "Network",
            DevTab::Performance => "Performance",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            DevTab::Console => "ui/console.svg",
            DevTab::Network => "ui/network.svg",
            DevTab::Performance => "ui/gauge.svg",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Error,
}

pub struct LogEntry {
    pub at: String,
    pub level: LogLevel,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetOutcome {
    Pending,
    Done { status: u16, ms: u64, size: usize },
    Failed(String),
    Cancelled,
}

pub struct NetEntry {
    pub token: u64,
    pub at: String,
    pub method: String,
    pub url: String,
    pub outcome: NetOutcome,
}

#[derive(Clone, Copy, Default)]
pub struct Perf {
    pub cpu: f32,
    pub memory: u64,
}

pub struct DevTools {
    pub open: bool,
    pub tab: DevTab,
    pub height: f32,
    pub logs: Vec<LogEntry>,
    pub network: Vec<NetEntry>,
    pub perf: Perf,
    pub pid: u32,
    pub started: Instant,
    system: Option<System>,
}

pub fn clock() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

pub fn uptime(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    if hours > 0 {
        format!("{hours}h {minutes}m {seconds}s")
    } else if minutes > 0 {
        format!("{minutes}m {seconds}s")
    } else {
        format!("{seconds}s")
    }
}

pub fn memory(bytes: u64) -> String {
    format!("{:.2} MB", bytes as f64 / 1_048_576.)
}

impl DevTools {
    pub fn new() -> Self {
        Self {
            open: false,
            tab: DevTab::Console,
            height: 260.,
            logs: Vec::new(),
            network: Vec::new(),
            perf: Perf::default(),
            pid: std::process::id(),
            started: Instant::now(),
            system: System::new().ok(),
        }
    }

    pub fn log(&mut self, level: LogLevel, text: impl Into<String>) {
        self.logs.push(LogEntry { at: clock(), level, text: text.into() });
        if self.logs.len() > MAX_ENTRIES {
            self.logs.remove(0);
        }
    }

    pub fn start_request(&mut self, token: u64, method: &str, url: &str) {
        self.network.push(NetEntry { token, at: clock(), method: method.into(), url: url.into(), outcome: NetOutcome::Pending });
        if self.network.len() > MAX_ENTRIES {
            self.network.remove(0);
        }
        self.log(LogLevel::Info, format!("→ {method} {url}"));
    }

    pub fn finish_request(&mut self, token: u64, outcome: NetOutcome) {
        let Some(entry) = self.network.iter_mut().find(|entry| entry.token == token) else {
            return;
        };
        let line = match &outcome {
            NetOutcome::Done { status, ms, size } => (LogLevel::Info, format!("← {status} {} {} in {ms} ms, {size} B", entry.method, entry.url)),
            NetOutcome::Failed(error) => (LogLevel::Error, format!("✕ {} {}: {error}", entry.method, entry.url)),
            NetOutcome::Cancelled => (LogLevel::Info, format!("■ {} {} cancelled", entry.method, entry.url)),
            NetOutcome::Pending => return,
        };
        entry.outcome = outcome;
        self.log(line.0, line.1);
    }

    pub fn refresh_perf(&mut self) {
        let pid = Pid::from_u32(self.pid);
        let Some(system) = self.system.as_mut() else {
            return;
        };
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, ProcessRefreshKind::nothing().with_cpu().with_memory());
        if let Some(process) = system.process(pid) {
            self.perf = Perf { cpu: process.cpu_usage(), memory: process.memory() };
        }
    }

    pub fn uptime_seconds(&self) -> u64 {
        self.started.elapsed().as_secs()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_uptime_and_memory() {
        assert_eq!(uptime(5), "5s");
        assert_eq!(uptime(125), "2m 5s");
        assert_eq!(uptime(3 * 3600 + 61), "3h 1m 1s");
        assert_eq!(memory(1_048_576 * 3 / 2), "1.50 MB");
    }

    #[test]
    fn tracks_a_request_from_start_to_finish() {
        let mut tools = DevTools::new();
        tools.start_request(7, "GET", "https://a.test");
        tools.finish_request(7, NetOutcome::Done { status: 200, ms: 12, size: 34 });
        assert_eq!(tools.network[0].outcome, NetOutcome::Done { status: 200, ms: 12, size: 34 });
        assert_eq!(tools.logs.len(), 2);
        assert!(tools.logs[1].text.starts_with("← 200 GET https://a.test"));
    }

    #[test]
    fn reads_its_own_process() {
        let mut tools = DevTools::new();
        tools.refresh_perf();
        assert!(tools.perf.memory > 0);
    }
}
