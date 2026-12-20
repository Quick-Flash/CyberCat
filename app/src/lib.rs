#[allow(dead_code)] // generated: every theme colour, used or not
mod design;
#[cfg(target_os = "android")]
mod scanner;
mod updates;

use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};
use zgui::prelude::*;
use zgui_ui::prelude::Binding;
use zgui_ui::{ButtonProps, ButtonVariant, InputProps, SwitchProps};
use zgui_ui_tokens::{Theme, ThemeProviderProps};
use zgui_image::ImageBytes;

// Payload version this app understands. Boards that send less are too old for full display.
const PAYLOAD_SCHEMA: u32 = 1;

#[derive(Clone, Serialize, Deserialize)]
struct Status {
    schema: Option<u32>,
    board: Option<u8>,
    #[serde(rename = "firmwareBuild")]
    firmware_build: Option<u64>,
    #[serde(rename = "deviceId")]
    device_id: Option<String>,
    /// Board's address on the home Wi-Fi; Bluetooth replies carry it so the app can switch back.
    #[serde(default)]
    ip: Option<String>,
    /// The paired phone is over an app limit and the cat is sulking.
    #[serde(default)]
    agitated: Option<bool>,
    cats: Vec<Cat>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cat {
    id: Option<u32>,
    name: String,
    stage: String,
    coat: Option<String>,
    body: Option<String>,
    ears: Option<String>,
    belly: Option<String>,
    outfit: Option<String>,
    food: i32,
    play: i32,
    energy: i32,
    health: i32,
    love: Option<u8>,
    sleeping: bool,
    sick: bool,
    #[serde(rename = "needsVet")]
    needs_vet: bool,
}

#[derive(Clone, Default)]
struct State {
    address: RwSignal<String, LocalStorage>,
    status: RwSignal<Option<Status>, LocalStorage>,
    /// Results of actions the user took (setup, updates); refresh never overwrites it.
    message: RwSignal<String, LocalStorage>,
    /// How the app reaches the board right now.
    link: RwSignal<String, LocalStorage>,
    target: RwSignal<String, LocalStorage>,
    busy: RwSignal<bool, LocalStorage>,
    last_update: RwSignal<Option<Instant>, LocalStorage>,
    address_file: Option<PathBuf>,
    device_id: RwSignal<Option<String>, LocalStorage>,
    device_id_file: Option<PathBuf>,
    care_enabled: RwSignal<bool, LocalStorage>,
    care_file: Option<PathBuf>,
    portraits: RwSignal<HashMap<u32, (String, ImageBytes)>, LocalStorage>,
    portrait_dir: Option<PathBuf>,
    status_file: Option<PathBuf>,
    update: RwSignal<Option<updates::Update>, LocalStorage>,
    #[cfg(target_os = "android")]
    update_busy: RwSignal<bool, LocalStorage>,
    update_dir: Option<PathBuf>,
    #[cfg(target_os = "android")]
    firmware_update: RwSignal<Option<updates::FirmwareUpdate>, LocalStorage>,
    /// Pairing secret from the board's QR; lets the board react to app limits.
    token: RwSignal<Option<String>, LocalStorage>,
    token_file: Option<PathBuf>,
    /// Board's Bluetooth address, found during setup.
    ble: RwSignal<Option<String>, LocalStorage>,
    ble_file: Option<PathBuf>,
    /// Home Wi-Fi passwords the user typed, by network name, so setting up another cat needs no typing.
    wifi_file: Option<PathBuf>,
}

fn fetch(address: String) -> Result<Status, String> {
    let address = address.trim().trim_end_matches('/');
    let url = if address.starts_with("http://") || address.starts_with("https://") {
        format!("{address}/status")
    } else {
        format!("http://{address}/status")
    };
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(4)))
        .build()
        .new_agent();
    let response = agent.get(url).call().map_err(|error| error.to_string())?;
    let body = response
        .into_body()
        .read_to_string()
        .map_err(|error| error.to_string())?;
    serde_json::from_str(&body).map_err(|error| error.to_string())
}

fn fetch_portrait(address: &str, index: usize) -> Result<Vec<u8>, String> {
    const SIDE: usize = 96;
    const SCALE: usize = 8;
    let address = address.trim().trim_end_matches('/');
    let url = if address.starts_with("http://") || address.starts_with("https://") {
        format!("{address}/portrait/{index}")
    } else {
        format!("http://{address}/portrait/{index}")
    };
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .new_agent();
    let raw = agent.get(url).call().map_err(|error| error.to_string())?
        .into_body().read_to_vec().map_err(|error| error.to_string())?;
    if raw.len() != SIDE * SIDE * 2 { return Err("Invalid cat portrait".into()); }
    let mut image = image::RgbImage::new((SIDE * SCALE) as u32, (SIDE * SCALE) as u32);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let offset = (y * SIDE + x) * 2;
            let pixel = u16::from_le_bytes([raw[offset], raw[offset + 1]]);
            let color = image::Rgb([
                ((pixel >> 11) * 255 / 31) as u8,
                (((pixel >> 5) & 63) * 255 / 63) as u8,
                ((pixel & 31) * 255 / 31) as u8,
            ]);
            for dy in 0..SCALE { for dx in 0..SCALE {
                image.put_pixel((x * SCALE + dx) as u32, (y * SCALE + dy) as u32, color);
            }}
        }
    }
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image).write_to(&mut png, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(png.into_inner())
}

/// Saved portraits keep the last picture for each cat, so the card is right at launch.
fn save_portrait(dir: &std::path::Path, id: u32, key: &str, png: &[u8]) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(dir.join(format!("{id}.png")), png);
    let _ = std::fs::write(dir.join(format!("{id}.key")), key);
}

fn load_portraits(dir: &std::path::Path) -> HashMap<u32, (String, ImageBytes)> {
    let mut images = HashMap::new();
    let Ok(entries) = std::fs::read_dir(dir) else { return images };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("png") {
            continue;
        }
        let Some(id) = path.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let Ok(key) = std::fs::read_to_string(path.with_extension("key")) else { continue };
        let Ok(png) = std::fs::read(&path) else { continue };
        images.insert(id, (key, ImageBytes::new(png)));
    }
    images
}

fn connect(state: State) {
    let address = state.address.get_untracked().trim().to_owned();
    if address.is_empty() {
        state
            .message
            .set("Enter CyberCat’s local IP address.".into());
        return;
    }
    if state.target.get_untracked() != address {
        state.status.set(None);
        state.last_update.set(None);
        state.device_id.set(None);
        state.target.set(address);
    }
    refresh(state);
}

