//! Gaia DR3 and DR4 epoch photometry, from the ESA Gaia archive.
//!
//! The star is found by position (from VSX) with an ADQL cone search on the
//! archive's TAP service, and its individual G, BP and RP measurements are
//! then fetched from the archive's data server. Epoch photometry exists only
//! for stars Gaia flagged as variable (about 10 million sources).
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

/// Gaia times are barycentric JD minus this offset (days).
pub const TIME_OFFSET: f64 = 2_455_197.5;

/// Search radius around the catalogue position, in arcseconds.
const SEARCH_RADIUS_ARCSEC: f64 = 5.0;

/// 2.5 / ln(10): converts a relative flux error into a magnitude error.
const MAG_PER_FLUX: f64 = 1.085_736_204_758_129_6;

/// Which Gaia data release to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Release {
    Dr3,
    Dr4,
}

impl Release {
    /// "Gaia DR3" or "Gaia DR4".
    pub fn label(self) -> &'static str {
        match self {
            Release::Dr3 => "Gaia DR3",
            Release::Dr4 => "Gaia DR4",
        }
    }

    fn source_table(self) -> &'static str {
        match self {
            Release::Dr3 => "gaiadr3.gaia_source",
            Release::Dr4 => "gaiadr4.gaia_source",
        }
    }

    fn id_prefix(self) -> &'static str {
        match self {
            Release::Dr3 => "Gaia+DR3",
            Release::Dr4 => "Gaia+DR4",
        }
    }
}

/// A Gaia source id from text such as `4066351347261321472` or
/// `Gaia DR3 4066351347261321472`.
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
pub fn cone_search_url(release: Release, ra_deg: f64, dec_deg: f64) -> String {
    // DR3 says outright which sources have epoch photometry. For DR4 we ask
    // for Gaia's variability flag instead, and the data server decides.
    let flag = match release {
        Release::Dr3 => "has_epoch_photometry",
        Release::Dr4 => "phot_variable_flag",
    };
    let table = release.source_table();
    let query = format!(
        "SELECT TOP 10 source_id, phot_g_mean_mag, {flag}, \
         DISTANCE(POINT('ICRS', ra, dec), POINT('ICRS', {ra_deg}, {dec_deg})) AS dist \
         FROM {table} \
         WHERE 1 = CONTAINS(POINT('ICRS', ra, dec), CIRCLE('ICRS', {ra_deg}, {dec_deg}, {r})) \
         ORDER BY dist ASC",
        r = SEARCH_RADIUS_ARCSEC / 3600.0
    );
    format!(
        "{TAP_URL}?REQUEST=doQuery&LANG=ADQL&FORMAT=csv&QUERY={}",
        encode_query_value(&query)
    )
}

/// Where a source's epoch photometry can be downloaded as CSV.
pub fn epoch_photometry_url(release: Release, source_id: u64) -> String {
    let prefix = release.id_prefix();
    format!(
        "{DATA_URL}?ID={prefix}+{source_id}&RETRIEVAL_TYPE=EPOCH_PHOTOMETRY&FORMAT=csv&DATA_STRUCTURE=INDIVIDUAL&USE_ZIP_ALWAYS=false"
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

/// Pick the source to fetch from a cone-search response (CSV, nearest first).
pub fn pick_source(release: Release, csv_text: &str) -> Result<u64> {
    match release {
        Release::Dr3 => pick_source_dr3(csv_text),
        Release::Dr4 => pick_source_dr4(csv_text),
    }
}

/// DR4: the nearest source Gaia flags as variable, or the nearest source if
/// none is flagged. Whether it has epoch photometry is for the data server
/// to say.
fn pick_source_dr4(csv_text: &str) -> Result<u64> {
    let mut rdr = csv_reader(csv_text);
    let headers = rdr
        .headers()
        .map_err(|e| Error::Parse(e.to_string()))?
        .clone();
    let col = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));
    let (Some(id_col), Some(flag_col)) = (col("source_id"), col("phot_variable_flag")) else {
        return Err(Error::Parse(
            "the Gaia archive's answer had no source_id column".into(),
        ));
    };
    let mut nearest: Option<u64> = None;
    for record in rdr.records().flatten() {
        let Some(id) = record.get(id_col).and_then(|s| s.parse::<u64>().ok()) else {
            continue;
        };
        if record
            .get(flag_col)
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

fn pick_source_dr3(csv_text: &str) -> Result<u64> {
    let mut rdr = csv_reader(csv_text);
    let headers = rdr
        .headers()
        .map_err(|e| Error::Parse(e.to_string()))?
        .clone();
    let col = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));
    let (Some(id_col), Some(flag_col)) = (col("source_id"), col("has_epoch_photometry")) else {
        return Err(Error::Parse(
            "the Gaia archive's answer had no source_id column".into(),
        ));
    };
    let mut nearest: Option<(String, String)> = None;
    for record in rdr.records().flatten() {
        if nearest.is_none() {
            nearest = Some((
                record.get(id_col).unwrap_or("?").to_string(),
                record.get(flag_col).unwrap_or("?").to_string(),
            ));
        }
        let has = record.get(flag_col).is_some_and(truthy);
        if let (true, Some(id)) = (has, record.get(id_col).and_then(|s| s.parse().ok())) {
            return Ok(id);
        }
    }
    Err(Error::Analysis(match nearest {
        Some((id, flag)) => format!(
            "Gaia DR3 {id} is at this star's position, but the archive says it has no epoch photometry (has_epoch_photometry = {flag}). Only stars Gaia classified as variable have it, and very bright stars are often missing."
        ),
        None => "No Gaia DR3 source was found at this star's position.".into(),
    }))
}

