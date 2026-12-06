//! The Spectra tab: the most recent spectra of the star from the AAVSO
//! spectroscopy database (AVSpec).

use std::collections::HashSet;

use egui::{Color32, RichText};
use egui_plot::{HoverPosition, Line, Plot, PlotPoints};
use vstar_core::http::ReqwestClient;
use vstar_core::sources::avspec::{self, Record, SpectrumRow};
use vstar_core::spectra;

use crate::app::VStarApp;
use crate::task::Task;
use crate::theme;

#[path = "line_ui.rs"]
mod line;

/// How many spectra the button loads.
const COUNT: usize = 4;

#[derive(Default)]
pub struct SpectraState {
    task: Option<Task<avspec::Fetched>>,
    /// A "load more" request in progress, and whether the last one found
    /// nothing new.
    more_task: Option<Task<avspec::Fetched>>,
    no_more: bool,
    records: Vec<Record>,
    error: Option<String>,
    /// The star the spectra were asked for.
    star: String,
    /// Whether the tab has been opened for this star.
    pub opened: bool,
    /// Every spectrum AVSpec lists for the star, newest first. The light
    /// curve marks their dates.
    rows: Vec<SpectrumRow>,
    rows_task: Option<Task<Vec<SpectrumRow>>>,
    rows_asked: bool,
    /// A single spectrum fetched after a click on the light curve.
    one_task: Option<Task<avspec::Fetched>>,
    /// Spectra ticked in the Spectra tab, to compare.
    selected: HashSet<u64>,
    /// The spectra in the Spectra Comparison tab, oldest first, once it has
    /// been opened.
    pub compare: Option<Vec<u64>>,
    /// Spectra unticked in the comparison list.
    hidden: HashSet<u64>,
    /// The spectrum under the pointer in the comparison tab, as of the last
    /// frame. It is drawn in full colour; the others are muted.
    hover: Option<u64>,
    /// Spectral lines the user pinned (by wavelength bits).
    pinned: HashSet<u64>,
    /// The two points of the distance measurement, in ångströms.
    measure_a: Option<f64>,
    measure_b: Option<f64>,
    /// The line picked in the Line Measurements tab: an index into `LINES`,
    /// or `LINES.len()` for a typed wavelength.
    line_choice: usize,
    line_custom_nm: f64,
}

/// Spectral lines marked under the comparison chart: name and wavelength
/// in nanometres.
const LINES: [(&str, f64); 12] = [
    ("Ca II K", 393.4),
    ("Ca II H", 396.8),
    ("Hδ", 410.2),
    ("Hγ", 434.0),
    ("He I", 447.1),
    ("He II", 468.6),
    ("Hβ", 486.1),
    ("He II", 541.2),
    ("He I", 587.6),
    ("He II", 656.0),
    ("Hα", 656.3),
    ("He I", 667.8),
];

/// How many spectra the comparison list shows in one column.
/// A flux value in scientific notation, e.g. 1.23e-13.
fn sci(v: f64) -> String {
    format!("{v:.2e}")
}

const PER_COLUMN: usize = 5;

/// A line colour with less saturation and brightness, for spectra that the
/// pointer is not on.
fn muted(c: Color32) -> Color32 {
    let grey = (u16::from(c.r()) + u16::from(c.g()) + u16::from(c.b())) as f32 / 3.0;
    let mix = |v: u8| ((f32::from(v) * 0.5 + grey * 0.5) * 0.72) as u8;
    Color32::from_rgb(mix(c.r()), mix(c.g()), mix(c.b()))
}

/// Linear interpolation of a spectrum's flux at wavelength `x` (in the
/// units of its stored wavelengths).
fn flux_at(w: &[f64], f: &[f64], x: f64) -> Option<f64> {
    let i = w.partition_point(|&k| k < x);
    if i == 0 || i >= w.len() {
        return None;
    }
    let t = (x - w[i - 1]) / (w[i] - w[i - 1]);
    Some(f[i - 1] + t * (f[i] - f[i - 1]))
}

