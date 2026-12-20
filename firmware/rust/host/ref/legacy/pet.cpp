#include "pet.h"
#include <Preferences.h>
#include "config.h"
#include <time.h>

namespace {
constexpr int16_t kMax = 1000;
// Saved::sleeping values. Older saves hold 1 for asleep, which reads as tucked in.
constexpr uint8_t AWAKE = 0, TUCKED_IN = 1, DOZED = 2, WHIM = 3;

// True between NIGHT_START_HOUR and NIGHT_END_HOUR, once the clock is set.
bool nightTime() {
  const time_t now = time(nullptr);
  if (now < 1700000000) return false;
  tm local;
  localtime_r(&now, &local);
  return local.tm_hour >= NIGHT_START_HOUR || local.tm_hour < NIGHT_END_HOUR;
}
constexpr uint32_t WEEK_MINUTES = 7 * 24 * 60;
constexpr uint32_t VET_AFTER_MINUTES = 24 * 60;
constexpr uint8_t STARTER_DECOR = (1 << uint8_t(Decor::Lamp)) | (1 << uint8_t(Decor::Picture)) | (1 << uint8_t(Decor::PottedPlant));

Preferences prefs;
// Handed from save() to the saver task.
SemaphoreHandle_t saveLock;
TaskHandle_t saveTask;
uint8_t saveCopy[1024];
size_t saveSize = 0;
volatile bool saveQueued = false, saveBusy = false;

void saverTask(void*) {
  static uint8_t writing[sizeof(saveCopy)];
  for (;;) {
    ulTaskNotifyTake(pdTRUE, portMAX_DELAY);
    xSemaphoreTake(saveLock, portMAX_DELAY);
    if (!saveQueued) {
      xSemaphoreGive(saveLock);
      continue;
    }
    const size_t size = saveSize;
    memcpy(writing, saveCopy, size);
    saveQueued = false;
    saveBusy = true;
    xSemaphoreGive(saveLock);
    if (prefs.putBytes("house", writing, size) != size) Serial.println("[pet] save failed");
    saveBusy = false;
  }
}

void add(int16_t& v, int delta) { v = constrain(v + delta, 0, kMax); }
}  // namespace

Pet::Saved Pet::kitten() {
  return {kVersion, 0, 0, 0, {700, 600, 800, 900}};
}

template <size_t Slots, size_t DecorSlots>
void Pet::migrateHouse(const HouseholdData<Slots, DecorSlots>& previous) {
  _house.count = previous.count;
  _house.selected = previous.selected;
  _house.purchases = previous.purchases;
  _house.coins = previous.coins;
  _house.wardrobe = previous.wardrobe;
  _house.profileReady = previous.profileReady;
  _house.spareRoom = previous.spareRoom;
  _house.careMinute = previous.careMinute;
  _house.lastUtcMinute = previous.lastUtcMinute;
  _house.adoptedDay = previous.adoptedDay;
  _house.adoptedSlots = previous.adoptedSlots;
  for (uint8_t i = 0; i < count(); ++i) {
    _house.cats[i] = previous.cats[i];
    memcpy(_house.names[i], previous.names[i], NAME_CAPACITY);
    memcpy(_house.decorX[i], previous.decorX[i], sizeof(previous.decorX[i]));
    memcpy(_house.bonds[i], previous.bonds[i], sizeof(previous.bonds[i]));
    _house.affection[i] = previous.affection[i];
    _house.decor[i] = previous.decor[i];
    _house.placedDecor[i] = previous.placedDecor[i];
    _house.outfits[i] = previous.outfits[i];
    _house.coats[i] = previous.coats[i];
    _house.genders[i] = previous.genders[i];
    _house.partners[i] = previous.partners[i];
    _house.ancestors[i] = previous.ancestors[i];
    _house.nextIllness[i] = previous.nextIllness[i];
    _house.sickSince[i] = previous.sickSince[i];
  }
}

