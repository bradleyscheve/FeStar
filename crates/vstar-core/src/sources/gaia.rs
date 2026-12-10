//! Gaia DR4 epoch photometry, from the ESA Gaia archive.
//!
//! The star is found by position (from VSX) with an ADQL cone search on the
//! archive's TAP service, and its individual G, BP and RP measurements are
//! then fetched from the archive's data server. DR4 publishes epoch
//! photometry for the whole catalogue (DR3 had it only for about 10 million
//! variable stars).
//!
//! The bulk files at <https://cdn.gea.esac.esa.int/Gaia/> hold the same data
//! for the whole sky, which is too large to search by star name.

use super::aavso;
use super::encode_query_value;
use crate::bands;
use crate::error::{Error, Result};
use crate::http::HttpClient;
use crate::model::{Dataset, Observation, StarInfo};

const TAP_URL: &str = "https://gea.esac.esa.int/tap-server/tap/sync";
const DATA_URL: &str = "https://gea.esac.esa.int/data-server/data";

/// Gaia times are barycentric JD (TCB) minus this offset (days), in DR3 and DR4.
pub const TIME_OFFSET: f64 = 2_455_197.5;

/// Search radius around the catalogue position, in arcseconds.
const SEARCH_RADIUS_ARCSEC: f64 = 5.0;

/// 2.5 / ln(10): converts a relative flux error into a magnitude error.
const MAG_PER_FLUX: f64 = 1.085_736_204_758_129_6;

/// A Gaia source id from text such as `4066351347261321472` or
/// `Gaia DR4 4066351347261321472` (a DR3 designation is accepted too).
pub fn parse_source_id(text: &str) -> Option<u64> {
    let t = text.trim();
    let t = t
        .strip_prefix_ignore_case("gaia")
        .map_or(t, |r| r.trim_start());
    let t = t
        .strip_prefix_ignore_case("dr3")
        .or_else(|| t.strip_prefix_ignore_case("dr4"))
        .map_or(t, |r| r.trim_start());
    let t = t.trim_start_matches(['-', ':']).trim();
    if t.len() >= 10 && t.bytes().all(|b| b.is_ascii_digit()) {
        t.parse().ok()
    } else {
        None
    }
}

trait StripPrefixIgnoreCase {
    fn strip_prefix_ignore_case(&self, prefix: &str) -> Option<&str>;
}

impl StripPrefixIgnoreCase for str {
    fn strip_prefix_ignore_case(&self, prefix: &str) -> Option<&str> {
        let head = self.get(..prefix.len())?;
        head.eq_ignore_ascii_case(prefix)
            .then(|| &self[prefix.len()..])
    }
}

/// The ADQL cone search that finds Gaia sources near a position.
pub fn cone_search_url(ra_deg: f64, dec_deg: f64) -> String {
    let query = format!(
        "SELECT TOP 10 source_id, phot_g_mean_mag, phot_variable_flag, \
         DISTANCE(POINT('ICRS', ra, dec), POINT('ICRS', {ra_deg}, {dec_deg})) AS dist \
         FROM gaiadr4.gaia_source \
         WHERE 1 = CONTAINS(POINT('ICRS', ra, dec), CIRCLE('ICRS', {ra_deg}, {dec_deg}, {r})) \
         ORDER BY dist ASC",
        r = SEARCH_RADIUS_ARCSEC / 3600.0
    );
    format!(
        "{TAP_URL}?REQUEST=doQuery&LANG=ADQL&FORMAT=csv&QUERY={}",
        encode_query_value(&query)
    )
}

/// Where a source's DR4 epoch photometry can be downloaded as CSV. (The
/// archive retired the `INDIVIDUAL` structure DR3 used: `DATAMODEL_STANDARD`
/// gives one row per transit with G, BP and RP side by side.)
pub fn epoch_photometry_url(source_id: u64) -> String {
    format!(
        "{DATA_URL}?ID={source_id}&RELEASE=Gaia+DR4&RETRIEVAL_TYPE=EPOCH_PHOTOMETRY&FORMAT=csv&DATA_STRUCTURE=DATAMODEL_STANDARD"
    )
}

fn csv_reader(text: &str) -> csv::Reader<&[u8]> {
    csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(text.as_bytes())
}

fn truthy(s: &str) -> bool {
    matches!(s.to_ascii_lowercase().as_str(), "true" | "t" | "1")
}

