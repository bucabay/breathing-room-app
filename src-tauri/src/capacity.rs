//! Capacity alerts: low disk space and macOS swap growing on disk.
//!
//! These run in their own background thread so they keep working while the
//! main window is closed and the app lives in the menu bar. Each transition
//! into a warning or critical level produces one system notification, one
//! in-app banner, and an Activity panel overlay. The alert is not repeated
//! until free space recovers or the situation gets worse.
//!
//! Swap is owned by macOS. This module never deletes it; the supported remedy
//! is a restart, which rebuilds swap files at boot.

use crate::{activity_panel, system, volatile_space};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub const DISK_WARNING_BYTES: u64 = 10 * 1024 * 1024 * 1024;
pub const DISK_CRITICAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const DISK_CLEAR_BYTES: u64 = 12 * 1024 * 1024 * 1024;
pub const SWAP_WARNING_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const SWAP_CRITICAL_BYTES: u64 = 8 * 1024 * 1024 * 1024;
pub const SWAP_CLEAR_BYTES: u64 = 1536 * 1024 * 1024;
pub const CHECK_INTERVAL_SECONDS: u64 = 60;

const DISK: &str = "disk";
const SWAP: &str = "swap";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Warning,
    Critical,
}

impl Level {
    fn as_str(self) -> &'static str {
        match self {
            Self::Warning => "warning",
            Self::Critical => "critical",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapacityAlert {
    pub kind: String,
    pub severity: String,
    pub title: String,
    pub body: String,
    /// "cleanup" for disk space, "restart" for swap.
    pub action: String,
    pub threshold_bytes: u64,
    pub total_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
    pub swap_used_bytes: Option<u64>,
    pub swap_file_bytes: Option<u64>,
    pub swap_files: u64,
}

fn amount(bytes: u64) -> String {
    const GB: f64 = 1_073_741_824.0;
    const MB: f64 = 1_048_576.0;
    if bytes as f64 >= GB {
        format!("{:.1} GB", bytes as f64 / GB)
    } else {
        format!("{:.0} MB", bytes as f64 / MB)
    }
}

fn disk_alert(level: Level, total: u64, available: u64) -> CapacityAlert {
    let (title, body) = match level {
        Level::Critical => (
            "Very little disk space left".to_string(),
            format!(
                "Only {} free of {}. Open Space to review large folders and clean up caches or generated files now.",
                amount(available),
                amount(total)
            ),
        ),
        Level::Warning => (
            "Disk space is running low".to_string(),
            format!(
                "Only {} free of {}. Open Space to clean up caches, downloads, or generated files before apps and updates start failing.",
                amount(available),
                amount(total)
            ),
        ),
    };
    CapacityAlert {
        kind: DISK.into(),
        severity: level.as_str().into(),
        title,
        body,
        action: "cleanup".into(),
        threshold_bytes: match level {
            Level::Critical => DISK_CRITICAL_BYTES,
            Level::Warning => DISK_WARNING_BYTES,
        },
        total_bytes: Some(total),
        available_bytes: Some(available),
        swap_used_bytes: None,
        swap_file_bytes: None,
        swap_files: 0,
    }
}

fn swap_alert(level: Level, measurement: &volatile_space::SwapMeasurement) -> CapacityAlert {
    let observed = measurement
        .file_bytes
        .max(measurement.used_bytes.unwrap_or(0));
    let files = if measurement.files > 0 {
        format!(
            " across {} swap file{}",
            measurement.files,
            if measurement.files == 1 { "" } else { "s" }
        )
    } else {
        String::new()
    };
    let (title, body) = match level {
        Level::Critical => (
            "Swap is taking a lot of disk".to_string(),
            format!(
                "macOS is holding {} of swap{} on disk. Save your work, then restart to release it. Breathing Room never deletes swap while macOS is using it.",
                amount(observed),
                files
            ),
        ),
        Level::Warning => (
            "Swap is using a lot of disk".to_string(),
            format!(
                "macOS is holding {} of swap{} on disk. A restart rebuilds swap files at boot and is the supported way to release them.",
                amount(observed),
                files
            ),
        ),
    };
    CapacityAlert {
        kind: SWAP.into(),
        severity: level.as_str().into(),
        title,
        body,
        action: "restart".into(),
        threshold_bytes: match level {
            Level::Critical => SWAP_CRITICAL_BYTES,
            Level::Warning => SWAP_WARNING_BYTES,
        },
        total_bytes: measurement.total_bytes,
        available_bytes: None,
        swap_used_bytes: measurement.used_bytes,
        swap_file_bytes: Some(measurement.file_bytes),
        swap_files: measurement.files,
    }
}

fn disk_level(
    previous: Option<Level>,
    total: u64,
    available: u64,
) -> Option<Level> {
    if total == 0 {
        return None;
    }
    let raw = if available < DISK_CRITICAL_BYTES {
        Some(Level::Critical)
    } else if available < DISK_WARNING_BYTES {
        Some(Level::Warning)
    } else {
        None
    };
    match (previous, raw) {
        // Stay critical until free space clears the upper hysteresis level.
        (Some(Level::Critical), Some(Level::Warning)) if available < DISK_CLEAR_BYTES => {
            Some(Level::Critical)
        }
        // A warning stays visible until free space actually recovers.
        (Some(level), None) if available < DISK_CLEAR_BYTES => Some(level),
        _ => raw,
    }
}

fn swap_level(previous: Option<Level>, observation: &volatile_space::SwapMeasurement) -> Option<Level> {
    let observed = observation
        .file_bytes
        .max(observation.used_bytes.unwrap_or(0));
    let raw = if observed >= SWAP_CRITICAL_BYTES {
        Some(Level::Critical)
    } else if observed >= SWAP_WARNING_BYTES {
        Some(Level::Warning)
    } else {
        None
    };
    match (previous, raw) {
        (Some(Level::Critical), Some(Level::Warning)) if observed >= SWAP_CLEAR_BYTES => {
            Some(Level::Critical)
        }
        (Some(level), None) if observed >= SWAP_CLEAR_BYTES => Some(level),
        _ => raw,
    }
}

/// A notification is only useful when the alert first appears or escalates.
/// Downward moves update the banner silently instead of nagging again.
fn escalated(previous: Option<Level>, next: Option<Level>) -> bool {
    matches!(
        (previous, next),
        (None, Some(_)) | (Some(Level::Warning), Some(Level::Critical))
    )
}

#[derive(Default)]
pub struct CapacityMonitor {
    alerts: Vec<CapacityAlert>,
    disk_level: Option<Level>,
    swap_level: Option<Level>,
    dismissed: HashSet<String>,
}

impl CapacityMonitor {
    pub fn visible(&self) -> Vec<CapacityAlert> {
        self.alerts
            .iter()
            .filter(|alert| !self.dismissed.contains(&format!("{}:{}", alert.kind, alert.severity)))
            .cloned()
            .collect()
    }

    pub fn dismiss(&mut self, kind: &str) {
        if let Some(alert) = self.alerts.iter().find(|alert| alert.kind == kind) {
            self.dismissed
                .insert(format!("{}:{}", alert.kind, alert.severity));
        }
    }

    /// Update the current alerts and return the ones that should notify now.
    pub fn evaluate(
        &mut self,
        disk: Option<(u64, u64)>,
        swap: &volatile_space::SwapMeasurement,
        disk_enabled: bool,
        swap_enabled: bool,
    ) -> Vec<CapacityAlert> {
        let previous_disk = self.disk_level;
        let previous_swap = self.swap_level;
        let next_disk = if disk_enabled {
            disk.and_then(|(total, available)| disk_level(previous_disk, total, available))
        } else {
            None
        };
        let next_swap = if swap_enabled {
            swap_level(previous_swap, swap)
        } else {
            None
        };
        self.disk_level = next_disk;
        self.swap_level = next_swap;

        let mut alerts = Vec::new();
        if let (Some(level), Some((total, available))) = (next_disk, disk) {
            alerts.push(disk_alert(level, total, available));
        }
        if next_swap.is_some() {
            alerts.push(swap_alert(next_swap.unwrap(), swap));
        }
        self.alerts = alerts;

        let mut fresh = Vec::new();
        if escalated(previous_disk, next_disk) {
            self.dismissed
                .retain(|key| !key.starts_with("disk:"));
            if let Some(alert) = self.alerts.iter().find(|alert| alert.kind == DISK) {
                fresh.push(alert.clone());
            }
        } else if next_disk.is_none() {
            self.dismissed.retain(|key| !key.starts_with("disk:"));
        }
        if escalated(previous_swap, next_swap) {
            self.dismissed
                .retain(|key| !key.starts_with("swap:"));
            if let Some(alert) = self.alerts.iter().find(|alert| alert.kind == SWAP) {
                fresh.push(alert.clone());
            }
        } else if next_swap.is_none() {
            self.dismissed.retain(|key| !key.starts_with("swap:"));
        }
        fresh
    }
}

#[derive(Clone)]
pub struct CapacityService {
    pub monitor: Arc<Mutex<CapacityMonitor>>,
}

impl CapacityService {
    pub fn new() -> Self {
        Self { monitor: Arc::new(Mutex::new(CapacityMonitor::default())) }
    }
}

fn alert_preferences(app: &tauri::AppHandle) -> (bool, bool, bool) {
    let alerts = app
        .try_state::<crate::gui::MonitorService>()
        .and_then(|service| {
            service.monitor.as_ref().and_then(|monitor| {
                monitor
                    .config
                    .lock()
                    .ok()
                    .map(|config| config.alerts.clone())
            })
        })
        .unwrap_or_default();
    (alerts.enabled, alerts.disk_enabled, alerts.swap_enabled)
}

pub fn start(app: tauri::AppHandle, monitor: Arc<Mutex<CapacityMonitor>>) {
    std::thread::spawn(move || loop {
        let (enabled, disk_enabled, swap_enabled) = alert_preferences(&app);
        let disk = system::disk_space().ok();
        let swap = volatile_space::measure_swap();
        let fresh = {
            let mut state = match monitor.lock() {
                Ok(state) => state,
                Err(_) => {
                    std::thread::sleep(Duration::from_secs(CHECK_INTERVAL_SECONDS));
                    continue;
                }
            };
            state.evaluate(
                disk,
                &swap,
                enabled && disk_enabled,
                enabled && swap_enabled,
            )
        };
        let visible = monitor
            .lock()
            .map(|state| state.visible())
            .unwrap_or_default();
        let _ = app.emit("capacity-alerts", &visible);
        if !fresh.is_empty() {
            for alert in &fresh {
                let _ = app
                    .notification()
                    .builder()
                    .title(&alert.title)
                    .body(&alert.body)
                    .extra("capacityKind", &alert.kind)
                    .show();
            }
            // The main window already shows the in-app banner. Raise the
            // menu-bar overlay only when the user is not looking at it.
            let main_focused = app
                .get_webview_window("main")
                .and_then(|window| window.is_focused().ok())
                .unwrap_or(false);
            if !main_focused && !activity_panel::is_visible(&app) {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if !activity_panel::is_visible(&handle) {
                        if let Err(error) = activity_panel::show(&handle, false) {
                            eprintln!("Capacity alert overlay: {error}");
                        }
                    }
                });
            }
        }
        std::thread::sleep(Duration::from_secs(CHECK_INTERVAL_SECONDS));
    });
}

