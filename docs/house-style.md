# House style

How the Liminal HQ products look, read and ship, so Platen looks and reads like one of them. Read from the product repositories under `~/source/liminal-hq/`, the design folders under `~/Documents/Liminal HQ/`, and Lintel's themes, in December 2026. Paths are cited so each claim can be checked. Only conventions are taken; no artwork is copied.

Not verified: no app screenshots were found for Cadence, Spindle, Foyer, Flow or Mudroom, so their rows come from source and tokens. Spec documents were skimmed, not read in full. CI workflows were not read line by line.

## Per product

| Product | Visual language | Chrome and layout | Voice (real strings) | Id and packaging |
|---|---|---|---|---|
| **Waypoint** (file manager) | Warm stone-dark chrome `#1e1f22`, accent `#f97316`, outline icons (`waypoint/packages/chrome/src`). Icon: dark squircle, orange outline folder | Custom title bar with tabs, a path row with panel toggles, a Places sidebar, a status bar with free space and a view switch (`waypoint/SPEC.md`) | "Folder not found" · "{location} does not exist, or it was moved or deleted." · "Could not restore: no room" · "Choose a value between {min} and {max}." · "The change could not be saved: {reason}" (`waypoint/apps/waypoint/src/i18n/`) | `ca.liminalhq.waypoint`. About is a dialog: version, licence, built with, credit, Close |
| **Folio** (book layout) | Same warm chrome, accent `#f97316`. Icon: dark squircle, open book in an orange-to-plum stroke | Title bar with the app menu and a centred "Title — Kind"; a ribbon with an accent File pill and an Easy and Expert switch; an inspector card on the right; a page strip at the bottom (`folio/design/screenshots/app-1.jpg`) | "That picture could not be brought in." · "No picture put in yet" · "Nothing selected. Click something on the page, or right-click for more." · "Copy build details" · buttons "Centre", "To front" | `ca.liminalhq.folio`. About is its own window: art, name, tagline, a version chip that copies, About, Credits and Licence tabs (`folio/design/screenshots/about.jpg`) |
| **Planboard** (whiteboard) | The three Afterglow themes as data: grounds `#050507`, `#0f0e1a`, `#fbfaf6`; accents `#ffaa40`, `#a78bfa`, `#5e44cc`; window radius 12 (`planboard/apps/planboard/src/theme/tokens.ts`). Icon family with lockups and small silhouettes (`planboard/assets/icon/`) | One header row: menu, wordmark, board name, zoom chips, panel toggle, window buttons | "No bookmarks yet" · "This folder is empty" · "Could not save: {reason}" · "There are no boards on this server yet." · "Licensed under Apache-2.0 or MIT, at your option." | `ca.liminalhq.planboard`; an Arch `PKGBUILD.in` (`planboard/packaging/arch/`) |
| **Spindle** (DVD authoring) | The canonical Afterglow source: `--bg-app #050507`, `--bg-sidebar #0c0c10`, `--bg-panel #111116`, `--brand-orange #ffaa40`; Inter, Space Grotesk, JetBrains Mono; 13 px base (`spindle/apps/spindle/src/design-system.css`). Icon: disc mark in `#CF5D22` to `#F19B18` to `#ffaa40` on `#0A0A0D` | Not seen | "Add at least one title to the project before building." · "Add menus to see the navigation map." · "Add subtitle track…" | `ca.liminalhq.spindle` |
| **Desk** (retro shell) | Afterglow at pixel scale: black ground, orange focus, square corners (`desk/design/shell-og/screenshots/`) | Menu bar, toolbar, tree, list, details pane, status bar. About: tile, name, version, one line of purpose, "size · licence · Liminal HQ", OK | Rules in `desk/docs/HIG.md`: sentence case, `…` on anything that opens a dialog, Canadian English, "10:53 a.m." | — |
| **Jar** (desktop pet) | Deliberately off-system: Nunito, paper `#fbfaf6`, 18 px radius, pill buttons | Frameless transparent window | "No critter selected yet." · "Favourite spot" | `ca.liminalhq.jar` |
| **Emoji Nook** | Follows the host desktop theme. Settings rows: label at the start, control at the end; Cancel and Save at the bottom end | — | "Pick an emoji…" · "Close after selection" · "Start on login" | `ca.liminalhq.emoji-nook`; an AUR package |
| **Cadence**, **Foyer**, **Mudroom**, **Flow**, **Undertone** | Their own sub-palettes (Material-style tokens; a calm slate and clay pair; a terminal UI; a library with no UI) | — | "Add exercise" · "See everything at a glance." | `ca.liminalhq.<name>` where there is an app |

