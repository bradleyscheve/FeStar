//! Measuring the width (FWHM) of an emission line in a spectrum.
//!
//! The continuum is a straight line through the two sides of the line. The
//! direct FWHM is the distance between the two points where the line falls to
//! half of its height above the continuum. The Gaussian FWHM comes from a
//! Gaussian fitted to the line.

use crate::{Error, Result};

/// Speed of light, km/s.
pub const C_KM_S: f64 = 299_792.458;

/// Window half-widths to try, in ångströms, narrowest first. A wide line
/// needs a wide window so that the continuum is measured outside the line.
const WINDOWS: [f64; 6] = [30.0, 60.0, 120.0, 240.0, 480.0, 960.0];
/// The continuum is taken from this outer part of each side of the window.
const EDGE_FRACTION: f64 = 0.25;
/// The peak must stand this many noise units above the continuum.
const MIN_SIGNAL_TO_NOISE: f64 = 5.0;

/// The measured line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineWidth {
    /// Wavelength of the top of the line, Å.
    pub peak_wavelength: f64,
    /// Height of the peak above the continuum, in flux units.
    pub peak_height: f64,
    /// FWHM from the half-height points, Å.
    pub fwhm_direct: f64,
    /// FWHM of a fitted Gaussian, Å. `None` if the fit did not work.
    pub fwhm_gauss: Option<f64>,
}

/// A width in Å as a velocity in km/s, at the line's rest wavelength.
pub fn velocity_km_s(width_a: f64, rest_a: f64) -> f64 {
    C_KM_S * width_a / rest_a
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    }
}

/// Why one window failed: try a wider one, or give up.
enum Attempt {
    Done(LineWidth),
    /// The line did not fit in this window.
    TooNarrow,
    /// There is no emission line here.
    NoLine,
    /// The spectrum does not cover this window.
    NoData,
}

fn attempt(wl: &[f64], flux: &[f64], rest: f64, half: f64) -> Attempt {
    let (lo, hi) = (rest - half, rest + half);
    let edge = half * EDGE_FRACTION;
    let side = |a: f64, b: f64| -> Option<(f64, f64, Vec<f64>)> {
        let idx: Vec<usize> = (0..wl.len())
            .filter(|&i| wl[i] >= a && wl[i] <= b)
            .collect();
        if idx.len() < 3 {
            return None;
        }
        let x = idx.iter().map(|&i| wl[i]).sum::<f64>() / idx.len() as f64;
        let mut f: Vec<f64> = idx.iter().map(|&i| flux[i]).collect();
        let m = median(&mut f);
        Some((x, m, idx.iter().map(|&i| wl[i]).collect()))
    };
    let (Some((xl, fl, _)), Some((xr, fr, _))) = (side(lo, lo + edge), side(hi - edge, hi)) else {
        return Attempt::NoData;
    };
    let continuum = |x: f64| fl + (fr - fl) * (x - xl) / (xr - xl);

    // Noise: scatter about the continuum in the two edge bands.
    let mut resid: Vec<f64> = (0..wl.len())
        .filter(|&i| (wl[i] >= lo && wl[i] <= lo + edge) || (wl[i] >= hi - edge && wl[i] <= hi))
        .map(|i| flux[i] - continuum(wl[i]))
        .collect();
    let mid = median(&mut resid.clone());
    let mut dev: Vec<f64> = resid.iter().map(|r| (r - mid).abs()).collect();
    // Never trust a noise level below 0.1% of the continuum: a noise-free
    // spectrum would otherwise show an "emission line" in rounding errors.
    let floor = 1e-3 * ((fl + fr) / 2.0).abs();
    let noise = (1.4826 * median(&mut dev))
        .max(floor)
        .max(f64::MIN_POSITIVE);
    resid.clear();

    // The window's points, with the continuum taken off and lightly smoothed.
    let idx: Vec<usize> = (0..wl.len())
        .filter(|&i| wl[i] >= lo && wl[i] <= hi)
        .collect();
    if idx.len() < 10 {
        return Attempt::NoData;
    }
    let x: Vec<f64> = idx.iter().map(|&i| wl[i]).collect();
    let y: Vec<f64> = idx.iter().map(|&i| flux[i] - continuum(wl[i])).collect();
    let smooth: Vec<f64> = (0..y.len())
        .map(|i| {
            let a = i.saturating_sub(1);
            let b = (i + 1).min(y.len() - 1);
            y[a..=b].iter().sum::<f64>() / (b - a + 1) as f64
        })
        .collect();

    // The top of the line, within the middle half of the window.
    let (mut peak, mut best) = (None, f64::NEG_INFINITY);
    for i in 0..x.len() {
        if (x[i] - rest).abs() <= half * 0.5 && smooth[i] > best {
            best = smooth[i];
            peak = Some(i);
        }
    }
    let Some(p) = peak else {
        return Attempt::NoData;
    };
    if best <= 0.0 || best < MIN_SIGNAL_TO_NOISE * noise {
        return Attempt::NoLine;
    }
    let level = best / 2.0;

    // Walk out from the peak to where the line falls below half height.
    let cross = |step: i64| -> Option<f64> {
        let mut i = p as i64;
        loop {
            let j = i + step;
            if j < 0 || j >= x.len() as i64 {
                return None;
            }
            let (a, b) = (i as usize, j as usize);
            if smooth[b] < level {
                let t = (smooth[a] - level) / (smooth[a] - smooth[b]);
                return Some(x[a] + t * (x[b] - x[a]));
            }
            // Give up at the continuum bands: the line is wider than the window.
            if x[b] < lo + edge || x[b] > hi - edge {
                return None;
            }
            i = j;
        }
    };
    let (Some(left), Some(right)) = (cross(-1), cross(1)) else {
        return Attempt::TooNarrow;
    };
    let fwhm_direct = right - left;
    if fwhm_direct <= 0.0 {
        return Attempt::NoLine;
    }
    // The continuum bands must lie well outside the line, or the wings of the
    // line are taken for continuum and the width comes out too small.
    if fwhm_direct * 2.5 > half {
        return Attempt::TooNarrow;
    }

    // The Gaussian fit, on the part of the line within 1.5 FWHM of the peak.
    let near: Vec<usize> = (0..x.len())
        .filter(|&i| (x[i] - x[p]).abs() <= 1.5 * fwhm_direct)
        .collect();
    let gauss = (near.len() >= 7)
        .then(|| {
            let xs: Vec<f64> = near.iter().map(|&i| x[i]).collect();
            let ys: Vec<f64> = near.iter().map(|&i| y[i]).collect();
            fit_gaussian(&xs, &ys, [best, x[p], fwhm_direct / 2.354_820_045])
        })
        .flatten()
        .filter(|g| (g[1] - rest).abs() <= half && g[2].abs() > 0.0)
        .map(|g| 2.354_820_045 * g[2].abs());

    Attempt::Done(LineWidth {
        peak_wavelength: x[p],
        peak_height: best,
        fwhm_direct,
        fwhm_gauss: gauss,
    })
}

