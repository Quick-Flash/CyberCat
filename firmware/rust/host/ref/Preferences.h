// In-memory Preferences store shared across simulated reboots.
#pragma once
#include <map>
#include <string>
#include <vector>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

using HostStore = std::map<std::string, std::vector<uint8_t>>;
HostStore& hostStore();
extern bool hostSaveFails;

class Preferences {
 public:
  bool begin(const char* name, bool = false) { _space = name; return true; }
  void end() {}
  bool clear() {
    auto& store = hostStore();
    for (auto it = store.begin(); it != store.end();) {
      if (it->first.rfind(_space + "/", 0) == 0) it = store.erase(it);
      else ++it;
    }
    return true;
  }
  bool remove(const char* key) { return hostStore().erase(path(key)) != 0; }
  size_t getBytesLength(const char* key) {
    auto it = hostStore().find(path(key));
    return it == hostStore().end() ? 0 : it->second.size();
  }
  size_t getBytes(const char* key, void* out, size_t size) {
    auto it = hostStore().find(path(key));
    if (it == hostStore().end() || it->second.size() > size) return 0;
    memcpy(out, it->second.data(), it->second.size());
    return it->second.size();
  }
  size_t putBytes(const char* key, const void* data, size_t size) {
    if (hostSaveFails) return 0;
    auto bytes = static_cast<const uint8_t*>(data);
    hostStore()[path(key)] = std::vector<uint8_t>(bytes, bytes + size);
    return size;
  }
  bool getBool(const char* key, bool fallback = false) {
    uint8_t value;
    return getBytes(key, &value, 1) == 1 ? value != 0 : fallback;
  }
  size_t putBool(const char* key, bool value) {
    const uint8_t byte = value;
    return putBytes(key, &byte, 1);
  }

 private:
  std::string path(const char* key) const { return _space + "/" + key; }
  std::string _space;
};