/// Line colours of the comparison chart, in the order spectra are added.
const PALETTE: [Color32; 10] = [
    Color32::from_rgb(66, 133, 244),  // blue
    Color32::from_rgb(52, 199, 89),   // green
    Color32::from_rgb(250, 204, 21),  // yellow
    Color32::from_rgb(251, 146, 60),  // orange
    Color32::from_rgb(239, 68, 68),   // red
    Color32::from_rgb(168, 85, 247),  // purple
    Color32::from_rgb(236, 72, 153),  // pink
    Color32::from_rgb(34, 211, 238),  // cyan
    Color32::from_rgb(160, 110, 70),  // brown
    Color32::from_rgb(160, 160, 160), // grey
];

impl SpectraState {
    pub fn request(&mut self, ctx: &egui::Context, star: &str) {
        let name = star.to_string();
        self.star = name.clone();
        self.error = None;
        self.no_more = false;
        self.more_task = None;
        self.opened = true;
        self.task = Some(Task::spawn(
            ctx,
            format!("Loading spectra of {name} from AVSpec"),
            move |_| {
                let http = ReqwestClient::new()?;
                avspec::latest(&http, &name, 0, COUNT)
            },
        ));
    }

    /// Fetch the next few spectra after those already shown.
    fn request_more(&mut self, ctx: &egui::Context) {
        let name = self.star.clone();
        let shown: Vec<u64> = self.records.iter().map(|r| r.row.id).collect();
        let next: Vec<SpectrumRow> = self
            .rows
            .iter()
            .filter(|r| !shown.contains(&r.id))
            .take(COUNT)
            .cloned()
            .collect();
        let skip = self.records.len();
        self.error = None;
        self.more_task = Some(Task::spawn(
            ctx,
            format!("Loading more spectra of {name} from AVSpec"),
            move |_| {
                let http = ReqwestClient::new()?;
                if next.is_empty() {
                    avspec::latest(&http, &name, skip, COUNT)
                } else {
                    avspec::fetch(&http, &next)
                }
            },
        ));
    }

    /// Ask AVSpec, once for each star, which spectra exist.
    pub fn ensure_rows(&mut self, ctx: &egui::Context, star: &str) {
        if self.rows_asked || star.trim().is_empty() {
            return;
        }
        self.rows_asked = true;
        self.star = star.to_string();
        let name = star.to_string();
        self.rows_task = Some(Task::spawn(
            ctx,
            format!("Looking for spectra of {name}"),
            move |_| {
                let http = ReqwestClient::new()?;
                avspec::search(&http, &name)
            },
        ));
    }

