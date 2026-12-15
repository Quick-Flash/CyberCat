#ifdef CYBERCAT_LOCAL_STATUS
#include "local_status.h"
#include "pet.h"
#include "art.h"
#include "ui.h"
#include <WebServer.h>
#include <WiFi.h>
#include <ESPmDNS.h>
#include <Preferences.h>
#include <esp_system.h>

char statusScratch[STATUS_CAPACITY];

namespace {
WebServer server(80);
bool started = false;
// The server runs in its own task, so a slow phone never holds up the game. The lock keeps
// endLocalStatus from stopping the server mid-request.
SemaphoreHandle_t serverLock;
// The server's own status buffer; statusScratch belongs to the main loop (Bluetooth).
char httpScratch[STATUS_CAPACITY];
const Pet* currentPet = nullptr;
volatile uint32_t overUntil = 0;  // written by the server task
volatile bool goalPending = false;
// Written by the server task and Bluetooth, taken by the main loop.
uint32_t owedMinutes = 0;
uint32_t goodReports = 0;
constexpr uint32_t OWED_MAX_MINUTES = 24 * 60;
constexpr uint32_t OVER_HOLD_MS = 120000;  // the phone refreshes every 15 s while over

void limit() {
  const char* token = pairingToken();
  if (!token[0] || server.arg("token") != token) {
    server.send(403, "text/plain", "Wrong pairing token");
    return;
  }
  // goal=1: a good app reached its daily goal (sent once a day). good=1: a good app is open
  // (sent every 15 s). owed=N: minutes spent over a
  // limit while the phone could not reach the cat. Otherwise over=0|1.
  if (server.arg("goal") == "1") goalPending = true;
  else if (server.arg("good") == "1") __atomic_add_fetch(&goodReports, uint32_t(1), __ATOMIC_SEQ_CST);
  else if (server.hasArg("owed")) addOwedMinutes(server.arg("owed").toInt());
  else overUntil = server.arg("over") == "1" ? millis() + OVER_HOLD_MS : 0;
  server.send(204);
}

void status(const Pet& pet) {
  char* payload = httpScratch;
  const int length = buildStatus(pet, payload, STATUS_CAPACITY);
  if (length < 0) {
    server.send(500, "application/json", "{\"error\":\"status too large\"}");
    return;
  }
  server.sendHeader("Cache-Control", "no-store");
  server.send(200, "application/json", payload);
}

void portrait(const Pet& pet) {
  const String path = server.uri();
  const int cat = path.substring(10).toInt();
  if (!path.startsWith("/portrait/") || cat < 0 || cat >= pet.count()) {
    server.send(404, "text/plain", "Unknown cat");
    return;
  }
  // 24-row strips (4.6 KB): small enough beside Bluetooth and Wi-Fi; each strip redraws the cat,
  // and the main loop waits meanwhile, so fewer strips mean a shorter stall on screen.
  constexpr int width = 96, height = 96, strip = 24;
  LGFX_Sprite sprite;
  sprite.setColorDepth(16);
  if (!sprite.createSprite(width, strip)) {
    char why[64];
    snprintf(why, sizeof(why), "Portrait unavailable: %u free, %u largest", ESP.getFreeHeap(), ESP.getMaxAllocHeap());
    server.send(503, "text/plain", why);
    return;
  }
  server.setContentLength(width * height * 2);
  server.sendHeader("Cache-Control", "no-store");
  server.send(200, "application/octet-stream", "");
  WiFiClient client = server.client();
  for (int top = 0; top < height; top += strip) {
    sprite.fillSprite(pal::paper);
    renderCatPortrait(sprite, pet, cat, top);
    // The sprite holds RGB565 high byte first; the app reads low byte first. Swap in place, then
    // send it a full TCP segment at a time: 192-byte writes crawl, whole strips choke the socket.
    uint8_t* bytes = static_cast<uint8_t*>(sprite.getBuffer());
    const size_t length = width * strip * 2;
    for (size_t i = 0; i < length; i += 2) std::swap(bytes[i], bytes[i + 1]);
    size_t sent = 0;
    for (uint32_t start = millis(); sent < length && millis() - start < 3000;) {
      const size_t wrote = client.write(bytes + sent, min(length - sent, size_t(1436)));  // one TCP segment
      if (!client.connected()) return;
      if (wrote) sent += wrote;
      else delay(1);
    }
    if (sent < length) return;
  }
}
}  // namespace

void beginLocalStatus(const Pet& pet) {
  if (WiFi.status() != WL_CONNECTED) return;
  const String hostname = String("cybercat-") + boardId();
  if (MDNS.begin(hostname)) MDNS.addService("http", "tcp", 80);
  currentPet = &pet;
  if (!serverLock) {
    server.on("/status", HTTP_GET, [] { status(*currentPet); });
    server.on("/limit", HTTP_POST, limit);
    server.onNotFound([] { portrait(*currentPet); });
    serverLock = xSemaphoreCreateMutex();
    xTaskCreatePinnedToCore([](void*) {
      for (;;) {
        xSemaphoreTake(serverLock, portMAX_DELAY);
        if (started) server.handleClient();
        xSemaphoreGive(serverLock);
        delay(2);
      }
    }, "http", 6144, nullptr, 1, nullptr, 0);
  }
  xSemaphoreTake(serverLock, portMAX_DELAY);
  server.begin();
  started = true;
  xSemaphoreGive(serverLock);
  Serial.printf("[local-status] http://%s/status\n", WiFi.localIP().toString().c_str());
}