/// Measure an emission line near `rest_a` (Å). Wavelengths must be in
/// ångströms and increasing.
pub fn measure_emission_line(wl: &[f64], flux: &[f64], rest_a: f64) -> Result<LineWidth> {
    if wl.len() != flux.len() || wl.len() < 20 {
        return Err(Error::Analysis("the spectrum has too few points".into()));
    }
    if wl
        .first()
        .zip(wl.last())
        .is_none_or(|(a, b)| rest_a < *a || rest_a > *b)
    {
        return Err(Error::Analysis(
            "the line is outside the wavelengths of this spectrum".into(),
        ));
    }
    let mut saw_no_line = false;
    for half in WINDOWS {
        match attempt(wl, flux, rest_a, half) {
            Attempt::Done(m) => return Ok(m),
            Attempt::TooNarrow => continue,
            Attempt::NoLine => {
                saw_no_line = true;
                // A line too wide for this window can look flat at its edges.
                continue;
            }
            // Too few points in a narrow window: a wider one may have enough.
            Attempt::NoData => continue,
        }
    }
    Err(Error::Analysis(
        if saw_no_line {
            "no emission line found"
        } else {
            "the line is too wide, or too close to the end of the spectrum"
        }
        .into(),
    ))
}

/// Fit `A exp(-(x - mu)^2 / (2 s^2))` by damped least squares (Levenberg-Marquardt).
/// `start` is `[A, mu, s]`. Returns `None` if the fit fails.
fn fit_gaussian(x: &[f64], y: &[f64], start: [f64; 3]) -> Option<[f64; 3]> {
    let model = |p: &[f64; 3], x: f64| p[0] * (-0.5 * ((x - p[1]) / p[2]).powi(2)).exp();
    let cost = |p: &[f64; 3]| -> f64 {
        x.iter()
            .zip(y)
            .map(|(&xi, &yi)| (yi - model(p, xi)).powi(2))
            .sum()
    };
    let mut p = start;
    let mut c = cost(&p);
    let mut lambda = 1e-3;
    for _ in 0..200 {
        let mut jtj = [[0.0f64; 3]; 3];
        let mut jtr = [0.0f64; 3];
        for (&xi, &yi) in x.iter().zip(y) {
            let g = (-0.5 * ((xi - p[1]) / p[2]).powi(2)).exp();
            let d = [
                g,
                p[0] * g * (xi - p[1]) / (p[2] * p[2]),
                p[0] * g * (xi - p[1]).powi(2) / p[2].powi(3),
            ];
            let r = yi - p[0] * g;
            for a in 0..3 {
                jtr[a] += d[a] * r;
                for b in 0..3 {
                    jtj[a][b] += d[a] * d[b];
                }
            }
        }
        let mut improved = false;
        for _ in 0..12 {
            let mut m = jtj;
            for (k, row) in m.iter_mut().enumerate() {
                row[k] *= 1.0 + lambda;
            }
            let Some(step) = solve3(m, jtr) else {
                lambda *= 10.0;
                continue;
            };
            let trial = [p[0] + step[0], p[1] + step[1], p[2] + step[2]];
            if trial[2].abs() > 1e-9 && trial.iter().all(|v| v.is_finite()) {
                let tc = cost(&trial);
                if tc < c {
                    let small = (c - tc) < 1e-12 * c.max(f64::MIN_POSITIVE);
                    p = trial;
                    c = tc;
                    lambda = (lambda / 10.0).max(1e-12);
                    improved = true;
                    if small {
                        return Some(p);
                    }
                    break;
                }
            }
            lambda *= 10.0;
        }
        if !improved {
            break;
        }
    }
    p.iter().all(|v| v.is_finite()).then_some(p)
}

