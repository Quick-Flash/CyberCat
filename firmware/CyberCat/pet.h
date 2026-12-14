// CyberCat - pet simulation and persistence (no drawing code here)
#pragma once
#include "config.h"
#include <stddef.h>

enum class Attention : uint8_t { None, Sick, LowHealth, Hungry, Bored, Tired };
enum class Stage : uint8_t { Kitten, Young, Adult };
enum class Mood : uint8_t { Happy, Ok, Sad, Sick, Sleeping };

// Outcome of a player action, used by the UI to pick an animation
enum class Reaction : uint8_t { None, Eat, NotHungry, Play, TooTired, Purr, Snore, FellAsleep, WokeUp, NoCoins, SaveFailed };

struct PetStats {
  int16_t food;
  int16_t fun;
  int16_t energy;
  int16_t health;
};

enum class Purchase : uint8_t { Laser, Perch, Adopt, Feather, Ball };
enum class Gender : uint8_t { Female, Male };
enum class Coat : uint8_t { Ginger, Lilac, Gray, Cream, Tuxedo, Calico, SealPoint, Black, Snow, Chocolate, Silver, Blue, Count };
enum class BodyType : uint8_t { Classic, Slim, Stocky, Fluffy, Count };
enum class EarType : uint8_t { Pointed, Tall, Round, Folded, Count };
enum class BellyType : uint8_t { Natural, Solid, Bib, Spotted, Round, Count };
struct CatFeatures {
  BodyType body = BodyType::Classic;
  EarType ears = EarType::Pointed;
  BellyType belly = BellyType::Natural;
};
enum class Social : uint8_t { None, Play, Squabble };
enum class Decor : uint8_t { Perch, Rug, Plant, Bed, Post, Lamp, Picture, PottedPlant, Drawers, Fern, Succulent, Flowers, Count };
enum class Outfit : uint8_t { None, Bandana, Bow, Scarf, Bell, Vest, Cap, Count };

class Pet {
 public:
  void begin();          // load from flash or start a new kitten
  bool reset();          // clear the household and save fresh setup
  void update();         // call every loop; advances the simulation clock
  void saveIfDue();
  void saveNow();  // before a restart: saves and waits for the write
#if CYBERCAT_TEST_BUILD
  bool beginTest();
  bool testMode() const { return _testMode; }
  enum class TestStat : uint8_t { Food, Fun, Energy, Health, Love };
  void changeTestStat(TestStat stat, int delta);
  void setTestAge(Stage stage);
  void changeTestAge(int days);
  void setTestIllness(bool ill, bool needsVet = false);
  bool addTestCat(Gender gender);
  enum class TestRelationship : uint8_t { Friends, Pair, Kitten };
  const char* testRelationship(uint8_t other, TestRelationship action);
#else
  constexpr bool testMode() const { return false; }
#endif

  Reaction feed();
  Reaction play();
  void startGame(uint8_t cat);
  Reaction pet();
  Reaction brush();
  void fulfillWish() { fulfillWish(selected()); }
  void fulfillWish(uint8_t cat);
  Reaction toggleSleep();