void Pet::begin() {
  prefs.begin("cybercat", false);
  saveLock = xSemaphoreCreateMutex();
  xTaskCreatePinnedToCore(saverTask, "save", 3072, nullptr, 1, &saveTask, 0);
  const size_t size = prefs.getBytesLength("house");
  constexpr size_t v6Size = offsetof(LegacyV7, adoptedDay);
  LegacyV7 previous{};
  const bool oldHouse = (size == v6Size || size == sizeof(previous)) &&
                        prefs.getBytes("house", &previous, sizeof(previous)) == size &&
                        previous.version == (size == v6Size ? 6 : 7) &&
                        previous.count >= 1 && previous.count <= 4 && previous.selected < previous.count;
  LegacyV8 previousV8{};
  const bool fromV8 = size == sizeof(previousV8) && prefs.getBytes("house", &previousV8, size) == size &&
                      previousV8.version == 8 && previousV8.count >= 1 && previousV8.count <= MAX_CATS &&
                      previousV8.selected < previousV8.count;
  LegacyV9 previousV9{};
  const bool fromV9 = size == sizeof(previousV9) && prefs.getBytes("house", &previousV9, size) == size &&
                      previousV9.version == 9 && previousV9.count >= 1 && previousV9.count <= MAX_CATS &&
                      previousV9.selected < previousV9.count;
  LegacyV10 previousV10{};
  const bool fromV10 = size == sizeof(previousV10) && prefs.getBytes("house", &previousV10, size) == size &&
                       previousV10.version == 10 && previousV10.count >= 1 &&
                       previousV10.count <= MAX_CATS && previousV10.selected < previousV10.count;
  LegacyV11 previousV11{};
  const bool fromV11 = size == sizeof(previousV11) && prefs.getBytes("house", &previousV11, size) == size &&
                       previousV11.version == 11 && previousV11.count >= 1 &&
                       previousV11.count <= MAX_CATS && previousV11.selected < previousV11.count;
  LegacyV12 previousV12{};
  const bool fromV12 = size == sizeof(previousV12) && prefs.getBytes("house", &previousV12, size) == size &&
                       previousV12.version == 12 && previousV12.count >= 1 &&
                       previousV12.count <= MAX_CATS && previousV12.selected < previousV12.count;
  const bool loaded = size == sizeof(Household) && prefs.getBytes("house", &_house, size) == size &&
                      _house.version == HOUSE_VERSION && count() >= 1 && count() <= MAX_CATS && selected() < count();
  if (fromV12) {
    static_cast<LegacyV12&>(_house) = previousV12;
  } else if (fromV11) {
    static_cast<LegacyV11&>(_house) = previousV11;
  } else if (fromV10) {
    static_cast<LegacyV10&>(_house) = previousV10;
  } else if (fromV9) {
    static_cast<LegacyV9&>(_house) = previousV9;
  } else if (fromV8) {
    migrateHouse(static_cast<const HouseholdData<MAX_CATS, 5>&>(previousV8));
    memcpy(_house.mothers, previousV8.mothers, sizeof(_house.mothers));
    memcpy(_house.fathers, previousV8.fathers, sizeof(_house.fathers));
  } else if (oldHouse) {
    migrateHouse(previous);
    inferParents();
  } else if (!loaded) {
    _house = Household{};
    _house.cats[0] = kitten();
    strlcpy(_house.names[0], "CyberCat", NAME_CAPACITY);
    LegacyHousehold old{};
    constexpr size_t legacySize = offsetof(LegacyHousehold, bond);
    if ((size == legacySize || size == 68 || size == 72 || size == sizeof(old)) &&
        prefs.getBytes("house", &old, sizeof(old)) == size &&
        (size == legacySize ? old.version == 1 || old.version == 2 :
         size == 68 ? old.version == 3 : size == 72 ? old.version == 4 : old.version == 5) &&
        old.count >= 1 && old.count <= 2 && old.selected < old.count) {
      _house.count = old.count;
      _house.selected = old.selected;
      _house.purchases = old.purchases;
      _house.coins = old.coins;
      _house.wardrobe = old.wardrobe;
      _house.bonds[0][1] = _house.bonds[1][0] = old.version >= 3 ? old.bond : 0;
      for (uint8_t i = 0; i < old.count; ++i) {
        _house.cats[i] = old.cats[i];
        memcpy(_house.names[i], old.names[i], NAME_CAPACITY);
        _house.affection[i] = old.version == 1 ? 70 : old.affection[i];
        const uint8_t decor = old.version < 4 ? (owns(Purchase::Perch) ? 0x11 : 0) : old.decor[i];
        _house.decor[i] = old.version < 5 ? decor & 0x0f : decor;
        _house.placedDecor[i] = old.version < 5 ? decor >> 4 : old.placedDecor[i];
        _house.outfits[i] = old.outfits[i];
        memcpy(_house.decorX[i], old.decorX[i], sizeof(old.decorX[i]));
      }
      _house.profileReady = true;
      _house.coats[1] = Coat::Lilac;
      _house.genders[1] = Gender::Male;
    } else {
      Saved single{};
      if (prefs.getBytesLength("pet") == sizeof(single) &&
          prefs.getBytes("pet", &single, sizeof(single)) == sizeof(single) && single.version == kVersion) {
        _house.cats[0] = single;
        _house.profileReady = true;
      }
    }
    for (uint8_t i = 0; i < _house.count; ++i) _house.nextIllness[i] = _house.careMinute + WEEK_MINUTES + random(1440);
  }
  if (!loaded) {
    _house.version = HOUSE_VERSION;
    if (!fromV12 && !fromV11 && !fromV10 && !fromV9 && !fromV8 && (!oldHouse || previous.version == 6)) {
      // Preserve growth stages from saves made before the two-week schedule.
      for (uint8_t i = 0; i < count(); ++i) {
        uint32_t& age = _house.cats[i].ageMinutes;
        if (age >= 360 && age < AGE_ADULT_MIN) age = AGE_ADULT_MIN;
        else if (age >= 60 && age < 360) age = AGE_YOUNG_MIN + (age - 60) * (AGE_ADULT_MIN - AGE_YOUNG_MIN) / 300;
      }
    }
    for (uint8_t room = 0; !fromV12 && !fromV11 && !fromV10 && !fromV9 && room < count(); ++room) {
      _house.decor[room] |= STARTER_DECOR;
      _house.placedDecor[room] |= STARTER_DECOR;
      _house.roomColors[room] = room ? 1 : 0;
    }
    if (!fromV12 && !fromV11 && !fromV10) {
      initDrawers();
      inferLitters();
    }
    for (uint8_t cat = 0; cat < count(); ++cat) {
      if (!fromV12) _house.features[cat] = defaultFeatures(coat(cat));
      _house.catIds[cat] = _house.nextCatId++;
    }
    save();
  }
  for (auto& name : _house.names) name[NAME_CAPACITY - 1] = '\0';
  _lastMinute = millis();
  _lastSave = millis();
}

bool Pet::reset() {
  if (testMode()) return false;
  const Household previous = _house;
  _house = Household{};
  _house.cats[0] = kitten();
  _house.catIds[0] = _house.nextCatId++;
  _house.decor[0] = _house.placedDecor[0] = STARTER_DECOR;
  initDrawers();
  strlcpy(_house.names[0], "CyberCat", NAME_CAPACITY);
  return commit(previous);
}

bool Pet::rename(const char* name) {
  if (!name[0] || !strcmp(name, _house.names[selected()]) || coins() < RENAME_PRICE) return false;
  const Household previous = _house;
  spendCoins(RENAME_PRICE);
  strlcpy(_house.names[selected()], name, NAME_CAPACITY);
  return commit(previous);
}

