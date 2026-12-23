#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]
#![cfg_attr(target_arch = "xtensa", feature(core_float_math))]
// Shared modules hold more than recovery needs. The game build reports their dead code.
#![allow(dead_code)]

mod board;
mod executor;
mod gfx;
mod panel;
#[rustfmt::skip] // generated
mod fonts;
mod math;
mod ota;
mod setup_dhcp;
mod stack;
mod time;
mod update_manifest;

use embassy_executor::raw::Executor;
use embassy_net::{Ipv4Address, Ipv4Cidr, StackResources, StaticConfigV4, tcp::TcpSocket};
use embassy_time::Duration;
use esp_backtrace as _;
use esp_bootloader_esp_idf::partitions::{AppPartitionSubType, FlashStorage};
use esp_println::println;
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config, ControllerConfig, Password, Ssid, WifiController,
    ap::AccessPointConfig,
};
use static_cell::StaticCell;

esp_bootloader_esp_idf::esp_app_desc!();

static EXECUTOR: StaticCell<Executor> = StaticCell::new();
static RESOURCES: StaticCell<StackResources<3>> = StaticCell::new();

#[esp_hal::main]
fn main() -> ! {
    let p =
        esp_hal::init(esp_hal::Config::default().with_cpu_clock(esp_hal::clock::CpuClock::max()));
    esp_alloc::heap_allocator!(size: 96 * 1024);
    esp_rtos::start(esp_hal::timer::timg::TimerGroup::new(p.TIMG1).timer0);
    time::init(esp_hal::timer::timg::TimerGroup::new(p.TIMG0).timer0);
    executor::init_semaphores();
    #[allow(unused_mut)]
    let mut panel = panel::Panel::new(
        p.SPI2, p.DMA_SPI2, p.GPIO2, p.GPIO14, p.GPIO13, p.GPIO12, p.GPIO15,
    );
    #[cfg(feature = "board1")]
    panel.attach_touch(p.GPIO33, p.GPIO36);
    #[cfg(feature = "board1")]
    let backlight_pin = p.GPIO27;
    #[cfg(not(feature = "board1"))]
    let backlight_pin = p.GPIO21;
    let backlight = esp_hal::gpio::Output::new(
        backlight_pin,
        esp_hal::gpio::Level::High,
        Default::default(),
    );
    let flash = esp_hal::flash::Flash::new(p.FLASH, Default::default()).unwrap();
    executor::run(
        EXECUTOR.init(Executor::new_for_core(core::ptr::null_mut(), 0)),
        0,
        |spawner| {
            spawner.spawn(recover(p.WIFI, flash, panel, backlight).unwrap());
        },
    );
}

#[embassy_executor::task]
async fn recover(
    wifi: esp_hal::peripherals::WIFI<'static>,
    mut flash: FlashStorage<'static>,
    mut panel: panel::Panel,
    _backlight: esp_hal::gpio::Output<'static>,
) {
    panel.init().await;
    show(&mut panel, "Waiting for update", 0);
    let mut controller = WifiController::new(wifi, ControllerConfig::default()).unwrap();
    let mut name = *b"CyberCat Recovery-000000000000";
    let mut id = [0; 12];
    name[18..].copy_from_slice(board::device_id(&mut id).as_bytes());
    let ssid: Ssid = core::str::from_utf8(&name).unwrap().try_into().unwrap();
    let password: Password = "cybercat1".try_into().unwrap();
    controller
        .set_config(&Config::AccessPoint(
            AccessPointConfig::default()
                .with_ssid(ssid)
                .with_max_connections(1)
                .with_authentication(AuthenticationMethodConfig::Wpa2Personal(password)),
        ))
        .unwrap();
    let ip = Ipv4Address::new(192, 168, 4, 1);
    let (stack, mut runner) = embassy_net::new(
        esp_radio::wifi::Interface::access_point(),
        embassy_net::Config::ipv4_static(StaticConfigV4 {
            address: Ipv4Cidr::new(ip, 24),
            gateway: Some(ip),
            dns_servers: Default::default(),
        }),
        RESOURCES.init(StackResources::new()),
        u64::from(esp_hal::rng::Rng::new().random()),
    );
    println!("CyberCat Recovery ready at 192.168.4.1:8080");
    embassy_futures::join::join3(
        runner.run(),
        setup_dhcp::dhcp_server(stack),
        receive(stack, &mut flash, &mut panel),
    )
    .await;
}

