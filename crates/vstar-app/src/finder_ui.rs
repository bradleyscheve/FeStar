//! The "Finder chart" popup: a chart of the loaded star with comparison stars,
//! from AAVSO's VSP or drawn here from a local ASTAP V50 star database.

use egui::{Color32, Context, Pos2, Stroke, TextureHandle, vec2};
use serde::{Deserialize, Serialize};
use vstar_core::finder::{self, CatalogStar};
use vstar_core::http::ReqwestClient;
use vstar_core::sources::astap::AstapDatabase;
use vstar_core::sources::vsp::{self, Chart};
use vstar_core::{Error, Result};

use crate::task::Task;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FinderSource {
    #[default]
    Vsp,
    LocalDatabase,
}

/// Where finder charts come from, set in File > Preferences.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FinderSettings {
    pub source: FinderSource,
    /// Folder holding the ASTAP V50 files; the system's usual place unless changed.
    pub database_dir: String,
    /// Local charts leave out stars fainter than this.
    pub faint_limit: f64,
}

impl Default for FinderSettings {
    fn default() -> Self {
        Self {
            source: FinderSource::Vsp,
            database_dir: finder::default_database_dir().display().to_string(),
            faint_limit: finder::DEFAULT_FAINT_LIMIT,
        }
    }
}

impl FinderSettings {
    /// Fill the folder in again if the saved value is empty.
    pub fn fill_defaults(&mut self) {
        if self.database_dir.trim().is_empty() {
            self.database_dir = finder::default_database_dir().display().to_string();
        }
    }
}

/// The star the chart is for.
#[derive(Clone)]
pub struct FinderTarget {
    pub name: String,
    pub ra_deg: Option<f64>,
    pub dec_deg: Option<f64>,
    /// A typical magnitude of the star, to pick comparison stars like it.
    pub typical_mag: f64,
}

/// A chart drawn here from the local database.
struct LocalChart {
    /// Chart size in arcminutes.
    fov: f64,
    /// Offsets from the centre in arcminutes (east, north) of the background stars.
    background: Vec<(f64, f64, f64)>,
    /// Comparison stars: east, north, label.
    comparison: Vec<(f64, f64, String)>,
    faint_limit: f64,
}

enum Fetched {
    Vsp(Chart, egui::ColorImage),
    Local(LocalChart),
}

#[derive(Default)]
pub struct FinderState {
    open: bool,
    target: Option<FinderTarget>,
    fov: f64,
    settings: Option<FinderSettings>,
    task: Option<Task<Fetched>>,
    chart: Option<Chart>,
    texture: Option<TextureHandle>,
    local: Option<LocalChart>,
    error: Option<String>,
}

/// The most background stars drawn, brightest first, so wide charts stay clear.
const MAX_BACKGROUND_STARS: usize = 3000;

fn build_local_chart(
    target: &FinderTarget,
    fov: f64,
    settings: &FinderSettings,
) -> Result<LocalChart> {
    let (Some(ra), Some(dec)) = (target.ra_deg, target.dec_deg) else {
        return Err(Error::Analysis(
            "FeStar doesn't know this star's position, so it can't make a local chart.".into(),
        ));
    };
    let db = AstapDatabase::open(std::path::Path::new(settings.database_dir.trim()))?;
    // The chart is a square; read a circle that covers its corners.
    let radius = fov / 2.0 * std::f64::consts::SQRT_2 / 60.0;
    let field = db.stars_in_field(ra, dec, radius, settings.faint_limit)?;
    let half = fov / 2.0;
    let in_square: Vec<(CatalogStar, f64, f64)> = field
        .into_iter()
        .map(|s| {
            let (x, y) = finder::project(ra, dec, s.ra_deg, s.dec_deg);
            (s, x, y)
        })
        .filter(|(_, x, y)| x.abs() <= half && y.abs() <= half)
        .collect();
    let stars: Vec<CatalogStar> = in_square.iter().map(|(s, _, _)| *s).collect();
    let comps = finder::comparison_stars(
        &stars,
        ra,
        dec,
        target.typical_mag,
        settings.faint_limit,
        fov * 0.05,
    );
    let comparison = comps
        .iter()
        .map(|s| {
            let (x, y) = finder::project(ra, dec, s.ra_deg, s.dec_deg);
            (x, y, finder::magnitude_label(s.v_mag))
        })
        .collect();
    let mut background: Vec<(f64, f64, f64)> = in_square
        .iter()
        .map(|(s, x, y)| (*x, *y, s.v_mag))
        .collect();
    background.sort_by(|a, b| a.2.total_cmp(&b.2));
    background.truncate(MAX_BACKGROUND_STARS);
    Ok(LocalChart {
        fov,
        background,
        comparison,
        faint_limit: settings.faint_limit,
    })
}