void Pet::select(uint8_t cat) {
  if (cat >= _house.count || cat == _house.selected) return;
  _house.selected = cat;
  changed();
}

void Pet::annoy(uint8_t loveLoss) {
  auto& love = _house.affection[_house.selected];
  love = max(0, int(love) - loveLoss);
  changed();
}

void Pet::phoneSulk(uint32_t minutes) {
  minutes = min<uint32_t>(minutes, 24 * 60);
  for (uint8_t i = 0; i < _house.count; ++i) {
    _house.affection[i] = uint8_t(max<int32_t>(0, int32_t(_house.affection[i]) - int32_t(min<uint32_t>(minutes * SULK_LOVE, 100))));
    addCare(_house.cats[i].stats.food, -int(min<uint32_t>(minutes * SULK_FOOD, 1000)));
    addCare(_house.cats[i].stats.fun, -int(min<uint32_t>(minutes * SULK_FUN, 1000)));
  }
  changed();
}

void Pet::toyPlay() {
  addCare(active().stats.fun, TOY_FUN);
  addCare(active().stats.energy, -TOY_ENERGY);
  changed();
}

void Pet::cheer(uint8_t loveGain) {
  auto& love = _house.affection[_house.selected];
  love = min(100, int(love) + loveGain);
  changed();
}

Social Pet::meet(uint8_t other, uint8_t roll) const {
  if (other >= count() || other == selected()) return Social::None;
  int stress = 0;
  for (uint8_t id : {selected(), other}) {
    const Saved& cat = _house.cats[id];
    const PetStats& need = cat.stats;
    if (sick(id) || cat.sleeping || need.energy < 120 || need.health < 250) return Social::None;
    stress += int(need.food < 300) + int(need.energy < 280) + int(need.fun < 250);
  }
  const int relationship = bond(selected(), other);
  const int squabble = partner(selected()) == other ? 0 : constrain(7 + stress * 12 - relationship / 4, 2, 68);
  const int play = constrain(63 - stress * 9 + relationship / 3, 12, 85);
  if (roll < squabble) return Social::Squabble;
  if (roll < squabble + play) return Social::Play;
  return Social::None;
}

void Pet::finishVisit(uint8_t other, Social action) {
  const uint8_t a = selected();
  if (other >= count() || other == a || action == Social::None) return;
  const Household previous = _house;
  const bool playful = action == Social::Play;
  for (uint8_t id : {a, other}) {
    Saved& cat = _house.cats[id];
    if (!playful) addCare(cat.stats.fun, -40);
    addCare(cat.stats.energy, playful ? -30 : -18);
  }
  const int relationship = constrain(bond(a, other) + (playful ? 6 : -8), -100, 100);
  _house.bonds[a][other] = _house.bonds[other][a] = relationship;
  if (playful && relationship >= 60 && eligibleCouple(a, other)) {
    if (partner(a) < 0 && partner(other) < 0) {
      _house.partners[a] = other + 1;
      _house.partners[other] = a + 1;
    } else if (partner(a) == other && partner(other) == a && relationship >= 84 && count() + _house.spareRoom < MAX_CATS) {
      const int kittens = _house.litters[a];
      if (kittens == 0 || (kittens == 1 && relationship == 100)) addKitten(a, other);
    }
  }
  if (count() != previous.count || _house.partners[a] != previous.partners[a]) {
    commit(previous);
  } else changed();
}

bool Pet::siblings(uint8_t a, uint8_t b) const {
  return (_house.retainedSiblings[a] & (1u << b)) ||
         (_house.mothers[a] && _house.mothers[a] == _house.mothers[b]) ||
         (_house.fathers[a] && _house.fathers[a] == _house.fathers[b]);
}

bool Pet::related(uint8_t a, uint8_t b) const {
  const uint8_t family = _house.ancestors[a] | _house.ancestors[b];
  return (_house.retainedKin[a] & (1u << b)) || siblings(a, b) ||
         (family & ((1u << a) | (1u << b))) || (_house.ancestors[a] & _house.ancestors[b]);
}

const char* Pet::relationshipLabel(uint8_t cat, uint8_t other) const {
  if (cat >= count() || other >= count() || cat == other) return "";
  if (partner(cat) == other) return "Spouse";
  if (_house.mothers[cat] == other + 1) return "Mom";
  if (_house.fathers[cat] == other + 1) return "Dad";
  const bool male = gender(other) == Gender::Male;
  if (_house.mothers[other] == cat + 1 || _house.fathers[other] == cat + 1) return male ? "Son" : "Daughter";
  if (siblings(cat, other)) return male ? "Brother" : "Sister";
  return bond(cat, other) >= 24 ? "Friend" : "Acquaintance";
}

bool Pet::eligibleCouple(uint8_t a, uint8_t b) const {
  return !related(a, b) && gender(a) != gender(b) && stage(a) == Stage::Adult && stage(b) == Stage::Adult && !sick(a) && !sick(b);
}

#if CYBERCAT_TEST_BUILD
bool Pet::beginTest() {
  if (_testMode) return true;
  // Flush real progress before all subsequent writes become RAM-only.
  if (!save()) return false;
  _testMode = true;
  return true;
}

void Pet::changeTestStat(TestStat stat, int delta) {
  if (!_testMode) return;
  auto& stats = active().stats;
  switch (stat) {
    case TestStat::Food: add(stats.food, delta * 10); break;
    case TestStat::Fun: add(stats.fun, delta * 10); break;
    case TestStat::Energy: add(stats.energy, delta * 10); break;
    case TestStat::Health: add(stats.health, delta * 10); break;
    case TestStat::Love:
      _house.affection[selected()] = constrain(int(affection()) + delta, 0, 100);
      break;
  }
  changed();
}

