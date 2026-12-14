#include "art.h"
#include "pet.h"

void wideLine(lgfx::LovyanGFX& g, int ax, int ay, int bx, int by, float r, uint16_t color) {
  int32_t cx, cy, cw, ch;
  g.getClipRect(&cx, &cy, &cw, &ch);
  const int x0 = max<int>(cx, floorf(min(ax, bx) - r)), x1 = min<int>(cx + cw - 1, ceilf(max(ax, bx) + r));
  const int y0 = max<int>(cy, floorf(min(ay, by) - r)), y1 = min<int>(cy + ch - 1, ceilf(max(ay, by) + r));
  if (x0 > x1 || y0 > y1) return;
  if (ax == bx && ay == by) bx += 1;  // LovyanGFX nudges a dot the same way, avoiding a zero length
  const float dx = bx - ax, dy = by - ay, length2 = dx * dx + dy * dy;
  const float edge = r + 0.5f;
  g.startWrite();
  for (int y = y0; y <= y1; ++y) {
    for (int x = x0; x <= x1; ++x) {
      // Distance from the pixel to the nearest point of the segment.
      const float px = x - ax, py = y - ay;
      const float t = constrain((px * dx + py * dy) / length2, 0.0f, 1.0f);
      const float ex = px - dx * t, ey = py - dy * t;
      const float alpha = edge - sqrtf(ex * ex + ey * ey);
      if (alpha <= 1 / 32.0f) continue;
      if (alpha > 1 - 1 / 32.0f) g.drawPixel(x, y, color);
      else g.fillRectAlpha(x, y, 1, 1, uint8_t(alpha * 255), color);
    }
  }
  g.endWrite();
}

namespace {

// Maps cat-space coordinates (origin between the paws, 1 unit = 1 px for an adult) to the target
struct Painter {
  lgfx::LovyanGFX& g;
  int cx, fy;
  float s;
  float dark;  // 0..1 blend toward night blue

  // Blend toward night blue, rgb(38, 42, 86).
  uint16_t tone(uint16_t c) const {
    if (dark <= 0) return c;
    const int r = lroundf((c >> 11) * (1 - dark) + 4 * dark);
    const int gr = lroundf(((c >> 5) & 63) * (1 - dark) + 10 * dark);
    const int b = lroundf((c & 31) * (1 - dark) + 10 * dark);
    return (r << 11) | (gr << 5) | b;
  }
  int X(float dx) const { return cx + int(lroundf(dx * s)); }
  int Y(float dy) const { return fy + int(lroundf(dy * s)); }
  int R(float r) const { return max(1, int(lroundf(r * s))); }

