//! Coexistence probe. Scan for Wi-Fi beacons while BLE advertises.

use core::sync::atomic::{AtomicU32, Ordering};
#[cfg(feature = "room-e32r24p")]
use core::{
    cell::RefCell,
    mem::MaybeUninit,
    sync::atomic::{AtomicBool, AtomicU8},
};

#[cfg(feature = "room-e32r24p")]
use crate::save::{WifiCredentials, WifiNetworks};
#[cfg(feature = "room-e32r24p")]
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
#[cfg(not(feature = "room-e32r24p"))]
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, with_timeout};
use esp_hal::peripherals::{BT, WIFI};
use esp_println::println;
use esp_radio::{
    ble::controller::BleConnector,
    wifi::{
        WifiController,
        scan::{ScanConfig, ScanTypeConfig},
    },
};
#[cfg(feature = "room-e32r24p")]
pub static BLE_CONNECTED: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);
#[cfg(feature = "room-e32r24p")]
static BLE_HANDLE: AtomicU32 = AtomicU32::new(0);

#[cfg(not(feature = "room-e32r24p"))]
pub static SCANS: AtomicU32 = AtomicU32::new(0);
#[cfg(not(feature = "room-e32r24p"))]
pub static SCAN_CORES: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
#[cfg(not(feature = "room-e32r24p"))]
pub static MAX_APS: AtomicU32 = AtomicU32::new(0);
#[cfg(not(feature = "room-e32r24p"))]
pub static MIN_HEAP_FREE: AtomicU32 = AtomicU32::new(u32::MAX);

#[cfg(not(feature = "room-e32r24p"))]
pub static READY: Signal<CriticalSectionRawMutex, ()> = Signal::new();
#[cfg(feature = "room-e32r24p")]
#[esp_hal::ram(reclaimed)]
static mut NET_RESOURCES: MaybeUninit<embassy_net::StackResources<6>> = MaybeUninit::uninit();
#[cfg(feature = "room-e32r24p")]
#[esp_hal::ram(reclaimed)]
static mut AP_RESOURCES: MaybeUninit<embassy_net::StackResources<3>> = MaybeUninit::uninit();
#[cfg(feature = "room-e32r24p")]
static WIFI_CREDENTIALS: Mutex<CriticalSectionRawMutex, RefCell<WifiCredentials>> =
    Mutex::new(RefCell::new(WifiCredentials {
        ssid: [0; 32],
        ssid_len: 0,
        password: [0; 63],
        password_len: 0,
        pair_token: [0; 16],
    }));
#[cfg(feature = "room-e32r24p")]
static WIFI_NETWORKS: Mutex<CriticalSectionRawMutex, RefCell<WifiNetworks>> =
    Mutex::new(RefCell::new(WifiNetworks {
        entries: [WifiCredentials {
            ssid: [0; 32],
            ssid_len: 0,
            password: [0; 63],
            password_len: 0,
            pair_token: [0; 16],
        }; 5],
        count: 0,
    }));
#[cfg(feature = "room-e32r24p")]
static WIFI_UPDATED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "room-e32r24p")]
static WIFI_SETUP_ACTIVE: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "room-e32r24p")]
static WIFI_SETUP_REQUESTED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "room-e32r24p")]
static WIFI_CONFIRMED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "room-e32r24p")]
static WIFI_SETUP_CANCELLED: AtomicBool = AtomicBool::new(false);
#[cfg(feature = "room-e32r24p")]
static WIFI_RESULT: AtomicU8 = AtomicU8::new(0);

#[cfg(feature = "room-e32r24p")]
pub fn set_wifi_credentials(config: WifiCredentials) {
    WIFI_CREDENTIALS.lock(|saved| *saved.borrow_mut() = config);
}

#[cfg(feature = "room-e32r24p")]
pub fn set_wifi_networks(networks: WifiNetworks) {
    WIFI_NETWORKS.lock(|saved| *saved.borrow_mut() = networks);
}

#[cfg(feature = "room-e32r24p")]
pub fn submit_wifi_credentials(config: WifiCredentials) {
    set_wifi_credentials(config);
    WIFI_SETUP_ACTIVE.store(true, Ordering::Release);
    WIFI_RESULT.store(1, Ordering::Release);
    WIFI_SETUP_REQUESTED.store(true, Ordering::Release);
}

#[cfg(feature = "room-e32r24p")]
pub fn request_wifi_setup() {
    WIFI_SETUP_ACTIVE.store(true, Ordering::Release);
    WIFI_RESULT.store(0, Ordering::Release);
    WIFI_CONFIRMED.store(false, Ordering::Release);
    WIFI_SETUP_CANCELLED.store(false, Ordering::Release);
    WIFI_SETUP_REQUESTED.store(true, Ordering::Release);
}

#[cfg(feature = "room-e32r24p")]
pub fn cancel_wifi_setup() {
    WIFI_SETUP_CANCELLED.store(true, Ordering::Release);
}

#[cfg(feature = "room-e32r24p")]
pub fn wifi_setup_active() -> bool {
    WIFI_SETUP_ACTIVE.load(Ordering::Acquire)
}

#[cfg(feature = "room-e32r24p")]
pub fn wifi_result() -> u8 {
    WIFI_RESULT.load(Ordering::Acquire)
}

#[cfg(feature = "room-e32r24p")]
fn confirm_wifi_credentials() {
    WIFI_UPDATED.store(true, Ordering::Release);
}

#[cfg(feature = "room-e32r24p")]
pub fn take_wifi_update() -> Option<(WifiCredentials, WifiNetworks)> {
    WIFI_UPDATED
        .swap(false, Ordering::AcqRel)
        .then(|| (wifi_credentials(), wifi_networks()))
}

