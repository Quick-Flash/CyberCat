#include "ui.h"
#include "art.h"
#include "config.h"
#include "icons.h"
#include "theme.h"
#include <Preferences.h>
#include <esp_heap_caps.h>
#include <time.h>
#ifdef CYBERCAT_LOCAL_STATUS
#include <WiFi.h>
#include "local_status.h"
static bool phoneAgitated() { return phoneOverLimit(); }
static bool phoneGoalMet() { return takePhoneGoal(); }
#else
static bool phoneAgitated() { return false; }
static bool phoneGoalMet() { return false; }
static uint32_t takeOwedMinutes() { return 0; }
static uint32_t takeGoodAppReports() { return 0; }
#endif

// One cat as drawCatPose wants it.
struct CatDraw {
  CatDraw() = default;
  CatDraw(int x, int y, const CatPose& pose, float settle, float roll, float walk, int direction, float phase,
          float reach, bool reachesUp)
      : x(x), y(y), pose(pose), settle(settle), roll(roll), walk(walk), direction(direction), phase(phase),
        reach(reach), reachesUp(reachesUp) {}
  int x = 0, y = 0;
  CatPose pose;
  float settle = 0, roll = 0, walk = 0;
  int direction = 1;
  float phase = 0, reach = 0;
  bool reachesUp = false;
};

// Everything the room needs to draw one frame, worked out once by renderStage.
struct RoomFrame {
  uint32_t now = 0;
  float t = 0;
  bool asleep = false, bowl = false, purr = false, otherHeart = false, otherBowl = false, socialMark = false;
  int bowlLevel = 0, headTop = 0, catFloor = 0, otherFloor = 0;
  CatDraw cat, other;
  Reaction bubble = Reaction::None;
};

