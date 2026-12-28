#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use sounddrop_audio::{list_audio_devices as enumerate_devices, AudioDeviceInfo};
use sounddrop_core::{
    detect_usb_tether_interfaces, list_adb_devices as enumerate_adb, run_doctor as execute_doctor,
    AdbDevice, DoctorReport, EngineConfig, EngineEvent, EngineStatus, PairingInfo, SoundDropEngine,
    UsbTetherInterface,
};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State};

struct AppState {
    engine: Arc<SoundDropEngine>,
}

#[tauri::command]
fn get_status(state: State<'_, AppState>) -> EngineStatus {
    state.engine.status()
}

#[tauri::command]
fn list_audio_devices() -> Result<Vec<AudioDeviceInfo>, String> {
    enumerate_devices().map_err(|e| e.to_string())
}

#[tauri::command]
async fn start_server(state: State<'_, AppState>) -> Result<EngineStatus, String> {
    state.engine.start().await.map_err(|e| e.to_string())?;
    Ok(state.engine.status())
}

#[tauri::command]
fn stop_server(state: State<'_, AppState>) -> EngineStatus {
    state.engine.stop();
    state.engine.status()
}

#[tauri::command]
fn select_device(state: State<'_, AppState>, device_id: Option<String>) -> EngineStatus {
    let mut cfg = state.engine.status().config;
    cfg.device_id = device_id;
    state.engine.update_config(cfg);
    state.engine.status()
}

#[tauri::command]
fn update_stream_config(state: State<'_, AppState>, config: EngineConfig) -> EngineStatus {
    state.engine.update_config(config);
    state.engine.status()
}

#[tauri::command]
fn set_volume(state: State<'_, AppState>, volume: f32) {
    state.engine.set_volume(volume);
}

#[tauri::command]
fn set_mute(state: State<'_, AppState>, mute: bool) {
    state.engine.set_mute(mute);
}

#[tauri::command]
fn toggle_virtual_speaker(state: State<'_, AppState>) -> Result<String, String> {
    state
        .engine
        .enable_virtual_speaker()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_virtual_mic(state: State<'_, AppState>) -> Result<String, String> {
    state.engine.enable_virtual_mic().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_adb_devices() -> Result<Vec<AdbDevice>, String> {
    enumerate_adb().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_usb_tether_interfaces() -> Vec<UsbTetherInterface> {
    detect_usb_tether_interfaces()
}

#[tauri::command]
fn setup_adb_usb(
    state: State<'_, AppState>,
    serial: Option<String>,
) -> Result<Vec<String>, String> {
    state
        .engine
        .setup_usb_adb(serial.as_deref())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_pairing_info(state: State<'_, AppState>) -> PairingInfo {
    state.engine.pairing_info()
}

#[tauri::command]
fn regenerate_pin(state: State<'_, AppState>) -> PairingInfo {
    state.engine.regenerate_pin()
}

#[tauri::command]
fn run_doctor() -> DoctorReport {
    execute_doctor()
}

fn spawn_event_bridge(app: AppHandle, engine: Arc<SoundDropEngine>) {
    let mut rx = engine.subscribe();
    tauri::async_runtime::spawn(async move {
        while let Ok(evt) = rx.recv().await {
            match evt {
                EngineEvent::Telemetry(t) => {
                    let _ = app.emit("sounddrop://telemetry", t);
                }
                EngineEvent::Levels(l) => {
                    let _ = app.emit("sounddrop://levels", l);
                }
                EngineEvent::PeersChanged(p) => {
                    let _ = app.emit("sounddrop://peers", p);
                }
                EngineEvent::AdbChanged(d) => {
                    let _ = app.emit("sounddrop://adb", d);
                }
                EngineEvent::UsbTetherChanged(u) => {
                    let _ = app.emit("sounddrop://usb-tether", u);
                }
                EngineEvent::PairingChanged(info) => {
                    let _ = app.emit("sounddrop://pairing", info);
                }
                EngineEvent::StatusChanged { running } => {
                    let _ = app.emit("sounddrop://status", running);
                }
                EngineEvent::Error(msg) => {
                    let _ = app.emit("sounddrop://error", msg);
                }
            }
        }
    });
}

fn main() {
    let engine = Arc::new(SoundDropEngine::new(EngineConfig::default()));
    let state_engine = engine.clone();

    tauri::Builder::default()
        .manage(AppState {
            engine: state_engine,
        })
        .setup(move |app| {
            let show_item = MenuItem::with_id(app, "show", "Show SoundDrop", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            if let Some(icon) = app.default_window_icon().cloned() {
                let _ = TrayIconBuilder::new()
                    .icon(icon)
                    .menu(&menu)
                    .on_menu_event(|app, event| match event.id().as_ref() {
                        "show" => {
                            if let Some(win) = app.get_webview_window("main") {
                                let _ = win.show();
                                let _ = win.set_focus();
                            }
                        }
                        "quit" => app.exit(0),
                        _ => {}
                    })
                    .build(app);
            }

            spawn_event_bridge(app.handle().clone(), engine.clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            list_audio_devices,
            start_server,
            stop_server,
            select_device,
            update_stream_config,
            set_volume,
            set_mute,
            toggle_virtual_speaker,
            toggle_virtual_mic,
            list_adb_devices,
            list_usb_tether_interfaces,
            setup_adb_usb,
            get_pairing_info,
            regenerate_pin,
            run_doctor,
        ])
        .run(tauri::generate_context!())
        .expect("error while running SoundDrop desktop");
}