fn refresh(state: State) {
    let address = state.target.get_untracked();
    if address.is_empty() || state.busy.get_untracked() {
        return;
    }
    state.busy.set(true);
    if state.last_update.get_untracked().is_none() {
        state.link.set("Connecting…".into());
    }
    let requested = address.clone();
    let expected_id = state.device_id.get_untracked();
    #[cfg_attr(not(target_os = "android"), allow(unused_variables))]
    let ble = state.ble.get_untracked();
    zgui::reactive::spawn_detached(async move {
        let response = blocking(move || {
            // Wi-Fi first, then the board's mDNS name, then Bluetooth.
            let wifi = fetch(requested.clone()).map(|status| (status, requested.clone())).or_else(|error| {
                let Some(id) = expected_id.as_deref() else {
                    return Err(error);
                };
                let host = format!("cybercat-{id}.local");
                fetch(host.clone()).map(|status| (status, host))
            });
            let (status, resolved, via_ble) = match wifi {
                Ok((status, resolved)) => (status, resolved, false),
                #[cfg(target_os = "android")]
                Err(_) if ble.is_some() => {
                    let json = scanner::ble_read(ble.as_deref().unwrap_or_default())?;
                    let status: Status = serde_json::from_str(&json).map_err(|error| error.to_string())?;
                    let resolved = status.ip.clone().filter(|ip| !ip.is_empty()).unwrap_or(requested);
                    (status, resolved, true)
                }
                Err(error) => return Err(error),
            };
            if expected_id
                .as_ref()
                .is_some_and(|id| status.device_id.as_ref() != Some(id))
            {
                return Err("Paired CyberCat identity changed".to_owned());
            }
            Ok((status, resolved, via_ble))
        })
        .await;
        state.busy.set(false);
        if state.target.get_untracked() != address {
            refresh(state);
            return;
        }
        match response {
            Ok((status, resolved, via_ble)) => {
                // Portraits come over Wi-Fi only; Bluetooth shows the saved ones.
                for (index, cat) in status.cats.iter().enumerate().filter(|_| !via_ble) {
                    let id = cat.id.unwrap_or(index as u32);
                    let key = format!("{resolved}/{index}/{}/{:?}/{:?}/{:?}/{:?}/{:?}/{}",
                        cat.stage, cat.coat, cat.body, cat.ears, cat.belly, cat.outfit, cat.sleeping);
                    if state.portraits.with(|images| images.get(&id).is_some_and(|(old, _)| old == &key)) {
                        continue;
                    }
                    let portrait_state = state.clone();
                    let portrait_address = resolved.clone();
                    let portrait_target = resolved.clone();
                    let portrait_dir = state.portrait_dir.clone();
                    zgui::reactive::spawn_detached(async move {
                        if let Ok(png) = blocking(move || fetch_portrait(&portrait_address, index)).await {
                            if portrait_state.target.get_untracked() == portrait_target {
                                if let Some(dir) = &portrait_dir {
                                    save_portrait(dir, id, &key, &png);
                                }
                                portrait_state.portraits.update(|images| {
                                    images.insert(id, (key, ImageBytes::new(png)));
                                });
                            }
                        }
                    });
                }
                if let Some(id) = &status.device_id {
                    state.device_id.set(Some(id.clone()));
                    if let Some(path) = &state.device_id_file {
                        let _ = std::fs::write(path, id);
                    }
                    #[cfg(target_os = "android")]
                    if state.care_enabled.get_untracked() {
                        let _ = scanner::configure_care(true, &resolved, id);
                    }
                    #[cfg(target_os = "android")]
                    if !via_ble && state.ble.get_untracked().is_none() {
                        learn_ble(state.clone(), id.clone());
                    }
                    #[cfg(target_os = "android")]
                    let _ = scanner::save_board(
                        &resolved,
                        &state.token.get_untracked().unwrap_or_default(),
                        &state.ble.get_untracked().unwrap_or_default(),
                    );
                }
                state.target.set(resolved.clone());
                state.address.set(resolved.clone());
                #[cfg(target_os = "android")]
                if let (Some(path), Ok(json)) = (&state.status_file, serde_json::to_string(&status)) {
                    let _ = std::fs::write(path, json);
                }
                let old_firmware = status.schema.unwrap_or(0) < PAYLOAD_SCHEMA;
                state.status.set(Some(status));
                state.last_update.set(Some(Instant::now()));
                if old_firmware {
                    state.message.set("CyberCat firmware is older than this app. Update the board to see every stat.".into());
                }
                state.link.set(if via_ble { "Connected over Bluetooth" } else { "Connected over Wi‑Fi" }.into());
                if let Some(path) = &state.address_file
                    && std::fs::read_to_string(path).ok().as_deref() != Some(&resolved)
                    && std::fs::write(path, &resolved).is_err()
                {
                    state
                        .message
                        .set("Connected, but could not save address".into());
                }
            }
            Err(error) => {
                state.link.set(format!("Can’t reach CyberCat: {error}"));
            }
        }
    });
}

/// Connected over Wi-Fi but no Bluetooth address yet: ask for the permission once, then find
/// the board by device ID. One search per launch, so a board without Bluetooth costs one scan.
#[cfg(target_os = "android")]
fn learn_ble(state: State, device_id: String) {
    use std::sync::atomic::{AtomicBool, Ordering};
    static ASKED: AtomicBool = AtomicBool::new(false);
    static SEARCHED: AtomicBool = AtomicBool::new(false);
    if !scanner::ble_allowed().unwrap_or(false) {
        if !ASKED.swap(true, Ordering::SeqCst) {
            let _ = scanner::request_ble();
        }
        return;
    }
    if SEARCHED.swap(true, Ordering::SeqCst) {
        return;
    }
    zgui::reactive::spawn_detached(async move {
        if let Ok(ble) = blocking(move || scanner::ble_find(&device_id)).await {
            if let Some(path) = &state.ble_file {
                let _ = std::fs::write(path, &ble);
            }
            state.ble.set(Some(ble));
        }
    });
}

