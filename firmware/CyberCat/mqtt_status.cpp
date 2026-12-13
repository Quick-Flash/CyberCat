#ifdef CYBERCAT_MQTT_STATUS

#include "mqtt_status.h"
#include "pet.h"
#include "cybercat_mqtt_config.h"
#include <WiFi.h>
#include <atomic>
#include <mqtt_client.h>
#include <time.h>

namespace {
constexpr uint32_t PUBLISH_INTERVAL_MS = 10000;
esp_mqtt_client_handle_t client = nullptr;
std::atomic<bool> connected{false};
std::atomic<bool> refresh{false};

void mqttEvent(void*, esp_event_base_t, int32_t id, void* data) {
  if (id == MQTT_EVENT_CONNECTED) {
    refresh = true;
    connected = true;
    Serial.println("[mqtt] connected over TLS");
  } else if (id == MQTT_EVENT_DISCONNECTED) {
    connected = false;
  } else if (id == MQTT_EVENT_ERROR) {
    const auto* event = static_cast<esp_mqtt_event_handle_t>(data);
    if (event->error_handle) {
      const auto& error = *event->error_handle;
      Serial.printf("[mqtt] error type=%d tls=%d verify=%d socket=%d\n", int(error.error_type),
                    int(error.esp_tls_stack_err), error.esp_tls_cert_verify_flags,
                    error.esp_transport_sock_errno);
    }
  }
}

bool startClient() {
  esp_mqtt_client_config_t cfg{};
  cfg.uri = MQTT_STATUS_URI;
  cfg.cert_pem = MQTT_STATUS_CA;
#ifdef MQTT_STATUS_USERNAME
  cfg.username = MQTT_STATUS_USERNAME;
  cfg.password = MQTT_STATUS_PASSWORD;
#endif
  client = esp_mqtt_client_init(&cfg);
  if (!client) return false;
  if (esp_mqtt_client_register_event(client, MQTT_EVENT_ANY, mqttEvent, nullptr) == ESP_OK &&
      esp_mqtt_client_start(client) == ESP_OK) return true;
  esp_mqtt_client_destroy(client);
  client = nullptr;
  return false;
}

void escapeName(const char* name, char* json) {
  constexpr char hex[] = "0123456789abcdef";
  for (const unsigned char* p = reinterpret_cast<const unsigned char*>(name); *p; ++p) {
    if (*p == '"' || *p == '\\') {
      *json++ = '\\';
      *json++ = *p;
    } else if (*p < 32) {
      *json++ = '\\';
      *json++ = 'u';
      *json++ = '0';
      *json++ = '0';
      *json++ = hex[*p >> 4];
      *json++ = hex[*p & 15];
    } else *json++ = *p;
  }
  *json = '\0';
}

void publishStatus(const Pet& pet, time_t stamp) {
  char payload[2400];
  int length = snprintf(payload, sizeof(payload), "{\"schema\":1,\"timestamp\":%lu,\"selected\":%u,\"cats\":[",
                        static_cast<unsigned long>(stamp), unsigned(pet.selected()));
  constexpr const char* stages[] = {"kitten", "young", "adult"};
  for (uint8_t cat = 0; cat < pet.count(); ++cat) {
    char name[Pet::NAME_CAPACITY * 6];
    escapeName(pet.name(cat), name);
    const auto& stats = pet.stats(cat);
    const size_t remaining = sizeof(payload) - length;
    const int written = snprintf(payload + length, remaining,
        "%s{\"name\":\"%s\",\"stage\":\"%s\",\"food\":%d,\"play\":%d,\"energy\":%d,\"health\":%d,"
        "\"love\":%u,\"sleeping\":%s,\"sick\":%s,\"needsVet\":%s}",
        cat ? "," : "", name, stages[static_cast<int>(pet.stage(cat))], stats.food / 10, stats.fun / 10,
        stats.energy / 10, stats.health / 10, unsigned(pet.affection(cat)), pet.sleeping(cat) ? "true" : "false",
        pet.sick(cat) ? "true" : "false", pet.needsVet(cat) ? "true" : "false");
    if (written < 0 || size_t(written) >= remaining) return;
    length += written;
  }
  if (size_t(length + 2) >= sizeof(payload)) return;
  payload[length++] = ']';
  payload[length++] = '}';
  esp_mqtt_client_enqueue(client, MQTT_STATUS_TOPIC, payload, length, 1, 0, false);
}
}  // namespace

void updateMqttStatus(const Pet& pet) {
  static uint32_t lastAttempt = millis() - PUBLISH_INTERVAL_MS;
  static uint32_t lastPublish = 0;
  const uint32_t now = millis();
  const time_t stamp = time(nullptr);
  if (WiFi.status() != WL_CONNECTED || stamp < 1700000000 || pet.needsProfile() || pet.testMode()) return;
  if (!client) {
    if (now - lastAttempt < PUBLISH_INTERVAL_MS) return;
    lastAttempt = now;
    if (!startClient()) Serial.println("[mqtt] client could not start");
    return;
  }
  if (!connected || (!refresh.exchange(false) && now - lastPublish < PUBLISH_INTERVAL_MS)) return;
  lastPublish = now;
  publishStatus(pet, stamp);
}
void logMqttStatus(const Pet& pet) {
  Serial.printf("[mqtt] wifi=%s (%d) ip=%s clock=%s profile=%s link=%s\n",
                WiFi.status() == WL_CONNECTED ? "connected" : "offline", int(WiFi.status()),
                WiFi.localIP().toString().c_str(), time(nullptr) >= 1700000000 ? "set" : "unset",
                pet.needsProfile() ? "missing" : "ready", connected ? "connected" : "offline");
}
#endif