#[cfg(feature = "room-e32r24p")]
fn wifi_credentials() -> WifiCredentials {
    WIFI_CREDENTIALS.lock(|saved| *saved.borrow())
}

#[cfg(feature = "room-e32r24p")]
fn wifi_networks() -> WifiNetworks {
    WIFI_NETWORKS.lock(|saved| *saved.borrow())
}

#[cfg(feature = "room-e32r24p")]
pub fn pair_token() -> [u8; 16] {
    wifi_credentials().pair_token
}

#[embassy_executor::task]
pub async fn run(wifi: WIFI<'static>, bt: BT<'static>) {
    run_radio(wifi, bt).await;
}

async fn run_radio(wifi: WIFI<'static>, bt: BT<'static>) {
    // Radio initialization binds interrupts during the boot-pinned poll.
    println!("Radio worker on {:?}", esp_hal::system::Cpu::current());
    #[cfg(feature = "room-e32r24p")]
    let wifi_config = esp_radio::wifi::ControllerConfig::default()
        .with_static_rx_buf_num(4)
        .with_dynamic_rx_buf_num(6)
        .with_dynamic_tx_buf_num(6)
        .with_rx_queue_size(6)
        .with_tx_queue_size(6);
    #[cfg(not(feature = "room-e32r24p"))]
    let wifi_config = Default::default();
    let mut wifi = WifiController::new(wifi, wifi_config).unwrap();
    #[cfg(feature = "room-e32r24p")]
    let ble_config = esp_radio::ble::Config::default()
        .with_max_connections(1)
        .with_scan_duplicate_list_count(10);
    #[cfg(not(feature = "room-e32r24p"))]
    let ble_config = Default::default();
    let mut ble = BleConnector::new(bt, ble_config).unwrap();
    #[cfg(feature = "room-e32r24p")]
    {
        // esp-radio 1.0.0-rc.0 reserves this ESP32 exchange-memory region
        // exclusively for BR/EDR. The controller clears it during init, so
        // register it afterwards. This firmware enables only BLE and keeps
        // the connector alive until reset.
        const CLASSIC_START: usize = 0x3ffb2730;
        const CLASSIC_END: usize = 0x3ffb6388;
        // SAFETY: the linker excludes BT exchange memory from other sections,
        // and no Classic Bluetooth controller is enabled in this build.
        unsafe {
            esp_alloc::HEAP.add_region(esp_alloc::HeapRegion::new(
                CLASSIC_START as *mut u8,
                CLASSIC_END - CLASSIC_START,
                esp_alloc::MemoryCapability::Internal.into(),
            ));
        }
    }
    #[cfg(feature = "room-e32r24p")]
    println!(
        "[radio] heap after controller init: {} free",
        esp_alloc::HEAP.free()
    );

    command(&mut ble, &[0x01, 0x03, 0x0c, 0]).await; // Reset
    #[cfg(feature = "room-e32r24p")]
    {
        // Enable Disconnection Complete and the LE meta-event envelope.
        command(&mut ble, &[1, 1, 0x0c, 8, 0x10, 0, 0, 0, 0, 0, 0, 0x20]).await;
        // Report legacy LE Connection Complete, including the link handle.
        command(&mut ble, &[1, 1, 0x20, 8, 1, 0, 0, 0, 0, 0, 0, 0]).await;
    }
    // Connectable BLE status service; diagnostic non-room builds keep beacon-only mode.
    let adv_type = if cfg!(feature = "room-e32r24p") { 0 } else { 3 };
    command(
        &mut ble,
        &[
            0x01, 0x06, 0x20, 15, 160, 0, 160, 0, adv_type, 0, 0, 0, 0, 0, 0, 0, 0, 7, 0,
        ],
    )
    .await;
    #[cfg(feature = "room-e32r24p")]
    {
        let mut data = [0u8; 36];
        data[..4].copy_from_slice(&[1, 8, 0x20, 32]);
        data[4] = 21;
        data[5..8].copy_from_slice(&[2, 1, 6]);
        data[8] = 17;
        data[9] = 7;
        data[10..26].copy_from_slice(&[
            0xc1, 0xd0, 0x7a, 0x0e, 0x1f, 0x3c, 0x51, 0x9a, 0x7b, 0x4c, 0x3e, 0x5a, 1, 0, 0x1c,
            0x6f,
        ]);
        command(&mut ble, &data).await;

        let mut id = [0; 12];
        crate::companion::device_id(&mut id);
        let mut name = [0u8; 36];
        name[..4].copy_from_slice(&[1, 9, 0x20, 32]);
        name[4] = 15;
        name[5] = 14;
        name[6] = 9;
        name[7..16].copy_from_slice(b"CyberCat-");
        name[16..20].copy_from_slice(&id[8..12]);
        command(&mut ble, &name).await;
    }
    #[cfg(not(feature = "room-e32r24p"))]
    {
        let mut name = [0u8; 36];
        name[..5].copy_from_slice(&[1, 8, 0x20, 32, 14]);
        name[5..19].copy_from_slice(b"\x0d\x09CyberCat SMP");
        command(&mut ble, &name).await;
    }
    command(&mut ble, &[0x01, 0x0a, 0x20, 1, 1]).await; // Enable advertising
    println!("CyberCat BLE probe advertising");
    #[cfg(feature = "room-e32r24p")]
    println!(
        "[radio] heap after BLE advertising: {} free",
        esp_alloc::HEAP.free()
    );

    // Wi-Fi stack owns a non-Send RefCell runner, so this radio task remains on its startup core.
    #[cfg(feature = "room-e32r24p")]
    {
        let seed = u64::from(esp_hal::rng::Rng::new().random());
        // Keep networking buffers in reclaimed RAM so PRO retains stack for household loading.
        let net_resources = unsafe {
            core::ptr::addr_of_mut!(NET_RESOURCES)
                .as_mut()
                .unwrap()
                .write(embassy_net::StackResources::new())
        };
        let ap_resources = unsafe {
            core::ptr::addr_of_mut!(AP_RESOURCES)
                .as_mut()
                .unwrap()
                .write(embassy_net::StackResources::new())
        };
        let (stack, mut runner) = embassy_net::new(
            esp_radio::wifi::Interface::station(),
            embassy_net::Config::dhcpv4(Default::default()),
            net_resources,
            seed,
        );
        let ip = embassy_net::Ipv4Address::new(192, 168, 4, 1);
        let (ap_stack, mut ap_runner) = embassy_net::new(
            esp_radio::wifi::Interface::access_point(),
            embassy_net::Config::ipv4_static(embassy_net::StaticConfigV4 {
                address: embassy_net::Ipv4Cidr::new(ip, 24),
                gateway: Some(ip),
                dns_servers: Default::default(),
            }),
            ap_resources,
            seed.wrapping_add(1),
        );
        embassy_futures::join::join(
            runner.run(),
            embassy_futures::join::join(
                ap_runner.run(),
                embassy_futures::join::join(
                    embassy_futures::join::join(
                        run_wifi(&mut wifi, stack),
                        connected_events(&mut ble),
                    ),
                    embassy_futures::join::join(
                        embassy_futures::join::join3(
                            local_http::<false>(stack, ap_stack),
                            local_http::<true>(stack, ap_stack),
                            dhcp_server(ap_stack),
                        ),
                        mdns(stack),
                    ),
                ),
            ),
        )
        .await;
    }
    #[cfg(not(feature = "room-e32r24p"))]
    scan(&mut wifi).await;
}