void Pet::setTestAge(Stage stage) {
  if (!_testMode) return;
  active().ageMinutes = stage == Stage::Adult ? AGE_ADULT_MIN : stage == Stage::Young ? AGE_YOUNG_MIN : 0;
  changed();
}

void Pet::changeTestAge(int days) {
  if (!_testMode) return;
  const int64_t age = int64_t(active().ageMinutes) + int64_t(days) * 1440;
  active().ageMinutes = constrain(age, int64_t(0), int64_t(UINT32_MAX));
  changed();
}

void Pet::setTestIllness(bool ill, bool vet) {
  if (!_testMode) return;
  const uint32_t now = _house.careMinute;
  // needsVet uses unsigned elapsed time, including illness starting before the first test minute.
  const uint32_t start = now - (vet ? VET_AFTER_MINUTES : 0);
  _house.sickSince[selected()] = ill ? (start ? start : UINT32_MAX) : 0;
  _house.nextIllness[selected()] = now + WEEK_MINUTES + random(1440);
  changed();
}

bool Pet::addTestCat(Gender gender) {
  if (!_testMode || count() + roomReady() >= MAX_CATS) return false;
  const char* name = gender == Gender::Female ? "Test girl" : "Test boy";
  addShelterCat({name, static_cast<Coat>(random(static_cast<int>(Coat::Count))), gender, true});
  changed();
  return true;
}

const char* Pet::testRelationship(uint8_t other, TestRelationship action) {
  const uint8_t cat = selected();
  if (!_testMode || other >= count() || other == cat) return "Select another cat";
  if (action != TestRelationship::Friends) {
    if (!eligibleCouple(cat, other)) return "Need healthy unrelated M/F adults";
    if (action == TestRelationship::Pair) {
      if (partner(cat) == other) return "Already spouses";
      if (partner(cat) >= 0 || partner(other) >= 0) return "A cat already has a partner";
      _house.partners[cat] = other + 1;
      _house.partners[other] = cat + 1;
    } else {
      if (partner(cat) != other) return "Pair these cats first";
      if (count() + roomReady() >= MAX_CATS) return "House full";
      if (_house.litters[cat] >= 2) return "This pair has two kittens";
      addKitten(cat, other);
    }
  }
  const int target = action == TestRelationship::Kitten ? 100 : 60;
  _house.bonds[cat][other] = _house.bonds[other][cat] = max(target, int(bond(cat, other)));
  changed();
  return action == TestRelationship::Friends ? "Friends now" :
         action == TestRelationship::Pair ? "Spouses now" : "Kitten born. Check Rooms";
}

#endif

bool Pet::commit(const Household& previous) {
  if (save()) { ++_revision; return true; }
  _house = previous;
  return false;
}

bool Pet::setRoomColor(uint8_t room, uint8_t color) {
  if (room >= count() || color >= ROOM_COLORS) return false;
  const Household previous = _house;
  _house.roomColors[room] = color;
  return commit(previous);
}

uint8_t Pet::drainPercent(uint8_t level) {
  constexpr uint8_t rates[] = {20, 35, 50, 75, 100};
  return rates[min(int(level), CARE_LEVELS - 1)];
}

uint8_t Pet::gainPercent(uint8_t level) {
  constexpr uint8_t rates[] = {50, 75, 100, 125, 150};
  return rates[min(int(level), CARE_LEVELS - 1)];
}

bool Pet::setCare(uint8_t drain, uint8_t gain) {
  if (drain >= CARE_LEVELS || gain >= CARE_LEVELS) return false;
  const Household previous = _house;
  _house.careDrain = drain;
  _house.careGain = gain;
  return commit(previous);
}

int Pet::rate(int delta, uint8_t percent, uint32_t minute) {
  // delta is per 100 minutes at 100%; spread evenly so fractions per minute add up exactly.
  const int32_t phase = minute % 10000;
  const int32_t scaled = abs(delta) * percent;
  const int32_t amount = ((phase + 1) * scaled) / 10000 - (phase * scaled) / 10000;
  return delta < 0 ? -amount : amount;
}

void Pet::addCare(int16_t& stat, int delta) {
  const unsigned percent = delta < 0 ? drainPercent(careDrain()) : gainPercent(careGain());
  add(stat, delta * int(percent) / 100);
}

bool Pet::buyRoom() {
  if (roomReady() || count() >= MAX_CATS || coins() < ROOM_PRICE) return false;
  const Household previous = _house;
  spendCoins(ROOM_PRICE);
  _house.spareRoom = true;
  return commit(previous);
}

bool Pet::createCat(const char* name, Coat coat, Gender gender, CatFeatures features) {
  if (!name[0] || !needsProfile()) return false;
  const Household previous = _house;
  strlcpy(_house.names[0], name, NAME_CAPACITY);
  _house.coats[0] = coat;
  _house.features[0] = features;
  _house.genders[0] = gender;
  _house.nextIllness[0] = _house.careMinute + WEEK_MINUTES + random(1440);
  _house.profileReady = true;
  return commit(previous);
}

CatFeatures Pet::defaultFeatures(Coat coat) {
  CatFeatures features;
  if (coat == Coat::Gray || coat == Coat::Calico) features.body = BodyType::Fluffy;
  if (coat == Coat::Lilac) features.body = BodyType::Stocky;
  if (coat == Coat::SealPoint || coat == Coat::Black) {
    features.body = BodyType::Slim;
    features.ears = EarType::Tall;
  }
  return features;
}

uint32_t Pet::shelterDay() const {
  const time_t stamp = time(nullptr);
  if (stamp >= 1700000000) return stamp / 86400;
  // Continue the last synced day across offline boots.
  return (_house.lastUtcMinute ? _house.lastUtcMinute : _house.careMinute) / 1440;
}