/// Solve a 3×3 linear system.
fn solve3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let pivot = (col..3).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-300 {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..3 {
            let f = a[row][col] / a[col][col];
            let pivot_row = a[col];
            for (v, p) in a[row].iter_mut().zip(pivot_row).skip(col) {
                *v -= f * p;
            }
            b[row] -= f * b[col];
        }
    }
    let mut x = [0.0; 3];
    for row in (0..3).rev() {
        let s: f64 = (row + 1..3).map(|k| a[row][k] * x[k]).sum();
        x[row] = (b[row] - s) / a[row][row];
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A spectrum with a sloping continuum and one Gaussian emission line.
    fn spectrum(
        centre: f64,
        fwhm: f64,
        height: f64,
        step: f64,
        noise: f64,
    ) -> (Vec<f64>, Vec<f64>) {
        let sigma = fwhm / 2.354_820_045;
        let wl: Vec<f64> = (0..)
            .map(|k| 4000.0 + k as f64 * step)
            .take_while(|w| *w < 7500.0)
            .collect();
        let mut seed = 12345u64;
        let mut rand = move || {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 33) as f64 / (1u64 << 31) as f64) - 0.5
        };
        let flux = wl
            .iter()
            .map(|w| {
                1.0e-13 * (2.0 - 0.0002 * (w - 4000.0))
                    + height * (-0.5 * ((w - centre) / sigma).powi(2)).exp()
                    + noise * rand()
            })
            .collect();
        (wl, flux)
    }

    #[test]
    fn measures_a_broad_line() {
        let (wl, fl) = spectrum(6563.0, 65.0, 2.0e-13, 2.0, 0.0);
        let m = measure_emission_line(&wl, &fl, 6563.0).unwrap();
        assert!((m.fwhm_direct - 65.0).abs() < 1.5, "{m:?}");
        assert!((m.fwhm_gauss.unwrap() - 65.0).abs() < 0.5, "{m:?}");
        assert!((m.peak_wavelength - 6563.0).abs() < 2.0);
    }

    #[test]
    fn measures_a_line_in_a_coarse_spectrum() {
        // 3.2 Å per point: the narrowest window holds too few points.
        let (wl, fl) = spectrum(6563.0, 45.0, 0.5e-13, 3.2, 1.0e-15);
        let m = measure_emission_line(&wl, &fl, 6563.0).unwrap();
        assert!((m.fwhm_direct - 45.0).abs() < 3.0, "{m:?}");
    }

    #[test]
    fn measures_a_narrow_line_with_noise() {
        let (wl, fl) = spectrum(4861.0, 8.0, 1.5e-13, 0.5, 2.0e-15);
        let m = measure_emission_line(&wl, &fl, 4861.3).unwrap();
        assert!((m.fwhm_direct - 8.0).abs() < 1.0, "{m:?}");
        assert!((m.fwhm_gauss.unwrap() - 8.0).abs() < 0.8, "{m:?}");
    }

    #[test]
    fn follows_a_shifted_line() {
        let (wl, fl) = spectrum(6575.0, 40.0, 2.0e-13, 1.0, 0.0);
        let m = measure_emission_line(&wl, &fl, 6563.0).unwrap();
        assert!((m.peak_wavelength - 6575.0).abs() < 2.0, "{m:?}");
        assert!((m.fwhm_direct - 40.0).abs() < 1.5);
    }

    #[test]
    fn finds_no_line_in_a_flat_spectrum() {
        let (wl, fl) = spectrum(6563.0, 20.0, 0.0, 1.0, 1.0e-15);
        let e = measure_emission_line(&wl, &fl, 6563.0).unwrap_err();
        assert!(e.to_string().contains("no emission line"), "{e}");
    }

    #[test]
    fn an_absorption_line_is_not_an_emission_line() {
        let (wl, fl) = spectrum(6563.0, 20.0, -1.0e-13, 1.0, 0.0);
        assert!(measure_emission_line(&wl, &fl, 6563.0).is_err());
    }

    #[test]
    fn a_line_outside_the_spectrum_is_an_error() {
        let (wl, fl) = spectrum(6563.0, 20.0, 1.0e-13, 1.0, 0.0);
        assert!(measure_emission_line(&wl, &fl, 9000.0).is_err());
    }

    #[test]
    fn velocity_of_a_width() {
        // 65.7 Å at 6563 Å is about 3000 km/s.
        assert!((velocity_km_s(65.63, 6563.0) - 2997.9).abs() < 0.5);
    }
}
