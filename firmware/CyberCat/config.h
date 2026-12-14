// CyberCat - build configuration
// Everything you may want to tweak lives here. No library files need editing.
#pragma once
#include <Arduino.h>

// Enable with -DCYBERCAT_TEST_BUILD=1 for a firmware build with test controls.
#ifndef CYBERCAT_TEST_BUILD
#define CYBERCAT_TEST_BUILD 0
#endif

#if CYBERCAT_TEST_BUILD
#define CYBERCAT_VERSION "3.0.0-test"
#else
#define CYBERCAT_VERSION "3.0.0"
#endif

constexpr char ROOM_TIMEZONE[] = "MST7MDT,M3.2.0,M11.1.0";

// ---------------------------------------------------------------------------
// Board selection (can also be passed from the build: -DCYBERCAT_BOARD=2)
// ---------------------------------------------------------------------------
#define BOARD_CYD_24R 1  // ESP32-2432S024R  (2.4", resistive touch on the display SPI bus)
#define BOARD_CYD_28R 2  // ESP32-2432S028R  (2.8", resistive touch on its own pins)
#define BOARD_E32R24P 3  // LCDWiki 2.4" ESP32-32E, sold by Hosyond

#ifndef CYBERCAT_BOARD
#define CYBERCAT_BOARD BOARD_CYD_24R
#endif

// ---------------------------------------------------------------------------
// Panel tuning. If colours look wrong (blue cat, negative image) flip these.
// ---------------------------------------------------------------------------
#if CYBERCAT_BOARD == BOARD_CYD_24R
  // The 2.4" CYD boards ship with either an ST7789 or an ILI9341 controller.
  #ifndef PANEL_IS_ILI9341
  #define PANEL_IS_ILI9341 0
  #endif
  #define PANEL_INVERT     false
  #define PANEL_RGB_ORDER  false
  #define PIN_BACKLIGHT    27
  #define SCREEN_ROTATION  2      // portrait, USB-C at the top (matches the case)
#elif CYBERCAT_BOARD == BOARD_E32R24P
  #define PANEL_IS_ILI9341 0
  #define PANEL_INVERT     true
  #define PANEL_RGB_ORDER  false
  #define PIN_BACKLIGHT    21
  #define SCREEN_ROTATION  2
#else
  #define PANEL_IS_ILI9341 1
  #define PANEL_INVERT     false
  #define PANEL_RGB_ORDER  false
  #define PIN_BACKLIGHT    21
  #define SCREEN_ROTATION  2
#endif

// On-board RGB LED (active low). Blinks red when the cat needs you.
#define USE_RGB_LED 1
#if CYBERCAT_BOARD == BOARD_E32R24P
#define PIN_LED_R   22
#else
#define PIN_LED_R   4
#endif
#define PIN_LED_G   16
#define PIN_LED_B   17

// Wi-Fi setup hotspot. Fixed so the companion app can join it without typing.
#define SETUP_WIFI_SSID     "CyberCat Setup"
#define SETUP_WIFI_PASSWORD "cybercat1"

// ---------------------------------------------------------------------------
// Backlight (0-255)
// ---------------------------------------------------------------------------
constexpr uint8_t  BRIGHTNESS_ACTIVE = 200;
constexpr uint8_t  BRIGHTNESS_IDLE   = 50;
constexpr uint8_t  BRIGHTNESS_NIGHT  = 12;   // lights off, cat sleeping
constexpr uint32_t IDLE_DIM_MS       = 90UL * 1000;

// ---------------------------------------------------------------------------
// Game tuning. All stats are 0..1000 internally (shown as 0..100%),
// higher is always better. Rates are per 100 simulated minutes at 100% care speed.
// At 100%, 10 hours put to bed leaves food and play ~60%, love ~75%; 10 hours awake ~40%, love ~65%.
// ---------------------------------------------------------------------------
#ifndef SIM_MINUTE_MS
#define SIM_MINUTE_MS 60000UL     // set to e.g. 1000 to test 60x faster
#endif

constexpr int16_t FOOD_DECAY_AWAKE   = 100;
constexpr int16_t FOOD_DECAY_ASLEEP  = 67;
constexpr int16_t FUN_DECAY_AWAKE    = 100;
constexpr int16_t FUN_DECAY_ASLEEP   = 67;
constexpr int16_t ENERGY_DECAY_AWAKE = 100;
constexpr int16_t ENERGY_GAIN_ASLEEP = 2000; // ~50 min for a full night, when tucked in
// Dozing off alone from exhaustion only takes the edge off: energy stays low until someone cares.
constexpr int16_t ENERGY_GAIN_NAP    = 300;
constexpr int16_t NAP_WAKE_ENERGY    = 250;
// Now and then a cat naps just because: it rests (needs drain slower) but barely recovers.
constexpr int16_t ENERGY_GAIN_WHIM   = 100;
constexpr int32_t WHIM_NAP_CHANCE    = 180;  // 1 in this many awake minutes, below 80% energy
constexpr int32_t WHIM_WAKE_CHANCE   = 40;   // 1 in this many minutes; ~40 min naps
// A cat put to bed between these hours sleeps until morning.
constexpr int NIGHT_START_HOUR = 21, NIGHT_END_HOUR = 7;
// Love (0..100) fades, faster while awake and alone than asleep.
constexpr int16_t LOVE_DECAY_AWAKE   = 6;
constexpr int16_t LOVE_DECAY_ASLEEP  = 4;
constexpr int16_t HEALTH_LOSS        = 200;  // when any need is critical
constexpr int16_t HEALTH_GAIN        = 300;  // when all needs are fine
constexpr int16_t ILLNESS_HEALTH_LOSS = 200;

constexpr int16_t FEED_FOOD    = 250;
constexpr int16_t FEED_ENERGY  = 30;
constexpr int16_t PLAY_FUN     = 200;
constexpr int16_t PLAY_ENERGY  = 120;
constexpr int16_t PLAY_FOOD    = 60;
constexpr int16_t PET_FUN      = 50;
constexpr int16_t TOY_FUN      = 40;   // per pounce at the laser or feather
constexpr int16_t TOY_ENERGY   = 8;
constexpr uint32_t PET_COOLDOWN_MS = 2000;

// Growth uses elapsed minutes when Wi-Fi time is available.
constexpr uint32_t AGE_YOUNG_MIN = 7 * 24 * 60;
constexpr uint32_t AGE_ADULT_MIN = 14 * 24 * 60;

// Each minute the phone is over a limit, every cat loses this much love, food, and play
// (food and play out of 1000).
constexpr uint8_t SULK_LOVE = 1;
constexpr int16_t SULK_FOOD = 5, SULK_FUN = 5;
// After the phone is put down the cats hold a grudge for half the time it was over, up to
// this long. Each report of a good app in use (every 15 s) takes GOOD_APP_GRUDGE_MS off it,
// and meeting a good app's daily goal takes GOAL_GRUDGE_MS off.
constexpr uint32_t GRUDGE_MAX_MS = 15UL * 60 * 1000;
constexpr uint32_t GOOD_APP_GRUDGE_MS = 10UL * 1000;
constexpr uint32_t GOAL_GRUDGE_MS = 5UL * 60 * 1000;

// Save changes to flash at most this often, to spare it wear; purchases save on the spot.
constexpr uint32_t SAVE_INTERVAL_MS = 5UL * 60 * 1000;

// Hold the title bar this long to start over
