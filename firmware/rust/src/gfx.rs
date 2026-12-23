//! The LovyanGFX 1.3.1 drawing calls the Arduino UI uses, ported line for line so the
//! pixels match. Every shape ends in clipped rectangle fills handed to a [`Sink`].
//! Colors are RGB565 except where LovyanGFX itself works in RGB888 (alpha fills).

use crate::fonts;
use crate::math::{ceilf, cosf, floorf, fmodf, sinf, sqrtf};

/// Where clipped fills go: a strip buffer, or the screen.
pub trait Sink {
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: u16);
    /// LovyanGFX effect_fill_alpha over each pixel; `rgb` is RGB888.
    fn blend(&mut self, x: i32, y: i32, w: i32, h: i32, alpha: u8, rgb: u32);
    /// Big-endian RGB565 rows, `stride` pixels apart, already clipped.
    fn image(&mut self, x: i32, y: i32, w: i32, h: i32, pixels: &[u8], stride: usize);
    /// Sends anything held back to the screen; strips hold nothing.
    fn flush(&mut self) {}
}

/// A W×rows RGB565 big-endian buffer standing for rows `top..top+rows` of a taller canvas.
pub struct Strip<'a> {
    pub pixels: &'a mut [u8],
    pub width: i32,
    pub top: i32,
}

/// Fills big-endian RGB565 pixels using word stores where the slice permits them.
#[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
#[inline(never)]
pub fn fill_pixels(pixels: &mut [u8], color: u16) {
    let pair = color.to_be_bytes();
    if pixels.len() == 2 {
        pixels.copy_from_slice(&pair);
        return;
    }
    // SAFETY: every bit pattern is valid for u32. align_to_mut separates the
    // aligned interior from the byte prefix and suffix.
    let (head, words, tail) = unsafe { pixels.align_to_mut::<u32>() };
    if head.len() % 2 == 0 {
        let pixel = u16::from_ne_bytes(pair) as u32;
        words.fill(pixel | pixel << 16);
        if head.len() == 2 {
            head.copy_from_slice(&pair);
        }
        if tail.len() >= 2 {
            tail[..2].copy_from_slice(&pair);
        }
    } else {
        for pixel in pixels.as_chunks_mut::<2>().0 {
            pixel.copy_from_slice(&pair);
        }
    }
}

impl Sink for Strip<'_> {
    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: u16) {
        if w == self.width {
            let first = ((y - self.top) * w * 2) as usize;
            let len = (w * h * 2) as usize;
            fill_pixels(&mut self.pixels[first..first + len], color);
            return;
        }
        for row in y..y + h {
            let start = (((row - self.top) * self.width + x) * 2) as usize;
            fill_pixels(&mut self.pixels[start..start + w as usize * 2], color);
        }
    }

    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    fn blend(&mut self, x: i32, y: i32, w: i32, h: i32, alpha: u8, rgb: u32) {
        let blend = Blend::new(alpha, rgb);
        for row in y..y + h {
            let start = (((row - self.top) * self.width + x) * 2) as usize;
            for pixel in self.pixels[start..start + w as usize * 2]
                .as_chunks_mut::<2>()
                .0
            {
                let color = blend.apply(u16::from_be_bytes([pixel[0], pixel[1]]));
                pixel.copy_from_slice(&color.to_be_bytes());
            }
        }
    }

    fn image(&mut self, x: i32, y: i32, w: i32, h: i32, pixels: &[u8], stride: usize) {
        for row in 0..h {
            let from = row as usize * stride * 2;
            let to = (((y + row - self.top) * self.width + x) * 2) as usize;
            self.pixels[to..to + w as usize * 2]
                .copy_from_slice(&pixels[from..from + w as usize * 2]);
        }
    }
}

/// effect_fill_alpha: blends in 8-bit channels widened from RGB565, truncates back.
#[derive(Clone, Copy)]
pub struct Blend {
    inv: u32,
    r: u32,
    g: u32,
    b: u32,
}

impl Blend {
    pub fn new(alpha: u8, rgb: u32) -> Self {
        let a = alpha as u32;
        Self {
            inv: 256 - a,
            r: (rgb >> 16 & 255) * (1 + a),
            g: (rgb >> 8 & 255) * (1 + a),
            b: (rgb & 255) * (1 + a),
        }
    }

    pub fn apply(self, dst: u16) -> u16 {
        let (r, g, b) = rgb888(dst);
        color565(
            ((self.r + r as u32 * self.inv) >> 8) as u8,
            ((self.g + g as u32 * self.inv) >> 8) as u8,
            ((self.b + b as u32 * self.inv) >> 8) as u8,
        )
    }
}

pub const fn color565(r: u8, g: u8, b: u8) -> u16 {
    ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3)
}

pub const fn rgb888(c: u16) -> (u8, u8, u8) {
    let r = (c >> 11) as u8;
    let g = (c >> 5 & 63) as u8;
    let b = (c & 31) as u8;
    (
        (r << 3) + (r >> 2),
        (g << 2) + (g >> 4),
        (b << 3) + (b >> 2),
    )
}

#[allow(dead_code)] // the whole LovyanGFX set; the simulator compares each one with the original
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Datum {
    TopLeft = 0,
    TopCenter = 1,
    TopRight = 2,
    MiddleLeft = 4,
    MiddleCenter = 5,
    MiddleRight = 6,
    BottomLeft = 8,
    BottomCenter = 9,
    BottomRight = 10,
    BaselineLeft = 16,
    BaselineCenter = 17,
    BaselineRight = 18,
}

pub struct Glyph {
    pub offset: u16,
    pub width: u8,
    pub height: u8,
    pub advance: u8,
    pub x_offset: i8,
    pub y_offset: i8,
}

pub struct GfxFont {
    pub bitmap: &'static [u8],
    pub glyphs: &'static [Glyph],
    pub first: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Font {
    Font0,
    Font2,
    SansBold9,
    SansBold12,
    SansBold18,
}

/// FontMetrics, as LovyanGFX keeps it while measuring and drawing a string.
#[derive(Clone, Copy, Default)]
struct Metrics {
    width: i32,
    x_advance: i32,
    x_offset: i32,
    height: i32,
    y_offset: i32,
    baseline: i32,
}

impl Font {
    fn gfx(self) -> Option<&'static GfxFont> {
        match self {
            Font::SansBold9 => Some(&fonts::SANS_BOLD_9),
            Font::SansBold12 => Some(&fonts::SANS_BOLD_12),
            Font::SansBold18 => Some(&fonts::SANS_BOLD_18),
            _ => None,
        }
    }

