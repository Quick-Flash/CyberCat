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

static void connectSavedWiFi() {
  Preferences prefs;
  SavedWiFi saved{};
  if (prefs.begin("cybercat-wifi", true) &&
      prefs.getBytesLength("station") == sizeof(saved) &&
      prefs.getBytes("station", &saved, sizeof(saved)) == sizeof(saved) && saved.ssid[0]) {
    saved.ssid[32] = '\0';
    saved.password[64] = '\0';
    prefs.end();
    WiFi.begin(saved.ssid, saved.password);
    return;
  }
  prefs.end();
  WiFi.begin();  // use the ESP32's existing station configuration on upgrade
}

static void saveConnectedWiFi() {
  wifi_config_t station{};
  if (esp_wifi_get_config(WIFI_IF_STA, &station) != ESP_OK || !station.sta.ssid[0]) return;
  SavedWiFi saved{};
  memcpy(saved.ssid, station.sta.ssid, sizeof(station.sta.ssid));
  memcpy(saved.password, station.sta.password, sizeof(station.sta.password));
  Preferences prefs;
  if (prefs.begin("cybercat-wifi", false)) {
    SavedWiFi previous{};
    const bool unchanged = prefs.getBytesLength("station") == sizeof(previous) &&
                           prefs.getBytes("station", &previous, sizeof(previous)) == sizeof(previous) &&
                           memcmp(&previous, &saved, sizeof(saved)) == 0;
    if (!unchanged && prefs.putBytes("station", &saved, sizeof(saved)) == sizeof(saved)) Serial.println("[wifi] saved");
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

  WiFiManager portal;
  portal.setDebugOutput(false);
  portal.setConfigPortalBlocking(false);
  // Leave the portal as soon as details are saved; a slow first connect is retried below.
  portal.setSaveConnectTimeout(20);
  portal.setBreakAfterConfig(true);
  portal.setConnectTimeout(20);
#ifdef CYBERCAT_LOCAL_STATUS
  // The app reads this while on the setup hotspot: being there is the pairing step.
  portal.setWebServerCallback([&portal] {
    portal.server->on("/pair", HTTP_GET, [&portal] {
      char body[80];
      snprintf(body, sizeof(body), "{\"deviceId\":\"%s\",\"token\":\"%s\"}", boardId(), pairingToken());
      portal.server->sendHeader("Cache-Control", "no-store");
      portal.server->send(200, "application/json", body);
    });
  });
#endif
  Serial.printf("[wifi] setup portal, heap %u free, %u largest\n", ESP.getFreeHeap(), ESP.getMaxAllocHeap());
  portal.startConfigPortal(SETUP_WIFI_SSID, SETUP_WIFI_PASSWORD);
  bool released = false, saved = false;
  const uint32_t started = millis();
  while (portal.getConfigPortalActive() && millis() - started < 180000) {
    int32_t x, y;
    if (!lcd.getTouch(&x, &y)) released = true;
    else if (released && x >= 14 && x < lcd.width() - 14 && y >= cancelY && y < cancelY + 48) break;
    if (portal.process()) {
      saved = true;
      break;
    }
    delay(10);
  }
  if (portal.getConfigPortalActive()) portal.stopConfigPortal();
  if (saved && WiFi.status() != WL_CONNECTED) {
    lcd.fillScreen(pal::paper);
    lcd.setTextColor(pal::ink);
    lcd.drawString("Connecting to Wi-Fi...", lcd.width() / 2, 150);
    WiFi.mode(WIFI_STA);
    WiFi.begin();  // the details just saved
    const uint32_t waitStart = millis();
    while (WiFi.status() != WL_CONNECTED && millis() - waitStart < 20000) delay(100);
  }
  if (WiFi.status() == WL_CONNECTED) saveConnectedWiFi();
  else connectSavedWiFi();
}

static void updateNetworkClock() {
  static bool wasConnected = false;
  const bool connected = WiFi.status() == WL_CONNECTED;
  if (connected && !wasConnected) {
    saveConnectedWiFi();
    configTzTime(ROOM_TIMEZONE, "pool.ntp.org", "time.nist.gov");
  }
  wasConnected = connected;
}

static void configureWiFi() {
#ifdef CYBERCAT_LOCAL_STATUS
  // The setup page needs port 80 and more memory than is left beside Bluetooth. Free both, and
  // restart afterwards so everything comes back on the new network.
  endLocalStatus();
  endBleStatus();
  setupWiFi(true);
  pet.saveNow();
  ESP.restart();
#else
  setupWiFi(true);
  if (WiFi.status() == WL_CONNECTED) configTzTime(ROOM_TIMEZONE, "pool.ntp.org", "time.nist.gov");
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
