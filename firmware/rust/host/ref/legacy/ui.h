// CyberCat - screen layout, animations and touch handling
#pragma once
#include "display.h"
#include "pet.h"

struct CatPose;
struct RoomFrame;
// Draws the 96×96 portrait; top skips that many rows, for rendering in strips.
void renderCatPortrait(lgfx::LovyanGFX& target, const Pet& pet, uint8_t cat, int top = 0);

class Ui {
 public:
  Ui(LGFX& lcd, Pet& pet, void (*configureWiFi)(), void (*recalibrateTouch)(), void (*clearDeviceSettings)())
    : _lcd(lcd), _pet(pet), _stage(&lcd), _configureWiFi(configureWiFi), _recalibrateTouch(recalibrateTouch), _clearDeviceSettings(clearDeviceSettings) {}
  void begin();
  void update();  // call every loop
  void logIdleStatus() const;

 private:
  enum class Mode : uint8_t { Play, BugHunt, Options, Shop, Name, Rooms, Items, Stats, ConfirmReset, Invite, Games, FishCatch, Maze, ToyPuzzle, YarnRally, TreatTeam, Care, Paint, PlaceDecor, Profile, Clinic, InviteGuest, Shelter, Rehome, ConfirmRehome, Backlight, Test, AppDownload };
  enum class Hit : int8_t { None = -1, Feed, PlayBtn, Sleep, Cat, OtherCat, Header, Yes, No,
                            Options, WiFi, Calibrate, Reset, Shop, Rooms, Items, Perch, Back, Stats, Post, Care, Light, Shade, Backlight, ClockFormat, Test, AppDownload };
  enum class LaserMood : uint8_t { Watch, Stalk, Ignore, Annoyed };
  enum class Tool : uint8_t { Hands, Brush, Laser, Feather, Ball };
  enum class Wish : uint8_t { None, Brush, Play, Perch, Nap, Pet, Visit, Bright, Dark, Ball, Clothes, Feather, Laser, PlayWithCat, RemoveClothes, Bandana, Bow, Scarf, Bell, Vest, Cap };
  enum class ShopTab : uint8_t { Toys, Furniture, Clothes, Services };