namespace {

// 240 x 320 portrait layout
constexpr int W = 240;
constexpr int HEADER_H = 34;
constexpr int CLOCK_X = 95;
constexpr int OPTIONS_X = 180;
constexpr float HEADER_CLOCK_SCALE = 0.48f;
constexpr int NAME_TAG_H = 11;
constexpr int NAME_TAG_PADDING = 8;
constexpr int APP_ROW_Y = 36;
constexpr int WIFI_ROW_Y = 67;
constexpr int CALIBRATE_ROW_Y = 98;
constexpr int BACKLIGHT_ROW_Y = 129;
constexpr int CLOCK_FORMAT_ROW_Y = 160;
constexpr int CARE_ROW_Y = 191;
#if CYBERCAT_TEST_BUILD
constexpr int TEST_ROW_Y = 222;
constexpr int RESET_ROW_Y = 253;
#else
constexpr int RESET_ROW_Y = 222;
#endif
constexpr int SETTINGS_BACK_Y = 284;
constexpr int SETTINGS_ROW_H = 28;
constexpr int LIGHT_CONTROL_H = 36;
#if CYBERCAT_TEST_BUILD
constexpr int TEST_TAB_Y = 41, TEST_CAT_Y = 74, TEST_FIRST_Y = 112, TEST_ROW_GAP = 27, TEST_ROW_H = 24;
#endif
constexpr int LIGHT_CONTROL_Y = 45, LIGHT_CONTROL_GAP = 42;
constexpr int LIGHT_BUTTON_W = 44;
constexpr int BACK_ROW_Y = 268;
constexpr int OPTION_ROW_H = 48;
constexpr int STATS_Y = 38;
constexpr int STAGE_Y = 63;
constexpr int STAGE_H = 262 - STAGE_Y;
constexpr int ROOM_FLOOR_Y = STAGE_H - 27;
constexpr int ROOM_GROUND_SHIFT = ROOM_FLOOR_Y - 144;
constexpr int WINDOW_Y = 35 + ROOM_GROUND_SHIFT * 3 / 4;
constexpr int WINDOW_W = 58, WINDOW_H = 48;
constexpr int WALL_LIGHT_Y = 75;
constexpr float BRIGHT_WISH_MAX = 0.35f, DARK_WISH_MIN = 0.70f;
constexpr float CAT_NIGHT_SHADE = 0.5f;  // cats darken half as much as the room
constexpr int BTN_Y = 268;
constexpr int BTN_H = 46;
constexpr int BTN_W = 72;
constexpr int BTN_X[3] = {6, 84, 162};

constexpr int CAT_X = 120;
constexpr int FLOOR_Y = STAGE_H - 14;  // inside the stage sprite
constexpr int PERCH_HEIGHT = 48;
constexpr uint32_t POST_SCRATCH_MS = 3100;
constexpr int POST_STANDOFF = 20;
constexpr int ROOMS_W = 66;
constexpr int SHOP_X = 170;
constexpr int ITEMS_X = 109;
constexpr int HUD_H = 30;
constexpr int SHOP_ROW_Y = 70;
constexpr int SHOP_ROW_GAP = 53;
constexpr int GAME_ROW_Y = 42;
constexpr int GAME_ROW_GAP = 36;
constexpr int GAME_ROW_H = 33;
constexpr int GAME_COUNT = 6;
static_assert(GAME_ROW_Y + (GAME_COUNT - 1) * GAME_ROW_GAP + GAME_ROW_H < BTN_Y,
              "Game selection rows must clear in-game controls");
constexpr int ITEM_ROW_Y = 64;
constexpr int ITEM_ROW_GAP = 37;
constexpr int ITEM_ROW_H = 33;
constexpr int ROOMS_PER_PAGE = 4;
constexpr int ROOM_NAV_Y = 222;
constexpr int ROOM_NAV_H = 32;
constexpr int SPARE_ENTRY = -1, INVITE_ENTRY = -2;
constexpr int NAME_Y = 44, NAME_H = 36;
constexpr int PROFILE_Y = 82, PROFILE_GAP = 23, PROFILE_ROW_H = 21;
static_assert(PROFILE_Y + 4 * PROFILE_GAP + PROFILE_ROW_H <= STAGE_H, "Profile options need to fit the sprite");
constexpr int KEY_TOP = 88;
constexpr int KEY_W = 38;
constexpr int KEY_H = 34;
constexpr char KEYS[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZ <";
constexpr const char* TOY_ITEMS[] = {"Laser pointer", "Feather wand", "Toy ball"};
constexpr const char* SERVICE_ITEMS[] = {"Rename cat", "Shelter", "Spare room"};
constexpr int SHOP_TABS[] = {4, 49, 125, 177, 238};
constexpr Purchase TOY_PURCHASES[] = {Purchase::Laser, Purchase::Feather, Purchase::Ball};
constexpr const char* DECOR_ITEMS[] = {"Window perch", "Woven rug", "Hanging plant", "Cat bed", "Scratching post", "Lamp", "Wall picture", "Potted plant",
                                        "Desk drawers", "Fern", "Succulent", "Flowering pot"};
constexpr const char* CLOTHES_ITEMS[] = {"Remove outfit", "Blue bandana", "Pink bow", "Red scarf",
                                          "Bell collar", "Green vest", "Knit cap"};
constexpr int CLOTHES_ROW_GAP = 22;
constexpr int CLOTHES_ROW_H = 21;
constexpr int STORE_ROW_Y = 90;
constexpr int STORE_ROW_GAP = 31;
constexpr int STORE_ROW_H = 27;
constexpr int FURNITURE_ROWS = 5;
constexpr int PAINT_ENTRY = static_cast<int>(Decor::Count);
constexpr int FURNITURE_PAGES = (PAINT_ENTRY + FURNITURE_ROWS) / FURNITURE_ROWS;
constexpr uint16_t ROOM_PAINTS[] = {rgb(198, 228, 250), rgb(220, 204, 241), rgb(190, 222, 198),
                                    rgb(242, 212, 177), rgb(242, 198, 205), rgb(224, 222, 206)};
constexpr const char* PAINT_NAMES[] = {"Sky", "Lilac", "Sage", "Peach", "Rose", "Oat"};
constexpr const char* TOOL_NAMES[] = {"Hands", "Brush", "Laser", "Feather", "Ball"};
constexpr uint32_t HUNT_MS = 15000;
constexpr uint32_t FISH_CATCH_MS = 25000;
constexpr int RALLY_GOAL = 8, RALLY_MISS_LIMIT = 3;
constexpr int RALLY_PAWS_Y = 127, RALLY_CONTACT_X[] = {76, W - 76};
constexpr int DUO_DIFFICULTY_Y = 46, DUO_DIFFICULTY_H = 26;
constexpr int TREAT_GOAL = 10, TREAT_MISS_LIMIT = 3, TREAT_SWAP_MS = 125;
constexpr int TREAT_LANES_X[] = {60, 180};
constexpr int TREAT_LINE_Y = 121;


constexpr int BOARD_W = 9, BOARD_H = 7, TILE = 22;
constexpr int BOARD_X = (W - BOARD_W * TILE) / 2, BOARD_Y = 34;
constexpr uint32_t BOARD_STEP_MS = 140;
constexpr const char* MAZES[][11] = {
  {
    "###############",
    "#   #         #",
    "### # # ##### #",
    "# # # #     # #",
    "# # # ##### # #",
    "# # #     # # #",
    "# # # ##### # #",
    "#G  # #   # # #",
    "# ##### # # # #",
    "#       #   #@#",
    "###############",
  },
  {
    "###############",
    "# #     #  G  #",
    "# # ### ### # #",
    "#   #@#     # #",
    "##### ####### #",
    "#     #     # #",
    "# ##### ### # #",
    "#     #   #   #",
    "# ### ### #####",
    "#   #         #",
    "###############",
  },
  {
    "###############",
    "#   #     #  @#",
    "### # ### # ###",
    "#   #   # #   #",
    "# ##### # ### #",
    "# #   # # #   #",
    "# # # # # # ###",
    "#   # # # #   #",
    "##### # # ### #",
    "#    G  #     #",
    "###############",
  },
  {
    "###############",
    "# #      G  # #",
    "# ####### # # #",
    "# #       #   #",
    "# # ######### #",
    "#   #       # #",
    "##### ##### # #",
    "#     #   #   #",
    "# ####### #####",
    "#            @#",
    "###############",
  },
  {
    "###############",
    "#       #     #",
    "####### # ### #",
    "#   #   # #   #",
    "# ### ### # ###",
    "# #   #   # #@#",
    "# # ### ### # #",
    "#G  #   # # # #",
    "# ### ### # # #",
    "#     #       #",
    "###############",
  },
  {
    "###############",
    "# #  G  #     #",
    "# ### # ##### #",
    "#     #       #",
    "############# #",
    "#         #   #",
    "# ### ### # ###",
    "# #   #@  # # #",
    "# # ####### # #",
    "# #           #",
    "###############",
  },
  {
    "###############",
    "# #           #",
    "# ########### #",
    "#            G#",
    "############# #",
    "#@#         # #",
    "# # ##### ### #",
    "# # #     #   #",
    "# # # ##### ###",
    "#   #         #",
    "###############",
  },
  {
    "###############",
    "#   #         #",
    "### # ####### #",
    "# # #     #@# #",
    "# # ##### # # #",
    "# #   # # # # #",
    "# ### # # # # #",
    "# #   #     # #",
    "# # ######### #",
    "#  G          #",
    "###############",
  },
};
constexpr const char* TOY_PUZZLES[][BOARD_H] = {
  {"#########", "#       #", "# .   . #", "#  B B  #", "#       #", "#   @   #", "#########"},
  {"#########", "#       #", "#  .    #", "# B # B #", "#    .  #", "#   @   #", "#########"},
  {"#########", "#       #", "#   B . #", "#  # #  #", "# . B   #", "#   @   #", "#########"},
};
constexpr uint32_t POUNCE_MS = 640;
constexpr int HUNT_GOAL = 5;
constexpr uint32_t IDLE_CLOCK_MS = 120000;
constexpr uint32_t CLOCK_GLIDE_MS = 1600;
constexpr uint32_t CLOCK_WAKE_MS = 900;
constexpr uint32_t SOCIAL_APPROACH_MS = 1100;
constexpr uint32_t SOCIAL_SCENE_MS = 3600;
constexpr uint32_t SLEEP_POSE_MS = 13000;
constexpr uint32_t SLEEP_ROLL_MS = 1400;

constexpr uint16_t BG        = pal::paper;
constexpr uint16_t HEADER_BG = rgb(62, 52, 84);
constexpr uint16_t BAR_BG    = rgb(230, 222, 210);
constexpr uint16_t FLOOR_DAY = rgb(236, 214, 182);
constexpr uint16_t WALL_NIGHT  = rgb(38, 42, 86);
constexpr uint16_t FLOOR_NIGHT = rgb(66, 58, 92);

constexpr uint16_t BTN_COLOR[3] = {rgb(250, 190, 70), rgb(110, 200, 120), rgb(120, 140, 230)};

uint16_t shade(uint16_t c) {  // ~65% brightness of an RGB565 colour
  uint16_t r = (c >> 11) & 0x1F, g = (c >> 5) & 0x3F, b = c & 0x1F;
  return uint16_t(((r * 2 / 3) << 11) | ((g * 2 / 3) << 5) | (b * 2 / 3));
}

float ease(float t) { return t * t * (3 - 2 * t); }

float sleepingRoll(uint32_t elapsed) {
  const uint32_t pose = elapsed / SLEEP_POSE_MS;
  const float shift = ease(min(1.0f, (elapsed % SLEEP_POSE_MS) / float(SLEEP_ROLL_MS)));
  return pose == 0 ? 0 : pose % 2 ? shift : 1 - shift;
}

struct PounceFrame {
  float travel;
  float lift;
  float reach;
};

PounceFrame pounceFrame(float progress) {
  if (progress < 0.28f) return {0, 0, -ease(progress / 0.28f)};
  if (progress < 0.77f) {
    const float air = (progress - 0.28f) / 0.49f;
    const float arc = 4 * air * (1 - air);
    return {air * (2 - air), arc, arc - max(0.0f, 1 - air * 5)};
  }
  return {1, 0, -0.55f * sinf((progress - 0.77f) / 0.23f * PI)};
}

uint16_t blend(uint16_t day, uint16_t night, float darkness) {
  int r = lroundf((day >> 11) * (1 - darkness) + (night >> 11) * darkness);
  int g = lroundf(((day >> 5) & 63) * (1 - darkness) + ((night >> 5) & 63) * darkness);
  int b = lroundf((day & 31) * (1 - darkness) + (night & 31) * darkness);
  return (r << 11) | (g << 5) | b;
}

// Stat icon from the shared artwork in design/icons.json, blended over bg.
void drawStatIcon(lgfx::LovyanGFX& g, int cx, int cy, const icons::Icon& icon, uint16_t stat, uint16_t bg) {
  uint16_t pixels[icons::SIZE * icons::SIZE];
  for (uint16_t& pixel : pixels) pixel = bg;
  for (int l = 0; l < icon.count; ++l) {
    const icons::Layer& layer = icon.layers[l];
    const uint16_t color = layer.role == icons::Role::Stat ? stat : layer.role == icons::Role::Ink ? theme::ink : theme::white;
    for (int i = 0; i < icons::SIZE * icons::SIZE; ++i) {
      if (layer.alpha[i]) pixels[i] = blend(pixels[i], color, layer.alpha[i] / 15.0f);
    }
  }
  const int x0 = cx - icons::SIZE / 2, y0 = cy - icons::SIZE / 2;
  g.startWrite();
  for (int i = 0; i < icons::SIZE * icons::SIZE; ++i) g.drawPixel(x0 + i % icons::SIZE, y0 + i / icons::SIZE, pixels[i]);
  g.endWrite();
}

float daylightDarkness(bool asleep) {
  const time_t now = time(nullptr);
  if (now < 1700000000) return asleep ? 1.0f : 0.0f;
  tm local{};
  localtime_r(&now, &local);
  const float minute = local.tm_hour * 60 + local.tm_min + local.tm_sec / 60.0f;
  const float dawn = constrain((420 - minute) / 60, 0.0f, 1.0f);
  const float dusk = constrain((minute - 1080) / 60, 0.0f, 1.0f);
  return max(dawn, dusk);
}

uint32_t animLength(Reaction r) {
  switch (r) {
    case Reaction::Eat: return 2200;
    case Reaction::Play: return 2000;
    case Reaction::Purr: return 1500;
    case Reaction::None: return 0;
    default: return 1600;
  }
}

float catScale(Stage s) {
  switch (s) {
    case Stage::Kitten: return 0.47f;
    case Stage::Young: return 0.52f;
    default: return 0.56f;
  }
}

constexpr const char* COAT_NAMES[] = {"Ginger", "Lilac", "Gray", "Cream", "Tuxedo", "Calico", "Seal point", "Black",
                                      "Snow", "Chocolate", "Silver", "Blue"};
constexpr const char* BODY_NAMES[] = {"Classic", "Slim", "Stocky", "Fluffy"};
constexpr const char* EAR_NAMES[] = {"Pointed", "Tall", "Rounded", "Folded"};
constexpr const char* BELLY_NAMES[] = {"Natural", "Solid", "Bib", "Spotted", "Round"};
constexpr const char* GENDER_NAMES[] = {"Female", "Male"};

void colorCat(CatPose& pose, Coat coat, CatFeatures features) {
  using Marks = CatPose::Markings;
  struct Appearance {
    uint16_t fur, stripe, iris, belly;
    Marks markings;
    BellyType naturalBelly;
  };
#include "cat_looks.h"
  static_assert(sizeof(looks) / sizeof(*looks) == static_cast<int>(Coat::Count), "Each coat needs artwork");
  const auto& look = looks[static_cast<uint8_t>(coat)];
  pose.fur = look.fur;
  pose.stripe = look.stripe;
  pose.iris = look.iris;
  pose.markings = look.markings;
  pose.belly = look.belly;
  pose.bellyType = features.belly == BellyType::Natural ? look.naturalBelly : features.belly;
  pose.ears = features.ears;
  const auto body = static_cast<uint8_t>(features.body);
  pose.headWidth = heads[body];
  pose.torsoWidth = widths[body];
  pose.torsoHeight = heights[body];
  pose.fluffy = features.body == BodyType::Fluffy;
}

void drawShopPreview(lgfx::LovyanGFX& g, int x, int y, int item, bool furniture, bool clothes, Coat coat, CatFeatures features) {
  const uint16_t wood = rgb(199, 153, 108), leaf = rgb(115, 184, 140), blue = rgb(105, 176, 227);
  if (clothes) {
    CatPose pose;
    pose.scale = 0.19f;
    pose.outfit = item;
    colorCat(pose, coat, features);
    drawCatSitting(g, x, y + 9, pose);
    return;
  }
  if (furniture) {
    switch (static_cast<Decor>(item)) {
      case Decor::Perch:
        g.drawRect(x - 8, y - 9, 17, 14, blue);
        g.drawFastVLine(x, y - 9, 13, blue);
        g.fillRoundRect(x - 11, y + 6, 23, 4, 2, wood);
        break;
      case Decor::Rug:
        g.fillEllipse(x, y + 3, 11, 6, blue);
        g.drawEllipse(x, y + 3, 8, 3, pal::white);
        break;
      case Decor::Plant:
        g.drawFastVLine(x, y - 10, 10, wood);
        g.fillEllipse(x - 4, y, 5, 3, leaf);
        g.fillEllipse(x + 4, y - 2, 5, 3, leaf);
        g.fillRoundRect(x - 6, y + 2, 13, 7, 3, wood);
        break;
      case Decor::Bed:
        g.fillRoundRect(x - 11, y - 4, 23, 13, 5, pal::pink);
        g.fillEllipse(x, y, 8, 3, rgb(237, 192, 213));
        break;
      case Decor::Post:
        g.fillRect(x - 3, y - 7, 7, 14, wood);
        for (int offset = -4; offset <= 5; offset += 3) g.drawFastHLine(x - 3, y + offset, 7, pal::paper);
        g.fillRoundRect(x - 9, y + 7, 19, 3, 1, wood);
        g.fillRoundRect(x - 7, y - 9, 15, 3, 1, wood);
        break;
      case Decor::Lamp:
        g.drawFastVLine(x, y, 9, wood);
        g.fillTriangle(x - 8, y + 1, x + 8, y + 1, x, y - 9, pal::yellow);
        g.drawFastHLine(x - 5, y + 9, 11, wood);
        break;
      case Decor::Picture:
        g.fillRoundRect(x - 9, y - 8, 18, 16, 2, wood);
        g.fillRect(x - 7, y - 6, 14, 12, blue);
        g.fillTriangle(x - 6, y + 5, x + 6, y + 5, x + 1, y - 3, leaf);
        break;
      case Decor::PottedPlant:
        g.drawFastVLine(x, y - 8, 14, leaf);
        g.fillEllipse(x - 4, y - 5, 5, 3, leaf);
        g.fillEllipse(x + 4, y - 7, 5, 3, leaf);
        g.fillRoundRect(x - 6, y + 2, 13, 8, 3, wood);
        break;
      case Decor::Drawers:
        g.fillRoundRect(x - 10, y - 8, 21, 17, 3, wood);
        for (int dy : {-4, 4}) g.drawFastHLine(x - 4, y + dy, 9, pal::paper);
        break;
      case Decor::Fern:
        for (int dx : {-5, 0, 5}) g.fillEllipse(x + dx, y - abs(dx), 4, 4, leaf);
        g.fillRoundRect(x - 6, y + 2, 13, 8, 3, wood);
        break;
      case Decor::Succulent:
        for (int dx : {-4, 0, 4}) g.fillEllipse(x + dx, y - abs(dx - 3), 3, 6, rgb(104, 171, 144));
        g.fillRoundRect(x - 6, y + 3, 13, 7, 2, blue);
        break;
      case Decor::Flowers:
        for (int dx : {-5, 0, 5}) {
          g.drawLine(x, y + 4, x + dx, y - 5, leaf);
          g.fillCircle(x + dx, y - 5 - (dx == 0 ? 3 : 0), 3, pal::pink);
        }
        g.fillRoundRect(x - 6, y + 3, 13, 7, 2, wood);
        break;
      default: break;
    }
    return;
  }
  switch (item) {
    case 0:
      wideLine(g, x - 8, y + 6, x + 4, y - 3, 5, blue);
      g.fillCircle(x + 9, y - 7, 2, pal::red);
      break;
    case 1:
      g.drawLine(x - 8, y + 9, x + 8, y - 8, wood);
      g.fillEllipse(x + 5, y - 4, 5, 4, pal::pink);
      break;
    case 2: drawBall(g, x, y, 8, pal::red); break;
    case 3: {
      CatPose pose;
      pose.scale = 0.23f;
      drawCatSitting(g, x, y + 11, pose);
      break;
    }
    case 4:
      g.fillRect(x - 8, y - 1, 17, 10, wood);
      g.fillTriangle(x - 11, y, x, y - 10, x + 11, y, pal::pink);
      g.fillRect(x - 2, y + 3, 5, 6, rgb(90, 66, 85));
      break;
  }
}

constexpr uint8_t CLOCK_DIGITS[] = {0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f};

const char* formatClock(char* digits, size_t size, int minute, bool twelveHour) {
  if (minute < 0) {
    snprintf(digits, size, "--:--");
    return "";
  }
  const int hour = minute / 60;
  if (!twelveHour) {
    snprintf(digits, size, "%02d:%02d", hour, minute % 60);
    return "";
  }
  snprintf(digits, size, "%d:%02d", (hour + 11) % 12 + 1, minute % 60);
  return hour < 12 ? "AM" : "PM";
}

void drawLcdClock(lgfx::LovyanGFX& target, const char* clock, const char* period, int x, int y, float scale) {
  constexpr uint16_t on = rgb(245, 248, 225);
  constexpr uint16_t shadow = rgb(39, 43, 49);
  constexpr int8_t segments[][4] = {{4, -20, 19, -20}, {23, -16, 23, -4}, {23, 4, 23, 16},
                                   {4, 20, 19, 20}, {0, 4, 0, 16}, {0, -16, 0, -4}, {4, 0, 19, 0}};
  const int thickness = max(1, int(lroundf(2.0f * scale)));
  const int beveled = max(1, int(lroundf(2.3f * scale)));
  const auto drawSegment = [&](int x0, int y0, int x1, int y1, uint16_t color) {
    if (y0 == y1) {
      target.fillRect(x0 + beveled, y0 - thickness, x1 - x0 - 2 * beveled + 1, 2 * thickness + 1, color);
      target.fillTriangle(x0, y0, x0 + beveled, y0 - thickness, x0 + beveled, y0 + thickness, color);
      target.fillTriangle(x1, y1, x1 - beveled, y1 - thickness, x1 - beveled, y1 + thickness, color);
    } else {
      target.fillRect(x0 - thickness, y0 + beveled, 2 * thickness + 1, y1 - y0 - 2 * beveled + 1, color);
      target.fillTriangle(x0, y0, x0 - thickness, y0 + beveled, x0 + thickness, y0 + beveled, color);
      target.fillTriangle(x1, y1, x1 - thickness, y1 - beveled, x1 + thickness, y1 - beveled, color);
    }
  };
  const int offset = scale >= 1 ? 2 : 1;
  constexpr int digitStep = 34, colonStep = 16;
  const int digits = strlen(clock) - 1;
  const int periodWidth = *period ? 12 : 0;
  const float width = ((digits - 1) * digitStep + colonStep + 23) * scale + periodWidth + (*period ? 4 : 0);
  float left = x - width / 2;
  for (const char* digit = clock; *digit; ++digit) {
    if (*digit == ':') {
      for (int dot : {-6, 6}) {
        const int cx = lroundf(left + 3 * scale), cy = lroundf(y + dot * scale);
        target.fillRect(cx - thickness + offset, cy - thickness + offset, 2 * thickness + 1, 2 * thickness + 1, shadow);
        target.fillRect(cx - thickness, cy - thickness, 2 * thickness + 1, 2 * thickness + 1, on);
      }
      left += colonStep * scale;
      continue;
    }
    const uint8_t mask = *digit == '-' ? 0x40 : CLOCK_DIGITS[*digit - '0'];
    for (int i = 0; i < 7; ++i) if (mask & (1 << i)) {
      const auto& spec = segments[i];
      const int x0 = lroundf(left + spec[0] * scale), x1 = lroundf(left + spec[2] * scale);
      const int y0 = lroundf(y + spec[1] * scale), y1 = lroundf(y + spec[3] * scale);
      drawSegment(x0 + offset, y0 + offset, x1 + offset, y1 + offset, shadow);
      drawSegment(x0, y0, x1, y1, on);
    }
    left += digitStep * scale;
  }
  if (*period) {
    target.setFont(&fonts::Font0);
    target.setTextDatum(textdatum_t::middle_left);
    target.setTextColor(on);
    target.drawString(period, lroundf(x + width / 2) - periodWidth, y);
  }
}

const char* stageName(Stage s) {
  switch (s) {
    case Stage::Kitten: return "Kitten";
    case Stage::Young: return "Young cat";
    default: return "Adult cat";
  }
}

}  // namespace

// The stage is drawn a strip at a time, so the full 240×199 canvas (95 KB) never exists. Two
// strip buffers take turns: while DMA sends one to the screen, the next strip is drawn into the
// other. The sprite is aimed so the strip's rows sit at their real y, and clipped to them; draw
// must only read state, since it runs once per strip.
template <typename Draw>
void Ui::present(int screenY, int height, Draw draw) const {
  _lcd.startWrite();
  for (int top = 0, turn = 0; top < height; top += STRIP_ROWS, turn ^= 1) {
    const int rows = min(STRIP_ROWS, height - top);
    uint8_t* strip = _strips[turn];
    // pushImageDMA waits for the previous send first, so the buffer drawn into here,
    // sent two strips ago, is free again.
    _stage.setBuffer(strip - top * W * 2, W, height, 16);
    _stage.setClipRect(0, top, W, rows);
    draw();
    _lcd.pushImageDMA(0, screenY + top, W, rows, reinterpret_cast<const lgfx::swap565_t*>(strip));
  }
  _lcd.endWrite();  // waits for the last send, so both buffers are free for the next frame
}

void renderCatPortrait(lgfx::LovyanGFX& target, const Pet& pet, uint8_t cat, int top) {
  CatPose pose;
  pose.scale = catScale(pet.stage(cat));
  colorCat(pose, pet.coat(cat), pet.features(cat));
  pose.outfit = static_cast<uint8_t>(pet.outfit(cat));
  pose.eyes = pet.sleeping(cat) ? CatPose::Eyes::Closed : CatPose::Eyes::Open;
  drawCatPose(target, 45, 86 - top, pose, pet.sleeping(cat) ? 1.0f : 0.0f, 0, 0, 1, 0);
}

void Ui::begin() {
  Preferences prefs;
  BacklightSettings saved;
  if (prefs.begin("backlight", true) &&
      prefs.getBytes("settings", &saved, sizeof(saved)) == sizeof(saved) &&
      saved.day >= 5 && saved.day <= 100 && saved.night >= 5 && saved.night <= 100 &&
      saved.start < 48 && saved.end < 48 && saved.enabled <= 1) _backlight = saved;
  prefs.end();
  if (prefs.begin("clock", true)) _clock12Hour = prefs.getBool("12hour", false);
  prefs.end();
  _stage.setColorDepth(16);
  for (auto& strip : _strips) strip = static_cast<uint8_t*>(heap_caps_malloc(W * STRIP_ROWS * 2, MALLOC_CAP_DMA));
#if USE_RGB_LED
  for (int pin : {PIN_LED_R, PIN_LED_G, PIN_LED_B}) {
    pinMode(pin, OUTPUT);
    digitalWrite(pin, HIGH);  // active low: off
  }
#endif
  _lastTouch = millis();
  _otherWalkAt = _lastTouch;
  enterRoom(_pet.selected());
  _lastWalk = _roomFrame = _lastTouch;
  _darkness = daylightDarkness(_pet.sleeping());
  if (_pet.needsProfile()) {
    _creatingCat = true;
    openName(Mode::Play);
  } else redrawAll();
}

void Ui::update() {
  handleTouch();
  const uint32_t now = millis();
  if (_idleClockExitAt && now - _idleClockExitAt >= CLOCK_WAKE_MS) {
    _idleClockAt = _idleClockExitAt = 0;
    redrawAll();
  }

  if (_mode == Mode::Play && !_touching && !_idleClockAt && now - _lastTouch >= IDLE_CLOCK_MS && time(nullptr) >= 1700000000) {
    _idleClockAt = now;
    _idleClockFramed = false;
    Serial.println("[ui] idle clock");
  }
  if (!_idleClockAt && (_mode == Mode::Play || _mode == Mode::BugHunt || _mode == Mode::FishCatch) && now - _lastClockCheck >= 1000) {
    _lastClockCheck = now;
    drawClock(false);
  }

  // Every cat sulks while the phone stays over its limit, a minute at a time, and makes up
  // for minutes the phone spent over a limit while it could not reach the cat. Afterwards they
  // hold a grudge for half as long, which time in a good app wears down.
  if (phoneAgitated()) {
    if (!_phoneSince) _phoneSince = _overSince = now;
    else if (now - _phoneSince >= 60000) {
      _phoneSince += 60000;
      _pet.phoneSulk(1);
    }
  } else if (_phoneSince) {
    holdGrudge((now - _overSince) / 2, now);
    _phoneSince = 0;
  }
  if (const uint32_t owed = takeOwedMinutes()) {
    _pet.phoneSulk(owed);
    holdGrudge(owed * 30000, now);
  }
  if (const uint32_t good = takeGoodAppReports()) easeGrudge(good * GOOD_APP_GRUDGE_MS, now);
  if (_grudgeUntil && int32_t(_grudgeUntil - now) <= 0) _grudgeUntil = 0;

  if (_mode == Mode::Play) {
    if (_percentMeter >= 0 && int32_t(now - _percentUntil) >= 0) {
      _shownPct[_percentMeter] = -1;
      _percentMeter = -1;
      if (!_idleClockAt) drawStats(false);
    }
    trackFeedback(now);
    if (phoneGoalMet()) {
      _pet.cheer(GOAL_LOVE);
      _proudUntil = now + PROUD_MS;
      easeGrudge(GOAL_GRUDGE_MS, now);
    }
    if (_proudUntil && int32_t(_proudUntil - now) <= 0) _proudUntil = 0;
    if (_pet.revision() != _seenRevision) {
      if (_familyRoom) {
        const uint8_t cat = _pet.selected();
        const uint8_t home = _pet.homeRoom(cat);
        const int guest = cat == home ? residentKitten(home) : home;
        if (home != _roomCat || _visiting != (guest >= 0) || (guest >= 0 && _otherCat != guest)) enterRoom(cat);
      }
      _seenRevision = _pet.revision();
      if (!_idleClockAt) {
        drawHeader(false);
        drawStats(false);
        if (_pet.sleeping() != _shownSleeping) drawButtons();
      }
    }
    if (_pressedBtn >= 0 && now > _pressedUntil) {
      if (!_idleClockAt) drawButton(_pressedBtn, false);
      _pressedBtn = -1;
    }
    const bool settling = _pet.sleeping() ? _settle < 1 : _settle > 0;
    const uint32_t sleepTime = now - _sleepStarted;
    const bool rolling = _pet.sleeping() && sleepTime >= SLEEP_POSE_MS && sleepTime % SLEEP_POSE_MS < SLEEP_ROLL_MS;
    const uint8_t other = _otherCat;
    const bool companionMoving = _visiting && (now - _otherWalkAt < 1450 || _laserPounces[other].active() ||
                                              _reactions[other].kind != Reaction::None);
    const bool gliding = _idleClockExitAt || (_idleClockAt && now - _idleClockAt < CLOCK_GLIDE_MS);
    const bool moving = _shadePosition != float(_roomShade[_roomCat]) || animation().kind != Reaction::None || settling || rolling || _walkBlend > 0 || companionMoving || gliding || _social != Social::None ||
                        _laserHeld || laserPounce().active() || _brushHeld || _balls[_roomCat].playAt ||
                        fabsf(_balls[_roomCat].speed) >= 1;
    const uint32_t frameMs = _brightness >= _activeBrightness || moving ? 33 : 100;
    if (now - _lastFrame >= frameMs) {
      _lastFrame = now;
      renderStage();
    }
  } else if ((_mode == Mode::Rooms || _mode == Mode::Invite || _mode == Mode::InviteGuest) &&
             _pet.revision() != _seenRevision) {
    _seenRevision = _pet.revision();
    drawRooms();
  } else if (_mode == Mode::BugHunt && now - _lastFrame >= 33) {
    _lastFrame = now;
    drawBugHunt(now);
  } else if ((_mode == Mode::Maze || _mode == Mode::ToyPuzzle) && now - _lastFrame >= 33 &&
             (now - _boardMoveAt <= boardStepMs() + 33 || _boardCompleteAt || _queuedTile >= 0 || _boardBlockedUntil)) {
    _lastFrame = now;
    if (_boardBlockedUntil && int32_t(now - _boardBlockedUntil) >= 0) _boardBlockedUntil = 0;
    if (_queuedTile >= 0 && now - _boardMoveAt >= boardStepMs()) {
      const int tile = _queuedTile;
      _queuedTile = -1;
      const auto grid = boardGeometry();
      moveBoardCat(grid.left + tile % grid.width * grid.tile + grid.tile / 2,
                   BOARD_Y + tile / grid.width * grid.tile + grid.tile / 2, now);
    }
    drawBoardGame(now);
  } else if (_mode == Mode::YarnRally && now - _lastFrame >= 33 &&
             (_rally.phase == DuoPhase::Playing || (_rally.hitAt[0] && now - _rally.hitAt[0] <= 300) ||
              (_rally.hitAt[1] && now - _rally.hitAt[1] <= 300))) {
    _lastFrame = now;
    drawYarnRally(now);
  } else if (_mode == Mode::TreatTeam && now - _lastFrame >= 33 &&
             (_treats.phase == DuoPhase::Playing || now - _treats.resolvedAt[0] <= 350 ||
              now - _treats.resolvedAt[1] <= 350)) {
    _lastFrame = now;
    drawTreatTeam(now);
  } else if (_mode == Mode::FishCatch && now - _lastFrame >= 33) {
    _lastFrame = now;
    drawFishCatch(now);
  }

  updateBacklight();
  updateLed();
}

void Ui::logIdleStatus() const {
  Serial.printf("[ui] idle=%lu mode=%u touch=%u clock=%u time=%lu\n",
                (unsigned long)(millis() - _lastTouch), unsigned(_mode), unsigned(_touching),
                unsigned(_idleClockAt != 0), (unsigned long)time(nullptr));
}

// --------------------------------------------------------------------------
// Static parts
// --------------------------------------------------------------------------

void Ui::redrawAll() {
  _lcd.fillScreen(BG);
  _shownHeader[0] = 0;
  for (auto& p : _shownPct) p = -1;
  drawHeader(true);
  drawStats(true);
  drawButtons();
  renderStage();
}

void Ui::drawHeader(bool force) {
  char info[24];
  uint32_t age = _pet.ageMinutes();
  if (age < 60) snprintf(info, sizeof(info), "%s %lum", stageName(_pet.stage()), (unsigned long)age);
  else if (age < 48 * 60) snprintf(info, sizeof(info), "%s %luh", stageName(_pet.stage()), (unsigned long)(age / 60));
  else snprintf(info, sizeof(info), "%s %lud", stageName(_pet.stage()), (unsigned long)(age / 1440));
  if (!force && strcmp(info, _shownHeader) == 0) return;
  strlcpy(_shownHeader, info, sizeof(_shownHeader));

  _lcd.fillRect(0, 0, CLOCK_X, HEADER_H, HEADER_BG);
  _lcd.setTextColor(pal::white);
  _lcd.setFont(&fonts::Font2);
  _lcd.setTextDatum(textdatum_t::middle_left);
  _lcd.drawString(_pet.name(_pet.selected()), 8, 9);
  _lcd.setTextColor(rgb(210, 200, 235));
  _lcd.drawString(info, 8, 24);
  if (!force) return;

  _lcd.fillRect(OPTIONS_X, 0, W - OPTIONS_X, HEADER_H, HEADER_BG);
  const uint16_t button = _pet.testMode() ? rgb(151, 90, 58) : rgb(90, 75, 118);
  const int gearX = (OPTIONS_X + W - 4) / 2, gearY = HEADER_H / 2;
  _lcd.fillRoundRect(OPTIONS_X, 3, W - OPTIONS_X - 4, HEADER_H - 6, 6, button);
  if (_pet.testMode()) {
    _lcd.setFont(&fonts::Font2);
    _lcd.setTextDatum(textdatum_t::middle_center);
    _lcd.drawString("TEST", gearX, gearY);
  } else for (int i = 0; i < 8; ++i) {
    const float angle = i * PI / 4;
    const float dx = cosf(angle), dy = sinf(angle);
    _lcd.drawWideLine(gearX + dx * 6, gearY + dy * 6, gearX + dx * 9, gearY + dy * 9, 3, pal::white);
  }
  if (!_pet.testMode()) {
    _lcd.fillCircle(gearX, gearY, 7, pal::white);
    _lcd.fillCircle(gearX, gearY, 3, button);
  }
  drawClock(true);
}

void Ui::drawClock(bool force) {
  const time_t now = time(nullptr);
  tm local{};
  int minute = -1;
  if (now >= 1700000000 && localtime_r(&now, &local)) minute = local.tm_hour * 60 + local.tm_min;
  if (!force && minute == _shownMinute) return;
  _shownMinute = minute;

  char clock[6];
  const char* period = formatClock(clock, sizeof(clock), minute, _clock12Hour);
  _lcd.fillRect(CLOCK_X, 0, OPTIONS_X - CLOCK_X, HEADER_H, HEADER_BG);
  drawLcdClock(_lcd, clock, period, (CLOCK_X + OPTIONS_X) / 2, HEADER_H / 2, HEADER_CLOCK_SCALE);
}

Ui::IdleClockLayout Ui::idleClockLayout(uint32_t now) const {
  IdleClockLayout clock;
  const uint32_t elapsed = now - _idleClockAt;
  const float glide = _idleClockExitAt ? _idleClockExitFrom * (1 - min(1.0f, (now - _idleClockExitAt) / float(CLOCK_WAKE_MS)))
                                     : min(1.0f, elapsed / float(CLOCK_GLIDE_MS));
  clock.progress = ease(glide);
  const time_t stamp = time(nullptr);
  tm local{};
  const int minute = stamp >= 1700000000 && localtime_r(&stamp, &local) ? local.tm_hour * 60 + local.tm_min : -1;
  clock.period = formatClock(clock.text, sizeof(clock.text), minute, _clock12Hour);
  clock.x = lroundf((CLOCK_X + OPTIONS_X) * (1 - clock.progress) / 2 + W * clock.progress / 2);
  clock.y = lroundf(HEADER_H / 2 + (STAGE_Y + STAGE_H / 2 - HEADER_H / 2) * clock.progress);
  clock.size = HEADER_CLOCK_SCALE + 0.80f * clock.progress;
  return clock;
}

// The parts of the idle clock outside the stage: the darkening surround and the clock while it
// is still in the header. Once per frame, before the stage is drawn.
void Ui::frameIdleClock(uint32_t now) {
  const IdleClockLayout clock = idleClockLayout(now);
  const uint16_t surround = rgb(57, 51, 78);
  if (!_idleClockFramed || _idleClockExitAt) {
    _lcd.fillRect(0, 0, W, STAGE_Y, blend(HEADER_BG, surround, clock.progress));
    _lcd.fillRect(0, STAGE_Y + STAGE_H, W, 320 - STAGE_Y - STAGE_H, blend(BG, surround, clock.progress));
    if (now - _idleClockAt >= CLOCK_GLIDE_MS) _idleClockFramed = true;
  }
  if (clock.y < STAGE_Y + 29) {
    _lcd.setClipRect(0, 0, W, STAGE_Y);
    drawLcdClock(_lcd, clock.text, clock.period, clock.x, clock.y, clock.size);
    _lcd.clearClipRect();
  }
}

void Ui::drawIdleClock(uint32_t now) const {
  const IdleClockLayout clock = idleClockLayout(now);
  if (clock.progress < 0.5f) drawRoomHud(now);
  if (clock.progress > 0.55f) {
    const int halfWidth = lroundf(78 * clock.size) + (*clock.period ? 8 : 0);
    const int halfHeight = lroundf(27 * clock.size);
    _stage.fillRectAlpha(clock.x - halfWidth, clock.y - STAGE_Y - halfHeight, 2 * halfWidth, 2 * halfHeight,
                         lroundf(92 * ease((clock.progress - 0.55f) / 0.45f)), rgb(19, 21, 35));
  }
  drawLcdClock(_stage, clock.text, clock.period, clock.x, clock.y - STAGE_Y, clock.size);
}

void Ui::trackFeedback(uint32_t now) {
  const uint8_t cat = _pet.selected();
  const int energy = _pet.stats().energy / 10;
  const int love = _pet.affection();
  if (cat != _feedbackCat || now - _feedbackAt >= 2200) {
    _energyDelta = _loveDelta = 0;
  }
  if (cat == _feedbackCat) {
    const int gain = max(0, energy - _lastEnergy);
    if (gain || love != _lastLove) {
      _energyDelta += gain;
      _loveDelta += love - _lastLove;
      _feedbackAt = now;
    }
  }
  _feedbackCat = cat;
  _lastEnergy = energy;
  _lastLove = love;
}

void Ui::drawOptions(const char* message) {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextColor(pal::white);
  _lcd.drawString(message ? message : _pet.testMode() ? "Test settings" : "Settings", W / 2, HEADER_H / 2);
  const char* labels[] = {"Get app", "Set up Wi-Fi", "Calibrate touch", "Backlight",
                          _clock12Hour ? "Clock format: AM/PM" : "Clock format: 24-hour",
                          "Care difficulty",
#if CYBERCAT_TEST_BUILD
                          _pet.testMode() ? "Test controls" : "Start test mode",
#endif
                          _pet.testMode() ? "Discard test session" : "Reset everything", "Back"};
  const int rows[] = {APP_ROW_Y, WIFI_ROW_Y, CALIBRATE_ROW_Y, BACKLIGHT_ROW_Y, CLOCK_FORMAT_ROW_Y, CARE_ROW_Y,
#if CYBERCAT_TEST_BUILD
                      TEST_ROW_Y,
#endif
                      RESET_ROW_Y, SETTINGS_BACK_Y};
  _lcd.setFont(&fonts::FreeSansBold9pt7b);
  for (int i = 0; i < int(sizeof(rows) / sizeof(rows[0])); ++i) {
    if (_pet.testMode() && rows[i] >= WIFI_ROW_Y && rows[i] < CARE_ROW_Y) continue;
    _lcd.fillRoundRect(14, rows[i], W - 28, SETTINGS_ROW_H, 8, rows[i] == RESET_ROW_Y ? rgb(151, 61, 77) : HEADER_BG);
    _lcd.drawString(labels[i], W / 2, rows[i] + SETTINGS_ROW_H / 2);
  }
  if (_pet.testMode()) {
    _lcd.setFont(&fonts::Font2);
    _lcd.setTextColor(pal::ink);
    _lcd.drawString("Temporary household", W / 2, 79);
    _lcd.drawString("Cat changes are never saved", W / 2, 101);
  }
}

void Ui::drawAppDownload() {
  // QR modules for https://github.com/Quick-Flash/CyberCat/releases, low error correction.
  constexpr uint32_t modules[] = {
  0x1fdd947f,
  0x1056a541,
  0x1740505d,
  0x174bf75d,
  0x175f025d,
  0x10579b41,
  0x1fd5557f,
  0x0011ce00,
  0x0ab6fbdf,
  0x11df54ac,
  0x0110c5d4,
  0x0a001882,
  0x0610a751,
  0x11f52b28,
  0x0733e66a,
  0x09fcc0a7,
  0x06ab75d5,
  0x15ef4e05,
  0x05d1a37d,
  0x08741c15,
  0x1dfae0d5,
  0x1f158d00,
  0x075dc77f,
  0x09195641,
  0x0df2755d,
  0x1618295d,
  0x0ffec75d,
  0x0ab08741,
  0x05ca777f
  };
  constexpr int size = sizeof(modules) / sizeof(modules[0]);
  constexpr int scale = 5, quiet = 4 * scale;
  constexpr int width = size * scale + 2 * quiet;
  constexpr int x = (W - width) / 2, y = 59;
  _lcd.fillScreen(BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold9pt7b);
  _lcd.setTextColor(pal::ink);
  _lcd.drawString("Download CyberCat", W / 2, 24);
  _lcd.fillRect(x, y, width, width, pal::white);
  for (int row = 0; row < size; ++row) {
    for (int col = 0; col < size; ++col) {
      if (modules[row] & (1u << col))
        _lcd.fillRect(x + quiet + col * scale, y + quiet + row * scale, scale, scale, rgb(0, 0, 0));
    }
  }
  _lcd.setFont(&fonts::Font2);
  _lcd.drawString("Scan and open cybercat.apk", W / 2, 255);
  _lcd.fillRoundRect(14, BACK_ROW_Y, W - 28, SETTINGS_ROW_H, 8, HEADER_BG);
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Back", W / 2, BACK_ROW_Y + SETTINGS_ROW_H / 2);
}

#if CYBERCAT_TEST_BUILD
void Ui::drawTest(const char* message) {
  _lcd.fillScreen(BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Test mode", W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::Font2);
  const auto button = [&](int x, int y, int width, int height, const char* label, uint16_t color = HEADER_BG) {
    _lcd.fillRoundRect(x, y, width, height, 5, color);
    _lcd.setTextColor(pal::white);
    _lcd.drawString(label, x + width / 2, y + height / 2);
  };
  const auto arrowPair = [&](int y, const char* label, const char* left = "-", const char* right = "+") {
    button(14, y, 43, TEST_ROW_H, left);
    button(183, y, 43, TEST_ROW_H, right);
    _lcd.setTextColor(pal::ink);
    _lcd.drawString(label, W / 2, y + TEST_ROW_H / 2);
  };
  const char* tabs[] = {"Stats", "Age/health", "Family"};
  for (int i = 0; i < 3; ++i) {
    button(BTN_X[i], TEST_TAB_Y, BTN_W, TEST_ROW_H, tabs[i], i == _testTab ? rgb(78, 119, 106) : HEADER_BG);
  }
  char label[38];
  snprintf(label, sizeof(label), "%s (%u/%u)", _pet.name(_pet.selected()), unsigned(_pet.selected() + 1), unsigned(_pet.count()));
  arrowPair(TEST_CAT_Y, label, "<", ">");
  if (_testTab == 0) {
    const auto& st = _pet.stats();
    const unsigned values[] = {unsigned(st.food / 10), unsigned(st.fun / 10), unsigned(st.energy / 10), unsigned(st.health / 10), _pet.affection()};
    const char* names[] = {"Food", "Play", "Energy", "Health", "Love"};
    for (int i = 0; i < 5; ++i) {
      snprintf(label, sizeof(label), "%s %u%%", names[i], values[i]);
      arrowPair(TEST_FIRST_Y + i * TEST_ROW_GAP, label);
    }
  } else if (_testTab == 1) {
    snprintf(label, sizeof(label), "%lu days old", (unsigned long)(_pet.ageMinutes() / 1440));
    arrowPair(TEST_FIRST_Y, label, "-1 day", "+1 day");
    const char* ages[] = {"Kitten", "Young", "Adult"};
    const char* health[] = {"Healthy", "Sick", "Needs vet"};
    const int illness = _pet.needsVet(_pet.selected()) ? 2 : _pet.sick(_pet.selected()) ? 1 : 0;
    for (int i = 0; i < 3; ++i) {
      button(BTN_X[i], TEST_FIRST_Y + TEST_ROW_GAP, BTN_W, TEST_ROW_H, ages[i],
             i == static_cast<int>(_pet.stage()) ? rgb(78, 119, 106) : HEADER_BG);
      button(BTN_X[i], TEST_FIRST_Y + 3 * TEST_ROW_GAP, BTN_W, TEST_ROW_H, health[i],
             i == illness ? rgb(78, 119, 106) : HEADER_BG);
    }
  } else {
    if (_pet.count() > 1) {
      arrowPair(TEST_FIRST_Y, "", "<", ">");
      _lcd.setFont(&fonts::Font0);
      _lcd.drawString(_pet.name(_testOther), W / 2, TEST_FIRST_Y + 6);
      snprintf(label, sizeof(label), "%s  %+d", _pet.relationshipLabel(_pet.selected(), _testOther),
               _pet.bond(_pet.selected(), _testOther));
      _lcd.drawString(label, W / 2, TEST_FIRST_Y + 18);
      _lcd.setFont(&fonts::Font2);
    } else {
      _lcd.setTextColor(pal::ink);
      _lcd.drawString("Add an adult to test relationships", W / 2, TEST_FIRST_Y + TEST_ROW_H / 2);
    }
    const char* actions[] = {"Friends", "Pair", "Have kitten"};
    for (int i = 0; i < 3; ++i) {
      button(BTN_X[i], TEST_FIRST_Y + TEST_ROW_GAP, BTN_W, TEST_ROW_H, actions[i],
             _pet.count() > 1 ? HEADER_BG : rgb(138, 125, 140));
    }
    button(14, TEST_FIRST_Y + 2 * TEST_ROW_GAP, 102, TEST_ROW_H, "Add female");
    button(124, TEST_FIRST_Y + 2 * TEST_ROW_GAP, 102, TEST_ROW_H, "Add male");
  }
  _lcd.setTextColor(pal::ink);
  _lcd.setFont(&fonts::Font0);
  _lcd.drawString(message ? message : "Unlimited coins. Temporary changes.", W / 2, 251);
  _lcd.setFont(&fonts::Font2);
  button(14, BACK_ROW_Y, 102, OPTION_ROW_H, "Back to room");
  button(124, BACK_ROW_Y, 102, OPTION_ROW_H, "Discard & exit", rgb(151, 61, 77));
}

void Ui::pressTest(int x, int y) {
  const int cat = _pet.selected(), count = _pet.count();
  const int arrow = x >= 14 && x < 57 ? -1 : x >= 183 && x < 226 ? 1 : 0;
  int column = -1;
  for (int i = 0; i < 3; ++i) if (x >= BTN_X[i] && x < BTN_X[i] + BTN_W) column = i;
  const char* message = nullptr;
  if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
    if (x >= 124 && x < 226) ESP.restart();
    if (x >= 14 && x < 116) {
      enterRoom(cat);
      _mode = Mode::Play;
      redrawAll();
    }
    return;
  }
  if (column >= 0 && y >= TEST_TAB_Y && y < TEST_TAB_Y + TEST_ROW_H) {
    _testTab = column;
  } else if (arrow && y >= TEST_CAT_Y && y < TEST_CAT_Y + TEST_ROW_H) {
    _pet.select((cat + count + arrow) % count);
  } else {
    if (y < TEST_FIRST_Y || (y - TEST_FIRST_Y) % TEST_ROW_GAP >= TEST_ROW_H) return;
    const int row = (y - TEST_FIRST_Y) / TEST_ROW_GAP;
    if (_testTab == 0 && row < 5 && arrow) {
      _pet.changeTestStat(static_cast<Pet::TestStat>(row), arrow * 10);
    } else if (_testTab == 1 && row == 0 && arrow) {
      _pet.changeTestAge(arrow);
    } else if (_testTab == 1 && row == 1 && column >= 0) {
      _pet.setTestAge(static_cast<Stage>(column));
    } else if (_testTab == 1 && row == 3 && column >= 0) {
      _pet.setTestIllness(column != 0, column == 2);
    } else if (_testTab == 2 && row == 0 && count > 1 && arrow) {
      do { _testOther = (_testOther + count + arrow) % count; } while (_testOther == cat);
    } else if (_testTab == 2 && row == 1 && column >= 0) {
      message = count > 1 ? _pet.testRelationship(_testOther, static_cast<Pet::TestRelationship>(column)) : "Add another cat first";
    } else if (_testTab == 2 && row == 2 && x >= 14 && x < 226 && (x < 116 || x >= 124)) {
      if (_pet.addTestCat(x < 116 ? Gender::Female : Gender::Male)) {
        _testOther = _pet.count() - 1;
        message = "Adult added. Check Rooms";
      } else message = "House full";
    } else return;
  }
  if (_testOther >= _pet.count() || _testOther == _pet.selected()) _testOther = (_pet.selected() + 1) % _pet.count();
  drawTest(message);
}

#endif

void Ui::drawBacklight(bool full, bool saveFailed) {
  _lcd.setTextDatum(textdatum_t::middle_center);
  if (full) {
    _lcd.fillScreen(BG);
    _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
    _lcd.setFont(&fonts::FreeSansBold12pt7b);
    _lcd.setTextColor(pal::white);
    _lcd.drawString("Backlight", W / 2, HEADER_H / 2);
    _lcd.fillRoundRect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, HEADER_BG);
    _lcd.setFont(&fonts::FreeSansBold9pt7b);
    _lcd.drawString("Save & Back", W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
  }

  const char* labels[] = {"Day brightness", "Night brightness", "Night starts", "Night ends"};
  const uint8_t values[] = {_backlight.day, _backlight.night, _backlight.start, _backlight.end};
  _lcd.setFont(&fonts::Font2);
  for (int i = 0; i < 4; ++i) {
    const int y = LIGHT_CONTROL_Y + i * LIGHT_CONTROL_GAP;
    _lcd.fillRoundRect(14 + LIGHT_BUTTON_W + 4, y, W - 2 * (14 + LIGHT_BUTTON_W + 4), LIGHT_CONTROL_H, 5,
                       _backlightPreview == i ? rgb(216, 231, 212) : rgb(238, 225, 208));
    _lcd.setTextColor(pal::ink);
    _lcd.drawString(labels[i], W / 2, y + 9);
    char value[12];
    if (i < 2) snprintf(value, sizeof(value), "%u%%", unsigned(values[i]));
    else {
      char digits[6];
      const char* period = formatClock(digits, sizeof(digits), values[i] * 30, _clock12Hour);
      snprintf(value, sizeof(value), "%s%s%s", digits, *period ? " " : "", period);
    }
    _lcd.drawString(value, W / 2, y + 25);
    if (full) {
      _lcd.fillRoundRect(14, y, LIGHT_BUTTON_W, LIGHT_CONTROL_H, 5, HEADER_BG);
      _lcd.fillRoundRect(W - 14 - LIGHT_BUTTON_W, y, LIGHT_BUTTON_W, LIGHT_CONTROL_H, 5, HEADER_BG);
      _lcd.setTextColor(pal::white);
      _lcd.drawString("-", 14 + LIGHT_BUTTON_W / 2, y + LIGHT_CONTROL_H / 2);
      _lcd.drawString("+", W - 14 - LIGHT_BUTTON_W / 2, y + LIGHT_CONTROL_H / 2);
    }
  }
  const int scheduleY = LIGHT_CONTROL_Y + 4 * LIGHT_CONTROL_GAP;
  _lcd.fillRoundRect(14, scheduleY, W - 28, LIGHT_CONTROL_H, 5,
                     _backlight.enabled ? rgb(78, 119, 106) : HEADER_BG);
  _lcd.setTextColor(pal::white);
  _lcd.drawString(_backlight.enabled ? "Night schedule: On" : "Night schedule: Off", W / 2, scheduleY + LIGHT_CONTROL_H / 2);
  _lcd.fillRect(0, scheduleY + LIGHT_CONTROL_H, W, BACK_ROW_Y - scheduleY - LIGHT_CONTROL_H, BG);
  _lcd.setTextColor(pal::ink);
  if (saveFailed) _lcd.drawString("Could not save. Tap to retry.", W / 2, 258);
  else if (_backlight.enabled && _backlight.start == _backlight.end) _lcd.drawString("Same times: no night hours", W / 2, 258);
  else if (_backlight.enabled && _backlightLocalMinute < 0) _lcd.drawString("Sync clock to use night hours", W / 2, 258);
}

void Ui::drawCare() {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Care difficulty", W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::Font2);
  for (int control = 0; control < 2; ++control) {
    const int y = 72 + control * 82;
    const uint8_t selected = control ? _pet.careGain() : _pet.careDrain();
    _lcd.setTextColor(pal::ink);
    _lcd.drawString(control ? "Recovery and gains" : "Stat drain and losses", W / 2, y);
    for (uint8_t level = 0; level < Pet::CARE_LEVELS; ++level) {
      const int x = 10 + level * 44;
      _lcd.fillRoundRect(x, y + 15, 41, 36, 5, level == selected ? rgb(78, 119, 106) : HEADER_BG);
      _lcd.setTextColor(pal::white);
      char label[6];
      snprintf(label, sizeof(label), "%u%%", unsigned(control ? Pet::gainPercent(level) : Pet::drainPercent(level)));
      _lcd.drawString(label, x + 20, y + 33);
    }
  }
  _lcd.setTextColor(pal::ink);
  _lcd.drawString("Lower drain for easier care", W / 2, 232);
  _lcd.fillRoundRect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Back", W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
}

void Ui::drawPaint(const char* message) {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Room color", W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::Font2);
  for (int i = 0; i < Pet::ROOM_COLORS; ++i) {
    const int x = 14 + i % 2 * 112, y = 65 + i / 2 * 53;
    _lcd.fillRoundRect(x, y, 100, 44, 8, ROOM_PAINTS[i]);
    if (i == _pet.roomColor(_roomCat)) _lcd.drawRoundRect(x, y, 100, 44, 8, pal::ink);
    _lcd.setTextColor(pal::ink);
    _lcd.drawString(PAINT_NAMES[i], x + 50, y + 22);
  }
  if (message) _lcd.drawString(message, W / 2, 242);
  _lcd.fillRoundRect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Back", W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
}

void Ui::drawShop(const char* message) {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextColor(pal::white);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.drawString("Shop", W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::Font2);
  constexpr const char* tabs[] = {"Toys", "Furniture", "Clothes", "Services"};
  for (int i = 0; i < 4; ++i) {
    const int left = SHOP_TABS[i], width = SHOP_TABS[i + 1] - left - 3;
    _lcd.fillRoundRect(left, 39, width, 23, 5, i == static_cast<int>(_shopTab) ? rgb(78, 119, 106) : HEADER_BG);
    _lcd.drawString(tabs[i], left + width / 2, 50);
  }
  char status[38];
  const bool furniture = _shopTab == ShopTab::Furniture;
  const bool clothes = _shopTab == ShopTab::Clothes;
  const bool services = _shopTab == ShopTab::Services;
  if (furniture || clothes || services) {
    snprintf(status, sizeof(status), "%s%s   %u coins", _pet.name(furniture ? _roomCat : _pet.selected()),
             furniture ? "'s room" : "", unsigned(_pet.coins()));
  } else snprintf(status, sizeof(status), "%u coins", unsigned(_pet.coins()));
  _lcd.setTextColor(pal::ink);
  _lcd.drawString(_pet.testMode() ? "Test mode: Unlimited coins" : status, W / 2, 75);

  const int rowGap = clothes ? CLOTHES_ROW_GAP : STORE_ROW_GAP;
  const int rowHeight = clothes ? CLOTHES_ROW_H : STORE_ROW_H;
  const int first = furniture ? _furniturePage * FURNITURE_ROWS : 0;
  const int rows = furniture ? min(FURNITURE_ROWS, PAINT_ENTRY + 1 - first) : clothes ? static_cast<int>(Outfit::Count) : 3;
  for (int row = 0; row < rows; ++row) {
    const int i = first + row;
    const int y = STORE_ROW_Y + row * rowGap;
    const int center = y + rowHeight / 2;
    _lcd.fillRoundRect(14, y, W - 28, rowHeight, 6, HEADER_BG);
    _lcd.setFont(&fonts::Font2);
    _lcd.setTextDatum(textdatum_t::middle_left);
    _lcd.setTextColor(pal::white);
    if (furniture && i == PAINT_ENTRY) {
      _lcd.fillRoundRect(23, center - 8, 19, 16, 4, ROOM_PAINTS[_pet.roomColor(_roomCat)]);
      _lcd.drawString("Room color", 49, center);
      continue;
    }
    if (!services || i > 0) drawShopPreview(_lcd, 32, center, services ? i + 2 : i, furniture, clothes, _pet.coat(_pet.selected()), _pet.features(_pet.selected()));
    _lcd.drawString(furniture ? DECOR_ITEMS[i] : clothes ? CLOTHES_ITEMS[i] : services ? SERVICE_ITEMS[i] : TOY_ITEMS[i],
                    services && i == 0 ? 26 : 49, furniture ? y + 7 : center);
    if (furniture && _pet.ownsDecor(_roomCat, static_cast<Decor>(i))) {
      strlcpy(status, _pet.decorPlaced(_roomCat, static_cast<Decor>(i)) ? "Move" : "Place", sizeof(status));
    } else if (clothes && _pet.ownsOutfit(static_cast<Outfit>(i))) {
      strlcpy(status, _pet.outfit(_pet.selected()) == static_cast<Outfit>(i) ? "Wearing" : "Equip", sizeof(status));
    } else if (services && i == 2 && _pet.roomReady()) {
      strlcpy(status, "Vacant", sizeof(status));
    } else if (services && i >= 1 && _pet.count() >= Pet::MAX_CATS) {
      strlcpy(status, "House full", sizeof(status));
    } else if (!services && !furniture && !clothes && _pet.owns(TOY_PURCHASES[i])) {
      strlcpy(status, "Owned", sizeof(status));
    } else {
      const uint16_t servicePrices[] = {Pet::RENAME_PRICE, Pet::price(Purchase::Adopt), Pet::ROOM_PRICE};
      const uint16_t cost = furniture ? Pet::price(static_cast<Decor>(i)) : clothes ? Pet::price(static_cast<Outfit>(i)) :
                            services ? servicePrices[i] : Pet::price(TOY_PURCHASES[i]);
      snprintf(status, sizeof(status), "%u coins", unsigned(cost));
    }
    if (furniture) {
      _lcd.setFont(&fonts::Font0);
      _lcd.drawString(status, 49, y + 20);
    } else {
      _lcd.setTextDatum(textdatum_t::middle_right);
      _lcd.drawString(status, W - 26, center);
    }
  }
  _lcd.setFont(&fonts::Font2);
  _lcd.setTextDatum(textdatum_t::middle_center);
  if (message) {
    _lcd.setTextColor(pal::ink);
    _lcd.drawString(message, W / 2, 251);
  }
  _lcd.fillRoundRect(14, BACK_ROW_Y, furniture ? 98 : W - 28, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Back", furniture ? 63 : W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
  if (furniture) {
    _lcd.fillRoundRect(128, BACK_ROW_Y, 98, OPTION_ROW_H, 8, HEADER_BG);
    snprintf(status, sizeof(status), "Next  %u/%d", unsigned(_furniturePage + 1), FURNITURE_PAGES);
    _lcd.drawString(status, 177, BACK_ROW_Y + OPTION_ROW_H / 2);
  }
}

bool Ui::showsDecor(Decor item) const {
  return (_mode == Mode::PlaceDecor && _placingDecor == item) || _pet.decorPlaced(_roomCat, item);
}

int Ui::decorX(Decor item) const {
  return _mode == Mode::PlaceDecor && _placingDecor == item ? _decorPreviewX : _pet.decorPosition(_roomCat, item);
}

void Ui::drawPlacement(const char* message) {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setTextColor(pal::white);
  _lcd.drawString(DECOR_ITEMS[static_cast<uint8_t>(_placingDecor)], W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::Font2);
  _lcd.setTextColor(pal::ink);
  _lcd.drawString(message ? message : "Drag to position", W / 2, 49);
  char save[18] = "Place";
  if (!_pet.ownsDecor(_roomCat, _placingDecor)) snprintf(save, sizeof(save), "Place %uc", unsigned(Pet::price(_placingDecor)));
  const bool removable = _pet.decorPlaced(_roomCat, _placingDecor);
  const char* buttons[] = {"Back", removable ? "Remove" : nullptr, save};
  for (int i = 0; i < 3; ++i) if (buttons[i]) {
    _lcd.fillRoundRect(5 + i * 79, BTN_Y, 72, BTN_H, 8, i == 2 ? rgb(62, 112, 91) : HEADER_BG);
    _lcd.setTextColor(pal::white);
    _lcd.drawString(buttons[i], 41 + i * 79, BTN_Y + BTN_H / 2);
  }
  renderPlacement();
}

void Ui::renderPlacement() {
  present(STAGE_Y, STAGE_H, [this] {
    drawRoom(_darkness);
    constexpr uint16_t marker = rgb(252, 247, 221);
    const int x = _decorPreviewX;
    _stage.fillTriangle(x - 5, ROOM_FLOOR_Y + 12, x + 5, ROOM_FLOOR_Y + 12, x, ROOM_FLOOR_Y + 4, marker);
  });
}

void Ui::movePlacement(int x) {
  constexpr int margins[] = {41, 60, 19, 33, 21, 16, 18, 15, 26, 20, 14, 17};
  const int margin = margins[static_cast<uint8_t>(_placingDecor)];
  const int position = constrain(x, margin, W - 1 - margin);
  if (position == _decorPreviewX) return;
  _decorPreviewX = position;
  renderPlacement();
}

void Ui::pressPlacement(int x, int y) {
  if (y >= STAGE_Y && y < STAGE_Y + STAGE_H) {
    movePlacement(x);
    return;
  }
  if (y < BTN_Y || y >= BTN_Y + BTN_H) return;
  if (x < 79) {
    _mode = Mode::Shop;
    drawShop();
    return;
  }
  const bool place = x >= 158;
  if (!place && !_pet.decorPlaced(_roomCat, _placingDecor)) return;
  if (!_pet.setDecor(_roomCat, _placingDecor, _decorPreviewX, place)) {
    drawPlacement("Need coins or save unavailable");
    return;
  }
  if (_placingDecor == Decor::Perch) {
    if (_perchGoal) _walkTarget = lroundf(_catX);
    if (_otherPerchGoal) _otherWalkFrom = _otherWalkTo = _otherX;
    _perchGoal = _otherPerchGoal = false;
  }
  _mode = Mode::Shop;
  drawShop();
}

int Ui::roomEntries(int8_t* entries) const {
  const bool hosts = _mode == Mode::Invite, guests = _mode == Mode::InviteGuest;
  int size = 0;
  for (uint8_t cat = 0; cat < _pet.count(); ++cat) {
    if ((hosts || guests) && _pet.homeRoom(cat) != cat) continue;
    if (guests && cat == _hostDraft) continue;
    entries[size++] = cat;
  }
  if (!hosts && !guests) {
    if (_pet.count() < Pet::MAX_CATS) entries[size++] = SPARE_ENTRY;
    if (_pet.occupiedRooms() >= 2 || !_familyRoom) entries[size++] = INVITE_ENTRY;
  }
  return size;
}

void Ui::drawRooms() {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextColor(pal::white);
  const bool hosts = _mode == Mode::Invite, guests = _mode == Mode::InviteGuest;
  _lcd.drawString(hosts ? "Pick host room" : guests ? "Invite which cat?" : "Rooms", W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::Font2);
  _lcd.setTextColor(pal::ink);
  char label[42];
  if (hosts || guests) strlcpy(label, hosts ? "Choose where the cats meet" : "Choose a cat to visit", sizeof(label));
  else snprintf(label, sizeof(label), "%u/%u rooms%s", unsigned(_pet.occupiedRooms()), unsigned(Pet::MAX_CATS),
                _pet.roomReady() ? "  |  1 vacant" : _pet.count() > _pet.occupiedRooms() ? "  |  Kittens with parents" : "");
  _lcd.drawString(label, W / 2, 50);

  int8_t entries[Pet::MAX_CATS + 2];
  const int size = roomEntries(entries);
  const int pages = max(1, (size + ROOMS_PER_PAGE - 1) / ROOMS_PER_PAGE);
  _roomsPage = min(int(_roomsPage), pages - 1);
  constexpr const char* conditions[] = {"", "Sick", "Low health", "Hungry", "Needs play", "Tired"};
  for (int row = 0; row < ROOMS_PER_PAGE; ++row) {
    const int index = _roomsPage * ROOMS_PER_PAGE + row;
    if (index >= size) break;
    const int cat = entries[index];
    const int y = ITEM_ROW_Y + row * ITEM_ROW_GAP;
    const bool current = cat == _roomCat && !hosts && !guests;
    _lcd.fillRoundRect(14, y, W - 28, ITEM_ROW_H, 7, current ? rgb(91, 100, 128) : HEADER_BG);
    _lcd.setTextColor(pal::white);
    if (cat >= 0) {
      const Attention attention = _pet.attention(cat);
      const uint8_t home = _pet.homeRoom(cat);
      _lcd.setTextDatum(textdatum_t::middle_left);
      if (home != cat) snprintf(label, sizeof(label), "%s with %s", _pet.name(cat), _pet.name(home));
      else snprintf(label, sizeof(label), guests ? "%s" : "%s's room", _pet.name(cat));
      _lcd.drawString(label, 23, y + (attention != Attention::None ? 9 : ITEM_ROW_H / 2));
      if (attention != Attention::None) {
        _lcd.setTextColor(rgb(255, 191, 161));
        _lcd.setFont(&fonts::Font0);
        _lcd.drawString(conditions[static_cast<uint8_t>(attention)], 23, y + 23);
        _lcd.setFont(&fonts::Font2);
      }
    } else {
      _lcd.setTextDatum(textdatum_t::middle_center);
      if (cat == SPARE_ENTRY) {
        if (_pet.roomReady()) strlcpy(label, "Vacant room - go to shelter", sizeof(label));
        else snprintf(label, sizeof(label), "Buy spare room   %u coins", unsigned(Pet::ROOM_PRICE));
      } else strlcpy(label, !_familyRoom ? "End visit" : "Invite a cat", sizeof(label));
      _lcd.drawString(label, W / 2, y + ITEM_ROW_H / 2);
    }
  }
  _lcd.setTextDatum(textdatum_t::middle_center);
  if (pages > 1) {
    _lcd.setTextColor(pal::ink);
    snprintf(label, sizeof(label), "%u / %d", unsigned(_roomsPage + 1), pages);
    _lcd.drawString(label, W / 2, ROOM_NAV_Y + ROOM_NAV_H / 2);
    _lcd.setTextColor(pal::white);
    if (_roomsPage > 0) {
      _lcd.fillRoundRect(14, ROOM_NAV_Y, 72, ROOM_NAV_H, 6, HEADER_BG);
      _lcd.drawString("Prev", 50, ROOM_NAV_Y + ROOM_NAV_H / 2);
    }
    if (_roomsPage + 1 < pages) {
      _lcd.fillRoundRect(154, ROOM_NAV_Y, 72, ROOM_NAV_H, 6, HEADER_BG);
      _lcd.drawString("Next", 190, ROOM_NAV_Y + ROOM_NAV_H / 2);
    }
  }
  _lcd.setTextColor(pal::white);
  _lcd.fillRoundRect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.drawString("Back", W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
}

void Ui::drawItems() {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Items", W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::Font2);
  _lcd.setTextColor(pal::ink);
  _lcd.drawString("Choose an item for the room", W / 2, 50);
  const bool available[] = {true, true, _pet.owns(Purchase::Laser), _pet.owns(Purchase::Feather), _pet.owns(Purchase::Ball)};
  for (size_t i = 0; i < sizeof(TOOL_NAMES) / sizeof(*TOOL_NAMES); ++i) {
    const int y = ITEM_ROW_Y + i * ITEM_ROW_GAP;
    const uint16_t color = i == static_cast<size_t>(_tool) ? rgb(78, 119, 106) : available[i] ? HEADER_BG : rgb(112, 103, 124);
    _lcd.fillRoundRect(14, y, W - 28, ITEM_ROW_H, 7, color);
    _lcd.setTextColor(pal::white);
    _lcd.setTextDatum(textdatum_t::middle_left);
    _lcd.drawString(TOOL_NAMES[i], 27, y + ITEM_ROW_H / 2);
    if (!available[i]) {
      _lcd.setTextDatum(textdatum_t::middle_right);
      _lcd.drawString("Shop", W - 27, y + ITEM_ROW_H / 2);
    } else if (i == static_cast<size_t>(Tool::Ball) && _balls[_roomCat].placed) {
      _lcd.fillRoundRect(135, y + 3, 86, ITEM_ROW_H - 6, 5, rgb(115, 77, 107));
      _lcd.setTextDatum(textdatum_t::middle_center);
      _lcd.drawString("Put away", 178, y + ITEM_ROW_H / 2);
    }
  }
  _lcd.fillRoundRect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.drawString("Back", W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
}

void Ui::openName(Mode returnTo) {
  _nameReturn = returnTo;
  _mode = Mode::Name;
  _nameDraft[0] = '\0';
  drawName();
}

void Ui::drawName() {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextColor(pal::white);
  _lcd.drawString(_creatingCat ? "Name cat" : "Rename cat", W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::Font2);
  _lcd.setTextColor(pal::white);
  for (size_t i = 0; i < sizeof(KEYS) - 1; ++i) {
    const int x = 6 + i % 6 * KEY_W, y = KEY_TOP + i / 6 * KEY_H;
    _lcd.fillRoundRect(x + 1, y + 1, KEY_W - 2, KEY_H - 2, 4, HEADER_BG);
    const char letter[] = {KEYS[i], '\0'};
    const char* label = KEYS[i] == ' ' ? "Space" : KEYS[i] == '<' ? "Del" : letter;
    _lcd.drawString(label, x + KEY_W / 2, y + KEY_H / 2);
  }
  _lcd.fillRoundRect(14, BACK_ROW_Y, 98, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.fillRoundRect(128, BACK_ROW_Y, 98, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.setTextColor(pal::white);
  if (!_creatingCat) _lcd.drawString("Cancel", 63, BACK_ROW_Y + OPTION_ROW_H / 2);
  char confirm[20];
  snprintf(confirm, sizeof(confirm), "Pay %u coins", unsigned(Pet::RENAME_PRICE));
  _lcd.drawString(_creatingCat ? "Next" : confirm, 177, BACK_ROW_Y + OPTION_ROW_H / 2);
  drawNameEntry();
}

void Ui::drawNameEntry(const char* message) {
  present(NAME_Y, NAME_H, [this] {
    _stage.fillRect(0, 0, W, NAME_H, BG);
    _stage.setTextDatum(textdatum_t::middle_center);
    _stage.setFont(&fonts::FreeSansBold12pt7b);
    _stage.setTextColor(pal::ink);
    _stage.drawString(_nameDraft[0] ? _nameDraft : _creatingCat ? "Type a name" : _pet.name(_pet.selected()), W / 2, NAME_H / 2);
  });

  const int messageX = 6 + 4 * KEY_W;
  const int messageY = KEY_TOP + 4 * KEY_H;
  _lcd.fillRect(messageX, messageY, W - messageX, KEY_H, BG);
  if (message) {
    _lcd.setTextDatum(textdatum_t::middle_center);
    _lcd.setFont(&fonts::Font0);
    _lcd.setTextColor(pal::ink);
    _lcd.drawString(message, (messageX + W) / 2, messageY + KEY_H / 2);
  }
}

void Ui::drawProfile(bool full, const char* message) {
  if (full) {
    _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
    _lcd.setTextDatum(textdatum_t::middle_center);
    _lcd.setFont(&fonts::FreeSansBold12pt7b);
    _lcd.setTextColor(pal::white);
    _lcd.drawString(_nameDraft, W / 2, HEADER_H / 2);
  }
  present(HEADER_H, STAGE_H, [this] {
    _stage.fillScreen(BG);
    _stage.fillRoundRect(24, 3, W - 48, 77, 12, rgb(239, 223, 206));
    _stage.fillEllipse(W / 2 + 9, 72, 38, 4, rgb(219, 196, 180));
    CatPose preview;
    preview.scale = 0.65f;
    colorCat(preview, _draftCoat, _draftFeatures);
    drawCatSitting(_stage, W / 2 - 5, 73, preview);
    _stage.setFont(&fonts::Font2);
    _stage.setTextDatum(textdatum_t::middle_center);
    const char* labels[] = {"Coat", "Body", "Ears", "Belly", "Gender"};
    const char* values[] = {
      COAT_NAMES[static_cast<int>(_draftCoat)], BODY_NAMES[static_cast<int>(_draftFeatures.body)],
      EAR_NAMES[static_cast<int>(_draftFeatures.ears)], BELLY_NAMES[static_cast<int>(_draftFeatures.belly)],
      GENDER_NAMES[static_cast<int>(_draftGender)],
    };
    for (int row = 0; row < 5; ++row) {
      const int y = PROFILE_Y + row * PROFILE_GAP;
      _stage.fillRoundRect(14, y, 42, PROFILE_ROW_H, 5, HEADER_BG);
      _stage.fillRoundRect(184, y, 42, PROFILE_ROW_H, 5, HEADER_BG);
      _stage.setTextColor(pal::white);
      _stage.drawString("<", 35, y + PROFILE_ROW_H / 2);
      _stage.drawString(">", 205, y + PROFILE_ROW_H / 2);
      char text[26];
      snprintf(text, sizeof(text), "%s %s", labels[row], values[row]);
      _stage.setTextColor(pal::ink);
      _stage.drawString(text, W / 2, y + PROFILE_ROW_H / 2);
    }
  });
  if (full || message) {
    const int footerY = HEADER_H + STAGE_H;
    present(footerY, 320 - footerY, [this, footerY, message] {
      _stage.fillRect(0, 0, W, 320 - footerY, BG);
      _stage.setTextColor(pal::ink);
      if (message) _stage.drawString(message, W / 2, 18);
      for (int i = 0; i < 2; ++i) {
        const int x = i ? 128 : 14;
        _stage.fillRoundRect(x, BACK_ROW_Y - footerY, 98, OPTION_ROW_H, 8, HEADER_BG);
        _stage.setTextColor(pal::white);
        _stage.drawString(i ? "Start" : "Back", x + 49, BACK_ROW_Y - footerY + OPTION_ROW_H / 2);
      }
    });
  }
}

void Ui::drawShelter(const char* message) {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Cat shelter", W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::Font2);
  _lcd.setTextColor(pal::ink);
  char text[45];
  snprintf(text, sizeof(text), "%u coins to adopt  |  %u saved", unsigned(Pet::price(Purchase::Adopt)), unsigned(_pet.coins()));
  _lcd.drawString(text, W / 2, 49);
  for (uint8_t slot = 0; slot < Pet::SHELTER_COUNT; ++slot) {
    const int y = SHOP_ROW_Y + slot * SHOP_ROW_GAP;
    const Pet::ShelterCat cat = Pet::shelterCat(_shelterDay, slot);
    const bool available = _pet.shelterAvailable(_shelterDay, slot);
    _lcd.fillRoundRect(14, y, W - 28, OPTION_ROW_H, 8,
                       !available ? rgb(109, 104, 122) : slot == _shelterSelection ? rgb(78, 119, 106) : HEADER_BG);
    CatPose preview;
    preview.scale = cat.adult ? 0.42f : 0.34f;
    colorCat(preview, cat.coat, Pet::defaultFeatures(cat.coat));
    drawCatSitting(_lcd, 44, y + 44, preview);
    _lcd.setFont(&fonts::FreeSansBold9pt7b);
    _lcd.setTextDatum(textdatum_t::middle_left);
    _lcd.setTextColor(pal::white);
    _lcd.drawString(cat.name, 78, y + 14);
    _lcd.setFont(&fonts::Font2);
    _lcd.drawString(COAT_NAMES[static_cast<int>(cat.coat)], 78, y + 28);
    snprintf(text, sizeof(text), "%s %s", cat.gender == Gender::Male ? "Male" : "Female", cat.adult ? "adult" : "kitten");
    _lcd.setFont(&fonts::Font0);
    _lcd.drawString(available ? text : "Adopted today", 78, y + 41);
  }
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setTextColor(pal::ink);
  if (!message) {
    if (_pet.count() >= Pet::MAX_CATS) message = "House full";
    else if (!_pet.roomReady()) message = "Buy a spare room first";
    else if (_shelterSelection < 0) message = "Choose a cat. Listings change daily.";
  }
  _lcd.setFont(&fonts::Font2);
  if (message) _lcd.drawString(message, W / 2, 246);
  const char* buttons[] = {"Back", "Rehome", "Adopt"};
  _lcd.setTextColor(pal::white);
  for (int i = 0; i < 3; ++i) {
    _lcd.fillRoundRect(BTN_X[i], BACK_ROW_Y, BTN_W, OPTION_ROW_H, 8, HEADER_BG);
    _lcd.drawString(buttons[i], BTN_X[i] + BTN_W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
  }
}

int Ui::rehomeEntry(int index) const {
  for (uint8_t cat = 0; cat < _pet.count(); ++cat) {
    if (_pet.canRehome(cat) && index-- == 0) return cat;
  }
  return -1;
}

void Ui::drawRehome() {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Rehome a cat", W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::Font2);
  _lcd.setTextColor(pal::ink);
  _lcd.drawString(rehomeEntry(0) >= 0 ? "Choose a cat" : "Keep at least one cat", W / 2, 50);
  _lcd.setTextColor(pal::white);
  for (int row = 0; row < ROOMS_PER_PAGE; ++row) {
    const int cat = rehomeEntry(_rehomePage * ROOMS_PER_PAGE + row);
    if (cat < 0) break;
    const int y = ITEM_ROW_Y + row * ITEM_ROW_GAP;
    _lcd.fillRoundRect(14, y, W - 28, ITEM_ROW_H, 7, HEADER_BG);
    char label[28];
    snprintf(label, sizeof(label), "%s  |  %s", _pet.name(cat), stageName(_pet.stage(cat)));
    _lcd.drawString(label, W / 2, y + ITEM_ROW_H / 2);
  }
  if (_rehomePage > 0) {
    _lcd.fillRoundRect(14, ROOM_NAV_Y, 72, ROOM_NAV_H, 6, HEADER_BG);
    _lcd.drawString("Prev", 50, ROOM_NAV_Y + ROOM_NAV_H / 2);
  }
  if (rehomeEntry((_rehomePage + 1) * ROOMS_PER_PAGE) >= 0) {
    _lcd.fillRoundRect(154, ROOM_NAV_Y, 72, ROOM_NAV_H, 6, HEADER_BG);
    _lcd.drawString("Next", 190, ROOM_NAV_Y + ROOM_NAV_H / 2);
  }
  _lcd.fillRoundRect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.drawString("Back", W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
}

void Ui::drawRehomeConfirm(const char* message) {
  _lcd.fillScreen(HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setTextColor(pal::white);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.drawString("Rehome this cat?", W / 2, 70);
  CatPose preview;
  preview.scale = catScale(_pet.stage(_rehomeCat));
  colorCat(preview, _pet.coat(_rehomeCat), _pet.features(_rehomeCat));
  preview.outfit = static_cast<uint8_t>(_pet.outfit(_rehomeCat));
  drawCatSitting(_lcd, W / 2, 159, preview);
  _lcd.drawString(_pet.name(_rehomeCat), W / 2, 182);
  _lcd.setFont(&fonts::Font2);
  _lcd.drawString(message ? message : "Frees this cat's room slot.", W / 2, 219);
  _lcd.drawString("This is permanent.", W / 2, 241);
  _lcd.fillRoundRect(14, BACK_ROW_Y, 98, OPTION_ROW_H, 8, rgb(78, 119, 106));
  _lcd.fillRoundRect(128, BACK_ROW_Y, 98, OPTION_ROW_H, 8, rgb(151, 63, 77));
  _lcd.drawString("Cancel", 63, BACK_ROW_Y + OPTION_ROW_H / 2);
  _lcd.drawString("Rehome", 177, BACK_ROW_Y + OPTION_ROW_H / 2);
}

void Ui::finishRehome(uint8_t cat) {
  if (!_pet.rehome(cat)) {
    drawRehomeConfirm("Cat could not be rehomed");
    return;
  }
  for (uint8_t i = 0; i < Pet::MAX_CATS; ++i) {
    if (i >= cat) {
      _balls[i] = i < _pet.count() ? _balls[i + 1] : RoomBall{};
      _roomLight[i] = i < _pet.count() && _roomLight[i + 1];
      _roomShade[i] = i < _pet.count() && _roomShade[i + 1];
      _interactions[i] = i < _pet.count() ? _interactions[i + 1] : Interaction{};
      _wishes[i] = i < _pet.count() ? _wishes[i + 1] : Wish::None;
      _wishAt[i] = i < _pet.count() ? _wishAt[i + 1] : 0;
      _visitTarget[i] = i < _pet.count() ? _visitTarget[i + 1] : 0;
    }
    _balls[i].playAt = _balls[i].invitationAt = 0;
    if (_wishes[i] == Wish::Visit) {
      if (_visitTarget[i] == cat) _wishes[i] = Wish::None;
      else if (_visitTarget[i] > cat) --_visitTarget[i];
    }
    _reactions[i] = {};
    _laserPounces[i].duration = 0;
  }
  _familyNoticeAt = _wishDoneAt = 0;
  _feedbackCat = 255;
  enterRoom(_pet.selected());
  _shelterSelection = -1;
  _shelterDay = _pet.shelterDay();
  _mode = Mode::Shelter;
  drawShelter("Cat rehomed. Slot freed.");
}

void Ui::drawCatStats() {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextColor(pal::white);
  const uint8_t cat = _pet.selected();
  _lcd.drawString(_pet.name(cat), W / 2, HEADER_H / 2);

  _lcd.setFont(&fonts::Font2);
  _lcd.setTextColor(pal::ink);
  const PetStats& stats = _pet.stats();
  char label[42];
  snprintf(label, sizeof(label), "%s | %s %s", COAT_NAMES[static_cast<int>(_pet.coat(cat))],
           _pet.gender(cat) == Gender::Female ? "Female" : "Male", stageName(_pet.stage()));
  _lcd.drawString(label, W / 2, 48);
  snprintf(label, sizeof(label), "Food %d%%   Play %d%%", stats.food / 10, stats.fun / 10);
  _lcd.drawString(label, W / 2, 68);
  snprintf(label, sizeof(label), "Energy %d%%   Love %u%%", stats.energy / 10, unsigned(_pet.affection()));
  _lcd.drawString(label, W / 2, 86);
  const char* condition = _pet.needsVet(cat) ? "Sick, needs vet" : _pet.sick(cat) ? "Sick, needs medicine" :
                          stats.health < 300 ? "Needs care" : "Well";
  snprintf(label, sizeof(label), "Health %d%%   %s", stats.health / 10, condition);
  _lcd.drawString(label, W / 2, 104);
  if (needsBreak(cat, millis())) _lcd.drawString("Needs a break from interaction", W / 2, 123);
  else if (_pet.hasCompanion() && _pet.partner(cat) < 0) {
    _lcd.setFont(&fonts::Font0);
    _lcd.drawString("Friendly visits help cats pair", W / 2, 123);
  }

  _lcd.setFont(&fonts::FreeSansBold9pt7b);
  _lcd.drawString("Relationships", W / 2, 146);
  _lcd.setFont(&fonts::Font2);
  if (!_pet.hasCompanion()) _lcd.drawString("No other cats yet", W / 2, 181);
  int row = 0;
  for (uint8_t other = 0; other < _pet.count(); ++other) {
    if (other == cat) continue;
    const int y = 156 + 15 * row++;
    const int bond = _pet.bond(cat, other);
    const char* status = _pet.relationshipLabel(cat, other);
    _lcd.fillRoundRect(14, y, W - 28, 14, 3, HEADER_BG);
    _lcd.setTextColor(pal::white);
    _lcd.setFont(&fonts::Font0);
    _lcd.setTextDatum(textdatum_t::middle_left);
    _lcd.drawString(_pet.name(other), 24, y + 7);
    _lcd.setTextDatum(textdatum_t::middle_right);
    snprintf(label, sizeof(label), "%s  %+d", status, bond);
    _lcd.drawString(label, W - 24, y + 7);
  }
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setTextColor(pal::white);
  _lcd.fillRoundRect(14, BACK_ROW_Y, 98, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.drawString("Back", 63, BACK_ROW_Y + OPTION_ROW_H / 2);
  {
    _lcd.fillRoundRect(128, BACK_ROW_Y, 98, OPTION_ROW_H, 8, _pet.sick(cat) ? rgb(153, 63, 82) : HEADER_BG);
    _lcd.drawString("Vet clinic", 177, BACK_ROW_Y + OPTION_ROW_H / 2);
  }
}

void Ui::drawClinic(const char* message) {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, HEADER_BG);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Vet clinic", W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::Font2);
  _lcd.setTextColor(pal::ink);
  char label[40];
  const bool urgent = _pet.needsVet(_pet.selected());
  snprintf(label, sizeof(label), "%s %s", _pet.name(_pet.selected()), urgent ? "needs the vet" : _pet.sick(_pet.selected()) ? "is ill" : "has no illness");
  _lcd.drawString(label, W / 2, 74);
  _lcd.setTextColor(pal::white);
  _lcd.fillRoundRect(14, 105, W - 28, OPTION_ROW_H, 8, urgent ? rgb(112, 103, 124) : HEADER_BG);
  snprintf(label, sizeof(label), "Medicine   %u coins", unsigned(Pet::MEDICINE_PRICE));
  _lcd.drawString(label, W / 2, 129);
  _lcd.fillRoundRect(14, 165, W - 28, OPTION_ROW_H, 8, HEADER_BG);
  snprintf(label, sizeof(label), "Vet visit   %u coins", unsigned(Pet::VET_PRICE));
  _lcd.drawString(label, W / 2, 189);
  _lcd.fillRoundRect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.drawString("Back", W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
  if (message) {
    _lcd.setTextColor(pal::ink);
    _lcd.drawString(message, W / 2, 247);
  }
}

void Ui::drawStats(bool force) {
  const PetStats& st = _pet.stats();
  const bool sick = _pet.sick(_pet.selected());
  const int16_t values[5] = {st.food, st.fun, st.energy, int16_t(_pet.affection() * 10), st.health};
  for (int i = 0; i < 5; i++) {
    int8_t pct = values[i] / 10;
    if (!force && pct == _shownPct[i] && (i != 4 || sick == _shownSick)) continue;
    _shownPct[i] = pct;
    if (i == 4) _shownSick = sick;

    const int x = 2 + i * 48, y = STATS_Y;
    _lcd.fillRect(x, y, 45, 21, BG);
    const int ix = x + 8, iy = y + 10;
    switch (i) {
      case 0: drawStatIcon(_lcd, ix, iy, icons::food, theme::food, BG); break;
      case 1: drawStatIcon(_lcd, ix, iy, icons::play, theme::play, BG); break;
      case 2: drawStatIcon(_lcd, ix, iy, icons::energy, theme::energy, BG); break;
      case 3: drawStatIcon(_lcd, ix, iy, icons::love, theme::love, BG); break;
      case 4: drawStatIcon(_lcd, ix, iy, icons::health, sick || pct < theme::healthAlertBelow ? theme::critical : theme::health, BG); break;
    }
    if (i == _percentMeter || i == 4) {
      char label[6];
      snprintf(label, sizeof(label), "%d%%", int(pct));
      _lcd.setFont(&fonts::Font0);
      _lcd.setTextColor(pal::ink);
      _lcd.setTextDatum(textdatum_t::middle_center);
      _lcd.drawString(label, x + 30, iy);
      continue;
    }
    const int bx = x + 17, bw = 27, by = y + 7, bh = 7;
    const uint16_t c = theme::level(pct);
    _lcd.fillRoundRect(bx, by, bw, bh, 3, BAR_BG);
    const int fw = max(pct > 0 ? 3 : 0, bw * pct / 100);
    if (fw) _lcd.fillRoundRect(bx, by, fw, bh, 3, c);
  }
}

void Ui::drawButtons() {
  _shownSleeping = _pet.sleeping();
  for (int i = 0; i < 3; i++) drawButton(i, _pressedBtn == i);
}

void Ui::drawButton(int i, bool pressed) {
  const int x = BTN_X[i], depth = 4, off = pressed ? depth : 0;
  const uint16_t c = BTN_COLOR[i];
  _lcd.fillRect(x, BTN_Y, BTN_W, BTN_H + depth, BG);
  _lcd.fillRoundRect(x, BTN_Y + depth, BTN_W, BTN_H, 10, shade(c));
  _lcd.fillRoundRect(x, BTN_Y + off, BTN_W, BTN_H, 10, c);

  const int ix = x + BTN_W / 2, top = BTN_Y + off, iy = top + 12;
  const uint16_t gold = rgb(255, 215, 105);
  const char* label = "FEED";
  switch (i) {
    case 0: {
      const uint16_t fin = rgb(43, 94, 143), scales = rgb(99, 176, 218);
      const int fishY = iy - 2;
      _lcd.fillTriangle(ix - 4, fishY - 3, ix + 1, fishY - 7, ix + 5, fishY - 3, fin);
      _lcd.fillTriangle(ix + 4, fishY, ix + 16, fishY - 5, ix + 13, fishY, fin);
      _lcd.fillTriangle(ix + 4, fishY, ix + 13, fishY, ix + 16, fishY + 5, fin);
      _lcd.fillEllipse(ix - 4, fishY, 11, 5, fin);
      _lcd.fillEllipse(ix - 4, fishY, 9, 4, scales);
      _lcd.fillCircle(ix - 10, fishY - 1, 1, pal::ink);
      _lcd.fillTriangle(ix - 2, fishY, ix + 4, fishY + 1, ix + 1, fishY + 3, fin);
      break;
    }
    case 1:
      if (_mode == Mode::Play) {
        label = "PLAY";
        _lcd.fillRoundRect(ix - 15, iy - 7, 31, 17, 6, pal::ink);
        _lcd.fillRect(ix - 11, iy, 9, 3, pal::white);
        _lcd.fillRect(ix - 8, iy - 3, 3, 9, pal::white);
        _lcd.fillCircle(ix + 4, iy + 3, 2, gold);
        _lcd.fillCircle(ix + 10, iy - 1, 2, rgb(255, 150, 177));
      } else {
        label = "EXIT";
        _lcd.drawRoundRect(ix - 10, iy - 8, 13, 18, 2, pal::ink);
        _lcd.fillRect(ix - 4, iy - 1, 13, 4, pal::ink);
        _lcd.fillTriangle(ix + 7, iy - 5, ix + 14, iy + 1, ix + 7, iy + 7, pal::ink);
      }
      break;
    case 2:
      if (_pet.sleeping()) {
        label = "WAKE";
        _lcd.startWrite();
        for (int dy = -7; dy <= 7; ++dy) {
          for (int dx = -7; dx <= 7; ++dx) {
            const float distance = sqrtf(dx * dx + dy * dy);
            const float outline = constrain(8.0f - distance, 0.0f, 1.0f);
            if (outline == 0) continue;
            const float center = constrain(6.0f - distance, 0.0f, 1.0f);
            _lcd.drawPixel(ix + dx, iy + dy, blend(blend(c, pal::ink, outline), gold, center));
          }
        }
        for (int side : {-1, 1}) {
          _lcd.drawLine(ix + side * 9, iy, ix + side * 12, iy, pal::ink);
          _lcd.drawLine(ix, iy + side * 9, ix, iy + side * 12, pal::ink);
          for (int vertical : {-1, 1}) {
            _lcd.drawLine(ix + side * 7, iy + vertical * 7, ix + side * 9, iy + vertical * 9, pal::ink);
          }
        }
        _lcd.endWrite();
      } else {
        label = "SLEEP";
        drawMoon(_lcd, ix - 4, iy, 8, pal::white, c);
        _lcd.drawFastHLine(ix + 5, iy - 5, 5, gold);
        _lcd.drawFastVLine(ix + 7, iy - 7, 5, gold);
        _lcd.drawFastHLine(ix + 10, iy + 2, 3, pal::white);
        _lcd.drawFastVLine(ix + 11, iy + 1, 3, pal::white);
      }
      break;
  }
  _lcd.setFont(&fonts::Font2);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setTextColor(pal::ink);
  _lcd.drawString(label, ix, top + (i == 0 ? 28 : 34));
  if (i == 0) {
    _lcd.setFont(&fonts::Font0);
    char price[12];
    snprintf(price, sizeof(price), "%u coins", unsigned(Pet::MEAL_PRICE));
    _lcd.drawString(_pet.testMode() ? "Free" : price, ix, top + 39);
  }
}

void Ui::drawConfirm(const char* message) {
  _lcd.fillScreen(HEADER_BG);
  _lcd.setTextColor(pal::white);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.drawString("Reset everything?", W / 2, 80);
  _lcd.setFont(&fonts::Font2);
  _lcd.drawString("Deletes all cats, rooms, and coins", W / 2, 132);
  _lcd.drawString("Clears Wi-Fi and touch settings", W / 2, 157);
  if (message) _lcd.drawString(message, W / 2, 205);
  _lcd.fillRoundRect(14, BACK_ROW_Y, 98, OPTION_ROW_H, 8, rgb(78, 119, 106));
  _lcd.fillRoundRect(128, BACK_ROW_Y, 98, OPTION_ROW_H, 8, rgb(151, 61, 77));
  _lcd.setTextColor(pal::white);
  _lcd.drawString("Cancel", 63, BACK_ROW_Y + OPTION_ROW_H / 2);
  _lcd.drawString("Erase all", 177, BACK_ROW_Y + OPTION_ROW_H / 2);
}

// --------------------------------------------------------------------------
// The animated room (double buffered in a sprite, so it never flickers)
// --------------------------------------------------------------------------

int Ui::windowX() const {
  return showsDecor(Decor::Perch) ? perchX() - WINDOW_W / 2 : 43;
}

int Ui::wallLightX() const {
  return windowX() + WINDOW_W / 2 < W / 2 ? W - 32 : 32;
}

float Ui::roomDarkness(float outdoors, float shadePosition) const {
  const float open = outdoors * (showsDecor(Decor::Lamp) ? 0.78f : 1.0f);
  const float dark = open + (1.0f - open) * ease(shadePosition);
  return _roomLight[_roomCat] ? dark * 0.22f : dark;
}

void Ui::drawRoom(float outdoorDarkness) const {
  auto& g = _stage;
  constexpr int lift = ROOM_GROUND_SHIFT;
  const bool lit = _roomLight[_roomCat];
  const int lightX = wallLightX();
  const float darkness = roomDarkness(outdoorDarkness, _shadePosition);
  const uint16_t paint = ROOM_PAINTS[_pet.roomColor(_roomCat)];
  const uint16_t wall = blend(paint, WALL_NIGHT, darkness);
  const uint16_t floor = blend(_roomCat ? rgb(225, 194, 181) : FLOOR_DAY, FLOOR_NIGHT, darkness);
  g.fillScreen(wall);
  if (lit) {
    for (int radius = 48; radius >= 12; radius -= 12) {
      g.fillCircle(lightX, WALL_LIGHT_Y - 4, radius, blend(wall, rgb(255, 224, 155), (60 - radius) / 75.0f));
    }
  }
  g.fillRect(0, 99 + lift, W, 30, blend(blend(paint, rgb(113, 146, 177), 0.38f), rgb(53, 49, 84), darkness));
  const uint16_t trim = blend(rgb(250, 239, 221), rgb(98, 85, 111), darkness);
  g.fillRect(0, 99 + lift, W, 3, trim);
  g.fillRect(0, 126 + lift, W, 3, trim);
  g.fillRect(0, 129 + lift, W, STAGE_H - 129 - lift, floor);
  const uint16_t joint = blend(rgb(192, 154, 119), rgb(77, 67, 103), darkness);
  for (int y : {135, 144, 155}) g.drawFastHLine(0, y + lift, W, joint);
  for (int x = 24; x < W; x += 55) {
    g.drawFastVLine(x, 129 + lift, 6, joint);
    g.drawFastVLine(x + 19, 136 + lift, 8, joint);
    g.drawFastVLine(x - 15, 145 + lift, 10, joint);
  }

  // Window and sill sit behind the cat and furniture.
  const bool hasPerch = showsDecor(Decor::Perch);
  const int wx = windowX(), wy = WINDOW_Y, ww = WINDOW_W, wh = WINDOW_H;
  const uint16_t frame = blend(rgb(255, 245, 221), rgb(112, 99, 142), darkness);
  const uint16_t sky = blend(rgb(105, 171, 225), rgb(20, 24, 56), outdoorDarkness);
  const uint16_t horizon = blend(rgb(246, 221, 177), rgb(78, 73, 118), outdoorDarkness);
  g.fillRoundRect(wx - 5, wy - 5, ww + 10, wh + 10, 4, frame);
  // Clip to the window inside the current strip, then put the strip's clip back.
  int32_t clipX, clipY, clipW, clipH;
  g.getClipRect(&clipX, &clipY, &clipW, &clipH);
  const int windowTop = max<int>(wy, clipY), windowBottom = min<int>(wy + wh, clipY + clipH);
  if (windowBottom <= windowTop) g.setClipRect(0, clipY, 0, 0);
  else g.setClipRect(wx, windowTop, ww, windowBottom - windowTop);
  for (int y = 0; y < 32; y += 3) g.fillRect(wx, wy + y, ww, 3, blend(sky, horizon, y / 32.0f));
  const uint16_t stars = blend(sky, rgb(239, 227, 185), outdoorDarkness);
  for (int i = 0; i < 10; ++i) g.drawPixel(wx + 2 + (7 + i * 19) % 54, wy + 3 + i * 11 % 22, stars);
  if (outdoorDarkness < 0.75f) {
    const int sunY = wy + 11 + int(outdoorDarkness * 24);
    g.fillCircle(wx + 43, sunY, 8, blend(rgb(251, 209, 128), horizon, outdoorDarkness));
    g.fillCircle(wx + 43, sunY, 5, blend(rgb(255, 235, 167), horizon, outdoorDarkness));
  }
  if (outdoorDarkness > 0.15f) drawMoon(g, wx + 12, wy + 12, 6, stars, blend(sky, horizon, 0.36f));
  const uint16_t clouds = blend(rgb(250, 235, 216), horizon, outdoorDarkness);
  g.fillEllipse(wx + 18, wy + 19, 9, 2, clouds);
  g.fillEllipse(wx + 14, wy + 17, 4, 2, clouds);
  g.fillEllipse(wx + 43, wy + 24, 11, 2, clouds);
  const uint16_t ridge = blend(rgb(108, 143, 158), rgb(51, 58, 95), outdoorDarkness);
  g.fillTriangle(wx - 11, wy + 35, wx + 19, wy + 22, wx + 37, wy + 35, ridge);
  g.fillTriangle(wx + 23, wy + 35, wx + 43, wy + 26, wx + 65, wy + 35, ridge);
  g.fillRect(wx, wy + 33, ww, wh - 33, blend(rgb(107, 172, 177), rgb(44, 61, 85), outdoorDarkness));
  for (int i = 0; i < 5; ++i) {
    g.drawFastHLine(wx + 15 + (i * 11) % 27, wy + 34 + i * 2, 4 + i, blend(horizon, ridge, 0.55f));
  }
  const uint16_t pines = blend(rgb(54, 114, 100), rgb(28, 50, 66), outdoorDarkness);
  g.fillEllipse(wx + 28, wy + 51, 40, 9, pines);
  for (int x : {2, 8, 49, 56}) {
    const int base = wy + 44 + x % 3;
    const int height = 10 + x % 5;
    g.fillTriangle(wx + x - 4, base, wx + x + 4, base, wx + x, base - height, pines);
    g.fillTriangle(wx + x - 3, base - 4, wx + x + 3, base - 4, wx + x, base - height - 2, pines);
  }
  g.setClipRect(clipX, clipY, clipW, clipH);
  g.fillRect(wx + ww / 2 - 1, wy, 3, wh, frame);
  g.fillRect(wx, wy + wh / 2, ww, 2, frame);
  g.fillRoundRect(wx - 8, wy + wh + 1, ww + 16, 5, 2, frame);

  const int shadeDrop = lroundf((wh - 1) * ease(_shadePosition));
  if (shadeDrop) {
    const uint16_t fabric = blend(rgb(199, 153, 123), rgb(91, 75, 112), darkness);
    const int hem = wy + 2 + shadeDrop;
    g.fillRect(wx, wy + 2, ww, shadeDrop, fabric);
    for (int y = wy + 9; y < hem - 1; y += 7) g.drawFastHLine(wx + 1, y, ww - 2, shade(fabric));
    g.drawFastHLine(wx, hem - 1, ww, trim);
  }

  if (showsDecor(Decor::Picture)) {
    const int x = decorX(Decor::Picture);
    const uint16_t picture = blend(rgb(248, 233, 201), rgb(102, 85, 114), darkness);
    g.fillRoundRect(x - 15, 53, 31, 36, 3, shade(picture));
    g.fillRect(x - 12, 56, 25, 30, picture);
    g.fillCircle(x + 4, 64, 3, blend(pal::yellow, picture, darkness));
    g.fillTriangle(x - 10, 83, x - 2, 68, x + 7, 83, blend(rgb(112, 160, 130), rgb(50, 68, 89), darkness));
    g.fillTriangle(x - 1, 83, x + 6, 73, x + 11, 83, blend(rgb(153, 182, 138), rgb(63, 81, 103), darkness));
  }

  const uint16_t leaf = blend(rgb(87, 150, 110), rgb(56, 101, 87), darkness);
  const uint16_t lightLeaf = blend(rgb(125, 176, 115), rgb(77, 116, 104), darkness);
  const uint16_t pot = blend(rgb(201, 120, 83), rgb(115, 75, 81), darkness);
  if (showsDecor(Decor::PottedPlant)) {
    const int x = decorX(Decor::PottedPlant);
    g.drawFastVLine(x, 101 + lift, 29, leaf);
    g.fillEllipse(x - 6, 110 + lift, 6, 11, leaf);
    g.fillEllipse(x + 6, 105 + lift, 6, 9, lightLeaf);
    g.fillEllipse(x + 7, 119 + lift, 8, 5, leaf);
    g.fillRoundRect(x - 10, 127 + lift, 20, 15, 4, pot);
    g.fillRoundRect(x - 12, 125 + lift, 24, 5, 2, blend(rgb(223, 143, 102), pot, darkness));
  }
  if (showsDecor(Decor::Plant)) {
    const int x = decorX(Decor::Plant);
    g.drawLine(x, 53, x - 9, 75, trim);
    g.drawLine(x, 53, x + 9, 75, trim);
    g.fillEllipse(x - 4, 73, 7, 5, leaf);
    g.fillEllipse(x + 6, 71, 8, 5, lightLeaf);
    g.fillRoundRect(x - 9, 75, 18, 9, 3, pot);
    g.drawLine(x + 8, 81, x + 11, 95, leaf);
    g.fillEllipse(x + 13, 89, 5, 3, lightLeaf);
    g.fillEllipse(x + 10, 95, 4, 3, leaf);
  }

  const uint16_t cabinet = blend(rgb(169, 111, 76), rgb(91, 69, 91), darkness);
  const bool hasDrawers = showsDecor(Decor::Drawers);
  const int drawerX = decorX(Decor::Drawers);
  if (hasDrawers) {
    g.fillRoundRect(drawerX - 21, 106 + lift, 43, 33, 4, cabinet);
    g.fillRoundRect(drawerX - 24, 103 + lift, 49, 6, 2, blend(rgb(208, 153, 108), cabinet, darkness));
    g.drawFastHLine(drawerX - 15, 122 + lift, 31, shade(cabinet));
    for (int y : {115, 130}) g.drawFastHLine(drawerX - 3, y + lift, 7, trim);
    g.fillRect(drawerX - 18, 137 + lift, 5, 5, shade(cabinet));
    g.fillRect(drawerX + 14, 137 + lift, 5, 5, shade(cabinet));
  }
  if (showsDecor(Decor::Lamp)) {
    const int x = decorX(Decor::Lamp);
    const int base = hasDrawers && abs(x - drawerX) <= 16 ? 103 + lift : ROOM_FLOOR_Y - 4;
    const uint16_t lamp = blend(rgb(243, 211, 152), rgb(254, 198, 122), darkness);
    g.fillRect(x - 1, base - 21, 3, 20, trim);
    g.fillEllipse(x, base, 10, 2, trim);
    g.fillTriangle(x - 13, base - 17, x + 12, base - 17, x - 6, base - 35, lamp);
    g.fillTriangle(x - 6, base - 35, x + 5, base - 35, x + 12, base - 17, lamp);
    g.drawFastHLine(x - 13, base - 17, 26, shade(lamp));
  }

  for (Decor plant : {Decor::Fern, Decor::Succulent, Decor::Flowers}) {
    if (!showsDecor(plant)) continue;
    const int x = decorX(plant), base = ROOM_FLOOR_Y - 4;
    const uint16_t bloom = blend(rgb(245, 138, 163), rgb(145, 79, 110), darkness);
    if (plant == Decor::Fern) {
      for (int dx : {-10, -6, 0, 6, 10}) {
        const int top = base - 33 + abs(dx);
        g.drawLine(x, base - 9, x + dx, top, leaf);
        for (int n = 0; n < 3; ++n) {
          const int twigX = x + dx * (4 - n) / 4;
          g.fillEllipse(twigX - 2, top + n * 5, 4, 2, leaf);
          g.fillEllipse(twigX + 2, top + n * 5 - 2, 4, 2, lightLeaf);
        }
      }
    } else if (plant == Decor::Succulent) {
      for (int dx : {-7, -3, 0, 4, 8}) {
        g.fillEllipse(x + dx, base - 14 - (8 - abs(dx)), 3, 5 + (8 - abs(dx)) / 2, dx % 2 ? leaf : lightLeaf);
      }
    } else {
      for (int dx : {-8, 0, 8}) {
        const int top = base - 29 + abs(dx) / 2;
        g.drawLine(x, base - 9, x + dx, top, leaf);
        for (int side : {-1, 1}) g.fillCircle(x + dx + side * 2, top + 1, 2, bloom);
        g.fillCircle(x + dx, top - 2, 2, bloom);
        g.fillCircle(x + dx, top, 1, pal::yellow);
      }
    }
    g.fillRoundRect(x - 8, base - 10, 17, 11, 3, plant == Decor::Succulent ? rgb(91, 145, 171) : pot);
  }

  if (hasPerch) {
    const int shelf = ROOM_FLOOR_Y - PERCH_HEIGHT;
    const uint16_t wood = blend(rgb(143, 90, 58), rgb(86, 56, 76), darkness);
    g.fillRect(perchX() - 23, shelf + 4, 5, 11, wood);
    g.fillRect(perchX() + 18, shelf + 4, 5, 11, wood);
    g.fillRoundRect(perchX() - 34, shelf, 68, 7, 3, wood);
    g.fillRoundRect(perchX() - 30, shelf - 5, 60, 6, 3, rgb(112, 173, 154));
  }

  const bool blueRug = showsDecor(Decor::Rug);
  const int rugX = blueRug ? decorX(Decor::Rug) : CAT_X;
  const uint16_t rug = blend(blueRug ? rgb(88, 153, 180) : _roomCat ? rgb(145, 120, 180) : rgb(213, 122, 131), rgb(105, 75, 123), darkness);
  g.fillEllipse(rugX, ROOM_FLOOR_Y + 4, 59, 9, shade(rug));
  g.fillEllipse(rugX, ROOM_FLOOR_Y + 3, 55, 7, rug);
  g.drawEllipse(rugX, ROOM_FLOOR_Y + 3, 49, 4, blend(rgb(243, 178, 169), shade(rug), darkness));

  if (showsDecor(Decor::Bed)) {
    const int x = decorX(Decor::Bed);
    const uint16_t fabric = blend(rgb(168, 100, 139), rgb(104, 66, 124), darkness);
    g.fillEllipse(x, ROOM_FLOOR_Y + 2, 31, 7, shade(fabric));
    g.fillRoundRect(x - 30, ROOM_FLOOR_Y - 16, 60, 18, 8, fabric);
    g.fillEllipse(x, ROOM_FLOOR_Y - 10, 25, 6, blend(rgb(233, 156, 175), fabric, darkness));
    g.fillEllipse(x + 12, ROOM_FLOOR_Y - 12, 9, 4, trim);
    g.drawFastHLine(x - 17, ROOM_FLOOR_Y - 3, 30, shade(fabric));
  }
  if (showsDecor(Decor::Post)) {
    const int x = decorX(Decor::Post);
    const uint16_t rope = blend(rgb(219, 178, 112), rgb(116, 82, 91), darkness);
    g.fillRoundRect(x - 19, ROOM_FLOOR_Y - 4, 38, 7, 3, cabinet);
    g.fillRoundRect(x - 6, ROOM_FLOOR_Y - 37, 12, 36, 3, rope);
    for (int y = ROOM_FLOOR_Y - 32; y < ROOM_FLOOR_Y - 6; y += 4) g.drawLine(x - 5, y, x + 5, y + 2, shade(rope));
    g.fillRoundRect(x - 15, ROOM_FLOOR_Y - 40, 30, 6, 3, cabinet);
    g.drawFastVLine(x + 10, ROOM_FLOOR_Y - 34, 15, trim);
    g.fillCircle(x + 10, ROOM_FLOOR_Y - 17, 3, pal::pink);
  }

  // Leave the shade pull and wall fixture visible over placed wall decor.
  const int pullX = wx + ww - 8;
  const uint16_t shadeRail = blend(rgb(163, 110, 89), rgb(105, 88, 123), darkness);
  g.fillRoundRect(wx - 3, wy - 2, ww + 6, 7, 3, shadeRail);
  g.drawFastVLine(pullX, wy + 5, 17, trim);
  g.fillCircle(pullX, wy + 23, 4, shadeRail);
  g.fillCircle(pullX, wy + 23, 2, trim);

  g.fillRoundRect(lightX - 5, WALL_LIGHT_Y - 6, 10, 22, 3, shade(trim));
  g.fillEllipse(lightX, WALL_LIGHT_Y + 2, 9, 5, lit ? rgb(255, 225, 136) : trim);
  const uint16_t glass = lit ? rgb(255, 216, 109) : rgb(132, 129, 152);
  g.fillTriangle(lightX - 14, WALL_LIGHT_Y - 2, lightX + 14, WALL_LIGHT_Y - 2, lightX - 8, WALL_LIGHT_Y - 14, glass);
  g.fillTriangle(lightX - 8, WALL_LIGHT_Y - 14, lightX + 8, WALL_LIGHT_Y - 14, lightX + 14, WALL_LIGHT_Y - 2, glass);
  g.drawFastHLine(lightX - 14, WALL_LIGHT_Y - 2, 29, shade(glass));
}

void Ui::renderStage() {
  const uint32_t now = millis();
  if (animation().kind != Reaction::None && now - animation().at >= animation().duration) animation().kind = Reaction::None;
  const float t = animation().kind == Reaction::None ? 0 : float(now - animation().at) / animation().duration;  // 0..1

  const bool asleep = _pet.sleeping();
  const bool meal = !asleep && animation().kind == Reaction::Eat;
  const uint32_t mealAge = meal ? now - animation().at : 0;
  const bool mealApproach = meal && mealAge < animation().approach;
  const int mealDirection = animation().bowlX > animation().mealFrom ? 1 : -1;
  const bool laserVisible = _laserHeld;
  const uint32_t elapsed = min(now - _roomFrame, uint32_t(150));
  _roomFrame = now;
  updateWish(now);
  updateBall(now, elapsed);
  const RoomBall& ball = _balls[_roomCat];
  const bool ballPlaying = ball.playAt != 0;
  const bool activeBallPlay = ballPlaying && ball.player == _pet.selected();
  const bool hasPost = _pet.decorPlaced(_roomCat, Decor::Post);
  const int postX = decorX(Decor::Post);
  const int postSide = postX < W / 2 ? 1 : -1;
  const int postStop = postX + POST_STANDOFF * postSide;
  const bool postOccupied = hasPost && ((_walkTarget == postStop &&
      (fabsf(_catX - postStop) >= 0.5f || now - _lastWalk < POST_SCRATCH_MS)) ||
      (_visiting && _otherWalkTo == postStop && now - _otherWalkAt < 1450 + POST_SCRATCH_MS));
  updateSocial(now, postOccupied || ballPlaying || _laserHeld || laserPounce().active() || _brushHeld ||
                    (_touching && _downHit != Hit::OtherCat) || animation().kind != Reaction::None);
  const bool visitingAction = _social != Social::None;
  const uint32_t socialTime = visitingAction ? now - _socialAt : 0;
  const float socialApproach = visitingAction && socialTime < SOCIAL_APPROACH_MS ? sinf(socialTime * PI / SOCIAL_APPROACH_MS) : 0;
  const float socialBeat = visitingAction && socialTime >= SOCIAL_APPROACH_MS ?
                          sinf((socialTime - SOCIAL_APPROACH_MS) * 0.012f) * (_pet.selected() != _roomCat ? -1 : 1) : 0;
  if (asleep != _wasAsleep) {
    _wasAsleep = asleep;
    _walkTarget = lroundf(_catX);
    _lastWalk = _sleepStarted = now;
  }
  if (laserVisible) updateLaser(now, asleep);
  const bool annoyed = needsBreak(_pet.selected(), now) && !asleep;
  if (asleep) laserPounce().duration = 0;
  PounceFrame roomPounce{};
  int pounceDirection = _walkDirection;
  if (laserPounce().active()) {
    const float progress = min(1.0f, (now - laserPounce().start) / float(laserPounce().duration));
    roomPounce = pounceFrame(progress);
    pounceDirection = laserPounce().to < laserPounce().from ? -1 : 1;
    _catX = laserPounce().from + (laserPounce().to - laserPounce().from) * roomPounce.travel;
    if (progress >= 1) {
      laserPounce().duration = 0;
      if (!annoyed) {
        _pet.toyPlay();  // every pounce is play, with the laser or the feather
        _laserPlayCredited = true;
        fulfillWish(Wish::Play);
        fulfillWish(_tool == Tool::Feather ? Wish::Feather : Wish::Laser);
      }
      _laserLandedAt = now;
      _walkStart = _catX;
      _walkTarget = lroundf(_catX);
    }
  }
  const float settleStep = elapsed / (asleep ? 2600.0f : 2200.0f);
  _settle = constrain(_settle + (asleep ? settleStep : -settleStep), 0.0f, 1.0f);
  if (asleep) _sleepRoll = sleepingRoll(now - _sleepStarted);
  if (asleep || _settle > 0 || animation().kind != Reaction::None || _touching || laserVisible || laserPounce().active() || activeBallPlay || visitingAction) {
    _lastWalk = now;
  } else if (fabsf(_catX - _walkTarget) < 0.5f && now - _lastWalk >= 7000) {
    const int stops[] = {_visiting && _pet.selected() != _roomCat ? 138 : 64,
                         _visiting ? (_pet.selected() != _roomCat ? 158 : 80) : CAT_X,
                         _visiting && _pet.selected() == _roomCat ? 96 : 174, perchX()};
    const int count = _pet.decorPlaced(_roomCat, Decor::Perch) && !_otherPerchGoal && _otherPerchHeight < 5 ? 4 : 3;
    _walkStart = _catX;
    const Wish wish = _wishes[_pet.selected()];
    const bool wantsBall = wish == Wish::Play || wish == Wish::Ball;
    _perchGoal = false;
    if (hasPost && !annoyed && int32_t(now - _nextScratchAt[_pet.selected()]) >= 0 &&
        (!_visiting || fabsf(_otherX - postStop) > 20)) {
      _walkTarget = postStop;
      _lastWalk = now;
      _nextScratchAt[_pet.selected()] = now + random(25000, 42000);
    } else if (!annoyed && ball.placed && fabsf(ball.speed) < 12 && fabsf(ball.x - _catX) > 22 && (wantsBall || random(3) == 0)) {
      _walkTarget = constrain(lroundf(ball.x + (ball.x > _catX ? -12 : 12)), 38L, long(W - 38));
    } else {
      int stop;
      do { stop = random(count); } while (fabsf(_catX - stops[stop]) < 1);
      _walkTarget = stops[stop];
      _perchGoal = stop == 3;
    }
  }
  bool walking = !asleep && !annoyed && !visitingAction && !activeBallPlay && !laserPounce().active() && _settle == 0 && animation().kind == Reaction::None &&
                 (!_touching || laserVisible) && fabsf(_catX - _walkTarget) >= 0.5f;
  const float walkStep = elapsed / 450.0f;
  _walkBlend = constrain(_walkBlend + (walking ? walkStep : -walkStep), 0.0f, 1.0f);
  if (meal) {
    const int stop = animation().bowlX - mealDirection * lroundf(32 * catScale(_pet.stage()));
    const float progress = mealApproach ? float(mealAge) / animation().approach : 1.0f;
    _catX = animation().mealFrom + (stop - animation().mealFrom) * ease(progress);
    _walkTarget = lroundf(_catX);
    _walkDirection = mealDirection;
    _walkPhase = fabsf(_catX - animation().mealFrom) * 0.31f;
    _walkBlend = mealApproach ? min(1.0f, min(progress, 1 - progress) * 6) : 0;
  } else if (walking) {
    _walkDirection = _walkTarget > _catX ? 1 : -1;
    const float remaining = fabsf(_catX - _walkTarget);
    const float distance = fabsf(_walkTarget - _walkStart);
    const float traveled = fabsf(_catX - _walkStart);
    const bool chasing = laserVisible && _laserMood == LaserMood::Stalk;
    const float speed = constrain(sqrtf((chasing ? remaining : min(traveled, remaining)) / 12.0f), 0.16f, 1.0f);
    const float strideStep = elapsed * (chasing ? 0.031f : 0.036f) * speed;
    const float step = remaining - strideStep < 0.5f ? remaining : strideStep;
    _catX += _walkDirection * step;
    if (chasing) _walkPhase = fmodf(_walkPhase + step * 0.30f, 2 * PI);
    else _walkPhase = 2 * PI * max(1.0f, roundf(distance / 21.0f)) * (traveled + step) / max(1.0f, distance);
    _lastWalk = now;
  }
  const int catX = lroundf(_catX);
  const float perchTarget = _perchGoal ? PERCH_HEIGHT * ease(constrain(1 - fabsf(_catX - perchX()) / 32.0f, 0.0f, 1.0f)) : 0;
  const float heightStep = elapsed * 0.075f;
  _perchHeight += constrain(perchTarget - _perchHeight, -heightStep, heightStep);
  const int catFloor = ROOM_FLOOR_Y - lroundf(_perchHeight);
  const bool scratching = hasPost && !walking && !asleep && _settle == 0 && !visitingAction && !activeBallPlay &&
                          !_touching && !laserPounce().active() && animation().kind == Reaction::None &&
                          _perchHeight < 2 && _walkTarget == postStop && catX == postStop && now - _lastWalk < POST_SCRATCH_MS;
  const auto scratchPose = [postSide](CatPose& cat, uint32_t age) {
    cat.look = -3 * postSide;
    cat.scratch = ease(min(1.0f, min(age, POST_SCRATCH_MS - age) / 450.0f));
    cat.scratchPhase = age * 0.013f;
    cat.scratchTarget = -postSide * (POST_STANDOFF - 5) / cat.scale;
  };
  if (_perchHeight >= PERCH_HEIGHT - 2) fulfillWish(Wish::Perch);
  const float shadeStep = elapsed / 630.0f;
  _shadePosition += constrain(float(_roomShade[_roomCat]) - _shadePosition, -shadeStep, shadeStep);
  const float lightDelta = elapsed / 4500.0f;
  _darkness += constrain(daylightDarkness(asleep) - _darkness, -lightDelta, lightDelta);
  const float catDark = roomDarkness(_darkness, _shadePosition) * CAT_NIGHT_SHADE;

  RoomFrame frame;
  frame.now = now;
  CatPose pose;
  pose.dark = catDark;
  pose.scale = catScale(_pet.stage()) * (1 - 0.23f * _perchHeight / PERCH_HEIGHT);
  colorCat(pose, _pet.coat(_pet.selected()), _pet.features(_pet.selected()));
  pose.outfit = static_cast<uint8_t>(_pet.outfit(_pet.selected()));
  const Mood mood = _pet.mood();
  pose.breathe = uint8_t((sinf(now * 0.004f) + 1) * (asleep ? 1.5f : 1.0f));
  pose.tail = sinf(now * 0.0025f);

  // Idle life: blinking and looking around
  if (now >= _nextBlink) {
    _blinkUntil = now + 140;
    _nextBlink = now + random(2500, 6500);
  }
  if (now >= _nextLook) {
    _look = random(-3, 4);
    _nextLook = now + random(3000, 9000);
  }
  pose.look = _look;
  if (laserVisible && _laserMood != LaserMood::Ignore) pose.look = _laserX < catX ? -3 : 3;

  switch (mood) {
    case Mood::Happy: pose.mouth = CatPose::Mouth::Smile; pose.blush = true; break;
    case Mood::Ok: pose.mouth = CatPose::Mouth::Smile; break;
    case Mood::Sad: pose.eyes = CatPose::Eyes::Sad; pose.mouth = CatPose::Mouth::Frown; break;
    case Mood::Sick: pose.eyes = CatPose::Eyes::Sad; pose.mouth = CatPose::Mouth::Neutral; break;
    case Mood::Sleeping: break;
  }
  // Phone over an app limit: the cat sulks until you put it down.
  if (!asleep && sulking()) {
    pose.eyes = CatPose::Eyes::Sad;
    pose.mouth = CatPose::Mouth::Frown;
    pose.blush = false;
  } else if (!asleep && _proudUntil) {
    // A good app's goal was met: proud and happy for a while.
    pose.eyes = CatPose::Eyes::Happy;
    pose.mouth = CatPose::Mouth::Smile;
    pose.blush = true;
  }
  if (now < _blinkUntil && pose.eyes != CatPose::Eyes::Happy) pose.eyes = CatPose::Eyes::Closed;
  if ((asleep && _settle > 0.18f && _settle < 0.48f) ||
      (!asleep && _settle > 0.34f && _settle < 0.58f)) pose.mouth = CatPose::Mouth::Open;
  if (annoyed) {
    pose.eyes = CatPose::Eyes::Sad;
    pose.mouth = CatPose::Mouth::Frown;
    pose.tail = sinf(now * 0.027f);
    pose.look = 0;
  }
  if (activeBallPlay) {
    pose.look = ball.x < catX ? -3 : 3;
    pose.mouth = CatPose::Mouth::Smile;
  }
  if (visitingAction) {
    pose.look = 3 * _socialDirection;
    pose.eyes = _social == Social::Play ? CatPose::Eyes::Happy : CatPose::Eyes::Sad;
    pose.mouth = _social == Social::Play ? CatPose::Mouth::Smile : CatPose::Mouth::Open;
    pose.tail = sinf(now * (_social == Social::Play ? 0.008f : 0.029f));
  }

  const int headTop = catFloor - int(100 * pose.scale);

  switch (animation().kind) {
    case Reaction::Eat: {
      if (asleep) break;
      const uint32_t chewAge = mealApproach ? 0 : mealAge - animation().approach;
      const float chew = float(chewAge) / animLength(Reaction::Eat);
      frame.bowl = true;
      frame.bowlLevel = max(0, 3 - int(chew * 4));
      pose.look = 3 * mealDirection;
      if (!mealApproach) {
        const float lean = min(1.0f, min(chew, 1 - chew) * 9);
        const float nibble = (1 + cosf(chewAge * 0.024f)) * 0.5f;
        pose.eating = mealDirection * lean * (0.86f + 0.14f * nibble);
        pose.eyes = CatPose::Eyes::Happy;
        pose.mouth = nibble > 0.55f ? CatPose::Mouth::Open : CatPose::Mouth::Neutral;
      }
      break;
    }
    case Reaction::Purr:
      if (!asleep) {
        pose.eyes = CatPose::Eyes::Happy;
        pose.blush = true;
      }
      frame.purr = true;
      break;
    case Reaction::NotHungry:
    case Reaction::TooTired:
      pose.look = (now / 150) % 2 ? -3 : 3;  // shakes head
      pose.mouth = CatPose::Mouth::Neutral;
      break;
    default:
      break;
  }

  bool otherScratching = false;
  if (_visiting) {
    const uint8_t other = _otherCat;
    const bool otherAsleep = _pet.sleeping(other);
    if (otherAsleep != _otherWasAsleep) {
      _otherWasAsleep = otherAsleep;
      if (otherAsleep) _otherSleepStarted = now;
    }
    const float sleepStep = elapsed / (otherAsleep ? 2600.0f : 2200.0f);
    _otherSettle = constrain(_otherSettle + (otherAsleep ? sleepStep : -sleepStep), 0.0f, 1.0f);
    if (!visitingAction && (otherAsleep || (ballPlaying && ball.player == other))) {
      _otherWalkAt = now;
      _otherWalkFrom = _otherWalkTo = _otherX;
    } else if (!visitingAction && now - _otherWalkAt >= 10500) {
      _otherWalkAt = now;
      _otherWalkFrom = _otherX;
      const bool perchFree = _pet.decorPlaced(_roomCat, Decor::Perch) && !_perchGoal && _perchHeight < 5;
      _otherPerchGoal = perchFree && !_otherPerchGoal && random(3) == 0;
      _otherWalkTo = _otherPerchGoal ? perchX() : other == _roomCat ? (_otherX < 78 ? 90 : 60) : (_otherX < 163 ? 183 : 143);
      if (hasPost && !needsBreak(other, now) && int32_t(now - _nextScratchAt[other]) >= 0 &&
          fabsf(_catX - postStop) > 20 && _walkTarget != postStop) {
        _otherPerchGoal = false;
        _otherWalkTo = postStop;
        _nextScratchAt[other] = now + random(25000, 42000);
      }
    }
    const float progress = min(1.0f, (now - _otherWalkAt) / 1450.0f);
    if (!visitingAction) _otherX = _otherWalkFrom + (_otherWalkTo - _otherWalkFrom) * ease(progress);
    Pounce& visitorPounce = _laserPounces[other];
    PounceFrame visitorLeap{};
    if (visitorPounce.active()) {
      const float age = min(1.0f, (now - visitorPounce.start) / float(visitorPounce.duration));
      visitorLeap = pounceFrame(age);
      _otherX = visitorPounce.from + (visitorPounce.to - visitorPounce.from) * visitorLeap.travel;
      if (age >= 1) {
        visitorPounce.duration = 0;
        _otherWalkFrom = _otherWalkTo = _otherX;
        _otherWalkAt = now;
      }
    }
    const float otherWalk = visitingAction ? socialApproach : _otherWalkFrom == _otherWalkTo ? 0 : sinf(progress * PI);
    const float otherHeight = _otherPerchGoal ? PERCH_HEIGHT * ease(constrain(1 - fabsf(_otherX - perchX()) / 32.0f, 0.0f, 1.0f)) : 0;
    _otherPerchHeight += constrain(otherHeight - _otherPerchHeight, -heightStep, heightStep);
    CatPose companion;
    companion.dark = catDark;
    companion.scale = catScale(_pet.stage(other)) * (1 - 0.25f * _otherPerchHeight / PERCH_HEIGHT);
    colorCat(companion, _pet.coat(other), _pet.features(other));
    companion.outfit = static_cast<uint8_t>(_pet.outfit(other));
    companion.tail = sinf(now * 0.002f + 2);
    companion.breathe = uint8_t(sinf(now * 0.003f + 2) + 1);
    companion.look = catX < _otherX ? -2 : 2;
    if (now % 5100 < 150) companion.eyes = CatPose::Eyes::Closed;
    if (visitingAction) {
      companion.eyes = pose.eyes;
      companion.mouth = pose.mouth;
      companion.look = -pose.look;
    }
    if (!otherAsleep && sulking()) {
      companion.eyes = CatPose::Eyes::Sad;
      companion.mouth = CatPose::Mouth::Frown;
    }
    Animation& otherAnim = _reactions[other];
    if (otherAnim.kind != Reaction::None && now - otherAnim.at >= otherAnim.duration) otherAnim.kind = Reaction::None;
    const uint32_t otherAge = now - _otherWalkAt;
    otherScratching = hasPost && !otherAsleep && _otherSettle == 0 && !visitingAction && !ballPlaying &&
                                 !visitorPounce.active() && otherAnim.kind == Reaction::None && _otherPerchHeight < 2 &&
                                 _otherWalkTo == postStop && progress >= 1 && otherAge < 1450 + POST_SCRATCH_MS;
    if (!hasPost || _otherWalkTo != postStop || otherAsleep) _postRequested[other] = false;
    if (otherScratching) {
      scratchPose(companion, otherAge - 1450);
      const bool requested = _postRequested[other];
      _postRequested[other] = false;
      if (requested && _wishes[other] == Wish::Play) {
        _wishes[other] = Wish::None;
        _wishAt[other] = now;
        _pet.fulfillWish(other);
      }
    }
    if (otherAnim.kind == Reaction::Purr && !otherAsleep) {
      companion.eyes = CatPose::Eyes::Happy;
      companion.blush = true;
      frame.otherHeart = true;
    } else if (otherAnim.kind == Reaction::Eat) {
      companion.mouth = now / 170 % 2 ? CatPose::Mouth::Open : CatPose::Mouth::Smile;
      frame.otherBowl = true;
    }
    const int otherJump = lroundf(visitorLeap.lift * visitorPounce.lift) + (visitingAction ? lroundf(max(0.0f, -socialBeat) * (_social == Social::Play ? 11 : 5)) : 0);
    frame.other = CatDraw(lroundf(_otherX), ROOM_FLOOR_Y - lroundf(_otherPerchHeight) - otherJump, companion, ease(_otherSettle),
                   sleepingRoll(now - _otherSleepStarted), otherWalk,
                   otherScratching ? -postSide : visitingAction ? -_socialDirection : visitorPounce.active() ? (visitorPounce.to < visitorPounce.from ? -1 : 1) : _otherWalkTo < _otherWalkFrom ? -1 : 1,
                   visitingAction ? socialTime * 0.009f : progress * 4 * PI,
                   visitingAction ? max(0.0f, -socialBeat) * 0.55f : visitorLeap.reach,
                   !visitingAction && visitorPounce.reachesUp);
    frame.otherFloor = ROOM_FLOOR_Y - lroundf(_otherPerchHeight);
  }

  const int socialJump = visitingAction ? lroundf(max(0.0f, socialBeat) * (_social == Social::Play ? 11 : 5)) : 0;
  if (!hasPost || _walkTarget != postStop || asleep) _postRequested[_pet.selected()] = false;
  if (scratching) {
    scratchPose(pose, now - _lastWalk);
    if (_postRequested[_pet.selected()]) {
      _postRequested[_pet.selected()] = false;
      fulfillWish(Wish::Play);
    }
  }
  frame.cat = CatDraw(catX, catFloor - socialJump - lroundf(roomPounce.lift * laserPounce().lift), pose,
               ease(_settle), _sleepRoll, meal ? 1.0f : visitingAction ? socialApproach : ease(_walkBlend) * (1 - _settle),
               scratching ? -postSide : visitingAction ? _socialDirection : laserPounce().active() ? pounceDirection : _walkDirection,
               visitingAction ? socialTime * 0.009f : _walkPhase,
               visitingAction ? max(0.0f, socialBeat) * 0.55f : roomPounce.reach,
               !visitingAction && laserPounce().reachesUp);
  frame.catFloor = catFloor;
  frame.headTop = headTop;
  frame.t = t;
  frame.asleep = asleep;
  frame.socialMark = visitingAction && socialTime >= SOCIAL_APPROACH_MS && fabsf(socialBeat) > 0.75f;

  // Speech bubble for reactions and for needs while idle
  if (animation().kind == Reaction::NotHungry || animation().kind == Reaction::TooTired || animation().kind == Reaction::WokeUp) {
    frame.bubble = animation().kind;
  } else if (animation().kind == Reaction::None && !asleep && !visitingAction && (now / 4000) % 2) {
    const PetStats& st = _pet.stats();
    if (st.food < 250) frame.bubble = Reaction::Eat;
    else if (st.energy < 200) frame.bubble = Reaction::FellAsleep;
    else if (st.fun < 250) frame.bubble = Reaction::Play;
  }

  layoutRoomNames(catX);
  if (_idleClockAt) frameIdleClock(now);
  present(STAGE_Y, STAGE_H, [&] { drawRoomFrame(frame); });
}

// Draws one room frame from what renderStage worked out; runs once per strip, so reads only.
void Ui::drawRoomFrame(const RoomFrame& f) const {
  const uint32_t now = f.now;
  const int catX = f.cat.x;
  drawRoom(_darkness);
  if (f.bowl) drawBowl(_stage, animation().bowlX, ROOM_FLOOR_Y + 2, f.bowlLevel);
  if (f.purr) {
    for (int i = 0; i < 3; i++) {
      float p = f.t * 1.4f - i * 0.2f;
      if (p < 0 || p > 1) continue;
      int hx = catX - 20 + i * 20 + int(sinf(p * 6 + i) * 6);
      drawHeart(_stage, hx, f.headTop + 10 - int(p * 40), 5 + i % 2, pal::red);
    }
  }
  if (_visiting) {
    if (f.otherHeart) drawHeart(_stage, f.other.x + 14, f.otherFloor - 57, 4, pal::pink);
    if (f.otherBowl) drawBowl(_stage, f.other.x + (f.other.x < W / 2 ? -28 : 28), f.otherFloor, 2);
    drawCatPose(_stage, f.other.x, f.other.y, f.other.pose, f.other.settle, f.other.roll, f.other.walk, f.other.direction,
                f.other.phase, f.other.reach, f.other.reachesUp);
  }
  drawCatPose(_stage, f.cat.x, f.cat.y, f.cat.pose, f.cat.settle, f.cat.roll, f.cat.walk, f.cat.direction,
              f.cat.phase, f.cat.reach, f.cat.reachesUp);
  drawRoomBall(now, catX, f.catFloor, f.cat.pose);
  drawRoomNames();
  if (f.socialMark) {
    const int center = lroundf((_catX + _otherX) * 0.5f);
    if (_social == Social::Play) drawHeart(_stage, center, ROOM_FLOOR_Y - 43, 4, pal::pink);
    else {
      _stage.drawLine(center - 8, ROOM_FLOOR_Y - 35, center - 3, ROOM_FLOOR_Y - 28, pal::yellow);
      _stage.drawLine(center + 8, ROOM_FLOOR_Y - 35, center + 3, ROOM_FLOOR_Y - 28, pal::yellow);
    }
  }

  if (f.asleep && _settle >= 1.0f) {
    // Floating "z z Z"
    _stage.setTextColor(pal::white);
    _stage.setTextDatum(textdatum_t::middle_center);
    for (int i = 0; i < 3; i++) {
      float p = fmodf(now * 0.0004f + i / 3.0f, 1.0f);
      if (p > 0.6f) _stage.setFont(&fonts::FreeSansBold9pt7b);
      else _stage.setFont(&fonts::Font2);
      _stage.drawString("z", catX - 30 + int(p * 40), f.catFloor - 50 - int(p * 50));
    }
  }

  if (f.bubble != Reaction::None) {
    const int bubbleX = catX > 155 ? catX - 73 : catX + int(40 * f.cat.pose.scale);
    drawBubble(bubbleX, max(8, f.headTop - 8), f.bubble);
  }
  if (_laserHeld) {
    if (_tool == Tool::Feather) {
      const int tip = _laserX + lroundf(sinf(now * 0.024f) * 4);
      _stage.drawLine(_laserX + 11, _laserY - 18, tip, _laserY, pal::ink);
      _stage.fillEllipse(tip - 3, _laserY + 2, 7, 4, rgb(108, 163, 192));
      _stage.fillEllipse(tip + 2, _laserY + 5, 6, 4, rgb(175, 99, 168));
      _stage.drawLine(tip - 7, _laserY + 4, tip + 6, _laserY + 2, pal::paper);
    } else {
      _stage.fillCircle(_laserX, _laserY, 4, pal::red);
      _stage.fillCircle(_laserX, _laserY, 1, pal::white);
    }
  }
  if (_brushHeld) {
    wideLine(_stage, _brushX + 4, _brushY - 4, _brushX + 13, _brushY - 13, 4, rgb(121, 76, 51));
    _stage.fillRoundRect(_brushX - 7, _brushY - 5, 13, 8, 3, rgb(202, 136, 83));
    for (int x = -5; x <= 3; x += 2) _stage.drawFastVLine(_brushX + x, _brushY + 2, 4, pal::ink);
  }
  // The clock face hides the room label, so the screen reads as a plain clock.
  if (!_idleClockAt) {
    char owner[25];
    snprintf(owner, sizeof(owner), "%s's room", _pet.name(_roomCat));
    _stage.setFont(&fonts::Font2);
    _stage.setTextDatum(textdatum_t::middle_left);
    _stage.setTextColor(pal::ink);
    _stage.fillRoundRect(4, HUD_H + 1, min(118, int(_stage.textWidth(owner)) + 12), 20, 5, pal::paper);
    _stage.drawString(owner, 10, HUD_H + 11);
  }
  if (_idleClockAt) drawIdleClock(now);
  else drawRoomHud(now);
}

void Ui::drawRoomHud(uint32_t now) const {
  _stage.setFont(&fonts::Font2);
  _stage.setTextDatum(textdatum_t::middle_center);
  _stage.setTextColor(pal::white);
  int alerts = 0;
  for (uint8_t cat = 0; cat < _pet.count(); ++cat) {
    if (cat != _pet.selected() && (!_visiting || cat != _otherCat) && _pet.attention(cat) != Attention::None) ++alerts;
  }
  char rooms[14];
  if (alerts) snprintf(rooms, sizeof(rooms), "Rooms !%d", alerts);
  else strlcpy(rooms, "Rooms", sizeof(rooms));
  _stage.fillRoundRect(3, 3, ROOMS_W - 6, HUD_H - 5, 5, alerts ? rgb(153, 63, 82) : HEADER_BG);
  _stage.drawString(rooms, ROOMS_W / 2, 15);
  _stage.fillRoundRect(ROOMS_W, 3, ITEMS_X - ROOMS_W - 3, HUD_H - 5, 5,
                       _pet.sick(_pet.selected()) ? rgb(153, 63, 82) : HEADER_BG);
  _stage.drawString("Stats", (ROOMS_W + ITEMS_X - 3) / 2, 15);
  _stage.fillRoundRect(SHOP_X, 3, W - SHOP_X - 3, HUD_H - 5, 5, HEADER_BG);
  char shop[18];
  if (_pet.testMode()) strlcpy(shop, "Shop free", sizeof(shop));
  else snprintf(shop, sizeof(shop), "Shop %u", unsigned(_pet.coins()));
  _stage.drawString(shop, (SHOP_X + W - 3) / 2, 15);
  _stage.fillRoundRect(ITEMS_X, 3, SHOP_X - ITEMS_X - 4, HUD_H - 5, 5,
                      _tool != Tool::Hands ? rgb(78, 119, 106) : HEADER_BG);
  _stage.drawString(TOOL_NAMES[static_cast<uint8_t>(_tool)], (ITEMS_X + SHOP_X - 4) / 2, 15);
  constexpr const char* WISH_LABELS[] = {
    "", "Wants brushing", "Wants to play", "Wants the perch", "Wants a nap", "Wants pets", "",
    "Wants it brighter", "Wants it darker", "Wants the ball", "Wants an outfit",
    "Wants the feather", "Wants the laser", "Wants a playmate", "Wants clothes off",
    "Wants a bandana", "Wants a bow", "Wants a scarf", "Wants a bell", "Wants a vest", "Wants a cap"
  };
  const bool justDone = _wishDoneAt && now - _wishDoneAt < 1900;
  const Wish wish = _wishes[_pet.selected()];
  const bool resting = needsBreak(_pet.selected(), now);
  const uint32_t angryUntil = _interactions[_pet.selected()].angryUntil;
  const bool angry = resting && angryUntil && int32_t(angryUntil - now) > 0;
  const bool phone = sulking() && !_pet.sleeping(_pet.selected());
  const bool proud = _proudUntil && !phone && !_pet.sleeping(_pet.selected());
  char grudge[20];
  if (phone && !phoneAgitated()) {
    const uint32_t left = (_grudgeUntil - now + 999) / 1000;
    snprintf(grudge, sizeof(grudge), "Sulking %lu:%02lu", (unsigned long)(left / 60), (unsigned long)(left % 60));
  } else {
    strlcpy(grudge, "Too much phone", sizeof(grudge));
  }
  if (resting || justDone || wish != Wish::None || phone || proud) {
    _stage.fillRoundRect(123, HUD_H + 1, 113, 20, 6, resting ? rgb(248, 213, 218) : pal::paper);
    _stage.setTextColor(pal::ink);
    char visit[22];
    if (wish == Wish::Visit) {
      snprintf(visit, sizeof(visit), "Visit %s", _pet.name(_visitTarget[_pet.selected()]));
      _stage.setFont(&fonts::Font0);
    }
    _stage.drawString(angry ? "Angry" : phone ? grudge : proud ? "Proud of you" : resting ? "Needs a break" : justDone ? "Wish fulfilled" :
                      wish == Wish::Visit ? visit : WISH_LABELS[static_cast<uint8_t>(wish)], 179, HUD_H + 11);
    _stage.setFont(&fonts::Font2);
  }
  if (_feedbackAt && now - _feedbackAt < 2200 && (_energyDelta || _loveDelta)) {
    char notice[38];
    if (_energyDelta && _loveDelta) snprintf(notice, sizeof(notice), "Energy +%d%%   Love %+d", _energyDelta, _loveDelta);
    else if (_energyDelta) snprintf(notice, sizeof(notice), "Energy +%d%%", _energyDelta);
    else snprintf(notice, sizeof(notice), "Love %+d", _loveDelta);
    const int y = HUD_H + 24;
    const int width = min(W - 12, int(_stage.textWidth(notice)) + 18);
    _stage.fillRoundRect((W - width) / 2, y, width, 20, 6,
                         _loveDelta < 0 ? rgb(248, 213, 218) : rgb(220, 240, 207));
    _stage.setTextColor(pal::ink);
    _stage.drawString(notice, W / 2, y + 10);
  }
  if (_familyNoticeAt && now - _familyNoticeAt < 4500) {
    _stage.fillRoundRect(34, ROOM_FLOOR_Y - 58, 172, 19, 5, pal::paper);
    _stage.setTextColor(pal::ink);
    _stage.drawString(_birthNotice ? "Kitten born! Check Rooms" : "Cats became a couple", W / 2, ROOM_FLOOR_Y - 49);
  }
  if (animation().kind == Reaction::NoCoins || animation().kind == Reaction::SaveFailed) {
    _stage.fillRoundRect(49, HUD_H + 24, 142, 20, 6, rgb(248, 213, 218));
    _stage.setTextColor(pal::ink);
    char price[24];
    snprintf(price, sizeof(price), "A meal costs %u coins", unsigned(Pet::MEAL_PRICE));
    _stage.drawString(animation().kind == Reaction::NoCoins ? price : "Meal could not save", W / 2, HUD_H + 34);
  }
}

// Where each name tag goes; touch uses the same boxes. Once per frame, before drawing.
void Ui::placeNameTag(uint8_t cat, int x, int y) {
  auto& tag = _nameTags[cat];
  tag.width = _stage.textWidth(_pet.name(cat)) + NAME_TAG_PADDING;
  tag.x = constrain(x, tag.width / 2 + 2, W - tag.width / 2 - 2) - tag.width / 2;
  tag.y = y - NAME_TAG_H / 2;
}

void Ui::layoutRoomNames(int activeX) {
  const uint8_t selected = _pet.selected();
  const int y = ROOM_FLOOR_Y + 17;
  _stage.setFont(&fonts::Font0);
  if (!_visiting) {
    placeNameTag(selected, activeX, y);
    return;
  }
  const int guestX = lroundf(_otherX);
  const bool activeLeft = activeX < guestX || (activeX == guestX && selected == 0);
  const uint8_t leftCat = activeLeft ? selected : _otherCat;
  const uint8_t rightCat = activeLeft ? _otherCat : selected;
  const int halfLeft = (_stage.textWidth(_pet.name(leftCat)) + NAME_TAG_PADDING + 1) / 2;
  const int halfRight = (_stage.textWidth(_pet.name(rightCat)) + NAME_TAG_PADDING + 1) / 2;
  const int separation = halfLeft + halfRight + 7;
  int left = constrain(min(activeX, guestX), halfLeft + 2, W - halfLeft - 2);
  int right = constrain(max(activeX, guestX), halfRight + 2, W - halfRight - 2);
  if (right - left < separation) {
    left = constrain((left + right - separation) / 2, halfLeft + 2, W - halfRight - separation - 2);
    right = left + separation;
  }
  placeNameTag(leftCat, left, y);
  placeNameTag(rightCat, right, y);
}

void Ui::drawCatName(uint8_t cat) const {
  const auto& tag = _nameTags[cat];
  _stage.setTextDatum(textdatum_t::middle_center);
  _stage.fillRoundRect(tag.x, tag.y, tag.width, NAME_TAG_H, 3, pal::white);
  _stage.setTextColor(cat == _pet.selected() ? pal::ink : rgb(109, 103, 120));
  _stage.drawString(_pet.name(cat), tag.x + tag.width / 2, tag.y + NAME_TAG_H / 2);
}

void Ui::drawRoomNames() const {
  _stage.setFont(&fonts::Font0);
  drawCatName(_pet.selected());
  if (_visiting) drawCatName(_otherCat);
}

Ui::Wish Ui::outfitWish(Outfit outfit) {
  constexpr Wish outfitWishes[] = {Wish::RemoveClothes, Wish::Bandana, Wish::Bow, Wish::Scarf,
                                   Wish::Bell, Wish::Vest, Wish::Cap};
  static_assert(sizeof(outfitWishes) / sizeof(outfitWishes[0]) == static_cast<int>(Outfit::Count));
  return outfitWishes[static_cast<int>(outfit)];
}

void Ui::updateWish(uint32_t now) {
  const uint8_t cat = _pet.selected();
  if (_wishes[cat] != Wish::None) {
    if (now - _wishAt[cat] >= 95000) {
      _wishes[cat] = Wish::None;
      _wishAt[cat] = now;
    }
    return;
  }
  if (_pet.sleeping() || now - _wishAt[cat] < 25000) return;
  constexpr Wish choices[] = {Wish::Brush, Wish::Play, Wish::Nap, Wish::Pet, Wish::Perch,
                              Wish::Ball, Wish::Feather, Wish::Laser, Wish::Clothes, Wish::PlayWithCat};
  int targets[Pet::MAX_CATS];
  int available = 0;
  if (_pet.homeRoom(cat) == cat) {
    for (uint8_t other = 0; other < _pet.count(); ++other) {
      if (other != cat && _pet.homeRoom(other) == other && (!_visiting || other != _otherCat)) targets[available++] = other;
    }
  }
  if (_pet.stats().energy < 330) _wishes[cat] = Wish::Nap;
  else if (random(5) == 0) {
    const float darkness = roomDarkness(daylightDarkness(false), _roomShade[_roomCat]);
    _wishes[cat] = darkness <= BRIGHT_WISH_MAX ? Wish::Dark :
                   darkness >= DARK_WISH_MIN ? Wish::Bright : random(2) ? Wish::Dark : Wish::Bright;
  }
  else if (available && random(4) == 0) {
    const int mate = _pet.partner(cat);
    _visitTarget[cat] = mate >= 0 && (!_visiting || mate != _otherCat) && random(2) ? mate : targets[random(available)];
    _wishes[cat] = Wish::Visit;
  } else {
    _wishes[cat] = choices[random(sizeof(choices) / sizeof(choices[0]))];
    if (_wishes[cat] == Wish::Clothes && random(2) == 0) {
      const int current = static_cast<int>(_pet.outfit(cat));
      int target = random(static_cast<int>(Outfit::Count) - 1);
      if (target >= current) ++target;
      _wishes[cat] = outfitWish(static_cast<Outfit>(target));
    }
  }
  _wishAt[cat] = now;
}

void Ui::fulfillWish(Wish wish) {
  const uint8_t cat = _pet.selected();
  if (_wishes[cat] != wish) return;
  _wishes[cat] = Wish::None;
  _wishAt[cat] = _wishDoneAt = millis();
  _pet.fulfillWish();
}

void Ui::fulfillPlayWithCat(uint8_t other) {
  fulfillWish(Wish::PlayWithCat);
  fulfillWish(Wish::Play);
  if (_wishes[other] == Wish::PlayWithCat) {
    _wishes[other] = Wish::None;
    _wishAt[other] = millis();
    _pet.fulfillWish(other);
  }
}

void Ui::stopSocial(uint32_t now) {
  if (_social == Social::None) return;
  _social = Social::None;
  _walkStart = _catX;
  _walkTarget = lroundf(_catX);
  _lastWalk = _otherWalkAt = now;
  _otherWalkFrom = _otherWalkTo = _otherX;
  _nextSocialAt = now + random(14000, 23000);
}

void Ui::updateSocial(uint32_t now, bool busy) {
  if (!_visiting) return;
  const bool available = !busy && !needsBreak(_pet.selected(), now) && !needsBreak(_otherCat, now) &&
                         !_pet.sleeping() && !_pet.sleeping(_otherCat) && _settle == 0 &&
                         _perchHeight < 2 && _otherPerchHeight < 2 && !_perchGoal && !_otherPerchGoal;
  if (!available) {
    stopSocial(now);
    return;
  }
  if (_social == Social::None) {
    if (int32_t(now - _nextSocialAt) < 0) return;
    _nextSocialAt = now + random(12000, 19000);
    _social = _pet.meet(_otherCat, random(100));
    if (_social == Social::None) return;
    _socialAt = now;
    _socialFrom = _catX;
    _socialOtherFrom = _otherX;
    _socialDirection = _catX <= _otherX ? 1 : -1;
  }

  const uint32_t age = now - _socialAt;
  if (age >= SOCIAL_SCENE_MS) {
    const Social action = _social;
    const int beforePartner = _pet.partner(_pet.selected());
    const uint8_t beforeCount = _pet.count();
    _pet.finishVisit(_otherCat, action);
    if (_pet.count() != beforeCount || _pet.partner(_pet.selected()) != beforePartner) {
      _birthNotice = _pet.count() != beforeCount;
      _familyNoticeAt = now;
    }
    if (action == Social::Play) fulfillPlayWithCat(_otherCat);
    stopSocial(now);
    return;
  }
  const float approach = ease(min(1.0f, age / float(SOCIAL_APPROACH_MS)));
  const float middle = (max(age, SOCIAL_APPROACH_MS) - SOCIAL_APPROACH_MS) / float(SOCIAL_SCENE_MS - SOCIAL_APPROACH_MS);
  const float beat = sinf(middle * 5 * PI) * sinf(middle * PI);
  const float spread = _social == Social::Play ? 25 - 5 * beat : 25 - 8 * beat + 14 * ease(middle);
  const float together = _social == Social::Play ? beat * 9 : 0;
  _catX = _socialFrom + (CAT_X - _socialDirection * spread + together - _socialFrom) * approach;
  _otherX = _socialOtherFrom + (CAT_X + _socialDirection * spread + together - _socialOtherFrom) * approach;
}

void Ui::updateBall(uint32_t now, uint32_t elapsed) {
  RoomBall& ball = _balls[_roomCat];
  if (!ball.placed) return;
  if (ball.playAt) {
    const uint32_t playTime = now - ball.playAt;
    const float playerX = ball.player == _pet.selected() ? _catX : _otherX;
    const bool asleep = _pet.sleeping(ball.player);
    ball.x = playerX + sinf(playTime * PI / 420.0f) * 13;
    if (playTime >= 2450 || asleep) {
      ball.playAt = 0;
      ball.lastPlay = now;
      ball.speed = asleep ? 0 : (playerX < W / 2 ? 105 : -105);
      _lastWalk = now;
    }
    return;
  }

  const float seconds = elapsed / 1000.0f;
  ball.x += ball.speed * seconds;
  if (ball.x < 14 || ball.x > W - 14) {
    ball.x = constrain(ball.x, 14.0f, float(W - 14));
    ball.speed *= -0.68f;
  }
  ball.speed *= max(0.0f, 1 - 0.85f * seconds);
  if (fabsf(ball.speed) < 2) ball.speed = 0;
  const bool ready = !ball.lastPlay || now - ball.lastPlay >= 6500;
  if (ready && _social == Social::None && !_pet.sleeping() && !_laserHeld && !laserPounce().active() && !_brushHeld &&
      _perchHeight < 2 && _settle == 0 && !needsBreak(_pet.selected(), now) && animation().kind == Reaction::None && fabsf(ball.x - _catX) < 20 && fabsf(ball.speed) < 52) {
    ball.playAt = now;
    ball.player = _pet.selected();
    ball.speed = 0;
    _walkStart = _catX;
    _walkTarget = lroundf(_catX);
    if (ball.invitationAt && ball.invitedCat == ball.player) {
      const bool recent = now - ball.invitationAt <= 9000;
      ball.invitationAt = 0;
      if (recent) {
        fulfillWish(Wish::Ball);
        fulfillWish(Wish::Play);
      }
    }
  }
}

void Ui::drawRoomBall(uint32_t now, int catX, int catFloor, const CatPose& pose) const {
  const RoomBall& ball = _balls[_roomCat];
  if (!ball.placed) return;
  int y = ROOM_FLOOR_Y - 6;
  if (ball.playAt) {
    const float phase = (now - ball.playAt) * PI / 420.0f;
    const int hand = cosf(phase) < 0 ? 1 : -1;
    const float effort = fabsf(cosf(phase));
    CatPose paw = pose;
    if (ball.player != _pet.selected()) {
      catX = lroundf(_otherX);
      catFloor = ROOM_FLOOR_Y - lroundf(_otherPerchHeight);
      paw = CatPose{};
      paw.scale = catScale(_pet.stage(ball.player));
      colorCat(paw, _pet.coat(ball.player), _pet.features(ball.player));
    }
    const int pawX = catX + hand * int(5 + effort * 8);
    y -= int(fabsf(sinf(phase * 2)) * 4);
    wideLine(_stage, catX + hand * int(7 * paw.scale), catFloor - 11,
                        pawX, catFloor - 6 - int(effort * 2), 4, paw.fur);
    _stage.fillEllipse(pawX, catFloor - 6 - int(effort * 2), 4, 3, paw.fur);
  } else {
    y -= int(fabsf(sinf(now * 0.013f)) * min(12.0f, fabsf(ball.speed) * 0.12f));
  }
  _stage.fillEllipse(lroundf(ball.x), ROOM_FLOOR_Y + 1, 7, 2, rgb(101, 78, 87));
  drawBall(_stage, lroundf(ball.x), y, 6, rgb(205, 88, 120));
}

void Ui::drawBubble(int x, int y, Reaction what) const {
  auto& g = _stage;
  g.fillRoundRect(x, y, 40, 30, 10, pal::white);
  g.fillTriangle(x + 6, y + 24, x + 16, y + 28, x - 2, y + 38, pal::white);
  const int cx = x + 20, cy = y + 15;
  switch (what) {
    case Reaction::Eat: drawFish(g, cx, cy, 12, rgb(240, 140, 60)); break;
    case Reaction::Play: drawBall(g, cx, cy, 8, pal::red); break;
    case Reaction::FellAsleep: drawMoon(g, cx, cy, 9, pal::blue, pal::white); break;
    case Reaction::NotHungry:
      drawFish(g, cx, cy, 12, rgb(240, 140, 60));
      wideLine(g, cx - 10, cy - 9, cx + 10, cy + 9, 1.5f, pal::red);
      break;
    case Reaction::TooTired:
      drawBolt(g, cx, cy, 10, rgb(190, 190, 190));
      break;
    case Reaction::WokeUp:
      g.setFont(&fonts::FreeSansBold12pt7b);
      g.setTextColor(pal::ink);
      g.setTextDatum(textdatum_t::middle_center);
      g.drawString("!", cx, cy);
      break;
    default: break;
  }
}

int Ui::Bug::drawX(uint32_t now) const {
  return x + lroundf(sinf((now - born) * 0.0035f) * 11);
}

void Ui::spawnBugs(uint32_t now) {
  int live = 0;
  int slot = -1;
  for (int i = 0; i < 3; ++i) {
    Bug& bug = _bugs[i];
    if (i != _huntTarget && now - bug.born >= 3500) bug.live = false;
    if (bug.live) ++live;
    else slot = i;
  }
  const uint32_t wave = (now - _huntStart) % 5900;
  const int limit = wave >= 2100 && wave < 3800 ? 3 : wave >= 850 && wave < 4800 ? 2 : 1;
  if (live >= limit || (live && int32_t(now - _nextBugAt) < 0)) return;

  for (int attempt = 0; attempt < 14; ++attempt) {
    const int x = random(30, W - 30);
    const int y = random(FLOOR_Y - 18, FLOOR_Y - 5);
    if (fabsf(x - _huntCatX) < 40) continue;
    bool clear = true;
    for (const Bug& bug : _bugs) if (bug.live && abs(x - bug.drawX(now)) < 40) clear = false;
    if (!clear) continue;
    Bug& bug = _bugs[slot];
    bug.x = x;
    bug.y = y;
    bug.born = now;
    bug.scale = 0.72f + random(3) * 0.20f;
    bug.bee = random(3) == 0;
    bug.live = true;
    _nextBugAt = now + 540;
    return;
  }
  _nextBugAt = now + 180;
}

bool Ui::targetBug(int x, int y, uint32_t now) {
  if (_huntPounce.active() || now - _huntStart >= HUNT_MS) return false;
  float closest = 1.0f;
  int target = -1;
  for (int i = 0; i < 3; ++i) {
    const Bug& bug = _bugs[i];
    if (!bug.live) continue;
    const float dx = (x - bug.drawX(now)) / (8 + 13 * bug.scale);
    const float dy = (y - bug.y) / (8 + 10 * bug.scale);
    const float distance = dx * dx + dy * dy;
    if (distance <= closest) {
      closest = distance;
      target = i;
    }
  }
  if (target < 0) return false;
  Bug& bug = _bugs[target];
  bug.x = bug.drawX(now);
  _huntTarget = target;
  _huntPounce = {_huntCatX, float(bug.x), now, POUNCE_MS};
  return true;
}

void Ui::rewardHunt() {
  if (_huntPaid) return;
  _huntPaid = true;
  _pet.rewardBugHunt(_caught);
  if (_caught) fulfillWish(Wish::Play);
}

void Ui::finishHunt() {
  rewardHunt();
  _mode = Mode::Play;
  if (_caught >= HUNT_GOAL) settlePlayReward(_caught);
  redrawAll();
}

void Ui::settlePlayReward(uint8_t score) {
  if (score >= 3 && _pet.play() == Reaction::Play) react(Reaction::Purr);
}

void Ui::drawGames(bool refused) {
  _lcd.fillScreen(BG);
  _lcd.fillRect(0, 0, W, HEADER_H, refused ? rgb(153, 63, 82) : HEADER_BG);
  if (refused) _lcd.setFont(&fonts::Font2);
  else _lcd.setFont(&fonts::FreeSansBold12pt7b);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setTextColor(pal::white);
  char title[40];
  if (refused && !phoneAgitated()) {
    const uint32_t left = (_grudgeUntil - millis() + 999) / 1000;
    snprintf(title, sizeof(title), "Sulking, won't play for %lu:%02lu", (unsigned long)(left / 60), (unsigned long)(left % 60));
  } else {
    strlcpy(title, refused ? "Sulking: too much phone" : "Games", sizeof(title));
  }
  _lcd.drawString(title, W / 2, HEADER_H / 2);
  _lcd.setFont(&fonts::FreeSansBold12pt7b);
  constexpr const char* games[] = {"Bug Hunt", "Fish Catch", "Mouse Maze", "Toy Tidy", "Yarn Rally", "Treat Team"};
  constexpr const char* instructions[] = {"Tap bugs to pounce", "Catch fish. Dodge boots.", "Chase the mouse", "Push toys onto mats", "Take turns batting the yarn", "Swap lanes to match treats"};
  for (int i = 0; i < GAME_COUNT; ++i) {
    const int y = GAME_ROW_Y + i * GAME_ROW_GAP;
    _lcd.fillRoundRect(14, y, W - 28, GAME_ROW_H, 8, HEADER_BG);
    _lcd.setFont(&fonts::FreeSansBold9pt7b);
    _lcd.drawString(games[i], W / 2, y + 10);
    _lcd.setFont(&fonts::Font2);
    _lcd.drawString(i >= 4 && !_pet.hasCompanion() ? "Requires two cats" : instructions[i], W / 2, y + 24);
  }
  _lcd.fillRoundRect(14, BACK_ROW_Y, W - 28, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.drawString("Back", W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
}

void Ui::startGame(Mode game, uint32_t now) {
  _pet.startGame(_pet.selected());
  _mode = game;
  _downHit = Hit::None;
  _pressedBtn = -1;
  if (game == Mode::YarnRally || game == Mode::TreatTeam) {
    const int partner = _pet.partner(_pet.selected());
    const uint8_t other = partner >= 0 ? partner : (_pet.selected() + 1) % _pet.count();
    _pet.startGame(other);
    _lcd.fillScreen(BG);
    drawHeader(true);
    drawStats(true);
    drawDuoButtons(DuoPhase::Ready);
    if (game == Mode::YarnRally) {
      _rally = {};
      _rally.other = other;
      drawYarnRally(now);
    } else {
      _treats = {};
      _treats.other = other;
      drawTreatTeam(now);
    }
    return;
  }
  if (game == Mode::Maze || game == Mode::ToyPuzzle) {
    if (game == Mode::Maze) {
      constexpr int count = sizeof(MAZES) / sizeof(MAZES[0]);
      _mazeLayout = _mazeLayout < 0 ? random(count) : (_mazeLayout + 1 + random(count - 1)) % count;
    } else if (game == Mode::ToyPuzzle) {
      constexpr int count = sizeof(TOY_PUZZLES) / sizeof(TOY_PUZZLES[0]);
      _toyLayout = _toyLayout < 0 ? random(count) : (_toyLayout + 1 + random(count - 1)) % count;
    }
    _boardMirror = random(2);
    startBoardGame(now);
    return;
  }
  _huntStart = now;
  _huntCatX = game == Mode::FishCatch ? CAT_X : _catX;
  _huntPounce.duration = 0;
  _huntTarget = -1;
  for (auto& bug : _bugs) bug.live = false;
  _nextBugAt = now;
  _catchAt = 0;
  _huntPaid = false;
  _caught = 0;
  for (auto& item : _falling) item = {};
  _fishFrame = _nextDrop = now;
  _fishTarget = CAT_X;
  _fishScore = 0;
  _fishStunUntil = 0;
  _lcd.fillScreen(BG);
  drawHeader(true);
  drawStats(true);
  drawButtons();
  if (game == Mode::BugHunt) drawBugHunt(now);
  else drawFishCatch(now);
}

void Ui::finishFishCatch() {
  if (!_huntPaid) {
    _huntPaid = true;
    _pet.rewardFishCatch(_fishScore);
  }
  if (_fishScore) fulfillWish(Wish::Play);
  _mode = Mode::Play;
  settlePlayReward(_fishScore);
  redrawAll();
}

void Ui::drawFishCatch(uint32_t now) {
  const uint32_t age = now - _huntStart;
  if (age >= FISH_CATCH_MS + 2400) {
    finishFishCatch();
    return;
  }

  const uint32_t frame = min(now - _fishFrame, uint32_t(70));
  _fishFrame = now;
  const bool playing = age < FISH_CATCH_MS;
  const bool stunned = _fishStunUntil && int32_t(now - _fishStunUntil) < 0;
  const float maxStep = frame * (stunned ? 0.032f : 0.17f);
  const float dx = playing ? constrain(_fishTarget - _huntCatX, -maxStep, maxStep) : 0;
  _huntCatX += dx;

  if (playing && int32_t(now - _nextDrop) >= 0) {
    for (auto& item : _falling) {
      if (item.born) continue;
      item.born = now;
      item.x = random(22, W - 22);
      item.boot = age > 2800 && random(4) == 0;
      _nextDrop = now + max(420L, 880L - long(age / 52));
      break;
    }
  }
  for (auto& item : _falling) {
    if (!playing || !item.born) continue;
    const float speed = 0.085f + 0.040f * (item.born - _huntStart) / FISH_CATCH_MS;
    const int y = 34 + lroundf((now - item.born) * speed);
    if (y >= FLOOR_Y - 28 && y <= FLOOR_Y - 9 && fabsf(_huntCatX - item.x) < 19) {
      if (item.boot) {
        _fishStunUntil = now + 850;
        if (_fishScore) --_fishScore;
      } else ++_fishScore;
      item.born = 0;
    } else if (y > FLOOR_Y + 7) {
      item.born = 0;
    }
  }

  present(STAGE_Y, STAGE_H, [&] {
    // Keep the center of the lake quiet so falling fish and boots stay visible.
    _stage.fillScreen(rgb(227, 241, 231));
    _stage.fillEllipse(42, 52, 111, 23, rgb(149, 190, 172));
    _stage.fillEllipse(196, 55, 118, 25, rgb(157, 197, 186));
    _stage.fillEllipse(72, 58, 83, 18, rgb(111, 160, 144));
    _stage.fillEllipse(200, 59, 68, 16, rgb(101, 150, 137));
    for (int x = 8; x < W; x += 17) {
      const int height = 8 + (x * 7) % 13;
      _stage.fillTriangle(x - 5, 62, x + 5, 62, x, 62 - height, rgb(78, 133, 113));
    }
    const uint16_t nearWater = rgb(93, 164, 183), farWater = rgb(166, 211, 213);
    for (int y = 62; y < 160; y += 7) {
      _stage.fillRect(0, y, W, min(7, 160 - y), blend(farWater, nearWater, (y - 62) / 98.0f));
    }
    for (int i = 0; i < 15; ++i) {
      const int x = 8 + (i * 53) % 207, y = 68 + (i * 23) % 85;
      _stage.drawFastHLine(x, y, 8 + i % 4 * 4, rgb(165, 211, 215));
    }
    for (int x : {10, 231}) {
      _stage.fillEllipse(x, 155, 13, 5, rgb(77, 132, 110));
      for (int i = -2; i <= 2; ++i) {
        const int top = 128 + abs(i) * 5;
        _stage.drawLine(x + i * 2, 158, x + i * 4, top, rgb(66, 122, 86));
        if (i % 2 == 0) _stage.fillRoundRect(x + i * 4 - 1, top - 3, 3, 7, 1, rgb(143, 105, 69));
      }
    }
    _stage.fillRoundRect(13, 151, W - 26, 6, 2, rgb(169, 204, 197));
    constexpr uint16_t seams = rgb(132, 91, 66);
    constexpr uint16_t boards[] = {rgb(205, 164, 118), rgb(217, 178, 132), rgb(197, 151, 107)};
    for (int row = 0; row < 3; ++row) {
      const int y = 156 + row * 15;
      _stage.fillRect(0, y, W, 15, boards[row]);
      _stage.drawFastHLine(0, y, W, seams);
      for (int x = 37 + row * 21; x < W; x += 74) {
        _stage.drawFastVLine(x, y, 15, seams);
        _stage.drawPixel(x + 3, y + 4, seams);
      }
    }
    _stage.fillRoundRect(15, 145, 7, 21, 2, seams);
    _stage.fillRoundRect(W - 22, 145, 7, 21, 2, seams);
    for (const auto& item : _falling) {
      if (!playing || !item.born) continue;
      const float speed = 0.085f + 0.040f * (item.born - _huntStart) / FISH_CATCH_MS;
      const int y = 34 + lroundf((now - item.born) * speed);
      if (item.boot) {
        _stage.fillRoundRect(item.x - 5, y - 9, 10, 16, 2, rgb(99, 69, 60));
        _stage.fillRoundRect(item.x - 12, y + 1, 17, 7, 3, rgb(99, 69, 60));
        _stage.drawFastHLine(item.x - 4, y - 6, 8, pal::white);
      } else {
        drawFish(_stage, item.x, y, 10, rgb(44, 129, 174));
      }
    }

    CatPose pose;
    pose.scale = catScale(_pet.stage());
    colorCat(pose, _pet.coat(_pet.selected()), _pet.features(_pet.selected()));
    pose.outfit = static_cast<uint8_t>(_pet.outfit(_pet.selected()));
    pose.mouth = stunned ? CatPose::Mouth::Frown : CatPose::Mouth::Smile;
    drawCatPose(_stage, lroundf(_huntCatX), FLOOR_Y, pose, 0, 0,
                min(1.0f, fabsf(dx) * 0.28f), dx < 0 ? -1 : 1, _huntCatX * 0.29f);
    _stage.setFont(&fonts::Font2);
    _stage.setTextColor(pal::ink);
    _stage.setTextDatum(textdatum_t::middle_center);
    char status[38];
    if (playing) {
      snprintf(status, sizeof(status), "%u fish   %lu s", unsigned(_fishScore), (unsigned long)((FISH_CATCH_MS - age + 999) / 1000));
      _stage.drawString(stunned ? "Slowed!" : "Drag to move", W / 2, 11);
    } else {
      snprintf(status, sizeof(status), "%u fish   +%u coins", unsigned(_fishScore), unsigned(Pet::gameCoins(_fishScore, false)));
      _stage.fillRoundRect(44, 5, W - 88, 35, 7, pal::paper);
      _stage.drawString("Round finished", W / 2, 11);
    }
    _stage.drawString(status, W / 2, 27);
  });
}

Ui::DuoDifficulty Ui::duoDifficulty() const {
  return _duoDifficulty[_mode == Mode::TreatTeam];
}

bool Ui::pressDuoDifficulty(int x, int y) {
  if (y < STAGE_Y + DUO_DIFFICULTY_Y || y >= STAGE_Y + DUO_DIFFICULTY_Y + DUO_DIFFICULTY_H) return false;
  for (int i = 0; i < 3; ++i) {
    if (x >= BTN_X[i] && x < BTN_X[i] + BTN_W) {
      _duoDifficulty[_mode == Mode::TreatTeam] = static_cast<DuoDifficulty>(i);
    }
  }
  return true;
}

void Ui::drawDuoDifficulty() const {
  const char* labels[] = {"Easy", "Normal", "Hard"};
  _stage.setFont(&fonts::Font2);
  _stage.setTextDatum(textdatum_t::middle_center);
  _stage.setTextColor(pal::white);
  for (int i = 0; i < 3; ++i) {
    const uint16_t color = i == static_cast<int>(duoDifficulty()) ? rgb(78, 119, 106) : HEADER_BG;
    _stage.fillRoundRect(BTN_X[i], DUO_DIFFICULTY_Y, BTN_W, DUO_DIFFICULTY_H, 6, color);
    _stage.drawString(labels[i], BTN_X[i] + BTN_W / 2, DUO_DIFFICULTY_Y + DUO_DIFFICULTY_H / 2);
  }
}

int Ui::rallyBallCount() const {
  return duoDifficulty() == DuoDifficulty::Hard ? 2 : 1;
}

int Ui::rallyFlightMs() const {
  constexpr int opening[] = {1550, 1350, 1500};
  return opening[static_cast<int>(duoDifficulty())] - min(7, int(_rally.hits)) * 80;
}

float Ui::rallyHitWindow() const {
  constexpr float window[] = {0.58f, 0.70f, 0.73f};
  return window[static_cast<int>(duoDifficulty())];
}

void Ui::serveRallyBall(int id, bool right, uint32_t at) {
  auto& ball = _rally.balls[id];
  ball.right = right;
  ball.flightAt = at;
  ball.duration = rallyFlightMs();
  ball.fromX = RALLY_CONTACT_X[!right];
  ball.fromY = RALLY_PAWS_Y;
}

void Ui::updateYarnRally(uint32_t now) {
  for (int i = 0; i < rallyBallCount() && _rally.phase == DuoPhase::Playing; ++i) {
    auto& ball = _rally.balls[i];
    if (rallyProgress(ball, now) < 1) continue;
    if (++_rally.misses == RALLY_MISS_LIMIT) {
      _rally.phase = DuoPhase::Lost;
      drawDuoButtons(_rally.phase);
    } else serveRallyBall(i, !ball.right, now + 700);
  }
}

float Ui::rallyProgress(const RallyBall& ball, uint32_t now) {
  if (!ball.duration) return 0;
  const int32_t elapsed = now - ball.flightAt;
  return constrain(elapsed / float(ball.duration), 0.0f, 1.0f);
}

void Ui::rallyBallPosition(int id, float progress, int& x, int& y) const {
  const auto& ball = _rally.balls[id];
  x = lroundf(ball.fromX + (RALLY_CONTACT_X[ball.right] - ball.fromX) * progress);
  y = lroundf(ball.fromY + (RALLY_PAWS_Y - ball.fromY) * progress - sinf(progress * PI) * (id ? 66 : 36));
}

void Ui::drawDuoButtons(DuoPhase phase) {
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold9pt7b);
  _lcd.setTextColor(pal::white);
  _lcd.fillRoundRect(14, BACK_ROW_Y, 98, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.fillRoundRect(128, BACK_ROW_Y, 98, OPTION_ROW_H, 8, HEADER_BG);
  _lcd.drawString(phase == DuoPhase::Ready ? "Start" : phase == DuoPhase::Playing ? "Retry" : "Setup", 63, BACK_ROW_Y + OPTION_ROW_H / 2);
  _lcd.drawString("Exit", 177, BACK_ROW_Y + OPTION_ROW_H / 2);
}

void Ui::pressYarnRally(int x, int y, uint32_t now) {
  if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
    if (x >= 128 && x < 226) {
      _mode = Mode::Play;
      redrawAll();
    } else if (x >= 14 && x < 112) {
      const bool finished = _rally.phase == DuoPhase::Won || _rally.phase == DuoPhase::Lost;
      const uint8_t other = _rally.other;
      _rally = {};
      _rally.other = other;
      if (!finished) {
        _rally.phase = DuoPhase::Playing;
        serveRallyBall(0, true, now + 600);
        if (rallyBallCount() == 2) serveRallyBall(1, false, now + 1090);
      }
      drawDuoButtons(_rally.phase);
      drawYarnRally(now);
    }
    return;
  }
  if (y < STAGE_Y + 42 || y >= STAGE_Y + STAGE_H) return;
  if (_rally.phase == DuoPhase::Ready) {
    if (!pressDuoDifficulty(x, y) && x >= W / 2) {
      do { _rally.other = (_rally.other + 1) % _pet.count(); } while (_rally.other == _pet.selected());
    }
    drawYarnRally(now);
    return;
  }
  updateYarnRally(now);
  if (_rally.phase != DuoPhase::Playing) return;
  const bool right = x >= W / 2;
  int chosen = -1;
  uint32_t leastTime = UINT32_MAX;
  for (int i = 0; i < rallyBallCount(); ++i) {
    const auto& ball = _rally.balls[i];
    const float progress = rallyProgress(ball, now);
    if (ball.right != right || progress < rallyHitWindow() || progress >= 1) continue;
    const uint32_t remaining = ball.flightAt + ball.duration - now;
    if (remaining >= leastTime) continue;
    chosen = i;
    leastTime = remaining;
  }
  if (chosen < 0) return;
  auto& ball = _rally.balls[chosen];
  rallyBallPosition(chosen, rallyProgress(ball, now), ball.fromX, ball.fromY);
  _rally.hitAt[right] = ball.flightAt = now;
  ball.right = !right;
  ++_rally.hits;
  ball.duration = rallyFlightMs();
  if (_rally.hits == RALLY_GOAL) {
    _rally.phase = DuoPhase::Won;
    _pet.rewardDuoGame(_rally.other);
    fulfillPlayWithCat(_rally.other);
    drawDuoButtons(_rally.phase);
  }
  drawYarnRally(now);
}

void Ui::drawYarnRally(uint32_t now) {
  updateYarnRally(now);
  const bool playing = _rally.phase == DuoPhase::Playing;
  bool target[2]{};
  bool waiting = playing;
  if (playing) {
    for (int i = 0; i < rallyBallCount(); ++i) {
      const auto& ball = _rally.balls[i];
      if (int32_t(now - ball.flightAt) < 0) continue;
      waiting = false;
      target[ball.right] |= rallyProgress(ball, now) >= rallyHitWindow();
    }
  }
  present(STAGE_Y, STAGE_H, [&] {
    constexpr uint16_t wall = rgb(215, 226, 216), floor = rgb(215, 179, 139);
    constexpr uint16_t stripe = rgb(161, 112, 106), carpet = rgb(106, 141, 149);
    _stage.fillScreen(wall);
    _stage.fillRect(0, 112, W, STAGE_H - 112, floor);
    _stage.fillRect(0, 106, W, 6, rgb(172, 152, 136));
    for (int y = 116; y < STAGE_H; y += 15) {
      _stage.drawFastHLine(0, y, W, rgb(182, 143, 113));
      for (int x = 19 + (y * 7) % 49; x < W; x += 58) _stage.drawFastVLine(x, y, 15, rgb(182, 143, 113));
    }
    _stage.fillRoundRect(19, 133, W - 38, 45, 14, shade(carpet));
    _stage.fillRoundRect(19, 130, W - 38, 43, 14, carpet);
    _stage.drawRoundRect(24, 135, W - 48, 33, 10, rgb(185, 204, 195));
    for (int i = 0; i < 2; ++i) {
      const bool right = i == 1;
      const bool swat = _rally.hitAt[i] && now - _rally.hitAt[i] < 260;
      const int x = right ? W - 51 : 51, y = 153;
      const uint8_t cat = right ? _rally.other : _pet.selected();
      const uint16_t mat = right ? stripe : rgb(78, 121, 154);
      _stage.fillEllipse(x, y + 6, 31, 9, target[i] ? pal::yellow : mat);
      _stage.drawEllipse(x, y + 6, 27, 6, pal::paper);
      CatPose pose;
      pose.scale = 0.46f;
      pose.outfit = static_cast<uint8_t>(_pet.outfit(cat));
      colorCat(pose, _pet.coat(cat), _pet.features(cat));
      const float hop = swat ? sinf((now - _rally.hitAt[i]) * PI / 260) : 0;
      drawCatPose(_stage, x, y - lroundf(hop * 12), pose, 0, 0, hop * 0.5f, right ? -1 : 1, 0, hop);
      _stage.setFont(&fonts::Font2);
      _stage.setTextDatum(textdatum_t::middle_center);
      _stage.setTextColor(pal::ink);
      _stage.drawString(_pet.name(cat), x, 184);
      if (target[i]) {
        _stage.fillRoundRect(x - 25, 61, 50, 21, 5, pal::yellow);
        _stage.drawString("Tap!", x, 71);
      }
    }
    if (playing) {
      for (int i = 0; i < rallyBallCount(); ++i) {
        const auto& ball = _rally.balls[i];
        if (int32_t(now - ball.flightAt) < 0) continue;
        int x, y;
        rallyBallPosition(i, rallyProgress(ball, now), x, y);
        _stage.fillEllipse(x, 148, 7, 2, rgb(81, 120, 132));
        drawBall(_stage, x, y, 8, i ? rgb(88, 147, 207) : rgb(211, 94, 123));
      }
    } else if (_rally.phase == DuoPhase::Ready || _rally.phase == DuoPhase::Won) {
      drawBall(_stage, W / 2, 127, 8, rgb(211, 94, 123));
    }
    for (int i = 0; i < 2; ++i) {
      if (!_rally.hitAt[i] || now - _rally.hitAt[i] >= 260) continue;
      const int x = RALLY_CONTACT_X[i];
      const int size = 3 + (now - _rally.hitAt[i]) / 55;
      _stage.drawFastVLine(x, RALLY_PAWS_Y - 19 - size, size, pal::yellow);
      _stage.drawLine(x + 4, RALLY_PAWS_Y - 18, x + 7 + size, RALLY_PAWS_Y - 20 - size, pal::yellow);
    }

    _stage.fillRoundRect(27, 3, W - 54, 38, 8, pal::paper);
    _stage.setFont(&fonts::FreeSansBold9pt7b);
    _stage.setTextColor(pal::ink);
    _stage.setTextDatum(textdatum_t::middle_center);
    const char* title = _rally.phase == DuoPhase::Won ? "Rally won! +4 coins" :
                        _rally.phase == DuoPhase::Lost ? "Rally over" :
                        waiting && _rally.misses ? "Missed. New serve" : "Yarn Rally";
    _stage.drawString(title, W / 2, 14);
    _stage.setFont(&fonts::Font0);
    char guide[32];
    if (_rally.phase == DuoPhase::Ready) {
      _stage.drawString("Tap right cat to switch", W / 2, 31);
      drawDuoDifficulty();
    } else {
      snprintf(guide, sizeof(guide), "Returns %u/%d   Misses %u/%d", unsigned(_rally.hits), RALLY_GOAL,
               unsigned(_rally.misses), RALLY_MISS_LIMIT);
      _stage.drawString(guide, W / 2, 31);
    }
  });
}

int Ui::treatFallMs() const {
  constexpr int opening[] = {1470, 1330, 1210};
  return opening[static_cast<int>(duoDifficulty())] - min(9, int(_treats.wave)) * 65;
}

void Ui::serveTreats(uint32_t now) {
  const DuoDifficulty difficulty = duoDifficulty();
  const bool roomForTwo = _treats.caught + 1 < TREAT_GOAL && _treats.missed + 1 < TREAT_MISS_LIMIT;
  const bool pair = roomForTwo && (difficulty == DuoDifficulty::Hard ||
                                   (difficulty == DuoDifficulty::Normal ? _treats.wave % 2 == 1 : _treats.wave % 3 == 2));
  _treats.firstLane = random(2);
  _treats.lanes = pair ? 3 : 1u << _treats.firstLane;
  _treats.dropAt[_treats.firstLane] = now + 420;
  const int stagger = difficulty == DuoDifficulty::Hard ? 240 : difficulty == DuoDifficulty::Normal ? 390 : 0;
  _treats.dropAt[!_treats.firstLane] = now + 420 + stagger;
  if (pair && difficulty != DuoDifficulty::Easy && (difficulty == DuoDifficulty::Hard || random(2))) {
    // Identical treats require the matching cat to cross after the first catch.
    _treats.chicken = random(2) ? 3 : 0;
  } else {
    _treats.chicken = pair ? 1u << random(2) : random(2) ? _treats.lanes : 0;
  }
}

void Ui::updateTreatTeam(uint32_t now) {
  if (_treats.phase != DuoPhase::Playing) return;
  const int fall = treatFallMs();
  const uint8_t chickenLane = _treats.swapped ? 1 : 2;
  for (int lane : {int(_treats.firstLane), int(!_treats.firstLane)}) {
    const uint8_t bit = 1u << lane;
    if (!(_treats.lanes & bit) || int32_t(now - _treats.dropAt[lane]) < fall) continue;
    const uint32_t landed = _treats.dropAt[lane] + fall;
    const bool reached = !_treats.swapping || landed - _treats.swapAt >= TREAT_SWAP_MS;
    const bool matched = reached && !((_treats.chicken ^ chickenLane) & bit);
    _treats.lanes &= ~bit;
    _treats.caughtLanes &= ~bit;
    _treats.resolvedAt[lane] = now;
    if (matched) {
      _treats.caughtLanes |= bit;
      ++_treats.caught;
    } else {
      ++_treats.missed;
    }
  }
  if (_treats.caught >= TREAT_GOAL) {
    _treats.phase = DuoPhase::Won;
    _pet.rewardDuoGame(_treats.other);
    fulfillPlayWithCat(_treats.other);
    drawDuoButtons(_treats.phase);
  } else if (_treats.missed >= TREAT_MISS_LIMIT) {
    _treats.phase = DuoPhase::Lost;
    drawDuoButtons(_treats.phase);
  } else if (!_treats.lanes) {
    ++_treats.wave;
    serveTreats(now);
  }
}

void Ui::pressTreatTeam(int x, int y, uint32_t now) {
  if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
    if (x >= 128 && x < 226) {
      _mode = Mode::Play;
      redrawAll();
    } else if (x >= 14 && x < 112) {
      const bool finished = _treats.phase == DuoPhase::Won || _treats.phase == DuoPhase::Lost;
      const uint8_t other = _treats.other;
      _treats = {};
      _treats.other = other;
      if (!finished) {
        _treats.phase = DuoPhase::Playing;
        serveTreats(now);
      }
      drawDuoButtons(_treats.phase);
      drawTreatTeam(now);
    }
    return;
  }
  if (y < STAGE_Y + 42 || y >= STAGE_Y + STAGE_H) return;
  if (_treats.phase == DuoPhase::Ready) {
    if (!pressDuoDifficulty(x, y) && x >= W / 2) {
      do { _treats.other = (_treats.other + 1) % _pet.count(); } while (_treats.other == _pet.selected());
    }
    drawTreatTeam(now);
    return;
  }
  updateTreatTeam(now);
  if (_treats.phase == DuoPhase::Playing && (!_treats.swapping || now - _treats.swapAt >= TREAT_SWAP_MS)) {
    _treats.swapped = !_treats.swapped;
    _treats.swapping = true;
    _treats.swapAt = now;
  }
  drawTreatTeam(now);
}

void Ui::drawTreatTeam(uint32_t now) {
  updateTreatTeam(now);
  present(STAGE_Y, STAGE_H, [&] {
    const auto treat = [&](int x, int y, bool chicken, int size) {
      if (chicken) {
        wideLine(_stage, x - size / 2, y + 2, x - size, y + size / 2, 3, pal::paper);
        _stage.fillCircle(x - size, y + size / 2 - 1, 2, pal::paper);
        _stage.fillCircle(x - size + 1, y + size / 2 + 2, 2, pal::paper);
        _stage.fillEllipse(x + 1, y - 1, size - 1, size / 2 + 1, rgb(177, 92, 48));
        _stage.fillEllipse(x + 2, y - 2, size - 2, size / 2, rgb(232, 154, 74));
      } else drawFish(_stage, x, y, size, rgb(50, 127, 176));
    };
    _stage.fillScreen(rgb(243, 225, 196));
    _stage.fillRect(0, 124, W, STAGE_H - 124, rgb(191, 150, 129));
    for (int lane = 0; lane < 2; ++lane) {
      const int x = TREAT_LANES_X[lane];
      // Keep falling treats clear against the two softly shaded chutes.
      _stage.fillRoundRect(x - 39, 39, 78, 93, 14, rgb(226, 198, 165));
      _stage.fillRoundRect(x - 33, 42, 66, 91, 12, rgb(249, 235, 209));
      _stage.drawFastVLine(x - 27, 54, 67, rgb(230, 204, 173));
      _stage.drawFastVLine(x + 26, 54, 67, rgb(230, 204, 173));
      _stage.fillRoundRect(x - 41, TREAT_LINE_Y + 5, 82, 12, 4, rgb(150, 105, 92));
      _stage.drawFastHLine(x - 34, TREAT_LINE_Y + 6, 68, rgb(215, 176, 137));
      _stage.fillEllipse(x, 168, 34, 8, rgb(149, 118, 111));
    }
    for (int y = 145; y < STAGE_H; y += 17) {
      _stage.drawFastHLine(0, y, W, rgb(170, 129, 115));
      _stage.drawFastVLine(y % 2 ? 118 : 121, y, 17, rgb(170, 129, 115));
    }

    if (_treats.phase == DuoPhase::Playing) {
      const int fall = treatFallMs();
      for (int lane = 0; lane < 2; ++lane) {
        const int32_t elapsed = now - _treats.dropAt[lane];
        if (!(_treats.lanes & (1 << lane)) || elapsed < 0) continue;
        const int y = 48 + lroundf((TREAT_LINE_Y - 48) * elapsed / float(fall));
        treat(TREAT_LANES_X[lane], y, _treats.chicken & (1 << lane), 10);
      }
    }
    const float move = _treats.swapping ? min(1.0f, (now - _treats.swapAt) / float(TREAT_SWAP_MS)) : 1.0f;
    const float glide = ease(move);
    for (int cat = 0; cat < 2; ++cat) {
      const int lane = cat ^ _treats.swapped;
      const int from = TREAT_LANES_X[!lane], to = TREAT_LANES_X[lane];
      const int x = lroundf(from + (to - from) * glide);
      const float hop = sinf(move * PI);
      const int floor = 164 - lroundf(hop * (cat ? 6 : 17));
      const uint8_t id = cat ? _treats.other : _pet.selected();
      CatPose pose;
      colorCat(pose, _pet.coat(id), _pet.features(id));
      pose.scale = 0.43f;
      pose.outfit = static_cast<uint8_t>(_pet.outfit(id));
      drawCatPose(_stage, x, floor, pose, 0, 0, hop * 0.45f, lane ? -1 : 1, move * 2 * PI);
      _stage.fillRoundRect(x - 13, floor + 2, 26, 16, 5, cat ? rgb(242, 209, 152) : rgb(192, 220, 232));
      treat(x, floor + 10, cat != 0, 6);
      _stage.setFont(&fonts::Font0);
      _stage.setTextDatum(textdatum_t::middle_center);
      _stage.setTextColor(pal::ink);
      _stage.drawString(_pet.name(id), x, floor + 25);
    }
    _stage.setFont(&fonts::Font2);
    _stage.setTextDatum(textdatum_t::middle_center);
    for (int lane = 0; lane < 2; ++lane) {
      if (!_treats.resolvedAt[lane] || now - _treats.resolvedAt[lane] >= 315) continue;
      const bool caught = _treats.caughtLanes & (1 << lane);
      const int x = TREAT_LANES_X[lane];
      _stage.fillRoundRect(x - 24, 96, 48, 20, 5, caught ? rgb(183, 222, 155) : rgb(236, 172, 159));
      _stage.setTextColor(pal::ink);
      _stage.drawString(caught ? "Yum!" : "Miss", x, 106);
    }

    _stage.fillRoundRect(28, 2, W - 56, 39, 8, pal::paper);
    _stage.setFont(&fonts::FreeSansBold9pt7b);
    _stage.setTextColor(pal::ink);
    _stage.setTextDatum(textdatum_t::middle_center);
    const char* title = _treats.phase == DuoPhase::Won ? "All fed! +4 coins" :
                        _treats.phase == DuoPhase::Lost ? "Kitchen closed" : "Treat Team";
    _stage.drawString(title, W / 2, 14);
    _stage.setFont(&fonts::Font0);
    char guide[36];
    if (_treats.phase == DuoPhase::Ready) {
      _stage.drawString("Tap right cat to switch", W / 2, 31);
      drawDuoDifficulty();
    } else if (_treats.phase == DuoPhase::Playing && !_treats.wave && !_treats.caught && !_treats.missed) {
      _stage.drawString("Tap to swap lanes", W / 2, 31);
    } else {
      snprintf(guide, sizeof(guide), "Caught %u/%d   Misses %u/%d", unsigned(_treats.caught), TREAT_GOAL,
               unsigned(_treats.missed), TREAT_MISS_LIMIT);
      _stage.drawString(guide, W / 2, 31);
    }
  });
}

Ui::BoardGeometry Ui::boardGeometry() const {
  if (_mode == Mode::Maze) return {MAZE_W, MAZE_H, 14, (W - MAZE_W * 14) / 2};
  return {BOARD_W, BOARD_H, TILE, BOARD_X};
}

uint32_t Ui::boardStepMs() const {
  return _mode == Mode::Maze && _mouseRunLength ? 280 : BOARD_STEP_MS;
}

void Ui::startBoardGame(uint32_t now) {
  const auto grid = boardGeometry();
  const bool puzzle = _mode == Mode::ToyPuzzle;
  const char* const* layout = puzzle ? TOY_PUZZLES[_toyLayout] : MAZES[_mazeLayout];
  memset(_mazeSeen, 0, sizeof(_mazeSeen));
  _mouseTile = -1;
  _mouseRunLength = _mouseBursts = 0;
  _toyRollingTo = -1;
  _toyHoldStopped = false;
  for (int y = 0; y < grid.height; ++y) {
    for (int x = 0; x < grid.width; ++x) {
      char tile = layout[y][_boardMirror ? grid.width - 1 - x : x];
      if (tile == '@') {
        _boardCat = y * grid.width + x;
        tile = ' ';
      }
      if (_mode == Mode::Maze && tile == 'G') _mouseTile = y * grid.width + x;
      _board[y][x] = tile;
    }
  }
  _boardFrom = _boardCat;
  _boardMoveAt = now - BOARD_STEP_MS;
  _boardCompleteAt = _boardBlockedUntil = 0;
  _boardOpenedAt = now;
  _toyUndoCount = 0;
  _queuedTile = -1;
  _lcd.fillScreen(BG);
  drawHeader(true);
  drawStats(true);
  _lcd.setTextDatum(textdatum_t::middle_center);
  _lcd.setFont(&fonts::FreeSansBold9pt7b);
  _lcd.setTextColor(pal::white);
  if (!puzzle) _lcd.setFont(&fonts::Font2);
  const char* labels[] = {puzzle ? "Undo" : "Restart", puzzle ? "Restart" : "New maze", "Exit"};
  for (int i = 0; i < 3; ++i) {
    _lcd.fillRoundRect(BTN_X[i], BACK_ROW_Y, BTN_W, OPTION_ROW_H, 8, HEADER_BG);
    _lcd.drawString(labels[i], BTN_X[i] + BTN_W / 2, BACK_ROW_Y + OPTION_ROW_H / 2);
  }
  drawBoardGame(now);
}

void Ui::moveBoardCat(int x, int y, uint32_t now) {
  const auto grid = boardGeometry();
  if (_boardCompleteAt || (_mode == Mode::ToyPuzzle && _toyHoldStopped) || x < grid.left || y < BOARD_Y ||
      x >= grid.left + grid.width * grid.tile || y >= BOARD_Y + grid.height * grid.tile) return;
  const int tapX = (x - grid.left) / grid.tile, tapY = (y - BOARD_Y) / grid.tile;
  const int catX = _boardCat % grid.width, catY = _boardCat / grid.width;
  const int gapX = tapX - catX, gapY = tapY - catY;
  const bool puzzle = _mode == Mode::ToyPuzzle;
  if ((gapX && gapY) || (!gapX && !gapY)) return;
  if (now - _boardMoveAt < boardStepMs()) {
    _queuedTile = tapY * grid.width + tapX;
    return;
  }
  const int dx = (gapX > 0) - (gapX < 0), dy = (gapY > 0) - (gapY < 0);
  const int tx = catX + dx, ty = catY + dy;
  char& next = _board[ty][tx];
  if (next == '#') return;
  const bool pushes = puzzle && (next == 'B' || next == '*');
  const int bx = tx + dx, by = ty + dy;
  if (pushes && (bx < 0 || bx >= grid.width || by < 0 || by >= grid.height ||
      (_board[by][bx] != '.' && _board[by][bx] != ' '))) {
    if (!_boardBlockedUntil) _boardBlockedUntil = now + 1000;
    return;
  }
  if (puzzle) {
    constexpr int capacity = sizeof(_toyUndo) / sizeof(_toyUndo[0]);
    if (_toyUndoCount == capacity) {
      memmove(_toyUndo, _toyUndo + 1, sizeof(_toyUndo) - sizeof(_toyUndo[0]));
      --_toyUndoCount;
    }
    _toyUndo[_toyUndoCount++] = {static_cast<int8_t>(_boardCat), pushes};
  }
  _toyRollingTo = -1;
  if (pushes) {
    char& beyond = _board[by][bx];
    beyond = beyond == '.' ? '*' : 'B';
    next = next == '*' ? '.' : ' ';
    _toyRollingTo = by * grid.width + bx;
    _toyHoldStopped = beyond == '*';
  }
  _boardBlockedUntil = 0;
  _queuedTile = -1;
  _boardFrom = _boardCat;
  _boardCat = ty * grid.width + tx;
  _boardMoveAt = now;
  bool won = next == 'G';
  _mouseRunLength = 0;
  if (_mode == Mode::Maze && !won) fleeMouse();
  if (puzzle) {
    won = true;
    for (int y = 0; y < grid.height; ++y) {
      for (int x = 0; x < grid.width; ++x) if (_board[y][x] == 'B') won = false;
    }
  }
  if (won) {
    _boardCompleteAt = now;
    _pet.rewardBoardGame(puzzle);
    settlePlayReward(3);
    fulfillWish(Wish::Play);
  }
}

uint8_t Ui::mazeLight(int x, int y, int cat) const {
  const int cx = cat % MAZE_W, cy = cat / MAZE_W;
  const int dx = x - cx, dy = y - cy;
  const int distance = abs(dx) + abs(dy);
  if (distance <= 1) return 3 - distance;
  if (distance != 2) return 0;
  if ((dx && _board[cy][cx + (dx > 0 ? 1 : -1)] != '#') ||
      (dy && _board[cy + (dy > 0 ? 1 : -1)][cx] != '#')) return 1;
  return 0;
}

void Ui::fleeMouse() {
  if (_mouseBursts >= 3 || _mouseTile < 0 || !mazeLight(_mouseTile % MAZE_W, _mouseTile / MAZE_W, _boardCat)) return;
  constexpr int directions[] = {1, MAZE_W, -1, -MAZE_W};
  const int catX = _boardCat % MAZE_W, catY = _boardCat / MAZE_W;
  _mouseRun[0] = _mouseTile;
  for (int step = 1; step < int(sizeof(_mouseRun) / sizeof(_mouseRun[0])); ++step) {
    const int current = _mouseRun[step - 1];
    const int distance = abs(current % MAZE_W - catX) + abs(current / MAZE_W - catY);
    const int first = random(4);
    int next = -1;
    for (int i = 0; i < 4; ++i) {
      const int candidate = current + directions[(first + i) % 4];
      if (_board[candidate / MAZE_W][candidate % MAZE_W] != ' ' || candidate == _boardCat) continue;
      if (step > 1 && candidate == _mouseRun[step - 2]) continue;
      if (step == 1 && abs(candidate % MAZE_W - catX) + abs(candidate / MAZE_W - catY) <= distance) continue;
      next = candidate;
      break;
    }
    if (next < 0) break;
    _mouseRun[step] = next;
    _mouseRunLength = step;
  }
  if (!_mouseRunLength) {
    // A cornered mouse stays put until the cat can catch it.
    _mouseBursts = 3;
    return;
  }
  _board[_mouseTile / MAZE_W][_mouseTile % MAZE_W] = ' ';
  _mouseTile = _mouseRun[_mouseRunLength];
  _board[_mouseTile / MAZE_W][_mouseTile % MAZE_W] = 'G';
  ++_mouseBursts;
}

void Ui::drawBoardGame(uint32_t now) {
  const auto grid = boardGeometry();
  const bool puzzle = _mode == Mode::ToyPuzzle;
  if (_boardCompleteAt && now - _boardCompleteAt >= 2400) {
    _mode = Mode::Play;
    redrawAll();
    return;
  }
  present(STAGE_Y, STAGE_H, [&] {
    const bool maze = _mode == Mode::Maze;
    const uint16_t floor = puzzle ? rgb(227, 194, 158) : rgb(223, 211, 161);
    const uint16_t fog = rgb(19, 26, 43), memory = rgb(43, 56, 76);
    const uint16_t backdrop = puzzle ? rgb(206, 185, 158) : rgb(71, 88, 114);
    const uint16_t border = puzzle ? rgb(116, 84, 97) : rgb(35, 47, 68);
    for (int y = 0; y < STAGE_H; y += 8) {
      _stage.fillRect(0, y, W, 8, blend(blend(backdrop, pal::paper, 0.45f), backdrop, y / float(STAGE_H)));
    }
    if (puzzle) {
      for (int y = 14; y < STAGE_H; y += 18) {
        _stage.drawFastHLine(0, y, W, rgb(216, 176, 142));
        for (int x = 11 + y % 19; x < W; x += 43) _stage.drawFastVLine(x, y, 18, rgb(225, 187, 153));
      }
    }
    const int boardWidth = grid.width * grid.tile, boardHeight = grid.height * grid.tile;
    _stage.fillRoundRect(grid.left - 6, BOARD_Y - 2, boardWidth + 12, boardHeight + 7, 6, shade(border));
    _stage.fillRoundRect(grid.left - 5, BOARD_Y - 4, boardWidth + 10, boardHeight + 8, 5, border);
    _stage.drawRoundRect(grid.left - 3, BOARD_Y - 2, boardWidth + 6, boardHeight + 4, 4, backdrop);
    {
      // The blocked perimeter remains part of the board, but draws as one continuous frame.
      const uint16_t rim = maze ? rgb(48, 62, 85) : rgb(148, 106, 95);
      const uint16_t trim = maze ? rgb(86, 103, 123) : rgb(202, 157, 119);
      _stage.fillRoundRect(grid.left, BOARD_Y, boardWidth, boardHeight, 5, rim);
      const int inset = grid.tile - 2;
      const int innerWidth = boardWidth - 2 * inset, innerHeight = boardHeight - 2 * inset;
      _stage.drawRect(grid.left + inset, BOARD_Y + inset, innerWidth, innerHeight, shade(rim));
      _stage.drawFastHLine(grid.left + inset, BOARD_Y + inset, innerWidth, trim);
      _stage.drawFastVLine(grid.left + inset, BOARD_Y + inset, innerHeight, trim);
    }
    _stage.fillRoundRect(19, 2, W - 38, 29, 8, maze ? rgb(37, 48, 68) : pal::paper);
    const auto drawToy = [&](int x, int y, bool parked, float turn) {
      const uint16_t yarn = parked ? rgb(230, 163, 76) : rgb(206, 92, 116);
      _stage.fillEllipse(x + 1, y + 6, 8, 3, rgb(116, 87, 110));
      _stage.fillCircle(x, y - 1, 7, shade(yarn));
      _stage.fillCircle(x - 1, y - 2, 6, yarn);
      for (int band : {-3, 0, 3}) {
        const int bend = lroundf(sinf(turn) * 3);
        _stage.drawLine(x - 4, y + band + bend, x + 3, y + band - bend - 2, blend(yarn, pal::paper, 0.5f));
      }
      _stage.drawLine(x + 5, y + 2, x + 8, y + 4, yarn);
      _stage.drawPixel(x + 9, y + 3, yarn);
    };
    const float step = min(1.0f, (now - _boardMoveAt) / float(BOARD_STEP_MS));
    const float glide = ease(step);
    const float runProgress = min(1.0f, (now - _boardMoveAt) / float(boardStepMs()));
    const int fromX = _boardFrom % grid.width, toX = _boardCat % grid.width;
    const int fromY = _boardFrom / grid.width, toY = _boardCat / grid.width;
    int onMats = 0;
    bool stranded = false;
    const auto wallAt = [&](int x, int y) {
      return x >= 0 && y >= 0 && x < grid.width && y < grid.height && _board[y][x] == '#';
    };
    for (int y = 0; y < grid.height; ++y) {
      for (int x = 0; x < grid.width; ++x) {
        if (x == 0 || y == 0 || x == grid.width - 1 || y == grid.height - 1) continue;
        const int left = grid.left + x * grid.tile, top = BOARD_Y + y * grid.tile;
        const int cx = left + grid.tile / 2, cy = top + grid.tile / 2;
        const char tile = _board[y][x];
        if (maze) {
          const uint8_t before = mazeLight(x, y, _boardFrom);
          const uint8_t after = mazeLight(x, y, _boardCat);
          if (before || after) _mazeSeen[y][x] = true;
          if (!_mazeSeen[y][x]) {
            _stage.fillRect(left, top, grid.tile, grid.tile, fog);
            continue;
          }
          const float light = (before + (after - before) * glide) / 3.0f;
          const uint16_t path = blend(rgb(63, 72, 92), rgb(172, 169, 150), light);
          _stage.fillRect(left, top, grid.tile, grid.tile, path);
          if (tile == '#') {
            const bool west = x > 1 && wallAt(x - 1, y), east = x < grid.width - 2 && wallAt(x + 1, y);
            const bool north = y > 1 && wallAt(x, y - 1), south = y < grid.height - 2 && wallAt(x, y + 1);
            const int wallX = left + (west ? 0 : 2), wallY = top + (north ? 0 : 2);
            const int width = grid.tile - (wallX - left) - (east ? 0 : 2);
            const int height = grid.tile - (wallY - top) - (south ? 0 : 2);
            const uint16_t stone = blend(rgb(48, 60, 79), rgb(116, 134, 143), light);
            const uint16_t edgeLight = blend(stone, rgb(187, 192, 185), 0.18f + light * 0.30f);
            const uint16_t edgeShade = blend(fog, stone, 0.53f);
            _stage.fillRect(wallX, wallY, width, height, stone);
            if (!north) _stage.drawFastHLine(wallX, wallY, width, edgeLight);
            if (!west) _stage.drawFastVLine(wallX, wallY + 1, height - 1, edgeLight);
            if (!south) _stage.fillRect(wallX, wallY + height - 2, width, 2, edgeShade);
            if (!east) _stage.drawFastVLine(wallX + width - 1, wallY + 1, height - 1, edgeShade);
            if (!north && !west) _stage.drawPixel(wallX, wallY, path);
            if (!south && !east) _stage.drawPixel(wallX + width - 1, wallY + height - 1, path);

            // Sample stone grain in board coordinates so it never resets at tile seams.
            for (int row = (wallY + 3) & ~1; row < wallY + height - 2; row += 2) {
              for (int col = (wallX + 3) & ~1; col < wallX + width - 2; col += 2) {
                const unsigned grain = (col * 19u + row * 43u) ^ (col * row * 7u);
                if (grain % 11 == 0) _stage.drawPixel(col, row, blend(stone, edgeShade, 0.34f));
                else if (grain % 13 == 0) _stage.drawPixel(col, row, blend(stone, edgeLight, 0.38f));
              }
            }
            const unsigned detail = (x * 37 + y * 61 + x * y * 13) % 47;
            if (!south && detail % 4 == 0) {
              const int mossX = wallX + width / 2 + int(detail % 3) - 1;
              const int mossY = wallY + height - 3;
              const uint16_t moss = blend(stone, rgb(94, 127, 107), 0.23f + light * 0.42f);
              _stage.drawFastHLine(mossX - 2, mossY, 4, moss);
              _stage.drawFastHLine(mossX, mossY - 1, 3, moss);
            }
          } else {
            const unsigned gravel = (x * 19 + y * 41 + x * y * 7) % 23;
            if (gravel % 3 == 0) _stage.drawFastHLine(left + 3 + gravel % 5, top + 4 + gravel / 4, 2, shade(path));
            if (wallAt(x, y - 1)) _stage.drawFastHLine(left, top, grid.tile, blend(path, fog, 0.30f));
          }
          continue;
        }
        if (tile == '#') {
          const uint16_t wood = rgb(150, 111, 99);
          const uint16_t trim = rgb(205, 162, 127);
          const uint16_t shadow = rgb(108, 77, 76);
          _stage.fillRect(left, top, grid.tile, grid.tile, wood);
          if (!wallAt(x, y - 1)) _stage.fillRect(left, top, grid.tile, 3, trim);
          if (!wallAt(x - 1, y)) _stage.fillRect(left, top, 2, grid.tile, trim);
          if (!wallAt(x, y + 1)) _stage.fillRect(left, top + grid.tile - 3, grid.tile, 3, shadow);
          if (!wallAt(x + 1, y)) _stage.drawFastVLine(left + grid.tile - 1, top, grid.tile, shadow);
          const unsigned grain = (x * 43 + y * 29 + x * y * 11) % 19;
          if (grain % 3 != 0) _stage.drawFastHLine(left + 3 + grain % 6, top + 5 + grain / 2, 5 + grain % 7, rgb(171, 130, 110));
        } else {
          _stage.fillRect(left, top, grid.tile, grid.tile, floor);
          _stage.drawFastHLine(left, top + grid.tile - 1, grid.tile, puzzle ? rgb(199, 157, 126) : rgb(203, 190, 142));
          if (puzzle) _stage.drawFastHLine(left + 3, top + 3 + (x + y) % 3, 9, rgb(237, 208, 175));
          else if ((x + 2 * y) % 3 == 0) _stage.drawFastHLine(left + 6, top + 15, 4, rgb(196, 177, 135));
          if (tile == '.' || tile == '*') {
            const bool occupied = tile == '*' && (step >= 1 || y * grid.width + x != _toyRollingTo);
            const uint16_t cloth = occupied ? rgb(74, 156, 132) : rgb(89, 127, 133);
            _stage.fillRoundRect(left + 1, top + 2, grid.tile - 2, grid.tile - 3, 4, shade(cloth));
            _stage.fillRoundRect(left + 2, top + 2, grid.tile - 4, grid.tile - 5, 4, cloth);
            for (int stripe = top + 5; stripe < top + grid.tile - 5; stripe += 4) {
              _stage.drawFastHLine(left + 4, stripe, grid.tile - 8, blend(cloth, pal::paper, 0.48f));
            }
            if (occupied) ++onMats;
          }
          if (tile == 'B' || tile == '*') {
            if (tile == 'B') {
              // Layouts keep all mats off the outer walls. A ball against one cannot return.
              stranded |= x == 1 || x == grid.width - 2 || y == 1 || y == grid.height - 2 ||
                          ((_board[y][x - 1] == '#' || _board[y][x + 1] == '#') &&
                           (_board[y - 1][x] == '#' || _board[y + 1][x] == '#'));
            }
            if (y * grid.width + x != _toyRollingTo || step >= 1) {
              drawToy(cx, cy, tile == '*', 0);
            }
          }
        }
      }
    }
    if (maze && _mouseTile >= 0 && !_boardCompleteAt) {
      const float run = _mouseRunLength * runProgress;
      const int leg = min(int(run), max(0, int(_mouseRunLength) - 1));
      const int from = _mouseRunLength ? _mouseRun[leg] : _mouseTile;
      const int to = _mouseRunLength ? _mouseRun[leg + 1] : _mouseTile;
      const float fraction = run - leg;
      const int fromX = from % grid.width, fromY = from / grid.width;
      const int toX = to % grid.width, toY = to / grid.width;
      const int x = fraction < 0.5f ? fromX : toX, y = fraction < 0.5f ? fromY : toY;
      const uint8_t light = mazeLight(x, y, _boardFrom) + mazeLight(x, y, _boardCat);
      if (light) {
        const int mx = grid.left + lroundf((fromX + (toX - fromX) * fraction + 0.5f) * grid.tile);
        const int my = BOARD_Y + lroundf((fromY + (toY - fromY) * fraction + 0.5f) * grid.tile);
        int dx = toX - fromX, dy = toY - fromY;
        if (!dx && !dy) {
          const int awayX = x - _boardCat % grid.width, awayY = y - _boardCat / grid.width;
          if (abs(awayX) > abs(awayY)) dx = awayX > 0 ? 1 : -1;
          else dy = awayY > 0 ? 1 : -1;
        }
        const bool running = _mouseRunLength && runProgress < 1;
        const int stride = running ? ((now / 55) % 2 ? 1 : -1) : 0;
        drawMazeMouse(_stage, mx, my, dx, dy, 0.72f + light * 0.045f, stride);
      }
    }
    if (puzzle && _toyRollingTo >= 0 && step < 1) {
      const int dx = _toyRollingTo % grid.width - toX, dy = _toyRollingTo / grid.width - toY;
      const int ballX = grid.left + lroundf((toX + dx * glide + 0.5f) * grid.tile);
      const int ballY = BOARD_Y + lroundf((toY + dy * glide + 0.5f) * grid.tile);
      drawToy(ballX, ballY, false, glide * 3.6f);
    }
    const int cx = grid.left + lroundf((fromX + (toX - fromX) * glide + 0.5f) * grid.tile);
    const int cy = BOARD_Y + lroundf((fromY + (toY - fromY) * glide + 1) * grid.tile) - 1;
    CatPose pose;
    pose.scale = maze ? 0.15f : 0.225f;
    pose.outfit = static_cast<uint8_t>(_pet.outfit(_pet.selected()));
    colorCat(pose, _pet.coat(_pet.selected()), _pet.features(_pet.selected()));
    drawCatPose(_stage, cx, cy, pose, 0, 0, sinf(step * PI) * 0.7f, toX < fromX ? -1 : 1, step * 2 * PI);
    _stage.setFont(&fonts::FreeSansBold9pt7b);
    _stage.setTextColor(maze ? pal::paper : pal::ink);
    _stage.setTextDatum(textdatum_t::middle_center);
    _stage.drawString(_boardCompleteAt && step >= 1 ? (puzzle ? "Tidy! +4 coins" : "Mouse caught! +3 coins") :
                     stranded ? "Toy stuck. Tap Undo" :
                     _boardBlockedUntil ? "Blocked. Try another side" :
                     puzzle ? "Roll both toys onto mats" : "Chase the mouse", W / 2, 12);
    if (maze && !_boardCompleteAt) {
      _stage.setFont(&fonts::Font0);
      _stage.drawString(_mouseRunLength && runProgress < 1 ? "It scurried ahead!" : "Tap or hold in line with the cat", W / 2, 25);
    }
    if (puzzle && !_boardCompleteAt) {
      _stage.setFont(&fonts::Font0);
      char goal[35];
      snprintf(goal, sizeof(goal), "Mats %d/2   Undo %u", onMats, unsigned(_toyUndoCount));
      _stage.drawString(goal, W / 2, 27);
    }
  });
}

void Ui::drawGarden() const {
  auto& g = _stage;
  g.fillScreen(rgb(192, 224, 226));
  for (int y = 0; y < 72; y += 12) {
    const uint16_t sky = blend(rgb(156, 205, 231), rgb(232, 239, 203), y / 72.0f);
    g.fillRect(0, y, W, 12, sky);
  }
  const uint16_t cloud = rgb(241, 248, 224);
  g.fillEllipse(38, 39, 25, 6, cloud);
  g.fillEllipse(45, 34, 13, 9, cloud);
  g.fillEllipse(190, 48, 27, 6, cloud);
  g.fillEllipse(184, 44, 10, 8, cloud);
  g.fillEllipse(36, 95, 82, 38, rgb(117, 168, 130));
  g.fillEllipse(171, 98, 109, 43, rgb(128, 181, 135));
  g.fillEllipse(103, 108, 130, 27, rgb(156, 194, 124));
  for (int x = 3; x < W; x += 15) {
    const int base = 103 - (x * 11) % 10;
    const int height = 9 + (x * 7) % 17;
    g.fillTriangle(x - 7, base, x + 7, base, x, base - height, rgb(93, 151, 119));
    g.fillTriangle(x - 5, base - 5, x + 5, base - 5, x, base - height, rgb(106, 167, 128));
  }
  for (int y = 103; y < STAGE_H; y += 8) {
    const uint16_t grass = blend(rgb(178, 207, 126), rgb(142, 187, 111), (y - 103) / float(STAGE_H - 103));
    g.fillRect(0, y, W, 8, grass);
  }
  g.fillEllipse(127, 161, 102, 34, rgb(187, 214, 137));
  g.fillEllipse(126, 160, 90, 26, rgb(207, 224, 154));
  g.fillRect(0, STAGE_H - 5, W, 5, rgb(144, 181, 105));

  const uint16_t stem = rgb(92, 143, 88);
  for (int i = 0; i < 14; ++i) {
    const int x = 6 + (i * 41 + 11) % (W - 12);
    const int y = FLOOR_Y - 52 + (i * 13) % 58;
    g.drawLine(x, y, x - 3, y - 4, stem);
    g.drawLine(x, y, x + 2, y - 3, stem);
  }
  for (int x : {8, 20, 39, 196, 210, 228, 238}) {
    const int y = STAGE_H - 12 - (x % 9);
    const uint16_t petals = x % 2 ? rgb(241, 215, 222) : rgb(255, 247, 211);
    g.drawFastVLine(x, y, 7, stem);
    g.fillCircle(x - 2, y, 2, petals);
    g.fillCircle(x + 2, y, 2, petals);
    g.fillCircle(x, y - 2, 2, petals);
    g.fillCircle(x, y, 1, rgb(215, 164, 63));
  }
}

void Ui::drawBugHunt(uint32_t now) {
  const uint32_t elapsed = now - _huntStart;
  const int direction = _huntPounce.to < _huntPounce.from ? -1 : 1;
  PounceFrame frame{};
  if (_huntPounce.active()) {
    const float progress = min(1.0f, (now - _huntPounce.start) / float(_huntPounce.duration));
    frame = pounceFrame(progress);
    _huntCatX = _huntPounce.from + (_huntPounce.to - _huntPounce.from) * frame.travel;
    if (progress >= 1) {
      _huntPounce.duration = 0;
      ++_caught;
      _catchAt = now;
      Bug& bug = _bugs[_huntTarget];
      _catchX = bug.x;
      _catchY = bug.y;
      bug.live = false;
      _huntTarget = -1;
    }
  } else if (elapsed >= HUNT_MS + 1800) {
    finishHunt();
    return;
  }
  if (elapsed < HUNT_MS) spawnBugs(now);
  const bool finished = elapsed >= HUNT_MS && !_huntPounce.active();
  if (finished) rewardHunt();
  present(STAGE_Y, STAGE_H, [&] {
    drawGarden();
    CatPose cat;
    cat.scale = catScale(_pet.stage()) * 0.84f;
    colorCat(cat, _pet.coat(_pet.selected()), _pet.features(_pet.selected()));
    cat.look = direction * 3;
    const int jump = lroundf(frame.lift * 26);
    _stage.fillEllipse(lroundf(_huntCatX), FLOOR_Y, 18 - jump / 3, 4, rgb(116, 162, 86));
    if (elapsed < HUNT_MS || _huntPounce.active()) {
      for (int i = 0; i < 3; ++i) {
        const Bug& bug = _bugs[i];
        if (!bug.live) continue;
        const int crawlDirection = cosf((now - bug.born) * 0.0035f) < 0 ? -1 : 1;
        const int x = i == _huntTarget ? bug.x : bug.drawX(now);
        if (i == _huntTarget) _stage.drawEllipse(x, bug.y, 14, 10, pal::paper);
        _stage.fillEllipse(x, bug.y + (bug.bee ? 11 : 5), bug.bee ? 5 : 7, 2, rgb(140, 179, 111));
        drawHuntBug(_stage, x, bug.y, crawlDirection, bug.bee, bug.scale, now);
      }
    }
    drawCatPose(_stage, lroundf(_huntCatX), FLOOR_Y - jump, cat, 0, 0,
                frame.lift * 0.7f, direction, 0, frame.reach);
    if (_catchAt && now - _catchAt < 280) {
      const int radius = 3 + (now - _catchAt) / 21;
      for (int side : {-1, 1}) {
        _stage.drawLine(_catchX + side * radius, _catchY - radius, _catchX + side * (radius + 4), _catchY - radius - 4, pal::white);
      }
    }
    _stage.fillRoundRect(45, 4, W - 90, 36, 8, pal::paper);
    _stage.setFont(&fonts::Font2);
    _stage.setTextColor(pal::ink);
    _stage.setTextDatum(textdatum_t::middle_center);
    char status[32];
    if (finished) {
      snprintf(status, sizeof(status), "%u caught, +%u coins", unsigned(_caught), unsigned(Pet::gameCoins(_caught, true)));
      _stage.drawString("Round finished", W / 2, 13);
      _stage.drawString(status, W / 2, 30);
    } else {
      const uint32_t seconds = elapsed < HUNT_MS ? (HUNT_MS - elapsed + 999) / 1000 : 0;
      snprintf(status, sizeof(status), "%u caught   %lu s", unsigned(_caught), (unsigned long)seconds);
      _stage.drawString("Tap a bug to pounce", W / 2, 13);
      _stage.drawString(status, W / 2, 30);
    }
  });
}

// --------------------------------------------------------------------------
// Touch
// --------------------------------------------------------------------------

Ui::Hit Ui::hitTest(int x, int y) const {
  if (_mode == Mode::AppDownload) {
    return x >= 14 && x < W - 14 && y >= BACK_ROW_Y && y < BACK_ROW_Y + SETTINGS_ROW_H ? Hit::Back : Hit::None;
  }
  if (_mode == Mode::Options) {
    if (x < 14 || x >= W - 14) return Hit::None;
    if (y >= APP_ROW_Y && y < APP_ROW_Y + SETTINGS_ROW_H) return Hit::AppDownload;
    if (_pet.testMode() && y < CARE_ROW_Y) return Hit::None;
    if (y >= WIFI_ROW_Y && y < WIFI_ROW_Y + SETTINGS_ROW_H) return Hit::WiFi;
    if (y >= CALIBRATE_ROW_Y && y < CALIBRATE_ROW_Y + SETTINGS_ROW_H) return Hit::Calibrate;
    if (y >= BACKLIGHT_ROW_Y && y < BACKLIGHT_ROW_Y + SETTINGS_ROW_H) return Hit::Backlight;
    if (y >= CLOCK_FORMAT_ROW_Y && y < CLOCK_FORMAT_ROW_Y + SETTINGS_ROW_H) return Hit::ClockFormat;
    if (y >= CARE_ROW_Y && y < CARE_ROW_Y + SETTINGS_ROW_H) return Hit::Care;
#if CYBERCAT_TEST_BUILD
    if (y >= TEST_ROW_Y && y < TEST_ROW_Y + SETTINGS_ROW_H) return Hit::Test;
#endif
    if (y >= RESET_ROW_Y && y < RESET_ROW_Y + SETTINGS_ROW_H) return Hit::Reset;
    if (y >= SETTINGS_BACK_Y && y < SETTINGS_BACK_Y + SETTINGS_ROW_H) return Hit::Back;
    return Hit::None;
  }
  if (_mode == Mode::ConfirmReset) {
    if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
      if (x >= 14 && x < 112) return Hit::No;
      if (x >= 128 && x < 226) return Hit::Yes;
    }
    return Hit::None;
  }
  if (y < HEADER_H) return x >= OPTIONS_X ? Hit::Options : Hit::Header;
  if (y >= BTN_Y - 4) {
    for (int i = 0; i < 3; i++)
      if (x >= BTN_X[i] - 3 && x < BTN_X[i] + BTN_W + 3) return Hit(i);
    return Hit::None;
  }
  if (y >= STAGE_Y && y < STAGE_Y + STAGE_H) {
    if (y < STAGE_Y + HUD_H) {
      if (x >= SHOP_X) return Hit::Shop;
      if (x >= ITEMS_X) return Hit::Items;
      if (x >= ROOMS_W) return Hit::Stats;
      return Hit::Rooms;
    }
    const int row = y - STAGE_Y;
    if (abs(x - wallLightX()) <= 19 && abs(row - WALL_LIGHT_Y) <= 18) return Hit::Light;
    const int wx = windowX();
    if (x >= wx - 3 && x <= wx + WINDOW_W + 3 && row >= WINDOW_Y - 2 && row <= WINDOW_Y + 28) return Hit::Shade;
    const auto hitsName = [&](uint8_t cat) {
      const auto& tag = _nameTags[cat];
      return x >= tag.x && x < tag.x + tag.width && row >= tag.y - 2 && row < tag.y + NAME_TAG_H + 2;
    };
    if (hitsName(_pet.selected())) return Hit::Cat;
    if (_visiting && hitsName(_otherCat)) return Hit::OtherCat;
    if (_pet.decorPlaced(_roomCat, Decor::Post) && abs(x - decorX(Decor::Post)) < 16 &&
        y >= STAGE_Y + ROOM_FLOOR_Y - 43 && y < STAGE_Y + ROOM_FLOOR_Y - 8) return Hit::Post;
    const float activeDistance = fabsf(x - _catX);
    const float otherDistance = fabsf(x - _otherX);
    const int activeFloor = STAGE_Y + ROOM_FLOOR_Y - lroundf(_perchHeight);
    const int otherFloor = STAGE_Y + ROOM_FLOOR_Y - lroundf(_otherPerchHeight);
    const float activeScale = catScale(_pet.stage()) * (1 - 0.23f * _perchHeight / PERCH_HEIGHT);
    const uint8_t other = _otherCat;
    const float otherScale = catScale(_pet.stage(other)) * (1 - 0.25f * _otherPerchHeight / PERCH_HEIGHT);
    const bool activeHit = activeDistance < 56 * activeScale && y >= activeFloor - (98 - 48 * _settle) * activeScale && y <= activeFloor + 8;
    const bool guestHit = _visiting && ((otherDistance < 56 * otherScale && y >= otherFloor - (_pet.sleeping(other) ? 50 : 98) * otherScale &&
                                       y <= otherFloor + 8) || (otherDistance < 32 && y >= STAGE_Y + ROOM_FLOOR_Y));
    if (guestHit && (!activeHit || otherDistance < activeDistance)) return Hit::OtherCat;
    if (activeHit) return Hit::Cat;
    if (_pet.decorPlaced(_roomCat, Decor::Perch) && abs(x - perchX()) < 33 && y >= STAGE_Y + 35 &&
        y <= STAGE_Y + ROOM_FLOOR_Y - PERCH_HEIGHT + 7) return Hit::Perch;
  }
  return Hit::None;
}

int Ui::residentKitten(uint8_t room) const {
  for (uint8_t cat = 0; cat < _pet.count(); ++cat) {
    if (cat != room && _pet.homeRoom(cat) == room) return cat;
  }
  return -1;
}

void Ui::enterRoom(uint8_t cat, int guest) {
  _balls[_roomCat].playAt = 0;
  memset(_postRequested, 0, sizeof(_postRequested));
  _pet.select(cat);
  _familyRoom = guest < 0;
  _roomCat = _familyRoom ? _pet.homeRoom(cat) : cat;
  _shadePosition = _roomShade[_roomCat];
  if (_familyRoom) guest = cat == _roomCat ? residentKitten(_roomCat) : _roomCat;
  _visiting = guest >= 0;
  _otherCat = _visiting ? guest : cat;
  _nextScratchAt[cat] = millis() + 12000;
  if (_visiting) _nextScratchAt[_otherCat] = millis() + 18000;
  _social = Social::None;
  _nextSocialAt = millis() + random(8000, 13000);
  _catX = !_visiting ? CAT_X : cat == _roomCat ? 65 : 171;
  _otherX = cat == _roomCat ? 171 : 65;
  _otherWalkFrom = _otherWalkTo = _otherX;
  _perchHeight = _otherPerchHeight = 0;
  _perchGoal = _otherPerchGoal = false;
  laserPounce().duration = 0;
  _laserPounces[_otherCat].duration = 0;
  _laserHeld = false;
  _brushHeld = false;
  _wishDoneAt = 0;
  _walkBlend = 0;
  _walkStart = _catX;
  _walkTarget = lroundf(_catX);
  _settle = _pet.sleeping() ? 1 : 0;
  _wasAsleep = _pet.sleeping();
  _otherWasAsleep = _visiting && _pet.sleeping(_otherCat);
  _otherSettle = _otherWasAsleep ? 1 : 0;
  _sleepRoll = 0;
  _otherWalkAt = _otherSleepStarted = _sleepStarted = _lastWalk = millis();
  if (!_familyRoom) {
    if (_visitTarget[cat] == guest) fulfillWish(Wish::Visit);
    if (_wishes[guest] == Wish::Visit && _visitTarget[guest] == cat) {
      _wishes[guest] = Wish::None;
      _wishAt[guest] = millis();
      _pet.fulfillWish(guest);
    }
  }
}

void Ui::selectCompanion() {
  const uint32_t now = millis();
  _wishDoneAt = 0;
  std::swap(_catX, _otherX);
  std::swap(_perchHeight, _otherPerchHeight);
  std::swap(_perchGoal, _otherPerchGoal);
  std::swap(_settle, _otherSettle);
  std::swap(_sleepStarted, _otherSleepStarted);
  std::swap(_wasAsleep, _otherWasAsleep);
  std::swap(_socialFrom, _socialOtherFrom);
  _socialDirection = -_socialDirection;
  const int nextWalk = lroundf(_otherWalkTo);
  const float nextBlend = _otherWalkFrom == _otherWalkTo ? 0 : sinf(min(1.0f, (now - _otherWalkAt) / 1450.0f) * PI);
  _otherWalkFrom = _otherX;
  _otherWalkTo = _otherPerchGoal ? perchX() : _walkTarget;
  const uint8_t previous = _pet.selected();
  _pet.select(_otherCat);
  _otherCat = previous;
  _walkStart = _catX;
  _walkTarget = _perchGoal ? perchX() : nextWalk;
  _walkBlend = nextBlend;
  _sleepRoll = sleepingRoll(now - _sleepStarted);
  _otherWalkAt = _lastWalk = now;
}

void Ui::aimLaser(int x, int y) {
  const uint32_t now = millis();
  _laserX = constrain(x, 4, W - 5);
  _laserY = constrain(y - STAGE_Y, HUD_H + 4, STAGE_H - 5);
  if (!_laserHeld) {
    _laserHeld = true;
    _laserPlayCredited = false;
    _laserHeldAt = _laserSampleAt = now;
    _laserSampleX = _laserX;
    _laserSampleY = _laserY;
    _laserSpeed = _laserAgitation = 0;
    _laserMotionDirection = 0;
    _laserMood = LaserMood::Watch;
  }
}

void Ui::updateLaser(uint32_t now, bool asleep) {
  if (asleep || sulking() || needsBreak(_pet.selected(), now) ||
      _laserMood == LaserMood::Ignore || _laserMood == LaserMood::Annoyed) return;
  const uint32_t sampleMs = now - _laserSampleAt;
  if (sampleMs >= 65) {
    const int dx = _laserX - _laserSampleX, dy = _laserY - _laserSampleY;
    const float speed = hypotf(dx, dy) * 1000 / sampleMs;
    _laserSpeed += (speed - _laserSpeed) * 0.45f;
    const int direction = abs(dx) >= 8 ? (dx > 0 ? 1 : -1) : 0;
    const bool feint = direction != 0 && _laserMotionDirection == -direction && speed > 125;
    if (direction != 0) _laserMotionDirection = direction;
    // Only teasing close to the cat bothers it; far away it just ignores the toy.
    const bool close = fabsf(_laserX - _catX) < TOY_BOTHER_DISTANCE;
    if (close && (speed > 235 || feint)) _laserAgitation += (feint ? 1.7f : 1.0f) * (_tool == Tool::Feather ? 0.52f : 1.0f);
    else _laserAgitation = max(0.0f, _laserAgitation - 0.35f);
    _laserSampleX = _laserX;
    _laserSampleY = _laserY;
    _laserSampleAt = now;
  }
  if (_laserAgitation >= 12.0f) {
    _laserMood = LaserMood::Annoyed;
    startBreak(_laserX, now);
    return;
  }
  if (_laserMood == LaserMood::Watch && now - _laserHeldAt >= 360) {
    const int interest = (_laserSpeed < 145 ? 49 : 18) + _pet.affection() / 3 + (_tool == Tool::Feather ? 13 : 0);
    _laserMood = random(100) < interest ? LaserMood::Stalk : LaserMood::Ignore;
  }
  if (_laserMood != LaserMood::Stalk) return;
  if (!_laserPlayCredited && now - _laserHeldAt >= 2000) {
    _laserPlayCredited = true;
    _pet.toyPlay();
    fulfillWish(Wish::Play);
    fulfillWish(_tool == Tool::Feather ? Wish::Feather : Wish::Laser);
  }
  if (laserPounce().active() || _settle > 0) return;

  if (_pet.decorPlaced(_roomCat, Decor::Perch) && !_otherPerchGoal && _otherPerchHeight < 5 &&
      abs(_laserX - perchX()) <= 29 && _laserY <= ROOM_FLOOR_Y - PERCH_HEIGHT + 6 && _laserSpeed < 125) {
    goToPerch();
    return;
  }
  const int dot = constrain(_laserX, 55, W - 55);
  const float distance = fabsf(dot - _catX);
  const int direction = dot < _catX ? -1 : 1;
  const int target = distance <= 21 ? lroundf(_catX) : constrain(dot - 15 * direction, 55, W - 55);
  if (_perchGoal || abs(target - _walkTarget) >= 8) {
    _perchGoal = false;
    _walkStart = _catX;
    _walkTarget = target;
  }
  if (distance > 26 || _laserSpeed > 150) {
    _laserNearAt = 0;
    return;
  }
  if (!_laserNearAt) _laserNearAt = now;
  if (now - _laserNearAt < 340 || (_laserLandedAt && now - _laserLandedAt < 1150)) return;
  _laserNearAt = now;
  _laserLandedAt = now;
  const int height = ROOM_FLOOR_Y - lroundf(_perchHeight) - _laserY;
  const bool highDot = height >= 56;
  const int leapChance = (highDot ? 57 : 45) + (_tool == Tool::Feather ? 15 : 0);
  if (random(100) >= leapChance) return;
  const float landing = highDot ? _catX + direction * min(12.0f, distance) : float(dot);
  laserPounce() = {_catX, landing, now, POUNCE_MS + (highDot ? 80u : 0u)};
  laserPounce().lift = highDot ? constrain((height - 32) * 0.75f, 22.0f, 45.0f) : 17.0f;
  laserPounce().reachesUp = highDot;
}

void Ui::releaseLaser() {
  if (!_laserHeld) return;
  _laserHeld = false;
  _laserNearAt = 0;
  if (_laserMood == LaserMood::Stalk && !_perchGoal && !laserPounce().active()) {
    _walkStart = _catX;
    _walkTarget = lroundf(_catX);
    _lastWalk = millis();
  }
}

void Ui::goToPost() {
  const uint32_t now = millis();
  if (_pet.sleeping() || needsBreak(_pet.selected(), now)) return;
  stopSocial(now);
  _perchGoal = false;
  _walkStart = _catX;
  const int x = decorX(Decor::Post);
  _walkTarget = x + (x < W / 2 ? POST_STANDOFF : -POST_STANDOFF);
  _lastWalk = now;
  _postRequested[_pet.selected()] = true;
  _nextScratchAt[_pet.selected()] = now + random(25000, 42000);
}

void Ui::goToPerch() {
  if (_pet.sleeping() || _otherPerchGoal || _otherPerchHeight >= 5 || (_perchGoal && _walkTarget == perchX())) return;
  _perchGoal = true;
  _walkStart = _catX;
  _walkTarget = perchX();
  _laserNearAt = 0;
}

bool Ui::sulking() const { return phoneAgitated() || _grudgeUntil; }

void Ui::easeGrudge(uint32_t ms, uint32_t now) {
  if (_grudgeUntil) _grudgeUntil = int32_t(_grudgeUntil - now) > int32_t(ms) ? _grudgeUntil - ms : now;
}

void Ui::holdGrudge(uint32_t ms, uint32_t now) {
  ms = min(ms, GRUDGE_MAX_MS);
  if (!ms) return;
  const uint32_t until = now + ms;
  if (!_grudgeUntil || int32_t(until - _grudgeUntil) > 0) _grudgeUntil = until;
}

bool Ui::needsBreak(uint8_t cat, uint32_t now) const {
  const uint32_t until = _interactions[cat].breakUntil;
  return until && int32_t(until - now) > 0;
}

void Ui::startBreak(int x, uint32_t now) {
  const uint8_t cat = _pet.selected();
  if (needsBreak(cat, now)) return;
  _interactions[cat].breakUntil = now + 12000;
  _interactions[cat].load = 0;
  _interactions[cat].lastAt = now;
  _pet.annoy();
  releaseLaser();
  _brushHeld = false;
  _perchGoal = false;
  stopSocial(now);
  RoomBall& ball = _balls[_roomCat];
  if (ball.playAt && ball.player == cat) ball.playAt = 0;
  animation().kind = Reaction::None;
  const int direction = x <= _catX ? 1 : -1;
  float target = constrain(_catX + direction * 36, 32.0f, float(W - 32));
  if (fabsf(target - _catX) < 18) target = constrain(_catX - direction * 34, 32.0f, float(W - 32));
  laserPounce() = {_catX, target, now, 460};
  laserPounce().lift = 14;
}

bool Ui::allowInteraction(int x, bool toy) {
  const uint32_t now = millis();
  if (sulking()) return false;  // a sulking cat turns away from pets and toys
  const uint8_t cat = _pet.selected();
  Interaction& state = _interactions[cat];
  if (needsBreak(cat, now)) {
    if (toy) return false;  // ignores toys until the break ends
    if (now - state.lastAt >= 1500) {
      state.lastAt = now;
      state.breakUntil = now + 12000;
      state.angryUntil = now + 2600;
      _pet.annoy(4);
    }
    return false;
  }
  if (_pet.sleeping()) return true;
  const uint32_t elapsed = now - state.lastAt;
  if (state.load && elapsed < 600) return true;
  state.load = max(0, int(state.load) - int(elapsed / 1900)) + 1;
  state.lastAt = now;
  const int calm = toy ? 28 : 6, limit = toy ? 40 : 9;
  if (state.load < calm || (state.load < limit && random(4) != 0)) return true;
  startBreak(x, now);
  return false;
}

void Ui::petCat() {
  // A center tap should still leave room to jump sideways.
  if (!allowInteraction(_catX < W / 2 ? 0 : W)) return;
  react(_pet.pet());
  if (!_pet.sleeping()) fulfillWish(Wish::Pet);
}

void Ui::useTool(int x, int y, bool first) {
  switch (_tool) {
    case Tool::Hands: break;
    case Tool::Laser:
    case Tool::Feather:
      // Steering the toy around the room is play; only jabbing it at the cat wears its patience.
      if (abs(x - lroundf(_catX)) < TOY_BOTHER_DISTANCE ? allowInteraction(x, true) : !needsBreak(_pet.selected(), millis()))
        aimLaser(x, y);
      break;
    case Tool::Brush: {
      if (needsBreak(_pet.selected(), millis())) {
        if (hitTest(x, y) == Hit::Cat) allowInteraction(x);
        break;
      }
      _brushX = x;
      _brushY = y - STAGE_Y;
      if (!_brushHeld || first || hitTest(x, y) != Hit::Cat) {
        _brushStrokeX = x;
        _brushStrokeY = y;
      }
      _brushHeld = true;
      if (hitTest(x, y) == Hit::Cat && abs(x - _brushStrokeX) + abs(y - _brushStrokeY) >= 12) {
        _brushStrokeX = x;
        _brushStrokeY = y;
        if (!allowInteraction(x)) break;
        const Reaction result = _pet.brush();
        if (result == Reaction::Purr) fulfillWish(Wish::Brush);
        if (result != Reaction::None) react(result);
      }
      break;
    }
    case Tool::Ball: {
      if (!first || !allowInteraction(x)) break;
      RoomBall& ball = _balls[_roomCat];
      ball.invitationAt = millis();
      ball.invitedCat = _pet.selected();
      const float target = constrain(float(x), 18.0f, float(W - 18));
      if (!ball.placed) {
        ball.placed = true;
        ball.x = target;
        break;
      }
      ball.playAt = 0;
      const float distance = target - ball.x;
      ball.speed = fabsf(distance) < 7 ? (_catX < ball.x ? 54 : -54) : constrain(distance * 2, -125.0f, 125.0f);
      break;
    }
  }
}

void Ui::pressMenu(int x, int y) {
#if CYBERCAT_TEST_BUILD
  if (_mode == Mode::Test) {
    pressTest(x, y);
    return;
  }
#endif
  if (_mode == Mode::Backlight) {
    if (x < 14 || x >= W - 14) return;
    if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
      Preferences prefs;
      if (prefs.begin("backlight", false) && prefs.putBytes("settings", &_backlight, sizeof(_backlight)) == sizeof(_backlight)) {
        _backlightPreview = -1;
        _mode = Mode::Options;
        drawOptions();
      } else drawBacklight(false, true);
      return;
    }
    if (y < LIGHT_CONTROL_Y || (y - LIGHT_CONTROL_Y) % LIGHT_CONTROL_GAP >= LIGHT_CONTROL_H) return;
    const int control = (y - LIGHT_CONTROL_Y) / LIGHT_CONTROL_GAP;
    const int direction = x < 14 + LIGHT_BUTTON_W ? -1 : x >= W - 14 - LIGHT_BUTTON_W ? 1 : 0;
    if (control == 4) {
      _backlight.enabled = !_backlight.enabled;
      _backlightPreview = -1;
    } else if (control < 2) {
      auto& percent = control ? _backlight.night : _backlight.day;
      percent = constrain(int(percent) + direction * 5, 5, 100);
      _backlightPreview = control;
    } else if (control < 4 && direction) {
      auto& slot = control == 2 ? _backlight.start : _backlight.end;
      slot = (slot + direction + 48) % 48;
      _backlightPreview = -1;
    } else return;
    drawBacklight();
    return;
  }

  if (_mode == Mode::Care || _mode == Mode::Paint) {
    if (x >= 14 && x < W - 14 && y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
      if (_mode == Mode::Care) {
        _mode = Mode::Options;
        drawOptions();
      } else {
        _mode = Mode::Shop;
        drawShop();
      }
    } else if (_mode == Mode::Care && x >= 10 && x < 227) {
      const uint8_t level = (x - 10) / 44;
      if (y >= 87 && y < 123) _pet.setCare(level, _pet.careGain());
      else if (y >= 169 && y < 205) _pet.setCare(_pet.careDrain(), level);
      drawCare();
    } else if (_mode == Mode::Paint && x >= 14 && x < 226 && y >= 65 && y < 215 && (y - 65) % 53 < 44) {
      const int color = 2 * ((y - 65) / 53) + (x >= 126);
      drawPaint(_pet.setRoomColor(_roomCat, color) ? nullptr : "Could not save color");
    }
    return;
  }
  if (_mode == Mode::Stats) {
    if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
      if (x >= 14 && x < 112) {
        _mode = Mode::Play;
        redrawAll();
      } else if (x >= 128 && x < 226) {
        _mode = Mode::Clinic;
        drawClinic();
      }
    }
    return;
  }
  if (_mode == Mode::Items) {
    if (x < 14 || x >= W - 14) return;
    if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
      _mode = Mode::Play;
      redrawAll();
      return;
    }
    if (y < ITEM_ROW_Y) return;
    const size_t row = (y - ITEM_ROW_Y) / ITEM_ROW_GAP;
    if (row >= sizeof(TOOL_NAMES) / sizeof(*TOOL_NAMES) || (y - ITEM_ROW_Y) % ITEM_ROW_GAP >= ITEM_ROW_H) return;
    if (row == static_cast<size_t>(Tool::Ball) && x >= 135 && _balls[_roomCat].placed) {
      _balls[_roomCat] = RoomBall{};
      if (_tool == Tool::Ball) _tool = Tool::Hands;
      if (_walkTarget != perchX() || !_perchGoal) {
        _walkStart = _catX;
        _walkTarget = lroundf(_catX);
      }
      _mode = Mode::Play;
      redrawAll();
      return;
    }
    if ((row == 2 && !_pet.owns(Purchase::Laser)) || (row == 3 && !_pet.owns(Purchase::Feather)) ||
        (row == 4 && !_pet.owns(Purchase::Ball))) {
      _mode = Mode::Shop;
      _shopTab = ShopTab::Toys;
      drawShop();
      return;
    }
    _tool = static_cast<Tool>(row);
    _mode = Mode::Play;
    redrawAll();
    return;
  }
  if (_mode == Mode::Rehome || _mode == Mode::ConfirmRehome) {
    if (x < 14 || x >= W - 14) return;
    if (_mode == Mode::ConfirmRehome) {
      if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
        if (x < 112) {
          _mode = Mode::Rehome;
          drawRehome();
        } else if (x >= 128) finishRehome(_rehomeCat);
      }
    } else if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
      _mode = Mode::Shelter;
      drawShelter();
    } else if (y >= ROOM_NAV_Y && y < ROOM_NAV_Y + ROOM_NAV_H) {
      if (x < 86 && _rehomePage > 0) --_rehomePage;
      if (x >= 154 && rehomeEntry((_rehomePage + 1) * ROOMS_PER_PAGE) >= 0) ++_rehomePage;
      drawRehome();
    } else if (y >= ITEM_ROW_Y && (y - ITEM_ROW_Y) % ITEM_ROW_GAP < ITEM_ROW_H) {
      const int row = (y - ITEM_ROW_Y) / ITEM_ROW_GAP;
      const int cat = row < ROOMS_PER_PAGE ? rehomeEntry(_rehomePage * ROOMS_PER_PAGE + row) : -1;
      if (cat >= 0) {
        _rehomeCat = cat;
        _mode = Mode::ConfirmRehome;
        drawRehomeConfirm();
      }
    }
    return;
  }
  if (_mode == Mode::Shelter) {
    if (x < BTN_X[0] || x >= BTN_X[2] + BTN_W) return;
    if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
      if (x < BTN_X[0] + BTN_W) {
        _mode = Mode::Shop;
        drawShop();
      } else if (x >= BTN_X[1] && x < BTN_X[1] + BTN_W) {
        _rehomePage = 0;
        _mode = Mode::Rehome;
        drawRehome();
      } else if (x >= BTN_X[2]) {
        if (_pet.shelterDay() != _shelterDay) {
          _shelterDay = _pet.shelterDay();
          _shelterSelection = -1;
          drawShelter("New listings arrived");
        } else if (_shelterSelection >= 0 && _pet.adopt(_shelterDay, _shelterSelection)) {
          enterRoom(_pet.selected());
          _mode = Mode::Play;
          redrawAll();
        } else if (_shelterSelection < 0 || !_pet.roomReady() || _pet.count() >= Pet::MAX_CATS) drawShelter();
        else drawShelter(_pet.coins() < Pet::price(Purchase::Adopt) ? "Save more coins to adopt" : "Could not save adoption");
      }
    } else if (y >= SHOP_ROW_Y && (y - SHOP_ROW_Y) % SHOP_ROW_GAP < OPTION_ROW_H) {
      const int row = (y - SHOP_ROW_Y) / SHOP_ROW_GAP;
      if (row < Pet::SHELTER_COUNT && _pet.shelterAvailable(_shelterDay, row)) {
        _shelterSelection = row;
        drawShelter();
      }
    }
    return;
  }
  if (_mode == Mode::Profile) {
    if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
      if (x >= 14 && x < 112) {
        _mode = Mode::Name;
        drawName();
      } else if (x >= 128 && x < 226) {
        if (_pet.createCat(_nameDraft, _draftCoat, _draftGender, _draftFeatures)) {
          _creatingCat = false;
          enterRoom(_pet.selected());
          _mode = Mode::Play;
          redrawAll();
        } else drawProfile(false, "Could not save cat");
      }
      return;
    }
    const int direction = x >= 14 && x < 56 ? -1 : x >= 184 && x < 226 ? 1 : 0;
    const int offset = y - HEADER_H - PROFILE_Y;
    if (!direction || offset < 0 || offset >= 5 * PROFILE_GAP || offset % PROFILE_GAP >= PROFILE_ROW_H) return;
    const auto cycle = [direction](int value, int count) { return (value + direction + count) % count; };
    switch (offset / PROFILE_GAP) {
      case 0: _draftCoat = static_cast<Coat>(cycle(static_cast<int>(_draftCoat), static_cast<int>(Coat::Count))); break;
      case 1: _draftFeatures.body = static_cast<BodyType>(cycle(static_cast<int>(_draftFeatures.body), static_cast<int>(BodyType::Count))); break;
      case 2: _draftFeatures.ears = static_cast<EarType>(cycle(static_cast<int>(_draftFeatures.ears), static_cast<int>(EarType::Count))); break;
      case 3: _draftFeatures.belly = static_cast<BellyType>(cycle(static_cast<int>(_draftFeatures.belly), static_cast<int>(BellyType::Count))); break;
      case 4: _draftGender = _draftGender == Gender::Female ? Gender::Male : Gender::Female; break;
    }
    drawProfile();
    return;
  }
  if (_mode == Mode::Clinic) {
    if (x < 14 || x >= W - 14) return;
    const bool back = y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H;
    const bool vet = y >= 165 && y < 165 + OPTION_ROW_H;
    const bool medicine = y >= 105 && y < 105 + OPTION_ROW_H;
    if (back || ((vet || medicine) && _pet.treat(vet))) {
      _mode = Mode::Stats;
      drawCatStats();
    } else if (vet || medicine) {
      drawClinic(!_pet.sick(_pet.selected()) ? "Treatment is for illness" :
                 !vet && _pet.needsVet(_pet.selected()) ? "Needs a vet visit" : "Need coins or save unavailable");
    }
    return;
  }
  if (_mode == Mode::Games || _mode == Mode::Rooms || _mode == Mode::Invite || _mode == Mode::InviteGuest) {
    if (x < 14 || x >= W - 14) return;
    if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
      if (_mode == Mode::Invite || _mode == Mode::InviteGuest) {
        _roomsPage = 0;
        _mode = _mode == Mode::InviteGuest ? Mode::Invite : Mode::Rooms;
        drawRooms();
      } else {
        _mode = Mode::Play;
        redrawAll();
      }
      return;
    }
    if (_mode == Mode::Games) {
      if (y < GAME_ROW_Y || (y - GAME_ROW_Y) % GAME_ROW_GAP >= GAME_ROW_H) return;
      const int row = (y - GAME_ROW_Y) / GAME_ROW_GAP;
      constexpr Mode games[] = {Mode::BugHunt, Mode::FishCatch, Mode::Maze, Mode::ToyPuzzle, Mode::YarnRally, Mode::TreatTeam};
      if (row < GAME_COUNT && (row < 4 || _pet.hasCompanion())) {
        if (sulking()) drawGames(true);  // won't play while sulking
        else startGame(games[row], millis());
      }
      return;
    }
    int8_t entries[Pet::MAX_CATS + 2];
    const int size = roomEntries(entries);
    if (y >= ROOM_NAV_Y && y < ROOM_NAV_Y + ROOM_NAV_H) {
      if (x < 86 && _roomsPage > 0) --_roomsPage;
      else if (x >= 154 && (_roomsPage + 1) * ROOMS_PER_PAGE < size) ++_roomsPage;
      drawRooms();
      return;
    }
    if (y < ITEM_ROW_Y || (y - ITEM_ROW_Y) % ITEM_ROW_GAP >= ITEM_ROW_H) return;
    const int row = (y - ITEM_ROW_Y) / ITEM_ROW_GAP;
    const int index = _roomsPage * ROOMS_PER_PAGE + row;
    if (row >= ROOMS_PER_PAGE || index >= size) {
      drawRooms();
      return;
    }
    const int entry = entries[index];
    if (_mode == Mode::Invite) {
      _hostDraft = entry;
      _roomsPage = 0;
      _mode = Mode::InviteGuest;
      drawRooms();
    } else if (_mode == Mode::InviteGuest) {
      enterRoom(_hostDraft, entry);
      _mode = Mode::Play;
      redrawAll();
    } else if (entry >= 0) {
      enterRoom(entry);
      _mode = Mode::Play;
      redrawAll();
    } else if (entry == SPARE_ENTRY) {
      _shopTab = ShopTab::Services;
      if (_pet.roomReady()) {
        _mode = Mode::Shelter;
        _shelterDay = _pet.shelterDay();
        _shelterSelection = -1;
        drawShelter();
      } else {
        _mode = Mode::Shop;
        drawShop("Buy a spare room before adopting");
      }
    } else if (entry == INVITE_ENTRY) {
      if (!_familyRoom) {
        enterRoom(_roomCat);
        _mode = Mode::Play;
        redrawAll();
      } else {
        _roomsPage = 0;
        _mode = Mode::Invite;
        drawRooms();
      }
    }
    return;
  }
  if (_mode == Mode::Shop) {
    if (y >= 39 && y < 63) {
      for (int i = 0; i < 4; ++i) {
        if (x >= SHOP_TABS[i] && x < SHOP_TABS[i + 1] - 3) {
          _shopTab = static_cast<ShopTab>(i);
          _furniturePage = 0;
          drawShop();
          break;
        }
      }
      return;
    }
    if (x < 14 || x >= W - 14) return;
    if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
      if (_shopTab == ShopTab::Furniture && x >= 128) {
        _furniturePage = (_furniturePage + 1) % FURNITURE_PAGES;
        drawShop();
      } else {
        _mode = Mode::Play;
        redrawAll();
      }
      return;
    }
    const int rowGap = _shopTab == ShopTab::Clothes ? CLOTHES_ROW_GAP : STORE_ROW_GAP;
    const int rowHeight = _shopTab == ShopTab::Clothes ? CLOTHES_ROW_H : STORE_ROW_H;
    if (y < STORE_ROW_Y || (y - STORE_ROW_Y) % rowGap >= rowHeight) return;
    const int slot = (y - STORE_ROW_Y) / rowGap;
    if (_shopTab == ShopTab::Furniture && slot >= FURNITURE_ROWS) return;
    const int row = slot + (_shopTab == ShopTab::Furniture ? _furniturePage * FURNITURE_ROWS : 0);
    if (_shopTab == ShopTab::Services && row == 0) {
      if (_pet.coins() >= Pet::RENAME_PRICE) openName(Mode::Shop);
      else drawShop("Save more coins to rename");
    } else if (_shopTab == ShopTab::Furniture && row == PAINT_ENTRY) {
      _mode = Mode::Paint;
      drawPaint();
    } else if (_shopTab == ShopTab::Furniture && row < static_cast<int>(Decor::Count)) {
      _placingDecor = static_cast<Decor>(row);
      _decorPreviewX = _pet.decorPosition(_roomCat, _placingDecor);
      _mode = Mode::PlaceDecor;
      drawPlacement();
    } else if (_shopTab == ShopTab::Clothes && row < static_cast<int>(Outfit::Count)) {
      const Outfit outfit = static_cast<Outfit>(row);
      const bool equipped = _pet.setOutfit(outfit);
      if (equipped) {
        fulfillWish(outfitWish(outfit));
        if (outfit != Outfit::None) fulfillWish(Wish::Clothes);
      }
      drawShop(equipped ? nullptr : "Need coins or save unavailable");
    } else if (_shopTab == ShopTab::Toys && row < 3) {
      const Purchase item = TOY_PURCHASES[row];
      if (!_pet.owns(item)) drawShop(_pet.buy(item) ? "Available in Items" : "Need coins or save unavailable");
    } else if (_shopTab == ShopTab::Services && row == 1) {
      _shelterDay = _pet.shelterDay();
      _shelterSelection = -1;
      _mode = Mode::Shelter;
      drawShelter();
    } else if (_shopTab == ShopTab::Services && row == 2 && !_pet.roomReady()) {
      if (_pet.count() >= Pet::MAX_CATS) drawShop("House full");
      else drawShop(_pet.buyRoom() ? "Room ready for adoption" : "Need coins or save unavailable");
    }
    return;
  }