#[cfg(feature = "room-e32r24p")]
static HTTP_STATUS: embassy_sync::mutex::Mutex<
    CriticalSectionRawMutex,
    [u8; crate::companion::STATUS_CAPACITY],
> = embassy_sync::mutex::Mutex::new([0; crate::companion::STATUS_CAPACITY]);

#[cfg(feature = "room-e32r24p")]
async fn local_http<const SECONDARY: bool>(
    station_stack: embassy_net::Stack<'static>,
    ap_stack: embassy_net::Stack<'static>,
) -> ! {
    use embassy_net::tcp::TcpSocket;
    #[esp_hal::ram(reclaimed)]
    static mut RX_STA: MaybeUninit<[u8; 1024]> = MaybeUninit::uninit();
    #[esp_hal::ram(reclaimed)]
    static mut TX_STA: MaybeUninit<[u8; 4096]> = MaybeUninit::uninit();
    #[esp_hal::ram(reclaimed)]
    static mut RX_AP: MaybeUninit<[u8; 512]> = MaybeUninit::uninit();
    #[esp_hal::ram(reclaimed)]
    static mut TX_AP: MaybeUninit<[u8; 2048]> = MaybeUninit::uninit();
    let mut request = [0u8; 1024];
    loop {
        let setup_ap = SECONDARY && wifi_setup_active();
        let stack = if setup_ap { ap_stack } else { station_stack };
        let (rx, tx): (&mut [u8], &mut [u8]) = unsafe {
            if SECONDARY {
                (
                    core::ptr::addr_of_mut!(RX_AP)
                        .as_mut()
                        .unwrap()
                        .write([0; 512]),
                    core::ptr::addr_of_mut!(TX_AP)
                        .as_mut()
                        .unwrap()
                        .write([0; 2048]),
                )
            } else {
                (
                    core::ptr::addr_of_mut!(RX_STA)
                        .as_mut()
                        .unwrap()
                        .write([0; 1024]),
                    core::ptr::addr_of_mut!(TX_STA)
                        .as_mut()
                        .unwrap()
                        .write([0; 4096]),
                )
            }
        };
        let mut socket = TcpSocket::new(stack, rx, tx);
        let accepted = if SECONDARY {
            use embassy_futures::select::{Either, select};
            match select(socket.accept(80), async {
                while wifi_setup_active() == setup_ap {
                    Timer::after_millis(50).await;
                }
            })
            .await
            {
                Either::First(result) => result,
                Either::Second(()) => continue,
            }
        } else {
            socket.accept(80).await
        };
        if let Err(error) = accepted {
            println!("[wifi] HTTP accept failed setup_ap={setup_ap}: {error:?}");
            Timer::after_millis(100).await;
            continue;
        }
        println!("[wifi] HTTP client setup_ap={setup_ap}");
        let mut length = 0usize;
        let mut body_length = 0usize;
        let mut header_end = None;
        let mut streaming_update = false;
        let mut read_failed = false;
        let read_deadline = embassy_time::Instant::now() + Duration::from_secs(5);
        while length < request.len() {
            let remaining = read_deadline.saturating_duration_since(embassy_time::Instant::now());
            if remaining == Duration::from_secs(0) {
                read_failed = true;
                break;
            }
            match with_timeout(remaining, socket.read(&mut request[length..])).await {
                Ok(Ok(0)) | Ok(Err(_)) | Err(_) => {
                    read_failed = true;
                    break;
                }
                Ok(Ok(count)) => length += count,
            }
            if header_end.is_none()
                && let Some(at) = request[..length].windows(4).position(|w| w == b"\r\n\r\n")
            {
                header_end = Some(at + 4);
                streaming_update =
                    !setup_ap && request[..at].starts_with(b"POST /recovery-update ");
                for line in request[..at].split(|&byte| byte == b'\n') {
                    if line.len() >= 15 && line[..15].eq_ignore_ascii_case(b"content-length:") {
                        body_length = core::str::from_utf8(&line[15..])
                            .unwrap_or("")
                            .trim()
                            .parse()
                            .unwrap_or(0);
                    }
                }
            }
            if header_end.is_some_and(|head| streaming_update || length - head >= body_length) {
                break;
            }
        }
        if read_failed || (length == request.len() && !streaming_update) || header_end.is_none() {
            continue;
        }
        let line_end = request[..length]
            .windows(2)
            .position(|w| w == b"\r\n")
            .unwrap_or(0);
        let first_line = core::str::from_utf8(&request[..line_end]).unwrap_or("");
        let mut confirm_setup = false;
        println!("[wifi] HTTP {first_line}");
        if streaming_update {
            let body = &request[header_end.unwrap()..length];
            let result = crate::recovery_update::receive(&mut socket, body, body_length).await;
            write_http(
                &mut socket,
                if result.is_ok() { 200 } else { 400 },
                "text/plain",
                b"",
                false,
            )
            .await;
        } else if setup_ap
            && (first_line.starts_with("GET / ") || first_line.starts_with("GET / HTTP"))
        {
            const PAGE: &[u8] = br#"<!doctype html><meta name=viewport content="width=device-width"><title>CyberCat Wi-Fi</title><h2>CyberCat Wi-Fi setup</h2><form id=f><label>Network <input name=s maxlength=32 required></label><br><label>Password <input name=p type=password maxlength=63></label><br><button>Connect</button></form><p id=r>Waiting</p><script>const f=document.querySelector('#f'),r=document.querySelector('#r');f.onsubmit=async e=>{e.preventDefault();r.textContent='Connecting...';await fetch('/wifisave',{method:'POST',body:new URLSearchParams(new FormData(f))})};setInterval(()=>fetch('/wifi-result',{cache:'no-store'}).then(x=>x.text()).then(t=>{r.textContent=t}),1000)</script>"#;
            write_http(&mut socket, 200, "text/html; charset=utf-8", PAGE, true).await;
        } else if setup_ap && first_line.starts_with("GET /pair ") {
            println!("[wifi] building pair response");
            let mut body = [0; 96];
            let mut id = [0; 12];
            let mut writer = crate::companion::Json::new(&mut body);
            use core::fmt::Write;
            let _ = write!(
                writer,
                "{{\"deviceId\":\"{}\",\"token\":\"{}\"}}",
                crate::companion::device_id(&mut id),
                core::str::from_utf8(&pair_token()).unwrap_or("")
            );
            let count = writer.finish().unwrap_or(0);
            println!("[wifi] sending pair response ({count} bytes)");
            write_http(&mut socket, 200, "application/json", &body[..count], true).await;
            println!("[wifi] pair response complete");
        } else if setup_ap && first_line.starts_with("GET /wifi-result ") {
            let start = embassy_time::Instant::now();
            while wifi_result() == 1
                && embassy_time::Instant::now() - start < Duration::from_secs(28)
            {
                Timer::after_millis(100).await;
            }
            let result: &[u8] = match wifi_result() {
                2 => b"connected",
                3 => b"wrong-password",
                4 => b"failed",
                _ => b"waiting",
            };
            write_http(&mut socket, 200, "text/plain", result, true).await;
            confirm_setup = wifi_result() == 2;
        } else if setup_ap && first_line.starts_with("POST /wifisave ") {
            let head = header_end.unwrap();
            let body = &request[head..length];
            match WifiCredentials::from_form(body, wifi_credentials()) {
                Some(config) => {
                    submit_wifi_credentials(config);
                    write_http(&mut socket, 200, "text/plain", b"OK", true).await;
                }
                None => {
                    write_http(
                        &mut socket,
                        400,
                        "text/plain",
                        b"Bad Wi-Fi credentials",
                        false,
                    )
                    .await
                }
            }
        } else if first_line.starts_with("GET /portrait/") {
            let cat = first_line
                .split_ascii_whitespace()
                .nth(1)
                .and_then(|path| path.strip_prefix("/portrait/"))
                .and_then(|value| value.parse::<u8>().ok());
            if let Some(cat) = cat.filter(|&cat| cat < crate::companion::cat_count()) {
                preview(&mut socket, cat).await;
            } else {
                write_http(&mut socket, 404, "text/plain", b"Unknown cat", false).await;
            }
        } else if first_line.starts_with("GET /status ") {
            let mut status = HTTP_STATUS.lock().await;
            let count = crate::companion::copy_status(&mut status);
            if count == 0 {
                write_http(&mut socket, 503, "application/json", b"{}", false).await;
            } else {
                write_http(&mut socket, 200, "application/json", &status[..count], true).await;
            }
        } else if first_line.starts_with("POST /recovery ") {
            let body = &request[header_end.unwrap()..length];
            let authorized = crate::companion::token_matches(body);
            write_http(
                &mut socket,
                if authorized { 202 } else { 403 },
                "text/plain",
                b"",
                false,
            )
            .await;
            if authorized {
                crate::ota::RECOVERY_REQUESTED.store(true, Ordering::Release);
            }
        } else if first_line.starts_with("POST /limit ") {
            let head = header_end.unwrap();
            let fields = &request[head..length];
            let body = core::str::from_utf8(fields).unwrap_or("");
            let mut token = "";
            let mut goal = false;
            let mut good = false;
            let mut owed = None;
            let mut over = None;
            let mut day = None;
            let mut kept = false;
            let mut offset = None;
            for field in body.split('&') {
                if let Some((key, value)) = field.split_once('=') {
                    match key {
                        "token" => token = value,
                        "goal" => goal = value == "1",
                        "good" => good = value == "1",
                        "owed" => owed = value.parse().ok(),
                        "over" => over = Some(value == "1"),
                        "day" => day = value.parse().ok(),
                        "ok" => kept = value == "1",
                        "offset" => offset = value.parse().ok(),
                        _ => {}
                    }
                }
            }
            let token_ok = crate::companion::token_matches(token.as_bytes());
            if let Some(offset) = offset.filter(|_| token_ok) {
                crate::companion::set_utc_offset(offset);
            }
            let ok = crate::companion::apply_limit(
                token_ok,
                crate::sys::millis(),
                goal,
                good,
                owed,
                over,
            ) && day.is_none_or(|day| crate::companion::report_day(token_ok, day, kept));
            write_http(
                &mut socket,
                if ok { 204 } else { 403 },
                "text/plain",
                b"",
                false,
            )
            .await;
        } else {
            write_http(&mut socket, 404, "text/plain", b"Not found", false).await;
        }
        socket.close();
        let flushed = with_timeout(Duration::from_secs(5), socket.flush()).await;
        if confirm_setup && matches!(flushed, Ok(Ok(()))) {
            WIFI_CONFIRMED.store(true, Ordering::Release);
        }
    }
}

