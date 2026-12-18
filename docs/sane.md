# Running Platen on SANE

Platen talks to scanners through SANE. It loads `libsane.so.1` when it starts and uses whatever SANE is set up to see; it never bundles a driver. Decisions PLT-5, PLT-90 to PLT-98 and PLT-190 to PLT-195.

## Choosing the backend

| How | Effect |
|---|---|
| `platen` | `auto`: SANE when `libsane.so.1` loads, otherwise three demo scanners with "Demo scanners (no scanning system)" in the status bar |
| `PLATEN_BACKEND=sane platen` or `platen --backend sane` | SANE only. Without libsane the window says "Scanning support is not installed." and offers Try again |
| `PLATEN_BACKEND=mock platen` | The three mock scanners, no hardware (what the tests and screenshots use) |

The flag wins over the variable. Settings are kept per scanner under `~/.config/platen/scanners/`, named after the maker and model, not the port, so a replugged scanner (or the same one through `airscan`) finds its file again.

## On the software test device (no hardware)

sane-backends ships a `test` backend: a pattern generator with a flatbed, a feeder, many option kinds and deliberate failures. Use a private configuration folder so nothing else is enabled and `/etc/sane.d` stays as it is:

```sh
mkdir -p /tmp/sane-test && echo test > /tmp/sane-test/dll.conf
SANE_CONFIG_DIR=/tmp/sane-test scanimage -L          # two "test:" devices
SANE_CONFIG_DIR=/tmp/sane-test PLATEN_BACKEND=sane platen
SANE_CONFIG_DIR=/tmp/sane-test PLATEN_SANE_TEST=1 cargo test -p platen-sane
```

In the window, pick the test picture "Grid" or "Color pattern" under Scanner options (Advanced) and choose Preview. "Enable test options" shows the generic option kinds. `scripts/e2e/11-sane-test-device.json` does this headless (`make e2e`), with its configuration folder in `scripts/e2e/sane-test-config/`. `man sane-test` lists every option.

## On the owner's Epson and Brother

Nothing below has been run; it is what to do, in order. Platen only reads a scanner's options when it opens one, and writes nothing until a preview or a scan.

1. **See what SANE sees first, without Platen.** `scanimage -L`. If both scanners appear, skip to step 4.
2. **Install the backends.** On Arch: `sane` (the backends, including `epsonds`, `epson2` and the `escl` and `net` backends), `sane-airscan` (driverless network scanners over eSCL or WSD: the usual way to reach a network Epson or a recent Brother) and, for a Brother with its own driver, `brscan4` or `brscan5` and the matching `brscan-skey` from the AUR (an Epson with a vendor driver may need `iscan` and its plugin from the AUR). Other distributions: `sane-utils` or `sane-backends`, `sane-airscan`.
3. **Enable them.** `/etc/sane.d/dll.conf` lists the backends SANE loads, one per line; the lines for `epsonds`, `epson2`, `airscan` and `brother5` (or `brother4`) must not start with `#`. A network scanner needs its address: for `airscan` nothing if it announces itself (mDNS, Avahi running), otherwise a line such as `"My Epson" = http://<address>/eSCL, eSCL` under `[devices]` in `/etc/sane.d/airscan.conf`; for a Brother's own driver `brsaneconfig5 -a name=<name> model=<model> ip=<address>` (`brsaneconfig4` for `brscan4`).
4. **USB permission.** A USB scanner needs the udev rules the backend packages install, and a user who may open it. On most systems the `scanner` group (Arch also uses `lp`) owns the device node: `sudo usermod -aG scanner,lp $USER`, then log out and in. If Platen says "No permission" for a USB scanner and `scanimage -L` as root lists it, this is why.
5. **Run Platen.** `platen` (auto) or `PLATEN_BACKEND=sane platen`. The Scanner dropdown lists each scanner; a scanner SANE reaches by two backends shows twice with the same name (the vendor backend first), because "Show other connections" is not built yet. Choose Preview first; a scan comes with the scan job.
6. **If a scanner is missing**, `SANE_DEBUG_DLL=3 scanimage -L` shows which backends loaded; firewall and mDNS decide whether a network scanner appears.

## What this does not cover

No real scan, no Epson, no Brother, and no `PLATEN_HW_TEST` run. The three-pass, 16-bit and hand-scanner paths are checked on the `test` device only.
