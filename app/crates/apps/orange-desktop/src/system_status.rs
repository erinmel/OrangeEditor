//! Low-frequency sampling, off the UI thread and only while requested.
use orange_editor_ui::SystemStatus;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

pub(super) struct Sampler {
    _stop: mpsc::Sender<()>,
    sample: Arc<Mutex<SystemStatus>>,
}

impl Sampler {
    pub(super) fn start(ctx: eframe::egui::Context) -> Option<Self> {
        let pid = sysinfo::get_current_pid().ok()?;
        let (stop, stopped) = mpsc::channel();
        let sample = Arc::new(Mutex::new(SystemStatus::default()));
        let shared = Arc::clone(&sample);
        std::thread::Builder::new()
            .name("orange-system-status".into())
            .spawn(move || {
                let mut system = System::new();
                system.refresh_cpu_usage();
                let _ = process_cpu(&mut system, pid);
                while let Err(mpsc::RecvTimeoutError::Timeout) =
                    stopped.recv_timeout(Duration::from_secs(1))
                {
                    system.refresh_cpu_usage();
                    let cpu_percent = process_cpu(&mut system, pid);
                    let Ok(mut latest) = shared.lock() else {
                        break;
                    };
                    *latest = SystemStatus {
                        cpu_percent,
                        // sysinfo only reports traffic for whole network interfaces.
                        // Leave this unset instead of presenting unrelated machine traffic
                        // as OrangeEditor's usage.
                        network_kib_per_second: None,
                    };
                    drop(latest);
                    ctx.request_repaint();
                }
            })
            .ok()?;
        Some(Self {
            _stop: stop,
            sample,
        })
    }

    pub(super) fn latest(&self) -> Option<SystemStatus> {
        self.sample.try_lock().ok().map(|status| *status)
    }
}

fn process_cpu(system: &mut System, pid: sysinfo::Pid) -> Option<f32> {
    let pids = [pid];
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&pids),
        false,
        ProcessRefreshKind::nothing().with_cpu(),
    );
    let cpu_count = system.cpus().len();
    system
        .process(pid)
        .and_then(|process| process_cpu_percent(process.cpu_usage(), cpu_count))
}

fn process_cpu_percent(cpu_usage: f32, logical_cpu_count: usize) -> Option<f32> {
    (cpu_usage.is_finite() && logical_cpu_count > 0)
        .then(|| (cpu_usage / logical_cpu_count as f32).clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_usage_is_normalized_to_the_process_share_of_the_machine() {
        assert_eq!(process_cpu_percent(100.0, 8), Some(12.5));
        assert_eq!(process_cpu_percent(350.0, 4), Some(87.5));
        assert_eq!(process_cpu_percent(f32::NAN, 4), None);
        assert_eq!(process_cpu_percent(50.0, 0), None);
    }
}
