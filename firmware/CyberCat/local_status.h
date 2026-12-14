#pragma once

#include <stddef.h>
#include <stdint.h>

class Pet;

constexpr size_t STATUS_CAPACITY = 2600;
// Scratch for building Bluetooth status. Main loop only.
extern char statusScratch[STATUS_CAPACITY];

void beginLocalStatus(const Pet& pet);
// Starts the server once Wi-Fi is up; it then serves from its own task on core 0.
void updateLocalStatus(const Pet& pet);
// Frees port 80 for the Wi-Fi setup page.
void endLocalStatus();
// Secret the app gets from the setup hotspot's /pair; it needs it for POST /limit.
const char* pairingToken();
// True while the paired phone reports an app over its limit.
bool phoneOverLimit();
// Minutes the phone spent over a limit while it could not reach the cat (Wi-Fi or Bluetooth).
void addOwedMinutes(long minutes);
// Takes the minutes collected so far, at most a day's worth.
uint32_t takeOwedMinutes();
// Reports of a good app in use since the last call.
uint32_t takeGoodAppReports();
// True once after the phone reports a good app's daily goal met.
bool takePhoneGoal();

// Board ID from the eFuse MAC, as hex.
const char* boardId();
// Status JSON shared by Wi-Fi and Bluetooth. Returns its length, or -1 if it does not fit.
int buildStatus(const Pet& pet, char* payload, size_t capacity);
