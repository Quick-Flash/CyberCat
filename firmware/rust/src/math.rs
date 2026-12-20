// SPDX-License-Identifier: MPL-2.0
//! Small `f32` math used by the renderer and animation.

#[inline]
pub fn fabsf(x: f32) -> f32 {
    x.abs()
}

#[inline]
pub fn sqrtf(x: f32) -> f32 {
    #[cfg(target_arch = "xtensa")]
    {
        core::f32::math::sqrt(x)
    }
    #[cfg(not(target_arch = "xtensa"))]
    {
        x.sqrt()
    }
}

#[inline]
pub fn floorf(x: f32) -> f32 {
    #[cfg(target_arch = "xtensa")]
    {
        core::f32::math::floor(x)
    }
    #[cfg(not(target_arch = "xtensa"))]
    {
        x.floor()
    }
}

#[inline]
pub fn ceilf(x: f32) -> f32 {
    #[cfg(target_arch = "xtensa")]
    {
        core::f32::math::ceil(x)
    }
    #[cfg(not(target_arch = "xtensa"))]
    {
        x.ceil()
    }
}

#[inline]
pub fn roundf(x: f32) -> f32 {
    #[cfg(target_arch = "xtensa")]
    {
        core::f32::math::round(x)
    }
    #[cfg(not(target_arch = "xtensa"))]
    {
        x.round()
    }
}

/// Remainder for bounded UI values. Current quotients fit in `i32`.
#[inline]
pub fn fmodf(x: f32, y: f32) -> f32 {
    let quotient = (x / y) as i32 as f32;
    x - quotient * y
}

#[inline]
pub fn hypotf(x: f32, y: f32) -> f32 {
    sqrtf(x * x + y * y)
}

const FRAC_2_PI: f64 = core::f64::consts::FRAC_2_PI;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;

#[inline]
fn reduced(rad: f32) -> (i64, f32) {
    let turns = rad as f64 * FRAC_2_PI;
    #[cfg(target_arch = "xtensa")]
    let quadrant = core::f64::math::round(turns) as i64;
    #[cfg(not(target_arch = "xtensa"))]
    let quadrant = turns.round() as i64;
    let remainder = (rad as f64 - quadrant as f64 * FRAC_PI_2) as f32;
    (quadrant, remainder)
}

#[inline]
fn sin_poly(x: f32) -> f32 {
    let x2 = x * x;
    x * (1.0 + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 / 362_880.0))))
}

#[inline]
fn cos_poly(x: f32) -> f32 {
    let x2 = x * x;
    1.0 + x2 * (-0.5 + x2 * (1.0 / 24.0 + x2 * (-1.0 / 720.0 + x2 / 40_320.0)))
}

#[inline]
pub fn sinf(rad: f32) -> f32 {
    if !rad.is_finite() {
        return f32::NAN;
    }
    let (q, r) = reduced(rad);
    match q.rem_euclid(4) {
        0 => sin_poly(r),
        1 => cos_poly(r),
        2 => -sin_poly(r),
        _ => -cos_poly(r),
    }
}

#[inline]
pub fn cosf(rad: f32) -> f32 {
    if !rad.is_finite() {
        return f32::NAN;
    }
    let (q, r) = reduced(rad);
    match q.rem_euclid(4) {
        0 => cos_poly(r),
        1 => -sin_poly(r),
        2 => -cos_poly(r),
        _ => sin_poly(r),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sine_and_cosine_track_libm_through_wrapping_uptime() {
        let mut max_error = 0.0f32;
        for now in (0..=u32::MAX).step_by(7919) {
            for rate in [0.0025f32, 0.0035, 0.004, 0.008, 0.013, 0.024, 0.027, 0.029] {
                let angle = now as f32 * rate;
                max_error = max_error.max((super::sinf(angle) - libm::sinf(angle)).abs());
                max_error = max_error.max((super::cosf(angle) - libm::cosf(angle)).abs());
            }
        }
        assert!(max_error < 0.00001, "maximum error {max_error}");
    }

    #[test]
    fn scalar_operations_match_libm_on_ui_ranges() {
        for i in -10_000..=10_000 {
            let x = i as f32 * 0.137;
            assert_eq!(super::fabsf(x), libm::fabsf(x));
            assert_eq!(super::sqrtf(x.abs()), libm::sqrtf(x.abs()));
            assert_eq!(super::floorf(x), libm::floorf(x));
            assert_eq!(super::ceilf(x), libm::ceilf(x));
            assert_eq!(super::roundf(x), libm::roundf(x));
            assert_eq!(super::fmodf(x, 360.0), libm::fmodf(x, 360.0));
            assert!((super::hypotf(x, 12.0) - libm::hypotf(x, 12.0)).abs() <= 0.0001);
        }
    }
}