Pet::ShelterCat Pet::shelterCat(uint32_t day, uint8_t slot) {
  constexpr const char* names[] = {"Miso", "Pepper", "Clover", "Mochi", "Bean", "Pippin",
                                   "Juniper", "Plum", "Maple", "Chai", "Fig", "Biscuit"};
  const uint32_t mix = (day + (slot + 1) * 137u) * 2654435761u;
  constexpr int coats = static_cast<int>(Coat::Count);
  const uint32_t step = day % 2 ? 3 : 5;
  const auto coat = static_cast<Coat>((day + slot * step) % coats);
  return {names[(day + slot * 5) % 12], coat,
          (mix >> 22) & 1 ? Gender::Male : Gender::Female, (day + slot) % 2 == 0};
}

bool Pet::shelterAvailable(uint32_t day, uint8_t slot) const {
  return slot < SHELTER_COUNT && (_house.adoptedDay != day || !(_house.adoptedSlots & (1 << slot)));
}

uint8_t Pet::addShelterCat(const ShelterCat& listing) {
  const uint8_t cat = _house.count++;
  _house.cats[cat] = kitten();
  _house.catIds[cat] = _house.nextCatId++;
  _house.affection[cat] = 70;
  if (listing.adult) _house.cats[cat].ageMinutes = AGE_ADULT_MIN;
  strlcpy(_house.names[cat], listing.name, NAME_CAPACITY);
  _house.coats[cat] = listing.coat;
  _house.features[cat] = defaultFeatures(listing.coat);
  _house.genders[cat] = listing.gender;
  _house.nextIllness[cat] = _house.careMinute + WEEK_MINUTES + random(1440);
  return cat;
}

bool Pet::adopt(uint32_t day, uint8_t slot) {
  if (day != shelterDay() || !shelterAvailable(day, slot) || !roomReady() ||
      count() >= MAX_CATS || coins() < price(Purchase::Adopt)) return false;
  const ShelterCat listing = shelterCat(day, slot);
  const Household previous = _house;
  const uint8_t cat = addShelterCat(listing);
  _house.spareRoom = false;
  spendCoins(price(Purchase::Adopt));
  if (_house.adoptedDay != day) _house.adoptedSlots = 0;
  _house.adoptedDay = day;
  _house.adoptedSlots |= 1 << slot;
  _house.selected = cat;
  return commit(previous);
}

bool Pet::canRehome(uint8_t cat) const {
  return cat < count() && count() > 1;
}

bool Pet::rehome(uint8_t cat) {
  if (!canRehome(cat)) return false;
  const Household previous = _house;
  const auto oldIndex = [cat](uint8_t index) { return index + (index >= cat); };
  const auto remap = [cat](uint8_t id) { return id == cat + 1 ? 0 : id - (id > cat + 1); };
  const unsigned low = (1u << cat) - 1;
  // Capture family links before removing the shared ancestor or shifting any indexes.
  uint8_t kin[MAX_CATS]{}, siblingLinks[MAX_CATS]{};
  for (uint8_t i = 0; i < count(); ++i) {
    if (i == cat) continue;
    for (uint8_t j = 0; j < count(); ++j) {
      if (j == cat || j == i) continue;
      const uint8_t bit = 1u << (remap(j + 1) - 1);
      if (related(i, j)) kin[i] |= bit;
      if (siblings(i, j)) siblingLinks[i] |= bit;
    }
  }
  const Household empty{};
  --_house.count;
  for (uint8_t i = 0; i < MAX_CATS; ++i) {
    const Household& source = i < count() ? previous : empty;
    const uint8_t j = i < count() ? oldIndex(i) : i;
    _house.cats[i] = source.cats[j];
    _house.catIds[i] = source.catIds[j];
    memcpy(_house.names[i], source.names[j], NAME_CAPACITY);
    _house.affection[i] = source.affection[j];
    _house.decor[i] = source.decor[j];
    _house.placedDecor[i] = source.placedDecor[j];
    memcpy(_house.decorX[i], source.decorX[j], sizeof(_house.decorX[i]));
    _house.extraOwned[i] = source.extraOwned[j];
    _house.extraPlaced[i] = source.extraPlaced[j];
    memcpy(_house.extraX[i], source.extraX[j], sizeof(_house.extraX[i]));
    _house.outfits[i] = source.outfits[j];
    _house.coats[i] = source.coats[j];
    _house.features[i] = source.features[j];
    _house.genders[i] = source.genders[j];
    _house.partners[i] = remap(source.partners[j]);
    _house.mothers[i] = remap(source.mothers[j]);
    _house.fathers[i] = remap(source.fathers[j]);
    _house.ancestors[i] = (source.ancestors[j] & low) | ((source.ancestors[j] >> 1) & ~low);
    _house.retainedKin[i] = i < count() ? kin[j] : 0;
    _house.retainedSiblings[i] = i < count() ? siblingLinks[j] : 0;
    // A cat that lost its spouse can start a new family without inheriting the old pair's litter limit.
    _house.litters[i] = _house.partners[i] ? source.litters[j] : 0;
    _house.startsWithFather[i] = source.startsWithFather[j];
    _house.roomColors[i] = source.roomColors[j];
    _house.nextIllness[i] = source.nextIllness[j];
    _house.sickSince[i] = source.sickSince[j];
    for (uint8_t k = 0; k < MAX_CATS; ++k) {
      _house.bonds[i][k] = i < count() && k < count() ? previous.bonds[j][oldIndex(k)] : 0;
    }
  }
  _house.selected = previous.selected == cat ? 0 : remap(previous.selected + 1) - 1;
  if (!commit(previous)) return false;
  for (uint8_t i = cat; i < count(); ++i) _lastPet[i] = _lastPet[i + 1];
  _lastPet[count()] = 0;
  return true;
}

