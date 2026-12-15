/*
 * CyberCat - a tiny virtual cat for the ESP32 "Cheap Yellow Display"
 * Fork of DigiCat: https://github.com/aquascape123/digicat  (MIT License)
 *
 * Boards:   ESP32-2432S024R (2.4") or ESP32-2432S028R (2.8"), pick one in config.h
 * Library:  LovyanGFX (Library Manager). No setup files to copy.
 * Arduino:  board "ESP32 Dev Module"
 *
 * First boot asks you to tap the four screen corners (touch calibration).
 * Hold your finger on the screen while the splash is shown to calibrate again.
 */
#include <Preferences.h>
#include <WiFi.h>
#include <WiFiManager.h>
#include <esp_wifi.h>
#include <atomic>
#include <sys/time.h>
#include "config.h"
#include "display.h"
#include "art.h"
#include "pet.h"
#include "ui.h"
#ifdef CYBERCAT_MQTT_STATUS
#include "mqtt_status.h"
#endif
#ifdef CYBERCAT_LOCAL_STATUS
#include "local_status.h"
#include "ble_status.h"
#endif

LGFX lcd;
Pet pet;
static void configureWiFi();
static void recalibrateTouch();
static void clearDeviceSettings();
Ui ui(lcd, pet, configureWiFi, recalibrateTouch, clearDeviceSettings);

struct SavedWiFi {
  char ssid[33];
  char password[65];
};

// Up to five networks, most recently joined first. The board joins whichever is strongest.
constexpr int WIFI_SLOTS = 5;

static int loadSavedWiFi(SavedWiFi (&list)[WIFI_SLOTS]) {
  Preferences prefs;
  int count = 0;
  if (prefs.begin("cybercat-wifi", true)) {
    if (prefs.getBytesLength("networks") % sizeof(SavedWiFi) == 0)
      count = prefs.getBytes("networks", list, sizeof(list)) / sizeof(SavedWiFi);
    // Older firmware kept one network under "station".
    if (!count && prefs.getBytesLength("station") == sizeof(SavedWiFi) &&
        prefs.getBytes("station", &list[0], sizeof(SavedWiFi)) == sizeof(SavedWiFi) && list[0].ssid[0]) count = 1;
  }
  prefs.end();
  for (int i = 0; i < count; ++i) {
    list[i].ssid[32] = '\0';
    list[i].password[64] = '\0';
  }
  return count;
}

// Joins the last network straight away, or with scan the strongest saved one in range (blocks
// a few seconds, so only when offline).
static void connectSavedWiFi(bool scan = false) {
  SavedWiFi list[WIFI_SLOTS]{};
  const int count = loadSavedWiFi(list);
  if (!count) {
    WiFi.begin();  // the ESP32's own station configuration, from before CyberCat saved networks
    return;
  }
  if (!scan || count == 1) {
    WiFi.begin(list[0].ssid, list[0].password);
    return;
  }
  const int found = WiFi.scanNetworks();
  int best = -1, bestSignal = -1000;
  for (int i = 0; i < found; ++i) {
    for (int j = 0; j < count; ++j) {
      if (WiFi.SSID(i) == list[j].ssid && WiFi.RSSI(i) > bestSignal) {
        best = j;
        bestSignal = WiFi.RSSI(i);
      }
    }
  }
  WiFi.scanDelete();
  const SavedWiFi& pick = list[best >= 0 ? best : 0];
  Serial.printf("[wifi] %d saved, %d in range, joining slot %d (%d dBm)\n", count, found, best, bestSignal);
  WiFi.begin(pick.ssid, pick.password);
}