  void redrawAll();
  void drawHeader(bool force);
  void drawClock(bool force);
  struct IdleClockLayout { float progress, size; int x, y; char text[6]; const char* period; };
  IdleClockLayout idleClockLayout(uint32_t now) const;
  void frameIdleClock(uint32_t now);
  void drawIdleClock(uint32_t now) const;
  void drawRoomHud(uint32_t now) const;
  void placeNameTag(uint8_t cat, int x, int y);
  void layoutRoomNames(int activeX);
  void drawCatName(uint8_t cat) const;
  void drawRoomNames() const;
  void trackFeedback(uint32_t now);
  void drawAppDownload();
  void drawOptions(const char* message = nullptr);
#if CYBERCAT_TEST_BUILD
  void drawTest(const char* message = nullptr);
  void pressTest(int x, int y);
#endif
  void drawBacklight(bool full = false, bool saveFailed = false);
  void drawCare();
  void drawPaint(const char* message = nullptr);
  void drawShop(const char* message = nullptr);
  void drawPlacement(const char* message = nullptr);
  void renderPlacement();
  void movePlacement(int x);
  void pressPlacement(int x, int y);
  bool showsDecor(Decor item) const;
  int decorX(Decor item) const;
  int perchX() const { return decorX(Decor::Perch); }
  void drawRooms();
  int roomEntries(int8_t* entries) const;
  int residentKitten(uint8_t room) const;
  void drawGames(bool refused = false);
  void startGame(Mode game, uint32_t now);
  void drawFishCatch(uint32_t now);
  void drawYarnRally(uint32_t now);
  enum class DuoPhase : uint8_t { Ready, Playing, Won, Lost };
  enum class DuoDifficulty : uint8_t { Easy, Normal, Hard };
  void drawDuoDifficulty() const;
  bool pressDuoDifficulty(int x, int y);
  DuoDifficulty duoDifficulty() const;
  int treatFallMs() const;
  void drawDuoButtons(DuoPhase phase);
  void drawTreatTeam(uint32_t now);
  void pressTreatTeam(int x, int y, uint32_t now);
  void serveTreats(uint32_t now);
  void updateTreatTeam(uint32_t now);
  void pressYarnRally(int x, int y, uint32_t now);
  struct RallyBall {
    bool right = true;
    uint32_t flightAt = 0;
    uint16_t duration = 0;
    int fromX = 0, fromY = 0;
  };
  int rallyBallCount() const;
  int rallyFlightMs() const;
  float rallyHitWindow() const;
  void serveRallyBall(int id, bool right, uint32_t at);
  void updateYarnRally(uint32_t now);
  static float rallyProgress(const RallyBall& ball, uint32_t now);
  void rallyBallPosition(int id, float progress, int& x, int& y) const;
  void finishFishCatch();
  void startBoardGame(uint32_t now);
  void drawBoardGame(uint32_t now);
  struct BoardGeometry { int width, height, tile, left; };
  BoardGeometry boardGeometry() const;
  uint32_t boardStepMs() const;
  uint8_t mazeLight(int x, int y, int cat) const;
  void fleeMouse();
  void moveBoardCat(int x, int y, uint32_t now);
  void drawShelter(const char* message = nullptr);
  void drawRehome();
  void drawRehomeConfirm(const char* message = nullptr);
  int rehomeEntry(int index) const;
  void finishRehome(uint8_t cat);
  void settlePlayReward(uint8_t score);
  void drawItems();
  void drawCatStats();
  void enterRoom(uint8_t cat, int guest = -1);
  void drawProfile(bool full = false, const char* message = nullptr);
  void drawClinic(const char* message = nullptr);
  void openName(Mode returnTo);
  void drawName();
  void drawNameEntry(const char* message = nullptr);
  void pressMenu(int x, int y);
  void drawStats(bool force);
  void drawButtons();
  void drawButton(int i, bool pressed);
  void drawConfirm(const char* message = nullptr);
  void renderStage();
  void drawRoomFrame(const RoomFrame& frame) const;
  // Runs draw once per strip of the screen area starting at screenY, each into the strip buffer.
  template <typename Draw> void present(int screenY, int height, Draw draw) const;
  void drawRoom(float darkness) const;
  int windowX() const;
  int wallLightX() const;
  float roomDarkness(float outdoors, float shadePosition) const;
  void drawBubble(int x, int y, Reaction what) const;
  void drawBugHunt(uint32_t now);
  void drawGarden() const;
  void spawnBugs(uint32_t now);
  bool targetBug(int x, int y, uint32_t now);
  void rewardHunt();
  void finishHunt();
  void selectCompanion();
  void aimLaser(int x, int y);
  void updateLaser(uint32_t now, bool asleep);
  void releaseLaser();
  void goToPerch();
  void goToPost();
  void useTool(int x, int y, bool first);
  void petCat();
  // toy: the feather and laser, which steer the cat around; they tire it far more slowly than
  // petting or brushing, and never anger it.
  bool allowInteraction(int x, bool toy = false);
  static constexpr int TOY_BOTHER_DISTANCE = 48;  // px from the cat
  bool needsBreak(uint8_t cat, uint32_t now) const;
  void startBreak(int x, uint32_t now);
  void updateBall(uint32_t now, uint32_t elapsed);
  void drawRoomBall(uint32_t now, int catX, int catFloor, const CatPose& pose) const;
  void updateWish(uint32_t now);
  static Wish outfitWish(Outfit outfit);
  void fulfillWish(Wish wish);
  void fulfillPlayWithCat(uint8_t other);
  void updateSocial(uint32_t now, bool busy);
  void stopSocial(uint32_t now);

  void handleTouch();
  Hit  hitTest(int x, int y) const;
  void onPress(Hit hit);
  void react(Reaction r);
  void updateBacklight();
  void updateLed();

  LGFX&       _lcd;
  Pet&        _pet;
  // Drawn a strip at a time (see present), so drawing may run several times per frame.
  mutable LGFX_Sprite _stage;
  static constexpr int STRIP_ROWS = 50;
  uint8_t* _strips[2] = {};  // each W × STRIP_ROWS RGB565 pixels, DMA capable
  void (*_configureWiFi)();
  void (*_recalibrateTouch)();
  void (*_clearDeviceSettings)();