/// After Wi-Fi setup: keep the pairing details, find the board over Bluetooth, and wait
/// for it to report its home Wi-Fi address.
#[cfg(target_os = "android")]
fn finish_pairing(state: State, device_id: String, token: String) {
    state.device_id.set(Some(device_id.clone()));
    if let Some(path) = &state.device_id_file {
        let _ = std::fs::write(path, &device_id);
    }
    state.status.set(None);
    state.last_update.set(None);
    state.token.set(Some(token.clone()));
    if let Some(path) = &state.token_file {
        let _ = std::fs::write(path, &token);
    }
    state.message.set("Wi‑Fi sent. Finding CyberCat over Bluetooth…".into());
    zgui::reactive::spawn_detached(async move {
        let id = device_id.clone();
        let found = blocking(move || -> Result<(String, Option<String>), String> {
            let deadline = Instant::now() + Duration::from_secs(90);
            let mut last = "CyberCat not found over Bluetooth".to_owned();
            while Instant::now() < deadline {
                match scanner::ble_find(&id) {
                    Ok(ble) => {
                        while Instant::now() < deadline {
                            if let Ok(json) = scanner::ble_read(&ble)
                                && let Ok(status) = serde_json::from_str::<Status>(&json)
                                && status.device_id.as_deref() == Some(id.as_str())
                                && let Some(ip) = status.ip.filter(|ip| !ip.is_empty())
                            {
                                return Ok((ble, Some(ip)));
                            }
                            std::thread::sleep(Duration::from_secs(3));
                        }
                        return Ok((ble, None));
                    }
                    Err(error) => {
                        last = error;
                        std::thread::sleep(Duration::from_secs(2));
                    }
                }
            }
            Err(last)
        })
        .await;
        let mdns = format!("cybercat-{device_id}.local");
        let address = match found {
            Ok((ble, ip)) => {
                if let Some(path) = &state.ble_file {
                    let _ = std::fs::write(path, &ble);
                }
                state.ble.set(Some(ble));
                state.message.set("CyberCat paired".into());
                ip.unwrap_or(mdns)
            }
            Err(error) => {
                state.message.set(format!("Bluetooth: {error}. Trying Wi‑Fi…"));
                mdns
            }
        };
        state.target.set(address.clone());
        state.address.set(address);
        refresh(state);
    });
}

#[cfg(target_os = "android")]
fn check_updates(state: State, announce: bool) {
    if state.update_busy.get_untracked() {
        return;
    }
    state.update_busy.set(true);
    let busy = state.update_busy;
    let message = state.message;
    let update = state.update;
    let firmware_update = state.firmware_update;
    let board = state.status.with_untracked(|status| status.as_ref().and_then(|s| Some((s.board?, s.firmware_build?))));
    zgui::reactive::spawn_detached(async move {
        let found = blocking(move || {
            let installed = scanner::installed_version()?;
            updates::latest(installed)
        })
        .await;
        match found {
            Ok(Some(found)) => {
                if announce {
                    message.set(format!("Update available (build {}).", found.code));
                }
                update.set(Some(found));
            }
            Ok(None) => {
                update.set(None);
                if announce {
                    message.set("CyberCat is up to date.".into());
                }
            }
            Err(error) => {
                if announce {
                    message.set(format!("Could not check for updates: {error}"));
                }
            }
        }
        if let Some((board, build)) = board {
            if let Ok(found) = blocking(move || updates::latest_firmware(build, board)).await {
                firmware_update.set(found);
            }
        }
        busy.set(false);
    });
}

#[cfg(target_os = "android")]
fn install_update(state: State) {
    if state.update_busy.get_untracked() {
        return;
    }
    let Some(found) = state.update.get_untracked() else {
        state.message.set("No update to install. Check for updates first.".into());
        return;
    };
    let Some(dir) = state.update_dir.clone() else {
        state.message.set("Storage unavailable for update".into());
        return;
    };
    let message = state.message;
    let busy = state.update_busy;
    busy.set(true);
    message.set("Downloading update…".into());
    zgui::reactive::spawn_detached(async move {
        let result = blocking(move || {
            let path = updates::download(&found, &dir)?;
            scanner::install_update(&path.to_string_lossy())
        })
        .await;
        message.set(match result {
            Ok(text) => text,
            Err(error) => format!("Update failed: {error}"),
        });
        busy.set(false);
    });
}

#[cfg(target_os = "android")]
fn install_firmware(state: State) {
    if state.update_busy.get_untracked() { return; }
    let Some(update) = state.firmware_update.get_untracked() else { return; };
    let Some(dir) = state.update_dir.clone() else { return; };
    let Some(token) = state.token.get_untracked() else {
        state.message.set("Pair CyberCat before updating firmware.".into());
        return;
    };
    let Some(device_id) = state.device_id.get_untracked() else { return; };
    let address = state.target.get_untracked();
    let busy = state.update_busy;
    let message = state.message;
    busy.set(true);
    message.set("Downloading firmware…".into());
    zgui::reactive::spawn_detached(async move {
        let result = blocking(move || {
            let path = updates::download_firmware(&update, &dir)?;
            let base = address.trim_end_matches('/');
            let url = if base.starts_with("http://") || base.starts_with("https://") { format!("{base}/recovery") } else { format!("http://{base}/recovery") };
            let agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).build().new_agent();
            // Recovery may already be running after an interrupted update.
            let _ = agent.post(url).send(token.as_bytes());
            scanner::install_firmware(&path.to_string_lossy(), &device_id)
        }).await;
        match result {
            Ok(text) if !text.starts_with("firmware-done:") => message.set(text),
            Ok(text) => { message.set(text.trim_start_matches("firmware-done:").to_owned()); busy.set(false); }
            Err(error) => { message.set(format!("Firmware update failed: {error}")); busy.set(false); }
        }
    });
}

#[cfg(target_os = "android")]
fn install_recovery(state: State) {
    if state.update_busy.get_untracked() { return; }
    let Some(update) = state.firmware_update.get_untracked() else { return; };
    let Some(token) = state.token.get_untracked() else { return; };
    let address = state.target.get_untracked();
    let busy = state.update_busy;
    let message = state.message;
    busy.set(true);
    message.set("Updating recovery firmware…".into());
    zgui::reactive::spawn_detached(async move {
        let result = blocking(move || updates::install_recovery(&update, &address, &token)).await;
        message.set(match result { Ok(()) => "Recovery updated.".into(), Err(error) => format!("Recovery update failed: {error}") });
        busy.set(false);
    });
}