    fn default_metrics(self) -> Metrics {
        match self {
            Font::Font0 => Metrics {
                width: 6,
                x_advance: 6,
                height: 8,
                baseline: 7,
                ..Metrics::default()
            },
            Font::Font2 => Metrics {
                width: 0,
                x_advance: 0,
                height: 16,
                baseline: 13,
                ..Metrics::default()
            },
            _ => {
                let font = self.gfx().unwrap();
                // GFXfont::getDefaultMetric skips the last glyph, as LovyanGFX does.
                let (mut above, mut below) = (0i32, 0i32);
                for glyph in &font.glyphs[..font.glyphs.len() - 1] {
                    let ab = -(glyph.y_offset as i32);
                    above = above.max(ab);
                    below = below.max(glyph.height as i32 - ab);
                }
                Metrics {
                    baseline: above,
                    y_offset: -above,
                    height: above + below,
                    ..Metrics::default()
                }
            }
        }
    }

    /// updateFontMetric; false when the font lacks the character.
    fn update(self, metrics: &mut Metrics, c: u8) -> bool {
        match self {
            Font::Font0 => true,
            Font::Font2 => {
                let index = c.wrapping_sub(0x20);
                let found = index < 0x60;
                let width = fonts::FONT2_WIDTHS[if found { index as usize } else { 0 }] as i32;
                metrics.width = width;
                metrics.x_advance = width;
                found
            }
            _ => {
                let font = self.gfx().unwrap();
                let (glyph, found) = match font.glyph(c) {
                    Some(glyph) => (glyph, true),
                    None => (font.glyph(b' ').unwrap(), false),
                };
                metrics.x_offset = glyph.x_offset as i32;
                metrics.width = glyph.width as i32;
                metrics.x_advance = glyph.advance as i32;
                found
            }
        }
    }
}

impl GfxFont {
    fn glyph(&self, c: u8) -> Option<&Glyph> {
        let index = (c as u16).checked_sub(self.first)? as usize;
        self.glyphs.get(index)
    }
}

/// The drawing state LovyanGFX keeps per canvas: size, clip and text settings.
#[derive(Clone, Copy)]
pub struct Pen {
    pub width: i32,
    pub height: i32,
    clip_l: i32,
    clip_t: i32,
    clip_r: i32,
    clip_b: i32,
    pub font: Font,
    pub datum: Datum,
    pub text_color: u16,
}

impl Pen {
    /// textWidth with the pen's font.
    pub fn text_width(&self, text: &str) -> i32 {
        let mut metrics = self.font.default_metrics();
        text_width(self.font, &mut metrics, text.as_bytes())
    }

    pub const fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            clip_l: 0,
            clip_t: 0,
            clip_r: width - 1,
            clip_b: height - 1,
            font: Font::Font0,
            datum: Datum::TopLeft,
            text_color: 0xffff,
        }
    }
}

pub struct Gfx<'a> {
    pub pen: Pen,
    pub sink: &'a mut dyn Sink,
}

fn adjust_abs(x: &mut i32, w: &mut i32) -> bool {
    if *w < 0 {
        *x += *w;
        *w = -*w;
    }
    *w == 0
}

const LO_ALPHA: f32 = 1.0 / 32.0;
const HI_ALPHA: f32 = 1.0 - LO_ALPHA;
const DEG_TO_RAD: f32 = 0.017453292519943295769236907684886;

fn wedge_line_distance(xpax: f32, ypay: f32, bax: f32, bay: f32, dr: f32) -> f32 {
    let d = (xpax * bax + ypay * bay) / (bax * bax + bay * bay);
    let h = d.clamp(0.0, 1.0);
    let dx = xpax - bax * h;
    let dy = ypay - bay * h;
    sqrtf(dx * dx + dy * dy) + h * dr
}

/// Draws into another canvas enlarged, in one color, or upside down, without a buffer.
struct Effect<'a, 'b> {
    g: &'a mut Gfx<'b>,
    x: i32,
    y: i32,
    scale: i32,
    tint: Option<u16>,
    flip: bool,
}

impl Effect<'_, '_> {
    fn place(&self, x: i32, y: i32, h: i32) -> (i32, i32) {
        let top = if self.flip {
            self.y - y - h
        } else {
            self.y + y * self.scale
        };
        (self.x + x * self.scale, top)
    }
}

impl Sink for Effect<'_, '_> {
    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: u16) {
        let (left, top) = self.place(x, y, h);
        self.g.fill_rect(
            left,
            top,
            w * self.scale,
            h * self.scale,
            self.tint.unwrap_or(color),
        );
    }
    fn blend(&mut self, x: i32, y: i32, w: i32, h: i32, alpha: u8, rgb: u32) {
        let (left, top) = self.place(x, y, h);
        let (w, h) = (w * self.scale, h * self.scale);
        match self.tint {
            Some(tint) => self.g.fill_rect_alpha(left, top, w, h, alpha, tint),
            None => self.g.fill_rect_alpha888(left, top, w, h, alpha, rgb),
        }
    }
    fn image(&mut self, _: i32, _: i32, _: i32, _: i32, _: &[u8], _: usize) {}
}

impl<'a> Gfx<'a> {
    fn effect(
        &mut self,
        effect: (i32, i32, i32),
        tint: Option<u16>,
        flip: bool,
        size: (i32, i32),
        draw: impl FnOnce(&mut Gfx),
    ) {
        let (x, y, scale) = effect;
        let (clip_x, clip_y, clip_w, clip_h) = self.clip_rect();
        let mut pen = Pen::new(size.0, size.1);
        pen.clip_l = ((clip_x - x) / scale).max(0);
        pen.clip_r = ((clip_x + clip_w - 1 - x) / scale).min(size.0 - 1);
        let (top, bottom) = if flip {
            (y - clip_y - clip_h, y - clip_y - 1)
        } else {
            (
                (clip_y - y) / scale,
                (clip_y + clip_h - 1 - y).div_euclid(scale),
            )
        };
        pen.clip_t = top.max(0);
        pen.clip_b = bottom.min(size.1 - 1);
        if pen.clip_l > pen.clip_r || pen.clip_t > pen.clip_b {
            return;
        }
        let mut sink = Effect {
            g: self,
            x,
            y,
            scale,
            tint,
            flip,
        };
        draw(&mut Gfx::new(pen, &mut sink));
    }

    /// A w by h drawing with its top left at x, y, each pixel `scale` wide.
    #[allow(clippy::too_many_arguments)]
    pub fn enlarged(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        scale: i32,
        draw: impl FnOnce(&mut Gfx),
    ) {
        self.effect((x, y, scale), None, false, (w, h), draw);
    }

