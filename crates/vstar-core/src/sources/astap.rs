//! Reading ASTAP's local star databases (the V50 set) for finder charts.
//!
//! The sky is cut into 1476 areas, each in its own file such as
//! `v50_1914.1476`: ring 19 (declination 0° to 5.14°), cell 14. A file is a
//! 110-byte text header (the record size is its last byte) followed by
//! records. A record whose first three bytes are `FF FF FF` starts a section
//! of stars that share one magnitude and one top byte of declination; the
//! stars after it are 5 or 6 bytes each (RA 3 bytes, declination low 2 bytes,
//! and for V50 the Gaia Bp-Rp colour). Stars run from bright to faint.

use std::path::{Path, PathBuf};

use crate::finder::{CatalogStar, separation_deg};
use crate::{Error, Result};

const HEADER_LEN: usize = 110;

/// Number of RA cells in each ring, from the south pole to the north pole.
/// Ring `k` (1-based) is also the first two digits of its file names.
const CELLS: [u32; 36] = [
    1, 3, 9, 15, 21, 27, 33, 38, 43, 48, 52, 56, 60, 63, 65, 67, 68, 69, 69, 68, 67, 65, 63, 60,
    56, 52, 48, 43, 38, 33, 27, 21, 15, 9, 3, 1,
];
/// Height of a ring in degrees (90 / 17.5); the two polar caps are half that.
const RING_HEIGHT: f64 = 90.0 / 17.5;

/// Declination range of ring `k` (1-based), in degrees.
fn ring_dec_range(k: usize) -> (f64, f64) {
    match k {
        1 => (-90.0, -90.0 + RING_HEIGHT / 2.0),
        36 => (90.0 - RING_HEIGHT / 2.0, 90.0),
        _ => {
            let low = -90.0 + RING_HEIGHT / 2.0 + (k - 2) as f64 * RING_HEIGHT;
            (low, low + RING_HEIGHT)
        }
    }
}

/// The (ring, cell) pairs, both 1-based, whose area touches a circle of
/// `radius_deg` around the given position.
pub fn areas_for(ra_deg: f64, dec_deg: f64, radius_deg: f64) -> Vec<(usize, u32)> {
    let mut out = Vec::new();
    let dec_lo = dec_deg - radius_deg;
    let dec_hi = dec_deg + radius_deg;
    for k in 1..=36 {
        let (lo, hi) = ring_dec_range(k);
        if hi < dec_lo || lo > dec_hi {
            continue;
        }
        let n = CELLS[k - 1];
        // Near a pole the circle spans every RA.
        let worst_dec = dec_lo.abs().max(dec_hi.abs());
        let half_ra = if worst_dec >= 89.0 {
            180.0
        } else {
            (radius_deg / worst_dec.to_radians().cos()).min(180.0)
        };
        let width = 360.0 / n as f64;
        for c in 1..=n {
            let (a, b) = ((c - 1) as f64 * width, c as f64 * width);
            // Distance in RA from the cell's span to the target, around the circle.
            let mid = (a + b) / 2.0;
            let mut d = (mid - ra_deg).rem_euclid(360.0);
            if d > 180.0 {
                d = 360.0 - d;
            }
            if d <= half_ra + width / 2.0 {
                out.push((k, c));
            }
        }
    }
    out
}

/// Decode the stars in one area file that are no fainter than `faint_limit`.
pub fn decode_area(bytes: &[u8], faint_limit: f64) -> Result<Vec<CatalogStar>> {
    if bytes.len() < HEADER_LEN {
        return Err(Error::Parse("a star database file is too short".into()));
    }
    let record = bytes[HEADER_LEN - 1] as usize;
    if record != 5 && record != 6 {
        return Err(Error::Parse(format!(
            "unknown star record size {record} in a star database file"
        )));
    }
    let mut stars = Vec::new();
    let mut dec9 = 0i32;
    let mut mag = f64::NAN;
    for rec in bytes[HEADER_LEN..].chunks_exact(record) {
        if rec[0] == 0xFF && rec[1] == 0xFF && rec[2] == 0xFF {
            dec9 = rec[3] as i32 - 128;
            mag = (rec[4] as f64 - 16.0) / 10.0;
            // Sections run from bright to faint, so we can stop.
            if mag > faint_limit {
                break;
            }
            continue;
        }
        if !mag.is_finite() {
            return Err(Error::Parse(
                "a star database file has a star before its first section header".into(),
            ));
        }
        let ra_raw = rec[0] as u32 | (rec[1] as u32) << 8 | (rec[2] as u32) << 16;
        let dec_raw = rec[3] as i32 | (rec[4] as i32) << 8 | dec9 << 16;
        stars.push(CatalogStar {
            ra_deg: ra_raw as f64 * 360.0 / 16_777_215.0,
            dec_deg: dec_raw as f64 * 90.0 / (128.0 * 65536.0 - 1.0),
            v_mag: mag,
        });
    }
    Ok(stars)
}

/// An ASTAP V50 star database in a folder on this computer.
pub struct AstapDatabase {
    dir: PathBuf,
}

