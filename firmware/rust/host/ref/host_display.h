// Host replacement for display.h: the screen is a 240x320 sprite, touch comes from the script.
#pragma once
#define LGFX_USE_V1
#include <LovyanGFX.hpp>
#include "config.h"

struct HostTouch {
  bool down = false;
  int32_t x = 0, y = 0;
};
extern HostTouch hostTouch;
extern uint8_t hostBrightness;

class LGFX : public lgfx::LGFX_Sprite {
 public:
  LGFX() {
    setColorDepth(16);
    createSprite(240, 320);
  }
  void init() {}
  void setBrightness(uint8_t level) { hostBrightness = level; }
  bool getTouch(int32_t* x, int32_t* y) {
    if (!hostTouch.down) return false;
    *x = hostTouch.x;
    *y = hostTouch.y;
    return true;
  }
};