    /// A w by h drawing with its top left at x, y, all in one color.
    #[allow(clippy::too_many_arguments)]
    pub fn silhouette(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: u16,
        draw: impl FnOnce(&mut Gfx),
    ) {
        self.effect((x, y, 1), Some(color), false, (w, h), draw);
    }

    /// Screen coordinates mirrored around a row.
    pub fn upside_down(&mut self, axis: i32, draw: impl FnOnce(&mut Gfx)) {
        let size = (self.pen.width, 2 * axis);
        self.effect((0, 2 * axis, 1), None, true, size, draw);
    }

    pub fn new(pen: Pen, sink: &'a mut dyn Sink) -> Self {
        Self { pen, sink }
    }

    pub fn set_clip_rect(&mut self, mut x: i32, mut y: i32, mut w: i32, mut h: i32) {
        let p = &mut self.pen;
        if x < 0 {
            w += x;
            x = 0;
        }
        if w > p.width - x {
            w = p.width - x;
        }
        if w < 1 {
            x = 0;
            w = 0;
        }
        p.clip_l = x;
        p.clip_r = x + w - 1;
        if y < 0 {
            h += y;
            y = 0;
        }
        if h > p.height - y {
            h = p.height - y;
        }
        if h < 1 {
            y = 0;
            h = 0;
        }
        p.clip_t = y;
        p.clip_b = y + h - 1;
    }

    pub fn clip_rect(&self) -> (i32, i32, i32, i32) {
        let p = &self.pen;
        (
            p.clip_l,
            p.clip_t,
            p.clip_r - p.clip_l + 1,
            p.clip_b - p.clip_t + 1,
        )
    }

    /// Whether rows top..=bottom are all outside the clip: lets a strip skip whole objects.
    pub fn misses(&self, top: i32, bottom: i32) -> bool {
        bottom < self.pen.clip_t || top > self.pen.clip_b
    }

    pub fn set_font(&mut self, font: Font) {
        self.pen.font = font;
    }

    pub fn set_text_datum(&mut self, datum: Datum) {
        self.pen.datum = datum;
    }

    pub fn set_text_color(&mut self, color: u16) {
        self.pen.text_color = color;
    }

    fn clipping(&self, x: &mut i32, y: &mut i32, w: &mut i32, h: &mut i32) -> bool {
        let p = &self.pen;
        if *x < p.clip_l {
            *w += *x - p.clip_l;
            *x = p.clip_l;
        }
        let cr = p.clip_r + 1 - *x;
        if *w > cr {
            *w = cr;
        }
        if *w < 1 {
            return false;
        }
        if *y < p.clip_t {
            *h += *y - p.clip_t;
            *y = p.clip_t;
        }
        let cb = p.clip_b + 1 - *y;
        if *h > cb {
            *h = cb;
        }
        *h >= 1
    }

    fn write_fill_rect(&mut self, mut x: i32, mut y: i32, mut w: i32, mut h: i32, color: u16) {
        if self.clipping(&mut x, &mut y, &mut w, &mut h) {
            self.sink.fill(x, y, w, h, color);
        }
    }

    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    fn write_fast_vline(&mut self, x: i32, mut y: i32, mut h: i32, color: u16) {
        let p = &self.pen;
        if x < p.clip_l || x > p.clip_r {
            return;
        }
        if y < p.clip_t {
            h += y - p.clip_t;
            y = p.clip_t;
        }
        let cb = p.clip_b + 1 - y;
        if h > cb {
            h = cb;
        }
        if h < 1 {
            return;
        }
        self.sink.fill(x, y, 1, h, color);
    }

    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    fn write_fast_hline(&mut self, mut x: i32, y: i32, mut w: i32, color: u16) {
        let p = &self.pen;
        if y < p.clip_t || y > p.clip_b {
            return;
        }
        if x < p.clip_l {
            w += x - p.clip_l;
            x = p.clip_l;
        }
        let cr = p.clip_r + 1 - x;
        if w > cr {
            w = cr;
        }
        if w < 1 {
            return;
        }
        self.sink.fill(x, y, w, 1, color);
    }

    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    pub fn draw_pixel(&mut self, x: i32, y: i32, color: u16) {
        let p = &self.pen;
        if x >= p.clip_l && x <= p.clip_r && y >= p.clip_t && y <= p.clip_b {
            self.sink.fill(x, y, 1, 1, color);
        }
    }

    pub fn draw_fast_vline(&mut self, x: i32, mut y: i32, mut h: i32, color: u16) {
        adjust_abs(&mut y, &mut h);
        self.write_fast_vline(x, y, h, color);
    }

    pub fn draw_fast_hline(&mut self, mut x: i32, y: i32, mut w: i32, color: u16) {
        adjust_abs(&mut x, &mut w);
        self.write_fast_hline(x, y, w, color);
    }

    pub fn fill_rect(&mut self, mut x: i32, mut y: i32, mut w: i32, mut h: i32, color: u16) {
        adjust_abs(&mut x, &mut w);
        adjust_abs(&mut y, &mut h);
        self.write_fill_rect(x, y, w, h, color);
    }

    pub fn fill_screen(&mut self, color: u16) {
        self.fill_rect(0, 0, self.pen.width, self.pen.height, color);
    }

    pub fn draw_rect(&mut self, mut x: i32, mut y: i32, mut w: i32, mut h: i32, color: u16) {
        if adjust_abs(&mut x, &mut w) || adjust_abs(&mut y, &mut h) {
            return;
        }
        self.write_fast_hline(x, y, w, color);
        h -= 1;
        if h != 0 {
            self.write_fast_hline(x, y + h, w, color);
            h -= 1;
            if h != 0 {
                y += 1;
                self.write_fast_vline(x, y, h, color);
                self.write_fast_vline(x + w - 1, y, h, color);
            }
        }
    }

    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    pub fn fill_circle(&mut self, x: i32, y: i32, r: i32, color: u16) {
        if r >= 0
            && (y.saturating_add(r) < self.pen.clip_t || y.saturating_sub(r) > self.pen.clip_b)
        {
            return;
        }
        self.write_fast_hline(x - r, y, (r << 1) + 1, color);
        self.fill_circle_helper(x, y, r, 3, 0, color);
    }

    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    fn fill_circle_helper(
        &mut self,
        x: i32,
        y: i32,
        mut r: i32,
        corners: u8,
        mut delta: i32,
        color: u16,
    ) {
        if r <= 0 {
            return;
        }
        delta += 1;
        let mut f = 1 - r;
        let mut ddf_y = -(r << 1);
        let mut ddf_x = 1;
        let mut i = 0;
        loop {
            let mut len = 0;
            while f < 0 {
                ddf_x += 2;
                f += ddf_x;
                len += 1;
            }
            i += len;
            ddf_y += 2;
            f += ddf_y;
            if corners & 1 != 0 {
                if len != 0 {
                    self.write_fill_rect(x - r, y + i - len + 1, (r << 1) + delta, len, color);
                }
                self.write_fast_hline(x - i, y + r, (i << 1) + delta, color);
            }
            if corners & 2 != 0 {
                self.write_fast_hline(x - i, y - r, (i << 1) + delta, color);
                if len != 0 {
                    self.write_fill_rect(x - r, y - i, (r << 1) + delta, len, color);
                }
            }
            r -= 1;
            if i >= r {
                break;
            }
        }
    }