  void ellipse(float x, float y, float rx, float ry, uint16_t c) { g.fillEllipse(X(x), Y(y), R(rx), R(ry), tone(c)); }
  void circle(float x, float y, float r, uint16_t c) { g.fillCircle(X(x), Y(y), R(r), tone(c)); }
  void tri(float x0, float y0, float x1, float y1, float x2, float y2, uint16_t c) {
    g.fillTriangle(X(x0), Y(y0), X(x1), Y(y1), X(x2), Y(y2), tone(c));
  }
  void line(float x0, float y0, float x1, float y1, float w, uint16_t c) {
    wideLine(g, X(x0), Y(y0), X(x1), Y(y1), max(0.5f, w * s), tone(c));
  }
  // Arc stroke; angles in degrees, 0 = right, clockwise
  void arc(float x, float y, float r, float w, float a0, float a1, uint16_t c) {
    int rr = R(r);
    g.fillArc(X(x), Y(y), rr, max(0, rr - max(1, int(w * s + 0.5f))), a0, a1, tone(c));
  }
};

void drawEye(Painter& p, float ex, float ey, const CatPose& pose) {
  using E = CatPose::Eyes;
  switch (pose.eyes) {
    case E::Open:
    case E::Sad: {
      float lx = pose.look / max(0.5f, p.s);
      const float ry = pose.eyeHeight - (pose.eyes == E::Sad ? 2 : 0);
      p.ellipse(ex + lx, ey, pose.eyeWidth, ry, pose.iris);
      p.ellipse(ex + lx, ey + 1, pose.eyeWidth * 0.57f, ry - 2, pal::ink);
      p.circle(ex + lx - 2, ey - 3, 2, pal::white);
      break;
    }
    case E::Closed:
      p.arc(ex, ey - 2, 7, 2.2f, 20, 160, pal::ink);   // ︶
      break;
    case E::Happy:
      p.arc(ex, ey + 4, 7, 2.2f, 200, 340, pal::ink);  // ^
      break;
  }
}

void drawMouth(Painter& p, float y, CatPose::Mouth m) {
  using M = CatPose::Mouth;
  switch (m) {
    case M::Smile:
      p.arc(-3.5f, y, 3.5f, 1.6f, 0, 180, pal::ink);
      p.arc(3.5f, y, 3.5f, 1.6f, 0, 180, pal::ink);
      break;
    case M::Neutral:
      p.line(-3, y + 2, 3, y + 2, 1.2f, pal::ink);
      break;
    case M::Frown:
      p.arc(0, y + 6, 4, 1.6f, 200, 340, pal::ink);
      break;
    case M::Open:
      p.ellipse(0, y + 3, 4, 4, pal::ink);
      p.ellipse(0, y + 5, 2.5f, 2, pal::pink);
      break;
  }
}

void drawWhiskers(Painter& p, float y) {
  for (int side = -1; side <= 1; side += 2) {
    p.line(side * 18, y - 3, side * 42, y - 7, 0.8f, pal::ink);
    p.line(side * 18, y, side * 43, y + 1, 0.8f, pal::ink);
    p.line(side * 18, y + 3, side * 40, y + 9, 0.8f, pal::ink);
  }
}

void drawCatHead(Painter& p, float hy, const CatPose& pose) {
  using Marks = CatPose::Markings;
  for (int side : {-1, 1}) {
    const float earX = pose.headWidth - 6;
    const uint16_t tip = pose.markings == Marks::Point || (pose.markings == Marks::Calico && side < 0) ? pose.stripe : pose.fur;
    switch (pose.ears) {
      case EarType::Round: {
        const float crown = earX - 3;
        // A broad, tapered base keeps the rounded tip connected to the head.
        p.circle(side * crown, hy - 34, 5, tip);
        p.tri(side * (crown - 4), hy - 37, side * (crown + 4), hy - 36,
              side * (pose.headWidth - 1), hy - 10, tip);
        p.tri(side * (crown - 4), hy - 37, side * (pose.headWidth - 1), hy - 10, side * 8, hy - 21, tip);
        p.circle(side * (crown - 1), hy - 33, 2, pal::pink);
        p.tri(side * (crown - 2), hy - 34, side * (crown + 2), hy - 33,
              side * (earX + 1), hy - 16, pal::pink);
        p.tri(side * (crown - 2), hy - 34, side * (earX + 1), hy - 16, side * 14, hy - 22, pal::pink);
        break;
      }
      case EarType::Folded:
        p.ellipse(side * (earX - 2), hy - 24, 10, 7, tip);
        break;
      default: {
        const float height = pose.ears == EarType::Tall ? 48 : 38;
        p.tri(side * (pose.headWidth - 2), hy - 6, side * earX, hy - height, side * 7, hy - 24, tip);
        p.tri(side * (earX - 2), hy - 11, side * (earX - 3), hy - height + 7, side * 12, hy - 22, pal::pink);
        break;
      }
    }
  }
  p.ellipse(0, hy, pose.headWidth, 27, pose.fur);
  if (pose.ears == EarType::Folded) {
    for (int side : {-1, 1}) {
      const float fold = pose.headWidth - 8;
      const uint16_t flap = pose.markings == Marks::Point || (pose.markings == Marks::Calico && side < 0) ? pose.stripe : pose.fur;
      p.tri(side * (fold - 10), hy - 27, side * (fold + 7), hy - 26,
            side * (fold + 3), hy - 14, pose.stripe);
      p.tri(side * (fold - 9), hy - 27, side * (fold + 6), hy - 26,
            side * (fold + 2), hy - 16, flap);
      p.line(side * (fold - 6), hy - 24, side * (fold + 1), hy - 20, 1.4f, pose.stripe);
    }
  }
  for (int side : {-1, 1}) {
    if (pose.fluffy || pose.markings == Marks::Tabby) {
      p.tri(side * (pose.headWidth - 3), hy + 2, side * (pose.headWidth + 7), hy + 9,
            side * (pose.headWidth - 5), hy + 13, pose.fur);
      if (pose.fluffy) {
        p.tri(side * (pose.headWidth - 8), hy + 8, side * (pose.headWidth + 4), hy + 17,
              side * (pose.headWidth - 9), hy + 21, pose.fur);
      }
    }
  }
  if (pose.markings == Marks::Tabby) {
    p.line(-8, hy - 26, -6, hy - 18, 2, pose.stripe);
    p.line(0, hy - 27, 0, hy - 19, 2, pose.stripe);
    p.line(8, hy - 26, 6, hy - 18, 2, pose.stripe);
  } else if (pose.markings == Marks::Tuxedo) {
    p.ellipse(0, hy + 11, 21, 14, pal::paper);
    p.tri(-3, hy - 14, -8, hy + 6, 9, hy + 6, pal::paper);
  } else if (pose.markings == Marks::Calico) {
    p.ellipse(-12, hy - 10, 14, 13, pose.stripe);
    p.ellipse(15, hy - 10, 11, 11, rgb(69, 57, 62));
  } else if (pose.markings == Marks::Point) {
    p.ellipse(0, hy + 1, 23, 20, pose.stripe);
  }

  drawEye(p, -13, hy - 2, pose);
  drawEye(p, 13, hy - 2, pose);

  if (pose.blush) {
    p.ellipse(-22, hy + 8, 6, 3, pal::blush);
    p.ellipse(22, hy + 8, 6, 3, pal::blush);
  }

  p.tri(-4, hy + 5, 4, hy + 5, 0, hy + 9, pal::pink);
  drawMouth(p, hy + 9, pose.mouth);
  drawWhiskers(p, hy + 8);
}

}  // namespace

