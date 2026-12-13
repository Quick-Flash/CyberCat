mod cat_looks;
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
use zgui_ui::{ButtonProps, InputProps};
use zgui_ui_tokens::ThemeProviderProps;
use zgui_image::ImageBytes;

// Payload version this app understands. Boards that send less are too old for full display.
const PAYLOAD_SCHEMA: u32 = 1;

#[derive(Clone, Serialize, Deserialize)]
struct Status {
    schema: Option<u32>,
    #[serde(rename = "deviceId")]
    device_id: Option<String>,
    /// Board's address on the home Wi-Fi; Bluetooth replies carry it so the app can switch back.
    #[serde(default)]
    ip: Option<String>,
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
    message: RwSignal<String, LocalStorage>,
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
    update_dir: Option<PathBuf>,
    /// Pairing secret from the board's QR; lets the board react to app limits.
    token: RwSignal<Option<String>, LocalStorage>,
    token_file: Option<PathBuf>,
    /// Board's Bluetooth address, found during setup.
    ble: RwSignal<Option<String>, LocalStorage>,
    ble_file: Option<PathBuf>,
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
        .timeout_global(Some(Duration::from_secs(4)))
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
        state.message.set("Connecting…".into());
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
                } else if via_ble {
                    state.message.set("Connected over Bluetooth".into());
                } else {
                    state.message.set("Connected on local Wi‑Fi".into());
                }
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
                state.message.set(format!("Can’t reach CyberCat: {error}"));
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
                ip.unwrap_or(mdns)
            }
            Err(error) => {
                state.message.set(format!("Bluetooth: {error}. Trying Wi‑Fi…"));
                mdns
            }
        };
        state.address.set(address);
        connect(state);
    });
}

#[cfg(target_os = "android")]
fn check_updates(state: State, announce: bool) {
    let message = state.message;
    let update = state.update;
    zgui::reactive::spawn_detached(async move {
        let found = blocking(move || {
            let installed = scanner::installed_version()?;
            updates::latest(installed)
        })
        .await;
        match found {
            Ok(Some(found)) => {
                message.set(format!("Update available (build {}). Tap Install update.", found.code));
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
    });
}

#[cfg(target_os = "android")]
fn install_update(state: State) {
    let Some(found) = state.update.get_untracked() else {
        state.message.set("No update to install. Check for updates first.".into());
        return;
    };
    let Some(dir) = state.update_dir.clone() else {
        state.message.set("Storage unavailable for update".into());
        return;
    };
    let message = state.message;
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
    });
}