#[component]
fn Companion() -> impl IntoView {
    let state = use_local_context::<State>().expect("app state");
    #[cfg(target_os = "android")]
    zgui::app::android::system_bar_theme(None);
    refresh(state.clone());
    let tick = RwSignal::new_local(Instant::now());
    let clock = set_interval(Duration::from_secs(1), move || tick.set(Instant::now()));
    on_cleanup_local(move || drop(clock));
    let timer_state = state.clone();
    let timer = set_interval(Duration::from_secs(5), move || {
        // Android: no polling while the app is in the background.
        #[cfg(target_os = "android")]
        if !scanner::is_foreground().unwrap_or(false) {
            return;
        }
        refresh(timer_state.clone());
    });
    on_cleanup_local(move || drop(timer));
    #[cfg(target_os = "android")]
    {
        check_updates(state.clone(), false);
        let update_state = state.clone();
        let update_timer = set_interval(Duration::from_secs(15 * 60), move || {
            if scanner::is_foreground().unwrap_or(false) {
                check_updates(update_state.clone(), false);
            }
        });
        on_cleanup_local(move || drop(update_timer));
        let report_state = state.clone();
        let board_state = state.clone();
        let last_board = RwSignal::new_local(None::<(u8, u64)>);
        let board_timer = set_interval(Duration::from_secs(5), move || {
            if !scanner::is_foreground().unwrap_or(false) || board_state.update_busy.get_untracked() { return; }
            let current = board_state.status.with_untracked(|s| s.as_ref().and_then(|s| Some((s.board?, s.firmware_build?))));
            if current.is_some() && current != last_board.get_untracked() {
                last_board.set(current);
                check_updates(board_state.clone(), false);
            }
        });
        on_cleanup_local(move || drop(board_timer));
        let report_timer = set_interval(Duration::from_millis(250), move || {
            if let Ok(Some(report)) = scanner::take_report() {
                if let Some(outcome) = report.strip_prefix("firmware-done:") {
                    report_state.update_busy.set(false);
                    report_state.message.set(outcome.to_owned());
                    refresh(report_state.clone());
                    return;
                }
                match report.strip_prefix("paired:").and_then(|pair| pair.split_once('#')) {
                    Some((id, token)) => finish_pairing(report_state.clone(), id.to_owned(), token.to_owned()),
                    None => report_state.message.set(report),
                }
            }
        });
        on_cleanup_local(move || drop(report_timer));
    }
    // 0 My Cats, 1 Limits, 2 Settings.
    let tab = RwSignal::new_local(0u8);
    let update_banner = {
        #[cfg(target_os = "android")]
        {
            let update = state.update;
            let busy = state.update_busy;
            let install_state = state.clone();
            let firmware_state = state.clone();
            let recovery_state = state.clone();
            let firmware = state.firmware_update;
            view! {
                if move ||firmware.with(Option::is_some) {
                    column(class="card") {
                        text(class="section") {{move ||firmware.with(|u| u.as_ref().map(|u| format!("Firmware update available (build {})", u.code)).unwrap_or_default())}}
                        Button(disabled=busy,on:click={let firmware_state = firmware_state.clone(); move |_|install_firmware(firmware_state.clone())}) {"Update CyberCat"}
                        Button(variant=ButtonVariant::Secondary,disabled=busy,on:click={let recovery_state = recovery_state.clone(); move |_|install_recovery(recovery_state.clone())}) {"Update recovery"}
                    }
                }
                if move ||update.with(Option::is_some) {
                    column(class="card") {
                        text(class="section") {{move ||update.with(|u| u.as_ref().map(|u| format!("App update available (build {})", u.code)).unwrap_or_default())}}
                        Button(disabled=busy,on:click={let install_state = install_state.clone(); move |_|install_update(install_state.clone())}) {"Install update"}
                    }
                }
            }
        }
        #[cfg(not(target_os = "android"))]
        ()
    };
    view! {
        ThemeProvider(light=Signal::stored_local(light_theme()),dark=Signal::stored_local(dark_theme())) {
            column(class="app") {
                scroll(class="page") {
                    column(class="screen") {
                        {update_banner}
                        if move ||tab.get() == 0 { Cats(tick=tick,tab=tab) }
                        else { if move ||tab.get() == 1 { Limits(token=state.token) } else { Settings() } }
                    }
                }
                row(class="tabs") {
                    Button(variant=ButtonVariant::Ghost,class="tab",class:tab-selected=move ||tab.get() == 0,on:click=move |_|tab.set(0)) {"My Cats"}
                    Button(variant=ButtonVariant::Ghost,class="tab",class:tab-selected=move ||tab.get() == 1,on:click=move |_|tab.set(1)) {"Apps"}
                    Button(variant=ButtonVariant::Ghost,class="tab",class:tab-selected=move ||tab.get() == 2,on:click=move |_|tab.set(2)) {"Settings"}
                }
            }
        }
    }
}

/// zgui's own widgets (buttons, inputs) take their surfaces from the shared palette in theme.css.
fn light_theme() -> Theme {
    Theme::light().with_css(THEME_TOKENS)
}

fn dark_theme() -> Theme {
    Theme::dark().with_css(THEME_TOKENS)
}

const THEME_TOKENS: &str = "--zui-color-background: var(--cc-background);
    --zui-color-foreground: var(--cc-text);
    --zui-color-card: var(--cc-card);
    --zui-color-card-foreground: var(--cc-text);
    --zui-color-primary: var(--cc-accent);
    --zui-color-primary-foreground: var(--cc-accent-text);
    --zui-color-ring: var(--cc-accent);
    --zui-color-secondary: var(--cc-track);
    --zui-color-secondary-foreground: var(--cc-text);
    --zui-color-muted: var(--cc-track);
    --zui-color-muted-foreground: var(--cc-muted);
    --zui-color-input: var(--cc-track);
    --zui-color-border: var(--cc-track);";

#[component]
fn Cats(tick: RwSignal<Instant, LocalStorage>, tab: RwSignal<u8, LocalStorage>) -> impl IntoView {
    let state = use_local_context::<State>().expect("app state");
    let status = state.status;
    let link = state.link;
    let last_update = state.last_update;
    let message = state.message;
    let has_status = move || status.with(Option::is_some);
    let entries = move || {
        status.with(|value| {
            value.as_ref().map_or_else(Vec::new, |s| {
                s.cats.iter().enumerate().map(|(index, cat)| (cat.id.unwrap_or(index as u32), index)).collect::<Vec<_>>()
            })
        })
    };
    let connection = move || {
        let now = tick.get();
        let age = last_update.get().map(|at| now.saturating_duration_since(at).as_secs());
        match age {
            Some(age) => format!("{} · updated {age}s ago", link.get()),
            None => link.get(),
        }
    };
    let agitated = move || status.with(|s| s.as_ref().and_then(|s| s.agitated).unwrap_or(false));
    view! {
        text(class="title") {"My Cats"}
        text(class="connection") {{connection}}
        if move ||!message.with(String::is_empty) {
            text(class="message") {{move ||message.get()}}
        }
        if move ||agitated() {
            text(class="callout") {"Too much phone: your cat is sulking until you put it down."}
        }
        if move ||!has_status() {
            column(class="card empty") {
                text(class="name") {"No CyberCat yet"}
                text(class="hint") {"Set one up from Settings. Your phone joins its setup Wi‑Fi, gives it your home Wi‑Fi, and pairs over Bluetooth."}
                Button(on:click=move |_|tab.set(2)) {"Set up CyberCat"}
            }
        }
        for entry in move ||entries(), key=|entry: &(u32,usize)|entry.0 {
            CatCard(status=status,portraits=state.portraits,index=entry.1)
        }
    }
}