async fn receive(
    stack: embassy_net::Stack<'static>,
    flash: &mut FlashStorage<'static>,
    panel: &mut panel::Panel,
) {
    let mut rx = [0; 4096];
    let mut tx = [0; 128];
    loop {
        let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
        socket.set_timeout(Some(Duration::from_secs(30)));
        if socket.accept(8080).await.is_err() {
            continue;
        }
        let result = install(&mut socket, flash, panel).await;
        let reply = if result.is_ok() {
            b"OK\n".as_slice()
        } else {
            b"ERROR\n".as_slice()
        };
        let _ = socket.write(reply).await;
        let _ = socket.flush().await;
        socket.close();
        if result.is_ok() {
            esp_hal::system::software_reset();
        }
        println!("Recovery update failed: {result:?}");
        show(panel, "Update failed - retry", 0);
    }
}

async fn read_exact(socket: &mut TcpSocket<'_>, mut bytes: &mut [u8]) -> Result<(), ()> {
    while !bytes.is_empty() {
        let count = socket.read(bytes).await.map_err(|_| ())?;
        if count == 0 {
            return Err(());
        }
        bytes = &mut bytes[count..];
    }
    Ok(())
}

async fn install(
    socket: &mut TcpSocket<'_>,
    flash: &mut FlashStorage<'static>,
    panel: &mut panel::Panel,
) -> Result<(), ()> {
    let mut header = [0; update_manifest::MANIFEST_SIZE];
    read_exact(socket, &mut header).await?;
    let key = update_manifest::release_key().ok_or(())?;
    let manifest =
        update_manifest::Manifest::verify(&header, &key, board::UPDATE_ID, 0).ok_or(())?;
    let mut first = [0; ota::CHUNK];
    let mut writer = ota::ImageWriter::begin(
        flash,
        AppPartitionSubType::Ota0,
        manifest.length,
        &mut first,
    )
    .map_err(|_| ())?;
    let mut sector = [0; ota::CHUNK];
    let mut remaining = manifest.length as usize;
    let mut last_percent = 0;
    show(panel, "Installing update", 0);
    while remaining > 0 {
        let size = remaining.min(sector.len());
        read_exact(socket, &mut sector[..size]).await?;
        writer.write(&sector[..size]).map_err(|_| ())?;
        remaining -= size;
        let percent = (manifest.length as usize - remaining) * 100 / manifest.length as usize;
        if percent != last_percent {
            last_percent = percent;
            show(panel, "Installing update", percent);
        }
    }
    writer.finish(manifest.digest, true).map_err(|_| ())
}

fn show(panel: &mut panel::Panel, message: &str, percent: usize) {
    use gfx::{Datum, Font, Gfx, Pen, Strip};
    use panel::{HEIGHT, STRIP_ROWS, WIDTH};
    for y in (0..HEIGHT).step_by(STRIP_ROWS) {
        let rows = STRIP_ROWS.min(HEIGHT - y);
        let mut strip = Strip {
            pixels: panel.pixels(),
            width: WIDTH as i32,
            top: y as i32,
        };
        let mut gfx = Gfx::new(Pen::new(WIDTH as i32, HEIGHT as i32), &mut strip);
        gfx.set_clip_rect(0, y as i32, WIDTH as i32, rows as i32);
        gfx.fill_screen(0xffdf);
        gfx.set_text_datum(Datum::MiddleCenter);
        gfx.set_text_color(0x2104);
        gfx.set_font(Font::SansBold18);
        gfx.draw_string("CyberCat", 120, 90);
        gfx.set_font(Font::Font2);
        gfx.draw_string("Recovery", 120, 120);
        gfx.draw_string(message, 120, 165);
        gfx.draw_string("Join recovery from app", 120, 190);
        gfx.fill_rect(20, 220, 200, 12, 0xc618);
        gfx.fill_rect(20, 220, (percent * 2) as i32, 12, 0x07e0);
        panel.submit(0, WIDTH, y, rows);
    }
    panel.flush();
}