    pub fn draw_ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: u16) {
        if ry == 0 {
            self.draw_fast_hline(x - rx, y, (rx << 1) + 1, color);
            return;
        }
        if rx == 0 {
            self.draw_fast_vline(x, y - ry, (ry << 1) + 1, color);
            return;
        }
        if rx < 0 || ry < 0 {
            return;
        }
        // Each strip repeats the draw list. Skip rasterization when no row can land here.
        if y.saturating_add(ry) < self.pen.clip_t || y.saturating_sub(ry) > self.pen.clip_b {
            return;
        }
        let rx2 = rx * rx;
        let ry2 = ry * ry;

        let mut i = -1;
        let mut xt = 0;
        let mut yt = ry;
        let mut s = (ry2 << 1) + rx2 * (1 - (ry << 1));
        loop {
            while s < 0 {
                xt += 1;
                s += ry2 * ((xt << 2) + 2);
            }
            self.write_fast_hline(x - xt, y - yt, xt - i, color);
            self.write_fast_hline(x + i + 1, y - yt, xt - i, color);
            self.write_fast_hline(x + i + 1, y + yt, xt - i, color);
            self.write_fast_hline(x - xt, y + yt, xt - i, color);
            i = xt;
            yt -= 1;
            s -= (yt * rx2) << 2;
            if ry2 * xt > rx2 * yt {
                break;
            }
        }

        i = -1;
        yt = 0;
        xt = rx;
        s = (rx2 << 1) + ry2 * (1 - (rx << 1));
        loop {
            while s < 0 {
                yt += 1;
                s += rx2 * ((yt << 2) + 2);
            }
            self.write_fast_vline(x - xt, y - yt, yt - i, color);
            self.write_fast_vline(x - xt, y + i + 1, yt - i, color);
            self.write_fast_vline(x + xt, y + i + 1, yt - i, color);
            self.write_fast_vline(x + xt, y - yt, yt - i, color);
            i = yt;
            xt -= 1;
            s -= (xt * ry2) << 2;
            if rx2 * yt > ry2 * xt {
                break;
            }
        }
    }

    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    pub fn fill_ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, color: u16) {
        if ry == 0 {
            self.draw_fast_hline(x - rx, y, (rx << 1) + 1, color);
            return;
        }
        if rx == 0 {
            self.draw_fast_vline(x, y - ry, (ry << 1) + 1, color);
            return;
        }
        if rx < 0 || ry < 0 {
            return;
        }
        // Each strip repeats the draw list. Skip rasterization when no row can land here.
        if y.saturating_add(ry) < self.pen.clip_t || y.saturating_sub(ry) > self.pen.clip_b {
            return;
        }
        let rx2 = rx * rx;
        let ry2 = ry * ry;

        self.write_fast_hline(x - rx, y, (rx << 1) + 1, color);
        let mut i = 0;
        let mut yt = 0;
        let mut xt = rx;
        let mut s = (rx2 << 1) + ry2 * (1 - (rx << 1));
        loop {
            while s < 0 {
                yt += 1;
                s += rx2 * ((yt << 2) + 2);
            }
            self.write_fill_rect(x - xt, y - yt, (xt << 1) + 1, yt - i, color);
            self.write_fill_rect(x - xt, y + i + 1, (xt << 1) + 1, yt - i, color);
            i = yt;
            xt -= 1;
            s -= (xt * ry2) << 2;
            if rx2 * yt > ry2 * xt {
                break;
            }
        }

        xt = 0;
        yt = ry;
        s = (ry2 << 1) + rx2 * (1 - (ry << 1));
        loop {
            while s < 0 {
                xt += 1;
                s += ry2 * ((xt << 2) + 2);
            }
            self.write_fast_hline(x - xt, y - yt, (xt << 1) + 1, color);
            self.write_fast_hline(x - xt, y + yt, (xt << 1) + 1, color);
            yt -= 1;
            s -= (yt * rx2) << 2;
            if ry2 * xt > rx2 * yt {
                break;
            }
        }
    }

    pub fn draw_round_rect(
        &mut self,
        mut x: i32,
        mut y: i32,
        mut w: i32,
        mut h: i32,
        mut r: i32,
        color: u16,
    ) {
        if adjust_abs(&mut x, &mut w) || adjust_abs(&mut y, &mut h) {
            return;
        }
        if r >= 0
            && r <= w.min(h) / 2
            && (y > self.pen.clip_b || y.saturating_add(h - 1) < self.pen.clip_t)
        {
            return;
        }
        w -= 1;
        h -= 1;
        let mut len = (r << 1) + 1;
        let y1 = y + h - r;
        let y0 = y + r;
        self.write_fast_vline(x, y0 + 1, h - len, color);
        self.write_fast_vline(x + w, y0 + 1, h - len, color);
        let x1 = x + w - r;
        let x0 = x + r;
        self.write_fast_hline(x0 + 1, y, w - len, color);
        self.write_fast_hline(x0 + 1, y + h, w - len, color);

        let mut f = 1 - r;
        let mut ddf_y = -(r << 1);
        let mut ddf_x = 1;
        len = 0;
        let mut i = 0;
        while i <= r {
            len += 1;
            if f >= 0 {
                self.write_fast_hline(x0 - i, y0 - r, len, color);
                self.write_fast_hline(x0 - i, y1 + r, len, color);
                self.write_fast_hline(x1 + i - len + 1, y1 + r, len, color);
                self.write_fast_hline(x1 + i - len + 1, y0 - r, len, color);
                self.write_fast_vline(x1 + r, y1 + i - len + 1, len, color);
                self.write_fast_vline(x0 - r, y1 + i - len + 1, len, color);
                self.write_fast_vline(x1 + r, y0 - i, len, color);
                self.write_fast_vline(x0 - r, y0 - i, len, color);
                len = 0;
                r -= 1;
                ddf_y += 2;
                f += ddf_y;
            }
            ddf_x += 2;
            f += ddf_x;
            i += 1;
        }
    }

    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    pub fn fill_round_rect(
        &mut self,
        mut x: i32,
        mut y: i32,
        mut w: i32,
        mut h: i32,
        mut r: i32,
        color: u16,
    ) {
        if adjust_abs(&mut x, &mut w) || adjust_abs(&mut y, &mut h) {
            return;
        }
        if r >= 0
            && r <= w.min(h) / 2
            && (y > self.pen.clip_b || y.saturating_add(h - 1) < self.pen.clip_t)
        {
            return;
        }
        let y2 = y + r;
        let y1 = y + h - r - 1;
        let mut ddf_y = -(r << 1);
        let delta = w + ddf_y;
        self.write_fill_rect(x, y2, w, h + ddf_y, color);
        let x0 = x + r;
        let mut f = 1 - r;
        let mut ddf_x = 1;
        let mut len = 0;
        let mut i = 0;
        while i <= r {
            len += 1;
            if f >= 0 {
                self.write_fill_rect(x0 - r, y2 - i, (r << 1) + delta, len, color);
                self.write_fill_rect(x0 - r, y1 + i - len + 1, (r << 1) + delta, len, color);
                if i == r {
                    break;
                }
                len = 0;
                self.write_fast_hline(x0 - i, y1 + r, (i << 1) + delta, color);
                ddf_y += 2;
                f += ddf_y;
                self.write_fast_hline(x0 - i, y2 - r, (i << 1) + delta, color);
                r -= 1;
            }
            ddf_x += 2;
            f += ddf_x;
            i += 1;
        }
    }

    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    pub fn draw_line(&mut self, mut x0: i32, mut y0: i32, mut x1: i32, mut y1: i32, color: u16) {
        let steep = (y1 - y0).abs() > (x1 - x0).abs();
        let p = self.pen;
        let (mut xstart, mut ystart, mut xend, mut yend) = (p.clip_l, p.clip_t, p.clip_r, p.clip_b);
        if steep {
            core::mem::swap(&mut xstart, &mut ystart);
            core::mem::swap(&mut xend, &mut yend);
            core::mem::swap(&mut x0, &mut y0);
            core::mem::swap(&mut x1, &mut y1);
        }
        if x0 > x1 {
            core::mem::swap(&mut x0, &mut x1);
            core::mem::swap(&mut y0, &mut y1);
        }
        if x0 > xend || x1 < xstart {
            return;
        }
        if y0.max(y1) < ystart || y0.min(y1) > yend {
            return;
        }
        xend = x1.min(xend);

        let dy = (y1 - y0).abs();
        let ystep = if y1 > y0 { 1 } else { -1 };
        let dx = x1 - x0;
        let mut err = dx >> 1;

        while x0 < xstart || y0 < ystart || y0 > yend {
            err -= dy;
            if err < 0 {
                err += dx;
                y0 += ystep;
            }
            x0 += 1;
            if x0 > xend {
                return;
            }
        }
        let mut xs = x0;
        let mut dlen = 0;
        if ystep < 0 {
            core::mem::swap(&mut ystart, &mut yend);
        }
        yend += ystep;

        loop {
            dlen += 1;
            err -= dy;
            if err < 0 {
                if steep {
                    self.sink.fill(y0, xs, 1, dlen, color);
                } else {
                    self.sink.fill(xs, y0, dlen, 1, color);
                }
                err += dx;
                xs = x0 + 1;
                dlen = 0;
                y0 += ystep;
                if y0 == yend {
                    break;
                }
            }
            x0 += 1;
            if x0 > xend {
                break;
            }
        }
        if dlen != 0 {
            if steep {
                self.sink.fill(y0, xs, 1, dlen, color);
            } else {
                self.sink.fill(xs, y0, dlen, 1, color);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    pub fn fill_triangle(
        &mut self,
        mut x0: i32,
        mut y0: i32,
        mut x1: i32,
        mut y1: i32,
        mut x2: i32,
        mut y2: i32,
        color: u16,
    ) {
        use core::mem::swap;
        if y0 > y1 {
            swap(&mut y0, &mut y1);
            swap(&mut x0, &mut x1);
        }
        if y1 > y2 {
            swap(&mut y2, &mut y1);
            swap(&mut x2, &mut x1);
        }
        if y0 > y1 {
            swap(&mut y0, &mut y1);
            swap(&mut x0, &mut x1);
        }

        if y2 < self.pen.clip_t || y0 > self.pen.clip_b {
            return;
        }

        if y0 == y2 {
            let mut a = x0;
            let mut b = x0;
            if x1 < a {
                a = x1;
            } else if x1 > b {
                b = x1;
            }
            if x2 < a {
                a = x2;
            } else if x2 > b {
                b = x2;
            }
            self.draw_fast_hline(a, y0, b - a + 1, color);
            return;
        }
        if (x1 - x0) * (y2 - y0) == (x2 - x0) * (y1 - y0) {
            self.draw_line(x0, y0, x2, y2, color);
            return;
        }

        let mut dy1 = y1 - y0;
        let mut dy2 = y2 - y0;
        let change = (x1 - x0) * dy2 > (x2 - x0) * dy1;
        let mut dx1 = (x1 - x0).abs();
        let mut dx2 = (x2 - x0).abs();
        let mut xstep1 = if x1 < x0 { -1 } else { 1 };
        let mut xstep2 = if x2 < x0 { -1 } else { 1 };
        let mut a = x0;
        let mut b = x0;
        if change {
            swap(&mut dx1, &mut dx2);
            swap(&mut dy1, &mut dy2);
            swap(&mut xstep1, &mut xstep2);
        }
        let mut err1 = (dx1.max(dy1) >> 1) + if xstep1 < 0 { dx1.min(dy1) } else { dx1 };
        let mut err2 = (dx2.max(dy2) >> 1) + if xstep2 > 0 { dx2.min(dy2) } else { dx2 };
        // Advance the first pair of edge walkers over rows above this strip.
        // The second half has a different endpoint rule, so keep its original walk.
        let skip = self.pen.clip_t.min(y1).saturating_sub(y0).max(0);
        if skip > 0 {
            let advance = |x: &mut i32, err: &mut i32, dx: i32, dy: i32, step: i32| {
                let error = i64::from(*err) - i64::from(dx) * i64::from(skip);
                let moves = ((-error).max(0) + i64::from(dy) - 1) / i64::from(dy);
                *x += moves as i32 * step;
                *err = (error + moves * i64::from(dy)) as i32;
            };
            advance(&mut a, &mut err1, dx1, dy1, xstep1);
            advance(&mut b, &mut err2, dx2, dy2, xstep2);
            y0 += skip;
        }
        if y0 != y1 {
            loop {
                err1 -= dx1;
                while err1 < 0 {
                    err1 += dy1;
                    a += xstep1;
                }
                err2 -= dx2;
                while err2 < 0 {
                    err2 += dy2;
                    b += xstep2;
                }
                self.write_fast_hline(a, y0, b - a + 1, color);
                y0 += 1;
                if y0 > self.pen.clip_b {
                    return;
                }
                if y0 >= y1 {
                    break;
                }
            }
        }

        if change {
            b = x1;
            xstep2 = if x2 < x1 { -1 } else { 1 };
            dx2 = (x2 - x1).abs();
            dy2 = y2 - y1;
            err2 = (dx2.max(dy2) >> 1) + if xstep2 > 0 { dx2.min(dy2) } else { dx2 };
        } else {
            a = x1;
            dx1 = (x2 - x1).abs();
            dy1 = y2 - y1;
            xstep1 = if x2 < x1 { -1 } else { 1 };
            err1 = (dx1.max(dy1) >> 1) + if xstep1 < 0 { dx1.min(dy1) } else { dx1 };
        }
        loop {
            err1 -= dx1;
            while err1 < 0 {
                err1 += dy1;
                a += xstep1;
                if a == x2 {
                    break;
                }
            }
            err2 -= dx2;
            while err2 < 0 {
                err2 += dy2;
                b += xstep2;
                if b == x2 {
                    break;
                }
            }
            self.write_fast_hline(a, y0, b - a + 1, color);
            y0 += 1;
            if y0 > y2.min(self.pen.clip_b) {
                break;
            }
        }
    }

    /// fillRectAlpha with an RGB565 color, as the UI passes it.
    pub fn fill_rect_alpha(&mut self, x: i32, y: i32, w: i32, h: i32, alpha: u8, color: u16) {
        let (r, g, b) = rgb888(color);
        self.fill_rect_alpha888(
            x,
            y,
            w,
            h,
            alpha,
            (r as u32) << 16 | (g as u32) << 8 | b as u32,
        );
    }

    fn fill_rect_alpha888(
        &mut self,
        mut x: i32,
        mut y: i32,
        mut w: i32,
        mut h: i32,
        alpha: u8,
        rgb: u32,
    ) {
        if self.clipping(&mut x, &mut y, &mut w, &mut h) {
            self.sink.blend(x, y, w, h, alpha, rgb);
        }
    }

    /// fillArc: fillEllipseArc with equal radii.
    #[allow(clippy::too_many_arguments)]
    pub fn fill_arc(&mut self, x: i32, y: i32, r0: i32, r1: i32, start: f32, end: f32, color: u16) {
        let (mut r0x, mut r1x, mut r0y, mut r1y) = (r0, r1, r0, r1);
        if r0x < r1x {
            core::mem::swap(&mut r0x, &mut r1x);
        }
        if r0y < r1y {
            core::mem::swap(&mut r0y, &mut r1y);
        }
        if r1x < 0 || r1y < 0 {
            return;
        }
        if y.saturating_add(r0y).saturating_add(1) < self.pen.clip_t
            || y.saturating_sub(r0y).saturating_sub(1) > self.pen.clip_b
        {
            return;
        }
        let ring = (start - end).abs() >= 360.0;
        let mut start = fmodf(start, 360.0);
        let mut end = fmodf(end, 360.0);
        if start < 0.0 {
            start = fmodf(start + 360.0, 360.0);
        }
        if end < 0.0 {
            end = fmodf(end + 360.0, 360.0);
        }
        if ring && (start - end).abs() <= 0.0001 {
            start = 0.0;
            end = 360.0;
        }
        self.fill_arc_helper(x, y, r0x, r1x, r0y, r1y, start, end, color);
    }

    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    fn fill_arc_helper(
        &mut self,
        cx: i32,
        cy: i32,
        oradius_x: i32,
        iradius_x: i32,
        oradius_y: i32,
        iradius_y: i32,
        start: f32,
        end: f32,
        color: u16,
    ) {
        let s_cos = cosf(start * DEG_TO_RAD);
        let e_cos = cosf(end * DEG_TO_RAD);
        let sslope = s_cos / sinf(start * DEG_TO_RAD);
        let mut eslope = -1000000.0;
        if end != 360.0 {
            eslope = e_cos / sinf(end * DEG_TO_RAD);
        }
        let swidth = 0.5 / s_cos;
        let ewidth = -0.5 / e_cos;

        let start180 = start >= 180.0;
        let end180 = end < 180.0;
        let reversed = start + 180.0 < end || (end < start && start < end + 180.0);

        let mut xleft = -oradius_x;
        let mut xright = oradius_x + 1;
        let mut y = -oradius_y;
        let mut ye = oradius_y;
        if !reversed {
            if (end >= 270.0 || end < 90.0) && (start >= 270.0 || start < 90.0) {
                xleft = 0;
            } else if (90.0..270.0).contains(&end) && (90.0..270.0).contains(&start) {
                xright = 1;
            }
            if end >= 180.0 && start >= 180.0 {
                ye = 0;
            } else if end < 180.0 && start < 180.0 {
                y = 0;
            }
        }
        let p = self.pen;
        if y < p.clip_t - cy {
            y = p.clip_t - cy;
        }
        if ye > p.clip_b - cy + 1 {
            ye = p.clip_b - cy + 1;
        }
        if xleft < p.clip_l - cx {
            xleft = p.clip_l - cx;
        }
        if xright > p.clip_r - cx + 1 {
            xright = p.clip_r - cx + 1;
        }

        let true_circle = oradius_x == oradius_y && iradius_x == iradius_y;
        let iradius_y2 = iradius_y * (iradius_y - 1);
        let iradius_x2 = iradius_x * (iradius_x - 1);
        let irad_rate = if iradius_x2 != 0 && iradius_y2 != 0 {
            iradius_x2 as f32 / iradius_y2 as f32
        } else {
            0.0
        };
        let oradius_y2 = oradius_y * (oradius_y + 1);
        let oradius_x2 = oradius_x * (oradius_x + 1);
        let orad_rate = if oradius_x2 != 0 && oradius_y2 != 0 {
            oradius_x2 as f32 / oradius_y2 as f32
        } else {
            0.0
        };

        loop {
            let y2 = y * y;
            let mut compare_o = oradius_y2 - y2;
            let mut compare_i = iradius_y2 - y2;
            if !true_circle {
                compare_i = floorf(compare_i as f32 * irad_rate) as i32;
                compare_o = ceilf(compare_o as f32 * orad_rate) as i32;
            }
            let mut xe = ceilf(sqrtf(compare_o as f32)) as i32;
            let mut x = 1 - xe;
            if x < xleft {
                x = xleft;
            }
            if xe > xright {
                xe = xright;
            }
            let ysslope = (y as f32 + swidth) * sslope;
            let yeslope = (y as f32 + ewidth) * eslope;
            let mut len = 0;
            loop {
                let flg1 = start180 != (x as f32 <= ysslope);
                let flg2 = end180 != (x as f32 <= yeslope);
                let x2 = x * x;
                if x2 >= compare_i
                    && ((flg1 && flg2) || (reversed && (flg1 || flg2)))
                    && x != xe
                    && x2 < compare_o
                {
                    len += 1;
                } else {
                    if len != 0 {
                        self.write_fast_hline(cx + x - len, cy + y, len, color);
                        len = 0;
                    }
                    if x2 >= compare_o {
                        break;
                    }
                    if x < 0 && x2 < compare_i {
                        x = -x;
                    }
                }
                x += 1;
                if x > xe {
                    break;
                }
            }
            y += 1;
            if y > ye {
                break;
            }
        }
    }

    /// drawWideLine with integer ends, as LovyanGFX takes them.
    pub fn draw_wide_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, r: f32, color: u16) {
        let (cr, cg, cb) = rgb888(color);
        let (ax, ay, mut bx, by) = (x0 as f32, y0 as f32, x1 as f32, y1 as f32);
        let (mut ar, br) = (r, r);
        if ar < 0.0 || br < 0.0 {
            return;
        }
        if (ax - bx).abs() < 0.01 && (ay - by).abs() < 0.01 {
            bx += 0.01;
        }
        let mut x0 = floorf((ax - ar).min(bx - br)) as i32;
        let mut x1 = ceilf((ax + ar).max(bx + br)) as i32;
        let mut y0 = floorf((ay - ar).min(by - br)) as i32;
        let mut y1 = ceilf((ay + ar).max(by + br)) as i32;
        if y0 > self.pen.clip_b
            || y1 < self.pen.clip_t
            || x0 > self.pen.clip_r
            || x1 < self.pen.clip_l
        {
            return;
        }
        // clampArea
        let (w, h) = (self.pen.width, self.pen.height);
        if x0 >= w || y0 >= h || x1 < 0 || y1 < 0 {
            return;
        }
        x0 = x0.max(0);
        y0 = y0.max(0);
        if x1 > w {
            x1 = w - 1;
        }
        if y1 > h {
            y1 = h - 1;
        }
        let previous_clip = self.pen;
        self.set_clip_rect(x0, y0, x1 - x0 + 1, y1 - y0 + 1);
        self.pen.clip_l = self.pen.clip_l.max(previous_clip.clip_l);
        self.pen.clip_r = self.pen.clip_r.min(previous_clip.clip_r);
        self.pen.clip_t = self.pen.clip_t.max(previous_clip.clip_t);
        self.pen.clip_b = self.pen.clip_b.min(previous_clip.clip_b);

        let mut ys = ay as i32;
        if (ax - ar) > (bx - br) {
            ys = by as i32;
        }
        let rdt = ar - br;
        let mut alpha = 1.0f32;
        ar += 0.5;
        let (bax, bay) = (bx - ax, by - ay);
        let solid = color565(cr, cg, cb);
        let rgb = (cr as u32) << 16 | (cg as u32) << 8 | cb as u32;

        // Start each pass at its first visible row. The wedge calculation is
        // independent per pixel; scanning clipped rows adds no visible work.
        let top = self.pen.clip_t;
        let bottom = self.pen.clip_b;
        for (mut yp, step, stop) in [
            (ys.max(top), 1, (y1 + 1).min(bottom + 1)),
            ((ys - 1).min(bottom), -1, (y0 - 1).max(top - 1)),
        ] {
            let mut xs = x0;
            while yp != stop && (step > 0) == (yp < stop) {
                let mut end_x = false;
                let ypay = yp as f32 - ay;
                let row_start = xs;
                for xp in row_start..=x1 {
                    if end_x && alpha <= LO_ALPHA {
                        break;
                    }
                    let xpax = xp as f32 - ax;
                    alpha = ar - wedge_line_distance(xpax, ypay, bax, bay, rdt);
                    if alpha <= LO_ALPHA {
                        continue;
                    }
                    if !end_x {
                        end_x = true;
                        xs = xp;
                    }
                    if alpha > HI_ALPHA {
                        self.draw_pixel(xp, yp, solid);
                        continue;
                    }
                    self.fill_rect_alpha888(xp, yp, 1, 1, (alpha * 255.0) as u8, rgb);
                }
                yp += step;
            }
        }
        self.pen.clip_l = previous_clip.clip_l;
        self.pen.clip_r = previous_clip.clip_r;
        self.pen.clip_t = previous_clip.clip_t;
        self.pen.clip_b = previous_clip.clip_b;
    }

    /// pushImage of a big-endian RGB565 block, clipped.
    pub fn push_image(&mut self, mut x: i32, mut y: i32, mut w: i32, mut h: i32, pixels: &[u8]) {
        let stride = w as usize;
        let (x0, y0) = (x, y);
        if self.clipping(&mut x, &mut y, &mut w, &mut h) {
            let offset = ((y - y0) as usize * stride + (x - x0) as usize) * 2;
            self.sink.image(x, y, w, h, &pixels[offset..], stride);
        }
    }

    pub fn text_width(&self, text: &str) -> i32 {
        let mut metrics = self.pen.font.default_metrics();
        text_width(self.pen.font, &mut metrics, text.as_bytes())
    }

    /// drawString with the pen's font, datum and color, background transparent.
    pub fn draw_string(&mut self, text: &str, mut x: i32, mut y: i32) -> i32 {
        let font = self.pen.font;
        let datum = self.pen.datum as u8;
        let color = self.pen.text_color;
        let bytes = text.as_bytes();
        let mut metrics = font.default_metrics();
        let mut sum_x = 0i32;
        let cwidth = text_width(font, &mut metrics, bytes);
        let cheight = metrics.height;
        if let Some(&first) = bytes.iter().find(|&&c| c >= 0x20) {
            if !font.update(&mut metrics, first) {
                font.update(&mut metrics, 0);
            }
            if metrics.x_offset < 0 {
                sum_x = -metrics.x_offset;
            }
        }
        if datum & 4 != 0 {
            y -= cheight >> 1;
        } else if datum & 8 != 0 {
            y -= cheight;
        } else if datum & 16 != 0 {
            y -= metrics.baseline;
        }
        if datum & 1 != 0 {
            x -= cwidth >> 1;
        } else if datum & 2 != 0 {
            x -= cwidth;
        }
        y -= metrics.y_offset;
        for &c in bytes {
            if c < 0x20 {
                continue;
            }
            let mut c = c;
            if !font.update(&mut metrics, c) {
                c = 0;
            }
            sum_x += self.draw_char(x + sum_x, y, c, &metrics, color);
        }
        sum_x
    }

    #[cfg_attr(target_arch = "xtensa", unsafe(link_section = ".rwtext"))]
    #[inline(never)]
    fn draw_char(&mut self, x: i32, y: i32, c: u8, metrics: &Metrics, color: u16) -> i32 {
        match self.pen.font {
            Font::Font0 => {
                // GLCDfont: 5 columns of 8 rows, LSB at top, in a 6-pixel cell.
                if y > self.pen.clip_b || y.saturating_add(7) < self.pen.clip_t {
                    return 6;
                }
                let c = if c >= 176 { c as usize + 1 } else { c as usize };
                let column = &fonts::FONT0[c * 5..c * 5 + 5];
                for (i, &bits) in column.iter().enumerate() {
                    let mut j = 0;
                    while j < 8 {
                        if bits >> j & 1 == 0 {
                            j += 1;
                            continue;
                        }
                        let top = j;
                        while j < 8 && bits >> j & 1 != 0 {
                            j += 1;
                        }
                        self.write_fill_rect(x + i as i32, y + top, 1, j - top, color);
                    }
                }
                6
            }
            Font::Font2 => {
                let index = c.wrapping_sub(0x20);
                if index >= 0x60 {
                    let w = fonts::FONT2_WIDTHS[0] as i32;
                    if w > 2 && 16 > 2 {
                        self.draw_rect(x + 1, y + 1, w - 2, 16 - 2, color);
                    }
                    return w;
                }
                let width = fonts::FONT2_WIDTHS[index as usize] as i32;
                let bytes_per_row = ((width + 6) >> 3) as usize;
                let data = &fonts::FONT2_DATA[fonts::FONT2_OFFSETS[index as usize] as usize..];
                let end = width - 1;
                let first = (self.pen.clip_t - y).clamp(0, 16) as usize;
                let end_row = (self.pen.clip_b - y + 1).clamp(0, 16) as usize;
                for row in first..end_row {
                    let line = &data[row * bytes_per_row..];
                    let bit = |j: i32| line[(j >> 3) as usize] & (0x80 >> (j & 7)) != 0;
                    let mut j = 0;
                    while j < end {
                        if !bit(j) {
                            j += 1;
                            continue;
                        }
                        let left = j;
                        while j < end && bit(j) {
                            j += 1;
                        }
                        self.write_fill_rect(x + left, y + row as i32, j - left, 1, color);
                    }
                }
                width
            }
            _ => {
                let font = self.pen.font.gfx().unwrap();
                let y = y + metrics.y_offset;
                let glyph = match font.glyph(c) {
                    Some(glyph) => glyph,
                    None => {
                        let space = font.glyph(b' ').unwrap();
                        let w = space.advance as i32;
                        if w > 2 && metrics.height > 2 {
                            self.draw_rect(x + 1, y + 1, w - 2, metrics.height - 2, color);
                        }
                        return w;
                    }
                };
                let (w, h) = (glyph.width as i32, glyph.height as i32);
                let x = x + glyph.x_offset as i32;
                let yoffset = -metrics.y_offset + glyph.y_offset as i32;
                let glyph_top = y + yoffset;
                let first = (self.pen.clip_t - glyph_top).clamp(0, h);
                let end_row = (self.pen.clip_b - glyph_top + 1).clamp(0, h);
                let mut bit = glyph.offset as usize * 8 + (first * w) as usize;
                for row in first..end_row {
                    let mut j = 0;
                    while j < w {
                        let set = |b: usize| font.bitmap[b >> 3] & (0x80 >> (b & 7)) != 0;
                        if !set(bit + j as usize) {
                            j += 1;
                            continue;
                        }
                        let left = j;
                        while j < w && set(bit + j as usize) {
                            j += 1;
                        }
                        self.write_fill_rect(x + left, y + yoffset + row, j - left, 1, color);
                    }
                    bit += w as usize;
                }
                glyph.advance as i32
            }
        }
    }
}

fn text_width(font: Font, metrics: &mut Metrics, text: &[u8]) -> i32 {
    let (mut left, mut right) = (0, 0);
    for &c in text {
        if c < 0x20 {
            continue;
        }
        if !font.update(metrics, c) {
            font.update(metrics, 0);
        }
        if left == 0 && right == 0 && metrics.x_offset < 0 {
            left = -metrics.x_offset;
        }
        right = left + metrics.x_advance.max(metrics.width + metrics.x_offset);
        left += metrics.x_advance;
    }
    right
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangle_strips_match_full_rasterization() {
        const SIDE: usize = 16;
        const ROW_BYTES: usize = SIDE * 2;
        for x0 in [-20, 0, 8, 15, 32] {
            for x1 in [-20, 0, 8, 15, 32] {
                for x2 in [-20, 0, 8, 15, 32] {
                    for (y0, y1, y2) in
                        [(-6, 1, 18), (1, 8, 15), (2, 2, 13), (1, 13, 13), (12, 0, 5)]
                    {
                        let draw = |g: &mut Gfx| g.fill_triangle(x0, y0, x1, y1, x2, y2, 0xabcd);
                        let mut full = [0; SIDE * ROW_BYTES];
                        let pen = Pen::new(SIDE as i32, SIDE as i32);
                        let mut sink = Strip {
                            pixels: &mut full,
                            width: SIDE as i32,
                            top: 0,
                        };
                        draw(&mut Gfx::new(pen, &mut sink));
                        for (top, expected) in full.as_chunks::<ROW_BYTES>().0.iter().enumerate() {
                            let mut row = [0; ROW_BYTES];
                            let mut sink = Strip {
                                pixels: &mut row,
                                width: SIDE as i32,
                                top: top as i32,
                            };
                            let mut g = Gfx::new(pen, &mut sink);
                            g.set_clip_rect(0, top as i32, SIDE as i32, 1);
                            draw(&mut g);
                            assert_eq!(
                                row, *expected,
                                "triangle ({x0},{y0}) ({x1},{y1}) ({x2},{y2}) row {top}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn pixel_fill_preserves_byte_order_at_every_alignment() {
        for offset in 0..4 {
            for width in 1..24 {
                let mut storage = [0x5a; 64];
                fill_pixels(&mut storage[offset..offset + width * 2], 0x1fea);
                assert_eq!(&storage[..offset], &[0x5a; 4][..offset]);
                assert!(storage[offset + width * 2..].iter().all(|&b| b == 0x5a));
                assert!(
                    storage[offset..offset + width * 2]
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .all(|pair| *pair == [0x1f, 0xea])
                );
            }
        }
    }
}