static void saveConnectedWiFi() {
  wifi_config_t station{};
  if (esp_wifi_get_config(WIFI_IF_STA, &station) != ESP_OK || !station.sta.ssid[0]) return;
  SavedWiFi joined{};
  memcpy(joined.ssid, station.sta.ssid, sizeof(station.sta.ssid));
  memcpy(joined.password, station.sta.password, sizeof(station.sta.password));
  SavedWiFi list[WIFI_SLOTS]{};
  const int count = loadSavedWiFi(list);
  if (count && memcmp(&list[0], &joined, sizeof(joined)) == 0) return;  // already first
  SavedWiFi next[WIFI_SLOTS]{};
  int kept = 0;
  next[kept++] = joined;
  for (int i = 0; i < count && kept < WIFI_SLOTS; ++i) {
    if (strcmp(list[i].ssid, joined.ssid) != 0) next[kept++] = list[i];
  }
  Preferences prefs;
  if (prefs.begin("cybercat-wifi", false)) {
    if (prefs.putBytes("networks", next, kept * sizeof(SavedWiFi)) == kept * sizeof(SavedWiFi)) {
      prefs.remove("station");
      Serial.printf("[wifi] saved, %d known\n", kept);
    }
    prefs.end();
  }
}

static void setupWiFi(bool configure) {
  WiFi.mode(WIFI_STA);
  WiFi.setAutoReconnect(true);
  if (!configure) {
    connectSavedWiFi();
    return;
  }

  lcd.fillScreen(pal::paper);
  lcd.setFont(&fonts::Font2);
  lcd.setTextDatum(textdatum_t::middle_center);
  lcd.setTextColor(pal::ink);
  lcd.drawString("Set up in the CyberCat app", lcd.width() / 2, 96);
  lcd.drawString("or join Wi-Fi: " SETUP_WIFI_SSID, lcd.width() / 2, 130);
  lcd.drawString("Password: " SETUP_WIFI_PASSWORD, lcd.width() / 2, 156);
  lcd.drawString("Open 192.168.4.1", lcd.width() / 2, 196);
  lcd.setBrightness(BRIGHTNESS_ACTIVE);
  const int cancelY = 250;
  lcd.fillRoundRect(14, cancelY, lcd.width() - 28, 48, 8, pal::red);
  lcd.setTextColor(pal::white);
  lcd.drawString("Cancel", lcd.width() / 2, cancelY + 24);

  wifi_config_t previous{};
  const bool havePrevious = esp_wifi_get_config(WIFI_IF_STA, &previous) == ESP_OK;
  WiFi.setAutoReconnect(false);

  WiFiManager portal;
  portal.setDebugOutput(false);
  portal.setConfigPortalBlocking(false);
  portal.setSaveConnectTimeout(20);
  portal.setDisableConfigPortal(false);

  static std::atomic<uint8_t> disconnectReason{0};
  const auto disconnectEvent = WiFi.onEvent([](WiFiEvent_t, WiFiEventInfo_t info) {
    disconnectReason.store(info.wifi_sta_disconnected.reason);
  }, ARDUINO_EVENT_WIFI_STA_DISCONNECTED);
  String ssid;
  bool submitted = false;
  bool connected = false;
  bool confirmed = false;
  const char* result = "waiting";
  portal.setPreSaveConfigCallback([&] {
    disconnectReason.store(0);
    ssid = portal.server->arg("s");
    submitted = true;
    result = "waiting";
  });
  portal.setWebServerCallback([&] {
    portal.server->on("/wifi-result", HTTP_GET, [&] {
      portal.server->sendHeader("Cache-Control", "no-store");
      portal.server->send(200, "text/plain", result);
      confirmed = connected;
    });
#ifdef CYBERCAT_LOCAL_STATUS
    portal.server->on("/pair", HTTP_GET, [&portal] {
      char body[80];
      snprintf(body, sizeof(body), "{\"deviceId\":\"%s\",\"token\":\"%s\"}", boardId(), pairingToken());
      portal.server->sendHeader("Cache-Control", "no-store");
      portal.server->send(200, "application/json", body);
    });
#endif
  });

  portal.startConfigPortal(SETUP_WIFI_SSID, SETUP_WIFI_PASSWORD);
  bool released = false;
  uint32_t activityAt = millis();
  while (portal.getConfigPortalActive() && millis() - activityAt < (connected ? 8000u : 180000u)) {
    int32_t x, y;
    if (!lcd.getTouch(&x, &y)) released = true;
    else if (!connected && released && x >= 14 && x < lcd.width() - 14 && y >= cancelY && y < cancelY + 48) break;
    const bool joined = portal.process();
    if (confirmed) break;
    if (submitted) {
      submitted = false;
      connected = joined;
      activityAt = millis();
      const uint8_t reason = disconnectReason.load();
      const bool authFailed = reason == WIFI_REASON_AUTH_FAIL || reason == WIFI_REASON_AUTH_EXPIRE ||
          reason == WIFI_REASON_4WAY_HANDSHAKE_TIMEOUT || reason == WIFI_REASON_HANDSHAKE_TIMEOUT;
      result = joined ? "connected" : ssid.length() && authFailed ? "wrong-password" : "failed";
      lcd.fillRect(0, 205, lcd.width(), 43, pal::paper);
      lcd.setTextColor(joined ? pal::ink : pal::red);
      lcd.drawString(joined ? "Wi-Fi connected" :
          strcmp(result, "wrong-password") == 0 ? "Incorrect Wi-Fi password" : "Could not join Wi-Fi",
          lcd.width() / 2, 216);
      lcd.drawString(ssid, lcd.width() / 2, 236);
      if (joined) {
        saveConnectedWiFi();
      } else {
        WiFi.disconnect();
        if (havePrevious) esp_wifi_set_config(WIFI_IF_STA, &previous);
      }
    }
    delay(10);
  }
  WiFi.removeEvent(disconnectEvent);
  if (portal.getConfigPortalActive()) portal.stopConfigPortal();
  WiFi.setAutoReconnect(true);
  if (WiFi.status() != WL_CONNECTED) connectSavedWiFi();
}

