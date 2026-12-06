//! The light curve plot: magnitude against Julian Date, brighter at the top.
//! The same plot also draws a phase plot, where the x axis is phase.

use std::collections::HashSet;

use egui_plot::{HoverPosition, Legend, Line, MarkerShape, Plot, PlotPoints, Points};
use vstar_core::analysis::phase;
use vstar_core::sources::avspec::SpectrumRow;
use vstar_core::{Dataset, Validation, bands, time};

use crate::theme;

/// Error bars are drawn one line each, so skip them for huge datasets.
const MAX_ERROR_BARS: usize = 5_000;

/// What the x axis shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Time,
    /// Observations folded at `period` about `epoch`. With `two_cycles`
    /// the previous cycle is drawn too (phase - 1), as in VStar.
    Phase {
        epoch: f64,
        period: f64,
        two_cycles: bool,
    },
}

pub struct Options<'a> {
    pub mode: Mode,
    pub hidden_bands: &'a HashSet<String>,
    pub hidden_observers: &'a HashSet<String>,
    pub show_discrepant: bool,
    pub show_fainter_than: bool,
    pub show_errors: bool,
    /// Label the time axis with calendar dates instead of Julian Dates.
    pub calendar_axis: bool,
    pub reset_view: bool,
    /// A model curve to draw over the observations (time plots only).
    pub overlay: Option<&'a [[f64; 2]]>,
}

/// One plotted series and which observation each point came from, so the
/// hover label can describe the observation under the cursor.
struct Series {
    name: String,
    obs: Vec<usize>,
    /// The x value of each point (JD or phase).
    x: Vec<f64>,
}

/// The x values at which observation `o` is drawn.
fn x_positions(mode: Mode, jd: f64) -> impl Iterator<Item = f64> {
    let (first, second) = match mode {
        Mode::Time => (jd, None),
        Mode::Phase {
            epoch,
            period,
            two_cycles,
        } => {
            let ph = phase::phase(jd, epoch, period);
            (ph, two_cycles.then_some(ph - 1.0))
        }
    };
    std::iter::once(first).chain(second)
}