void drawCatSitting(lgfx::LovyanGFX& g, int cx, int floorY, const CatPose& pose) {
  drawCatPose(g, cx, floorY, pose, 0, 0, 0, 1, 0);
}

void drawCatPose(lgfx::LovyanGFX& g, int cx, int floorY, const CatPose& pose,
                 float settle, float roll, float walk, int direction, float phase, float reach, bool reachUp) {
  Painter p{g, cx, floorY, pose.scale, pose.dark};
  const float stretch = settle * roll;
  const float breath = pose.breathe * 0.5f;
  const float d = direction;
  const float stride = sinf(phase);
  const float bob = fabsf(stride) * 3 * walk;
  const float scratch = pose.scratch;
  const float scratchSide = pose.scratchTarget < 0 ? -1 : 1;
  const float bodyX = settle * 8 - 5 * d * walk + scratch * scratchSide * 7;
  const float crouch = max(0.0f, -reach);
  const float extension = max(0.0f, reach);
  const float bodyY = -24 + breath + 8 * settle + 4 * stretch - 6 * walk - bob + 9 * crouch - 8 * scratch;
  const float bodyW = pose.torsoWidth + 11 * settle + 7 * stretch + 3 * walk + 5 * extension - 8 * scratch;
  const float bodyH = pose.torsoHeight + breath - 8 * settle - 4 * stretch - 8 * walk - 5 * crouch + 9 * scratch;

  // Same tail curve through sitting, walking and sleep.
  const float tailRoot = 20 + settle * 10;
  const float tailBend = 54 - 2 * stretch;
  const float tailTip = 44 + pose.tail * 12 * (1 - settle) - 16 * settle + 26 * stretch;
  for (int i = 0; i <= 16; ++i) {
    const float t = i / 16.0f;
    const float u = 1 - t;
    const float x0 = tailRoot * (1 - walk) - 25 * d * walk;
    const float x1 = tailBend * (1 - walk) - 42 * d * walk;
    const float x2 = tailTip * (1 - walk) - 46 * d * walk;
    const float x = u * u * x0 + 2 * u * t * x1 + t * t * x2;
    const float y = u * u * (-8 - 26 * walk) + 2 * u * t * (-12 - 35 * walk)
                    + t * t * (-58 + 53 * settle);
    p.circle(x, y, 6 - 2 * t, i > 12 ? pose.stripe : pose.fur);
  }

  // Hip and shoulder follow the torso. The paired legs counterstep and bend at the joints.
  const float gait = max(walk, extension);
  const auto drawLegs = [&](int depth) {
    if (gait < 0.1f) return;
    for (int side : {-1, 1}) {
      const float restX = side * 11 - 12 * settle + 19 * side * stretch;
      const float anchorX = bodyX + restX * (1 - gait) + (side < 0 ? -21 : 15) * d * gait;
      const float step = depth * side * stride;
      const float stepX = anchorX + d * (step * 10 * walk + extension * (side > 0 ? (reachUp ? 5 : 15) : -9));
      const float pawX = restX * (1 - gait) + (stepX + (depth < 0 ? 4 * d : 0)) * gait;
      const float pawY = -4 - max(0.0f, step) * 6 * walk - (depth < 0 ? 4 * gait : 0)
                         - extension * (side > 0 ? (reachUp ? 33 : 9) : 4);
      const float anchorY = bodyY + bodyH * (depth < 0 ? 0.26f : 0.5f);
      const float kneeX = (anchorX + pawX) * 0.5f - d * side * 3 * gait;
      const float kneeY = (anchorY + pawY) * 0.5f;
      const float width = depth < 0 ? 5 : 8;
      const uint16_t fur = depth < 0 ? pose.stripe : pose.fur;
      p.line(anchorX, anchorY, kneeX, kneeY, width * gait, fur);
      p.line(kneeX, kneeY, pawX, pawY, width * gait, fur);
      p.ellipse(pawX, pawY, (depth < 0 ? 4 : 5) * gait, 4 * gait, fur);
    }
  };
  drawLegs(-1);
  p.ellipse(bodyX, bodyY, bodyW, bodyH, pose.fur);
  if (pose.markings == CatPose::Markings::Calico) {
    p.ellipse(bodyX - bodyW * 0.4f, bodyY - bodyH * 0.25f, bodyW * 0.38f, bodyH * 0.58f, pose.stripe);
    p.ellipse(bodyX + bodyW * 0.48f, bodyY - bodyH * 0.35f, bodyW * 0.32f, bodyH * 0.42f, rgb(69, 57, 62));
  }
  if (pose.markings == CatPose::Markings::Tabby) for (int side : {-1, 1}) {
    for (int i = 0; i < 3; ++i) {
      const float flank = max(settle, walk);
      const float restingX = side * 0.86f;
      const float restingY = -0.45f + 0.33f * i;
      const float backX = side * (0.15f + 0.23f * i);
      const float backY = -sqrtf(1 - backX * backX) + 0.12f;
      const float x = bodyX + (restingX * (1 - flank) + backX * flank) * bodyW;
      const float y = bodyY + (restingY * (1 - flank) + backY * flank) * bodyH;
      const float tipX = x - side * (8 - 5 * flank) + d * walk * 2;
      const float tipY = y + 2 + 5 * flank;
      p.tri(x - flank * 2.2f, y - (1 - flank), x + flank * 2.2f, y + (1 - flank), tipX, tipY, pose.stripe);
      if (flank < 0.5f) p.line(x, y, tipX, tipY, 1.8f - 1.4f * flank, pose.stripe);
    }
  }
  if (pose.bellyType == BellyType::Round) {
    const float bellyW = (16 - 9 * settle + 8 * stretch + 3 * walk) * pose.torsoWidth / 28;
    const float bellyH = (15 - 13 * settle + 3 * stretch - 9 * walk) * pose.torsoHeight / 24;
    const float bellyY = min(bodyY + 4 + 7 * settle + 4 * walk, bodyY + bodyH - bellyH - 1);
    p.ellipse(bodyX + 4 * stretch, bellyY, bellyW, bellyH, pose.belly);
  } else if (pose.bellyType == BellyType::Bib || pose.bellyType == BellyType::Spotted) {
    const float patchX = bodyX + 4 * stretch;
    const float patchY = bodyY + bodyH * (0.18f + 0.43f * settle);
    const float h = bodyH * (0.65f - 0.31f * max(settle, walk));
    const float w = bodyW * (0.55f - 0.22f * settle + 0.12f * stretch);
    if (pose.bellyType == BellyType::Bib) {
      p.ellipse(patchX, patchY - h * 0.20f, w * 0.78f, h, pose.belly);
      p.ellipse(patchX + w * 0.12f, patchY + h * 0.30f, w, h * 0.58f, pose.belly);
    } else {
      p.ellipse(patchX - w * 0.63f, patchY - h * 0.33f, w * 0.35f, h * 0.40f, pose.belly);
      p.ellipse(patchX + w * 0.50f, patchY - h * 0.42f, w * 0.25f, h * 0.37f, pose.belly);
      p.ellipse(patchX - w * 0.05f, patchY + h * 0.42f, w * 0.30f, h * 0.29f, pose.belly);
    }
  }
  if (pose.outfit == static_cast<uint8_t>(Outfit::Vest)) {
    p.ellipse(bodyX, bodyY - bodyH * 0.15f, bodyW * 0.81f, bodyH * 0.75f, rgb(55, 136, 109));
    p.line(bodyX, bodyY - bodyH * 0.35f, bodyX, bodyY + bodyH * 0.45f, 2, rgb(183, 219, 159));
  }
  drawLegs(1);

  if (gait < 0.8f) for (int side : {-1, 1}) {
    const float pawX = side * 11 - 12 * settle + 19 * side * stretch - scratchSide * 6 * scratch;
    p.ellipse(pawX, -4, (8 + 4 * stretch) * (1 - gait), 5 * (1 - gait), pose.fur);
    if (gait < 0.4f) p.line(pawX, -6, pawX, -1, 0.8f, pose.stripe);
  }

  CatPose face = pose;
  if (settle >= 0.30f) face.eyes = CatPose::Eyes::Closed;
  if (settle >= 0.65f) face.mouth = CatPose::Mouth::Neutral;
  face.look = lroundf(face.look * (1 - walk) + 3 * direction * walk);
  const float headScale = 1 - 0.30f * settle;
  const float headX = -24 * settle - 9 * stretch + d * (14 * walk + (reachUp ? 3 : 10) * extension) + scratchSide * 10 * scratch + 23 * pose.eating;
  Painter head{g, p.X(headX), floorY, pose.scale * headScale, pose.dark};
  const float headY = (-60 + pose.breathe * 0.3f + 38 * settle + 4 * stretch + 4 * walk - bob + 13 * crouch
                       - (reachUp ? 8 * extension : 0) - 12 * scratch + 26 * fabsf(pose.eating)) / headScale;
  drawCatHead(head, headY, face);
  if (scratch > 0) {
    for (int paw : {-1, 1}) {
      const float stroke = sinf(pose.scratchPhase + paw * PI / 2);
      const float shoulderX = bodyX + scratchSide * (11 + 2 * paw);
      const float shoulderY = bodyY - 8 + 5 * paw;
      const float reachX = pose.scratchTarget - scratchSide * (paw < 0 ? 1.0f : 3.0f);
      const float pawX = shoulderX + (reachX - shoulderX) * scratch;
      const float pawY = -5 + (-38 + 9 * stroke + paw * 3) * scratch;
      const uint16_t fur = paw < 0 ? pose.stripe : pose.fur;
      const float elbowX = shoulderX + (pawX - shoulderX) * 0.48f;
      const float elbowY = (shoulderY + pawY) / 2 + 6;
      p.line(shoulderX, shoulderY, elbowX, elbowY, 8 * scratch, fur);
      p.line(elbowX, elbowY, pawX, pawY, 7 * scratch, fur);
      p.ellipse(pawX, pawY, 4 * scratch, 3 * scratch, fur);
    }
  }
  if (pose.outfit) {
    const float x = headX;
    const float y = min(-7.0f, (headY + 27) * headScale + 2);
    switch (static_cast<Outfit>(pose.outfit)) {
      case Outfit::Bandana:
        p.line(x - 13, y, x + 13, y, 4, rgb(57, 144, 166));
        p.tri(x - 9, y, x + 9, y, x + 2, y + 10, rgb(74, 177, 192));
        p.circle(x + 1, y + 4, 1.1f, pal::paper);
        break;
      case Outfit::Bow:
        p.tri(x, y, x - 9, y - 5, x - 9, y + 5, rgb(197, 65, 117));
        p.tri(x, y, x + 9, y - 5, x + 9, y + 5, rgb(197, 65, 117));
        p.circle(x, y, 2.4f, rgb(246, 130, 169));
        break;
      case Outfit::Scarf:
        p.line(x - 16, y, x + 16, y, 7, rgb(199, 58, 65));
        p.line(x + 9, y, x + 15, y + 13, 7, rgb(199, 58, 65));
        p.line(x + 11, y + 10, x + 18, y + 8, 2, pal::paper);
        break;
      case Outfit::Bell:
        p.line(x - 14, y, x + 14, y, 4, rgb(107, 77, 151));
        p.circle(x, y + 5, 6, rgb(222, 156, 44));
        p.circle(x - 1, y + 3, 3, pal::yellow);
        p.line(x - 2, y + 7, x + 2, y + 7, 1, pal::ink);
        break;
      case Outfit::Cap:
        head.ellipse(0, headY - 28, 18, 9, rgb(122, 84, 157));
        head.line(-19, headY - 24, 19, headY - 24, 5, rgb(189, 136, 202));
        head.circle(1, headY - 38, 5, pal::paper);
        break;
      default: break;
    }
  }
}