    /// The spectra to mark on the light curve.
    pub fn marks(&self) -> &[SpectrumRow] {
        &self.rows
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

fn describe(record: &Record) -> String {
    let row = &record.row;
    let mut text = format!("{} · {}", row.observer, row.date);
    if let Some(r) = row.resolution {
        text.push_str(&format!(" · R {r:.0}"));
    }
    if let Some(e) = row.exposure_s.filter(|e| *e > 0.0) {
        text.push_str(&format!(" · {e:.0} s"));
    }
    text
}

impl VStarApp {
    /// Show one spectrum, fetching it first if it is not loaded yet.
    pub(crate) fn open_spectrum(&mut self, ctx: &egui::Context, id: u64) {
        if self.spectra.records.iter().any(|r| r.row.id == id) {
            self.spectra.opened = true;
            self.tab = crate::app::Tab::Spectra;
            return;
        }
        let Some(row) = self.spectra.rows.iter().find(|r| r.id == id).cloned() else {
            return;
        };
        self.spectra.error = None;
        self.spectra.one_task = Some(Task::spawn(
            ctx,
            format!("Loading the spectrum of {}", row.date),
            move |_| {
                let http = ReqwestClient::new()?;
                avspec::fetch(&http, &[row])
            },
        ));
    }

    pub(crate) fn poll_spectra(&mut self) {
        if let Some(result) = self.spectra.rows_task.as_ref().and_then(Task::poll) {
            self.spectra.rows_task = None;
            // No list is not an error worth showing: the star may simply
            // have no spectra, or AVSpec may be out of reach.
            if let Ok(rows) = result {
                self.spectra.rows = rows;
            }
        }
        if let Some(result) = self.spectra.one_task.as_ref().and_then(Task::poll) {
            self.spectra.one_task = None;
            self.spectra.opened = true;
            self.tab = crate::app::Tab::Spectra;
            match result {
                Ok(mut one) => {
                    for rec in one.records.drain(..) {
                        self.spectra.records.retain(|r| r.row.id != rec.row.id);
                        self.spectra.records.insert(0, rec);
                    }
                }
                Err(e) => self.spectra.error = Some(e.to_string()),
            }
        }
        if let Some(result) = self.spectra.more_task.as_ref().and_then(Task::poll) {
            self.spectra.more_task = None;
            match result {
                Ok(mut more) => {
                    self.spectra.no_more = more.tried() < COUNT;
                    if let Some(note) = more.failure_note() {
                        self.show_status_error(note);
                    }
                    self.spectra.records.append(&mut more.records);
                }
                Err(e) => self.spectra.error = Some(e.to_string()),
            }
        }
        let Some(result) = self.spectra.task.as_ref().and_then(Task::poll) else {
            return;
        };
        self.spectra.task = None;
        match result {
            Ok(fetched) => {
                // Show the ones that arrived; say on the status bar which didn't.
                if let Some(note) = fetched.failure_note() {
                    self.show_status_error(note);
                }
                self.spectra.records = fetched.records;
            }
            Err(e) => {
                self.spectra.records.clear();
                self.spectra.error = Some(e.to_string());
            }
        }
    }

    pub(crate) fn show_spectra_tab(&mut self, ui: &mut egui::Ui) {
        let mut compare = false;
        ui.horizontal(|ui| {
            compare = ui
                .add_enabled(
                    !self.spectra.records.is_empty(),
                    egui::Button::new("Compare Spectra"),
                )
                .on_hover_text("Plot the ticked spectra together (all of them if none is ticked)")
                .clicked();
            ui.label(
                RichText::new(format!(
                    "Spectra of {} from the AAVSO spectroscopy database",
                    self.spectra.star
                ))
                .strong(),
            );
            if self.spectra.task.is_some() || self.spectra.one_task.is_some() {
                ui.spinner();
            } else if ui.small_button("Reload").clicked() {
                let star = self.spectra.star.clone();
                self.spectra.request(ui.ctx(), &star);
            }
            ui.hyperlink_to("Open AVSpec ↗", avspec::SEARCH_URL);
        });
        if let Some(error) = &self.spectra.error {
            ui.add_space(6.0);
            ui.colored_label(ui.visuals().error_fg_color, error);
            if self.spectra.records.is_empty() {
                return;
            }
        }
        if self.spectra.task.is_some() {
            ui.add_space(6.0);
            ui.label(RichText::new("Loading…").weak());
            return;
        }
        let nm = self.settings.spectrum_nm;
        let line_color = ui.visuals().strong_text_color();
        let height = ((ui.available_height() - 130.0) / 2.0).max(140.0);
        ui.add_space(4.0);
        let mut more = false;
        egui::ScrollArea::vertical()
            .max_height((ui.available_height() - 36.0).max(100.0))
            .show(ui, |ui| {
                for pair in self.spectra.records.chunks(2) {
                    ui.columns(2, |cols| {
                        for (col, record) in cols.iter_mut().zip(pair) {
                            spectrum_plot(
                                col,
                                record,
                                height,
                                line_color,
                                nm,
                                &mut self.spectra.selected,
                            );
                        }
                    });
                    ui.add_space(8.0);
                }
            });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if self.spectra.more_task.is_some() {
                ui.spinner();
                ui.label(RichText::new("Loading more…").weak());
            } else if self.spectra.no_more {
                ui.label(RichText::new("No more spectra of this star in AVSpec.").weak());
            } else {
                more = ui.button("Load more").clicked();
            }
        });
        if more {
            self.spectra.request_more(ui.ctx());
        }
        if compare {
            self.open_comparison();
        }
    }

