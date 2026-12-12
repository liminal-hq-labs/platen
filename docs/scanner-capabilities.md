# Scanner capabilities

The settings a person sees come from what the scanner reports. This page says how a backend's report becomes Platen's capability model, shows a real device as a worked example, and maps the reference tool's controls onto device options and software.

## What SANE gives us

A SANE backend describes a device as a numbered list of options. Platen reads all of it and assumes none of it.

| SANE concept | Values | What Platen does with it |
|---|---|---|
| Option type | `BOOL`, `INT`, `FIXED` (16.16 fixed point), `STRING`, `BUTTON`, `GROUP` | Maps to `OptionValue::{Bool, Int, Number, Text}`; `BUTTON` becomes an action; `GROUP` becomes a heading in the "Scanner options" section |
| Unit | none, pixel, bit, mm, dpi, percent, microsecond | Kept on the option; drives the suffix in the UI and unit conversion |
| Constraint | none, range (min, max, quantization step), word list, string list | A range becomes a slider with a number field; a list becomes a dropdown (or a segmented control for two to four short entries); none becomes a plain field |
| Capability flags | `SOFT_SELECT`, `HARD_SELECT`, `SOFT_DETECT`, `EMULATED`, `AUTOMATIC`, `INACTIVE`, `ADVANCED` | Not `SOFT_SELECT`: read-only. `INACTIVE`: hidden, and its constraint is ignored. `ADVANCED`: Advanced view only. `AUTOMATIC`: an "Auto" choice is offered |
| Set-option info | `INEXACT`, `RELOAD_OPTIONS`, `RELOAD_PARAMS` | `INEXACT`: read the value back and show what the device took. `RELOAD_OPTIONS`: read every descriptor again, because another option changed |
| Parameters | frame format (grey, RGB, or separate red, green, blue), `pixels_per_line`, `lines` (−1 when unknown), `depth`, `bytes_per_line`, `last_frame` | Becomes `PageParams`. Three-pass frames are assembled in `platen-sane`. `lines == -1` means indeterminate progress |
| Status | `GOOD`, `UNSUPPORTED`, `CANCELLED`, `DEVICE_BUSY`, `INVAL`, `EOF`, `JAMMED`, `NO_DOCS`, `COVER_OPEN`, `IO_ERROR`, `NO_MEM`, `ACCESS_DENIED` | Mapped one to one onto `ScanError` ([architecture.md](architecture.md)) |

Well-known option names (from the SANE standard and long practice) are how Platen recognizes the options it gives first-class controls: `mode`, `resolution` (or `x-resolution` and `y-resolution`), `source`, `depth`, `tl-x`, `tl-y`, `br-x`, `br-y`, `preview`, `brightness`, `contrast`, `threshold`. Anything else is a device option and appears, untranslated, under "Scanner options" with the title and description the backend supplies.

Values of `mode` and `source` are free strings and differ by backend (`Color` or `Colour` or `24bit Color`; `Flatbed` or `FlatBed` or `Platen`; `ADF`, `Automatic Document Feeder`, `ADF Front`, `ADF Duplex`; `Transparency Unit`, `TPU`, `Positive Film`, `Negative Film`). `platen-sane` holds one table that classifies them into `ColourMode::{Colour, Grey, Lineart}` and `SourceKind::{Flatbed, Feeder, FeederDuplex, Transparency}` by case-insensitive match, and keeps the device's own string as the value to send back. A string the table does not know is still offered, with its own text as the label, classified `Other`.

Network scanners arrive through `sane-airscan` (eSCL and WSD) or the `escl` backend built into sane-backends, and vendor drivers (`epsonscan2`, `epkowa`, `brscan4`, `brscan5`, `hpaio`, `pixma`) register as ordinary SANE backends, so one SANE backend in Platen reaches all of them. The cost is that Platen inherits each backend's quirks, which is why nothing below trusts a descriptor blindly.

### Rules for distrust