void drawHuntBug(lgfx::LovyanGFX& g, int x, int y, int direction, bool bee, float size, uint32_t now) {
  Painter p{g, x, y, size, 0};
  const int d = direction;
  const int gait = (now / 105) % 2 ? 2 : -2;
  const uint16_t outline = rgb(57, 32, 34);
  for (int row = -1; row <= 1; ++row) {
    const int hip = row * 5;
    p.line(hip, -4, hip + row * 2 + gait, -9, 1, outline);
    p.line(hip, 4, hip + row * 2 - gait, 9, 1, outline);
  }
  p.line(9*d, -2, 15*d, -6, 1, outline);
  p.line(9*d, 2, 15*d, 6, 1, outline);
  p.circle(15*d, -6, 1, outline);
  p.circle(15*d, 6, 1, outline);
  p.circle(10*d, 0, 4, outline);
  p.ellipse(0, 0, 11, 8, outline);
  if (bee) {
    p.ellipse(0, 0, 10, 7, rgb(246, 186, 51));
    p.ellipse(-4*d, 0, 2, 6, outline);
    p.ellipse(3*d, 0, 2, 7, outline);
    p.ellipse(-3*d, -6 + gait / 2, 5, 3, rgb(213, 238, 238));
    p.ellipse(-5*d, 5 - gait / 2, 5, 3, rgb(179, 216, 221));
  } else {
    p.ellipse(0, 0, 10, 7, rgb(176, 48, 53));
    p.ellipse(-d, -2, 9, 5, rgb(247, 91, 77));
    p.line(-9, 0, 9, 0, 1, outline);
    for (int side : {-1, 1}) {
      p.circle(-3*d, 3.6f * side, 1.55f, outline);
      p.circle(3*d, 3.2f * side, 1.35f, outline);
      p.circle(-7*d, 1.9f * side, 0.8f, outline);
    }
    p.line(-5*d, -5, -2*d, -5, 0.8f, rgb(255, 179, 156));
  }
  g.drawPixel(p.X(12*d), p.Y(-1), pal::paper);
}