  Mode     _mode = Mode::Play;
#if CYBERCAT_TEST_BUILD
  uint8_t  _testTab = 0, _testOther = 0;
#endif
  uint32_t _seenRevision = 0;
  uint32_t _phoneSince = 0, _overSince = 0;
  uint32_t _grudgeUntil = 0;  // cats keep sulking after the phone is put down
  bool sulking() const;
  void holdGrudge(uint32_t ms, uint32_t now);
  void easeGrudge(uint32_t ms, uint32_t now);
  uint32_t _proudUntil = 0;  // a good app's goal was met on the phone
  static constexpr uint32_t PROUD_MS = 2 * 60 * 1000UL;
  static constexpr uint8_t GOAL_LOVE = 15;
  bool     _shownSick = false;
  int8_t   _shownPct[5] = {-1, -1, -1, -1, -1};
  char     _shownHeader[24] = "";
  bool     _clock12Hour = false;
  int      _shownMinute = -2;
  uint32_t _lastClockCheck = 0;
  uint32_t _idleClockAt = 0;
  uint32_t _idleClockExitAt = 0;
  float    _idleClockExitFrom = 1;
  bool     _idleClockFramed = false;
  uint8_t  _feedbackCat = 255;
  int      _lastEnergy = 0;
  int      _lastLove = 0;
  int      _energyDelta = 0;
  int      _loveDelta = 0;
  uint32_t _feedbackAt = 0;
  bool     _shownSleeping = false;
  Mode     _nameReturn = Mode::Options;
  ShopTab  _shopTab = ShopTab::Toys;
  uint8_t  _furniturePage = 0;
  Decor    _placingDecor = Decor::Perch;
  int      _decorPreviewX = 104;
  struct FallingItem {
    uint32_t born = 0;
    int x = 0;
    bool boot = false;
  };
  FallingItem _falling[4];
  uint32_t _nextDrop = 0, _fishFrame = 0, _fishStunUntil = 0;
  uint8_t  _fishScore = 0;
  int      _fishTarget = 120;
  struct Rally {
    DuoPhase phase = DuoPhase::Ready;
    uint8_t other = 0, hits = 0, misses = 0;
    RallyBall balls[2]{};
    uint32_t hitAt[2]{};
  } _rally;
  DuoDifficulty _duoDifficulty[2] = {DuoDifficulty::Normal, DuoDifficulty::Normal};
  struct TreatTeam {
    DuoPhase phase = DuoPhase::Ready;
    uint8_t other = 0, caught = 0, missed = 0, wave = 0;
    uint8_t lanes = 0, chicken = 0, firstLane = 0;
    uint8_t caughtLanes = 0;
    bool swapped = false, swapping = false;
    uint32_t dropAt[2]{}, swapAt = 0, resolvedAt[2]{};
  } _treats;
  static constexpr int MAZE_W = 15, MAZE_H = 11;
  char     _board[MAZE_H][MAZE_W]{};
  bool     _mazeSeen[MAZE_H][MAZE_W]{};
  int16_t  _mouseTile = -1;
  int16_t  _mouseRun[4]{};
  uint8_t  _mouseRunLength = 0, _mouseBursts = 0;
  bool     _toyHoldStopped = false;
  int8_t   _toyRollingTo = -1;
  struct ToyMove { int8_t cat; bool pushed; };
  ToyMove  _toyUndo[64];
  uint8_t  _toyUndoCount = 0;
  int8_t   _mazeLayout = -1, _toyLayout = -1;
  int16_t  _queuedTile = -1;
  bool     _boardMirror = false;
  int16_t  _boardCat = 0, _boardFrom = 0;
  uint32_t _boardMoveAt = 0, _boardCompleteAt = 0, _boardBlockedUntil = 0, _boardOpenedAt = 0;
  uint32_t _shelterDay = 0;
  int8_t   _shelterSelection = -1;
  uint8_t  _rehomePage = 0, _rehomeCat = 0;
  int8_t   _percentMeter = -1;
  uint32_t _percentUntil = 0;
  char     _nameDraft[Pet::NAME_CAPACITY]{};
  uint8_t  _roomCat = 0;
  bool     _roomLight[Pet::MAX_CATS]{}, _roomShade[Pet::MAX_CATS]{};
  uint8_t  _roomsPage = 0;
  bool     _familyRoom = true;
  uint8_t  _otherCat = 0;
  Coat     _draftCoat = Coat::Ginger;
  CatFeatures _draftFeatures{};
  Gender   _draftGender = Gender::Female;
  bool     _creatingCat = false;
  uint8_t  _hostDraft = 0;
  bool     _visiting = false;
  struct NameTag { int x = 0; int y = 0; int width = 0; } _nameTags[Pet::MAX_CATS];
  Social   _social = Social::None;
  uint32_t _familyNoticeAt = 0;
  bool     _birthNotice = false;
  uint32_t _socialAt = 0;
  uint32_t _nextSocialAt = 0;
  float    _socialFrom = 0;
  float    _socialOtherFrom = 0;
  int      _socialDirection = 1;

  // touch
  bool     _touching = false;
  bool     _swallow = false;
  Hit      _downHit = Hit::None;
  uint32_t _lastTouch = 0;
  int8_t   _pressedBtn = -1;
  uint32_t _pressedUntil = 0;

