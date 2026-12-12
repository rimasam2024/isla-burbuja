use crate::ingest;
use isla_core::{IslandEvent, SystemKind};
use std::{
    sync::{Arc, Mutex},
    thread,
};
use tauri::AppHandle;
use windows::{
    Devices::Power::{Battery, BatteryReport},
    Foundation::TypedEventHandler,
    System::Power::BatteryStatus,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
    core::IInspectable,
};

#[derive(Default)]
struct LastReport {
    percentage: Option<f32>,
    charging: Option<bool>,
}

fn parse_report(
    remaining: Option<i32>,
    full: Option<i32>,
    status: BatteryStatus,
) -> Option<(f32, bool)> {
    if status == BatteryStatus::NotPresent {
        return None;
    }
    let (Some(remaining), Some(full)) = (remaining, full) else {
        return None;
    };
    if full <= 0 || remaining < 0 {
        return None;
    }
    let percentage = (remaining as f32 * 100.0 / full as f32).clamp(0.0, 100.0);
    Some((percentage, status == BatteryStatus::Charging))
}

fn report_values(report: &BatteryReport) -> Option<(f32, bool)> {
    let remaining = report
        .RemainingCapacityInMilliwattHours()
        .ok()?
        .Value()
        .ok();
    let full = report
        .FullChargeCapacityInMilliwattHours()
        .ok()?
        .Value()
        .ok();
    let status = report.Status().ok()?;
    parse_report(remaining, full, status)
}

fn emit_report(app: &AppHandle, last: &Mutex<LastReport>, report: &BatteryReport) {
    let Some((percentage, charging)) = report_values(report) else {
        return;
    };
    let Ok(mut last) = last.lock() else {
        return;
    };
    if last.percentage != Some(percentage) {
        last.percentage = Some(percentage);
        ingest(
            app,
            IslandEvent::System {
                kind: SystemKind::Battery,
                on: true,
                value: Some(percentage),
                label: None,
            },
        );
    }
    if last.charging != Some(charging) {
        last.charging = Some(charging);
        ingest(
            app,
            IslandEvent::System {
                kind: SystemKind::Charging,
                on: charging,
                value: None,
                label: None,
            },
        );
    }
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        let Ok(battery) = Battery::AggregateBattery() else {
            return;
        };
        let last = Arc::new(Mutex::new(LastReport::default()));
        let initial_app = app.clone();
        let initial_last = Arc::clone(&last);
        if let Ok(report) = battery.GetReport() {
            emit_report(&initial_app, &initial_last, &report);
        }

        let callback_battery = battery.clone();
        let callback_app = app.clone();
        let callback_last = Arc::clone(&last);
        let handler = TypedEventHandler::<Battery, IInspectable>::new(move |_, _| {
            if let Ok(report) = callback_battery.GetReport() {
                emit_report(&callback_app, &callback_last, &report);
            }
            Ok(())
        });
        if battery.ReportUpdated(&handler).is_ok() {
            loop {
                thread::park();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentage_is_clamped_and_charging_is_parsed() {
        assert_eq!(
            parse_report(Some(25), Some(100), BatteryStatus::Charging),
            Some((25.0, true))
        );
        assert_eq!(
            parse_report(Some(125), Some(100), BatteryStatus::Idle),
            Some((100.0, false))
        );
        assert_eq!(
            parse_report(Some(0), Some(100), BatteryStatus::Discharging),
            Some((0.0, false))
        );
    }

    #[test]
    fn invalid_or_missing_battery_reports_are_ignored() {
        assert_eq!(
            parse_report(Some(10), Some(0), BatteryStatus::Charging),
            None
        );
        assert_eq!(parse_report(None, Some(100), BatteryStatus::Charging), None);
        assert_eq!(
            parse_report(Some(10), Some(100), BatteryStatus::NotPresent),
            None
        );
    }
}