void drawMazeMouse(lgfx::LovyanGFX& g, int x, int y, int dx, int dy, float light, int stride) {
  const int facing = dx < 0 ? -1 : 1;
  const int lift = stride ? 1 : 0;
  const auto tint = [light](int r, int g, int b) {
    return rgb(lroundf(r * light), lroundf(g * light), lroundf(b * light));
  };
  const uint16_t outline = tint(47, 41, 59);
  const uint16_t fur = tint(171, 154, 163);
  const uint16_t back = tint(215, 196, 199);
  const uint16_t belly = tint(234, 216, 211);
  const uint16_t pink = tint(221, 145, 159);
  const auto X = [=](int u) { return x + facing * u; };
  const int bodyY = y - lift + (stride && dy > 0 ? 1 : 0);

  g.drawLine(X(-4), bodyY + 2, X(-6), bodyY + 3 + stride, outline);
  g.drawLine(X(-6), bodyY + 3 + stride, X(-9), bodyY + 1 + stride, pink);
  g.drawPixel(X(-10), bodyY + stride, pink);
  g.fillEllipse(X(-2), bodyY + 1, 5, 4, outline);
  g.fillEllipse(X(-2), bodyY, 4, 3, fur);
  g.fillEllipse(X(-2), bodyY - 1, 3, 2, back);
  g.drawFastHLine(x - 2, bodyY + 3, 4, belly);
  g.drawPixel(X(-4 + stride), bodyY + 5, outline);
  g.drawPixel(X(2 - stride), bodyY + 4, pink);

  g.fillCircle(X(3), bodyY, 3, outline);
  g.fillTriangle(X(3), bodyY - 1, X(3), bodyY + 3, X(8), bodyY + 2, outline);
  g.fillCircle(X(3), bodyY, 2, fur);
  g.fillTriangle(X(4), bodyY, X(4), bodyY + 2, X(7), bodyY + 2, belly);
  g.fillCircle(X(2), bodyY - 3, 3, outline);
  g.fillCircle(X(2), bodyY - 3, 2, fur);
  g.fillCircle(X(2), bodyY - 3, 1, pink);
  g.drawPixel(X(5), bodyY, outline);
  g.drawPixel(X(8), bodyY + 2, pink);
}