impl FinderState {
    /// Open the popup and start making the chart for `target`.
    pub fn open(&mut self, ctx: &Context, target: FinderTarget, settings: &FinderSettings) {
        self.open = true;
        if self.fov <= 0.0 {
            self.fov = vsp::DEFAULT_FOV;
        }
        self.target = Some(target);
        self.settings = Some(settings.clone());
        self.reload(ctx);
    }

    fn reload(&mut self, ctx: &Context) {
        let (Some(target), Some(settings)) = (self.target.clone(), self.settings.clone()) else {
            return;
        };
        let fov = self.fov;
        self.chart = None;
        self.texture = None;
        self.local = None;
        self.error = None;
        match settings.source {
            FinderSource::Vsp => {
                self.task = Some(Task::spawn(ctx, "Downloading VSP chart", move |_| {
                    let http = ReqwestClient::new()?;
                    let (chart, bytes) = vsp::fetch_chart(&http, &target.name, fov)?;
                    let img = image::load_from_memory(&bytes)
                        .map_err(|e| Error::Network(format!("couldn't read the chart image: {e}")))?
                        .to_rgba8();
                    let size = [img.width() as usize, img.height() as usize];
                    Ok(Fetched::Vsp(
                        chart,
                        egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
                    ))
                }));
            }
            FinderSource::LocalDatabase => {
                self.task = Some(Task::spawn(ctx, "Making finder chart", move |_| {
                    build_local_chart(&target, fov, &settings).map(Fetched::Local)
                }));
            }
        }
    }

    fn poll(&mut self, ctx: &Context) {
        let Some(result) = self.task.as_ref().and_then(Task::poll) else {
            return;
        };
        self.task = None;
        match result {
            Ok(Fetched::Vsp(chart, image)) => {
                self.texture = Some(ctx.load_texture("vsp_chart", image, Default::default()));
                self.chart = Some(chart);
            }
            Ok(Fetched::Local(chart)) => self.local = Some(chart),
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    pub fn show(&mut self, ctx: &Context) {
        if !self.open {
            return;
        }
        self.poll(ctx);
        let name = self
            .target
            .as_ref()
            .map(|t| t.name.clone())
            .unwrap_or_default();
        let local_source = self
            .settings
            .as_ref()
            .is_some_and(|s| s.source == FinderSource::LocalDatabase);
        let mut open = true;
        egui::Window::new(format!("Finder chart: {name}"))
            .open(&mut open)
            .default_size([620.0, 680.0])
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Chart size");
                    let before = self.fov;
                    egui::ComboBox::from_id_salt("finder_fov")
                        .selected_text(format!("{} arcmin", self.fov))
                        .show_ui(ui, |ui| {
                            for f in vsp::FOVS {
                                ui.selectable_value(&mut self.fov, f, format!("{f} arcmin"));
                            }
                        });
                    if self.fov != before {
                        self.reload(ctx);
                    }
                    ui.weak(if local_source {
                        "Source: local star database"
                    } else {
                        "Source: AAVSO VSP"
                    });
                });
                if self.task.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(if local_source {
                            "Making the chart from the local star database…"
                        } else {
                            "Downloading the chart from AAVSO VSP…"
                        });
                    });
                }
                if let Some(e) = &self.error {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                    if !local_source {
                        ui.label("The star name must be one that VSP knows.");
                        ui.hyperlink_to("Open VSP on the web ↗", "https://apps.aavso.org/v2/vsp/");
                    }
                    if ui.button("Try again").clicked() {
                        self.reload(ctx);
                    }
                }
                if let Some(chart) = &self.chart {
                    ui.label(format!(
                        "Field of view {} arcmin, comparison stars to magnitude {}. Chart {}.",
                        self.fov, chart.mag_limit, chart.chart_id
                    ));
                    ui.hyperlink_to("Open in VSP on the web ↗", &chart.page_url);
                }
                if let Some(local) = &self.local {
                    ui.label(format!(
                        "Field of view {} arcmin, stars to magnitude {}. Labels are approx. V \
                         (from Gaia), in tenths of a magnitude.",
                        local.fov, local.faint_limit
                    ));
                }
                if let Some(tex) = &self.texture {
                    // Fit the whole chart in the window, keeping its shape.
                    let avail = ui.available_size().max(egui::vec2(100.0, 100.0));
                    let size = tex.size_vec2();
                    let scale = (avail.x / size.x).min(avail.y / size.y);
                    ui.centered_and_justified(|ui| {
                        ui.image((tex.id(), size * scale));
                    });
                }
                if let Some(local) = &self.local {
                    draw_local_chart(ui, local, &name);
                }
            });
        self.open = open;
    }
}

