//! One process-level test: exercises real IPC and window behavior without sending
//! keyboard/mouse input or taking focus from the user's current application.
use guide_overlay::{
    model::{Command, Marker, Shape},
    platform,
};
use std::{
    process::{Child, Command as Process},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = platform::send(&Command::Quit);
        for _ in 0..50 {
            if self.0.try_wait().ok().flatten().is_some() {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for(predicate: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if predicate() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("Overlay condition timed out");
}

#[test]
fn commands_expiry_rejection_focus_and_shutdown_work_across_processes() {
    assert!(
        platform::status().is_err(),
        "Close an existing overlay before this test"
    );
    let foreground = unsafe { GetForegroundWindow() };
    let mut running = Running(
        Process::new(env!("CARGO_BIN_EXE_guide-overlay"))
            .spawn()
            .unwrap(),
    );
    wait_for(|| platform::status().is_ok());
    let status = platform::status().unwrap();
    assert_eq!(status["markers"], 0);
    assert_eq!(status["halo"], false);
    assert_eq!(status["click_through"], true);
    assert_eq!(status["no_activate"], true);
    assert_eq!(status["topmost"], true);
    assert_eq!(
        unsafe { GetForegroundWindow() },
        foreground,
        "Overlay took foreground focus"
    );
    // Outside the desktop so this automated test doesn't draw over the user's work.
    let marker = Marker {
        shape: Shape::Circle {
            x: -90000,
            y: -90000,
            radius: 20,
        },
        label: "test".into(),
        color: 0x39ffbe,
        seconds: 0.15,
    };
    let mut latencies = Vec::new();
    for _ in 0..20 {
        let started = Instant::now();
        platform::send(&Command::Add {
            marker: marker.clone(),
        })
        .unwrap();
        latencies.push(started.elapsed().as_micros());
        platform::send(&Command::Clear).unwrap();
    }
    latencies.sort();
    eprintln!(
        "IPC latency: median {} us, max {} us",
        latencies[10], latencies[19]
    );
    platform::send(&Command::Add { marker }).unwrap();
    assert_eq!(platform::status().unwrap()["markers"], 1);
    assert!(platform::send_bytes(b"not-json").is_err());
    assert!(platform::send_bytes(br#"{"action":"add","marker":{"shape":{"shape":"circle","x":0,"y":0,"radius":-1},"label":"","color":1,"seconds":1}}"#).is_err());
    assert_eq!(platform::status().unwrap()["markers"], 1);
    wait_for(|| platform::status().unwrap()["markers"] == 0);
    platform::send(&Command::Halo { enabled: true }).unwrap();
    assert_eq!(platform::status().unwrap()["halo"], true);
    platform::send(&Command::Halo { enabled: false }).unwrap();
    assert_eq!(platform::status().unwrap()["halo"], false);
    assert_eq!(
        unsafe { GetForegroundWindow() },
        foreground,
        "Commands took foreground focus"
    );
    platform::send(&Command::Quit).unwrap();
    wait_for(|| platform::status().is_err());
    assert!(running.0.wait().unwrap().success());
}