void drawHeart(lgfx::LovyanGFX& g, int x, int y, int r, uint16_t c) {
  int h = max(1, r / 2);
  g.fillCircle(x - h, y, h + 1, c);
  g.fillCircle(x + h, y, h + 1, c);
  g.fillTriangle(x - r - 1, y + 1, x + r + 1, y + 1, x, y + r + h, c);
}

void drawFish(lgfx::LovyanGFX& g, int x, int y, int r, uint16_t c) {
  g.fillEllipse(x - r / 4, y, r * 3 / 4, r / 2, c);
  g.fillTriangle(x + r / 3, y, x + r, y - r / 2, x + r, y + r / 2, c);
  g.fillCircle(x - r / 2, y - 1, max(1, r / 8), pal::white);
}

void drawRoundDisk(lgfx::LovyanGFX& g, int x, int y, int radius, uint16_t color) {
  // Use the same distance test on both axes for a symmetric pixel silhouette.
  const int limit = (2 * radius + 1) * (2 * radius + 1);
  int half = radius;
  g.startWrite();
  for (int dy = 0; dy <= radius; ++dy) {
    while (4 * (half * half + dy * dy) > limit) --half;
    g.drawFastHLine(x - half, y + dy, 2 * half + 1, color);
    if (dy) g.drawFastHLine(x - half, y - dy, 2 * half + 1, color);
  }
  g.endWrite();
}