- An inactive option's constraint is meaningless. Ignore it (see the worked example).
- A range with `min > max`, or a step larger than the span, is treated as "no constraint known" and the option is shown only in Advanced, as a plain number field.
- After setting `source` or `mode`, always read every descriptor again whether or not the backend said `RELOAD_OPTIONS`.
- The scan area's limits belong to the current source. Selections are clamped again when the source changes.
- Resolution may be a list or a range. A range is offered as a field with the common values (75, 100, 150, 200, 300, 400, 600, 1200, 2400, 4800) that fall inside it as suggestions.
- Geometry is set as `tl-x`, `tl-y`, `br-x`, `br-y`. Set the top-left pair to zero first when shrinking and the bottom-right pair first when growing, so no intermediate state is rejected.
- A device with no `preview` option still previews: Platen simply scans at the lowest resolution.
- The same physical scanner can appear twice (for example once through `escl` and once through `airscan`, or through a vendor backend). The chooser groups entries that share a model and address and prefers, in order: a vendor backend, `airscan`, `escl` (PLT-25). The others stay available under "Other connections".
- Camera devices (`v4l`) are filtered out of the chooser by default.

## The capability model

In `platen-core`. A sketch:

```rust
pub struct Capabilities {
	pub sources: Vec<SourceCaps>,       // at least one
	pub current_source: usize,
	pub device_options: Vec<DeviceOption>, // everything not first-class, in device order, with groups
}

pub struct SourceCaps {
	pub kind: SourceKind,               // Flatbed, Feeder, FeederDuplex, Transparency, Other
	pub device_value: String,           // what to send back
	pub area: Area,                     // max extent in mm, plus min size and step where known
	pub modes: Vec<ModeCaps>,           // Colour, Grey, Lineart, Other(label)
	pub resolutions: Resolutions,       // List(Vec<u32>) or Range { min, max, step }
	pub depths: Vec<u8>,                // bits per sample; [8] when the device has no depth option
	pub native: NativeControls,         // which of brightness, contrast, threshold, sharpen... the device has
	pub known: bool,                    // false until this source has been selected once
}

pub struct DeviceOption {
	pub id: OptionId, pub title: String, pub description: String, pub group: Option<String>,
	pub kind: OptionKind,               // Bool, Int, Number, Text, Action
	pub unit: Unit, pub constraint: Constraint,
	pub value: Option<OptionValue>,
	pub read_only: bool, pub advanced: bool, pub auto: bool,
}
```