pub fn current(service: &CapacityService) -> Vec<CapacityAlert> {
    service
        .monitor
        .lock()
        .map(|state| state.visible())
        .unwrap_or_default()
}

pub fn dismiss(service: &CapacityService, kind: &str) -> Result<Vec<CapacityAlert>, String> {
    if kind != DISK && kind != SWAP {
        return Err("Unknown capacity alert".into());
    }
    let mut state = service
        .monitor
        .lock()
        .map_err(|_| "Capacity alert state unavailable")?;
    state.dismiss(kind);
    Ok(state.visible())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn swap(used: Option<u64>, file: u64) -> volatile_space::SwapMeasurement {
        volatile_space::SwapMeasurement {
            total_bytes: Some(4 * 1024 * 1024 * 1024),
            used_bytes: used,
            free_bytes: None,
            file_bytes: file,
            files: 3,
        }
    }

    #[test]
    fn low_disk_alerts_once_and_escalates() {
        let mut monitor = CapacityMonitor::default();
        let total = 500 * 1024 * 1024 * 1024;
        assert_eq!(monitor.visible().len(), 0);
        let fresh = monitor.evaluate(Some((total, 8 * 1024 * 1024 * 1024)), &swap(None, 0), true, true);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].kind, "disk");
        assert_eq!(fresh[0].severity, "warning");
        assert!(fresh[0].body.contains("clean up"));
        assert_eq!(monitor.visible().len(), 1);
        assert!(monitor
            .evaluate(Some((total, 9 * 1024 * 1024 * 1024)), &swap(None, 0), true, true)
            .is_empty());
        let critical = monitor.evaluate(Some((total, 1 * 1024 * 1024 * 1024)), &swap(None, 0), true, true);
        assert_eq!(critical.len(), 1);
        assert_eq!(critical[0].severity, "critical");
        assert_eq!(critical[0].action, "cleanup");
    }

    #[test]
    fn warnings_hold_until_space_recovers_then_can_fire_again() {
        let mut monitor = CapacityMonitor::default();
        let total = 500 * 1024 * 1024 * 1024;
        monitor.evaluate(Some((total, 9 * 1024 * 1024 * 1024)), &swap(None, 0), true, true);
        assert_eq!(monitor.visible().len(), 1);
        // Above the warning threshold but below the clear level: stay warned.
        assert!(monitor
            .evaluate(Some((total, 11 * 1024 * 1024 * 1024)), &swap(None, 0), true, true)
            .is_empty());
        assert_eq!(monitor.visible().len(), 1);
        // Passed the clear level: the alert clears silently.
        assert!(monitor
            .evaluate(Some((total, 13 * 1024 * 1024 * 1024)), &swap(None, 0), true, true)
            .is_empty());
        assert_eq!(monitor.visible().len(), 0);
        // A new low episode notifies again.
        let fresh = monitor.evaluate(Some((total, 9 * 1024 * 1024 * 1024)), &swap(None, 0), true, true);
        assert_eq!(fresh.len(), 1);
    }

    #[test]
    fn swap_uses_usage_or_file_bytes_and_recommends_restart() {
        let mut monitor = CapacityMonitor::default();
        let fresh = monitor.evaluate(Some((500 * 1024 * 1024 * 1024, 300 * 1024 * 1024 * 1024)), &swap(Some(3 * 1024 * 1024 * 1024), 0), true, true);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].kind, "swap");
        assert_eq!(fresh[0].action, "restart");
        assert!(fresh[0].body.contains("restart"));
        assert_eq!(monitor.visible().len(), 1);
        // Swap usage counters can be unavailable; allocated files still warn.
        let mut monitor = CapacityMonitor::default();
        let fresh = monitor.evaluate(Some((500 * 1024 * 1024 * 1024, 300 * 1024 * 1024 * 1024)), &swap(None, 3 * 1024 * 1024 * 1024), true, true);
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].kind, "swap");
    }

    #[test]
    fn disabled_alerts_clear_and_do_not_notify() {
        let mut monitor = CapacityMonitor::default();
        let total = 500 * 1024 * 1024 * 1024;
        monitor.evaluate(Some((total, 1 * 1024 * 1024 * 1024)), &swap(Some(4 * 1024 * 1024 * 1024), 4 * 1024 * 1024 * 1024), true, true);
        assert_eq!(monitor.visible().len(), 2);
        assert!(monitor
            .evaluate(Some((total, 1 * 1024 * 1024 * 1024)), &swap(Some(4 * 1024 * 1024 * 1024), 0), false, false)
            .is_empty());
        assert_eq!(monitor.visible().len(), 0);
    }

    #[test]
    fn dismissing_hides_until_escalation() {
        let mut monitor = CapacityMonitor::default();
        let total = 500 * 1024 * 1024 * 1024;
        monitor.evaluate(Some((total, 8 * 1024 * 1024 * 1024)), &swap(None, 0), true, true);
        monitor.dismiss("disk");
        assert_eq!(monitor.visible().len(), 0);
        // Still the same warning: no new notification.
        assert!(monitor
            .evaluate(Some((total, 8 * 1024 * 1024 * 1024)), &swap(None, 0), true, true)
            .is_empty());
        assert_eq!(monitor.visible().len(), 0);
        // Worse: the critical alert becomes visible and notifies again.
        let fresh = monitor.evaluate(Some((total, 1 * 1024 * 1024 * 1024)), &swap(None, 0), true, true);
        assert_eq!(fresh.len(), 1);
        assert_eq!(monitor.visible().len(), 1);
        assert_eq!(monitor.visible()[0].severity, "critical");
    }

    #[test]
    fn unknown_dismissals_are_rejected() {
        let service = CapacityService::new();
        assert!(dismiss(&service, "unknown").is_err());
        assert!(dismiss(&service, "disk").is_ok());
    }
}