## What is the same everywhere

- **Palette.** A near-black ground (`#050507` in the app, `#0A0A0D` under icons), a warm orange accent (`#ffaa40` in Afterglow; `#f97316` in Waypoint and Folio), purple `#a78bfa` as the second colour, and status colours `#2ec66a`, `#fbbf24`, `#f43f5e`, `#60a5fa`.
- **Type.** Inter for body at 13 px, Space Grotesk for headings, JetBrains Mono for versions and paths.
- **Scale.** A 4 px spacing grid; radii 4, 8 and 12; window radius 12.
- **Icons in the UI.** 16 px outline strokes with round caps.
- **App icon.** A dark rounded squircle with one outline motif drawn in the plum-to-orange-to-amber gradient and a faint warm glow.
- **Hero.** `assets/hero.svg`, 1200 × 320: name, a one-line tagline and chips at the start; an animated scene at the end; `<title>`, `<desc>` and `role="img"`. `scripts/check-banner.sh` enforces the rules (no scripts, images, external references or web fonts; at most 61,440 bytes; reduced-motion and dark-scheme rules; a `data-loop`).
- **README.** Title, centred hero, badges, a one-paragraph pitch, a `> **Status:**` line, then "What it's for", install or "Trying it from source", Documentation, Contributing, the Liminal HQ line and Licence.
- **Chrome.** A custom-drawn title bar with a centred title and the window buttons at the end; solid surfaces, no blur in app chrome; a status bar at the bottom; the primary button at the bottom end.
- **Voice.** Canadian English; sentence case; no all-caps; `…` on a control that opens a dialog. Errors are plain and passive with the reason last: "X could not be Y: {reason}". Empty states are "No X yet" or one instruction that says how to fill the space. Buttons are a verb or a verb and noun.
- **Naming.** One-word noun names. "(c) Copyright 2026 Liminal HQ, Scott Morris". Publisher "Liminal HQ". `Apache-2.0 OR MIT`.
- **Repository.** `AGENTS.md` as the rules with a `CLAUDE.md` summary; `SPEC.md`; `docs/decisions.md`; SPDX headers checked by a script; Conventional Commits; tabs; a `ci.yml` with one job per check; a tag-driven release workflow.
- **Packaging.** deb and rpm from the bundler and an AppImage through the shared workflow (`liminal-hq/.github`, `package-arch-appimage.yml`); Arch packages for some. No product ships a Flatpak.

## What Lintel already gives

Lintel's themes are the same design system as data (`lintel/themes/tokens.json`, `lintel/docs/theming.md`), so Platen gets the house look by using roles and never writing a hex value.

| Role | `afterglow` | `afterglow-dark` | `afterglow-light` |
|---|---|---|---|
| `bg-app` | `#050507` | `#0f0e1a` | `#fbfaf6` |
| `bg-sidebar` | `#0c0c10` | `#141323` | `#f2eff4` |
| `bg-panel` | `#111116` | `#1a1828` | `#f2eff4` |
| `text-primary` | `#e0e0e0` | `#e4e2ec` | `#2b2a33` |
| `text-muted` | `#7c8796` | `#8f8da6` | `#6b6877` |
| `accent`, `focus-ring` | `#ffaa40` | `#a78bfa` | `#5e44cc` |

Also from Lintel: spacing `space-1` to `space-6` (4 to 24 px), radii 4, 8, 12 and pill, text sizes 11, 12, 13, 14 and 20 px, a 40 px title bar, a 28 px status bar, 28 px controls, motion at 120, 200 and 320 ms, the rules "hover lightens", "focus is a 2 px accent outline", "status is a 15% tint or a 6 px dot", and ready-made widgets in this style: title bar, menus, toasts, dialogs, the About window, the ribbon.

## Where Platen follows and where it differs

Platen is a tool window: a tall column of settings beside one large picture. It should feel like a utility, denser than a notes app and quieter than a creative one.