#[cfg(feature = "room-e32r24p")]
async fn preview(socket: &mut embassy_net::tcp::TcpSocket<'_>, cat: u8) {
    let _guard = crate::companion::PREVIEW_LOCK.lock().await;
    let length = crate::companion::PREVIEW_WIDTH * crate::companion::PREVIEW_WIDTH * 2;
    if !write_http_headers(socket, 200, "application/octet-stream", length, true).await {
        return;
    }
    for top in (0..crate::companion::PREVIEW_WIDTH).step_by(crate::companion::PREVIEW_ROWS) {
        if !matches!(
            with_timeout(
                Duration::from_secs(3),
                crate::companion::render_preview(cat, top as u8),
            )
            .await,
            Ok(true)
        ) {
            return;
        }
        let mut row = crate::companion::PREVIEW_ROW.lock().await;
        for pixel in row.as_chunks_mut::<2>().0 {
            pixel.swap(0, 1);
        }
        let mut sent = 0;
        while sent < row.len() {
            let Ok(Ok(count)) =
                with_timeout(Duration::from_secs(8), socket.write(&row[sent..])).await
            else {
                return;
            };
            if count == 0 {
                return;
            }
            sent += count;
        }
    }
}

#[cfg(feature = "room-e32r24p")]
use crate::setup_dhcp::dhcp_server;