void drawBall(lgfx::LovyanGFX& g, int x, int y, int r, uint16_t c) {
  drawRoundDisk(g, x, y, r, pal::ink);
  drawRoundDisk(g, x, y, r - 1, c);
  const int inner = r - 1;
  // Opposing white beach-ball panels, clipped to the inner circle.
  g.startWrite();
  for (int dy = 1; dy <= inner; ++dy) {
    for (int dx = 1; dx <= inner; ++dx) {
      if (dx * dx + dy * dy <= inner * inner && dx <= 2 * dy && dy <= 2 * dx) {
        g.drawPixel(x + dx, y - dy, pal::white);
        g.drawPixel(x - dx, y + dy, pal::white);
      }
    }
  }
  g.endWrite();
}

void drawBolt(lgfx::LovyanGFX& g, int x, int y, int r, uint16_t c) {
  g.fillTriangle(x + r / 3, y - r, x - r / 2, y + r / 6, x + r / 8, y + r / 6, c);
  g.fillTriangle(x - r / 3, y + r, x + r / 2, y - r / 6, x - r / 8, y - r / 6, c);
}

void drawMoon(lgfx::LovyanGFX& g, int x, int y, int r, uint16_t c, uint16_t bg) {
  g.fillCircle(x, y, r, c);
  g.fillCircle(x + r / 2, y - r / 3, r - 1, bg);
}

void drawBowl(lgfx::LovyanGFX& g, int x, int floorY, int fill) {
  const uint16_t bowl = rgb(70, 130, 220), rim = rgb(120, 175, 245), kibble = rgb(170, 100, 50);
  for (int i = 0; i < fill * 2; i++) g.fillCircle(x - 9 + i * 18 / max(1, fill * 2 - 1), floorY - 12 - (i % 2) * 2, 3, kibble);
  g.fillEllipse(x, floorY - 6, 15, 7, bowl);
  g.fillRect(x - 15, floorY - 12, 31, 6, bowl);
  g.fillEllipse(x, floorY - 12, 15, 3, rim);
  if (fill > 0) g.fillEllipse(x, floorY - 13, 11, 2, kibble);
}