#[component]
fn Settings() -> impl IntoView {
    let state = use_local_context::<State>().expect("app state");
    let message = state.message;
    let link = state.link;
    let connect_state = state.clone();
    let ble = state.ble;
    #[cfg(target_os = "android")]
    let android = {
        let ssid = RwSignal::new_local(String::new());
        let password = RwSignal::new_local(String::new());
        let wifi_file = state.wifi_file.clone();
        // Fill in the network the phone is on, and the password used for it last time.
        // Rechecked while Settings is open, so it fills in right after location is allowed.
        let fill_file = wifi_file.clone();
        let fill = move || {
            if !ssid.with_untracked(String::is_empty) {
                return;
            }
            if let Ok(name) = scanner::current_wifi()
                && !name.is_empty()
            {
                if let Some(saved) = saved_wifi(fill_file.as_deref()).remove(&name) {
                    password.set(saved);
                }
                ssid.set(name);
            }
        };
        fill();
        let fill_timer = set_interval(Duration::from_secs(2), fill);
        on_cleanup_local(move || drop(fill_timer));
        let care_state = state.clone();
        let care_enabled = state.care_enabled;
        let check_state = state.clone();
        let install_state = state.clone();
        let update = state.update;
        let busy = state.update_busy;
        view! {
            column(class="card") {
                text(class="section") {"Set up a CyberCat"}
                text(class="hint") {"On CyberCat open Options → Set up Wi‑Fi, then tap Set up CyberCat. Your phone sends it this Wi‑Fi and pairs over Bluetooth."}
                column(class="field") {
                    text(class="field-label") {"Home Wi‑Fi"}
                    Input(value=ssid,label="Home Wi‑Fi name",placeholder="Wi‑Fi name")
                }
                column(class="field") {
                    text(class="field-label") {"Password"}
                    Input(value=password,label="Home Wi‑Fi password",placeholder="Password")
                }
                Button(on:click=move |_| {
                    let name = ssid.get_untracked().trim().to_owned();
                    let secret = password.get_untracked();
                    if name.is_empty() {
                        message.set("Enter your home Wi‑Fi name".to_owned());
                    } else if let Err(error) = scanner::setup_wifi(&name, &secret) {
                        message.set(error);
                    } else {
                        save_wifi(wifi_file.as_deref(), &name, &secret);
                    }
                }) {"Set up CyberCat"}
            }
            column(class="card") {
                row(class="toggle-row") {
                    text(class="section grow") {"Care alerts"}
                    Switch(a11y:label="Care alerts",checked=Binding::controlled(Signal::derive_local(move ||care_enabled.get()), move |enabled: bool| {
                    care_state.care_enabled.set(enabled);
                    if let Some(path) = &care_state.care_file {
                        let _ = std::fs::write(path, if enabled {"on"} else {"off"});
                    }
                    let address = care_state.target.get_untracked();
                    let id = care_state.device_id.get_untracked().unwrap_or_default();
                    if let Err(error) = scanner::configure_care(enabled, &address, &id) {
                        care_state.message.set(error);
                    }
                    }))
                }
                text(class="hint") {{move ||if care_enabled.get() {
                    "On: you get a notification when a cat gets sick, needs the vet, or runs low on food, play, energy, health, or love, even with the app closed. CyberCat is checked about every 15 minutes over Wi‑Fi, or Bluetooth when you are away from Wi‑Fi."
                } else {
                    "Off: no notifications. Turn on to hear when a cat gets sick, needs the vet, or runs low on something, even with the app closed."
                }}}
            }
            column(class="card") {
                text(class="section") {"Updates"}
                row(class="button-row") {
                    Button(variant=ButtonVariant::Secondary,disabled=busy,on:click=move |_| check_updates(check_state.clone(), true)) {"Check"}
                    Button(variant=ButtonVariant::Secondary,disabled=Signal::derive_local(move ||busy.get() || update.with(Option::is_none)),on:click=move |_| install_update(install_state.clone())) {"Install"}
                }
            }
        }
    };
    #[cfg(not(target_os = "android"))]
    let android = ();
    view! {
        text(class="title") {"Settings"}
        if move ||!message.with(String::is_empty) {
            text(class="message") {{move ||message.get()}}
        }
        column(class="card") {
            text(class="section") {"Connection"}
            text(class="hint") {{move ||link.get()}}
            text(class="hint") {{move ||if ble.with(Option::is_some) {"Bluetooth: paired"} else {"Bluetooth: not set up"}}}
            row(class="button-row") {
                Input(value=state.address,label="CyberCat address",placeholder="192.168.1.50")
                Button(variant=ButtonVariant::Secondary,class="fit",on:click=move |_|connect(connect_state.clone())) {"Connect"}
            }
        }
        {android}
    }
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn saved_wifi(path: Option<&std::path::Path>) -> HashMap<String, String> {
    path.and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn save_wifi(path: Option<&std::path::Path>, name: &str, password: &str) {
    let mut saved = saved_wifi(path);
    saved.insert(name.to_owned(), password.to_owned());
    if let (Some(path), Ok(json)) = (path, serde_json::to_string(&saved)) {
        let _ = std::fs::write(path, json);
    }
}

#[derive(Clone, Default, Deserialize)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct LimitsState {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    access: bool,
    #[serde(default)]
    apps: Vec<LimitApp>,
    /// Limited apps count as over their limit between these hours.
    #[serde(default)]
    bedtime: bool,
    #[serde(default, rename = "bedStart")]
    bed_start: u32,
    #[serde(default, rename = "bedEnd")]
    bed_end: u32,
    error: Option<String>,
}

#[derive(Clone, Deserialize)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct LimitApp {
    package: String,
    label: String,
    session: u32,
    /// The daily limit, or for a goal the daily goal.
    daily: u32,
    used: u32,
    /// A good app: using it makes the cat happier.
    #[serde(default)]
    goal: bool,
    /// The goal was met and the cat heard about it today.
    #[serde(default)]
    met: bool,
}

#[derive(Clone, Deserialize)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct Launchable {
    package: String,
    label: String,
}

#[cfg(target_os = "android")]
fn limits_command(limits: RwSignal<LimitsState, LocalStorage>, message: RwSignal<String, LocalStorage>, command: serde_json::Value) {
    match scanner::limits(&command.to_string())
        .and_then(|json| serde_json::from_str::<LimitsState>(&json).map_err(|error| error.to_string()))
    {
        Ok(next) => match next.error {
            Some(error) => message.set(error),
            None => limits.set(next),
        },
        Err(error) => message.set(error),
    }
}