#[cfg(feature = "room-e32r24p")]
async fn write_http(
    socket: &mut embassy_net::tcp::TcpSocket<'_>,
    code: u16,
    mime: &str,
    body: &[u8],
    no_store: bool,
) {
    if !write_http_headers(socket, code, mime, body.len(), no_store).await {
        return;
    }
    let mut sent = 0;
    while sent < body.len() {
        match with_timeout(Duration::from_secs(3), socket.write(&body[sent..])).await {
            Ok(Ok(0)) | Ok(Err(_)) | Err(_) => return,
            Ok(Ok(n)) => sent += n,
        }
    }
}

#[cfg(feature = "room-e32r24p")]
async fn write_http_headers(
    socket: &mut embassy_net::tcp::TcpSocket<'_>,
    code: u16,
    mime: &str,
    content_length: usize,
    no_store: bool,
) -> bool {
    let reason = match code {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Unavailable",
    };
    let mut header = [0u8; 160];
    let mut writer = crate::companion::Json::new(&mut header);
    use core::fmt::Write;
    let _ = write!(
        writer,
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n",
        content_length
    );
    if no_store {
        let _ = writer.write_str("Cache-Control: no-store\r\n");
    }
    let _ = writer.write_str("\r\n");
    let count = writer.finish().unwrap_or(0);
    let mut sent = 0;
    while sent < count {
        match with_timeout(Duration::from_secs(3), socket.write(&header[sent..count])).await {
            Ok(Ok(0)) | Ok(Err(_)) | Err(_) => return false,
            Ok(Ok(n)) => sent += n,
        }
    }
    true
}

