// Runs the Arduino CyberCat UI on the host from a script, as a pixel and state reference.
// Usage: ref <script> <outdir>
#define private public
#include "pet.h"
#include "ui.h"
#undef private
#include <Preferences.h>
#include <stdexcept>
#include <string>

HostSerial Serial;
HostEsp ESP;
HostTouch hostTouch;
uint8_t hostBrightness = 0;
bool hostSaveFails = false;
HostStore& hostStore() {
  static HostStore store;
  return store;
}

static uint32_t nowMs = 1000;
static int64_t unixBase = 0;  // unix seconds at nowMs == 0, or 0 when unset
static uint32_t rng = 1;

uint32_t millis() { return nowMs; }
void delay(uint32_t ms) { nowMs += ms; }
time_t host_time(time_t* out) {
  const time_t value = unixBase ? time_t(unixBase + nowMs / 1000) : time_t(nowMs / 1000);
  if (out) *out = value;
  return value;
}
static uint32_t nextRandom() {
  rng ^= rng << 13;
  rng ^= rng >> 17;
  rng ^= rng << 5;
  return rng;
}
long random(long howbig) { return howbig <= 0 ? 0 : long(nextRandom() % uint32_t(howbig)); }
long random(long howsmall, long howbig) { return howsmall >= howbig ? howsmall : random(howbig - howsmall) + howsmall; }

struct StopTask {};
static TaskFunction_t saver = nullptr;
static bool notified = false;
int xTaskCreatePinnedToCore(TaskFunction_t task, const char*, uint32_t, void*, int, TaskHandle_t* handle, int) {
  saver = task;
  *handle = (void*)1;
  return 1;
}
uint32_t ulTaskNotifyTake(int, uint32_t) {
  if (!notified) throw StopTask{};
  notified = false;
  return 1;
}
void xTaskNotifyGive(TaskHandle_t) {
  notified = true;
  try {
    saver(nullptr);
  } catch (StopTask&) {
  }
}

static LGFX* lcd;
static Pet* pet;
static Ui* ui;
static void configureWiFi() {}
static void recalibrateTouch() {}
static void boot();
static void clearDeviceSettings() {
  for (const char* name : {"touch", "cybercat-wifi", "backlight", "clock"}) {
    Preferences prefs;
    prefs.begin(name, false);
    prefs.clear();
  }
  ESP.restart();
}

static void boot() {
  delete ui;
  delete pet;
  pet = new Pet;
  ui = new Ui(*lcd, *pet, configureWiFi, recalibrateTouch, clearDeviceSettings);
  hostTouch.down = false;
  pet->begin();
  ui->begin();
}

static void tick() {
  nowMs += 4;
  try {
    pet->update();
    ui->update();
    pet->saveIfDue();
  } catch (HostRestart&) {
    boot();
  }
}

static void wait(uint32_t ms) {
  for (uint32_t end = nowMs + ms; int32_t(nowMs - end) < 0;) tick();
}

static void shot(const std::string& path) {
  FILE* file = fopen(path.c_str(), "wb");
  if (!file) throw std::runtime_error("cannot write " + path);
  fprintf(file, "P6\n240 320\n255\n");
  auto pixels = static_cast<const uint8_t*>(lcd->getBuffer());
  for (int i = 0; i < 240 * 320; ++i) {
    const uint16_t c = pixels[2 * i] << 8 | pixels[2 * i + 1];
    const uint8_t r5 = c >> 11, g6 = (c >> 5) & 63, b5 = c & 31;
    const uint8_t rgb[3] = {uint8_t((r5 << 3) + (r5 >> 2)), uint8_t((g6 << 2) + (g6 >> 4)), uint8_t((b5 << 3) + (b5 >> 2))};
    fwrite(rgb, 1, 3, file);
  }
  fclose(file);
}