void Pet::initDrawers() {
  for (uint8_t i = 0; i < count(); ++i) _house.extraOwned[i] = _house.extraPlaced[i] = 1;
}

void Pet::inferLitters() {
  for (uint8_t i = 0; i < count(); ++i) {
    if (_house.mothers[i]) {
      const uint8_t mother = _house.mothers[i] - 1;
      _house.startsWithFather[i] = (_house.litters[mother]++ % 2) != 0;
    }
    if (_house.fathers[i]) ++_house.litters[_house.fathers[i] - 1];
  }
}

void Pet::addKitten(uint8_t a, uint8_t b) {
  ++_house.litters[a];
  ++_house.litters[b];
  const uint8_t cat = _house.count++;
  _house.cats[cat] = kitten();
  _house.catIds[cat] = _house.nextCatId++;
  snprintf(_house.names[cat], NAME_CAPACITY, "Kitten %u", unsigned(cat + 1));
  _house.mothers[cat] = (gender(a) == Gender::Female ? a : b) + 1;
  _house.fathers[cat] = (gender(a) == Gender::Male ? a : b) + 1;
  _house.startsWithFather[cat] = (_house.litters[a] % 2) == 0;
  _house.affection[cat] = 70;
  _house.coats[cat] = coat(random(2) ? a : b);
  _house.features[cat].body = features(random(2) ? a : b).body;
  _house.features[cat].ears = features(random(2) ? a : b).ears;
  _house.features[cat].belly = features(random(2) ? a : b).belly;
  _house.genders[cat] = random(2) ? Gender::Male : Gender::Female;
  _house.ancestors[cat] = _house.ancestors[a] | _house.ancestors[b] | (1 << a) | (1 << b);
  _house.retainedKin[cat] = _house.retainedKin[a] | _house.retainedKin[b];
  for (uint8_t other = 0; other < cat; ++other) {
    if (_house.retainedKin[cat] & (1u << other)) _house.retainedKin[other] |= 1u << cat;
  }
  _house.nextIllness[cat] = _house.careMinute + WEEK_MINUTES + random(1440);
}

void Pet::inferParents() {
  for (uint8_t cat = 0; cat < count(); ++cat) {
    const uint8_t ancestors = _house.ancestors[cat];
    uint8_t grandparents = 0;
    for (uint8_t i = 0; i < cat; ++i) {
      if (ancestors & (1 << i)) grandparents |= _house.ancestors[i];
    }
    for (uint8_t i = 0; i < cat; ++i) {
      if ((ancestors & ~grandparents) & (1 << i)) {
        if (gender(i) == Gender::Female) _house.mothers[cat] = i + 1;
        else _house.fathers[cat] = i + 1;
      }
    }
  }
}

uint8_t Pet::homeRoom(uint8_t cat) const {
  const uint8_t mother = _house.mothers[cat], father = _house.fathers[cat];
  if (stage(cat) != Stage::Kitten || (!mother && !father)) return cat;
  if (!mother || !father) return max(mother, father) - 1;
  const uint32_t handoffs = _house.cats[cat].ageMinutes / (24 * 60) + _house.startsWithFather[cat];
  return (handoffs % 2 ? father : mother) - 1;
}

uint8_t Pet::occupiedRooms() const {
  uint8_t rooms = 0;
  for (uint8_t i = 0; i < count(); ++i) if (homeRoom(i) == i) ++rooms;
  return rooms;
}

bool Pet::needsVet(uint8_t cat) const {
  return sick(cat) && _house.careMinute - _house.sickSince[cat] >= VET_AFTER_MINUTES;
}

bool Pet::treat(bool vet) {
  const uint8_t cat = selected();
  const uint16_t cost = vet ? VET_PRICE : MEDICINE_PRICE;
  if (!sick(cat) || (!vet && needsVet(cat)) || coins() < cost) return false;
  const Household previous = _house;
  spendCoins(cost);
  _house.sickSince[cat] = 0;
  _house.nextIllness[cat] = _house.careMinute + WEEK_MINUTES + random(1440);
  add(active().stats.health, vet ? 450 : 250);
  return commit(previous);
}

void Pet::updateCare() {
  const time_t stamp = time(nullptr);
  if (stamp >= 1700000000) {
    const uint32_t utc = stamp / 60;
    if (_house.lastUtcMinute && utc > _house.lastUtcMinute + 1) {
      const uint32_t offline = utc - _house.lastUtcMinute - 1;
      _house.careMinute += offline;
      for (uint8_t i = 0; i < count(); ++i) _house.cats[i].ageMinutes += offline;
    }
    _house.lastUtcMinute = utc;
  } else {
    // While waiting for Wi-Fi, count powered minutes without counting them again at sync.
    if (_house.lastUtcMinute) ++_house.lastUtcMinute;
  }
  for (uint8_t i = 0; i < count(); ++i) {
    if (!sick(i) && _house.nextIllness[i] && _house.careMinute >= _house.nextIllness[i]) {
      _house.sickSince[i] = _house.careMinute;
      changed();
    }
    if (sick(i)) add(_house.cats[i].stats.health, rate(-ILLNESS_HEALTH_LOSS, drainPercent(careDrain()), _house.careMinute));
  }
}

uint16_t Pet::price(Purchase item) {
  switch (item) {
    case Purchase::Laser: return 48;
    case Purchase::Perch: return 65;
    case Purchase::Adopt: return 450;
    case Purchase::Feather: return 38;
    case Purchase::Ball: return 30;
  }
  return 0;
}

bool Pet::owns(Purchase item) const {
  if (item == Purchase::Adopt) return count() >= MAX_CATS;
  return _house.purchases & (1 << static_cast<uint8_t>(item));
}