  static constexpr size_t NAME_CAPACITY = 11;
  static constexpr uint8_t MEAL_PRICE = 8, RENAME_PRICE = 35;
  static constexpr uint8_t MAX_CATS = 8;
  static constexpr uint16_t ROOM_PRICE = 240, MEDICINE_PRICE = 20, VET_PRICE = 55;
  uint8_t count() const { return _house.count; }
  bool needsProfile() const { return !_house.profileReady; }
  bool roomReady() const { return _house.spareRoom; }
  bool buyRoom();
  bool createCat(const char* name, Coat coat, Gender gender, CatFeatures features = {});
  struct ShelterCat {
    const char* name;
    Coat coat;
    Gender gender;
    bool adult;
  };
  static constexpr uint8_t SHELTER_COUNT = 3;
  uint32_t shelterDay() const;
  static ShelterCat shelterCat(uint32_t day, uint8_t slot);
  bool shelterAvailable(uint32_t day, uint8_t slot) const;
  bool adopt(uint32_t day, uint8_t slot);
  bool canRehome(uint8_t cat) const;
  bool rehome(uint8_t cat);
  Coat coat(uint8_t cat) const { return _house.coats[cat]; }
  CatFeatures features(uint8_t cat) const { return _house.features[cat]; }
  static CatFeatures defaultFeatures(Coat coat);
  uint8_t homeRoom(uint8_t cat) const;
  uint8_t occupiedRooms() const;
  uint8_t roomColor(uint8_t room) const { return _house.roomColors[room]; }
  bool setRoomColor(uint8_t room, uint8_t color);
  uint8_t careDrain() const { return _house.careDrain; }
  uint8_t careGain() const { return _house.careGain; }
  bool setCare(uint8_t drain, uint8_t gain);
  static constexpr uint8_t ROOM_COLORS = 6;
  static constexpr uint8_t CARE_LEVELS = 5;
  static uint8_t drainPercent(uint8_t level);
  static uint8_t gainPercent(uint8_t level);
  Gender gender(uint8_t cat) const { return _house.genders[cat]; }
  int partner(uint8_t cat) const { return int(_house.partners[cat]) - 1; }
  bool sick(uint8_t cat) const { return _house.sickSince[cat] != 0; }
  bool needsVet(uint8_t cat) const;
  bool treat(bool vet);
  const char* name(uint8_t cat) const { return _house.names[cat]; }
  uint32_t catId(uint8_t cat) const { return _house.catIds[cat]; }
  bool rename(const char* name);
  uint8_t selected() const { return _house.selected; }
  bool hasCompanion() const { return _house.count > 1; }
  void select(uint8_t cat);
  uint8_t affection() const { return affection(selected()); }
  uint8_t affection(uint8_t cat) const { return _house.affection[cat]; }
  void annoy(uint8_t loveLoss = 2);
  // Minutes spent over a phone limit: every cat loses love.
  void phoneSulk(uint32_t minutes);
  void cheer(uint8_t loveGain);
  void toyPlay();  // a pounce at the laser or feather
  Social meet(uint8_t other, uint8_t roll) const;
  void finishVisit(uint8_t other, Social action);
  int8_t bond(uint8_t a, uint8_t b) const { return _house.bonds[a][b]; }
  const char* relationshipLabel(uint8_t cat, uint8_t other) const;
  bool sleeping(uint8_t cat) const { return _house.cats[cat].sleeping; }
  Stage stage(uint8_t cat) const;
  uint16_t coins() const { return testMode() ? 9999 : _house.coins; }
  void rewardBugHunt(uint8_t catches);
  void rewardFishCatch(uint8_t fish);
  void rewardBoardGame(bool puzzle);
  void rewardDuoGame(uint8_t other);
  static uint8_t gameCoins(uint8_t score, bool bugHunt);
  bool ownsDecor(uint8_t room, Decor item) const;
  bool decorPlaced(uint8_t room, Decor item) const;
  uint8_t decorPosition(uint8_t room, Decor item) const;
  bool setDecor(uint8_t room, Decor item, uint8_t x, bool placed);
  bool ownsOutfit(Outfit item) const;
  Outfit outfit(uint8_t cat) const { return _house.outfits[cat]; }
  bool setOutfit(Outfit item);
  static uint8_t price(Decor item);
  static uint8_t price(Outfit item);
  bool owns(Purchase item) const;
  bool buy(Purchase item);
  static uint16_t price(Purchase item);

  const PetStats& stats() const { return stats(selected()); }
  const PetStats& stats(uint8_t cat) const { return _house.cats[cat].stats; }
  bool     sleeping() const { return active().sleeping; }
  uint32_t ageMinutes() const { return active().ageMinutes; }
  Stage    stage() const;
  Mood     mood() const;
  Attention attention(uint8_t cat) const;
  bool needsAttention() const;
  // Bumped whenever something visible changes, so the UI can redraw lazily
  uint32_t revision() const { return _revision; }

 private:
  // Stored verbatim in NVS; bump kVersion if the layout changes
  struct Saved {
    uint8_t  version;
    uint8_t  sleeping;  // AWAKE, TUCKED_IN (put to bed), or DOZED (fell asleep alone)
    uint16_t reserved;  // Former Pounce XP slot. Keep the saved layout intact.
    uint32_t ageMinutes;
    PetStats stats;
  };
  static constexpr uint8_t kVersion = 2;