    /// Open the Spectra Comparison tab with the ticked spectra, or all of
    /// them when none is ticked.
    fn open_comparison(&mut self) {
        let s = &mut self.spectra;
        let mut chosen: Vec<&Record> = s
            .records
            .iter()
            .filter(|r| s.selected.is_empty() || s.selected.contains(&r.row.id))
            .collect();
        chosen.sort_by(|a, b| a.row.jd.total_cmp(&b.row.jd));
        if s.compare.is_none() {
            // Hα is the line most people want first.
            s.line_choice = LINES.iter().position(|l| l.0 == "Hα").unwrap_or(0);
            s.line_custom_nm = 656.3;
        }
        s.compare = Some(chosen.iter().map(|r| r.row.id).collect());
        s.hidden.clear();
        self.tab = crate::app::Tab::SpectraComparison;
    }

    pub(crate) fn show_comparison_tab(&mut self, ui: &mut egui::Ui) {
        let nm = self.settings.spectrum_nm;
        let s = &mut self.spectra;
        let ids = s.compare.clone().unwrap_or_default();
        let records: Vec<&Record> = ids
            .iter()
            .filter_map(|id| s.records.iter().find(|r| r.row.id == *id))
            .collect();
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Spectra Comparison of {}", s.star)).strong());
            ui.label(RichText::new("Oldest to newest. Untick a spectrum to hide it.").weak());
        });
        if records.is_empty() {
            ui.label("No spectra to compare. Load spectra in the Spectra tab first.");
            return;
        }
        let (scale, unit) = if nm { (0.1, "nm") } else { (1.0, "Å") };
        let label_space = 13.0 * 2.0 + 14.0; // line labels may need two rows
        let list_height = 32.0 * records.len().min(PER_COLUMN) as f32 + 40.0 + label_space;
        let plot_height = (ui.available_height() - list_height).max(160.0);
        let hover_before = s.hover;
        let mut hover_now: Option<u64> = None;
        let saved_text = ui.visuals().override_text_color;
        theme::plot_style(ui);
        let shown = Plot::new(("spectra_comparison", s.star.clone()))
            .height(plot_height)
            .y_axis_label("Flux")
            .y_axis_formatter(|mark, _| sci(mark.value))
            .allow_scroll(false)
            .x_grid_spacer(egui_plot::uniform_grid_spacer(move |input| {
                // Numbers every 50 nm (500 Å), faint lines every 10 nm, and
                // finer steps once zoomed in.
                let u = 10.0 * scale; // one nanometre in chart units
                let zoomed = input.base_step_size < u;
                if zoomed {
                    [u, 5.0 * u, 10.0 * u]
                } else {
                    [10.0 * u, 50.0 * u, 100.0 * u]
                }
            }))
            .label_formatter(move |pos| match pos {
                HoverPosition::NearDataPoint {
                    plot_name,
                    position,
                    ..
                } => Some(format!(
                    "{plot_name}\n{:.1} {unit}\nflux {}",
                    position.x,
                    sci(position.y)
                )),
                HoverPosition::Elsewhere { position } => Some(format!(
                    "{:.1} {unit}\nflux {}",
                    position.x,
                    sci(position.y)
                )),
            })
            .show(ui, |plot| {
                // The spectrum whose line is within a few pixels of the pointer.
                if let Some(p) = plot.pointer_coordinate() {
                    let t = plot.transform();
                    // A line counts as under the pointer within a few pixels
                    // of it, in any direction.
                    let mut best = (8.0_f32, None);
                    let here = t.position_from_point(&p);
                    for r in records.iter().filter(|r| !s.hidden.contains(&r.row.id)) {
                        let w: Vec<f64> =
                            r.spectrum.wavelengths.iter().map(|w| w * scale).collect();
                        for dx in -4..=4 {
                            let x = t
                                .value_from_position(egui::pos2(here.x + dx as f32, here.y))
                                .x;
                            if let Some(f) = flux_at(&w, &r.spectrum.flux, x) {
                                let there = t.position_from_point(&egui_plot::PlotPoint::new(x, f));
                                let d = (there.y - here.y).abs();
                                if d < best.0 {
                                    best = (d, Some(r.row.id));
                                }
                            }
                        }
                    }
                    hover_now = best.1;
                }
                let active = hover_now.or(hover_before);
                for (i, r) in records.iter().enumerate() {
                    if s.hidden.contains(&r.row.id) {
                        continue;
                    }
                    let points: PlotPoints = r
                        .spectrum
                        .wavelengths
                        .iter()
                        .zip(&r.spectrum.flux)
                        .map(|(w, f)| [*w * scale, *f])
                        .collect();
                    let full = PALETTE[i % PALETTE.len()];
                    let on = active == Some(r.row.id);
                    plot.line(
                        Line::new(describe(r), points)
                            .color(if on { full } else { muted(full) })
                            .width(if on { 2.2 } else { 1.4 }),
                    );
                }
            });
        ui.visuals_mut().override_text_color = saved_text;
        // Name the common spectral lines under the wavelength numbers.
        let frame = *shown.transform.frame();
        let axis_bottom = shown.response.rect.bottom();
        let painter = ui.painter().clone();
        let font = egui::FontId::proportional(11.0);
        let ink = ui.visuals().weak_text_color();
        let factor = 10.0 * scale;
        let mut placed: Vec<Vec<(f32, f32)>> = Vec::new();
        for (name, nm_value) in LINES {
            let x = shown
                .transform
                .position_from_point(&egui_plot::PlotPoint::new(nm_value * factor, 0.0))
                .x;
            if x < frame.left() + 4.0 || x > frame.right() - 4.0 {
                continue;
            }
            let galley = ui.fonts_mut(|f| f.layout_no_wrap(name.to_string(), font.clone(), ink));
            let half = galley.size().x / 2.0;
            let row = placed
                .iter()
                .position(|r| {
                    r.iter()
                        .all(|(ox, ohalf)| (x - ox).abs() >= half + ohalf + 4.0)
                })
                .unwrap_or(placed.len());
            if row == placed.len() {
                placed.push(Vec::new());
            }
            placed[row].push((x, half));
            let top = frame.bottom() + 17.0 + row as f32 * 13.0;
            let rect = egui::Rect::from_min_size(egui::pos2(x - half, top), galley.size())
                .expand2(egui::vec2(3.0, 1.0));
            let mark = ui.interact(
                rect,
                ui.scope_id()
                    .with(("spectral_line", name, nm_value.to_bits())),
                egui::Sense::click(),
            );
            if mark.clicked() && !s.pinned.remove(&nm_value.to_bits()) {
                s.pinned.insert(nm_value.to_bits());
            }
            let over = mark.hovered() || s.pinned.contains(&nm_value.to_bits());
            if mark.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if over {
                // Bright text, and a dashed line up the chart.
                let bright = ui.visuals().strong_text_color();
                let galley =
                    ui.fonts_mut(|f| f.layout_no_wrap(name.to_string(), font.clone(), bright));
                painter.galley(egui::pos2(x - half, top), galley, bright);
                let clip = ui.painter().with_clip_rect(frame);
                let stroke = egui::Stroke::new(1.2, bright);
                clip.add(egui::Shape::dashed_line(
                    &[egui::pos2(x, frame.top()), egui::pos2(x, frame.bottom())],
                    stroke,
                    6.0,
                    4.0,
                ));
            } else {
                painter.galley(egui::pos2(x - half, top), galley, ink);
            }
        }
        measure(ui, (&mut s.measure_a, &mut s.measure_b), &shown, scale);
        // Make room for the label rows that hang below the plot, then put the
        // axis title straight under them.
        let used = 17.0 + placed.len() as f32 * 13.0;
        ui.add_space((used - (axis_bottom - frame.bottom()) - 10.0).max(0.0));
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(format!("Wavelength ({unit})")).weak().small());
        });
        ui.add_space(4.0);
        ui.label(RichText::new("Spectra").strong());
        ui.horizontal_top(|ui| {
            for column in records.chunks(PER_COLUMN).enumerate() {
                let (c, rows) = column;
                ui.vertical(|ui| {
                    for (k, r) in rows.iter().enumerate() {
                        let i = c * PER_COLUMN + k;
                        let row = ui.horizontal(|ui| {
                            let mut visible = !s.hidden.contains(&r.row.id);
                            if ui.checkbox(&mut visible, "").changed() {
                                if visible {
                                    s.hidden.remove(&r.row.id);
                                } else {
                                    s.hidden.insert(r.row.id);
                                }
                            }
                            let (swatch, _) = ui
                                .allocate_exact_size(egui::vec2(22.0, 10.0), egui::Sense::hover());
                            ui.painter()
                                .rect_filled(swatch, 2.0, PALETTE[i % PALETTE.len()]);
                            ui.label(describe(r));
                        });
                        if ui.rect_contains_pointer(row.response.rect) {
                            hover_now = Some(r.row.id);
                        }
                    }
                });
                ui.add_space(24.0);
            }
        });
        s.hover = hover_now;
        if hover_now != hover_before {
            ui.request_repaint();
        }
    }
}