  if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
    if (x >= 128 && x < 226) {
      if (!_nameDraft[0]) {
        drawNameEntry("Type name");
        return;
      }
      if (_creatingCat) {
        _mode = Mode::Profile;
        drawProfile(true);
        return;
      }
      if (!_pet.rename(_nameDraft)) {
        drawNameEntry("Name unavailable");
        return;
      }
    } else if (x < 14 || x >= 112 || _creatingCat) return;
    _creatingCat = false;
    _mode = _nameReturn;
    if (_mode == Mode::Options) drawOptions();
    else if (_mode == Mode::Shop) drawShop();
    else redrawAll();
    return;
  }
  if (x < 6 || x >= 6 + 6 * KEY_W || y < KEY_TOP || y >= KEY_TOP + 5 * KEY_H) return;
  const size_t key = (y - KEY_TOP) / KEY_H * 6 + (x - 6) / KEY_W;
  if (key >= sizeof(KEYS) - 1) return;
  const size_t len = strlen(_nameDraft);
  if (KEYS[key] == '<') {
    if (len) _nameDraft[len - 1] = '\0';
  } else if (len < sizeof(_nameDraft) - 1 && (len || KEYS[key] != ' ')) {
    _nameDraft[len] = KEYS[key];
    _nameDraft[len + 1] = '\0';
  }
  drawNameEntry();
}