#[component]
fn Companion() -> impl IntoView {
    let state = use_local_context::<State>().expect("app state");
    #[cfg(target_os = "android")]
    zgui::app::android::system_bar_theme(Some(false));
    // Startup update check is off until the accessibility panic below is understood.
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
        let report_state = state.clone();
        let report_timer = set_interval(Duration::from_millis(250), move || {
            if let Ok(Some(report)) = scanner::take_report() {
                match report.strip_prefix("paired:").and_then(|pair| pair.split_once('#')) {
                    Some((id, token)) => finish_pairing(report_state.clone(), id.to_owned(), token.to_owned()),
                    None => report_state.message.set(report),
                }
            }
        });
        on_cleanup_local(move || drop(report_timer));
    }
    let connect_state = state.clone();
    let message_state = state.clone();
    let visible_state = state.clone();
    let cats_state = state.clone();
    let updated_state = state.clone();
    #[cfg(target_os = "android")]
    let care_button = {
        let care_state = state.clone();
        let label_state = state.clone();
        view! { Button(on:click=move |_| {
            let enabled = !care_state.care_enabled.get_untracked();
            care_state.care_enabled.set(enabled);
            if let Some(path) = &care_state.care_file {
                let _ = std::fs::write(path, if enabled {"on"} else {"off"});
            }
            let address = care_state.target.get_untracked();
            let id = care_state.device_id.get_untracked().unwrap_or_default();
            if let Err(error) = scanner::configure_care(enabled, &address, &id) {
                care_state.message.set(error);
            }
        }) {{move ||if label_state.care_enabled.get() {"Care alerts on"} else {"Enable care alerts"}}} }
    };
    #[cfg(not(target_os = "android"))]
    let care_button = ();
    #[cfg(target_os = "android")]
    let limits_button = {
        let token = state.token;
        view! {
            column(class="setup") {
                Button(on:click=move |_| { let _ = scanner::open_limits(); }) {"App limits"}
                if move ||token.with(Option::is_none) {
                    text(class="hint") {"Set up CyberCat Wi‑Fi from this app so your cat reacts when you go over an app limit."}
                }
            }
        }
    };
    #[cfg(not(target_os = "android"))]
    let limits_button = ();
    #[cfg(target_os = "android")]
    let wifi_setup = {
        let ssid = RwSignal::new_local(String::new());
        let password = RwSignal::new_local(String::new());
        let message = state.message;
        view! {
            column(class="setup") {
                text(class="hint") {"New CyberCat? On CyberCat open Options → Set up Wi-Fi, then send it your home Wi-Fi."}
                Input(value=ssid,label="Home Wi-Fi name",placeholder="Wi-Fi name")
                Input(value=password,label="Home Wi-Fi password",placeholder="Password")
                Button(on:click=move |_| {
                    let name = ssid.get_untracked();
                    if name.trim().is_empty() {
                        message.set("Enter your home Wi-Fi name".to_owned());
                    } else if let Err(error) = scanner::setup_wifi(name.trim(), &password.get_untracked()) {
                        message.set(error);
                    }
                }) {"Set up CyberCat Wi-Fi"}
            }
        }
    };
    #[cfg(not(target_os = "android"))]
    let wifi_setup = ();
    #[cfg(target_os = "android")]
    let update_buttons = {
        let check_state = state.clone();
        let install_state = state.clone();
        view! {
            column(class="setup") {
                Button(on:click=move |_| check_updates(check_state.clone(), true)) {"Check for updates"}
                Button(on:click=move |_| install_update(install_state.clone())) {"Install update"}
            }
        }
    };
    #[cfg(not(target_os = "android"))]
    let update_buttons = ();
    view! {
        ThemeProvider {
            scroll(class="page") {
            column(class="screen") {
                text(class="title") {"CyberCat"}
                text(class="hint") {"Connect to CyberCat on your home Wi‑Fi."}
                Input(value=state.address,label="CyberCat local IP",placeholder="192.168.1.50")
                Button(on:click=move |_|connect(connect_state.clone())) {"Connect"}
                text(class="message") {{move ||message_state.message.get()}}
                {wifi_setup}
                {update_buttons}
                {care_button}
                {limits_button}
                if move ||visible_state.status.with(Option::is_some) {
                    column(class="status") {
                        for entry in move ||cats_state.status.with(|value|value.as_ref().map_or_else(Vec::new, |s|s.cats.iter().enumerate().map(|(index,cat)|(cat.id.unwrap_or(index as u32),index)).collect::<Vec<_>>())), key=|entry: &(u32,usize)|entry.0 {
                            CatCard(status=state.status,portraits=state.portraits,index=entry.1)
                        }
                        text(class="hint") {{move || {
                            let now = tick.get();
                            updated_state.last_update.get().map_or_else(String::new, |at| {
                                format!("Last received {}s ago", now.saturating_duration_since(at).as_secs())
                            })
                        }}}

                    }
                }
            }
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
    let look = move || {
        let coat = cat().and_then(|cat| cat.coat);
        cat_looks::CAT_LOOKS
            .iter()
            .find(|look| Some(look.name) == coat.as_deref())
            .unwrap_or(&cat_looks::CAT_LOOKS[0])
    };
    view! {
        column(class="cat") {
            if move ||portrait().is_some() {
                {zgui::elements::image().class("portrait-pixels").src(Signal::derive_local(move ||portrait())).alt(Some("Cat portrait".to_string())).into_view()}
            } else {
                box(class="portrait-empty") {}
            }
            text(class="name") {{move ||cat().map(|cat|cat.name).unwrap_or_default()}}
            text(class="hint") {{move ||cat().map(|cat|format!("{}{}{}",cat.stage,if cat.sleeping {" · asleep"} else {""},cat.outfit.filter(|outfit|outfit!="none").map(|outfit|format!(" · {outfit}")).unwrap_or_default())).unwrap_or_default()}}
            Meter(status=status,index=index,kind=StatKind::Food)
            Meter(status=status,index=index,kind=StatKind::Play)
            Meter(status=status,index=index,kind=StatKind::Energy)
            Meter(status=status,index=index,kind=StatKind::Health)
            Meter(status=status,index=index,kind=StatKind::Love)
            if move ||cat().is_some_and(|cat|cat.sick || cat.needs_vet) {
                text(class="alert") {{move ||if cat().is_some_and(|cat|cat.needs_vet) {"Needs vet care"} else {"Sick"}}}
            }
        }
    }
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
    let label = match kind {
        StatKind::Food => "Food",
        StatKind::Play => "Play",
        StatKind::Energy => "Energy",
        StatKind::Health => "Health",
        StatKind::Love => "Love",
    };
    let value = move || {
        status.with(|state| {
            state
                .as_ref()
                .and_then(|state| state.cats.get(index))
                .map_or(0, |cat| match kind {
                    StatKind::Food => cat.food,
                    StatKind::Play => cat.play,
                    StatKind::Energy => cat.energy,
                    StatKind::Health => cat.health,
                    StatKind::Love => i32::from(cat.love.unwrap_or(0)),
                })
                .clamp(0, 100)
        })
    };
    view! {
        row(class="meter") {
            text(class="meter-label") {{label}}
            box(class="meter-track") {box(class="meter-fill",style=Signal::derive_local(move ||Some(format!("width: {}%;",value())))) {}}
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
        .with_stylesheet(include_str!("style.css"))
        .with_context(move || {
            provide_local_context(State {
                address: RwSignal::new_local(address.clone()),
                target: RwSignal::new_local(address.clone()),
                address_file: address_file.clone(),
                device_id: RwSignal::new_local(device_id.clone()),
                device_id_file: device_id_file.clone(),
                care_enabled: RwSignal::new_local(care_enabled),
                care_file: care_file.clone(),
                message: RwSignal::new_local("Enter CyberCat’s local IP address.".into()),
                update_dir: update_dir.clone(),
                portraits: RwSignal::new_local(portraits.clone()),
                portrait_dir: portrait_dir.clone(),
                status: RwSignal::new_local(cached_status.clone()),
                status_file: status_file.clone(),
                token: RwSignal::new_local(token.clone()),
                token_file: token_file.clone(),
                ble: RwSignal::new_local(ble.clone()),
                ble_file: ble_file.clone(),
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
        message: RwSignal::new_local("Enter CyberCat’s local IP address.".into()),
        ..State::default()
    };
    app()
        .with_title("CyberCat")
        .with_size(390.0, 760.0)
        .with_stylesheet(include_str!("style.css"))
        .with_context(move || provide_local_context(state.clone()))
        .run(|| view! {Companion()})
}
