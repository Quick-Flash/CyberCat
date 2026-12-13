#pragma once

#include <stddef.h>

class Pet;

constexpr size_t STATUS_CAPACITY = 2600;

void beginLocalStatus(const Pet& pet);
void updateLocalStatus(const Pet& pet);
// Secret shown in the pairing QR; the app needs it for POST /limit.
const char* pairingToken();
// True while the paired phone reports an app over its limit.
bool phoneOverLimit();

// Board ID from the eFuse MAC, as hex.
const char* boardId();
// Status JSON shared by Wi-Fi and Bluetooth. Returns its length, or -1 if it does not fit.
int buildStatus(const Pet& pet, char* payload, size_t capacity);