  // animation
  struct Animation {
    Reaction kind = Reaction::None;
    uint32_t at = 0;
    uint32_t duration = 0;
    uint32_t approach = 0;
    float mealFrom = 0;
    int bowlX = 0;
  };
  Animation _reactions[Pet::MAX_CATS];
  Animation& animation() { return _reactions[_pet.selected()]; }
  const Animation& animation() const { return _reactions[_pet.selected()]; }
  uint32_t _lastFrame = 0;
  uint32_t _nextBlink = 0;
  uint32_t _blinkUntil = 0;
  uint32_t _nextLook = 0;
  int8_t   _look = 0;
  float    _catX = 120;
  float    _otherX = 175;
  float    _otherWalkFrom = 175;
  float    _otherWalkTo = 175;
  uint32_t _otherWalkAt = 0;
  float    _otherPerchHeight = 0;
  bool     _otherPerchGoal = false;
  float    _otherSettle = 0;
  uint32_t _otherSleepStarted = 0;
  bool     _otherWasAsleep = false;
  float    _walkStart = 120;
  int      _walkTarget = 120;
  int      _walkDirection = 1;
  float    _walkPhase = 0;
  float    _walkBlend = 0;
  uint32_t _roomFrame = 0;
  uint32_t _lastWalk = 0;
  uint32_t _sleepStarted = 0;
  bool     _wasAsleep = false;
  float    _settle = 0;
  float    _sleepRoll = 0;
  float    _darkness = 0;
  float    _shadePosition = 0;
  float    _perchHeight = 0;
  bool     _perchGoal = false;
  uint32_t _nextScratchAt[Pet::MAX_CATS]{};
  bool     _postRequested[Pet::MAX_CATS]{};
  struct Interaction {
    uint32_t lastAt = 0, breakUntil = 0, angryUntil = 0;
    uint8_t load = 0;
  };
  Interaction _interactions[Pet::MAX_CATS];
  Tool     _tool = Tool::Hands;
  bool     _brushHeld = false;
  int      _brushX = 0;
  int      _brushY = 0;
  int      _brushStrokeX = 0;
  int      _brushStrokeY = 0;
  Wish     _wishes[Pet::MAX_CATS]{};
  uint8_t  _visitTarget[Pet::MAX_CATS]{};
  uint32_t _wishAt[Pet::MAX_CATS]{};
  uint32_t _wishDoneAt = 0;
  struct RoomBall {
    float x = 135;
    float speed = 0;
    uint32_t playAt = 0;
    uint32_t lastPlay = 0;
    uint32_t invitationAt = 0;
    uint8_t invitedCat = 0;
    uint8_t player = 0;
    bool placed = false;
  };
  RoomBall _balls[Pet::MAX_CATS];
  bool     _laserHeld = false;
  int      _laserX = 0;
  int      _laserY = 0;
  bool _laserPlayCredited = false;
  uint32_t _laserHeldAt = 0;
  uint32_t _laserNearAt = 0;
  uint32_t _laserLandedAt = 0;
  uint32_t _laserSampleAt = 0;
  int      _laserSampleX = 0;
  int      _laserSampleY = 0;
  int      _laserMotionDirection = 0;
  float    _laserSpeed = 0;
  float    _laserAgitation = 0;
  LaserMood _laserMood = LaserMood::Watch;

  struct Pounce {
    Pounce() = default;
    Pounce(float origin, float destination, uint32_t at, uint32_t ms)
      : from(origin), to(destination), start(at), duration(ms) {}
    float from = 0;
    float to = 0;
    uint32_t start = 0;
    uint32_t duration = 0;
    float lift = 18;
    bool reachesUp = false;
    bool active() const { return duration != 0; }
  };
  Pounce _laserPounces[Pet::MAX_CATS];
  Pounce& laserPounce() { return _laserPounces[_pet.selected()]; }
  Pounce _huntPounce;

  uint32_t _huntStart = 0;
  struct Bug {
    uint32_t born = 0;
    int x = 0;
    int y = 0;
    float scale = 1;
    bool bee = false;
    bool live = false;
    int drawX(uint32_t now) const;
  };
  Bug _bugs[3];
  int _huntTarget = -1;
  uint32_t _nextBugAt = 0;
  float    _huntCatX = 120;
  uint32_t _catchAt = 0;
  int      _catchX = 0;
  int      _catchY = 0;
  bool     _huntPaid = false;
  uint8_t  _caught = 0;

  struct BacklightSettings {
    uint8_t day = 80;
    uint8_t night = 25;
    uint8_t start = 44;  // Half hours since midnight.
    uint8_t end = 14;
    uint8_t enabled = 0;
  } _backlight;
  int64_t  _backlightClockMinute = -1;
  int16_t  _backlightLocalMinute = -1;
  int8_t   _backlightPreview = -1;
  uint8_t  _activeBrightness = 0;
  uint8_t  _brightness = 0;
  uint32_t _lastFade = 0;
};
