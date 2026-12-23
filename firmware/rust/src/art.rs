//! Vector art from Arduino art.cpp: the cat and small icons.

use crate::gfx::Gfx;
use crate::math::{ceilf, cosf, fabsf, floorf, roundf, sinf, sqrtf};
use crate::pet::{BellyType, EarType, Outfit};

pub const fn rgb(r: u8, g: u8, b: u8) -> u16 {
    (((r & 0xF8) as u16) << 8) | (((g & 0xFC) as u16) << 3) | (b >> 3) as u16
}

pub mod pal {
    use super::rgb;
    pub const INK: u16 = rgb(40, 34, 48);
    pub const WHITE: u16 = rgb(255, 255, 255);
    pub const PAPER: u16 = rgb(255, 248, 238);
    pub const PINK: u16 = rgb(255, 150, 170);
    pub const BLUSH: u16 = rgb(255, 180, 190);
    pub const RED: u16 = rgb(235, 70, 80);
    pub const YELLOW: u16 = rgb(250, 200, 60);
    pub const BLUE: u16 = rgb(80, 150, 240);
    pub const EYE: u16 = rgb(120, 200, 90);
    pub const FUR_OK: u16 = rgb(247, 160, 70);
    pub const STRIPE_OK: u16 = rgb(205, 110, 40);
    pub const BELLY: u16 = rgb(255, 238, 215);
}

pub const PI: f32 = core::f32::consts::PI;

