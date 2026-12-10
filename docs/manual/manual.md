# FeStar User Manual

This manual tells you how to use FeStar. FeStar is a program for the analysis of variable star light curves.

The manual uses ASD-STE100 Simplified Technical English. Each step has one action. Red marks and numbers on the pictures show where to click.

## Contents

1. [About this manual](#1-about-this-manual)
2. [Get and start FeStar](#2-get-and-start-festar)
3. [Load a star](#3-load-a-star)
4. [Set the filters](#4-set-the-filters)
5. [Move around the light curve](#5-move-around-the-light-curve)
6. [How to do an analysis](#6-how-to-do-an-analysis)
7. [Tools to find a period](#7-tools-to-find-a-period)
8. [Phase plots](#8-phase-plots)
9. [Tools to make a model](#9-tools-to-make-a-model)
10. [Analyze a spectrum](#10-analyze-a-spectrum)
11. [Menus and settings](#11-menus-and-settings)
12. [Troubleshooting](#12-troubleshooting)
13. [Data sources and licence](#13-data-sources-and-licence)

---

## 1. About this manual

### 1.1 The example star

All the examples use the star RR Lyr. RR Lyr is a pulsating star. Its period is about 0.567 day. Its brightness changes by about one magnitude. It also has the Blazhko effect: the size of its change gets larger and smaller about every 39 days.

> **Note about the pictures.** The pictures use made-up (synthetic) observations of RR Lyr. A script in `docs/manual/tools` makes them. The data has the true period of RR Lyr and a Blazhko cycle, but it is not real AAVSO data. When you use real data, your numbers will be different. The steps are the same.

### 1.2 Words in this manual

| Word | Meaning |
|---|---|
| Observation | One measurement of the brightness of a star. |
| Light curve | A plot of brightness against time. |
| Period | The time for one full cycle of a change. The unit is days. |
| Frequency | The number of cycles in one day. Frequency = 1 / period. |
| Phase | The part of a cycle, from 0 to 1. |
| Epoch | The Julian Date (JD) where the phase is 0. |
| Model | A line or curve that fits the observations. |
| Residual | An observation minus the model. |

### 1.3 How to read the steps

- **Click** means: press the left mouse button one time.
- **Type** means: use the keyboard to enter text.
- A **bold** word is a label you can see on the screen.
- A number in a red circle on a picture is the number of the step.

---

## 2. Get and start FeStar

1. Open the FeStar page on GitHub: <https://github.com/bradleyscheve/FeStar/releases>.
2. Download the file `festar.exe` from the latest release.
3. Double-click `festar.exe`.

You do not need to install anything.

If your graphics driver has problems with DirectX 12 or Vulkan, FeStar switches to OpenGL by itself. It keeps using OpenGL for five minutes, then tries DirectX 12 or Vulkan again at the next start. If the window stays blank on an older computer, set the variable `VSTAR_OPENGL` to `1`. Then start FeStar again.

You can also open a file at start. Use this command: `festar path\to\observations.csv`.

---

## 3. Load a star

### 3.1 Load from the AAVSO International Database

1. In the **Load a star** card, click the source list (1 in the picture).
2. Click **AAVSO International Database**.
3. Click the name box (2). Type the star name, for example `RR Lyr`.
4. Click **Load observations** (3).

![The Load a star card](images/01-load-form.png)

FeStar shows the observations in a new tab. The tab has the name of the star.

![The source list](images/01a-source-list.png)

To load only some of the data:

1. Click **Limit to a JD range**. Type the first and last JD.
2. Or click **Limit to a calendar date range**. Type the dates as YYYY-MM-DD (UT).

### 3.2 Load other sources

| Source | What to do |
|---|---|
| **Gaia DR4 epoch photometry** | Type the star name or a Gaia DR4 source ID. Click **Load observations**. FeStar shows the G, BP and RP bands. |
| **BAA VSS database (downloaded file)** | Click **Open the BAA VSS database**. Download the CSV file. Click **Load observations**. Select the file. |
| **Other file (CSV, text)** | Click **Load observations**. Select the file. FeStar reads AAVSO download files, VStar simple-format files, and CSV or tab-separated files with a JD (or date) column and a magnitude column. |

You can also use **File > Open observation file…**.

### 3.3 The star card

After a star loads, the star card shows its type, its spectral type, the number of observations and the JD range.

| Button | What it does |
|---|---|
| **Spectra** | Loads the four newest AAVSO spectra of the star in a new tab ([section 3.5.1](#351-load-spectra-from-the-star-card)). |
| **Finder chart** | Opens a finder chart of the star in a window ([section 3.3.1](#331-finder-chart)). |
| **VSX** | Opens the VSX page of the star. |
| **Stellarium** | Points Stellarium at the star. |
| **NINA** | Sends the position of the star to N.I.N.A. |

The Stellarium and NINA buttons need the program locations in **File > Preferences** (see [section 11.4](#114-preferences)).

#### 3.3.1 Finder chart

The **Finder chart** button opens a chart of the sky around the star. Use the **Chart size** list to change the size of the field.

FeStar can make the chart from two sources. Choose the source in **File > Preferences**, in the **Finder chart** section.

| Source | How it works |
|---|---|
| **AAVSO VSP** | FeStar downloads the chart from the AAVSO Variable Star Plotter. You must be online and VSP must be up. |
| **Local database (ASTAP V50)** | FeStar draws the chart from the ASTAP V50 star database on your computer. You do not need the internet. |

For the local database, set these items:

1. In **Folder**, put the folder that has the V50 files (the names look like `v50_1914.1476`). FeStar fills in the usual folder for your system. You can change it, or click **Browse…**. Click **Default** to go back to the usual folder.
2. In **Faintest star**, set the faintest magnitude that FeStar shows. The default is 15.

On a local chart, north is up and east is to the left. The star has a red ring. FeStar labels up to six comparison stars. These are the stars with magnitudes closest to the magnitude of the star. A label is the magnitude in tenths without a decimal point: 13.2 is shown as 132.

> **Note.** A local chart is not an AAVSO sequence. The magnitudes are V values that ASTAP calculated from Gaia data. They can be wrong for very red stars. The stars have no AAVSO labels or chart ID. Do not use them for reports that need an AAVSO sequence.

If the folder or a file is missing, FeStar shows an error. It does not use VSP in its place.

### 3.4 One tab for each star

Each star has its own tab at the top. To change stars, click the tab. To close a star, click the **×** in its tab. The filters stay the same when you load a new star.

### 3.5 Spectra

A spectrum shows how the light of a star divides into colours (wavelengths). FeStar gets spectra from the AAVSO spectroscopy database (AVSpec).

**Function.** The **Spectra** tab shows spectra of the star. Each spectrum has its own chart. The chart shows flux against wavelength.

**Uses.** Use a spectrum to see the lines of the star and to see its type. Compare the spectra with the light curve to see what the star did at that time.

For a short list of steps, see [section 10](#10-analyze-a-spectrum). There are two ways to open spectra:

- Click **Spectra** in the star card ([section 3.5.1](#351-load-spectra-from-the-star-card)).
- Click a spectrum icon on the light curve ([section 3.5.2](#352-open-a-spectrum-from-the-light-curve)).

#### 3.5.1 Load spectra from the star card

1. Load a star ([section 3.1](#31-load-from-the-aavso-international-database)).
2. In the star card, click **Spectra**.
3. Wait. FeStar shows a message while it asks AVSpec for the spectra.

FeStar shows a **Spectra** tab. It has the four newest spectra of the star in two columns. Each chart has the observer code, the date, the resolution (R) and the exposure time. The link **AVSpec ↗** next to the name opens the page of that spectrum on the AAVSO website.

If AVSpec has no spectra of the star, or FeStar cannot reach AVSpec, FeStar shows a message in the tab. Click **Reload** to try again.

These controls are at the top and bottom of the **Spectra** tab:

| Control | What it does |
|---|---|
| **Compare Spectra** | Draws several spectra on one chart ([section 3.5.4](#354-compare-spectra)). |
| **Reload** | Gets the four newest spectra again. |
| **Open AVSpec ↗** | Opens the AVSpec search page. |
| **Load more** | Gets the next four spectra. When there are no more, FeStar shows a message. |
| **View > Spectrum wavelengths in nm (not Å)** | Changes the unit of the wavelength axis between ångström (Å) and nanometre (nm). |

#### 3.5.2 Open a spectrum from the light curve

When AVSpec has spectra of the star, FeStar puts a small icon along the top of the light curve. Each icon is at the time of one spectrum.

![Spectrum icons along the top of the light curve](images/34-spectrum-icons.png)

1. Look along the top of the **Light curve** tab. Find an icon (1).
2. Put the pointer on the icon. FeStar shows the date, the JD and the observer.
3. Click the icon (2).

FeStar opens the **Spectra** tab and shows that spectrum first. The icon has a white outline in dark mode and a dark outline in light mode. The icons stay at their times when you zoom or pan the chart. If the star has no spectra, or FeStar cannot reach AVSpec, no icons show.

> **Note.** The icons in the picture are an example. The positions and dates are not real AVSpec spectra.

#### 3.5.3 Read a spectrum chart

These actions work on each chart in the **Spectra** tab and on the chart in the **Spectra Comparison** tab.

| Action | Result |
|---|---|
| Put the pointer on the chart | Shows the wavelength and the flux at the pointer. |
| Drag with the left mouse button | Moves the chart. |
| Hold **Ctrl** and turn the mouse wheel | Zooms in or out. |
| Drag with the right mouse button | Zooms to the box you draw. |
| Double-click | Shows the whole spectrum again. |

FeStar shows flux in scientific notation. For example, `1.92e-13` means 1.92 × 10⁻¹³. The numbers on the wavelength axis are 50 nm (500 Å) apart. When you zoom in, FeStar adds more numbers.

#### 3.5.4 Compare spectra

Use **Compare Spectra** to draw several spectra on one chart.

1. In the **Spectra** tab, put the pointer on a chart. A check box shows at the top left of the chart.
2. Click the check box of each spectrum you want. The check box stays on when it is ticked.
3. Click **Compare Spectra** at the top left of the tab. If you tick no spectrum, FeStar uses all of them.

FeStar opens the **Spectra Comparison** tab. It has one large chart. The oldest spectrum is first. The lines have these colours in order: blue, green, yellow, orange, red, purple, pink, cyan, brown, grey.

![The Spectra Comparison tab](images/35-spectra-comparison.png)

> **Note.** The spectra in the picture are an example. They are not real AVSpec spectra.

Under the chart is a list of the spectra. Each row has a check box, the colour of the line, the observer, the date, the resolution and the exposure time.

1. To hide a spectrum, clear its check box.
2. To show it again, tick the check box.

All spectra start ticked. The list has five spectra in each column. When there are more than five, FeStar starts a new column to the right.

The chart uses the flux values as they are, with no scaling, so spectra with different flux scales can be far apart.

#### 3.5.5 Analysis tools on the comparison chart

The **Spectra Comparison** tab has three tools to look at the lines of the spectra.

**Find one spectrum.** The lines are muted in colour. Put the pointer on a line, or within a few pixels of it, or on a row of the list, to show that spectrum in full colour. The colour boxes in the list are always in full colour.

**Spectral line names.** Under the wavelength numbers, FeStar names these spectral lines: Ca II K and H, H-alpha, H-beta, H-gamma and H-delta, He I (447.1, 587.6 and 667.8 nm) and He II (468.6, 541.2 and 656.0 nm). When two names are close, FeStar puts them on two rows.

1. Put the pointer on a line name. The name turns bright white. FeStar draws a dashed vertical line at that wavelength on the chart.
2. Click the name to pin it. A pinned name stays bright white, with its dashed line, when the pointer moves away.
3. Click the name again to unpin it.

**Measure a distance.** Use the measure tool to find the distance between two points on the wavelength axis.

1. Hold **Shift** and click the first point on the chart.
2. Move the pointer. A tooltip follows the pointer and shows the distance in nm and in Å at that time.
3. Click the second point. The chart keeps the two dashed lines and shows the distance in the middle.
4. To remove the measure, press **Esc**. To start a new measure, hold **Shift** and click again.

---

## 4. Set the filters

The filters are in the **Bands** card.

![The Bands card](images/33-bands.png)

1. In the **Bands** list (1), click the box of each band you want to see. At the start, only Johnson V is on.
2. To show or hide all bands, click **All** or **None**.
3. Click **Observers** (2) to open the list of observers.
4. Use the check boxes (3) to change the display:
   - **Error bars** shows the uncertainty of each observation.
   - **Fainter-than estimates** shows observations that only give a limit.
   - **Discrepant observations** shows observations that the observer marked as wrong. At the start this box is off.

The analysis tools use only the bands and observers you show. They do not use the fainter-than estimates.

### 4.1 Choose observers

1. Click **Observers** in the **Bands** card.
2. To find a code, type in the search box (1).
3. To remove all codes from the data, click **None** (2). To select all codes, click **All**.
4. Click the check box (3) of an observer to include or exclude that observer.

![The Observers window](images/28-observers.png)

The number at the right of each code is the number of observations. A removed observer is left out of the chart and out of every analysis.

---

## 5. Move around the light curve

| Action | Result |
|---|---|
| Drag with the left mouse button to the right and down | Zooms to the box you draw. |
| Drag with the left mouse button to the left | Zooms out to show all data. |
| Drag with the right mouse button | Moves (pans) the chart. |
| Turn the mouse wheel | Zooms in or out. |
| Double-click | Shows all data again. |
| Put the pointer on a point | Shows the JD, date, magnitude, error and observer code. |

![Zoom with a box](images/32-zoom.png)

To zoom into a part of the light curve:

1. Put the pointer at the upper-left corner (1) of the part you want.
2. Hold down the left mouse button. Drag to the lower-right corner (2).
3. Release the button.

To show all data again, click **View > Reset zoom**. You can also show calendar dates on the axis: click **View > Calendar dates on the chart**.

![The View menu](images/29-view-menu.png)

---

## 6. How to do an analysis

An analysis has these steps. Each tool in sections 7 to 9 follows this plan.

1. **Load** the star ([section 3](#3-load-a-star)).
2. **Filter** the data. Keep only one band, and remove bad observations ([section 4](#4-set-the-filters)).
3. **Find the period.** Use a period-search tool: DC DFT, AoV or DFT ([section 7](#7-tools-to-find-a-period)). Use WWZ if the period changes with time.
4. **Make a phase plot** at the best period ([section 8](#8-phase-plots)). Look at the shape of the curve.
5. **Make a model** of the data ([section 9](#9-tools-to-make-a-model)). Look at the residuals.
6. **Do it again** with a different period range or a different model, if the result is not good.

Each result opens in a new sub tab under the star tab. The sub tabs are **Light curve**, **Phase plot**, **Period search** (or **AoV**, **DFT**, **WWZ**) and **Model**.

![The Analysis menu](images/02-analysis-menu.png)

To open a tool, click **Analysis** and then the name of the tool.

---

## 7. Tools to find a period

### 7.1 DC DFT (date-compensated discrete Fourier transform)

**Function.** DC DFT looks for repeating signals in unevenly spaced observations. It gives a power spectrum. A high peak shows a period that is in the data.

**Uses.** Use DC DFT for your first period search. It is the default tool in VStar. It works well for pulsating stars and eclipsing stars.

**Menu items.**

- **DC DFT standard scan** uses the settings that VStar uses.
- **DC DFT with frequency range** lets you give the lowest and highest frequency and the step.
- **DC DFT with period range** lets you give the shortest and longest period and the oversampling.

#### Example: find the period of RR Lyr

1. Click the **Light curve** tab. Make sure only **Johnson V** is on.
2. Click **Analysis > DC DFT standard scan…**.
3. Click **Standard scan** (1).
4. Click **Run search** (2).

![The DC DFT window](images/03-dcdft-dialog.png)

FeStar shows a new tab named **Period search**. The tab has the power spectrum and a table of the ten strongest peaks.

![The DC DFT result](images/04-dcdft-result.png)

5. Look at the table (2). Row 1 has the highest power. For RR Lyr the period is **0.566864 days** (frequency 1.76409 cycles/day).
6. To change the axis, click **Period** or **Frequency** (1).
7. To see the folded light curve at a peak, click **Phase plot** (3) in that row.

The other peaks (0.3618 d, 1.3086 d) are aliases and harmonics of the main period. A harmonic is a peak at 1/2, 1/3 and so on of the period. An alias comes from the gaps in the observations.

To search a smaller range, use the period range window:

![DC DFT with period range](images/27-dcdft-period-dialog.png)

1. Click **Analysis > DC DFT with period range…**.
2. Type the shortest period (1) and the longest period (2).
3. Type the oversampling (3). A larger number gives a finer step.
4. Click **Run search** (4).

**AI help.** The windows show **Let AI choose periods**. If you connected an AI provider, FeStar can pick the range for you. If you did not, click **Connect an AI provider** (see [section 11.4](#114-preferences)). FeStar sends only a summary of the data to the provider. It does not send the observations.

### 7.2 AoV (analysis of variance)

**Function.** AoV folds the data at many trial periods. It splits each fold into bins. It then compares the scatter between bins with the scatter inside bins. The F statistic is high at the true period.

**Uses.** Use AoV to check a DC DFT result. AoV is good for light curves that are not like a sine wave, for example eclipsing stars or RR Lyr stars with a sharp rise.

#### Example: check the period of RR Lyr

1. Click **Analysis > AoV with period range…**.
2. Type **0.3** in **Minimum period (days)** (1).
3. Type **1.0** in **Maximum period (days)** (2).
4. Type **0.0001** in **Resolution (days)** (3). A smaller number gives a finer scan.
5. Keep **Bins** at **10** (4).
6. Click **Run**.

![The AoV window](images/17-aov-dialog.png)

The **AoV** tab shows the periodogram and a table.

![The AoV result](images/18-aov-result.png)

7. Look at the table (1). Row 1 shows the period **0.5669 days** with an F statistic of about 3838. The p-value is 0.
8. To see the phase plot, click **Phase plot** in the row.

If you use the default period range (1.7 to 178.6 days), FeStar does not find the 0.567-day period. Always set a range that includes the period you expect.

### 7.3 DFT and spectral window

**Function.** The DFT (Deeming 1975) gives a power spectrum like DC DFT. The window also gives three other analysis types: the **Spectral window**, the **DC DFT** (Ferraz-Mello 1981) and the **Multi-harmonic DFT** (Andronov 1994).

The spectral window shows the pattern that your observation times make. It does not use the magnitudes. Peaks in the spectral window show false signals (aliases) that your sampling can make.

**Uses.** Use the spectral window to see which peaks in a DFT are false. Use the multi-harmonic DFT for stars with a sharp, non-sine curve.

#### Example: DFT and spectral window of RR Lyr

1. Click **Analysis > DFT and spectral window frequency range…**.
2. Click **DFT (Deeming 1975)** (1).
3. Type **3.0** in **Maximum frequency** (2).
4. Type **0.0003** in **Resolution** (3).
5. Click **Run** (4).

![The DFT window](images/19-dft-dialog.png)

![The DFT result](images/20-dft-result.png)

6. Look at the table (2). Row 1 is the period **0.566862 days**.

Now make the spectral window:

1. Click **Analysis > DFT and spectral window frequency range…** again.
2. Click **Spectral window (Deeming 1975)**.
3. Click **Run**.

![The spectral window](images/21-spectral-window.png)

4. Look at the peaks (1). The strong peaks at 1 and 2 cycles/day come from the fact that observers work at night. Any peak in the DFT that is 1 cycle/day away from a stronger peak can be an alias.

The **Recommended resolution** button in the window sets a good step for your data.

### 7.4 WWZ (weighted wavelet Z-transform)

**Function.** WWZ shows how the period of a star changes with time. It looks at short parts of the data one by one. For each part, it finds the strength of each frequency.

**Uses.** Use WWZ for stars where the period or the amplitude changes. Examples are Mira stars, semiregular stars and stars with the Blazhko effect.

**Menu items.**

- **WWZ with frequency range** uses frequency limits.
- **WWZ with period range** uses period limits.

#### Example: the Blazhko effect of RR Lyr

1. Click **Analysis > WWZ with frequency range…**.
2. Type **1.5** in **Minimum frequency (cycles/day)** (1).
3. Type **2.0** in **Maximum frequency (cycles/day)** (2).
4. Type **0.005** in **Frequency step** (3).
5. Keep **Decay constant** at **0.001** and **Time divisions** at **50**.
6. Click **Run** (4).

![The WWZ window](images/22-wwz-dialog.png)

If you use a long frequency range and a small step, the run takes a long time. Start with a small range.

FeStar shows the **WWZ** tab with the map.

![The WWZ map](images/23-wwz-map.png)

7. Look at the map. Bright colours (1) show a strong signal. Dark colours show no signal. The colour key under the map shows the scale.
8. Find the white dots. They show the strongest frequency at each time. For RR Lyr they stay near 1.76 cycles/day.
9. Find the bright and dark bands that repeat in time. They show the Blazhko cycle of about 39 days.
10. Click **Peak over time** (3) to see only the path of the strongest frequency.

![Peak over time](images/24-wwz-peak.png)

11. Click **Maxima table** (4) to see the numbers.

![The maxima table](images/25-wwz-maxima.png)

12. To see the phase plot for one time, click **Phase plot** (1) in that row.

**Settings.**

| Setting | Meaning |
|---|---|
| Decay constant | A smaller number makes the time window wider. You get a better frequency value and a worse time value. |
| Time divisions | The number of time steps along the map. |
| Frequency step | The size of each step in frequency. |

The window **WWZ with period range** is the same. You type periods, not frequencies.

![WWZ with period range](images/26-wwz-period-dialog.png)

---

## 8. Phase plots

**Function.** A phase plot folds the light curve at a period. Each observation goes to its phase, from 0 to 1. If the period is correct, the points make one clean curve.

**Uses.** Use a phase plot to check a period and to see the shape of the light curve. Use it to find the epoch of the maximum or the minimum.

### 8.1 Make a phase plot from a period-search result

1. Do a period search (section 7).
2. In the table of results, click **Phase plot** in a row.

FeStar opens a **Phase plot** tab with that period.

![The phase plot of RR Lyr](images/05-phase-plot.png)

The curve of RR Lyr rises fast and falls slowly. This is the shape of a type RRab star. The band of points is wide because of the Blazhko effect.

### 8.2 Make a phase plot with your own period

1. Click **Analysis > Phase plot…**. (If a phase plot is open, click **Change…** (1) instead.)
2. Type the period in **Period (days)** (1). Type **0.566864**.
3. Click **Brightest** (2) to set the epoch at the brightest observation. You can also click **Middle** or **Faintest**. You can also type a JD in the epoch box.
4. Keep **Show two cycles** on, to see the curve two times.
5. Click **Plot** (3).

![The Phase plot window](images/06-phase-dialog.png)

![The phase plot with the maximum at phase 0](images/07-phase-brightest.png)

The maximum is now at phase 0.

### 8.3 Go back to an earlier phase plot

1. Click **Analysis > Previous phase plots…**.
2. Click **Plot** in the row you want.

---

## 9. Tools to make a model

All model tools make a **Model** tab. The tab shows:

- The line of the model on the observations.
- The RMS, AIC and BIC. A smaller RMS means a better fit.
- A plot of the residuals under the chart.

To hide the model, click **Hide model**. To see the list of all models, click **Analysis > Models…**.

![The Models window](images/10-models-list.png)

1. Click a model name (1) to show it.
2. Click **Delete** (2) to remove it.

### 9.1 Fourier model

**Function.** The Fourier model fits a sum of sine waves to the data. You give the periods and the number of harmonics for each period.

**Uses.** Use it for periodic stars. It gives the amplitude of each harmonic. It is the best tool for the light curve of a pulsating star.

#### Example: fit RR Lyr

1. Do a period search first (section 7.1).
2. Click **Analysis > Fourier model…**.
3. Check **Periods (days)** (1). It has the strongest period from the last period search: 0.5669. You can type other periods. Separate them with commas. To give a period its own number of harmonics, write the period, a colon and the number, for example `0.5669:5`.
4. Type **5** in **Harmonics per period** (2). RR Lyr has a sharp curve, so it needs more than one harmonic.
5. Click **Run** (3).

![The Fourier model window](images/08-fourier-dialog.png)

The button **Use strongest DC DFT peaks** puts the strongest peaks from your last DC DFT in the **Periods** box.

![The Fourier model result](images/09-fourier-result.png)

6. Read the text (1). For RR Lyr, the fit gives an RMS of 0.063 mag. The amplitudes are 0.385 (harmonic 1), 0.162 (2), 0.090 (3), 0.057 (4) and 0.039 (5).
7. Click **Hide model** (2) to remove the line.
8. To see the line better, zoom into a short part of the chart (3). Use the box zoom ([section 5](#5-move-around-the-light-curve)).

With only one harmonic the RMS is much larger. Add harmonics until the RMS stops getting smaller.

### 9.2 Polynomial fit

**Function.** The polynomial fit fits a curve of the form `a0 + a1·t + a2·t² + …` to magnitude against time. You give the degree.

**Uses.** Use it to remove a slow trend, for example the slow change of a long-period variable. Do not use it for a fast pulsator over the whole data. A low-degree curve cannot follow a 0.567-day cycle.

#### Example: look for a trend in RR Lyr

1. Click **Analysis > Polynomial fit…**.
2. Type the degree in **Degree (0 to 30)** (1). Use **3**.
3. Click **Run** (2).

![The Polynomial fit window](images/11-polynomial-dialog.png)

![The Polynomial fit result](images/12-polynomial-result.png)

4. Look at the line (2). For RR Lyr the line is nearly flat. This shows that the mean brightness of RR Lyr does not change in this time span. The RMS (1) is large (0.31 mag) because the pulsation is not in the model.

### 9.3 Loess fit

**Function.** The Loess fit is a smooth line. At each point, it fits a straight line to the nearby observations and gives more weight to the nearest ones. Extra passes (robustness iterations) reduce the effect of bad points.

**Uses.** Use it to show the mean brightness trend without a formula. It works with light curves of slow stars, for example Mira stars and semiregular stars.

#### Example: the mean level of RR Lyr

1. Click **Analysis > Loess fit…**.
2. Keep **Bandwidth** at **0.3** (1). The bandwidth is the part of the data that each local fit uses. A smaller number follows the data more closely.
3. Keep **Robustness iterations** at **2** (2).
4. Click **Run** (3).

![The Loess fit window](images/13-loess-dialog.png)

![The Loess fit result](images/14-loess-result.png)

5. Look at the line (2). It shows a small change in the mean level of RR Lyr over the 357 days.

If the line has sharp spikes, make the bandwidth larger.

### 9.4 Piecewise linear model from means

**Function.** FeStar splits the data into bins of equal width in time. It finds the mean time and the mean magnitude of each bin. It then joins the means with straight lines.

**Uses.** Use it to see the long-term shape of the light curve and to estimate a time of maximum or minimum of a slow star.

#### Example: 20-day means of RR Lyr

1. Click **Analysis > Piecewise linear model from means…**.
2. Type the width of the bins in **Bin size (days)** (1). Use **20**.
3. Click **Run** (2).

![The piecewise linear window](images/15-piecewise-dialog.png)

![The piecewise linear result](images/16-piecewise-result.png)

4. Read the text (1). FeStar made 17 straight pieces from 20-day bins.

### 9.5 VeLa model

The **VeLa model** item is not available. VStar uses VeLa, a scripting language. FeStar does not have it yet. The menu item is grey.

---

## 10. Analyze a spectrum

Use this task to open the spectra of a star and look at them. There are two ways to open them. Then use the tools in the **Spectra** and **Spectra Comparison** tabs.

### 10.1 Open the spectra

Use one of these two ways.

*Way A: from the star card*

1. Load a star ([section 3.1](#31-load-from-the-aavso-international-database)).
2. In the star card, click **Spectra**.

FeStar opens the **Spectra** tab with the four newest spectra ([section 3.5.1](#351-load-spectra-from-the-star-card)).

*Way B: from the light curve*

1. Load a star and look at the **Light curve** tab.
2. Find a spectrum icon along the top of the chart. Each icon is at the time of one spectrum.
3. Click the icon.

FeStar opens the **Spectra** tab and shows that spectrum first ([section 3.5.2](#352-open-a-spectrum-from-the-light-curve)).

### 10.2 Look at one spectrum

Use the tools in the **Spectra** tab ([section 3.5.3](#353-read-a-spectrum-chart)).

| Tool | How to use it |
|---|---|
| Read a value | Put the pointer on the chart. |
| Move | Drag with the left mouse button. |
| Zoom | Hold **Ctrl** and turn the mouse wheel. Or drag with the right mouse button to zoom to a box. |
| Show all | Double-click. |
| More spectra | Click **Load more**. |
| Change the unit | Click **View > Spectrum wavelengths in nm (not Å)**. |

### 10.3 Compare spectra

Use the tools in the **Spectra Comparison** tab ([section 3.5.4](#354-compare-spectra) and [section 3.5.5](#355-analysis-tools-on-the-comparison-chart)).

1. In the **Spectra** tab, tick the check box of each spectrum you want. Click **Compare Spectra**.

| Tool | How to use it |
|---|---|
| Hide or show a spectrum | Clear or tick its check box in the list under the chart. |
| Find a spectrum | Put the pointer on its line or on its row in the list. The line gets its full colour. |
| Show a spectral line | Put the pointer on a line name under the wavelength numbers. A dashed line shows on the chart. |
| Keep a spectral line | Click the line name to pin it. Click it again to unpin it. |
| Measure a distance | Hold **Shift** and click the first point. Click the second point. Press **Esc** to remove the measure. |

---

## 11. Menus and settings

### 11.1 File menu

![The File menu](images/30-file-menu.png)

- **Open observation file…** loads a file from your computer.
- **Preferences…** (1) opens the settings window.
- **Quit** closes FeStar.

### 11.2 View menu

- **Reset zoom** shows all data again.
- **Calendar dates on the chart** shows dates (UT) on the time axis instead of JD.
- **Spectrum wavelengths in nm (not Å)** changes the unit in the spectra tab.

### 11.3 Help menu

The Help menu has links to this manual, to the VSX catalogue and to the BAA VSS database. It also shows the version of FeStar.

### 11.4 Preferences

![The Preferences window](images/31-preferences.png)

**AI provider.** The AI features are optional.

1. Click **File > Preferences…**.
2. Choose the **Provider** (1).
3. Paste your API key in the key box (2). Click **Save key**.
4. Click **Test connection** to check the key.

FeStar keeps the key in the system keyring, not in a file. FeStar sends the provider only a summary: the star name and type, the number of observations, the time span and some candidate periods. It does not send the observations. The provider can charge you for the use.

**Stellarium and N.I.N.A.**

1. Click **Browse…** (3) next to the program name. Select the program file.
2. Check the port number. The defaults are 8090 (Stellarium) and 1888 (N.I.N.A.).

Stellarium needs its Remote Control plugin on. N.I.N.A. needs the Advanced API plugin with its server started.

### 11.5 Themes

FeStar has four themes:

| Theme | Look |
|---|---|
| Default Dark | Grey panels, rounded buttons. |
| Default Light | The light version of Default Dark. |
| Console Dark | Near-black panels, a monospace font, thin outlines and sharp corners. |
| Console Light | The light version of Console Dark. |

1. Click **File > Preferences…**.
2. Select a theme in the **Theme** list. FeStar changes the theme immediately.

The **Dark mode** switch at the upper right changes between the dark and the light version of the theme. FeStar keeps your choice.

---

## 12. Troubleshooting

| Problem | What to do |
|---|---|
| The window is blank. | Set `VSTAR_OPENGL=1` and start FeStar again. |
| FeStar says it could not start. | Update your graphics driver. Send the files `startup.log` and `crash.log` with your bug report. On Windows they are in `%APPDATA%\VStar-RS\data`. |
| FeStar uses OpenGL, but your graphics driver now works. | Close FeStar and start it again after five minutes. FeStar then tries DirectX 12 again. |
| The star does not load. | Check the name. Try the name that VSX uses. Check your internet connection. |
| The period search finds no clear peak. | Show more bands or more observers. Change the period range. Check the data for bad points. |
| AoV does not find the period. | Make the range include the period you expect. The default range starts at about 1.7 days. |
| The phase plot is a cloud of points. | The period is wrong, or the period changes. Try an alias or another period. Use WWZ. |
| The WWZ run is slow. | Use a smaller frequency range or a bigger step. |
| The finder chart does not show (VSP). | Click **Open VSP on the web**, or use the local database in **File > Preferences**. |
| The finder chart shows an error about the star database (local). | Check the folder in **File > Preferences**. It must have the V50 files, for example `v50_1914.1476`. |
| The AI buttons are off. | Connect an AI provider in **File > Preferences**. |

---

## 13. Data sources and licence

Please give credit to the data sources that you use:

- AAVSO International Database (the AAVSO).
- The BAA VSS database. Use this text: "The BAA Photometry Database is acknowledged as the (part) source of data on which this article was based".
- ESA Gaia.

FeStar is a rewrite of AAVSO VStar and uses the GNU Affero General Public License v3. See the file `LICENSE`.