SANE can only describe the current source, so `SourceCaps` for a source that has not been selected yet has `known: false` and the app fills it in the first time the person picks that source (and caches it in the scanner's file).

## Worked example: Brother MFC-L8610CDW over eSCL

Recorded on 2026-12-12 with `scanimage -L` and `scanimage -A -d 'escl:http://192.168.1.184:80'` (sane-backends 1.4.0). No scan was started and no option was set.

`scanimage -L` reported two devices:

```text
device `v4l:/dev/video0' is a Noname HD Pro Webcam C920 virtual device
device `escl:http://192.168.1.184:80' is a Brother MFC-L8610CDW series adf,platen scanner
```

The option list, as printed:

```text
--mode Lineart|Gray|Color [Lineart]
--resolution 100|200|300|600dpi [100]
--source Flatbed|ADF|ADF Duplex [Flatbed]
-l 0..214.545mm [0]
-t 0..295.571mm [0]
-x 1.35466..215.9mm [215.9]
-y 1.35466..296.926mm [296.926]
--preview[=(yes|no)] [no]
--preview-in-gray[=(yes|no)] [no]
--brightness 32756..760726072 (in steps of 21974) [inactive]
--contrast 760726072..21974 (in steps of 760793280) [inactive]
--sharpen 0..9 [inactive]
--threshold 9..0 (in steps of 1) [inactive]
```

What Platen makes of it:

| Reported | Becomes | Note |
|---|---|---|
| The `v4l` webcam | Filtered out of the chooser | A camera, not a scanner |
| `--source Flatbed\|ADF\|ADF Duplex` | Three sources: `Flatbed`, `Feeder`, `FeederDuplex` | The "Scan both sides" switch is the difference between the last two |
| `--mode Lineart\|Gray\|Color`, default Lineart | Colour, Greyscale, Black and white | The device default is Lineart. Platen's own default is Colour (PLT-26): a device default is used only when Platen has no opinion |
| `--resolution 100\|200\|300\|600dpi` | A dropdown of four values | No 75 dpi, so preview runs at 100 dpi: 850 × 1169 pixels for this glass |
| `-l`, `-t`, `-x`, `-y` | Flatbed area 215.9 × 296.926 mm (US Letter width, just under A4 length), minimum 1.35466 mm | `scanimage` prints width and height; the options underneath are `tl-x`, `tl-y`, `br-x`, `br-y`. A4 (210 × 297 mm) is offered as a size and clamped to 296.926 mm long. The 1.35466 mm minimum is 16 pixels at 300 dpi |
| "rounded value of br-x from 215.9 to 215.9" | `INEXACT` on set | The read-back value is what the UI shows |
| `--preview`, `--preview-in-gray` | Used by Platen's Preview button, not shown as controls | |
| `--brightness`, `--contrast`, `--sharpen`, `--threshold`: all `[inactive]`, with ranges such as `32756..760726072` and `9..0` | Hidden. The device has no native brightness, contrast, sharpen or threshold in this state | The ranges are uninitialized memory from the backend. This is the reason for the "ignore an inactive option's constraint" and "reject `min > max`" rules. Platen's software adjustments take over |
| No `depth` option | `depths: [8]` | The 16-bit choice is not offered |
| No transparency source | No film controls | |

Not verified: the scan area for the `ADF` and `ADF Duplex` sources. Reading it means setting `source`, which was out of bounds for this exercise. Feeders usually report a longer maximum (legal length), which is why the model keeps an area per source.

## Mapping the reference tool's controls

The reference tool's controls ([research.md](research.md)) fall into three groups: what the device does, what Platen asks the device for, and what Platen does in software afterwards. Software is the default for every adjustment (PLT-14), so the same control exists and behaves the same on every scanner; a device's native version, when it has one, is offered under "Scanner options" in Advanced. Platen's adjustments are per selection and automatic values are measured from each selection's own pixels (PLT-60), which only software can do: see "Per selection, and the scanner's own adjustments" below.

| Reference control | Platen control | Device side (SANE) | Software side (`platen-imaging`) | Phase |
|---|---|---|---|---|
| Document Source | Source | `source` | — | P1 |
| Scanning Side (single, double) | Scan both sides | `source` = the duplex entry, or a `duplex` option | Later: manual duplex (scan fronts, flip, scan backs, interleave) | P7 |
| Document Type (reflective, film) | Folded into Source: "Transparency unit" appears as a source | `source`, sometimes `film-type` | Negative inversion and orange-mask removal | P8, only if a device offers it |
| Image Type (colour, greyscale, black and white) | Colour mode | `mode` | Greyscale and black-and-white conversion when the device lacks the mode | P1 |
| Bit depth (24-bit, 48-bit) | Bit depth (Advanced) | `depth` | — | P4 |
| Resolution | Resolution | `resolution` | Resample down when the asked value is not offered (scan at the next one up) | P1 |
| Document Size | Scan area: Automatic, Whole glass, paper sizes, Custom | `tl-x`, `tl-y`, `br-x`, `br-y` | Automatic = item detection on the preview | P2, P5 |
| Orientation, Rotate | Rotate (per selection): 0, 90, 180, 270 | — | Rotation | P2 |
| Correct Document Skew | Straighten | — | Deskew from the detected rectangle's angle, or from text lines for documents | P5 |
| Auto-locate, thumbnail preview | Detect items | — | Item detection | P5 |
| Brightness, Contrast, Gamma | Brightness, Contrast, Gamma sliders | `brightness`, `contrast` when present (Scanner options) | Tone curve | P6 |
| Threshold (black and white) | Threshold | `threshold` when present | One threshold per selection; "Automatic" = Otsu on that selection's pixels | P6 |
| Unsharp Mask | Sharpen: Off, Low, Medium, High | `sharpen` when present | Unsharp mask (radius and amount per level) | P6 |
| Descreening | Reduce print pattern | — | Low-pass matched to the scan resolution, then a light sharpen | P6 |
| Text Enhancement | Enhance text | — | Local contrast and background flattening | P6 |
| Image Option: remove background | Remove background | — | Paper-colour estimate from the selection, then levels | P6 |
| Dust Removal | Remove dust | — | Small-speck detection and median fill; conservative, off by default | P6 |
| Colour Restoration | Restore faded colour | — | Per-channel levels measured from the selection, with a saturation lift | P6 |
| Backlight Correction | Fix backlighting | — | Shadow lift on a luminance curve | P6 |
| Auto Exposure | Auto, per selection | — | Black and white points at 0.1% from each end of the selection's histogram, midtone from its median; shown, and refinable on top | P6 |
| Histogram, Tone Correction | Levels strip in the column (Advanced) | — | Black point, white point, midtone, with the selection's histogram before and after | P6 |
| Edge Fill, punch hole removal, blank page skip | Skip blank pages (feeder) | — | Blank-page test on ink coverage | P7 |
| Digital ICE (infrared) | Not planned | Needs an infrared channel that SANE rarely exposes | — | — |

### The order adjustments run in

Fixed, so results are repeatable and the preview matches the scan: crop and rotate → straighten → levels (Auto's measured points, or the manual ones) → restore faded colour → fix backlighting → brightness, contrast and gamma → saturation → remove background → reduce print pattern → remove dust → sharpen → enhance text → colour-mode conversion and threshold. Every step is a pure function of a raster, its parameters and the resolution. The chain runs once per selection, on that selection's pixels, with that selection's values; the preview and the scan call the same function ([architecture.md](architecture.md), "The pipeline").

### Per selection, and the scanner's own adjustments

| Question | Answer |
|---|---|
| What does Auto measure? | The pixels of one selection (its inner 94%), never the whole scan. A dark photo beside a pale one each get their own black and white points. With no selections the scan area is the one item |
| Where do the numbers come from at scan time? | From the preview: the values shown are the values used (PLT-62). They are measured from the scan's own pixels only when there is no current preview |
| Can the scanner do it instead? | No. A device option applies to a whole pass, and one pass may cover several selections (PLT-10); a device cannot be told to expose two photos differently in one sweep. So no Platen adjustment is ever mapped onto a device option, even on a device that has `brightness` or `contrast` |
| What about the device's own `brightness`, `contrast`, `threshold`, `sharpen`, or gamma table? | They stay under "Scanner options", off or at the device's neutral value unless the person changes them (PLT-14). They act inside the scanner, before Platen sees a pixel, on the preview pass and the final pass alike, so Platen's measurement already includes them. Changing one after a preview marks the preview out of date, because the pixels Auto measured no longer describe what the scanner will send |
| What about a device's own automatic exposure? | Some backends offer an automatic setting (the `AUTOMATIC` flag, or an option of their own) that the scanner works out afresh for each pass from the area it scans. A whole-glass preview and a pass over one photo can then differ before Platen's adjustments run. Platen leaves such options as the device has them and shows a hint beside them: "The scanner sets this for each scan by itself, so the preview may not match." This is the one mismatch Platen cannot remove |
| Is the preview scanned differently? | Only in resolution. It uses the chosen source, colour mode and device options, at 8 bits, so what Auto measures is what the final pass will produce, coarser |

### What depends on resolution

| Step | Depends on resolution? | How the preview and the scan are kept alike |
|---|---|---|
| Levels, Auto, brightness, contrast, gamma, saturation, restore faded colour, threshold | No | Point operations on values held as fractions of the range. Identical at any resolution and bit depth |
| Fix backlighting, remove background, enhance text | A little: they use a local average | The window is a size in millimetres, large beside a preview pixel, so the preview shows it faithfully |
| Sharpen, reduce print pattern, remove dust | Yes: they act on detail a preview pixel cannot hold | The sizes are in millimetres and converted with the resolution, so the scan gets the right strength; the preview shows the step at its own scale and the control says "Approximate in preview" |
| Measuring (Auto) | No, by construction | Input above preview resolution is reduced to about 75 dpi before it is measured |

## Sizes

The paper-size list is built from the source's area: Whole glass (or "Whole sheet" for a feeder), then each of A4, A5, A6, B5, Letter, Legal, 10 × 15 cm, 13 × 18 cm, 4 × 6 in, 5 × 7 in and business card that fits within the area with a 1.5 mm tolerance, then Custom. Order follows the locale's paper: Letter first where the system's paper is Letter (as it is in Canada), A4 first elsewhere. Sizes are anchored at the device's origin corner, which is the top left of the preview as the device reports it.
