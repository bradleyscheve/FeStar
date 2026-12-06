//! Finder charts made on this computer from a local star database (ASTAP),
//! instead of asking AAVSO's VSP.
//!
//! This module has no file or user-interface code: it picks comparison stars
//! and works out where stars go on the chart. The database reader is in
//! [`crate::sources::astap`].

use std::path::PathBuf;

/// How many comparison stars a local chart labels.
pub const MAX_COMPARISON_STARS: usize = 6;
/// Stars closer than this to the target (arcseconds) are taken to be the target.
const TARGET_RADIUS_ARCSEC: f64 = 10.0;
/// The faintest star a local chart shows unless the user says otherwise.
pub const DEFAULT_FAINT_LIMIT: f64 = 15.0;

/// A star from the local database: position in degrees (J2000) and the
/// calculated Johnson V magnitude.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CatalogStar {
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub v_mag: f64,
}

/// Where the ASTAP star databases are normally installed on this system.
pub fn default_database_dir() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Program Files\astap")
    } else if cfg!(target_os = "macos") {
        PathBuf::from("/Applications/ASTAP.app/Contents/MacOS")
    } else {
        PathBuf::from("/opt/astap")
    }
}

/// Angular distance between two sky positions, in degrees.
pub fn separation_deg(ra1: f64, dec1: f64, ra2: f64, dec2: f64) -> f64 {
    let (d1, d2) = (dec1.to_radians(), dec2.to_radians());
    let dra = (ra1 - ra2).to_radians();
    let cos_sep = d1.sin() * d2.sin() + d1.cos() * d2.cos() * dra.cos();
    cos_sep.clamp(-1.0, 1.0).acos().to_degrees()
}

/// Where a star falls on a chart centred on the target, in arcminutes:
/// `x` towards the east, `y` towards the north (a flat-sky projection).
pub fn project(center_ra: f64, center_dec: f64, ra: f64, dec: f64) -> (f64, f64) {
    let (c, d) = (center_dec.to_radians(), dec.to_radians());
    let dra = (ra - center_ra).to_radians();
    let denom = c.sin() * d.sin() + c.cos() * d.cos() * dra.cos();
    let x = d.cos() * dra.sin() / denom;
    let y = (c.cos() * d.sin() - c.sin() * d.cos() * dra.cos()) / denom;
    (x.to_degrees() * 60.0, y.to_degrees() * 60.0)
}

/// The label AAVSO charts use for a magnitude: tenths with no decimal point,
/// so 13.2 is "132".
pub fn magnitude_label(v_mag: f64) -> String {
    format!("{}", (v_mag * 10.0).round() as i64)
}

/// Choose the comparison stars: up to [`MAX_COMPARISON_STARS`] stars in the
/// field whose magnitudes are closest to the target's, no fainter than
/// `faint_limit`. Stars on top of the target are left out, and so are stars
/// closer than `min_gap_arcmin` to one already chosen, so the labels don't
/// pile up.
pub fn comparison_stars(
    field: &[CatalogStar],
    target_ra: f64,
    target_dec: f64,
    target_mag: f64,
    faint_limit: f64,
    min_gap_arcmin: f64,
) -> Vec<CatalogStar> {
    let mut candidates: Vec<CatalogStar> = field
        .iter()
        .copied()
        .filter(|s| s.v_mag.is_finite() && s.v_mag <= faint_limit)
        .filter(|s| {
            separation_deg(target_ra, target_dec, s.ra_deg, s.dec_deg) * 3600.0
                > TARGET_RADIUS_ARCSEC
        })
        .collect();
    candidates.sort_by(|a, b| {
        (a.v_mag - target_mag)
            .abs()
            .total_cmp(&(b.v_mag - target_mag).abs())
    });
    let mut chosen: Vec<CatalogStar> = Vec::new();
    for s in candidates {
        if chosen.len() == MAX_COMPARISON_STARS {
            break;
        }
        let crowded = chosen.iter().any(|c| {
            separation_deg(c.ra_deg, c.dec_deg, s.ra_deg, s.dec_deg) * 60.0 < min_gap_arcmin
        });
        if !crowded {
            chosen.push(s);
        }
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn star(ra: f64, dec: f64, v: f64) -> CatalogStar {
        CatalogStar {
            ra_deg: ra,
            dec_deg: dec,
            v_mag: v,
        }
    }

    #[test]
    fn labels_are_tenths_without_a_point() {
        assert_eq!(magnitude_label(13.2), "132");
        assert_eq!(magnitude_label(9.96), "100");
        assert_eq!(magnitude_label(8.04), "80");
    }

    #[test]
    fn north_is_up_and_east_is_positive_x() {
        let (x, y) = project(100.0, 20.0, 100.0, 20.5);
        assert!(x.abs() < 1e-9);
        assert!((y - 30.0).abs() < 0.01, "half a degree is 30 arcmin: {y}");
        let (x, _) = project(100.0, 0.0, 100.5, 0.0);
        assert!((x - 30.0).abs() < 0.01, "east is positive: {x}");
    }

    #[test]
    fn separation_of_one_degree_in_dec() {
        assert!((separation_deg(10.0, 10.0, 10.0, 11.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn picks_the_six_closest_in_magnitude_and_skips_the_target() {
        let target = (50.0, 10.0);
        let mut field = vec![star(50.0, 10.0, 12.0)]; // the target itself
        for i in 0..10 {
            field.push(star(
                50.0 + 0.05 * (i + 1) as f64,
                10.0,
                11.0 + 0.3 * i as f64,
            ));
        }
        let chosen = comparison_stars(&field, target.0, target.1, 12.0, 15.0, 1.0);
        assert_eq!(chosen.len(), MAX_COMPARISON_STARS);
        assert!(chosen.iter().all(|s| (s.v_mag - 12.0).abs() <= 1.0));
        assert!(chosen.iter().all(|s| s.ra_deg != 50.0));
    }

    #[test]
    fn honours_the_faint_limit_and_the_gap() {
        let field = vec![
            star(50.1, 10.0, 12.0),
            star(50.1005, 10.0, 12.1), // too close to the first
            star(50.2, 10.0, 16.0),    // too faint
        ];
        let chosen = comparison_stars(&field, 50.0, 10.0, 12.0, 14.0, 1.0);
        assert_eq!(chosen, vec![field[0]]);
    }
}
