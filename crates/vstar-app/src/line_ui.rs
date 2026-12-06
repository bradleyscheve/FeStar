//! The Line Measurements tab: the width (FWHM) of one emission line,
//! measured on every spectrum of the comparison.

use egui_plot::{Corner, Legend, Points};
use vstar_core::analysis::line_width::{self, LineWidth};

use super::*;

/// The picker's last entry: a wavelength typed by the user.
pub(super) const CUSTOM: usize = LINES.len();

struct Row<'a> {
    colour: Color32,
    record: &'a Record,
    result: Result<LineWidth, String>,
}

impl VStarApp {
    pub(crate) fn show_line_tab(&mut self, ui: &mut egui::Ui) {
        let nm = self.settings.spectrum_nm;
        let (scale, unit) = if nm { (0.1, "nm") } else { (1.0, "Å") };
        let s = &mut self.spectra;
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Line Measurements of {}", s.star)).strong());
            ui.label(
                RichText::new("FWHM of an emission line on each spectrum of the comparison.")
                    .weak(),
            );
        });

        // The line to measure.
        ui.horizontal(|ui| {
            ui.label("Line");
            let label = |i: usize| {
                if i == CUSTOM {
                    "Other wavelength…".to_string()
                } else {
                    format!("{}  {:.1} nm", LINES[i].0, LINES[i].1)
                }
            };
            egui::ComboBox::from_id_salt("line_choice")
                .selected_text(label(s.line_choice))
                .show_ui(ui, |ui| {
                    for i in 0..=CUSTOM {
                        ui.selectable_value(&mut s.line_choice, i, label(i));
                    }
                });
            if s.line_choice == CUSTOM {
                ui.add(
                    egui::DragValue::new(&mut s.line_custom_nm)
                        .range(100.0..=2500.0)
                        .speed(0.5)
                        .fixed_decimals(1)
                        .suffix(" nm"),
                );
            }
        });
        let rest_nm = if s.line_choice == CUSTOM {
            s.line_custom_nm
        } else {
            LINES[s.line_choice].1
        };
        let rest_a = rest_nm * 10.0;

        let ids = s.compare.clone().unwrap_or_default();
        let rows: Vec<Row> = ids
            .iter()
            .enumerate()
            .filter(|(_, id)| !s.hidden.contains(id))
            .filter_map(|(i, id)| {
                let record = s.records.iter().find(|r| r.row.id == *id)?;
                let result = line_width::measure_emission_line(
                    &record.spectrum.wavelengths,
                    &record.spectrum.flux,
                    rest_a,
                )
                .map_err(|e| e.to_string());
                Some(Row {
                    colour: PALETTE[i % PALETTE.len()],
                    record,
                    result,
                })
            })
            .collect();
        if rows.is_empty() {
            ui.add_space(8.0);
            ui.label("Tick spectra in the Spectra Comparison tab to measure them.");
            return;
        }

        ui.add_space(6.0);
        let digits = if nm { 2 } else { 1 };
        egui::Grid::new("line_table")
            .num_columns(7)
            .spacing([18.0, 6.0])
            .striped(true)
            .show(ui, |ui| {
                for h in [
                    "Spectrum".to_string(),
                    format!("Peak ({unit})"),
                    format!("FWHM direct ({unit})"),
                    format!("FWHM Gaussian ({unit})"),
                    "Direct (km/s)".to_string(),
                    "Gaussian (km/s)".to_string(),
                    "Status".to_string(),
                ] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                for row in &rows {
                    ui.horizontal(|ui| {
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(22.0, 10.0), egui::Sense::hover());
                        ui.painter().rect_filled(r, 2.0, row.colour);
                        ui.label(describe(row.record));
                    });
                    match &row.result {
                        Ok(m) => {
                            ui.label(format!("{:.digits$}", m.peak_wavelength * scale));
                            ui.label(format!("{:.digits$}", m.fwhm_direct * scale));
                            ui.label(
                                m.fwhm_gauss
                                    .map_or("–".into(), |g| format!("{:.digits$}", g * scale)),
                            );
                            ui.label(format!(
                                "{:.0}",
                                line_width::velocity_km_s(m.fwhm_direct, rest_a)
                            ));
                            ui.label(m.fwhm_gauss.map_or("–".into(), |g| {
                                format!("{:.0}", line_width::velocity_km_s(g, rest_a))
                            }));
                            ui.colored_label(Color32::from_rgb(60, 200, 110), "OK");
                        }
                        Err(e) => {
                            for _ in 0..5 {
                                ui.label("–");
                            }
                            ui.colored_label(Color32::from_rgb(230, 120, 90), short_error(e));
                        }
                    }
                    ui.end_row();
                }
            });

        ui.add_space(6.0);
        if ui
            .button("Copy table")
            .on_hover_text("Copies the table as tab-separated text, to paste into a spreadsheet")
            .clicked()
        {
            let mut text = format!(
                "Spectrum\tJD\tPeak ({unit})\tFWHM direct ({unit})\tFWHM Gaussian ({unit})\tDirect (km/s)\tGaussian (km/s)\n"
            );
            for row in rows.iter().filter(|r| r.result.is_ok()) {
                if let Ok(m) = &row.result {
                    text.push_str(&format!(
                        "{}\t{:.5}\t{:.3}\t{:.3}\t{}\t{:.0}\t{}\n",
                        describe(row.record),
                        row.record.row.jd,
                        m.peak_wavelength * scale,
                        m.fwhm_direct * scale,
                        m.fwhm_gauss
                            .map_or(String::new(), |g| format!("{:.3}", g * scale)),
                        line_width::velocity_km_s(m.fwhm_direct, rest_a),
                        m.fwhm_gauss.map_or(String::new(), |g| format!(
                            "{:.0}",
                            line_width::velocity_km_s(g, rest_a)
                        )),
                    ));
                }
            }
            ui.ctx().copy_text(text);
        }

        // FWHM against date.
        ui.add_space(8.0);
        let direct: Vec<[f64; 2]> = rows
            .iter()
            .filter_map(|r| Some([r.record.row.jd, r.result.as_ref().ok()?.fwhm_direct * scale]))
            .collect();
        let gauss: Vec<[f64; 2]> = rows
            .iter()
            .filter_map(|r| {
                let g = r.result.as_ref().ok()?.fwhm_gauss?;
                Some([r.record.row.jd, g * scale])
            })
            .collect();
        if direct.is_empty() {
            return;
        }
        let height = ui.available_height().max(160.0);
        Plot::new(("line_fwhm", s.star.clone()))
            .height(height)
            .legend(Legend::default().position(Corner::LeftTop))
            .x_axis_label("Date")
            .y_axis_label(format!("FWHM ({unit})"))
            .x_axis_formatter(|mark, _| vstar_core::time::jd_to_date_string(mark.value))
            .label_formatter(move |pos| match pos {
                HoverPosition::NearDataPoint {
                    plot_name,
                    position,
                    ..
                } => Some(format!(
                    "{plot_name}\n{}\nFWHM {:.2} {unit}",
                    vstar_core::time::jd_to_date_string(position.x),
                    position.y
                )),
                HoverPosition::Elsewhere { .. } => None,
            })
            .allow_scroll(false)
            .show(ui, |plot| {
                plot.line(
                    Line::new("FWHM direct", PlotPoints::from(direct.clone()))
                        .color(PALETTE[0])
                        .style(egui_plot::LineStyle::dashed_loose()),
                );
                plot.points(
                    Points::new("FWHM direct", PlotPoints::from(direct))
                        .color(PALETTE[0])
                        .radius(4.0),
                );
                if !gauss.is_empty() {
                    plot.line(
                        Line::new("FWHM Gaussian", PlotPoints::from(gauss.clone()))
                            .color(PALETTE[3]),
                    );
                    plot.points(
                        Points::new("FWHM Gaussian", PlotPoints::from(gauss))
                            .color(PALETTE[3])
                            .radius(4.0),
                    );
                }
            });
    }
}

/// A short form of an error, to fit the table.
fn short_error(e: &str) -> &str {
    if e.starts_with("the line is too wide") {
        "Line too wide or at the edge"
    } else if e.starts_with("the line is outside") {
        "Line outside the spectrum"
    } else if e.starts_with("no emission") {
        "No emission line found"
    } else {
        e
    }
}