impl AstapDatabase {
    pub fn open(dir: &Path) -> Result<Self> {
        if !dir.is_dir() {
            return Err(Error::Analysis(format!(
                "The star database folder \"{}\" was not found. Set it in File > Preferences.",
                dir.display()
            )));
        }
        let db = Self {
            dir: dir.to_path_buf(),
        };
        let any = std::fs::read_dir(dir)?.flatten().any(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n.starts_with("v50_") && n.ends_with(".1476")
        });
        if !any {
            return Err(Error::Analysis(format!(
                "No V50 star database files (v50_….1476) were found in \"{}\". \
                 Check the folder in File > Preferences.",
                dir.display()
            )));
        }
        Ok(db)
    }

    fn area_path(&self, ring: usize, cell: u32) -> Option<PathBuf> {
        let wanted = format!("v50_{ring:02}{cell:02}.1476");
        std::fs::read_dir(&self.dir)
            .ok()?
            .flatten()
            .find(|e| e.file_name().to_string_lossy().to_lowercase() == wanted)
            .map(|e| e.path())
    }

    /// All stars within `radius_deg` of a position, no fainter than `faint_limit`.
    pub fn stars_in_field(
        &self,
        ra_deg: f64,
        dec_deg: f64,
        radius_deg: f64,
        faint_limit: f64,
    ) -> Result<Vec<CatalogStar>> {
        let mut out = Vec::new();
        let mut missing = Vec::new();
        for (ring, cell) in areas_for(ra_deg, dec_deg, radius_deg) {
            let Some(path) = self.area_path(ring, cell) else {
                missing.push(format!("v50_{ring:02}{cell:02}.1476"));
                continue;
            };
            let bytes = std::fs::read(&path)?;
            out.extend(
                decode_area(&bytes, faint_limit)?
                    .into_iter()
                    .filter(|s| separation_deg(ra_deg, dec_deg, s.ra_deg, s.dec_deg) <= radius_deg),
            );
        }
        if !missing.is_empty() {
            return Err(Error::Analysis(format!(
                "The star database in \"{}\" is missing files for this part of the sky: {}.",
                self.dir.display(),
                missing.join(", ")
            )));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(record: u8, body: &[u8]) -> Vec<u8> {
        let mut v = vec![b' '; HEADER_LEN];
        v[HEADER_LEN - 1] = record;
        v.extend_from_slice(body);
        v
    }

    #[test]
    fn sirius_from_the_documentation() {
        // ASTAP's own example: RA C3 06 48 and Dec D7 39 E8 for Sirius.
        // The top declination byte E8 is 0x68 + 128 = -24 + 128 in a section header.
        let body = [
            0xFF,
            0xFF,
            0xFF,
            (-24i32 + 128) as u8,
            (-1.5f64 * 10.0 + 16.0) as u8, // mag -1.5 → 1
            0xC3,
            0x06,
            0x48,
            0xD7,
            0x39,
        ];
        let stars = decode_area(&file(5, &body), 20.0).unwrap();
        assert_eq!(stars.len(), 1);
        let s = stars[0];
        assert!((s.ra_deg / 15.0 - 6.75247662).abs() < 1e-6, "{}", s.ra_deg);
        assert!((s.dec_deg + 16.7161401).abs() < 1e-6, "{}", s.dec_deg);
        assert!((s.v_mag + 1.5).abs() < 1e-9);
    }

    #[test]
    fn six_byte_records_and_the_faint_limit() {
        let body = [
            0xFF, 0xFF, 0xFF, 128, 66, 0, // mag 5.0
            0x00, 0x00, 0x00, 0x00, 0x00, 0x05, // a star
            0xFF, 0xFF, 0xFF, 128, 116, 0, // mag 10.0
            0x00, 0x00, 0x80, 0x00, 0x00, 0x05,
        ];
        let all = decode_area(&file(6, &body), 12.0).unwrap();
        assert_eq!(all.len(), 2);
        assert!((all[0].v_mag - 5.0).abs() < 1e-9);
        assert!((all[1].ra_deg - 180.0).abs() < 1e-3);
        let bright = decode_area(&file(6, &body), 8.0).unwrap();
        assert_eq!(bright.len(), 1);
    }

    #[test]
    fn a_missing_or_empty_folder_gives_a_clear_error() {
        let missing = AstapDatabase::open(Path::new("/no/such/folder"))
            .err()
            .unwrap();
        assert!(missing.to_string().contains("was not found"), "{missing}");
        let dir = std::env::temp_dir().join("festar_empty_astap_test");
        std::fs::create_dir_all(&dir).unwrap();
        let empty = AstapDatabase::open(&dir).err().unwrap();
        assert!(
            empty.to_string().contains("No V50 star database files"),
            "{empty}"
        );
    }

    #[test]
    fn rejects_bad_files() {
        assert!(decode_area(&[0; 10], 15.0).is_err());
        assert!(decode_area(&file(9, &[]), 15.0).is_err());
    }

    #[test]
    fn area_numbers_match_astaps_table() {
        // Tile 1914 of the sample: ring 19 (dec 0 to 5.14), cell 14, RA 67.8–73.0.
        let a = areas_for(70.0, 2.0, 0.1);
        assert_eq!(a, vec![(19, 14)]);
        // The cell counts add up to ASTAP's 1476 areas.
        assert_eq!(CELLS.iter().sum::<u32>(), 1476);
    }

    #[test]
    fn a_field_on_the_ra_wrap_uses_both_sides() {
        let a = areas_for(0.1, 2.0, 1.0);
        assert!(a.contains(&(19, 1)) && a.contains(&(19, 69)));
    }
}