pub fn show(
    ui: &mut egui::Ui,
    ds: &Dataset,
    opts: &Options,
    spectra: &[SpectrumRow],
) -> Option<u64> {
    let mut series: Vec<(Series, Points<'static>)> = Vec::new();
    let mut error_bars: Vec<[[f64; 2]; 2]> = Vec::new();

    for (band, _) in ds.band_counts() {
        if opts.hidden_bands.contains(&band) {
            continue;
        }
        let color = theme::band_color(ui, &band);
        let desc = bands::description(&band);

        // Normal, fainter-than and discrepant observations get distinct markers.
        let kinds = [
            (
                desc.clone(),
                MarkerShape::Circle,
                true,
                false,
                Validation::Good,
            ),
            (
                format!("{desc} (fainter than)"),
                MarkerShape::Down,
                false,
                true,
                Validation::Good,
            ),
            (
                format!("{desc} (discrepant)"),
                MarkerShape::Cross,
                false,
                false,
                Validation::Discrepant,
            ),
        ];
        for (name, shape, filled, fainter, validation) in kinds {
            if (fainter && !opts.show_fainter_than)
                || (validation == Validation::Discrepant && !opts.show_discrepant)
            {
                continue;
            }
            let idx: Vec<usize> = ds
                .observations
                .iter()
                .enumerate()
                .filter(|(_, o)| {
                    o.band == band
                        && !opts
                            .hidden_observers
                            .contains(crate::observers_ui::observer_key(o))
                        && o.validation == validation
                        && (validation == Validation::Discrepant || o.fainter_than == fainter)
                })
                .map(|(i, _)| i)
                .collect();
            if idx.is_empty() {
                continue;
            }
            // One entry per drawn point; a phase plot of two cycles draws each
            // observation twice.
            let (mut obs_of_point, mut xs, mut pts) = (Vec::new(), Vec::new(), Vec::new());
            for &i in &idx {
                let o = &ds.observations[i];
                for x in x_positions(opts.mode, o.jd) {
                    obs_of_point.push(i);
                    xs.push(x);
                    pts.push([x, o.mag]);
                    if opts.show_errors && o.error > 0.0 && error_bars.len() < MAX_ERROR_BARS {
                        error_bars.push([[x, o.mag - o.error], [x, o.mag + o.error]]);
                    }
                }
            }
            let points = Points::new(name.clone(), PlotPoints::new(pts))
                .color(color)
                .shape(shape)
                .filled(filled)
                .radius(if shape == MarkerShape::Circle {
                    2.2
                } else {
                    3.5
                });
            series.push((
                Series {
                    name,
                    obs: obs_of_point,
                    x: xs,
                },
                points,
            ));
        }
    }

    let (meta, points): (Vec<Series>, Vec<Points>) = series.into_iter().unzip();
    let observations = &ds.observations;

    let phase_mode = matches!(opts.mode, Mode::Phase { .. });
    // While the pointer is on a spectrum icon, the plot's own hover label
    // shows the spectrum's details (set by `spectrum_marks` last frame).
    let hover_key = ui.scope_id().with("spectrum_hover_text");
    let hover_spectrum: Option<String> = ui.data(|d| d.get_temp(hover_key));
    let calendar_axis = opts.calendar_axis && !phase_mode;
    let mut plot = Plot::new(if phase_mode {
        "phase_plot"
    } else {
        "light_curve"
    })
    .invert_y(true)
    .x_axis_label(if phase_mode {
        "Phase"
    } else if calendar_axis {
        "Date (UT)"
    } else {
        "Julian Date"
    })
    .y_axis_label("Magnitude")
    .legend(Legend::default().follow_insertion_order(true))
    .x_axis_formatter(move |mark, _range| {
        if !calendar_axis {
            return egui_plot::format_number(mark.value, 6);
        }
        let (y, mo, d, h, mi, _) = time::jd_to_gregorian(mark.value);
        if mark.step_size >= 1.0 {
            format!("{y:04}-{mo:02}-{d:02}")
        } else {
            format!("{mo:02}-{d:02} {h:02}:{mi:02}")
        }
    })
    .label_formatter(move |pos| match pos {
        _ if hover_spectrum.is_some() => hover_spectrum.clone(),
        HoverPosition::NearDataPoint {
            plot_name, index, ..
        } => {
            let s = meta.iter().find(|s| s.name == *plot_name)?;
            let o = &observations[*s.obs.get(*index)?];
            let error = if o.error > 0.0 {
                format!("± {:.3}", o.error)
            } else {
                "not given".to_string()
            };
            let x = s.x[*index];
            let when = if phase_mode {
                format!("Phase {x:.4}\nJD {:.5}", o.jd)
            } else {
                format!("JD {:.5}", o.jd)
            };
            let mut text = format!(
                "{plot_name}\n{when}\n{}\nMag {}{:.3}\nError {error}\nObscode {}",
                time::jd_to_ut_string(o.jd),
                if o.fainter_than { "<" } else { "" },
                o.mag,
                o.observer.as_deref().unwrap_or("not given"),
            );
            if let Some(c) = &o.comment {
                text.push_str(&format!("\n{c}"));
            }
            Some(text)
        }
        HoverPosition::Elsewhere { position } => {
            if calendar_axis {
                return Some(format!(
                    "{}\nMag {:.3}",
                    time::jd_to_ut_string(position.x),
                    position.y
                ));
            }
            let axis = if phase_mode { "Phase" } else { "JD" };
            Some(format!("{axis} {:.4}\nMag {:.3}", position.x, position.y))
        }
    });
    // As in VStar: drag with the left button to zoom into the box, and drag
    // leftward to zoom back out to the whole curve. Panning moves to the
    // right button; the scroll wheel still zooms.
    plot = plot
        .boxed_zoom_pointer_button(egui::PointerButton::Primary)
        .pan_pointer_button(egui::PointerButton::Secondary);
    let zoom_out_flag = ui.scope_id().with(("zoom_out_pending", phase_mode));
    let zoom_out_pending = ui
        .data_mut(|d| d.remove_temp::<bool>(zoom_out_flag))
        .unwrap_or(false);
    if opts.reset_view || zoom_out_pending {
        plot = plot.reset();
    }
    let overlay = if phase_mode { None } else { opts.overlay };
    if overlay.is_some() {
        // Keep the residual plot below in step with this one.
        plot = plot
            .link_axis(egui::Id::unique("model_x"), [true, false])
            .link_cursor(egui::Id::unique("model_x"), [true, false]);
    }

    if let Mode::Phase { two_cycles, .. } = opts.mode {
        plot = plot
            .include_x(if two_cycles { -1.0 } else { 0.0 })
            .include_x(1.0);
    }

    let bar_color = ui.visuals().weak_text_color().gamma_multiply(0.6);
    let response = plot.show(ui, |plot_ui| {
        for bar in error_bars {
            plot_ui.line(
                Line::new("Error bars", PlotPoints::new(bar.to_vec()))
                    .color(bar_color)
                    .width(1.0)
                    .allow_hover(false),
            );
        }
        for p in points {
            plot_ui.points(p);
        }
        if let Some(curve) = overlay {
            plot_ui.line(
                Line::new("Model", PlotPoints::new(curve.to_vec()))
                    .color(theme::MODEL)
                    .width(1.8)
                    .allow_hover(false),
            );
        }
    });
    if is_leftward_drag(&response.response, ui, zoom_out_flag.with("start")) {
        ui.data_mut(|d| d.insert_temp(zoom_out_flag, true));
        ui.request_repaint();
    }
    if phase_mode {
        return None;
    }
    spectrum_marks(ui, &response.transform, spectra)
}

/// The icon for a spectrum, in the outline colour that suits the theme.
fn spectrum_icon(ui: &egui::Ui, dark: bool) -> egui::TextureHandle {
    let key = ui.scope_id().with(("spectrum_icon", dark));
    if let Some(tex) = ui.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return tex;
    }
    let bytes: &[u8] = if dark {
        include_bytes!("../assets/spectrum_icon_white_lines.png")
    } else {
        include_bytes!("../assets/spectrum_icon_dark_lines.png")
    };
    let img = image::load_from_memory(bytes)
        .expect("built-in icon")
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    let tex = ui
        .ctx()
        .load_texture("spectrum_icon", color, egui::TextureOptions::LINEAR);
    ui.data_mut(|d| d.insert_temp(key, tex.clone()));
    tex
}