| Topic | Platen |
|---|---|
| Theme | Follows the system: `afterglow-dark` (indigo, purple accent) when dark, `afterglow-light` when light. View ▸ Theme and Preferences offer Lintel's ladder lightest to darkest (Light, Charcoal, Dark, Afterglow) and Classic, each with a short hint; an optional `theme-override.toml` changes single colours ([theming.md](theming.md)). No theme of its own |
| Command surface | **No ribbon.** Folio's ribbon suits an app with dozens of commands on a document. Platen has two primary actions (Preview, Scan) and a handful of preview tools, so it uses a title bar, an app menu, a tool strip in the preview and two buttons pinned under the settings. This is a deliberate difference from Folio (PLT-2) |
| Density | Compact: 28 px controls, `space-2` (8 px) between rows, `space-4` (16 px) between sections, labels above controls so the column can be narrow. Denser than Folio's inspector, about the same as Waypoint's |
| Settings column | Uses the `bg-sidebar` role, with a hairline `border-subtle` at its inner edge, like the sidebar in every product. Sections are headed in 12 px `text-muted`, sentence case |
| Preview surround | A neutral that is **not themed by the accent**: the `bg-app` role in dark themes and a mid grey from the `bg-panel` family in light, so colour judgments are not skewed. The scanned picture is never tinted, in any theme, which is Folio's rule for book paper ("book paper is never themed") |
| Selection colour | The `accent` role for the active selection's outline and handles, `text-muted` for inactive ones, each with a 1 px contrasting inner line so it reads on any picture |
| Primary button | Scan is the one accent button on screen. Preview is a default button beside it. At the bottom end of the column, as in the products' dialogs |
| Easy and Expert | Folio's words are "Easy" and "Expert". Platen says **"Basic" and "Advanced"** because the split follows SANE's own advanced flag and the reference tool's tab name; the control is the same segmented switch. Listed as an owner decision |
| Status bar | 28 px: scanner name and state at the start; selection size, output pixels and estimated file size at the end. Waypoint's pattern |
| Empty states | One line that says what to do: "Put something on the glass, then choose Preview." No illustration beyond a simple outline of a scanner lid drawn with theme roles |
| Errors | "The scan could not be saved: {reason}" · "No scanner was found." · "{scanner} is busy." Never a raw backend string as the headline; that goes under Details |
| About | Lintel's About window: art, "Platen", the tagline, a version chip that copies build details (including the SANE version found), About, Credits, Licence and Third-party |
| Wordmark | "Platen", capital P, in Space Grotesk. A lowercase lockup like Planboard's is not used |
| App id | `hq.liminal.Platen`, following the one other Lintel app (`hq.liminal.RemixBuilder`, Lintel's UIK-234). The Tauri products use `ca.liminalhq.<name>`. The two families disagree, so this is an owner decision |

## Hero, icon and packaging plan

Built by WP-PLT-22 ([work-packages.md](work-packages.md)).

- **Hero** (`assets/hero.svg`). Replace the Labs placeholder scene (a flask) with Platen's own, inside the same 1200 × 320 frame and the same banner rules: at the start, "Platen", the tagline and chips ("Rust", "Lintel", "SANE", "experimental"); at the end, a flat scanner glass seen from above with a light bar that sweeps across on a loop, and two tilted photo outlines that gain dashed selection rectangles as the bar passes. Still under reduced motion. Colours from the house gradient (plum `#5D3147`, `#CF5D22`, `#F19B18`, `#ffaa40`).
- **App icon** (`assets/icon/icon.svg` as the master). The family shape: an ink squircle (`#0A0A0D`), one outline motif in the gradient stroke — a scanner lid raised over a glass with a single light bar — and a faint warm glow. Small silhouettes at 16, 20 and 24 px drop the lid and keep the glass and bar. Rasters at 32, 64, 128, 256 and 512 px are rendered from the master by script and not committed by hand. The window icon is the straight-RGBA raster Lintel's `WindowConfig::icon` takes.
- **Desktop entry** (`packaging/app/hq.liminal.Platen.desktop`). `Name=Platen`, `GenericName=Scanner`, `Comment=Scan photos and documents`, `Categories=Graphics;Scanning;`, `Keywords=scan;scanner;photo;document;pdf;`, `StartupWMClass=hq.liminal.Platen`, the icon by id. Model: `remix-builder/packaging/app/hq.liminal.RemixBuilder.desktop`.
- **AppStream** (`packaging/app/hq.liminal.Platen.metainfo.xml`). Summary, description, the screenshots from the evidence folder, `project_license` `Apache-2.0 OR MIT`, `metadata_license` `CC0-1.0`, releases. Model: `remix-builder/packaging/app/hq.liminal.RemixBuilder.metainfo.xml`, the only one on this machine.
- **Packages.** An AppImage first (model: `remix-builder/packaging/app/build-appimage.sh` and its `appimage.yml`), then an Arch `PKGBUILD` (model: `planboard/packaging/arch/`), with `sane` as a dependency and `sane-airscan` and `tesseract` as optional ones. The AppImage does **not** bundle libsane or any backend: scanners need the system's SANE configuration, udev rules and vendor backends, and bundling would break the licence position in PLT-5. No Flatpak for now, as for every other product; SANE access from a sandbox is a project of its own.