fn spectrum_plot(
    ui: &mut egui::Ui,
    record: &Record,
    height: f32,
    color: egui::Color32,
    nm: bool,
    selected: &mut HashSet<u64>,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(describe(record)).strong());
        ui.hyperlink_to("AVSpec ↗", spectra::page_url(record.row.id));
    });
    let s = &record.spectrum;
    // Wavelengths are stored in ångströms; one nanometre is ten of them.
    let (scale, unit) = if nm { (0.1, "nm") } else { (1.0, "Å") };
    let points: PlotPoints = s
        .wavelengths
        .iter()
        .zip(&s.flux)
        .map(|(w, f)| [*w * scale, *f])
        .collect();
    let shown = Plot::new(("spectrum", record.row.id))
        .height(height)
        .x_axis_label(format!("Wavelength ({unit})"))
        .label_formatter(move |pos| {
            let (HoverPosition::NearDataPoint { position, .. }
            | HoverPosition::Elsewhere { position }) = pos;
            let digits = if nm { 2 } else { 1 };
            Some(format!(
                "{:.digits$} {unit}\nflux {}",
                position.x,
                sci(position.y)
            ))
        })
        .y_axis_label("Flux")
        .y_axis_formatter(|mark, _| sci(mark.value))
        .allow_scroll(false)
        .show(ui, |plot| {
            plot.line(Line::new("spectrum", points).color(theme::ACCENT.lerp_to_gamma(color, 0.5)));
        });
    selection_box(ui, shown.response.rect, record.row.id, selected);
}