  struct LegacyHousehold {
    uint8_t version = 5;
    uint8_t count = 1;
    uint8_t selected = 0;
    uint8_t purchases = 0;
    uint16_t coins = 0;
    Saved cats[2]{};
    char names[2][NAME_CAPACITY]{};
    uint8_t affection[2] = {70, 70};
    int8_t bond = 0;
    uint8_t decor[2]{};
    uint8_t wardrobe = 0;
    Outfit outfits[2]{};
    uint8_t placedDecor[2]{};
    uint8_t decorX[2][5]{};
  };
  static_assert(offsetof(LegacyHousehold, bond) == 64, "Keep the v1/v2 save prefix intact");
  template <size_t Slots, size_t DecorSlots>
  struct HouseholdData {
    uint8_t version = 10;
    uint8_t count = 1, selected = 0, purchases = 0;
    uint16_t coins = 0;
    Saved cats[Slots]{};
    char names[Slots][NAME_CAPACITY]{};
    uint8_t affection[Slots] = {70, 70, 70, 70};
    uint8_t decor[Slots]{}, wardrobe = 0;
    Outfit outfits[Slots]{};
    uint8_t placedDecor[Slots]{};
    uint8_t decorX[Slots][DecorSlots]{};
    bool profileReady = false, spareRoom = false;
    Coat coats[Slots]{};
    Gender genders[Slots]{};
    uint8_t partners[Slots]{}, ancestors[Slots]{};
    int8_t bonds[Slots][Slots]{};
    uint32_t careMinute = 1, lastUtcMinute = 0;
    uint32_t nextIllness[Slots]{}, sickSince[Slots]{};
    uint32_t adoptedDay = 0;
    uint8_t adoptedSlots = 0;
  };
  using LegacyV7 = HouseholdData<4, 5>;
  struct LegacyV8 : HouseholdData<MAX_CATS, 5> {
    uint8_t mothers[MAX_CATS]{}, fathers[MAX_CATS]{};
  };
  struct LegacyV9 : HouseholdData<MAX_CATS, 8> {
    uint8_t mothers[MAX_CATS]{}, fathers[MAX_CATS]{};
    uint8_t roomColors[MAX_CATS]{};
    uint8_t careDrain = 2, careGain = 3;  // 50% drain is the default
  };
  struct LegacyV10 : LegacyV9 {
    uint8_t extraOwned[MAX_CATS]{}, extraPlaced[MAX_CATS]{};
    uint8_t extraX[MAX_CATS][static_cast<uint8_t>(Decor::Count) - 8]{};
    bool startsWithFather[MAX_CATS]{};
    uint8_t litters[MAX_CATS]{};  // Number of kittens born to each permanent partner.
  };
  struct LegacyV11 : LegacyV10 {
    uint8_t retainedKin[MAX_CATS]{}, retainedSiblings[MAX_CATS]{};
  };
  struct LegacyV12 : LegacyV11 {
    CatFeatures features[MAX_CATS]{};
  };
  static constexpr uint8_t HOUSE_VERSION = 13;
  struct Household : LegacyV12 {
    Household() { version = HOUSE_VERSION; }
    uint32_t catIds[MAX_CATS]{};
    uint32_t nextCatId = 1;
  };
  void initDrawers();
  void inferLitters();
  template <size_t Slots, size_t DecorSlots>
  void migrateHouse(const HouseholdData<Slots, DecorSlots>& previous);
  void addCare(int16_t& stat, int delta);
  static int rate(int delta, uint8_t percent, uint32_t minute);
  void inferParents();
  void updateCare();
  void rewardGame(uint8_t coins);
  void addKitten(uint8_t a, uint8_t b);
  uint8_t addShelterCat(const ShelterCat& listing);
  bool siblings(uint8_t a, uint8_t b) const;
  bool related(uint8_t a, uint8_t b) const;
  bool eligibleCouple(uint8_t a, uint8_t b) const;
  void spendCoins(uint16_t cost) { if (!testMode()) _house.coins -= cost; }
  bool commit(const Household& previous);
  Saved& active() { return _house.cats[_house.selected]; }
  const Saved& active() const { return _house.cats[_house.selected]; }
  static Saved kitten();
  void simulateMinute(Saved& cat);
  void changed();
  bool save();

  Household _house{};
  uint32_t _lastMinute = 0;
  uint32_t _lastSave = 0;
  uint32_t _sulkMinutes = 0;  // phone minutes not yet worth a point of love
  uint32_t _lastPet[MAX_CATS]{};
#if CYBERCAT_TEST_BUILD
  bool     _testMode = false;
#endif
  bool     _dirty = false;
  uint32_t _revision = 0;
};