#[cfg(feature = "room-e32r24p")]
async fn run_wifi(wifi: &mut WifiController<'_>, stack: embassy_net::Stack<'static>) {
    use esp_radio::wifi::{
        AuthenticationMethodConfig, Config, ConnectionError, Password, Ssid, ap::AccessPointConfig,
        sta::StationConfig,
    };
    fn station(credentials: WifiCredentials) -> Option<StationConfig> {
        let ssid = core::str::from_utf8(&credentials.ssid[..credentials.ssid_len as usize]).ok()?;
        let password =
            core::str::from_utf8(&credentials.password[..credentials.password_len as usize])
                .ok()?;
        let ssid: Ssid = ssid.try_into().ok()?;
        let authentication = if password.is_empty() {
            AuthenticationMethodConfig::Open
        } else {
            AuthenticationMethodConfig::Wpa2Personal(
                <Password as TryFrom<&str>>::try_from(password).ok()?,
            )
        };
        Some(
            StationConfig::default()
                .with_ssid(ssid)
                .with_authentication(authentication),
        )
    }
    fn access_point(channel: u8) -> AccessPointConfig {
        let ssid: Ssid = "CyberCat Setup".try_into().unwrap();
        let password: Password = "cybercat1".try_into().unwrap();
        AccessPointConfig::default()
            .with_ssid(ssid)
            .with_channel(channel)
            .with_max_connections(1)
            .with_authentication(AuthenticationMethodConfig::Wpa2Personal(password))
    }
    let mut baseline = wifi_credentials();
    let mut setup_active = !baseline.is_set();
    WIFI_SETUP_ACTIVE.store(setup_active, Ordering::Release);
    let mut configured = None;
    let mut ap_channel = 1;
    let mut connected = false;
    let mut selected_network = None;
    let mut offline_since = embassy_time::Instant::now();
    let mut setup_started = embassy_time::Instant::now();
    if setup_active {
        println!("[wifi] no saved network; opening setup hotspot");
    }
    loop {
        if WIFI_SETUP_REQUESTED.swap(false, Ordering::AcqRel) {
            if !setup_active {
                configured = None;
            }
            setup_active = true;
            WIFI_SETUP_ACTIVE.store(true, Ordering::Release);
            setup_started = embassy_time::Instant::now();
        }
        if WIFI_SETUP_CANCELLED.swap(false, Ordering::AcqRel) {
            setup_active = false;
            WIFI_SETUP_ACTIVE.store(false, Ordering::Release);
            set_wifi_credentials(baseline);
            configured = None;
        }
        if setup_active {
            let confirmed = WIFI_CONFIRMED.swap(false, Ordering::AcqRel);
            if confirmed
                || embassy_time::Instant::now() - setup_started
                    >= Duration::from_secs(if wifi_result() == 2 { 8 } else { 180 })
            {
                setup_active = false;
                WIFI_SETUP_ACTIVE.store(false, Ordering::Release);
                set_wifi_credentials(baseline);
                configured = None;
            }
        }
        let submitted = wifi_credentials();
        if !setup_active
            && !connected
            && submitted == baseline
            && embassy_time::Instant::now() - offline_since >= Duration::from_secs(120)
        {
            offline_since = embassy_time::Instant::now();
            let options =
                ScanConfig::default()
                    .with_max(20)
                    .with_scan_type(ScanTypeConfig::Passive(
                        esp_hal::time::Duration::from_millis(110),
                    ));
            if let Ok(Ok(aps)) =
                with_timeout(Duration::from_secs(8), wifi.scan_async(&options)).await
            {
                let networks = wifi_networks();
                if networks.count > 0 {
                    selected_network = Some(networks.strongest(aps.iter().filter_map(|ap| {
                        let name = ap.ssid.as_bytes();
                        if name.len() > 32 {
                            return None;
                        }
                        let mut ssid = [0; 32];
                        ssid[..name.len()].copy_from_slice(name);
                        Some((ssid, name.len() as u8, ap.signal_strength))
                    })));
                    configured = None;
                }
            }
        }
        let mut credentials = if setup_active || submitted != baseline {
            submitted
        } else {
            selected_network
                .filter(|&index| index < wifi_networks().count as usize)
                .map(|index| wifi_networks().entries[index])
                .unwrap_or(submitted)
        };
        credentials.pair_token = submitted.pair_token;
        if configured != Some((credentials, setup_active)) {
            if connected {
                if let Ok((channel, _)) = wifi.channel() {
                    ap_channel = channel;
                }
                let _ = wifi.disconnect_async().await;
                connected = false;
                crate::companion::clear_ip_address();
            }
            if let Some(station) = station(credentials) {
                let config = if setup_active {
                    Config::AccessPointStation(station, access_point(ap_channel))
                } else {
                    Config::Station(station)
                };
                if wifi.set_config(&config).is_err() {
                    println!("[wifi] station/AP config failed");
                    Timer::after_secs(10).await;
                    continue;
                }
                configured = Some((credentials, setup_active));
            } else if setup_active {
                let station = StationConfig::default();
                let config = Config::AccessPointStation(station, access_point(ap_channel));
                if wifi.set_config(&config).is_err() {
                    println!("[wifi] setup AP failed to start");
                    Timer::after_secs(10).await;
                    continue;
                }
                configured = Some((credentials, setup_active));
            } else {
                let config = Config::Station(StationConfig::default());
                if wifi.set_config(&config).is_err() {
                    println!("[wifi] station mode failed to start");
                    Timer::after_secs(10).await;
                    continue;
                }
                configured = Some((credentials, setup_active));
            }
        }
        if setup_active && !connected && wifi_result() != 1 {
            if let Ok(Ok(event)) = with_timeout(
                Duration::from_millis(500),
                wifi.wait_for_access_point_connected_event_async(),
            )
            .await
            {
                println!("[wifi] setup client event: {event:?}");
            }
            continue;
        }
        if !credentials.is_set() || connected {
            if connected {
                if with_timeout(Duration::from_millis(250), wifi.wait_for_disconnect_async())
                    .await
                    .is_ok()
                {
                    connected = false;
                    offline_since = embassy_time::Instant::now();
                    crate::companion::clear_ip_address();
                    println!("[wifi] disconnected; retrying");
                }
            } else {
                Timer::after_secs(1).await;
            }
            continue;
        }
        match wifi.connect_async().await {
            Ok(info) => {
                println!("[wifi] heap after join: {} free", esp_alloc::HEAP.free());
                println!(
                    "[wifi] connected to {}",
                    core::str::from_utf8(info.ssid.as_bytes()).unwrap_or("network")
                );
                if with_timeout(Duration::from_secs(20), stack.wait_config_up())
                    .await
                    .is_err()
                {
                    let _ = wifi.disconnect_async().await;
                    WIFI_RESULT.store(4, Ordering::Release);
                    if setup_active {
                        set_wifi_credentials(baseline);
                        configured = None;
                    }
                    Timer::after_secs(1).await;
                    continue;
                }
                if let Some(config) = stack.config_v4() {
                    crate::companion::set_ip_address(config.address.address().octets());
                }
                if setup_active && wifi_result() == 1 {
                    setup_started = embassy_time::Instant::now();
                    WIFI_RESULT.store(2, Ordering::Release);
                }
                let mut networks = wifi_networks();
                let previous_networks = networks;
                networks.remember(credentials);
                set_wifi_networks(networks);
                set_wifi_credentials(credentials);
                if credentials != baseline || networks != previous_networks {
                    confirm_wifi_credentials();
                }
                baseline = credentials;
                selected_network = None;
                connected = true;
                let _ = with_timeout(Duration::from_secs(6), sync_network_clock(stack)).await;
            }
            Err(error) => {
                println!("[wifi] connect failed: {error:?}");
                let networks = wifi_networks();
                if let Some(index) = selected_network
                    && networks.count > 1
                {
                    selected_network = Some((index + 1) % networks.count as usize);
                }
                let result = match error {
                    ConnectionError::Failed(info)
                        if matches!(
                            info.reason,
                            esp_radio::wifi::DisconnectReason::AuthenticationExpired
                                | esp_radio::wifi::DisconnectReason::FourWayHandshakeTimeout
                                | esp_radio::wifi::DisconnectReason::HandshakeTimeout
                                | esp_radio::wifi::DisconnectReason::AuthenticationFailed
                        ) =>
                    {
                        3
                    }
                    _ => 4,
                };
                WIFI_RESULT.store(result, Ordering::Release);
                if setup_active && submitted != baseline {
                    set_wifi_credentials(baseline);
                    configured = None;
                }
            }
        }
        Timer::after_secs(if connected { 1 } else { 10 }).await;
    }
}