/// A checkbox at the top left of a chart. It shows while the pointer is over
/// the chart, and stays once ticked.
fn selection_box(ui: &mut egui::Ui, chart: egui::Rect, id: u64, selected: &mut HashSet<u64>) {
    let ticked = selected.contains(&id);
    let over = ui.rect_contains_pointer(chart);
    let rect = egui::Rect::from_min_size(chart.min + egui::vec2(8.0, 8.0), egui::vec2(20.0, 20.0));
    let response = ui.interact(
        rect,
        ui.scope_id().with(("spectrum_select", id)),
        egui::Sense::click(),
    );
    if response.clicked() {
        if ticked {
            selected.remove(&id);
        } else {
            selected.insert(id);
        }
    }
    if !(ticked || over || response.hovered()) {
        return;
    }
    let visuals = ui.visuals();
    let ink = visuals.strong_text_color();
    let painter = ui.painter();
    painter.rect(
        rect,
        3.0,
        visuals.extreme_bg_color,
        egui::Stroke::new(1.2, ink),
        egui::StrokeKind::Inside,
    );
    if selected.contains(&id) {
        let tick = [
            rect.min + egui::vec2(4.5, 10.5),
            rect.min + egui::vec2(8.5, 15.0),
            rect.min + egui::vec2(15.5, 5.5),
        ];
        painter.line(
            tick.to_vec(),
            egui::Stroke::new(2.5, egui::Color32::from_rgb(64, 138, 245)),
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

/// Shift+click a point, then click another: the distance between them along
/// the wavelength axis, shown beside the pointer while the second point is
/// still to be chosen.
fn measure(
    ui: &mut egui::Ui,
    (a_point, b_point): (&mut Option<f64>, &mut Option<f64>),
    shown: &egui_plot::PlotResponse<()>,
    scale: f64,
) {
    let frame = *shown.transform.frame();
    let pointer = ui
        .input(|i| i.pointer.latest_pos())
        .filter(|p| frame.contains(*p));
    let x_at = |p: egui::Pos2| shown.transform.value_from_position(p).x / scale;
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        *a_point = None;
        *b_point = None;
    }
    if shown.response.clicked()
        && let Some(p) = pointer
    {
        let shift = ui.input(|i| i.modifiers.shift);
        match (*a_point, *b_point) {
            (_, Some(_)) | (None, _) if shift => {
                *a_point = Some(x_at(p));
                *b_point = None;
            }
            (Some(_), None) => *b_point = Some(x_at(p)),
            _ => {}
        }
    }
    let Some(a) = *a_point else { return };
    let to_screen = |ang: f64| {
        shown
            .transform
            .position_from_point(&egui_plot::PlotPoint::new(ang * scale, 0.0))
            .x
    };
    let b = b_point.or_else(|| pointer.map(x_at));
    let Some(b) = b else { return };
    let ink = ui.visuals().strong_text_color();
    let clip = ui.painter().with_clip_rect(frame);
    let stroke = egui::Stroke::new(1.2, ink);
    let (xa, xb) = (to_screen(a), to_screen(b));
    for x in [xa, xb] {
        clip.add(egui::Shape::dashed_line(
            &[egui::pos2(x, frame.top()), egui::pos2(x, frame.bottom())],
            stroke,
            5.0,
            4.0,
        ));
    }
    let y = frame.top() + 14.0;
    clip.line_segment([egui::pos2(xa, y), egui::pos2(xb, y)], stroke);
    let d_ang = (b - a).abs();
    let text = format!("Δλ = {:.2} nm  ({:.1} Å)", d_ang / 10.0, d_ang);
    let font = egui::FontId::proportional(13.0);
    let galley = ui.fonts_mut(|f| f.layout_no_wrap(text, font, ink));
    let at = match (*b_point, pointer) {
        (None, Some(p)) => p + egui::vec2(14.0, 14.0),
        _ => egui::pos2((xa + xb) / 2.0 - galley.size().x / 2.0, frame.top() + 20.0),
    };
    let rect = egui::Rect::from_min_size(at, galley.size()).expand(5.0);
    let layer = egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with("measure_tip"));
    let tip = ui.ctx().layer_painter(layer);
    tip.rect(
        rect,
        4.0,
        ui.visuals().window_fill(),
        ui.visuals().window_stroke(),
        egui::StrokeKind::Inside,
    );
    tip.galley(at, galley, ink);
    ui.request_repaint();
}
