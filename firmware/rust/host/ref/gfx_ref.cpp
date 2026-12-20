// Runs a primitive script (see host/sim gfx) through LovyanGFX into a 240x320 sprite.
// Usage: gfx_ref <script> <out.ppm>
#include "art.h"
#include <stdio.h>
#include <string.h>

static const lgfx::IFont* font(const char* name) {
  if (!strcmp(name, "0")) return &fonts::Font0;
  if (!strcmp(name, "2")) return &fonts::Font2;
  if (!strcmp(name, "9")) return &fonts::FreeSansBold9pt7b;
  if (!strcmp(name, "12")) return &fonts::FreeSansBold12pt7b;
  return &fonts::FreeSansBold18pt7b;
}

static const char* nth(const char* line, int n) {
  for (; n && *line; ++line) if (*line == ' ') --n;
  return line;
}

int main(int argc, char** argv) {
  if (argc != 3) return 2;
  lgfx::LGFX_Sprite g;
  g.setColorDepth(16);
  g.createSprite(240, 320);
  g.fillScreen((uint16_t)0);
  FILE* script = fopen(argv[1], "r");
  char line[512];
  while (fgets(line, sizeof(line), script)) {
    line[strcspn(line, "\n")] = 0;
    char op[16] = "", name[8] = "";
    int a, b, c, d, e, f;
    unsigned color;
    float p, q;
    if (sscanf(line, "%15s", op) != 1) continue;
    if (!strcmp(op, "clip") && sscanf(line, "%*s %d %d %d %d", &a, &b, &c, &d) == 4) g.setClipRect(a, b, c, d);
    else if (!strcmp(op, "noclip")) g.clearClipRect();
    else if (!strcmp(op, "screen") && sscanf(line, "%*s %u", &color) == 1) g.fillScreen((uint16_t)color);
    else if (!strcmp(op, "rect") && sscanf(line, "%*s %d %d %d %d %u", &a, &b, &c, &d, &color) == 5) g.fillRect(a, b, c, d, (uint16_t)color);
    else if (!strcmp(op, "frame") && sscanf(line, "%*s %d %d %d %d %u", &a, &b, &c, &d, &color) == 5) g.drawRect(a, b, c, d, (uint16_t)color);
    else if (!strcmp(op, "hline") && sscanf(line, "%*s %d %d %d %u", &a, &b, &c, &color) == 4) g.drawFastHLine(a, b, c, (uint16_t)color);
    else if (!strcmp(op, "vline") && sscanf(line, "%*s %d %d %d %u", &a, &b, &c, &color) == 4) g.drawFastVLine(a, b, c, (uint16_t)color);
    else if (!strcmp(op, "pixel") && sscanf(line, "%*s %d %d %u", &a, &b, &color) == 3) g.drawPixel(a, b, (uint16_t)color);
    else if (!strcmp(op, "circle") && sscanf(line, "%*s %d %d %d %u", &a, &b, &c, &color) == 4) g.fillCircle(a, b, c, (uint16_t)color);
    else if (!strcmp(op, "ellipse") && sscanf(line, "%*s %d %d %d %d %u", &a, &b, &c, &d, &color) == 5) g.fillEllipse(a, b, c, d, (uint16_t)color);
    else if (!strcmp(op, "oval") && sscanf(line, "%*s %d %d %d %d %u", &a, &b, &c, &d, &color) == 5) g.drawEllipse(a, b, c, d, (uint16_t)color);
    else if (!strcmp(op, "round") && sscanf(line, "%*s %d %d %d %d %d %u", &a, &b, &c, &d, &e, &color) == 6) g.fillRoundRect(a, b, c, d, e, (uint16_t)color);
    else if (!strcmp(op, "roundframe") && sscanf(line, "%*s %d %d %d %d %d %u", &a, &b, &c, &d, &e, &color) == 6) g.drawRoundRect(a, b, c, d, e, (uint16_t)color);
    else if (!strcmp(op, "line") && sscanf(line, "%*s %d %d %d %d %u", &a, &b, &c, &d, &color) == 5) g.drawLine(a, b, c, d, (uint16_t)color);
    else if (!strcmp(op, "tri") && sscanf(line, "%*s %d %d %d %d %d %d %u", &a, &b, &c, &d, &e, &f, &color) == 7) g.fillTriangle(a, b, c, d, e, f, (uint16_t)color);
    else if (!strcmp(op, "alpha") && sscanf(line, "%*s %d %d %d %d %d %u", &a, &b, &c, &d, &e, &color) == 6) g.fillRectAlpha(a, b, c, d, (uint8_t)e, (uint16_t)color);
    else if (!strcmp(op, "arc") && sscanf(line, "%*s %d %d %d %d %f %f %u", &a, &b, &c, &d, &p, &q, &color) == 7) g.fillArc(a, b, c, d, p, q, (uint16_t)color);
    else if (!strcmp(op, "wide") && sscanf(line, "%*s %d %d %d %d %f %u", &a, &b, &c, &d, &p, &color) == 6) g.drawWideLine(a, b, c, d, p, (uint16_t)color);
    else if (!strcmp(op, "text") && sscanf(line, "%*s %7s %d %u %d %d", name, &e, &color, &a, &b) == 5) {
      g.setFont(font(name));
      g.setTextDatum((lgfx::textdatum_t)e);
      g.setTextColor((uint16_t)color);
      g.drawString(nth(line, 6), a, b);
    } else if (!strcmp(op, "cat")) {
      CatPose pose;
      int x, y, dir, reachUp, fur, stripe, iris, belly, bellyType, ears, marks, fluffy, eyes, mouth, look, breathe, blush, outfit;
      float settle, roll, walk, phase, reach;
      if (sscanf(line, "%*s %d %d %f %f %f %d %f %f %d %f %d %d %d %d %d %d %d %f %f %f %f %f %d %d %f %d %d %f %d %d %d %f %f %f %f",
                 &x, &y, &settle, &roll, &walk, &dir, &phase, &reach, &reachUp, &pose.scale, &fur, &stripe, &iris, &belly,
                 &bellyType, &ears, &marks, &pose.headWidth, &pose.torsoWidth, &pose.torsoHeight, &pose.eyeWidth,
                 &pose.eyeHeight, &fluffy, &eyes, &pose.eating, &mouth, &look, &pose.tail, &breathe, &blush, &outfit,
                 &pose.scratch, &pose.scratchPhase, &pose.scratchTarget, &pose.dark) != 35) return 3;
      pose.fur = fur; pose.stripe = stripe; pose.iris = iris; pose.belly = belly;
      pose.bellyType = BellyType(bellyType); pose.ears = EarType(ears); pose.markings = CatPose::Markings(marks);
      pose.fluffy = fluffy; pose.eyes = CatPose::Eyes(eyes); pose.mouth = CatPose::Mouth(mouth); pose.look = look;
      pose.breathe = breathe; pose.blush = blush; pose.outfit = outfit;
      drawCatPose(g, x, y, pose, settle, roll, walk, dir, phase, reach, reachUp);
    } else if (!strcmp(op, "bug") && sscanf(line, "%*s %d %d %d %d %f %d", &a, &b, &c, &d, &p, &e) == 6) drawHuntBug(g, a, b, c, d, p, e);
    else if (!strcmp(op, "mouse") && sscanf(line, "%*s %d %d %d %d %f %d", &a, &b, &c, &d, &p, &e) == 6) drawMazeMouse(g, a, b, c, d, p, e);
    else if (!strcmp(op, "heart") && sscanf(line, "%*s %d %d %d %u", &a, &b, &c, &color) == 4) drawHeart(g, a, b, c, color);
    else if (!strcmp(op, "fish") && sscanf(line, "%*s %d %d %d %u", &a, &b, &c, &color) == 4) drawFish(g, a, b, c, color);
    else if (!strcmp(op, "ball") && sscanf(line, "%*s %d %d %d %u", &a, &b, &c, &color) == 4) drawBall(g, a, b, c, color);
    else if (!strcmp(op, "bolt") && sscanf(line, "%*s %d %d %d %u", &a, &b, &c, &color) == 4) drawBolt(g, a, b, c, color);
    else if (!strcmp(op, "moon") && sscanf(line, "%*s %d %d %d %u %d", &a, &b, &c, &color, &d) == 5) drawMoon(g, a, b, c, color, d);
    else if (!strcmp(op, "bowl") && sscanf(line, "%*s %d %d %d", &a, &b, &c) == 3) drawBowl(g, a, b, c);
    else if (!strcmp(op, "aaline") && sscanf(line, "%*s %d %d %d %d %f %u", &a, &b, &c, &d, &p, &color) == 6) wideLine(g, a, b, c, d, p, color);
    else if (!strcmp(op, "width") && sscanf(line, "%*s %7s", name) == 1) {
      g.setFont(font(name));
      printf("%d\n", (int)g.textWidth(nth(line, 2)));
    } else {
      fprintf(stderr, "bad line: %s\n", line);
      return 2;
    }
  }
  FILE* out = fopen(argv[2], "wb");
  fprintf(out, "P6\n240 320\n255\n");
  auto pixels = static_cast<const uint8_t*>(g.getBuffer());
  for (int i = 0; i < 240 * 320; ++i) {
    const uint16_t c = pixels[2 * i] << 8 | pixels[2 * i + 1];
    const uint8_t r5 = c >> 11, g6 = (c >> 5) & 63, b5 = c & 31;
    const uint8_t rgb[3] = {uint8_t((r5 << 3) + (r5 >> 2)), uint8_t((g6 << 2) + (g6 >> 4)), uint8_t((b5 << 3) + (b5 >> 2))};
    fwrite(rgb, 1, 3, out);
  }
  fclose(out);
  return 0;
}