/// Draw the chart as an AAVSO-style finder: white sky, black stars, north up
/// and east to the left, the target ringed and the comparison stars labelled.
fn draw_local_chart(ui: &mut egui::Ui, chart: &LocalChart, name: &str) {
    let avail = ui.available_size().max(vec2(100.0, 100.0));
    let side = avail.x.min(avail.y).max(100.0);
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::WHITE);
    let half = chart.fov / 2.0;
    let to_screen = |x: f64, y: f64| -> Pos2 {
        // East is to the left, north is up.
        Pos2::new(
            rect.center().x - (x / half) as f32 * side / 2.0,
            rect.center().y - (y / half) as f32 * side / 2.0,
        )
    };
    let ink = Color32::BLACK;
    for &(x, y, mag) in &chart.background {
        // Brighter stars are bigger.
        let r = (0.8 + (chart.faint_limit - mag).max(0.0) * 0.35).min(6.0) as f32;
        painter.circle_filled(to_screen(x, y), r, ink);
    }
    // The target.
    let c = rect.center();
    let ring = Stroke::new(1.6, Color32::from_rgb(200, 30, 30));
    painter.circle_stroke(c, 14.0, ring);
    painter.text(
        c + vec2(18.0, -18.0),
        egui::Align2::LEFT_BOTTOM,
        name,
        egui::FontId::proportional(13.0),
        Color32::from_rgb(200, 30, 30),
    );
    // The comparison stars.
    let font = egui::FontId::proportional(14.0);
    for (x, y, label) in &chart.comparison {
        let p = to_screen(*x, *y);
        painter.circle_stroke(p, 7.0, Stroke::new(1.2, Color32::from_rgb(20, 70, 170)));
        painter.text(
            p + vec2(10.0, -2.0),
            egui::Align2::LEFT_BOTTOM,
            label,
            font.clone(),
            Color32::from_rgb(20, 70, 170),
        );
    }
    // North and east arrows, and a scale bar.
    let corner = rect.left_top() + vec2(60.0, 40.0);
    let arrow = Stroke::new(1.5, ink);
    painter.arrow(corner, vec2(0.0, -22.0), arrow);
    painter.arrow(corner, vec2(-22.0, 0.0), arrow);
    painter.text(
        corner + vec2(-3.0, -26.0),
        egui::Align2::LEFT_BOTTOM,
        "N",
        egui::FontId::proportional(12.0),
        ink,
    );
    painter.text(
        corner + vec2(-34.0, 6.0),
        egui::Align2::LEFT_BOTTOM,
        "E",
        egui::FontId::proportional(12.0),
        ink,
    );
    // The scale bar is about a fifth of the chart, rounded to a tidy number.
    let nice = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 180.0];
    let want = chart.fov / 5.0;
    let bar = nice
        .iter()
        .copied()
        .rfind(|n| *n <= want)
        .unwrap_or(nice[0]);
    let len = (bar / chart.fov) as f32 * side;
    let from = Pos2::new(rect.left() + 14.0, rect.bottom() - 16.0);
    painter.line_segment([from, from + vec2(len, 0.0)], Stroke::new(2.0, ink));
    painter.text(
        from + vec2(0.0, -4.0),
        egui::Align2::LEFT_BOTTOM,
        format!("{bar} arcmin"),
        egui::FontId::proportional(12.0),
        ink,
    );
}