static void updateNetworkClock() {
  static bool wasConnected = false;
  static uint32_t offlineSince = 0;
  const bool connected = WiFi.status() == WL_CONNECTED;
  if (connected && !wasConnected) {
    saveConnectedWiFi();
    configTzTime(ROOM_TIMEZONE, "pool.ntp.org", "time.nist.gov");
  }
  // Moved, or the network went away: look for another saved one every two minutes.
  // A failed join is not retried by the Wi-Fi driver (Bluetooth starting at the same moment can
  // cause one): try again every 10 seconds.
  static uint32_t retriedAt = 0;
  if (WiFi.status() == WL_CONNECT_FAILED && millis() - retriedAt >= 10000) {
    retriedAt = millis();
    WiFi.reconnect();
  }
  if (connected) offlineSince = 0;
  else if (!offlineSince) offlineSince = millis();
  else if (millis() - offlineSince >= 120000) {
    offlineSince = millis();
    connectSavedWiFi(true);
  }
  wasConnected = connected;
}

static void configureWiFi() {
#ifdef CYBERCAT_LOCAL_STATUS
  // Free port 80 and Bluetooth memory while the setup portal runs.
  endLocalStatus();
  endBleStatus();
#endif
  setupWiFi(true);
  if (WiFi.status() == WL_CONNECTED) configTzTime(ROOM_TIMEZONE, "pool.ntp.org", "time.nist.gov");
#ifdef CYBERCAT_LOCAL_STATUS
  beginLocalStatus(pet);
  beginBleStatus(pet);
#endif
}

// USB clock setup accepts T followed by Unix seconds and a newline.
static void updateClock() {
  static char line[12];
  static size_t length = 0;
  while (Serial.available()) {
    const char c = Serial.read();
    if (c == '\r') continue;
    if (c != '\n') {
      if (length < sizeof(line)) line[length++] = c;
      continue;
    }
    if (length == 1 && line[0] == '?') {
      ui.logIdleStatus();
#ifdef CYBERCAT_MQTT_STATUS
      logMqttStatus(pet);
#endif
    }
    if (length == 11 && line[0] == 'T') {
      line[11] = '\0';
      char* end;
      unsigned long seconds = strtoul(line + 1, &end, 10);
      if (end == line + 11 && seconds >= 1700000000 && seconds <= 2147483647) {
        timeval stamp{time_t(seconds), 0};
        settimeofday(&stamp, nullptr);
        Serial.println("[clock] set");
      }
    }
    length = 0;
  }
}