#[cfg(feature = "room-e32r24p")]
async fn mdns(stack: embassy_net::Stack<'static>) {
    use embassy_net::{
        IpEndpoint, Ipv4Address,
        udp::{PacketMetadata, UdpSocket},
    };
    let group = Ipv4Address::new(224, 0, 0, 251);
    let multicast = IpEndpoint::new(group.into(), 5353);
    let mut rx_meta = [PacketMetadata::EMPTY; 1];
    let mut tx_meta = [PacketMetadata::EMPTY; 1];
    let mut rx = [0; 512];
    let mut tx = [0; 512];
    let mut socket = UdpSocket::new(stack, &mut rx_meta, &mut rx, &mut tx_meta, &mut tx);
    socket.bind(5353).unwrap();
    socket.set_hop_limit(Some(255));
    let mut id = [0; 12];
    crate::companion::device_id(&mut id);
    let mut host = *b"\x15cybercat-000000000000\x05local\x00";
    host[10..22].copy_from_slice(&id);
    let mut instance = *b"\x15cybercat-000000000000\x05_http\x04_tcp\x05local\x00";
    instance[10..22].copy_from_slice(&id);
    const SERVICE: &[u8] = b"\x05_http\x04_tcp\x05local\x00";
    const SERVICES: &[u8] = b"\x09_services\x07_dns-sd\x04_udp\x05local\x00";
    let mut query = [0; 512];
    let mut response = [0; 512];
    loop {
        stack.wait_config_up().await;
        if stack.join_multicast_group(group).is_err() {
            Timer::after_secs(1).await;
            continue;
        }
        let Ok(Ok((len, source))) =
            with_timeout(Duration::from_secs(1), socket.recv_from(&mut query)).await
        else {
            continue;
        };
        let Some(config) = stack.config_v4() else {
            continue;
        };
        if len < 12 || query[2] & 0x80 != 0 {
            continue;
        }
        let mut pos = 12;
        for _ in 0..u16::from_be_bytes([query[4], query[5]]) {
            let start = pos;
            while pos < len && query[pos] != 0 && query[pos] <= 63 {
                pos += usize::from(query[pos]) + 1;
            }
            if pos + 5 > len || query[pos] != 0 {
                break;
            }
            pos += 1;
            let name = &query[start..pos];
            let typ = u16::from_be_bytes([query[pos], query[pos + 1]]);
            let class = u16::from_be_bytes([query[pos + 2], query[pos + 3]]);
            pos += 4;
            if class & 0x7fff != 1 {
                continue;
            }
            let ip = config.address.address().octets();
            let mut srv = [0; 35];
            srv[4..6].copy_from_slice(&80u16.to_be_bytes());
            srv[6..6 + host.len()].copy_from_slice(&host);
            let records: [(&[u8], u16, &[u8]); 5] = [
                (&host, 1, &ip),
                (SERVICE, 12, &instance),
                (&instance, 33, &srv[..6 + host.len()]),
                (&instance, 16, &[0]),
                (SERVICES, 12, SERVICE),
            ];
            response[..12].fill(0);
            response[2] = 0x84;
            let mut size = 12;
            let mut answers = 0u8;
            for (owner, kind, data) in records {
                if !name.eq_ignore_ascii_case(owner) || (typ != kind && typ != 255) {
                    continue;
                }
                response[size..size + owner.len()].copy_from_slice(owner);
                size += owner.len();
                response[size..size + 2].copy_from_slice(&kind.to_be_bytes());
                response[size + 2..size + 4]
                    .copy_from_slice(&(if kind == 12 { 1u16 } else { 0x8001 }).to_be_bytes());
                response[size + 4..size + 8].copy_from_slice(&120u32.to_be_bytes());
                response[size + 8..size + 10].copy_from_slice(&(data.len() as u16).to_be_bytes());
                size += 10;
                response[size..size + data.len()].copy_from_slice(data);
                size += data.len();
                answers += 1;
            }
            if answers == 0 {
                continue;
            }
            response[7] = answers;
            let endpoint = if source.endpoint.port != 5353 || class & 0x8000 != 0 {
                response[..2].copy_from_slice(&query[..2]);
                source.endpoint
            } else {
                multicast
            };
            let _ = socket.send_to(&response[..size], endpoint).await;
        }
    }
}