uint8_t Pet::gameCoins(uint8_t score, bool bugHunt) {
  return min(bugHunt ? 3 : 4, score / (bugHunt ? 3 : 4));
}

void Pet::rewardBugHunt(uint8_t catches) {
  rewardGame(gameCoins(catches, true));
}

void Pet::rewardFishCatch(uint8_t fish) {
  rewardGame(gameCoins(fish, false));
}

void Pet::rewardBoardGame(bool puzzle) {
  rewardGame(puzzle ? 4 : 3);
}

void Pet::rewardDuoGame(uint8_t other) {
  if (other == selected() || other >= count()) return;
  finishVisit(other, Social::Play);
  for (uint8_t cat : {selected(), other}) addCare(_house.cats[cat].stats.fun, PLAY_FUN);
  rewardGame(4);
}

void Pet::rewardGame(uint8_t coins) {
  if (!coins) return;
  _house.coins = min(9999, int(_house.coins) + coins);
  changed();
}

uint8_t Pet::price(Decor item) {
  constexpr uint8_t prices[] = {65, 36, 30, 52, 44, 56, 38, 42, 74, 48, 36, 54};
  return prices[static_cast<uint8_t>(item)];
}

uint8_t Pet::price(Outfit item) {
  constexpr uint8_t prices[] = {0, 30, 38, 46, 54, 68, 58};
  return prices[static_cast<uint8_t>(item)];
}

bool Pet::ownsDecor(uint8_t room, Decor item) const {
  const auto i = static_cast<uint8_t>(item);
  return (i < 8 ? _house.decor[room] : _house.extraOwned[room]) & (1 << (i % 8));
}

bool Pet::decorPlaced(uint8_t room, Decor item) const {
  const auto i = static_cast<uint8_t>(item);
  return (i < 8 ? _house.placedDecor[room] : _house.extraPlaced[room]) & (1 << (i % 8));
}

uint8_t Pet::decorPosition(uint8_t room, Decor item) const {
  constexpr uint8_t initial[] = {104, 120, 208, 64, 171, 205, 181, 24, 205, 47, 78, 157};
  const auto i = static_cast<uint8_t>(item);
  const uint8_t saved = i < 8 ? _house.decorX[room][i] : _house.extraX[room][i - 8];
  return saved ? saved : initial[i];
}

bool Pet::setDecor(uint8_t room, Decor item, uint8_t x, bool placed) {
  const auto i = static_cast<uint8_t>(item);
  const uint8_t bit = 1 << (i % 8);
  const Household old = _house;
  uint8_t& owned = i < 8 ? _house.decor[room] : _house.extraOwned[room];
  uint8_t& installed = i < 8 ? _house.placedDecor[room] : _house.extraPlaced[room];
  if (!(owned & bit)) {
    if (!placed || coins() < price(item)) return false;
    spendCoins(price(item));
    owned |= bit;
  }
  if (placed) {
    installed |= bit;
    (i < 8 ? _house.decorX[room][i] : _house.extraX[room][i - 8]) = x;
  } else installed &= ~bit;
  return commit(old);
}

bool Pet::ownsOutfit(Outfit item) const {
  return item == Outfit::None || (_house.wardrobe & (1 << static_cast<uint8_t>(item)));
}

bool Pet::setOutfit(Outfit item) {
  const Household old = _house;
  if (!ownsOutfit(item)) {
    if (coins() < price(item)) return false;
    spendCoins(price(item));
    _house.wardrobe |= 1 << static_cast<uint8_t>(item);
  }
  _house.outfits[_house.selected] = item;
  if (save()) { ++_revision; return true; }
  _house = old;
  return false;
}

bool Pet::buy(Purchase item) {
  const auto cost = price(item);
  if (item == Purchase::Adopt || !cost || owns(item) || coins() < cost) return false;
  Household previous = _house;
  spendCoins(cost);
  _house.purchases |= 1 << static_cast<uint8_t>(item);
  if (!save()) {
    _house = previous;
    return false;
  }
  ++_revision;
  return true;
}

void Pet::update() {
  uint32_t now = millis();
  while (now - _lastMinute >= SIM_MINUTE_MS) {
    _lastMinute += SIM_MINUTE_MS;
    if (needsProfile()) continue;
    for (uint8_t i = 0; i < _house.count; ++i) {
      const int fade = rate(_house.cats[i].sleeping ? -LOVE_DECAY_ASLEEP : -LOVE_DECAY_AWAKE,
                            drainPercent(careDrain()), _house.careMinute);
      _house.affection[i] = max(0, int(_house.affection[i]) + fade);
      simulateMinute(_house.cats[i], _house.affection[i]);
    }
    ++_house.careMinute;
    updateCare();
    changed();
  }
}

void Pet::simulateMinute(Saved& cat, uint8_t love) {
  PetStats& st = cat.stats;
  const uint8_t drain = drainPercent(careDrain()), gain = gainPercent(careGain());
  cat.ageMinutes++;

  if (cat.sleeping) {
    add(st.food, rate(-FOOD_DECAY_ASLEEP, drain, _house.careMinute));
    add(st.fun, rate(-FUN_DECAY_ASLEEP, drain, _house.careMinute));
    const int16_t restore = cat.sleeping == DOZED ? ENERGY_GAIN_NAP : cat.sleeping == WHIM ? ENERGY_GAIN_WHIM : ENERGY_GAIN_ASLEEP;
    add(st.energy, rate(restore, gain, _house.careMinute));
    // Wakes up by itself: from exhaustion once it has the edge off, from a whim nap at random,
    // and from bed once rested, though not before morning.
    if (cat.sleeping == DOZED ? st.energy >= NAP_WAKE_ENERGY :
        cat.sleeping == WHIM ? st.energy >= kMax || random(WHIM_WAKE_CHANCE) == 0 :
        st.energy >= kMax && !nightTime()) cat.sleeping = AWAKE;
  } else {
    add(st.food, rate(-FOOD_DECAY_AWAKE, drain, _house.careMinute));
    add(st.fun, rate(-FUN_DECAY_AWAKE, drain, _house.careMinute));
    add(st.energy, rate(-ENERGY_DECAY_AWAKE, drain, _house.careMinute));
    if (st.energy <= 30) cat.sleeping = DOZED;     // falls asleep from exhaustion
    else if (st.energy < 800 && random(WHIM_NAP_CHANCE) == 0) cat.sleeping = WHIM;
  }

  bool critical = st.food < 200 || st.fun < 150 || st.energy < 100 || love < 15;
  bool fine = st.food > 500 && st.fun > 500 && st.energy > 400 && love > 50;
  if (critical) add(st.health, rate(-HEALTH_LOSS, drain, _house.careMinute));
  else if (fine) add(st.health, rate(HEALTH_GAIN, gain, _house.careMinute));

}