/// Parse the data server's epoch-photometry CSV into observations.
pub fn parse_epoch_photometry(csv_text: &str) -> Result<Vec<Observation>> {
    // Skip comment lines and anything before the header row.
    let start = csv_text
        .lines()
        .scan(0usize, |pos, line| {
            let at = *pos;
            *pos += line.len() + 1;
            Some((at, line))
        })
        .find(|(_, l)| {
            let l = l.to_ascii_lowercase();
            !l.starts_with('#') && l.contains("band") && l.contains("time") && l.contains("mag")
        })
        .map_or(0, |(at, _)| at);
    let csv_text = csv_text.get(start..).unwrap_or(csv_text);
    let mut rdr = csv_reader(csv_text);
    let headers = rdr
        .headers()
        .map_err(|e| Error::Parse(e.to_string()))?
        .clone();
    let col = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));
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

/// Load Gaia epoch photometry for a star named in VSX, or for a Gaia
/// source id typed directly.
pub fn load(http: &dyn HttpClient, release: Release, name_or_id: &str) -> Result<Dataset> {
    let label = release.label();
    let (source_id, mut star) = match parse_source_id(name_or_id) {
        Some(id) => (
            id,
            StarInfo {
                name: format!("{label} {id}"),
                ..StarInfo::default()
            },
        ),
        None => {
            let star = aavso::fetch_star_info(http, name_or_id)?;
            let (Some(ra), Some(dec)) = (star.ra_deg, star.dec_deg) else {
                return Err(Error::Analysis(format!(
                    "VSX has no position for this star; type its {label} source id instead."
                )));
            };
            let found = http.get_text(&cone_search_url(release, ra, dec))?;
            (pick_source(release, &found)?, star)
        }
    };
    let csv_text = http.get_text(&epoch_photometry_url(release, source_id))?;
    let observations = parse_epoch_photometry(&csv_text)?;
    if star.name.is_empty() {
        star.name = format!("{label} {source_id}");
    }
    let mut ds = Dataset {
        star,
        source: format!("{label} {source_id}"),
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
        assert!(cone_search_url(Release::Dr3, 10.5, -20.25).contains("gaiadr3.gaia_source"));
        assert!(cone_search_url(Release::Dr4, 10.5, -20.25).contains("gaiadr4.gaia_source"));
        assert!(epoch_photometry_url(Release::Dr3, 42).contains("ID=Gaia+DR3+42"));
        assert!(epoch_photometry_url(Release::Dr4, 42).contains("ID=Gaia+DR4+42"));
    }

    #[test]
    fn picks_nearest_with_epoch_photometry() {
        let text = "source_id,phot_g_mean_mag,has_epoch_photometry,dist\n\
                    1,12.0,False,0.0001\n2,13.0,True,0.0002\n3,9.0,True,0.0003\n";
        assert_eq!(pick_source(Release::Dr3, text).unwrap(), 2);
        let none = "source_id,phot_g_mean_mag,has_epoch_photometry,dist\n1,12.0,False,0.1\n";
        assert!(
            pick_source(Release::Dr3, none)
                .unwrap_err()
                .to_string()
                .contains("no epoch")
        );
        let empty = "source_id,phot_g_mean_mag,has_epoch_photometry,dist\n";
        assert!(
            pick_source(Release::Dr3, empty)
                .unwrap_err()
                .to_string()
                .contains("No Gaia")
        );
    }

    #[test]
    fn dr4_picks_the_nearest_flagged_variable_else_the_nearest() {
        let text = "source_id,phot_g_mean_mag,phot_variable_flag,dist\n\
                    1,12.0,NOT_AVAILABLE,0.0001\n2,13.0,VARIABLE,0.0002\n";
        assert_eq!(pick_source(Release::Dr4, text).unwrap(), 2);
        let none = "source_id,phot_g_mean_mag,phot_variable_flag,dist\n7,12.0,NOT_AVAILABLE,0.1\n";
        assert_eq!(pick_source(Release::Dr4, none).unwrap(), 7);
        let empty = "source_id,phot_g_mean_mag,phot_variable_flag,dist\n";
        assert!(pick_source(Release::Dr4, empty).is_err());
        assert_eq!(
            parse_source_id("Gaia DR4 2125982599343482624"),
            Some(2125982599343482624)
        );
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

    #[test]
    fn rejects_unexpected_tables() {
        assert!(parse_epoch_photometry("a,b\n1,2\n").is_err());
    }
}
