#pragma once

class Pet;

// Read-only status over Bluetooth LE, so the app works without shared Wi-Fi.
void beginBleStatus(const Pet& pet);
void updateBleStatus(const Pet& pet);
// Frees Bluetooth's memory; the board restarts before using it again.
void endBleStatus();