void Ui::handleTouch() {
  int32_t x, y;
  const bool down = _lcd.getTouch(&x, &y);
  const uint32_t now = millis();

  if (down && !_touching) {  // finger down
    _touching = true;
    _toyHoldStopped = false;
    if (_idleClockAt) {
      if (!_idleClockExitAt) {
        _idleClockExitFrom = min(1.0f, (now - _idleClockAt) / float(CLOCK_GLIDE_MS));
        _idleClockExitAt = now;
      }
      _lastTouch = now;
      _downHit = Hit::None;
      _swallow = true;
      return;
    }
    // A dimmed screen only wakes up on the first touch
    const Hit target = _mode == Mode::Play ? hitTest(x, y) : Hit::None;
    const bool roomControl = target == Hit::Light || target == Hit::Shade;
    const bool aiming = _mode == Mode::Play && _tool != Tool::Hands && y >= STAGE_Y + HUD_H && y < STAGE_Y + STAGE_H &&
                        target != Hit::OtherCat && target != Hit::Post && !roomControl;
    _swallow = !aiming && !roomControl && _brightness < _activeBrightness && now - _lastTouch > 10000;
    _lastTouch = now;
    if (_mode == Mode::PlaceDecor) {
      _downHit = Hit::None;
      pressPlacement(x, y);
      return;
    }
    if (
#if CYBERCAT_TEST_BUILD
        _mode == Mode::Test ||
#endif
        _mode == Mode::Backlight || _mode == Mode::Care || _mode == Mode::Paint || _mode == Mode::Stats || _mode == Mode::Name || _mode == Mode::Shop || _mode == Mode::Rooms || _mode == Mode::Items ||
        _mode == Mode::Invite || _mode == Mode::Games || _mode == Mode::InviteGuest ||
        _mode == Mode::Profile || _mode == Mode::Clinic || _mode == Mode::Shelter ||
        _mode == Mode::Rehome || _mode == Mode::ConfirmRehome) {
      _downHit = Hit::None;
      pressMenu(x, y);
      return;
    }
    if (_mode == Mode::Play && y >= HEADER_H && y < STAGE_Y) {
      if (_percentMeter >= 0) _shownPct[_percentMeter] = -1;
      _percentMeter = constrain(x / 48, 0, 4);
      _shownPct[_percentMeter] = -1;
      _percentUntil = now + 3000;
      _downHit = Hit::None;
      drawStats(false);
      return;
    }
    if (aiming) {
      _downHit = Hit::None;
      useTool(x, y, true);
      return;
    }
    if (_mode == Mode::YarnRally || _mode == Mode::TreatTeam) {
      if (_mode == Mode::YarnRally) pressYarnRally(x, y, now);
      else pressTreatTeam(x, y, now);
      return;
    }
    if (_mode == Mode::Maze || _mode == Mode::ToyPuzzle) {
      if (y >= BACK_ROW_Y && y < BACK_ROW_Y + OPTION_ROW_H) {
        if (now - _boardOpenedAt < 350) return;
        const bool puzzle = _mode == Mode::ToyPuzzle;
        const bool first = x >= BTN_X[0] && x < BTN_X[0] + BTN_W;
        const bool second = x >= BTN_X[1] && x < BTN_X[1] + BTN_W;
        const bool third = x >= BTN_X[2] && x < BTN_X[2] + BTN_W;
        if (third) {
          _mode = Mode::Play;
          redrawAll();
        } else if (_boardCompleteAt) {
          return;
        } else if (!puzzle && second) {
          startGame(Mode::Maze, now);
        } else if ((!puzzle && first) || (puzzle && second)) {
          startBoardGame(now);
        } else if (puzzle && first && _toyUndoCount) {
          const ToyMove move = _toyUndo[--_toyUndoCount];
          if (move.pushed) {
            const int destination = 2 * _boardCat - move.cat;
            char& ball = _board[destination / BOARD_W][destination % BOARD_W];
            char& previous = _board[_boardCat / BOARD_W][_boardCat % BOARD_W];
            previous = previous == '.' ? '*' : 'B';
            ball = ball == '*' ? '.' : ' ';
          }
          _boardCat = _boardFrom = move.cat;
          _toyRollingTo = -1;
          _queuedTile = -1;
          _boardBlockedUntil = 0;
          _boardMoveAt = now - BOARD_STEP_MS;
          drawBoardGame(now);
        }
      } else moveBoardCat(x, y - STAGE_Y, now);
      return;
    }
    if (_mode == Mode::FishCatch) {
      if (y >= BTN_Y && x >= BTN_X[1] && x < BTN_X[1] + BTN_W) finishFishCatch();
      else if (y >= STAGE_Y && y < STAGE_Y + STAGE_H) _fishTarget = constrain(x, 20, W - 20);
      return;
    }
    if (_mode == Mode::BugHunt) {
      if (y >= BTN_Y && x >= BTN_X[1] && x < BTN_X[1] + BTN_W) {
        finishHunt();
      } else targetBug(x, y - STAGE_Y, now);
      return;
    }
    _downHit = _swallow ? Hit::None : _mode == Mode::Play ? target : hitTest(x, y);
    if (_downHit != Hit::None && _downHit != Hit::Header) onPress(_downHit);
  } else if (down) {  // still holding
    _lastTouch = now;
    if ((_mode == Mode::Maze || _mode == Mode::ToyPuzzle) && now - _boardMoveAt >= boardStepMs()) {
      moveBoardCat(x, y - STAGE_Y, now);
    }
    if (_mode == Mode::FishCatch && y >= STAGE_Y && y < STAGE_Y + STAGE_H) _fishTarget = constrain(x, 20, W - 20);
    if (_mode == Mode::PlaceDecor && y >= STAGE_Y && y < STAGE_Y + STAGE_H) movePlacement(x);
    if (!_swallow && _mode == Mode::Play && _tool != Tool::Hands && _downHit == Hit::None && y >= STAGE_Y + HUD_H && y < STAGE_Y + STAGE_H) useTool(x, y, false);
    if (_downHit == Hit::Cat && hitTest(x, y) == Hit::Cat) petCat();
  } else if (_touching) {  // finger up
    _touching = false;
    if (_brushHeld) {
      _brushHeld = false;
      if (_mode == Mode::Play) renderStage();
    }
    if (_laserHeld) {
      releaseLaser();
      if (_mode == Mode::Play) renderStage();
    }

  }
}