/// lroundf as the Arduino code uses it.
pub fn lround(v: f32) -> i32 {
    roundf(v) as i32
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Eyes {
    Open,
    Closed,
    Happy,
    Sad,
    /// Lids slanting down to the nose.
    Grumpy,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Markings {
    Tabby,
    Solid,
    Tuxedo,
    Calico,
    Point,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mouth {
    Smile,
    Neutral,
    Frown,
    Open,
}

#[derive(Clone, Copy, Debug)]
pub struct CatPose {
    pub scale: f32,
    pub fur: u16,
    pub stripe: u16,
    pub iris: u16,
    pub belly: u16,
    pub belly_type: BellyType,
    pub ears: EarType,
    pub markings: Markings,
    pub head_width: f32,
    pub torso_width: f32,
    pub torso_height: f32,
    pub eye_width: f32,
    pub eye_height: f32,
    pub fluffy: bool,
    pub eyes: Eyes,
    pub eating: f32,
    pub mouth: Mouth,
    pub look: i8,
    pub tail: f32,
    pub breathe: u8,
    pub blush: bool,
    /// Bit per `Outfit`.
    pub worn: u16,
    pub cone: bool,
    pub scratch: f32,
    pub scratch_phase: f32,
    pub scratch_target: f32,
    pub dark: f32,
}

impl Default for CatPose {
    fn default() -> Self {
        Self {
            scale: 1.0,
            fur: pal::FUR_OK,
            stripe: pal::STRIPE_OK,
            iris: pal::EYE,
            belly: pal::BELLY,
            belly_type: BellyType::Bib,
            ears: EarType::Pointed,
            markings: Markings::Tabby,
            head_width: 33.0,
            torso_width: 28.0,
            torso_height: 24.0,
            eye_width: 7.0,
            eye_height: 9.0,
            fluffy: false,
            eyes: Eyes::Open,
            eating: 0.0,
            mouth: Mouth::Smile,
            look: 0,
            tail: 0.0,
            breathe: 0,
            blush: false,
            worn: 0,
            cone: false,
            scratch: 0.0,
            scratch_phase: 0.0,
            scratch_target: 0.0,
            dark: 0.0,
        }
    }
}

/// Anti-aliased line of radius r that only touches pixels inside the clip.
#[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
#[inline(never)]
pub fn wide_line(g: &mut Gfx, ax: i32, ay: i32, mut bx: i32, by: i32, r: f32, color: u16) {
    let (cx, cy, cw, ch) = g.clip_rect();
    let x0 = cx.max(floorf(ax.min(bx) as f32 - r) as i32);
    let x1 = (cx + cw - 1).min(ceilf(ax.max(bx) as f32 + r) as i32);
    let y0 = cy.max(floorf(ay.min(by) as f32 - r) as i32);
    let y1 = (cy + ch - 1).min(ceilf(ay.max(by) as f32 + r) as i32);
    if x0 > x1 || y0 > y1 {
        return;
    }
    if ax == bx && ay == by {
        bx += 1;
    }
    let dx = (bx - ax) as f32;
    let dy = (by - ay) as f32;
    let length2 = dx * dx + dy * dy;
    let inv_length2 = 1.0 / length2;
    let edge = r + 0.5;
    let outer = edge - 1.0 / 32.0;
    let inner = edge - (1.0 - 1.0 / 32.0);
    let outer2 = outer * outer;
    let inner2 = inner * inner;
    // Only antialiased edge pixels need the square root. Keep a small
    // tolerance around thresholds so rounding retains the original shades.
    let tolerance = 0.00001 * (outer2 + 1.0);
    let outer_cross2 = (outer2 + tolerance) * length2;
    let inner_cross2 = (inner2 - tolerance) * length2;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let px = (x - ax) as f32;
            let py = (y - ay) as f32;
            let projection = px * dx + py * dy;
            if projection > 0.0 && projection < length2 {
                let cross = px * dy - py * dx;
                let cross2 = cross * cross;
                if outer >= 0.0 && cross2 > outer_cross2 {
                    continue;
                }
                if inner > 0.0 && cross2 < inner_cross2 {
                    g.draw_pixel(x, y, color);
                    continue;
                }
            }
            // End-cap pixels clamp to an endpoint without a division.
            let t = if projection <= 0.0 {
                0.0
            } else if projection >= length2 {
                1.0
            } else {
                projection * inv_length2
            };
            let ex = px - dx * t;
            let ey = py - dy * t;
            let distance2 = ex * ex + ey * ey;
            if outer >= 0.0 && distance2 > outer2 + tolerance {
                continue;
            }
            if inner > 0.0 && distance2 < inner2 - tolerance {
                g.draw_pixel(x, y, color);
                continue;
            }
            let alpha = edge - sqrtf(distance2);
            if alpha <= 1.0 / 32.0 {
                continue;
            }
            if alpha > 1.0 - 1.0 / 32.0 {
                g.draw_pixel(x, y, color);
            } else {
                g.fill_rect_alpha(x, y, 1, 1, (alpha * 255.0) as u8, color);
            }
        }
    }
}

/// Maps cat-space coordinates (origin between the paws, 1 unit = 1 px for an adult) to the screen.
#[derive(Clone, Copy)]
struct Painter {
    cx: i32,
    fy: i32,
    s: f32,
    dark: f32,
}

impl Painter {
    // Blend toward night blue.
    fn tone(&self, c: u16) -> u16 {
        if self.dark <= 0.0 {
            return c;
        }
        let d = self.dark;
        let r = lround((c >> 11) as f32 * (1.0 - d) + 4.0 * d);
        let gr = lround(((c >> 5) & 63) as f32 * (1.0 - d) + 10.0 * d);
        let b = lround((c & 31) as f32 * (1.0 - d) + 10.0 * d);
        ((r << 11) | (gr << 5) | b) as u16
    }
    fn x(&self, dx: f32) -> i32 {
        self.cx + lround(dx * self.s)
    }
    fn y(&self, dy: f32) -> i32 {
        self.fy + lround(dy * self.s)
    }
    fn r(&self, r: f32) -> i32 {
        1.max(lround(r * self.s))
    }
    fn ellipse(&self, g: &mut Gfx, x: f32, y: f32, rx: f32, ry: f32, c: u16) {
        g.fill_ellipse(self.x(x), self.y(y), self.r(rx), self.r(ry), self.tone(c));
    }
    fn circle(&self, g: &mut Gfx, x: f32, y: f32, r: f32, c: u16) {
        g.fill_circle(self.x(x), self.y(y), self.r(r), self.tone(c));
    }
    #[allow(clippy::too_many_arguments)]
    fn tri(&self, g: &mut Gfx, x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32, c: u16) {
        g.fill_triangle(
            self.x(x0),
            self.y(y0),
            self.x(x1),
            self.y(y1),
            self.x(x2),
            self.y(y2),
            self.tone(c),
        );
    }
    #[allow(clippy::too_many_arguments)]
    fn line(&self, g: &mut Gfx, x0: f32, y0: f32, x1: f32, y1: f32, w: f32, c: u16) {
        wide_line(
            g,
            self.x(x0),
            self.y(y0),
            self.x(x1),
            self.y(y1),
            0.5f32.max(w * self.s),
            self.tone(c),
        );
    }
    // Arc stroke; angles in degrees, 0 = right, clockwise
    #[allow(clippy::too_many_arguments)]
    fn arc(&self, g: &mut Gfx, x: f32, y: f32, r: f32, w: f32, a0: f32, a1: f32, c: u16) {
        let rr = self.r(r);
        let inner = 0.max(rr - 1.max((w * self.s + 0.5) as i32));
        g.fill_arc(self.x(x), self.y(y), rr, inner, a0, a1, self.tone(c));
    }
}

fn draw_eye(g: &mut Gfx, p: &Painter, ex: f32, ey: f32, pose: &CatPose) {
    match pose.eyes {
        Eyes::Open | Eyes::Sad | Eyes::Grumpy => {
            let lx = pose.look as f32 / 0.5f32.max(p.s);
            let ry = pose.eye_height - if pose.eyes == Eyes::Sad { 2.0 } else { 0.0 };
            p.ellipse(g, ex + lx, ey, pose.eye_width, ry, pose.iris);
            p.ellipse(
                g,
                ex + lx,
                ey + 1.0,
                pose.eye_width * 0.57,
                ry - 2.0,
                pal::INK,
            );
            if pose.eyes == Eyes::Grumpy {
                let side = ex.signum();
                let (outer, inner) = (ex + side * 8.0, ex - side * 7.0);
                p.line(g, outer, ey - 9.0, inner, ey - 4.5, 6.0, pose.fur);
                p.line(g, outer, ey - 6.0, inner, ey - 1.0, 2.2, pal::INK);
            } else {
                p.circle(g, ex + lx - 2.0, ey - 3.0, 2.0, pal::WHITE);
            }
        }
        Eyes::Closed => p.arc(g, ex, ey - 2.0, 7.0, 2.2, 20.0, 160.0, pal::INK),
        Eyes::Happy => p.arc(g, ex, ey + 4.0, 7.0, 2.2, 200.0, 340.0, pal::INK),
    }
}

fn draw_mouth(g: &mut Gfx, p: &Painter, y: f32, m: Mouth) {
    match m {
        Mouth::Smile => {
            p.arc(g, -3.5, y, 3.5, 1.6, 0.0, 180.0, pal::INK);
            p.arc(g, 3.5, y, 3.5, 1.6, 0.0, 180.0, pal::INK);
        }
        Mouth::Neutral => p.line(g, -3.0, y + 2.0, 3.0, y + 2.0, 1.2, pal::INK),
        Mouth::Frown => p.arc(g, 0.0, y + 6.0, 4.0, 1.6, 200.0, 340.0, pal::INK),
        Mouth::Open => {
            p.ellipse(g, 0.0, y + 3.0, 4.0, 4.0, pal::INK);
            p.ellipse(g, 0.0, y + 5.0, 2.5, 2.0, pal::PINK);
        }
    }
}

fn draw_whiskers(g: &mut Gfx, p: &Painter, y: f32) {
    for side in [-1.0f32, 1.0] {
        p.line(g, side * 18.0, y - 3.0, side * 42.0, y - 7.0, 0.8, pal::INK);
        p.line(g, side * 18.0, y, side * 43.0, y + 1.0, 0.8, pal::INK);
        p.line(g, side * 18.0, y + 3.0, side * 40.0, y + 9.0, 0.8, pal::INK);
    }
}

fn draw_cat_head(g: &mut Gfx, p: &Painter, hy: f32, pose: &CatPose) {
    let hw = pose.head_width;
    for side in [-1.0f32, 1.0] {
        let ear_x = hw - 6.0;
        let tip = if pose.markings == Markings::Point
            || (pose.markings == Markings::Calico && side < 0.0)
        {
            pose.stripe
        } else {
            pose.fur
        };
        match pose.ears {
            EarType::Round => {
                let crown = ear_x - 3.0;
                // A broad, tapered base keeps the rounded tip connected to the head.
                p.circle(g, side * crown, hy - 34.0, 5.0, tip);
                p.tri(
                    g,
                    side * (crown - 4.0),
                    hy - 37.0,
                    side * (crown + 4.0),
                    hy - 36.0,
                    side * (hw - 1.0),
                    hy - 10.0,
                    tip,
                );
                p.tri(
                    g,
                    side * (crown - 4.0),
                    hy - 37.0,
                    side * (hw - 1.0),
                    hy - 10.0,
                    side * 8.0,
                    hy - 21.0,
                    tip,
                );
                p.circle(g, side * (crown - 1.0), hy - 33.0, 2.0, pal::PINK);
                p.tri(
                    g,
                    side * (crown - 2.0),
                    hy - 34.0,
                    side * (crown + 2.0),
                    hy - 33.0,
                    side * (ear_x + 1.0),
                    hy - 16.0,
                    pal::PINK,
                );
                p.tri(
                    g,
                    side * (crown - 2.0),
                    hy - 34.0,
                    side * (ear_x + 1.0),
                    hy - 16.0,
                    side * 14.0,
                    hy - 22.0,
                    pal::PINK,
                );
            }
            EarType::Folded => p.ellipse(g, side * (ear_x - 2.0), hy - 24.0, 10.0, 7.0, tip),
            _ => {
                let height = if pose.ears == EarType::Tall {
                    48.0
                } else {
                    38.0
                };
                p.tri(
                    g,
                    side * (hw - 2.0),
                    hy - 6.0,
                    side * ear_x,
                    hy - height,
                    side * 7.0,
                    hy - 24.0,
                    tip,
                );
                p.tri(
                    g,
                    side * (ear_x - 2.0),
                    hy - 11.0,
                    side * (ear_x - 3.0),
                    hy - height + 7.0,
                    side * 12.0,
                    hy - 22.0,
                    pal::PINK,
                );
            }
        }
    }
    p.ellipse(g, 0.0, hy, hw, 27.0, pose.fur);
    if pose.ears == EarType::Folded {
        for side in [-1.0f32, 1.0] {
            let fold = hw - 8.0;
            let flap = if pose.markings == Markings::Point
                || (pose.markings == Markings::Calico && side < 0.0)
            {
                pose.stripe
            } else {
                pose.fur
            };
            p.tri(
                g,
                side * (fold - 10.0),
                hy - 27.0,
                side * (fold + 7.0),
                hy - 26.0,
                side * (fold + 3.0),
                hy - 14.0,
                pose.stripe,
            );
            p.tri(
                g,
                side * (fold - 9.0),
                hy - 27.0,
                side * (fold + 6.0),
                hy - 26.0,
                side * (fold + 2.0),
                hy - 16.0,
                flap,
            );
            p.line(
                g,
                side * (fold - 6.0),
                hy - 24.0,
                side * (fold + 1.0),
                hy - 20.0,
                1.4,
                pose.stripe,
            );
        }
    }
    for side in [-1.0f32, 1.0] {
        if pose.fluffy || pose.markings == Markings::Tabby {
            p.tri(
                g,
                side * (hw - 3.0),
                hy + 2.0,
                side * (hw + 7.0),
                hy + 9.0,
                side * (hw - 5.0),
                hy + 13.0,
                pose.fur,
            );
            if pose.fluffy {
                p.tri(
                    g,
                    side * (hw - 8.0),
                    hy + 8.0,
                    side * (hw + 4.0),
                    hy + 17.0,
                    side * (hw - 9.0),
                    hy + 21.0,
                    pose.fur,
                );
            }
        }
    }
    match pose.markings {
        Markings::Tabby => {
            p.line(g, -8.0, hy - 26.0, -6.0, hy - 18.0, 2.0, pose.stripe);
            p.line(g, 0.0, hy - 27.0, 0.0, hy - 19.0, 2.0, pose.stripe);
            p.line(g, 8.0, hy - 26.0, 6.0, hy - 18.0, 2.0, pose.stripe);
        }
        Markings::Tuxedo => {
            p.ellipse(g, 0.0, hy + 11.0, 21.0, 14.0, pal::PAPER);
            p.tri(
                g,
                -3.0,
                hy - 14.0,
                -8.0,
                hy + 6.0,
                9.0,
                hy + 6.0,
                pal::PAPER,
            );
        }
        Markings::Calico => {
            p.ellipse(g, -12.0, hy - 10.0, 14.0, 13.0, pose.stripe);
            p.ellipse(g, 15.0, hy - 10.0, 11.0, 11.0, rgb(69, 57, 62));
        }
        Markings::Point => p.ellipse(g, 0.0, hy + 1.0, 23.0, 20.0, pose.stripe),
        Markings::Solid => {}
    }

    draw_eye(g, p, -13.0, hy - 2.0, pose);
    draw_eye(g, p, 13.0, hy - 2.0, pose);

    if pose.blush {
        p.ellipse(g, -22.0, hy + 8.0, 6.0, 3.0, pal::BLUSH);
        p.ellipse(g, 22.0, hy + 8.0, 6.0, 3.0, pal::BLUSH);
    }

    p.tri(g, -4.0, hy + 5.0, 4.0, hy + 5.0, 0.0, hy + 9.0, pal::PINK);
    draw_mouth(g, p, hy + 9.0, pose.mouth);
    draw_whiskers(g, p, hy + 8.0);
}

/// (cx, floor_y) is the point between the front paws, on the floor.
pub fn draw_cat_sitting(g: &mut Gfx, cx: i32, floor_y: i32, pose: &CatPose) {
    draw_cat_pose(g, cx, floor_y, pose, 0.0, 0.0, 0.0, 1, 0.0, 0.0, false);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_cat_pose(
    g: &mut Gfx,
    cx: i32,
    floor_y: i32,
    pose: &CatPose,
    settle: f32,
    roll: f32,
    walk: f32,
    direction: i32,
    phase: f32,
    reach: f32,
    reach_up: bool,
) {
    // Well clear of raised paws, tail and hats.
    if g.misses(
        floor_y - lround(110.0 * pose.scale),
        floor_y + lround(25.0 * pose.scale),
    ) {
        return;
    }
    let p = Painter {
        cx,
        fy: floor_y,
        s: pose.scale,
        dark: pose.dark,
    };
    let stretch = settle * roll;
    let breath = pose.breathe as f32 * 0.5;
    let d = direction as f32;
    let stride = sinf(phase);
    let bob = fabsf(stride) * 3.0 * walk;
    let scratch = pose.scratch;
    let scratch_side = if pose.scratch_target < 0.0 { -1.0 } else { 1.0 };
    let body_x = settle * 8.0 - 5.0 * d * walk + scratch * scratch_side * 7.0;
    let crouch = 0.0f32.max(-reach);
    let extension = 0.0f32.max(reach);
    let body_y = -24.0 + breath + 8.0 * settle + 4.0 * stretch - 6.0 * walk - bob + 9.0 * crouch
        - 8.0 * scratch;
    let body_w = pose.torso_width + 11.0 * settle + 7.0 * stretch + 3.0 * walk + 5.0 * extension
        - 8.0 * scratch;
    let body_h =
        pose.torso_height + breath - 8.0 * settle - 4.0 * stretch - 8.0 * walk - 5.0 * crouch
            + 9.0 * scratch;

    // Same tail curve through sitting, walking and sleep.
    let tail_root = 20.0 + settle * 10.0;
    let tail_bend = 54.0 - 2.0 * stretch;
    let tail_tip = 44.0 + pose.tail * 12.0 * (1.0 - settle) - 16.0 * settle + 26.0 * stretch;
    for i in 0..=16 {
        let t = i as f32 / 16.0;
        let u = 1.0 - t;
        let x0 = tail_root * (1.0 - walk) - 25.0 * d * walk;
        let x1 = tail_bend * (1.0 - walk) - 42.0 * d * walk;
        let x2 = tail_tip * (1.0 - walk) - 46.0 * d * walk;
        let x = u * u * x0 + 2.0 * u * t * x1 + t * t * x2;
        let y = u * u * (-8.0 - 26.0 * walk)
            + 2.0 * u * t * (-12.0 - 35.0 * walk)
            + t * t * (-58.0 + 53.0 * settle);
        p.circle(
            g,
            x,
            y,
            6.0 - 2.0 * t,
            if i > 12 { pose.stripe } else { pose.fur },
        );
    }

    // Hip and shoulder follow the torso. The paired legs counterstep and bend at the joints.
    let gait = walk.max(extension);
    let draw_legs = |g: &mut Gfx, depth: i32| {
        if gait < 0.1 {
            return;
        }
        for side in [-1i32, 1] {
            let sf = side as f32;
            let rest_x = sf * 11.0 - 12.0 * settle + 19.0 * sf * stretch;
            let anchor_x =
                body_x + rest_x * (1.0 - gait) + (if side < 0 { -21.0 } else { 15.0 }) * d * gait;
            let step = (depth * side) as f32 * stride;
            let stretch_x = extension
                * if side > 0 {
                    if reach_up { 5.0 } else { 15.0 }
                } else {
                    -9.0
                };
            let step_x = anchor_x + d * (step * 10.0 * walk + stretch_x);
            let paw_x =
                rest_x * (1.0 - gait) + (step_x + if depth < 0 { 4.0 * d } else { 0.0 }) * gait;
            let paw_y = -4.0
                - 0.0f32.max(step) * 6.0 * walk
                - (if depth < 0 { 4.0 * gait } else { 0.0 })
                - extension
                    * if side > 0 {
                        if reach_up { 33.0 } else { 9.0 }
                    } else {
                        4.0
                    };
            let anchor_y = body_y + body_h * if depth < 0 { 0.26 } else { 0.5 };
            let knee_x = (anchor_x + paw_x) * 0.5 - d * sf * 3.0 * gait;
            let knee_y = (anchor_y + paw_y) * 0.5;
            let width = if depth < 0 { 5.0 } else { 8.0 };
            let fur = if depth < 0 { pose.stripe } else { pose.fur };
            p.line(g, anchor_x, anchor_y, knee_x, knee_y, width * gait, fur);
            p.line(g, knee_x, knee_y, paw_x, paw_y, width * gait, fur);
            p.ellipse(
                g,
                paw_x,
                paw_y,
                (if depth < 0 { 4.0 } else { 5.0 }) * gait,
                4.0 * gait,
                fur,
            );
        }
    };
    draw_legs(g, -1);
    p.ellipse(g, body_x, body_y, body_w, body_h, pose.fur);
    if pose.markings == Markings::Calico {
        p.ellipse(
            g,
            body_x - body_w * 0.4,
            body_y - body_h * 0.25,
            body_w * 0.38,
            body_h * 0.58,
            pose.stripe,
        );
        p.ellipse(
            g,
            body_x + body_w * 0.48,
            body_y - body_h * 0.35,
            body_w * 0.32,
            body_h * 0.42,
            rgb(69, 57, 62),
        );
    }
    if pose.markings == Markings::Tabby {
        for side in [-1.0f32, 1.0] {
            for i in 0..3 {
                let i = i as f32;
                let flank = settle.max(walk);
                let resting_x = side * 0.86;
                let resting_y = -0.45 + 0.33 * i;
                let back_x = side * (0.15 + 0.23 * i);
                let back_y = -sqrtf(1.0 - back_x * back_x) + 0.12;
                let x = body_x + (resting_x * (1.0 - flank) + back_x * flank) * body_w;
                let y = body_y + (resting_y * (1.0 - flank) + back_y * flank) * body_h;
                let tip_x = x - side * (8.0 - 5.0 * flank) + d * walk * 2.0;
                let tip_y = y + 2.0 + 5.0 * flank;
                p.tri(
                    g,
                    x - flank * 2.2,
                    y - (1.0 - flank),
                    x + flank * 2.2,
                    y + (1.0 - flank),
                    tip_x,
                    tip_y,
                    pose.stripe,
                );
                if flank < 0.5 {
                    p.line(g, x, y, tip_x, tip_y, 1.8 - 1.4 * flank, pose.stripe);
                }
            }
        }
    }
    if pose.belly_type == BellyType::Round {
        let belly_w = (16.0 - 9.0 * settle + 8.0 * stretch + 3.0 * walk) * pose.torso_width / 28.0;
        let belly_h =
            (15.0 - 13.0 * settle + 3.0 * stretch - 9.0 * walk) * pose.torso_height / 24.0;
        let belly_y =
            (body_y + 4.0 + 7.0 * settle + 4.0 * walk).min(body_y + body_h - belly_h - 1.0);
        p.ellipse(
            g,
            body_x + 4.0 * stretch,
            belly_y,
            belly_w,
            belly_h,
            pose.belly,
        );
    } else if pose.belly_type == BellyType::Bib || pose.belly_type == BellyType::Spotted {
        let patch_x = body_x + 4.0 * stretch;
        let patch_y = body_y + body_h * (0.18 + 0.43 * settle);
        let h = body_h * (0.65 - 0.31 * settle.max(walk));
        let w = body_w * (0.55 - 0.22 * settle + 0.12 * stretch);
        if pose.belly_type == BellyType::Bib {
            p.ellipse(g, patch_x, patch_y - h * 0.20, w * 0.78, h, pose.belly);
            p.ellipse(
                g,
                patch_x + w * 0.12,
                patch_y + h * 0.30,
                w,
                h * 0.58,
                pose.belly,
            );
        } else {
            p.ellipse(
                g,
                patch_x - w * 0.63,
                patch_y - h * 0.33,
                w * 0.35,
                h * 0.40,
                pose.belly,
            );
            p.ellipse(
                g,
                patch_x + w * 0.50,
                patch_y - h * 0.42,
                w * 0.25,
                h * 0.37,
                pose.belly,
            );
            p.ellipse(
                g,
                patch_x - w * 0.05,
                patch_y + h * 0.42,
                w * 0.30,
                h * 0.29,
                pose.belly,
            );
        }
    }
    let wears = |item: Outfit| pose.worn & (1 << item as u16) != 0;
    // Body clothes hug the torso under the front legs, in every pose.
    if wears(Outfit::Vest) {
        p.ellipse(
            g,
            body_x,
            body_y - body_h * 0.15,
            body_w * 0.81,
            body_h * 0.75,
            rgb(55, 136, 109),
        );
        p.line(
            g,
            body_x,
            body_y - body_h * 0.35,
            body_x,
            body_y + body_h * 0.45,
            2.0,
            rgb(183, 219, 159),
        );
    }
    if wears(Outfit::Raincoat) {
        let (coat, seam) = (rgb(250, 202, 62), rgb(206, 148, 28));
        p.ellipse(
            g,
            body_x,
            body_y - body_h * 0.05,
            body_w * 0.94,
            body_h * 0.92,
            seam,
        );
        p.ellipse(
            g,
            body_x,
            body_y - body_h * 0.10,
            body_w * 0.90,
            body_h * 0.88,
            coat,
        );
        p.line(
            g,
            body_x,
            body_y - body_h * 0.45,
            body_x,
            body_y + body_h * 0.72,
            1.4,
            seam,
        );
        for y in [0.0f32, 0.38] {
            p.circle(g, body_x + 5.0, body_y + body_h * y, 1.8, rgb(70, 110, 170));
        }
    }
    if wears(Outfit::Sweater) {
        // Stripes follow the torso's outline, so they stay inside it when the cat lies down or walks.
        let (red, cream) = (rgb(206, 84, 92), rgb(250, 236, 214));
        p.ellipse(
            g,
            body_x,
            body_y - body_h * 0.05,
            body_w * 0.92,
            body_h * 0.90,
            red,
        );
        for y in [-0.42f32, -0.02, 0.38] {
            let half = body_w * 0.92 * sqrtf(1.0 - (y / 0.90) * (y / 0.90)) - 3.0;
            let y = body_y + body_h * (y - 0.05);
            p.line(g, body_x - half, y, body_x + half, y, 2.2, cream);
        }
    }
    draw_legs(g, 1);

    if gait < 0.8 {
        for side in [-1.0f32, 1.0] {
            let paw_x =
                side * 11.0 - 12.0 * settle + 19.0 * side * stretch - scratch_side * 6.0 * scratch;
            p.ellipse(
                g,
                paw_x,
                -4.0,
                (8.0 + 4.0 * stretch) * (1.0 - gait),
                5.0 * (1.0 - gait),
                pose.fur,
            );
            if gait < 0.4 {
                p.line(g, paw_x, -6.0, paw_x, -1.0, 0.8, pose.stripe);
            }
        }
    }

    let mut face = *pose;
    if settle >= 0.30 {
        face.eyes = Eyes::Closed;
    }
    if settle >= 0.65 {
        face.mouth = Mouth::Neutral;
    }
    face.look = lround(face.look as f32 * (1.0 - walk) + (3 * direction) as f32 * walk) as i8;
    let head_scale = 1.0 - 0.30 * settle;
    let head_x = -24.0 * settle - 9.0 * stretch
        + d * (14.0 * walk + (if reach_up { 3.0 } else { 10.0 }) * extension)
        + scratch_side * 10.0 * scratch
        + 23.0 * pose.eating;
    let head = Painter {
        cx: p.x(head_x),
        fy: floor_y,
        s: pose.scale * head_scale,
        dark: pose.dark,
    };
    let head_y = (-60.0 + pose.breathe as f32 * 0.3 + 38.0 * settle + 4.0 * stretch + 4.0 * walk
        - bob
        + 13.0 * crouch
        - (if reach_up { 8.0 * extension } else { 0.0 })
        - 12.0 * scratch
        + 26.0 * fabsf(pose.eating))
        / head_scale;
    if pose.cone {
        draw_cone(g, &head, head_y);
    }
    draw_cat_head(g, &head, head_y, &face);
    if scratch > 0.0 {
        for paw in [-1i32, 1] {
            let pf = paw as f32;
            let stroke = sinf(pose.scratch_phase + pf * PI / 2.0);
            let shoulder_x = body_x + scratch_side * (11.0 + 2.0 * pf);
            let shoulder_y = body_y - 8.0 + 5.0 * pf;
            let reach_x = pose.scratch_target - scratch_side * if paw < 0 { 1.0 } else { 3.0 };
            let paw_x = shoulder_x + (reach_x - shoulder_x) * scratch;
            let paw_y = -5.0 + (-38.0 + 9.0 * stroke + pf * 3.0) * scratch;
            let fur = if paw < 0 { pose.stripe } else { pose.fur };
            let elbow_x = shoulder_x + (paw_x - shoulder_x) * 0.48;
            let elbow_y = (shoulder_y + paw_y) / 2.0 + 6.0;
            p.line(
                g,
                shoulder_x,
                shoulder_y,
                elbow_x,
                elbow_y,
                8.0 * scratch,
                fur,
            );
            p.line(g, elbow_x, elbow_y, paw_x, paw_y, 7.0 * scratch, fur);
            p.ellipse(g, paw_x, paw_y, 4.0 * scratch, 3.0 * scratch, fur);
        }
    }
    let x = head_x;
    let y = (-7.0f32).min((head_y + 27.0) * head_scale + 2.0);
    if wears(Outfit::Bandana) {
        p.line(g, x - 13.0, y, x + 13.0, y, 4.0, rgb(57, 144, 166));
        p.tri(
            g,
            x - 9.0,
            y,
            x + 9.0,
            y,
            x + 2.0,
            y + 10.0,
            rgb(74, 177, 192),
        );
        p.circle(g, x + 1.0, y + 4.0, 1.1, pal::PAPER);
    }
    if wears(Outfit::Bow) {
        p.tri(
            g,
            x,
            y,
            x - 9.0,
            y - 5.0,
            x - 9.0,
            y + 5.0,
            rgb(197, 65, 117),
        );
        p.tri(
            g,
            x,
            y,
            x + 9.0,
            y - 5.0,
            x + 9.0,
            y + 5.0,
            rgb(197, 65, 117),
        );
        p.circle(g, x, y, 2.4, rgb(246, 130, 169));
    }
    if wears(Outfit::Scarf) {
        p.line(g, x - 16.0, y, x + 16.0, y, 7.0, rgb(199, 58, 65));
        p.line(g, x + 9.0, y, x + 15.0, y + 13.0, 7.0, rgb(199, 58, 65));
        p.line(g, x + 11.0, y + 10.0, x + 18.0, y + 8.0, 2.0, pal::PAPER);
    }
    if wears(Outfit::Bell) {
        p.line(g, x - 14.0, y, x + 14.0, y, 4.0, rgb(107, 77, 151));
        p.circle(g, x, y + 5.0, 6.0, rgb(222, 156, 44));
        p.circle(g, x - 1.0, y + 3.0, 3.0, pal::YELLOW);
        p.line(g, x - 2.0, y + 7.0, x + 2.0, y + 7.0, 1.0, pal::INK);
    }
    if pose.cone {
        return; // no hat fits a cone
    }
    if wears(Outfit::Cap) {
        head.ellipse(g, 0.0, head_y - 28.0, 18.0, 9.0, rgb(122, 84, 157));
        head.line(
            g,
            -19.0,
            head_y - 24.0,
            19.0,
            head_y - 24.0,
            5.0,
            rgb(189, 136, 202),
        );
        head.circle(g, 1.0, head_y - 38.0, 5.0, pal::PAPER);
    }
    let (gold, bronze, red) = (rgb(250, 200, 60), rgb(176, 122, 30), rgb(235, 70, 80));
    if wears(Outfit::Crown) {
        head.line(g, -15.0, head_y - 25.0, 15.0, head_y - 25.0, 5.0, bronze);
        for d in [-13.0f32, 0.0, 13.0] {
            head.tri(
                g,
                d - 8.0,
                head_y - 25.0,
                d + 8.0,
                head_y - 25.0,
                d,
                head_y - 43.0,
                gold,
            );
            head.circle(g, d, head_y - 43.0, 2.6, red);
        }
        head.line(g, -15.0, head_y - 26.0, 15.0, head_y - 26.0, 3.0, gold);
    }
    if wears(Outfit::Flower) {
        // Tucked beside one ear.
        let (fx, fy) = (19.0, head_y - 21.0);
        head.ellipse(g, fx + 9.0, fy + 5.0, 6.0, 3.0, rgb(96, 160, 104));
        for i in 0..5 {
            let angle = i as f32 * 2.0 * PI / 5.0 - PI / 2.0;
            head.circle(
                g,
                fx + cosf(angle) * 6.0,
                fy + sinf(angle) * 6.0,
                4.6,
                rgb(250, 150, 176),
            );
        }
        head.circle(g, fx, fy, 3.6, gold);
    }
    if wears(Outfit::PartyHat) {
        head.tri(
            g,
            -14.0,
            head_y - 23.0,
            14.0,
            head_y - 23.0,
            0.0,
            head_y - 53.0,
            rgb(108, 128, 230),
        );
        head.tri(
            g,
            -11.0,
            head_y - 30.0,
            7.5,
            head_y - 38.0,
            10.5,
            head_y - 31.0,
            gold,
        );
        head.line(g, -13.0, head_y - 23.0, 13.0, head_y - 23.0, 2.4, red);
        head.circle(g, 0.0, head_y - 53.0, 4.4, red);
    }
}

/// The vet's collar: a wide rim narrowing to the neck, with a seam and two snaps.
fn draw_cone(g: &mut Gfx, p: &Painter, hy: f32) {
    let (edge, line) = (rgb(92, 126, 156), rgb(158, 190, 214));
    p.ellipse(g, 0.0, hy, 60.0, 53.0, edge);
    p.ellipse(g, 0.0, hy, 57.5, 50.5, rgb(250, 253, 255));
    p.ellipse(g, 0.0, hy, 52.5, 45.0, rgb(206, 228, 242));
    p.ellipse(g, 0.0, hy + 4.0, 45.0, 38.0, rgb(184, 212, 232));
    for (dx, dy) in [
        (-48.0f32, 15.0f32),
        (-34.0, 34.0),
        (34.0, 34.0),
        (48.0, 15.0),
    ] {
        p.line(g, dx * 0.6, hy + 8.0 + dy * 0.5, dx, hy + dy, 0.7, line);
    }
    p.line(g, 8.0, hy + 36.0, 14.0, hy + 47.0, 1.0, edge);
    p.circle(g, 4.0, hy + 40.0, 2.0, rgb(80, 150, 240));
    p.circle(g, 6.0, hy + 46.0, 2.0, rgb(80, 150, 240));
}

#[allow(clippy::too_many_arguments)]
pub fn draw_maze_mouse(g: &mut Gfx, x: i32, y: i32, dx: i32, dy: i32, light: f32, stride: i32) {
    let facing = if dx < 0 { -1 } else { 1 };
    let lift = if stride != 0 { 1 } else { 0 };
    let tint = |r: i32, gg: i32, b: i32| {
        rgb(
            lround(r as f32 * light) as u8,
            lround(gg as f32 * light) as u8,
            lround(b as f32 * light) as u8,
        )
    };
    let outline = tint(47, 41, 59);
    let fur = tint(171, 154, 163);
    let back = tint(215, 196, 199);
    let belly = tint(234, 216, 211);
    let pink = tint(221, 145, 159);
    let xx = |u: i32| x + facing * u;
    let body_y = y - lift + if stride != 0 && dy > 0 { 1 } else { 0 };

    g.draw_line(xx(-4), body_y + 2, xx(-6), body_y + 3 + stride, outline);
    g.draw_line(
        xx(-6),
        body_y + 3 + stride,
        xx(-9),
        body_y + 1 + stride,
        pink,
    );
    g.draw_pixel(xx(-10), body_y + stride, pink);
    g.fill_ellipse(xx(-2), body_y + 1, 5, 4, outline);
    g.fill_ellipse(xx(-2), body_y, 4, 3, fur);
    g.fill_ellipse(xx(-2), body_y - 1, 3, 2, back);
    g.draw_fast_hline(x - 2, body_y + 3, 4, belly);
    g.draw_pixel(xx(-4 + stride), body_y + 5, outline);
    g.draw_pixel(xx(2 - stride), body_y + 4, pink);

    g.fill_circle(xx(3), body_y, 3, outline);
    g.fill_triangle(
        xx(3),
        body_y - 1,
        xx(3),
        body_y + 3,
        xx(8),
        body_y + 2,
        outline,
    );
    g.fill_circle(xx(3), body_y, 2, fur);
    g.fill_triangle(xx(4), body_y, xx(4), body_y + 2, xx(7), body_y + 2, belly);
    g.fill_circle(xx(2), body_y - 3, 3, outline);
    g.fill_circle(xx(2), body_y - 3, 2, fur);
    g.fill_circle(xx(2), body_y - 3, 1, pink);
    g.draw_pixel(xx(5), body_y, outline);
    g.draw_pixel(xx(8), body_y + 2, pink);
}

pub fn draw_heart(g: &mut Gfx, x: i32, y: i32, r: i32, c: u16) {
    let h = 1.max(r / 2);
    g.fill_circle(x - h, y, h + 1, c);
    g.fill_circle(x + h, y, h + 1, c);
    g.fill_triangle(x - r - 1, y + 1, x + r + 1, y + 1, x, y + r + h, c);
}

pub fn draw_fish(g: &mut Gfx, x: i32, y: i32, r: i32, c: u16) {
    g.fill_ellipse(x - r / 4, y, r * 3 / 4, r / 2, c);
    g.fill_triangle(x + r / 3, y, x + r, y - r / 2, x + r, y + r / 2, c);
    g.fill_circle(x - r / 2, y - 1, 1.max(r / 8), pal::WHITE);
}

pub fn draw_round_disk(g: &mut Gfx, x: i32, y: i32, radius: i32, color: u16) {
    // Use the same distance test on both axes for a symmetric pixel silhouette.
    let limit = (2 * radius + 1) * (2 * radius + 1);
    let mut half = radius;
    for dy in 0..=radius {
        while 4 * (half * half + dy * dy) > limit {
            half -= 1;
        }
        g.draw_fast_hline(x - half, y + dy, 2 * half + 1, color);
        if dy != 0 {
            g.draw_fast_hline(x - half, y - dy, 2 * half + 1, color);
        }
    }
}

pub fn draw_ball(g: &mut Gfx, x: i32, y: i32, r: i32, c: u16) {
    draw_round_disk(g, x, y, r, pal::INK);
    draw_round_disk(g, x, y, r - 1, c);
    let inner = r - 1;
    // Opposing white beach-ball panels, clipped to the inner circle.
    for dy in 1..=inner {
        for dx in 1..=inner {
            if dx * dx + dy * dy <= inner * inner && dx <= 2 * dy && dy <= 2 * dx {
                g.draw_pixel(x + dx, y - dy, pal::WHITE);
                g.draw_pixel(x - dx, y + dy, pal::WHITE);
            }
        }
    }
}

pub fn draw_moon(g: &mut Gfx, x: i32, y: i32, r: i32, c: u16, bg: u16) {
    g.fill_circle(x, y, r, c);
    g.fill_circle(x + r / 2, y - r / 3, r - 1, bg);
}

pub fn draw_bowl(g: &mut Gfx, x: i32, floor_y: i32, fill: i32) {
    let bowl = rgb(70, 130, 220);
    let rim = rgb(120, 175, 245);
    let kibble = rgb(170, 100, 50);
    for i in 0..fill * 2 {
        g.fill_circle(
            x - 9 + i * 18 / 1.max(fill * 2 - 1),
            floor_y - 12 - (i % 2) * 2,
            3,
            kibble,
        );
    }
    g.fill_ellipse(x, floor_y - 6, 15, 7, bowl);
    g.fill_rect(x - 15, floor_y - 12, 31, 6, bowl);
    g.fill_ellipse(x, floor_y - 12, 15, 3, rim);
    if fill > 0 {
        g.fill_ellipse(x, floor_y - 13, 11, 2, kibble);
    }
}