static void calibrateTouch(bool force) {
  Preferences prefs;
  prefs.begin("touch", false);
  uint16_t cal[8];
  if (!force && prefs.getBytes("cal", cal, sizeof(cal)) == sizeof(cal)) {
    lcd.setTouchCalibrate(cal);
  } else {
    lgfx::touch_point_t point;
    while (lcd.getTouchRaw(&point)) delay(10);
    lcd.fillScreen(pal::paper);
    lcd.setTextColor(pal::ink);
    lcd.setTextDatum(textdatum_t::middle_center);
    lcd.setFont(&fonts::FreeSansBold9pt7b);
    lcd.drawString("Touch calibration", lcd.width() / 2, lcd.height() / 2 - 12);
    lcd.setFont(&fonts::Font2);
    lcd.drawString("Tap each arrow tip", lcd.width() / 2, lcd.height() / 2 + 12);
    lcd.calibrateTouch(cal, pal::red, pal::paper, 15);
    prefs.putBytes("cal", cal, sizeof(cal));
    Serial.println("[touch] calibration saved");
  }
  prefs.end();
}

static void recalibrateTouch() { calibrateTouch(true); }

static void clearDeviceSettings() {
  for (const char* name : {"touch", "cybercat-wifi", "backlight", "clock"}) {
    Preferences prefs;
    if (prefs.begin(name, false)) {
      prefs.clear();
      prefs.end();
    }
  }
  WiFi.disconnect(true, true);
  ESP.restart();
}

static void splash() {
  lcd.fillScreen(pal::paper);
  CatPose pose;
  pose.eyes = CatPose::Eyes::Happy;
  pose.blush = true;
  drawCatSitting(lcd, lcd.width() / 2, 190, pose);
  lcd.setTextColor(pal::ink);
  lcd.setTextDatum(textdatum_t::middle_center);
  lcd.setFont(&fonts::FreeSansBold18pt7b);
  lcd.drawString("CyberCat", lcd.width() / 2, 230);
  lcd.setFont(&fonts::Font2);
  lcd.setTextColor(rgb(150, 140, 160));
  lcd.drawString("v" CYBERCAT_VERSION, lcd.width() / 2, 262);
}

void setup() {
  Serial.begin(115200);
  setenv("TZ", ROOM_TIMEZONE, 1);
  tzset();
  Serial.println("\nCyberCat v" CYBERCAT_VERSION);
  randomSeed(esp_random());

  lcd.init();
  lcd.setRotation(SCREEN_ROTATION);
  lcd.setBrightness(BRIGHTNESS_ACTIVE);

  splash();
  pinMode(0, INPUT_PULLUP);  // BOOT on supported ESP32 boards
  bool configureWiFi = false;
  for (uint32_t t0 = millis(); millis() - t0 < 1500;) {
    if (digitalRead(0) == LOW) configureWiFi = true;
    delay(20);
  }
  calibrateTouch(false);
  setupWiFi(configureWiFi);

  pet.begin();
  ui.begin();
#ifdef CYBERCAT_LOCAL_STATUS
  beginLocalStatus(pet);
  beginBleStatus(pet);
  Serial.printf("[heap] %u free, %u largest\n", ESP.getFreeHeap(), ESP.getMaxAllocHeap());
#endif
}

void loop() {
  updateNetworkClock();
  updateClock();
  pet.update();
#ifdef CYBERCAT_LOCAL_STATUS
  updateLocalStatus(pet);
  updateBleStatus(pet);
#endif
#ifdef CYBERCAT_MQTT_STATUS
  updateMqttStatus(pet);
#endif
  ui.update();
  pet.saveIfDue();
  delay(2);  // let the idle task breathe
}