static void state() {
  printf("t=%u mode=%u count=%u sel=%u coins=%u", nowMs, unsigned(ui->_mode), pet->count(), pet->selected(),
         unsigned(pet->coins()));
  for (uint8_t i = 0; i < pet->count(); ++i) {
    const auto& s = pet->stats(i);
    printf(" [%s f%d p%d e%d h%d l%u a%lu s%u]", pet->name(i), s.food, s.fun, s.energy, s.health,
           unsigned(pet->affection(i)), (unsigned long)pet->_house.cats[i].ageMinutes,
           unsigned(pet->_house.cats[i].sleeping));
  }
  printf(" spare=%u", unsigned(pet->roomReady()));
  for (uint8_t i = 0; i < pet->count(); ++i) {
    printf(" [room=%u paint=%u outfit=%u partner=%d bonds=",
           unsigned(pet->homeRoom(i)), unsigned(pet->roomColor(i)), unsigned(pet->outfit(i)), pet->partner(i));
    for (uint8_t j = 0; j < pet->count(); ++j) printf("%d,", int(pet->bond(i, j)));
    printf("]");
  }
  switch (ui->_mode) {
    case Ui::Mode::BugHunt: printf(" game=%d,0,0", int(ui->_caught)); break;
    case Ui::Mode::FishCatch: printf(" game=%d,0,0", int(ui->_fishScore)); break;
    case Ui::Mode::Maze:
    case Ui::Mode::ToyPuzzle: printf(" game=%d,%d,0", int(ui->_boardCat), int(ui->_boardCompleteAt != 0)); break;
    case Ui::Mode::YarnRally: printf(" game=%d,%d,%d", int(ui->_rally.phase), int(ui->_rally.hits), int(ui->_rally.misses)); break;
    case Ui::Mode::TreatTeam: printf(" game=%d,%d,%d", int(ui->_treats.phase), int(ui->_treats.caught), int(ui->_treats.missed)); break;
    default: break;
  }
  const auto& light = ui->_backlight;
  printf(" care=%u,%u test=%u clock12=%u light=%u,%u,%u,%u,%u bright=%u\n",
         unsigned(pet->careDrain()), unsigned(pet->careGain()), unsigned(pet->testMode()),
         unsigned(ui->_clock12Hour), unsigned(light.day), unsigned(light.night),
         unsigned(light.start), unsigned(light.end), unsigned(light.enabled), hostBrightness);
}

int main(int argc, char** argv) {
  if (argc != 3) {
    fprintf(stderr, "usage: ref <script> <outdir>\n");
    return 2;
  }
  setenv("TZ", ROOM_TIMEZONE, 1);
  tzset();
  FILE* script = fopen(argv[1], "r");
  if (!script) return 2;
  const std::string out = argv[2];
  lcd = new LGFX;
  boot();
  char line[256];
  while (fgets(line, sizeof(line), script)) {
    char command[32] = "";
    long a = 0, b = 0;
    char name[128] = "";
    if (sscanf(line, "%31s", command) != 1 || command[0] == '#') continue;
    const std::string op = command;
    if (op == "wait" && sscanf(line, "%*s %ld", &a) == 1) wait(a);
    else if (op == "clock" && sscanf(line, "%*s %ld", &a) == 1) unixBase = a ? a - nowMs / 1000 : 0;
    else if ((op == "down" || op == "move") && sscanf(line, "%*s %ld %ld", &a, &b) == 2) {
      hostTouch = {true, int32_t(a), int32_t(b)};
      tick();
    } else if (op == "up") {
      hostTouch.down = false;
      tick();
    } else if (op == "tap" && sscanf(line, "%*s %ld %ld", &a, &b) == 2) {
      hostTouch = {true, int32_t(a), int32_t(b)};
      wait(80);
      hostTouch.down = false;
      wait(80);
    } else if (op == "shot" && sscanf(line, "%*s %127s", name) == 1) shot(out + "/" + name + ".ppm");
    else if (op == "state") state();
    else if (op == "reboot") boot();
    else if (op == "seed" && sscanf(line, "%*s %ld", &a) == 1) rng = uint32_t(a);
    else if (op == "balance" && sscanf(line, "%*s %ld", &a) == 1 && a >= 0 && a <= 9999) pet->_house.coins = uint16_t(a);
    else if (op == "savefail" && sscanf(line, "%*s %ld", &a) == 1) hostSaveFails = a != 0;
    else {
      fprintf(stderr, "bad script line: %s", line);
      return 2;
    }
  }
  return 0;
}
