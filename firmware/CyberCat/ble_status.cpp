#ifdef CYBERCAT_LOCAL_STATUS
#include "ble_status.h"
#include "local_status.h"
#include "pet.h"
#include <NimBLEDevice.h>
#include <sys/time.h>

// The status JSON can reach ~2.2 KB, past the 512-byte attribute limit. The app writes a byte
// offset to the cursor, then reads up to CHUNK bytes. Offset 0 freezes a fresh snapshot.
namespace {
constexpr const char* SERVICE = "6f1c0001-5a3e-4c7b-9a51-3c1f0e7ad0c1";
constexpr const char* CHUNK_UUID = "6f1c0002-5a3e-4c7b-9a51-3c1f0e7ad0c1";
constexpr const char* CURSOR_UUID = "6f1c0003-5a3e-4c7b-9a51-3c1f0e7ad0c1";
constexpr const char* CHANGED_UUID = "6f1c0004-5a3e-4c7b-9a51-3c1f0e7ad0c1";
// The phone writes Unix seconds (u32, little-endian) on each connect; the board keeps counting
// after it leaves, drifting a little, until the phone or Wi-Fi time corrects it.
constexpr const char* TIME_UUID = "6f1c0005-5a3e-4c7b-9a51-3c1f0e7ad0c1";
// Write "minutes:token": time spent over a limit while the phone could not reach the cat.
constexpr const char* OWED_UUID = "6f1c0006-5a3e-4c7b-9a51-3c1f0e7ad0c1";
constexpr size_t CHUNK = 480;
constexpr uint32_t REBUILD_MS = 5000;

char live[STATUS_CAPACITY];
int liveLength = 0;
char frozen[STATUS_CAPACITY];
int frozenLength = 0;
uint16_t cursor = 0;
portMUX_TYPE lock = portMUX_INITIALIZER_UNLOCKED;
bool started = false;
uint32_t builtAt = 0, seenRevision = 0;
NimBLECharacteristic* changed = nullptr;

class Cursor : public NimBLECharacteristicCallbacks {
  void onWrite(NimBLECharacteristic* characteristic) override {
    const std::string value = characteristic->getValue();
    if (value.size() != 2) return;
    const uint16_t offset = uint8_t(value[0]) | uint16_t(uint8_t(value[1])) << 8;
    portENTER_CRITICAL(&lock);
    if (offset == 0) {
      memcpy(frozen, live, liveLength);
      frozenLength = liveLength;
    }
    cursor = offset;
    portEXIT_CRITICAL(&lock);
  }
};

class Clock : public NimBLECharacteristicCallbacks {
  void onWrite(NimBLECharacteristic* characteristic) override {
    const std::string value = characteristic->getValue();
    if (value.size() != 4) return;
    uint32_t seconds = 0;
    for (int i = 3; i >= 0; --i) seconds = seconds << 8 | uint8_t(value[i]);
    if (seconds < 1700000000UL || seconds > 2147483647UL) return;
    timeval stamp{time_t(seconds), 0};
    settimeofday(&stamp, nullptr);
  }
};

class Owed : public NimBLECharacteristicCallbacks {
  void onWrite(NimBLECharacteristic* characteristic) override {
    const std::string value = characteristic->getValue();
    const size_t colon = value.find(':');
    const char* token = pairingToken();
    if (colon == std::string::npos || !token[0] || value.compare(colon + 1, std::string::npos, token) != 0) return;
    addOwedMinutes(atol(value.substr(0, colon).c_str()));
  }
};

class Chunk : public NimBLECharacteristicCallbacks {
  void onRead(NimBLECharacteristic* characteristic) override {
    static uint8_t out[CHUNK];
    portENTER_CRITICAL(&lock);
    const size_t start = cursor < frozenLength ? cursor : frozenLength;
    const size_t count = frozenLength - start < CHUNK ? frozenLength - start : CHUNK;
    memcpy(out, frozen + start, count);
    portEXIT_CRITICAL(&lock);
    characteristic->setValue(out, count);
  }
};

void rebuild(const Pet& pet) {
  char* next = statusScratch;
  const int length = buildStatus(pet, next, STATUS_CAPACITY);
  if (length < 0) return;
  portENTER_CRITICAL(&lock);
  memcpy(live, next, length);
  liveLength = length;
  portEXIT_CRITICAL(&lock);
}
}  // namespace

void beginBleStatus(const Pet& pet) {
  char name[16];
  snprintf(name, sizeof(name), "CyberCat-%s", boardId() + 8);
  NimBLEDevice::init(name);
  NimBLEServer* server = NimBLEDevice::createServer();
  NimBLEService* service = server->createService(SERVICE);
  service->createCharacteristic(CHUNK_UUID, NIMBLE_PROPERTY::READ)->setCallbacks(new Chunk());
  service->createCharacteristic(CURSOR_UUID, NIMBLE_PROPERTY::WRITE)->setCallbacks(new Cursor());
  changed = service->createCharacteristic(CHANGED_UUID, NIMBLE_PROPERTY::READ | NIMBLE_PROPERTY::NOTIFY);
  service->createCharacteristic(TIME_UUID, NIMBLE_PROPERTY::WRITE)->setCallbacks(new Clock());
  service->createCharacteristic(OWED_UUID, NIMBLE_PROPERTY::WRITE)->setCallbacks(new Owed());
  pairingToken();  // load it here, not first inside a Bluetooth callback
  service->start();
  rebuild(pet);
  NimBLEAdvertising* advertising = NimBLEDevice::getAdvertising();
  NimBLEAdvertisementData data;
  data.setFlags(BLE_HS_ADV_F_DISC_GEN | BLE_HS_ADV_F_BREDR_UNSUP);
  data.setCompleteServices(NimBLEUUID(SERVICE));
  advertising->setAdvertisementData(data);
  NimBLEAdvertisementData response;
  response.setName(name);
  advertising->setScanResponseData(response);
  advertising->start();
  started = true;
  Serial.printf("[ble] advertising as %s\n", name);
}

void endBleStatus() {
  if (!started) return;
  started = false;
  NimBLEDevice::deinit(true);
}

void updateBleStatus(const Pet& pet) {
  if (!started) return;
  const uint32_t now = millis();
  const bool revised = pet.revision() != seenRevision;
  if (!revised && now - builtAt < REBUILD_MS) return;
  builtAt = now;
  rebuild(pet);
  if (revised) {
    seenRevision = pet.revision();
    changed->setValue(seenRevision);
    changed->notify();
  }
  // A dropped connection stops advertising in some NimBLE versions; keep it on.
  if (!NimBLEDevice::getAdvertising()->isAdvertising()) NimBLEDevice::getAdvertising()->start();
}

#endif