const char* boardId() {
  static char id[13] = "";
  if (!id[0]) snprintf(id, sizeof(id), "%012llx", static_cast<unsigned long long>(ESP.getEfuseMac()));
  return id;
}

int buildStatus(const Pet& pet, char* payload, size_t capacity) {
  const String ip = WiFi.status() == WL_CONNECTED ? WiFi.localIP().toString() : String();
  int length = snprintf(payload, capacity, "{\"schema\":1,\"deviceId\":\"%s\",\"ip\":\"%s\",\"timestamp\":%lu,\"selected\":%u,\"agitated\":%s,\"cats\":[",
                        boardId(), ip.c_str(), static_cast<unsigned long>(time(nullptr)), unsigned(pet.selected()),
                        phoneOverLimit() ? "true" : "false");
  if (length < 0 || size_t(length) >= capacity) return -1;
  constexpr const char* stages[] = {"kitten", "young", "adult"};
  constexpr const char* coats[] = {"ginger", "lilac", "gray", "cream", "tuxedo", "calico", "seal-point", "black", "snow", "chocolate", "silver", "blue"};
  constexpr const char* bodies[] = {"classic", "slim", "stocky", "fluffy"};
  constexpr const char* ears[] = {"pointed", "tall", "round", "folded"};
  constexpr const char* bellies[] = {"natural", "solid", "bib", "spotted", "round"};
  constexpr const char* outfits[] = {"none", "bandana", "bow", "scarf", "bell", "vest", "cap"};
  for (uint8_t cat = 0; cat < pet.count(); ++cat) {
    const auto& stats = pet.stats(cat);
    const int written = snprintf(payload + length, capacity - length,
        "%s{\"id\":%lu,\"name\":\"%s\",\"stage\":\"%s\",\"coat\":\"%s\",\"body\":\"%s\",\"ears\":\"%s\",\"belly\":\"%s\",\"outfit\":\"%s\",\"food\":%d,\"play\":%d,\"energy\":%d,\"health\":%d,"
        "\"love\":%u,\"sleeping\":%s,\"sick\":%s,\"needsVet\":%s}",
        cat ? "," : "", static_cast<unsigned long>(pet.catId(cat)), pet.name(cat), stages[static_cast<int>(pet.stage(cat))],
        coats[static_cast<int>(pet.coat(cat))], bodies[static_cast<int>(pet.features(cat).body)],
        ears[static_cast<int>(pet.features(cat).ears)], bellies[static_cast<int>(pet.features(cat).belly)],
        outfits[static_cast<int>(pet.outfit(cat))], stats.food / 10,
        stats.fun / 10, stats.energy / 10, stats.health / 10, unsigned(pet.affection(cat)),
        pet.sleeping(cat) ? "true" : "false", pet.sick(cat) ? "true" : "false",
        pet.needsVet(cat) ? "true" : "false");
    if (written < 0 || size_t(written) >= capacity - length) return -1;
    length += written;
  }
  if (size_t(length) + 2 >= capacity) return -1;
  payload[length++] = ']';
  payload[length++] = '}';
  payload[length] = '\0';
  return length;
}

const char* pairingToken() {
  static char token[17] = "";
  if (token[0]) return token;
  Preferences prefs;
  if (!prefs.begin("cybercat-pair", false)) return token;
  const String saved = prefs.getString("token", "");
  if (saved.length() == 16) {
    strlcpy(token, saved.c_str(), sizeof(token));
  } else {
    snprintf(token, sizeof(token), "%08lx%08lx", static_cast<unsigned long>(esp_random()),
             static_cast<unsigned long>(esp_random()));
    prefs.putString("token", token);
  }
  prefs.end();
  return token;
}

bool phoneOverLimit() { return overUntil && int32_t(overUntil - millis()) > 0; }

void addOwedMinutes(long minutes) {
  if (minutes > 0) __atomic_add_fetch(&owedMinutes, uint32_t(min(minutes, long(OWED_MAX_MINUTES))), __ATOMIC_SEQ_CST);
}

uint32_t takeOwedMinutes() {
  return min(__atomic_exchange_n(&owedMinutes, uint32_t(0), __ATOMIC_SEQ_CST), OWED_MAX_MINUTES);
}

uint32_t takeGoodAppReports() {
  return __atomic_exchange_n(&goodReports, uint32_t(0), __ATOMIC_SEQ_CST);
}

bool takePhoneGoal() {
  const bool pending = goalPending;
  goalPending = false;
  return pending;
}

void endLocalStatus() {
  if (!started) return;
  xSemaphoreTake(serverLock, portMAX_DELAY);
  server.stop();
  MDNS.end();
  started = false;
  xSemaphoreGive(serverLock);
}

void updateLocalStatus(const Pet& pet) {
  if (!started && WiFi.status() == WL_CONNECTED) {
    beginLocalStatus(pet);
  }
}
#endif