/// Pick the source to load from a cone-search response (CSV, nearest
/// first): the nearest one Gaia flags as variable, or else the nearest one.
/// (In DR4 every source has epoch photometry.)
pub fn pick_source(csv_text: &str) -> Result<u64> {
    let mut rdr = csv_reader(csv_text);
    let headers = rdr
        .headers()
        .map_err(|e| Error::Parse(e.to_string()))?
        .clone();
    let col = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));
    let Some(id_col) = col("source_id") else {
        return Err(Error::Parse(
            "the Gaia archive's answer had no source_id column".into(),
        ));
    };
    let flag_col = col("phot_variable_flag");
    let mut nearest = None;
    for record in rdr.records().flatten() {
        let Some(id) = record.get(id_col).and_then(|s| s.parse::<u64>().ok()) else {
            continue;
        };
        if flag_col
            .and_then(|c| record.get(c))
            .is_some_and(|f| f.eq_ignore_ascii_case("VARIABLE"))
        {
            return Ok(id);
        }
        nearest.get_or_insert(id);
    }
    nearest.ok_or_else(|| {
        Error::Analysis("No Gaia DR4 source was found at this star's position.".into())
    })
}

/// Parse the data server's epoch-photometry CSV into observations.
pub fn parse_epoch_photometry(csv_text: &str) -> Result<Vec<Observation>> {
    // Skip comment lines and anything before the header row.
    let start = csv_text
        // split_inclusive keeps each line's own "\n" or "\r\n", so the
        // offsets stay right whatever line endings the archive sends.
        .split_inclusive('\n')
        .scan(0usize, |pos, line| {
            let at = *pos;
            *pos += line.len();
            Some((at, line.trim_end_matches(['\r', '\n'])))
        })
        .find(|(_, l)| {
            let l = l.to_ascii_lowercase();
            !l.starts_with('#') && l.contains("time") && l.contains("mag")
        })
        .map_or(0, |(at, _)| at);
    let csv_text = csv_text.get(start..).unwrap_or(csv_text);
    let mut rdr = csv_reader(csv_text);
    let headers = rdr
        .headers()
        .map_err(|e| Error::Parse(e.to_string()))?
        .clone();
    let col = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));
    // DR4: one row per transit, with g_obs_time, g_mag, bp_obs_time, ...
    if col("g_obs_time").is_some() {
        return parse_by_transit(&mut rdr, &col);
    }
    let (Some(band_col), Some(time_col), Some(mag_col)) = (col("band"), col("time"), col("mag"))
    else {
        let head: String = csv_text.chars().take(300).collect();
        return Err(Error::Parse(format!(
            "the Gaia epoch photometry had no band, time and mag columns. The archive sent: {head}"
        )));
    };
    let foe_col = col("flux_over_error");
    let rejected_col = col("rejected_by_photometry");

    let mut out = Vec::new();
    for record in rdr.records().flatten() {
        let band = match record
            .get(band_col)
            .unwrap_or("")
            .to_ascii_uppercase()
            .as_str()
        {
            "G" => bands::GAIA_G,
            "BP" => bands::GAIA_BP,
            "RP" => bands::GAIA_RP,
            _ => continue,
        };
        let (Some(time), Some(mag)) = (
            record.get(time_col).and_then(|s| s.parse::<f64>().ok()),
            record.get(mag_col).and_then(|s| s.parse::<f64>().ok()),
        ) else {
            continue;
        };
        if !time.is_finite() || !mag.is_finite() {
            continue;
        }
        if rejected_col.is_some_and(|c| record.get(c).is_some_and(truthy)) {
            continue;
        }
        let mut obs = Observation::new(time + TIME_OFFSET, mag, band);
        if let Some(foe) = foe_col
            .and_then(|c| record.get(c))
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|f| f.is_finite() && *f > 0.0)
        {
            obs.error = MAG_PER_FLUX / foe;
        }
        obs.observer = Some("Gaia".into());
        out.push(obs);
    }
    if out.is_empty() {
        return Err(Error::Analysis(
            "the Gaia epoch photometry contained no usable measurements".into(),
        ));
    }
    Ok(out)
}