#[cfg(target_os = "android")]
#[component]
fn Limits(token: RwSignal<Option<String>, LocalStorage>) -> impl IntoView {
    let message = use_local_context::<State>().expect("app state").message;
    let limits = RwSignal::new_local(LimitsState::default());
    limits_command(limits, message, serde_json::json!({"op": "get"}));
    // Picks up Usage Access granted in Android settings and today's minutes.
    let timer = set_interval(Duration::from_secs(3), move || limits_command(limits, message, serde_json::json!({"op": "get"})));
    on_cleanup_local(move || drop(timer));
    // Some(true) while picking a good app, Some(false) while picking a limit.
    let picking = RwSignal::new_local(None::<bool>);
    let choices = RwSignal::new_local(Vec::<Launchable>::new());
    let filter = RwSignal::new_local(String::new());
    let open_picker = move |goal: bool| {
        match scanner::limits(r#"{"op":"apps"}"#).and_then(|json| serde_json::from_str::<Vec<Launchable>>(&json).map_err(|error| error.to_string())) {
            Ok(apps) => {
                choices.set(apps);
                filter.set(String::new());
                picking.set(Some(goal));
            }
            Err(error) => message.set(error),
        }
    };
    let shown = move || {
        let filter = filter.get().to_lowercase();
        let limited = limits.with(|l| l.apps.iter().map(|app| app.package.clone()).collect::<Vec<_>>());
        choices.with(|apps| {
            apps.iter()
                .filter(|app| !limited.contains(&app.package) && app.label.to_lowercase().contains(&filter))
                .take(30)
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let rows = move |goal: bool| {
        limits.with(|l| {
            l.apps.iter().filter(|app| app.goal == goal).map(|app| (app.package.clone(), app.label.clone(), app.session, app.daily, app.goal)).collect::<Vec<_>>()
        })
    };
    let has_goals = move || limits.with(|l| l.apps.iter().any(|app| app.goal));
    let has_limits = move || limits.with(|l| l.apps.iter().any(|app| !app.goal));
    view! {
        text(class="title") {"Apps"}
        text(class="connection") {"Over a limit, or in a limited app at bedtime, and every cat sulks: each minute costs love, food, and play, and they won't be petted, chase toys, or play games. Afterwards they keep sulking for half as long, up to 15 minutes. Time in a good app, like reading or learning, wears that down and makes them happier."}
        if move ||token.with(Option::is_none) {
            text(class="callout") {"Your cat can't hear about apps yet. Set it up once from Settings → Set up a CyberCat."}
        }
        if move ||!message.with(String::is_empty) {
            text(class="message") {{move ||message.get()}}
        }
        column(class="card") {
            if move ||!limits.with(|l| l.access) {
                text(class="hint") {"CyberCat needs Usage Access to see which app is open. Nothing leaves your phone."}
                Button(on:click=move |_| limits_command(limits, message, serde_json::json!({"op": "access"}))) {"Allow usage access"}
            } else {
                row(class="toggle-row") {
                    text(class="section grow") {"App tracking"}
                    Switch(a11y:label="App tracking",checked=Binding::controlled(Signal::derive_local(move ||limits.with(|l| l.enabled)), move |on: bool| {
                        limits_command(limits, message, serde_json::json!({"op": "enable", "on": on}));
                    }))
                }
                text(class="hint") {{move ||if limits.with(|l| l.enabled) {
                    "On: limits and good apps count, checked only while the screen is on."
                } else {
                    "Off: nothing is tracked, and your cat ignores phone use."
                }}}
            }
        }
        BedtimeCard(limits=limits,message=message)
        text(class="section") {"Limits"}
        if move ||!has_limits() {
            text(class="hint") {"No limits yet."}
        }
        for row in move ||rows(false), key=|row: &(String, String, u32, u32, bool)|row.clone() {
            LimitRow(limits=limits,message=message,package=row.0,label=row.1,session=row.2,daily=row.3,goal=row.4)
        }
        text(class="section") {"Good apps"}
        if move ||!has_goals() {
            text(class="hint") {"No good apps yet. Pick one you want to use more, and a daily goal."}
        }
        for row in move ||rows(true), key=|row: &(String, String, u32, u32, bool)|row.clone() {
            LimitRow(limits=limits,message=message,package=row.0,label=row.1,session=row.2,daily=row.3,goal=row.4)
        }
        if move ||picking.get().is_none() {
            row(class="button-row") {
                Button(variant=ButtonVariant::Secondary,on:click=move |_|open_picker(false)) {"Add a limit"}
                Button(variant=ButtonVariant::Secondary,on:click=move |_|open_picker(true)) {"Add a good app"}
            }
        } else {
            column(class="card") {
                row(class="toggle-row") {
                    text(class="section grow") {{move ||if picking.get() == Some(true) {"Add a good app"} else {"Add a limit"}}}
                    Button(variant=ButtonVariant::Ghost,class="fit",on:click=move |_|picking.set(None)) {"Done"}
                }
                Input(value=filter,label="Search apps",placeholder="Search apps")
                for app in move ||shown(), key=|app: &Launchable|app.package.clone() {
                    Button(variant=ButtonVariant::Ghost,class="app-choice",on:click={
                        let package = app.package.clone();
                        move |_| {
                            let command = if picking.get_untracked() == Some(true) {
                                serde_json::json!({"op": "goal", "package": package, "daily": 20})
                            } else {
                                serde_json::json!({"op": "set", "package": package, "session": 20, "daily": 60})
                            };
                            limits_command(limits, message, command);
                            picking.set(None);
                        }
                    }) {{app.label.clone()}}
                }
            }
        }
    }
}

#[cfg(target_os = "android")]
#[component]
fn BedtimeCard(limits: RwSignal<LimitsState, LocalStorage>, message: RwSignal<String, LocalStorage>) -> impl IntoView {
    let start_text = RwSignal::new_local(String::new());
    let end_text = RwSignal::new_local(String::new());
    let send = move |on: bool| {
        // An empty field keeps the saved hour.
        let (saved_start, saved_end) = limits.with_untracked(|l| (l.bed_start, l.bed_end));
        let hour = |text: String, saved: u32| if text.trim().is_empty() { Some(saved) } else { text.trim().parse::<u32>().ok().filter(|hour| *hour < 24) };
        match (hour(start_text.get_untracked(), saved_start), hour(end_text.get_untracked(), saved_end)) {
            (Some(start), Some(end)) => {
                message.set(String::new());
                limits_command(limits, message, serde_json::json!({"op": "bedtime", "on": on, "start": start, "end": end}));
            }
            _ => message.set("Enter bedtime hours from 0 to 23".into()),
        }
    };
    view! {
        column(class="card") {
            row(class="toggle-row") {
                text(class="section grow") {"Bedtime"}
                Switch(a11y:label="Bedtime",checked=Binding::controlled(Signal::derive_local(move ||limits.with(|l| l.bedtime)), move |on: bool| send(on)))
            }
            text(class="hint") {{move ||{
                let (start, end) = limits.with(|l| (l.bed_start, l.bed_end));
                if limits.with(|l| l.bedtime) {
                    format!("On: from {start}:00 to {end}:00 any limited app counts as over its limit: reminders every minute, and your cat sulks.")
                } else {
                    format!("Off. When on, from {start}:00 to {end}:00 any limited app counts as over its limit.")
                }
            }}}
            row(class="button-row") {
                column(class="field") {
                    text(class="field-label") {"From (hour)"}
                    Input(value=start_text,label="Bedtime starts",placeholder="22")
                }
                column(class="field") {
                    text(class="field-label") {"Until (hour)"}
                    Input(value=end_text,label="Bedtime ends",placeholder="7")
                }
            }
            row(class="button-row") {
                Button(on:click=move |_| send(limits.with_untracked(|l| l.bedtime))) {"Save hours"}
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
#[component]
fn Limits(token: RwSignal<Option<String>, LocalStorage>) -> impl IntoView {
    let _ = token;
    view! { text(class="hint") {"App limits run on Android."} }
}

#[cfg(target_os = "android")]
#[component]
fn LimitRow(
    limits: RwSignal<LimitsState, LocalStorage>,
    message: RwSignal<String, LocalStorage>,
    package: String,
    label: String,
    session: u32,
    daily: u32,
    goal: bool,
) -> impl IntoView {
    let session_text = RwSignal::new_local(session.to_string());
    let daily_text = RwSignal::new_local(daily.to_string());
    let used_package = package.clone();
    let state = Memo::new(move |_| limits.with(|l| l.apps.iter().find(|app| app.package == used_package).map_or((0, false), |app| (app.used, app.met))));
    let used = move || state.get().0;
    let save_package = package.clone();
    let remove_package = package;
    view! {
        column(class="card") {
            row(class="toggle-row") {
                text(class="section grow") {{label}}
                text(class="hint") {{move ||if !goal {
                    format!("{} min today", used())
                } else if state.get().1 {
                    "Goal met today".to_string()
                } else {
                    format!("{} of {} min today", used().min(daily), daily)
                }}}
            }
            if move ||goal {
                column(class="field") {
                    text(class="field-label") {"Daily goal (min)"}
                    Input(value=daily_text,label="Minutes per day",placeholder="20")
                }
            } else {
            row(class="button-row") {
                column(class="field") {
                    text(class="field-label") {"Per session (min)"}
                    Input(value=session_text,label="Minutes per session",placeholder="20")
                }
                column(class="field") {
                    text(class="field-label") {"Per day (min)"}
                    Input(value=daily_text,label="Minutes per day",placeholder="60")
                }
            }
            }
            row(class="button-row") {
                Button(variant=ButtonVariant::Secondary,on:click=move |_| limits_command(limits, message, serde_json::json!({"op": "remove", "package": remove_package}))) {"Remove"}
                Button(on:click=move |_| {
                    let parse = |text: String| text.trim().parse::<u32>().ok().filter(|minutes| (1..=1440).contains(minutes));
                    if goal {
                        match parse(daily_text.get_untracked()) {
                            Some(daily) => {
                                message.set(String::new());
                                limits_command(limits, message, serde_json::json!({"op": "goal", "package": save_package, "daily": daily}));
                            }
                            None => message.set("Enter 1–1440 minutes for the daily goal".into()),
                        }
                        return;
                    }
                    match (parse(session_text.get_untracked()), parse(daily_text.get_untracked())) {
                        (Some(session), Some(daily)) => {
                            message.set(String::new());
                            limits_command(limits, message, serde_json::json!({"op": "set", "package": save_package, "session": session, "daily": daily}));
                        }
                        _ => message.set("Enter 1–1440 minutes for each limit".into()),
                    }
                }) {"Save"}
            }
        }
    }
}

#[component]
fn CatCard(status: RwSignal<Option<Status>, LocalStorage>, portraits: RwSignal<HashMap<u32, (String, ImageBytes)>, LocalStorage>, index: usize) -> impl IntoView {
    let cat = move || status.with(|state| state.as_ref()?.cats.get(index).cloned());
    let portrait = move || {
        let id = cat().and_then(|cat| cat.id).unwrap_or(index as u32);
        portraits.with(|images| images.get(&id).map(|(_, image)| image.url()))
    };
    let alert = move || {
        cat().and_then(|cat| {
            if cat.needs_vet {
                Some(format!("{} needs the vet. On CyberCat, open the Vet clinic and book a Vet visit.", cat.name))
            } else if cat.sick {
                Some(format!("{} is sick. On CyberCat, open the Vet clinic and give Medicine.", cat.name))
            } else {
                None
            }
        })
    };
    view! {
        column(class="card cat") {
            if move ||portrait().is_some() {
                {zgui::elements::image().class("portrait-pixels").src(Signal::derive_local(move ||portrait())).alt(Some("Cat portrait".to_string())).into_view()}
            } else {
                box(class="portrait-empty") {}
            }
            text(class="name") {{move ||cat().map(|cat|cat.name).unwrap_or_default()}}
            text(class="hint") {{move ||cat().map(|cat|format!("{}{}{}",cat.stage,if cat.sleeping {" · asleep"} else {""},cat.outfit.filter(|outfit|outfit!="none").map(|outfit|format!(" · {outfit}")).unwrap_or_default())).unwrap_or_default()}}
            if move ||alert().is_some() {
                text(class="callout") {{move ||alert().unwrap_or_default()}}
            }
            Meter(status=status,index=index,kind=StatKind::Food)
            Meter(status=status,index=index,kind=StatKind::Play)
            Meter(status=status,index=index,kind=StatKind::Energy)
            Meter(status=status,index=index,kind=StatKind::Health)
            Meter(status=status,index=index,kind=StatKind::Love)
        }
    }
}

/// A stat icon exactly as the board draws it: its bitmap layers in its colours, one square per
/// board pixel. A vector drawing stays sharp at any size, where a scaled image would be smoothed.
fn icon_svg(layers: &[design::Layer], stat: [u8; 3]) -> String {
    let side = design::ICON_SIZE;
    let mut pixels = vec![[0.0f32; 4]; side * side];
    for layer in layers {
        let color = match layer.color {
            "ink" => design::INK,
            "white" => design::WHITE,
            _ => stat,
        };
        for (pixel, &coverage) in pixels.iter_mut().zip(layer.alpha.iter()) {
            let alpha = f32::from(coverage) / 15.0;
            for channel in 0..3 {
                pixel[channel] = f32::from(color[channel]) * alpha + pixel[channel] * (1.0 - alpha);
            }
            pixel[3] = alpha + pixel[3] * (1.0 - alpha);
        }
    }
    // One path per colour, so squares of a colour join without seams.
    let mut paths: Vec<(String, String)> = Vec::new();
    for (index, pixel) in pixels.iter().enumerate() {
        let alpha = pixel[3];
        if alpha <= 0.0 {
            continue;
        }
        let paint = format!(
            "fill=\"#{:02x}{:02x}{:02x}\" fill-opacity=\"{:.2}\"",
            (pixel[0] / alpha) as u8,
            (pixel[1] / alpha) as u8,
            (pixel[2] / alpha) as u8,
            alpha
        );
        let square = format!("M{} {}h1v1h-1z", index % side, index / side);
        match paths.iter_mut().find(|path| path.0 == paint) {
            Some(path) => path.1.push_str(&square),
            None => paths.push((paint, square)),
        }
    }
    let body: String = paths.iter().map(|(paint, d)| format!("<path d=\"{d}\" {paint}/>")).collect();
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {side} {side}\">{body}</svg>")
}

#[derive(Clone, Copy)]
enum StatKind {
    Food,
    Play,
    Energy,
    Health,
    Love,
}

#[component]
fn Meter(
    status: RwSignal<Option<Status>, LocalStorage>,
    index: usize,
    kind: StatKind,
) -> impl IntoView {
    let (label, layers, color): (&str, &'static [design::Layer], [u8; 3]) = match kind {
        StatKind::Food => ("Food", &design::FOOD_ICON, design::FOOD),
        StatKind::Play => ("Play", &design::PLAY_ICON, design::PLAY),
        StatKind::Energy => ("Energy", &design::ENERGY_ICON, design::ENERGY),
        StatKind::Health => ("Health", &design::HEALTH_ICON, design::HEALTH),
        StatKind::Love => ("Love", &design::LOVE_ICON, design::LOVE),
    };
    let icon = icon_svg(layers, color);
    let alert_icon = icon_svg(layers, design::CRITICAL);
    let cat = move || status.with(|state| state.as_ref().and_then(|state| state.cats.get(index)).cloned());
    let value = move || {
        cat().map_or(0, |cat| match kind {
            StatKind::Food => cat.food,
            StatKind::Play => cat.play,
            StatKind::Energy => cat.energy,
            StatKind::Health => cat.health,
            StatKind::Love => i32::from(cat.love.unwrap_or(0)),
        })
        .clamp(0, 100)
    };
    // Same rules as the board: bar colour by level, health icon red when sick or low.
    let good = move || value() > design::GOOD_ABOVE;
    let low = move || !good() && value() > design::LOW_ABOVE;
    let critical = move || value() <= design::LOW_ABOVE;
    let health_alert = move || {
        matches!(kind, StatKind::Health) && (cat().is_some_and(|cat| cat.sick) || value() < design::HEALTH_ALERT_BELOW)
    };
    view! {
        row(class="meter") {
            {move ||zgui::elements::vector().class("stat-icon").document(if health_alert() {&alert_icon} else {&icon}).into_view()}
            text(class="meter-label") {{label}}
            box(class="meter-track") {box(class="meter-fill",class:level-good=good,class:level-low=low,class:level-critical=critical,style=Signal::derive_local(move ||Some(format!("width: {}%;",value())))) {}}
            text(class="meter-value") {{move ||format!("{}%",value())}}
        }
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(android_app: zgui::app::AndroidApp) {
    static ENTERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if ENTERED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        std::process::exit(0);
    }
    scanner::init(&android_app);
    let address_file = android_app
        .internal_data_path()
        .map(|dir| dir.join("companion-address"));
    let device_id_file = android_app
        .internal_data_path()
        .map(|dir| dir.join("companion-device-id"));
    let address = address_file
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    let device_id = device_id_file
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok());
    let token_file = android_app
        .internal_data_path()
        .map(|dir| dir.join("pair-token"));
    let token = token_file
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .filter(|token| !token.is_empty());
    let wifi_file = android_app
        .internal_data_path()
        .map(|dir| dir.join("wifi-passwords.json"));
    let ble_file = android_app
        .internal_data_path()
        .map(|dir| dir.join("ble-address"));
    let ble = ble_file
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .filter(|ble| !ble.is_empty());
    let care_file = android_app
        .internal_data_path()
        .map(|dir| dir.join("care-enabled"));
    // Downloads go in zgui-shared, the only folder zgui's file provider serves to the installer.
    let update_dir = android_app
        .internal_data_path()
        .map(|dir| dir.join("zgui-shared"));
    let portrait_dir = android_app
        .internal_data_path()
        .map(|dir| dir.join("portraits"));
    // Last good status, so the cats show at launch before the board answers.
    let status_file = android_app
        .internal_data_path()
        .map(|dir| dir.join("last-status.json"));
    let cached_status = status_file
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|json| serde_json::from_str::<Status>(&json).ok());
    let portraits = portrait_dir
        .as_deref()
        .map(load_portraits)
        .unwrap_or_default();
    let care_enabled = care_file
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .as_deref()
        == Some("on");
    app()
        .with_title("CyberCat")
        .with_application_id("dev.cybercat.companion")
        .with_stylesheet(concat!(include_str!("theme.css"), include_str!("style.css")))
        .with_context(move || {
            provide_local_context(State {
                address: RwSignal::new_local(address.clone()),
                target: RwSignal::new_local(address.clone()),
                address_file: address_file.clone(),
                device_id: RwSignal::new_local(device_id.clone()),
                device_id_file: device_id_file.clone(),
                care_enabled: RwSignal::new_local(care_enabled),
                care_file: care_file.clone(),
                link: RwSignal::new_local("Not connected".into()),
                update_dir: update_dir.clone(),
                portraits: RwSignal::new_local(portraits.clone()),
                portrait_dir: portrait_dir.clone(),
                status: RwSignal::new_local(cached_status.clone()),
                status_file: status_file.clone(),
                token: RwSignal::new_local(token.clone()),
                token_file: token_file.clone(),
                ble: RwSignal::new_local(ble.clone()),
                ble_file: ble_file.clone(),
                wifi_file: wifi_file.clone(),
                ..State::default()
            })
        })
        .run_on(
            move |handler| zgui::app::run_android(android_app, handler),
            || view! {Companion()},
        )
        .expect("CyberCat companion runs");
}

#[cfg(not(target_os = "android"))]
pub fn run() -> Result<(), zgui::Error> {
    let state = State {
        address: RwSignal::new_local(String::new()),
        status: RwSignal::new_local(None),
        link: RwSignal::new_local("Not connected".into()),
        ..State::default()
    };
    app()
        .with_title("CyberCat")
        .with_size(390.0, 760.0)
        .with_stylesheet(concat!(include_str!("theme.css"), include_str!("style.css")))
        .with_context(move || provide_local_context(state.clone()))
        .run(|| view! {Companion()})
}