void Ui::onPress(Hit hit) {
  switch (hit) {
    case Hit::Shop:
      _mode = Mode::Shop;
      drawShop();
      break;
    case Hit::Stats:
      _mode = Mode::Stats;
      drawCatStats();
      break;
    case Hit::Rooms:
      _roomsPage = 0;
      _mode = Mode::Rooms;
      drawRooms();
      break;
    case Hit::Items:
      _mode = Mode::Items;
      drawItems();
      break;
    case Hit::Light:
    case Hit::Shade: {
      if (hit == Hit::Light) _roomLight[_roomCat] = !_roomLight[_roomCat];
      else _roomShade[_roomCat] = !_roomShade[_roomCat];
      const float darkness = roomDarkness(daylightDarkness(_pet.sleeping()), _roomShade[_roomCat]);
      if (darkness <= BRIGHT_WISH_MAX) fulfillWish(Wish::Bright);
      if (darkness >= DARK_WISH_MIN) fulfillWish(Wish::Dark);
      renderStage();
      break;
    }
    case Hit::Post:
      goToPost();
      break;
    case Hit::Perch:
      goToPerch();
      break;
    case Hit::ClockFormat: {
      Preferences prefs;
      _clock12Hour = !_clock12Hour;
      if (prefs.begin("clock", false)) prefs.putBool("12hour", _clock12Hour);
      _lcd.fillRoundRect(14, CLOCK_FORMAT_ROW_Y, W - 28, SETTINGS_ROW_H, 8, HEADER_BG);
      _lcd.setTextDatum(textdatum_t::middle_center);
      _lcd.setFont(&fonts::FreeSansBold9pt7b);
      _lcd.setTextColor(pal::white);
      _lcd.drawString(_clock12Hour ? "Clock format: AM/PM" : "Clock format: 24-hour", W / 2, CLOCK_FORMAT_ROW_Y + SETTINGS_ROW_H / 2);
      break;
    }
    case Hit::Backlight:
      _mode = Mode::Backlight;
      _backlightPreview = -1;
      drawBacklight(true);
      break;
    case Hit::Care:
      _mode = Mode::Care;
      drawCare();
      break;
#if CYBERCAT_TEST_BUILD
    case Hit::Test:
      if (_pet.beginTest()) {
        _testOther = (_pet.selected() + 1) % _pet.count();
        _mode = Mode::Test;
        drawTest();
      } else drawOptions("Could not save");
      break;
#endif
    case Hit::Reset:
      if (_pet.testMode()) {
        ESP.restart();
        break;
      }
      _mode = Mode::ConfirmReset;
      drawConfirm();
      break;
    case Hit::OtherCat:
      selectCompanion();
      _seenRevision = _pet.revision();
      _shownHeader[0] = '\0';
      drawHeader(false);
      drawStats(false);
      if (_pet.sleeping() != _shownSleeping) drawButton(2, false);
      _shownSleeping = _pet.sleeping();
      renderStage();
      break;
    case Hit::Options:
      _mode = Mode::Options;
      drawOptions();
      break;
    case Hit::WiFi:
      _configureWiFi();
      _lcd.setBrightness(_brightness);
      _lastTouch = millis();
      // Back to the cat once setup ends; Options stays one tap away.
      _mode = Mode::Play;
      redrawAll();
      break;
    case Hit::Calibrate:
      _recalibrateTouch();
      _lastTouch = millis();
      drawOptions();
      break;
    case Hit::AppDownload:
      _mode = Mode::AppDownload;
      drawAppDownload();
      break;
    case Hit::Back:
      if (_mode == Mode::AppDownload) {
        _mode = Mode::Options;
        drawOptions();
        break;
      }
      _mode = Mode::Play;
      redrawAll();
      break;
    case Hit::PlayBtn:
      _mode = Mode::Games;
      drawGames();
      break;
    case Hit::Feed:
    case Hit::Sleep: {
      int i = int(hit);
      _pressedBtn = i;
      _pressedUntil = millis() + 150;
      drawButton(i, true);
      react(i == 0 ? _pet.feed() : _pet.toggleSleep());
      if (hit == Hit::Sleep && _pet.sleeping()) fulfillWish(Wish::Nap);
      break;
    }
    case Hit::Cat:
      petCat();
      break;
    case Hit::Yes:
      if (_pet.reset()) _clearDeviceSettings();
      else drawConfirm("Could not save reset");
      break;
    case Hit::No:
      _mode = Mode::Options;
      drawOptions();
      break;
    default:
      break;
  }
}