Reaction Pet::feed() {
  if (active().sleeping) return Reaction::Snore;
  if (active().stats.food > 900) return Reaction::NotHungry;
  if (coins() < MEAL_PRICE) return Reaction::NoCoins;
  const Household old = _house;
  spendCoins(MEAL_PRICE);
  addCare(active().stats.food, FEED_FOOD);
  addCare(active().stats.energy, FEED_ENERGY);
  if (!save()) {
    _house = old;
    return Reaction::SaveFailed;
  }
  ++_revision;
  return Reaction::Eat;
}

Reaction Pet::play(uint8_t score) {
  if (!score) return Reaction::None;
  const int progress = min(3, int(score));
  addCare(active().stats.fun, PLAY_FUN * progress / 3);
  addCare(active().stats.energy, -PLAY_ENERGY * progress / 3);
  addCare(active().stats.food, -PLAY_FOOD * progress / 3);
  changed();
  return Reaction::Play;
}

void Pet::startGame(uint8_t cat) {
  if (cat >= count()) return;
  Saved& playing = _house.cats[cat];
  playing.sleeping = false;
  addCare(playing.stats.energy, -30);
  addCare(playing.stats.food, -15);
  changed();
}

Reaction Pet::pet() {
  if (active().sleeping) return Reaction::Snore;
  uint32_t now = millis();
  if (now - _lastPet[_house.selected] < PET_COOLDOWN_MS) return Reaction::Purr;  // still purring, no extra bonus
  _lastPet[_house.selected] = now;
  auto& love = _house.affection[_house.selected];
  love = min(100, int(love) + 1);
  changed();
  return Reaction::Purr;
}

Reaction Pet::brush() {
  if (active().sleeping) return Reaction::Snore;
  if (millis() - _lastPet[_house.selected] < PET_COOLDOWN_MS) return Reaction::None;
  return pet();
}

void Pet::fulfillWish(uint8_t cat) {
  auto& love = _house.affection[cat];
  love = min(100, int(love) + 2);
  changed();
}

Reaction Pet::toggleSleep() {
  active().sleeping = active().sleeping ? AWAKE : TUCKED_IN;
  changed();
  return active().sleeping ? Reaction::FellAsleep : Reaction::WokeUp;
}

Stage Pet::stage() const { return stage(_house.selected); }

Stage Pet::stage(uint8_t cat) const {
  if (_house.cats[cat].ageMinutes < AGE_YOUNG_MIN) return Stage::Kitten;
  if (_house.cats[cat].ageMinutes < AGE_ADULT_MIN) return Stage::Young;
  return Stage::Adult;
}

Mood Pet::mood() const {
  const PetStats& st = active().stats;
  if (active().sleeping) return Mood::Sleeping;
  if (sick(selected()) || st.health < 300) return Mood::Sick;
  int avg = (st.food + st.fun + st.energy) / 3;
  if (avg > 650 && st.fun > 500) return Mood::Happy;
  if (avg < 350 || st.fun < 250) return Mood::Sad;
  return Mood::Ok;
}

Attention Pet::attention(uint8_t cat) const {
  const Saved& pet = _house.cats[cat];
  if (sick(cat)) return Attention::Sick;
  if (pet.stats.health < 300) return Attention::LowHealth;
  if (pet.stats.food < 200) return Attention::Hungry;
  if (pet.stats.energy < 150 && !pet.sleeping) return Attention::Tired;
  if (pet.stats.fun < 200) return Attention::Bored;
  return Attention::None;
}

bool Pet::needsAttention() const {
  for (uint8_t cat = 0; cat < count(); ++cat) {
    if (attention(cat) != Attention::None) return true;
  }
  return false;
}

void Pet::changed() {
  _revision++;
  _dirty = true;
}

void Pet::saveIfDue() {
  if (_dirty && millis() - _lastSave >= SAVE_INTERVAL_MS) save();
}

// Writing flash blocks for 10-60 ms, so a task on core 0 does it. save() copies the household
// under the lock and wakes the task, which writes the newest copy; an older copy never lands
// after a newer one.
bool Pet::save() {
  _lastSave = millis();
  _dirty = false;
  if (testMode()) return true;
  static_assert(sizeof(Household) <= sizeof(saveCopy), "saveCopy is too small");
  xSemaphoreTake(saveLock, portMAX_DELAY);
  memcpy(saveCopy, &_house, sizeof(Household));
  saveSize = sizeof(Household);
  saveQueued = true;
  xSemaphoreGive(saveLock);
  xTaskNotifyGive(saveTask);
  return true;
}

void Pet::saveNow() {
  if (_dirty) save();
  // Wait for the write, since a restart follows.
  for (uint32_t start = millis(); (saveQueued || saveBusy) && millis() - start < 2000;) delay(5);
}