/// DR4's layout: each row is one transit, with a time, magnitude and
/// flux-over-error for each of G, BP and RP (blank where a band is missing).
fn parse_by_transit(
    rdr: &mut csv::Reader<&[u8]>,
    col: &dyn Fn(&str) -> Option<usize>,
) -> Result<Vec<Observation>> {
    let bands_cols: Vec<(&str, usize, usize, Option<usize>)> = [
        ("g", bands::GAIA_G),
        ("bp", bands::GAIA_BP),
        ("rp", bands::GAIA_RP),
    ]
    .into_iter()
    .filter_map(|(p, band)| {
        Some((
            band,
            col(&format!("{p}_obs_time"))?,
            col(&format!("{p}_mag"))?,
            col(&format!("{p}_flux_over_error")),
        ))
    })
    .collect();
    let mut out = Vec::new();
    for record in rdr.records().flatten() {
        for &(band, time_col, mag_col, foe_col) in &bands_cols {
            let number = |c: usize| {
                record
                    .get(c)
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|v| v.is_finite())
            };
            let (Some(time), Some(mag)) = (number(time_col), number(mag_col)) else {
                continue;
            };
            let mut obs = Observation::new(time + TIME_OFFSET, mag, band);
            if let Some(foe) = foe_col.and_then(number).filter(|f| *f > 0.0) {
                obs.error = MAG_PER_FLUX / foe;
            }
            obs.observer = Some("Gaia".into());
            out.push(obs);
        }
    }
    if out.is_empty() {
        return Err(Error::Analysis(
            "the Gaia epoch photometry contained no usable measurements".into(),
        ));
    }
    Ok(out)
}

