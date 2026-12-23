//! Transfer recovery image from the radio worker to the flash owner.
use crate::{
    ota::CHUNK,
    update_manifest::{MANIFEST_SIZE, Manifest},
};
use alloc::vec::Vec;
use embassy_net::tcp::TcpSocket;
use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex,
    mutex::{Mutex, MutexGuard},
    signal::Signal,
};
use embassy_time::{Duration, with_timeout};

pub struct InstallRequest {
    manifest: Manifest,
    _guard: MutexGuard<'static, CriticalSectionRawMutex, ()>,
}

pub static REQUEST: Signal<CriticalSectionRawMutex, InstallRequest> = Signal::new();
static BLOCK: Signal<CriticalSectionRawMutex, Option<Vec<u8>>> = Signal::new();
static ACK: Signal<CriticalSectionRawMutex, Result<Option<Vec<u8>>, ()>> = Signal::new();
static UPDATE_LOCK: Mutex<CriticalSectionRawMutex, ()> = Mutex::new(());
static FLASH_LOCK: Mutex<CriticalSectionRawMutex, ()> = Mutex::new(());

async fn read_exact(
    socket: &mut TcpSocket<'_>,
    buffered: &mut &[u8],
    mut data: &mut [u8],
) -> Result<(), ()> {
    let count = buffered.len().min(data.len());
    data[..count].copy_from_slice(&buffered[..count]);
    *buffered = &buffered[count..];
    data = &mut data[count..];
    while !data.is_empty() {
        let n = socket.read(data).await.map_err(|_| ())?;
        if n == 0 {
            return Err(());
        }
        data = &mut data[n..];
    }
    Ok(())
}

pub async fn receive(
    socket: &mut TcpSocket<'_>,
    mut buffered: &[u8],
    length: usize,
) -> Result<(), ()> {
    let _guard = UPDATE_LOCK.try_lock().map_err(|_| ())?;
    socket.set_timeout(Some(Duration::from_secs(30)));
    if length < 16 + MANIFEST_SIZE + 4096 {
        return Err(());
    }
    let mut token = [0; 16];
    read_exact(socket, &mut buffered, &mut token).await?;
    if !crate::companion::token_matches(&token) {
        return Err(());
    }
    let mut header = [0; MANIFEST_SIZE];
    read_exact(socket, &mut buffered, &mut header).await?;
    let key = crate::update_manifest::release_key().ok_or(())?;
    let manifest = Manifest::verify(&header, &key, crate::board::UPDATE_ID, 1).ok_or(())?;
    let remaining = manifest.length as usize;
    if remaining.checked_add(token.len() + MANIFEST_SIZE) != Some(length) {
        return Err(());
    }
    let guard = FLASH_LOCK.try_lock().map_err(|_| ())?;
    ACK.reset();
    BLOCK.reset();
    REQUEST.signal(InstallRequest {
        manifest,
        _guard: guard,
    });
    let result = transfer(socket, &mut buffered, remaining).await;
    if result.is_err() && REQUEST.try_take().is_none() {
        BLOCK.signal(None);
    }
    result
}

async fn transfer(
    socket: &mut TcpSocket<'_>,
    buffered: &mut &[u8],
    mut remaining: usize,
) -> Result<(), ()> {
    let mut bytes = with_timeout(Duration::from_secs(30), ACK.wait())
        .await
        .map_err(|_| ())??
        .ok_or(())?;
    while remaining != 0 {
        let size = remaining.min(CHUNK);
        read_exact(socket, buffered, &mut bytes[..size]).await?;
        BLOCK.signal(Some(bytes));
        remaining -= size;
        let ack = with_timeout(Duration::from_secs(30), ACK.wait())
            .await
            .map_err(|_| ())??;
        if remaining == 0 {
            return if ack.is_none() { Ok(()) } else { Err(()) };
        }
        bytes = ack.ok_or(())?;
    }
    Ok(())
}

pub async fn install(
    journal: &mut crate::save::Journal,
    request: InstallRequest,
    first: &mut [u8; CHUNK],
) {
    let InstallRequest { manifest, _guard } = request;
    // The display is paused, so its compositing strip holds the withheld image header.
    // Allocate a single transfer buffer only during OTA and pass it between cores.
    let mut bytes = Vec::new();
    if bytes.try_reserve_exact(CHUNK).is_err() {
        ACK.signal(Err(()));
        return;
    }
    bytes.resize(CHUNK, 0);
    let Ok(mut writer) = journal.recovery_writer(manifest.length, first) else {
        ACK.signal(Err(()));
        return;
    };
    let mut remaining = manifest.length as usize;
    ACK.signal(Ok(Some(bytes)));
    while remaining != 0 {
        let Ok(Some(bytes)) = with_timeout(Duration::from_secs(30), BLOCK.wait()).await else {
            ACK.reset();
            return;
        };
        let size = remaining.min(CHUNK);
        if writer.write(&bytes[..size]).is_err() {
            ACK.signal(Err(()));
            return;
        }
        remaining -= size;
        if remaining == 0 {
            drop(bytes);
            ACK.signal(
                writer
                    .finish(manifest.digest, false)
                    .map(|()| None)
                    .map_err(|_| ()),
            );
            return;
        }
        ACK.signal(Ok(Some(bytes)));
    }
}
