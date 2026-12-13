#pragma once

class Pet;

void beginLocalStatus(const Pet& pet);
void updateLocalStatus(const Pet& pet);
// Secret shown in the pairing QR; the app needs it for POST /limit.
const char* pairingToken();
// True while the paired phone reports an app over its limit.
bool phoneOverLimit();