/// Load Gaia DR4 epoch photometry for a star named in VSX, or for a Gaia
/// source id typed directly.
pub fn load(http: &dyn HttpClient, name_or_id: &str) -> Result<Dataset> {
    let (source_id, mut star) = match parse_source_id(name_or_id) {
        Some(id) => (
            id,
            StarInfo {
                name: format!("Gaia DR4 {id}"),
                ..StarInfo::default()
            },
        ),
        None => {
            let star = aavso::fetch_star_info(http, name_or_id)?;
            let (Some(ra), Some(dec)) = (star.ra_deg, star.dec_deg) else {
                return Err(Error::Analysis(
                    "VSX has no position for this star; type its Gaia DR3 source id instead."
                        .into(),
                ));
            };
            let found = http.get_text(&cone_search_url(ra, dec))?;
            (pick_source(&found)?, star)
        }
    };
    // The data server sometimes drops a request when it is busy: try once more.
    let url = epoch_photometry_url(source_id);
    let csv_text = match http.get_text(&url) {
        Err(Error::Network(_)) => http.get_text(&url)?,
        other => other?,
    };
    if csv_text.trim().is_empty() {
        return Err(Error::Analysis(format!(
            "the Gaia archive has no DR4 epoch photometry for source {source_id}"
        )));
    }
    let observations = parse_epoch_photometry(&csv_text)?;
    if star.name.is_empty() {
        star.name = format!("Gaia DR4 {source_id}");
    }
    let mut ds = Dataset {
        star,
        source: format!("Gaia DR4 {source_id}"),
        observations,
    };
    ds.sort_by_jd();
    Ok(ds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_ids() {
        assert_eq!(
            parse_source_id("Gaia DR3 4066351347261321472"),
            Some(4066351347261321472)
        );
        assert_eq!(parse_source_id(" 1234567890123 "), Some(1234567890123));
        assert_eq!(parse_source_id("SS Cyg"), None);
        assert_eq!(parse_source_id("12"), None);
    }

    #[test]
    fn urls() {
        assert!(cone_search_url(10.5, -20.25).contains("gaiadr4.gaia_source"));
        let url = epoch_photometry_url(42);
        assert!(url.contains("ID=42&RELEASE=Gaia+DR4"), "{url}");
        assert!(url.contains("DATA_STRUCTURE=DATAMODEL_STANDARD"), "{url}");
    }

    #[test]
    fn picks_the_nearest_variable_source() {
        let text = "source_id,phot_g_mean_mag,phot_variable_flag,dist\n\
                    1,12.0,NON_VARIABLE,0.0001\n2,13.0,VARIABLE,0.0002\n3,9.0,VARIABLE,0.0003\n";
        assert_eq!(pick_source(text).unwrap(), 2);
        // None flagged variable: the nearest.
        let none = "source_id,phot_g_mean_mag,phot_variable_flag,dist\n\
                    7,12.0,NON_VARIABLE,0.1\n8,11.0,,0.2\n";
        assert_eq!(pick_source(none).unwrap(), 7);
        let empty = "source_id,phot_g_mean_mag,phot_variable_flag,dist\n";
        assert!(
            pick_source(empty)
                .unwrap_err()
                .to_string()
                .contains("No Gaia")
        );
    }

    /// The first rows of a real DR4 answer (Gaia DR4 728670102601913728),
    /// the last one without RP.
    #[test]
    fn parses_dr4_rows_by_transit() {
        let text = "solution_id,source_id,transit_id,g_n_obs,g_obs_time,g_flux,g_flux_error,g_flux_over_error,g_mag,bp_obs_time,bp_flux,bp_flux_error,bp_flux_over_error,bp_mag,rp_obs_time,rp_flux,rp_flux_error,rp_flux_over_error,rp_mag,transit_acq_flags,transit_proc_flags,phot_ccd_proc_flags,xp_ccd_info_flags\n\
4545785689505005588,728670102601913728,19898349646010059,8,1756.6927077212033,21705.693,25.924969,837.2505,14.782281,1756.6930270045125,11612.441,57.196857,203.02586,15.169029,1756.6931151790448,16720.719,64.78482,258.09625,14.216519,8496,564,\"(0, 0, 72, 0, 0, 0, 0, 0, 0, 0, 3584, 3584)\",\"(0, 0)\"\n\
4545785689505005588,728670102601913728,22707949597008724,9,1807.50766082682,22245.566,33.268665,668.66425,14.755607,1807.5080015709889,11836.086,53.656548,220.58978,15.148318,,,,,,8368,564,\"(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3584, 3584)\",\"(0, 0)\"\n";
        let obs = parse_epoch_photometry(text).unwrap();
        assert_eq!(obs.len(), 5);
        let g = &obs[0];
        assert_eq!(g.band, bands::GAIA_G);
        assert!((g.jd - (1756.6927077212033 + TIME_OFFSET)).abs() < 1e-9);
        assert!((g.mag - 14.782281).abs() < 1e-9);
        assert!((g.error - MAG_PER_FLUX / 837.2505).abs() < 1e-9);
        assert_eq!(obs[1].band, bands::GAIA_BP);
        assert_eq!(obs[2].band, bands::GAIA_RP);
        assert_eq!(obs.iter().filter(|o| o.band == bands::GAIA_RP).count(), 1);
    }

    #[test]
    fn parses_epoch_photometry() {
        let text = "source_id,transit_id,band,time,mag,flux,flux_error,flux_over_error,rejected_by_photometry,rejected_by_variability,other_flags,solution_id\n\
                    1,10,G,1000.5,12.0,100.0,1.0,100.0,False,False,0,1\n\
                    1,11,BP,1000.5,12.5,50.0,1.0,50.0,False,False,0,1\n\
                    1,12,G,1001.5,12.1,90.0,1.0,90.0,True,False,0,1\n\
                    1,13,RP,1002.5,,,,,False,False,0,1\n";
        let obs = parse_epoch_photometry(text).unwrap();
        assert_eq!(obs.len(), 2);
        assert_eq!(obs[0].band, "GG");
        assert!((obs[0].jd - (1000.5 + TIME_OFFSET)).abs() < 1e-9);
        assert!((obs[0].error - 0.010857).abs() < 1e-5);
        assert_eq!(obs[1].band, "GBP");
    }

    /// Drops the first request for epoch photometry, like a busy server.
    struct FlakyArchive {
        calls: std::sync::Mutex<u32>,
    }

    impl HttpClient for FlakyArchive {
        fn get_text(&self, _url: &str) -> Result<String> {
            let mut n = self.calls.lock().unwrap();
            *n += 1;
            if *n == 1 {
                Err(Error::Network("connection reset".into()))
            } else {
                Ok("source_id,band,time,mag\n1,G,1000.5,12.0\n".into())
            }
        }
    }

    #[test]
    fn a_dropped_download_is_tried_again() {
        let http = FlakyArchive {
            calls: std::sync::Mutex::new(0),
        };
        let ds = load(&http, "Gaia DR3 4066351347261321472").unwrap();
        assert_eq!(ds.observations.len(), 1);
        assert_eq!(*http.calls.lock().unwrap(), 2);
    }

    #[test]
    fn finds_the_header_after_comments_with_windows_line_endings() {
        let text = "# Gaia DR3 epoch photometry\r\n# one\r\n# two\r\n# three\r\n# four\r\n\
                    source_id,band,time,mag\r\n1,G,1000.5,12.0\r\n";
        let obs = parse_epoch_photometry(text).unwrap();
        assert_eq!(obs.len(), 1);
        assert_eq!(obs[0].band, "GG");
    }

    #[test]
    fn rejects_unexpected_tables() {
        assert!(parse_epoch_photometry("a,b\n1,2\n").is_err());
    }
}