/// Draw an icon along the top of the plot at the time of each spectrum.
/// Returns the AVSpec id of the one that was clicked.
fn spectrum_marks(
    ui: &mut egui::Ui,
    transform: &egui_plot::PlotTransform,
    spectra: &[SpectrumRow],
) -> Option<u64> {
    if spectra.is_empty() {
        return None;
    }
    let dark = ui.visuals().dark_mode;
    let tex = spectrum_icon(ui, dark);
    let frame = *transform.frame();
    let painter = ui.painter().with_clip_rect(frame);
    let console = theme::is_console();
    let (fill, edge) = if console {
        // Console: the panel colour with a thin outline, like its buttons.
        (
            ui.visuals().window_fill.gamma_multiply(0.95),
            ui.visuals().widgets.noninteractive.bg_stroke.color,
        )
    } else if dark {
        (
            egui::Color32::from_rgba_unmultiplied(30, 30, 30, 235),
            egui::Color32::from_gray(120),
        )
    } else {
        (
            egui::Color32::from_rgba_unmultiplied(250, 250, 250, 240),
            egui::Color32::from_gray(150),
        )
    };
    let mut clicked = None;
    let mut hovered_tip: Option<String> = None;
    for row in spectra {
        let x = transform
            .position_from_point(&egui_plot::PlotPoint::new(row.jd, 0.0))
            .x;
        if x < frame.left() + 12.0 || x > frame.right() - 12.0 {
            continue;
        }
        let rect =
            egui::Rect::from_center_size(egui::pos2(x, frame.top() + 20.0), egui::vec2(30.0, 30.0));
        let response = ui.interact(
            rect,
            ui.scope_id().with(("spectrum_mark", row.id)),
            egui::Sense::click(),
        );
        let hovered = response.hovered();
        let fill = if hovered {
            fill.gamma_multiply(1.0).blend(edge.gamma_multiply(0.35))
        } else {
            fill
        };
        let edge = if console && hovered {
            ui.visuals().widgets.hovered.bg_stroke.color
        } else {
            edge
        };
        painter.rect(
            rect,
            if console { 3.0 } else { 4.0 },
            fill,
            egui::Stroke::new(1.0, edge),
            egui::StrokeKind::Inside,
        );
        painter.image(
            tex.id(),
            rect.shrink(3.0),
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        let tip = format!(
            "Spectrum\n{}  JD {:.1}\nObserver {}\nClick to open the spectrum",
            row.date, row.jd, row.observer
        );
        if response.hovered() {
            hovered_tip = Some(tip);
        }
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            clicked = Some(row.id);
        }
    }
    let key = ui.scope_id().with("spectrum_hover_text");
    let had = ui.data(|d| d.get_temp::<String>(key));
    if had != hovered_tip {
        ui.data_mut(|d| match &hovered_tip {
            Some(t) => {
                d.insert_temp(key, t.clone());
            }
            None => d.remove::<String>(key),
        });
        ui.request_repaint();
    }
    clicked
}

/// Whether the left button was just released after a drag towards the left.
/// The drag's start is remembered under `start_id`, as egui forgets it once
/// the button is up.
fn is_leftward_drag(response: &egui::Response, ui: &egui::Ui, start_id: egui::Id) -> bool {
    const MIN_DISTANCE: f32 = 12.0;
    if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(pos) = response.interact_pointer_pos()
    {
        ui.data_mut(|d| d.insert_temp(start_id, pos));
    }
    if !response.drag_stopped_by(egui::PointerButton::Primary) {
        return false;
    }
    let start = ui.data_mut(|d| d.remove_temp::<egui::Pos2>(start_id));
    let end = ui.input(|i| i.pointer.latest_pos());
    matches!((start, end), (Some(s), Some(e)) if e.x < s.x - MIN_DISTANCE)
}
