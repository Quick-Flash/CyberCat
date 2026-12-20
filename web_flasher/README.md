# CyberCat USB installer

Open index.html from a hosted HTTPS site in Chrome or Edge. Choose board and panel type, then install latest combined Rust firmware from GitHub Releases. Combined image includes bootloader, partition table, game and recovery. Future firmware updates use companion app.

For local builds, serve combined image and an ESP Web Tools manifest from localhost, or use `espflash write-bin 0x0 install-board3.bin` with correct board and port. Back up existing flash before initial installation.