void Ui::react(Reaction r) {
  if (r == Reaction::None || r == Reaction::FellAsleep) {
    animation().kind = Reaction::None;
    return;
  }
  if (r == Reaction::Snore) r = Reaction::Purr;    // sleeping cat: just some hearts
  if (r == animation().kind && r == Reaction::Purr) return;  // keep the running heart animation
  animation().kind = r;
  animation().at = millis();
  animation().duration = animLength(r);
  if (r == Reaction::Eat) {
    _perchGoal = false;
    _social = Social::None;
    laserPounce().duration = 0;
    animation().mealFrom = _catX;
    animation().bowlX = _catX < W / 2 ? W - 52 : 52;
    animation().approach = 350 + uint32_t(fabsf(_catX - animation().bowlX) * 12);
    animation().duration += animation().approach;
  }
}

// --------------------------------------------------------------------------
// Backlight and LED
// --------------------------------------------------------------------------

void Ui::updateBacklight() {
  const uint32_t idle = millis() - _lastTouch;
  const time_t stamp = time(nullptr);
  const int64_t minute = stamp >= 1700000000 ? stamp / 60 : -1;
  if (minute != _backlightClockMinute) {
    const bool clockWasSet = _backlightLocalMinute >= 0;
    _backlightClockMinute = minute;
    tm local{};
    _backlightLocalMinute = minute >= 0 && localtime_r(&stamp, &local) ? local.tm_hour * 60 + local.tm_min : -1;
    if (_mode == Mode::Backlight && clockWasSet != (_backlightLocalMinute >= 0)) drawBacklight();
  }
  const int start = _backlight.start * 30, end = _backlight.end * 30;
  const bool scheduledNight = _backlight.enabled && _backlightLocalMinute >= 0 &&
      (start <= end ? _backlightLocalMinute >= start && _backlightLocalMinute < end :
                      _backlightLocalMinute >= start || _backlightLocalMinute < end);
  const uint8_t level = scheduledNight ? _backlight.night : _backlight.day;
  _activeBrightness = (level * 255 + 50) / 100;
  uint8_t target = _activeBrightness;
  if (_mode == Mode::Play) {
    if (_pet.sleeping() && !_roomLight[_roomCat]) target = min(target, idle < 10000 ? BRIGHTNESS_IDLE : BRIGHTNESS_NIGHT);
    else if (idle >= IDLE_DIM_MS) target = min(target, BRIGHTNESS_IDLE);
    if (_idleClockAt) target = _idleClockExitAt ? _activeBrightness : min<int>(target, _pet.sleeping() ? 38 : 70);
  } else if (_mode == Mode::Backlight && _backlightPreview >= 0) {
    const uint8_t preview = _backlightPreview == 0 ? _backlight.day : _backlight.night;
    target = (preview * 255 + 50) / 100;
  }
  if (target == _brightness) return;
  // Fade down one step at a time and brighten immediately.
  if (target < _brightness && millis() - _lastFade < 8) return;
  _lastFade = millis();
  _brightness = target > _brightness ? target : _brightness - 1;
  _lcd.setBrightness(_brightness);
}

void Ui::updateLed() {
#if USE_RGB_LED
  const bool on = _pet.needsAttention() && (millis() % 3000) < 80;
  digitalWrite(PIN_LED_R, on ? LOW : HIGH);
#endif
}