#[cfg(feature = "room-e32r24p")]
async fn sync_network_clock(stack: embassy_net::Stack<'static>) {
    use embassy_net::{
        dns::DnsQueryType,
        udp::{PacketMetadata, UdpSocket},
    };
    let mut address = None;
    for server in ["pool.ntp.org", "time.nist.gov"] {
        if let Ok(addresses) = stack.dns_query(server, DnsQueryType::A).await
            && let Some(embassy_net::IpAddress::Ipv4(ip)) = addresses.first().copied()
        {
            address = Some(ip);
            break;
        }
    }
    let Some(address) = address else {
        return;
    };
    let mut rx_meta = [PacketMetadata::EMPTY; 1];
    let mut tx_meta = [PacketMetadata::EMPTY; 1];
    let mut rx = [0; 128];
    let mut tx = [0; 128];
    let mut socket = UdpSocket::new(stack, &mut rx_meta, &mut rx, &mut tx_meta, &mut tx);
    if socket.bind(0).is_err() {
        return;
    }
    let mut request = [0; 48];
    request[0] = 0x23;
    let endpoint = embassy_net::IpEndpoint::new(embassy_net::IpAddress::Ipv4(address), 123);
    if socket.send_to(&request, endpoint).await.is_err() {
        return;
    }
    let mut response = [0; 128];
    let Ok((len, _)) = socket.recv_from(&mut response).await else {
        return;
    };
    if len < 48 {
        return;
    }
    let seconds = u32::from_be_bytes(response[40..44].try_into().unwrap());
    let Some(unix) = seconds.checked_sub(2_208_988_800) else {
        return;
    };
    if !(1_700_000_000..=2_147_483_647).contains(&unix) {
        return;
    }
    crate::sys::set_clock(unix, embassy_time::Instant::now().as_secs());
    println!("[clock] SNTP synchronized");
}

#[cfg(not(feature = "room-e32r24p"))]
async fn scan(wifi: &mut WifiController<'_>) {
    let options = ScanConfig::default()
        .with_max(8)
        .with_scan_type(ScanTypeConfig::Passive(
            esp_hal::time::Duration::from_millis(110),
        ));
    loop {
        let aps = with_timeout(Duration::from_secs(5), wifi.scan_async(&options))
            .await
            .expect("Wi-Fi scan timeout")
            .expect("Wi-Fi scan failed");
        MAX_APS.fetch_max(aps.len() as u32, Ordering::Relaxed);
        MIN_HEAP_FREE.fetch_min(esp_alloc::HEAP.free() as u32, Ordering::Relaxed);
        let core = usize::from(esp_hal::system::Cpu::current() == esp_hal::system::Cpu::AppCpu);
        SCAN_CORES[core].fetch_add(1, Ordering::Relaxed);
        if SCANS.fetch_add(1, Ordering::Relaxed) == 0 {
            READY.signal(());
        }
        Timer::after_millis(100).await;
    }
}

async fn command(ble: &mut BleConnector<'_>, bytes: &[u8]) {
    assert_eq!(ble.write(bytes).unwrap(), bytes.len());
    let mut event = [0u8; 260];
    for _ in 0..1000 {
        let len = ble.next(&mut event).unwrap();
        if len >= 7 && event[..2] == [4, 0x0e] && event[4..6] == bytes[1..3] {
            assert_eq!(event[6], 0, "BLE HCI opcode {:?}", &bytes[1..3]);
            return;
        }
        Timer::after_millis(1).await;
    }
    panic!("BLE HCI command timed out");
}

#[cfg(feature = "room-e32r24p")]
async fn connected_events(ble: &mut BleConnector<'_>) {
    let mut event = [0u8; 520];
    loop {
        let len = ble.next(&mut event).unwrap();
        match &event[..len] {
            [4, 0x3e, _, 0x01 | 0x0a, 0, ..] => {
                if len >= 7 {
                    BLE_HANDLE.store(
                        u32::from(u16::from_le_bytes([event[5], event[6]])),
                        Ordering::Release,
                    );
                }
                crate::ble_gatt::reset_connection();
                BLE_CONNECTED.store(true, Ordering::Relaxed);
                println!("Companion BLE link connected");
            }
            [4, 0x05, _, 0, ..] => {
                crate::ble_gatt::reset_connection();
                BLE_CONNECTED.store(false, Ordering::Relaxed);
                BLE_HANDLE.store(0, Ordering::Release);
                command(ble, &[1, 0x0a, 0x20, 1, 1]).await;
            }
            _ => {}
        }
        if len >= 9 && event[0] == 2 && event[7..9] == [4, 0] {
            let mut response = [0u8; 512];
            let size = crate::ble_gatt::process(&event[9..len], &mut response, crate::sys::time());
            if size != 0 {
                let data_len = size + 4;
                let mut packet = [0u8; 9 + 512];
                packet[0] = 2;
                packet[1] = event[1];
                packet[2] = (event[2] & 0x0f) | 0x20;
                packet[3..5].copy_from_slice(&(data_len as u16).to_le_bytes());
                packet[5..7].copy_from_slice(&(size as u16).to_le_bytes());
                packet[7..9].copy_from_slice(&4u16.to_le_bytes());
                packet[9..9 + size].copy_from_slice(&response[..size]);
                ble.write(&packet[..9 + size]).unwrap();
            }
        }
        let handle = BLE_HANDLE.load(Ordering::Acquire);
        if BLE_CONNECTED.load(Ordering::Acquire) {
            let mut notification = [0u8; 512];
            let size = crate::ble_gatt::notification(&mut notification);
            if size != 0 {
                let mut packet = [0u8; 9 + 512];
                packet[0] = 2;
                packet[1] = handle as u8;
                packet[2] = ((handle >> 8) as u8 & 0x0f) | 0x20;
                packet[3..5].copy_from_slice(&((size + 4) as u16).to_le_bytes());
                packet[5..7].copy_from_slice(&(size as u16).to_le_bytes());
                packet[7..9].copy_from_slice(&4u16.to_le_bytes());
                packet[9..9 + size].copy_from_slice(&notification[..size]);
                ble.write(&packet[..9 + size]).unwrap();
            }
        }
        Timer::after_millis(4).await;
    }
}
