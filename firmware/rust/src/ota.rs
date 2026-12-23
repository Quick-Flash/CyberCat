//! Write only the inactive application slot. Keep its image header erased until
//! the complete image has been received and authenticated.
use esp_bootloader_esp_idf::{
    ota_updater::OtaUpdater,
    partitions::{
        AppPartitionSubType, Error, FlashStorage, PARTITION_TABLE_MAX_LEN, PartitionEntry,
        PartitionType, read_partition_table,
    },
};
use sha2::{Digest, Sha256};

const SECTOR: usize = 4096;
pub const CHUNK: usize = 1024;

pub struct ImageWriter<'a, 'd> {
    flash: &'a mut FlashStorage<'d>,
    target: PartitionEntry,
    length: u32,
    offset: u32,
    first: &'a mut [u8; CHUNK],
    hash: Sha256,
}

impl<'a, 'd> ImageWriter<'a, 'd> {
    pub fn begin(
        flash: &'a mut FlashStorage<'d>,
        slot: AppPartitionSubType,
        length: u32,
        first: &'a mut [u8; CHUNK],
    ) -> Result<Self, Error> {
        let mut table_buffer = [0; PARTITION_TABLE_MAX_LEN];
        let table = read_partition_table(flash, &mut table_buffer)?;
        let running = table.booted_partition()?.ok_or(Error::InvalidState)?;
        let target = table
            .find_partition(PartitionType::App(slot))?
            .ok_or(Error::Invalid)?;
        if !matches!(slot, AppPartitionSubType::Ota0 | AppPartitionSubType::Ota1)
            || target.offset() == running.offset()
            || length < SECTOR as u32
            || length > target.len()
        {
            return Err(Error::InvalidArgument);
        }
        let running_slot = match running.partition_type() {
            PartitionType::App(slot @ (AppPartitionSubType::Ota0 | AppPartitionSubType::Ota1)) => {
                slot
            }
            _ => return Err(Error::InvalidState),
        };
        // Fallback boots can differ from the selected slot. Select the running
        // image before touching its peer, so a power cut returns here.
        OtaUpdater::new(flash, &mut table_buffer)?
            .ota_data()?
            .set_current_app_partition(running_slot)?;
        target.as_flash_region(flash)?.erase(0, SECTOR as u32)?;
        Ok(Self {
            flash,
            target,
            length,
            offset: 0,
            first,
            hash: Sha256::new(),
        })
    }

    pub fn write(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let remaining = self.length - self.offset;
        if bytes.len() != remaining.min(CHUNK as u32) as usize || bytes.is_empty() {
            return Err(Error::InvalidArgument);
        }
        if self.offset == 0 {
            if bytes[0] != 0xe9 {
                return Err(Error::InvalidImage);
            }
            self.first.copy_from_slice(bytes);
        } else {
            let mut chunk = [0xff; CHUNK];
            chunk[..bytes.len()].copy_from_slice(bytes);
            let mut region = self.target.as_flash_region(self.flash)?;
            if self.offset.is_multiple_of(SECTOR as u32) {
                region.erase(self.offset, self.offset + SECTOR as u32)?;
            }
            region.write(self.offset, &chunk)?;
            let mut readback = [0; CHUNK];
            region.read(self.offset, &mut readback)?;
            if readback != chunk {
                return Err(Error::InvalidImage);
            }
        }
        self.hash.update(bytes);
        self.offset += bytes.len() as u32;
        Ok(())
    }

    /// Expected digest must come from an authenticated release manifest.
    pub fn finish(self, expected: [u8; 32], activate: bool) -> Result<(), Error> {
        if self.offset != self.length || self.hash.finalize()[..] != expected {
            return Err(Error::InvalidImage);
        }
        let mut region = self.target.as_flash_region(self.flash)?;
        region.write(0, self.first)?;
        let mut readback = [0; CHUNK];
        region.read(0, &mut readback)?;
        if readback != *self.first {
            return Err(Error::InvalidImage);
        }
        self.target.sha256(self.flash)?;
        if !activate {
            return Ok(());
        }
        let slot = match self.target.partition_type() {
            PartitionType::App(slot) => slot,
            _ => return Err(Error::Invalid),
        };
        let mut table_buffer = [0; PARTITION_TABLE_MAX_LEN];
        OtaUpdater::new(self.flash, &mut table_buffer)?
            .ota_data()?
            .set_current_app_partition(slot)
    }
}

#[cfg(feature = "room-e32r24p")]
pub static RECOVERY_REQUESTED: core::sync::atomic::AtomicBool =
    core::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "room-e32r24p")]
pub fn boot_recovery(flash: &mut FlashStorage<'_>) -> Result<(), Error> {
    let mut buffer = [0; PARTITION_TABLE_MAX_LEN];
    let table = read_partition_table(flash, &mut buffer)?;
    let recovery = table
        .find_partition(PartitionType::App(AppPartitionSubType::Ota1))?
        .ok_or(Error::Invalid)?;
    recovery.sha256(flash)?;
    OtaUpdater::new(flash, &mut buffer)?
        .ota_data()?
        .set_current_app_partition(AppPartitionSubType::Ota1)
}
