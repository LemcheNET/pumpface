<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="branding/svg/pumpface-logo-horizontal-light.svg">
    <img alt="pumpface" src="branding/svg/pumpface-logo-horizontal-dark.svg" width="460">
  </picture>
</p>

<p align="center">
  A status display for the LCD on a CPU cooler's pump, for KDE Plasma on Linux.<br>
  Temperatures, loads and the time: at the login screen, on the desktop and while it is locked.
</p>

<p align="center">
  <img src="docs/images/quantum.png" width="240" alt="The sample layout with made-up readings: clock, temperature dials, coolant, pump speed, power, a load graph and memory bars">
  &nbsp;&nbsp;
  <img src="docs/images/designer.png" width="420" alt="The designer: the layout on a canvas, with its theme and background colour beside it">
</p>

> [!IMPORTANT]
> pumpface is in early development and has been **tested on one computer**. It also needs a change to how
> the computer starts, which the package does not make for you. See [Requirements](#requirements) and
> [Status](#status).

pumpface is an independent project, not made, endorsed or supported by Corsair.

## Contents

- [Why](#why)
- [Features](#features)
- [How it works](#how-it-works)
- [Requirements](#requirements)
- [Install](#install)
- [Design your screen](#design-your-screen)
- [Sensors](#sensors)
- [The layout file](#the-layout-file)
- [Troubleshooting](#troubleshooting)
- [Uninstall](#uninstall)
- [Security](#security)
- [Development](#development)
- [Status](#status)
- [Licence](#licence)

## Why

To Linux, the LCD on the pump is an ordinary monitor. The desktop extends onto it, the mouse
disappears into it, and it locks together with the session. Programs that draw on it start only after
you log in.

pumpface takes the panel away from the desktop and gives it to a background service, so that it always
shows your readings and nothing else.

## Features

- **Always on.** The panel works from the login screen onwards, and while the screen is locked.
- **Not part of the desktop.** The mouse and windows cannot reach it.
- **A designer.** Drag dials, graphs, bars, a clock and text onto a canvas. The panel changes when you
  save.
- **Background pictures and themes.** Place, zoom and darken a JPEG, PNG or WebP picture, or choose one
  of five themes.
- **A plain file.** The layout is readable YAML, which you can also edit by hand.
- **Local only.** No telemetry, no update check. The service can reach only this computer.

## How it works

| Part | Job |
| :-- | :-- |
| `pumpfaced` | A system service without rights of its own. It reads the sensors and draws the layout once a second |
| `pumpface-broker` | Asks the compositor, KWin, for the panel and hands it to `pumpfaced`. One runs at the login screen and one in your session |
| `pumpface-designer` | Edits the layout |
| `pumpface-setup` | Turns the services on and off |

KWin can lend a display to one program, but only a display that the kernel does not count as part of the
desktop. The panel becomes one when the kernel gets a changed EDID, the panel's description of itself, as
the computer starts. [docs/architecture.md](docs/architecture.md) explains the design and the decisions
behind it.

## Requirements

- The Corsair iCUE LINK 5" LCD (720×1280), connected with DisplayPort.
- KDE Plasma 6 on Wayland. For the login screen: SDDM running on KWin, as Kubuntu 26.04 sets it up.
- Ubuntu 26.04 or a flavour of it, on amd64, for the package.
- The changed EDID, set at start. **There is no general tool for this yet.** `tools/boot-trial.sh` does it
  for the maintainer's computer only, and changes the kernel's parameters and the initramfs. Without it,
  the panel stays an ordinary monitor and pumpface waits.
- [OpenLinkHub](https://github.com/jurkovic-nikola/OpenLinkHub) for the coolant temperature and the pump
  speed. Everything else works without it.

## Install

**With apt**. Add the
[repository of all LemcheNET products](https://products.lemche.net/#apt) once, then install:

```bash
curl -fsSLo /tmp/lemchenet-archive-keyring.deb https://products.lemche.net/apt/lemchenet-archive-keyring.deb
sudo apt install /tmp/lemchenet-archive-keyring.deb
sudo apt update && sudo apt install pumpface
```

**From source.** This needs the tools under [Development](#development) and
[nfpm](https://nfpm.goreleaser.com):

```bash
make deb
sudo apt install ./dist/pumpface_*_amd64.deb
```

Installing starts nothing by itself. Turn pumpface on, as yourself:

```bash
pumpface-setup on
```

It shows what it will change and asks first. It adds you and the login screen to the group `pumpface`,
whose members may hand the panel to the service. **Restart the computer once** after that, because your
session joins the group only then.

| Command | What it does |
| :-- | :-- |
| `pumpface-setup on` | Starts pumpface now and at every start of the computer |
| `pumpface-setup status` | Shows what runs, what is missing and the latest messages |
| `pumpface-setup off` | Stops it and keeps it from starting. Your layout is kept |

## Design your screen

Open **pumpface** from the application menu. It shows the layout that is on the panel, with live readings.

| To | Do this |
| :-- | :-- |
| Add a widget | **Add**, then choose a dial, graph, bar, value, clock, date or text |
| Move it | Drag it, or use the arrow keys: one pixel, or ten with Shift |
| Resize it | Drag its frame |
| Leave the 10-pixel grid | Hold Shift while dragging |
| Remove it | Delete |
| Change its colour, or the settings of a clock, date or text | Select it and use the side panel |
| Change the theme or the background colour | Select nothing and use the side panel |
| Put a picture behind the widgets | **Background**: drag the frame, zoom with the mouse wheel, and darken the picture to keep the numbers readable |

The panel changes only on **Save to panel**. Saving rewrites the file without any comments in it, and
keeps the version before with `~` after its name.

A copy of the background picture, at most 2560 pixels a side, goes into the layout's folder. The original
is not changed. Copies that are no longer used are not removed.

Scales, warning limits and the order of overlapping widgets can be changed only in
[the layout file](#the-layout-file).

## Sensors

| Name | Unit |
| :-- | :-- |
| `cpu.temperature`, `cpu.load` | °C, % |
| `memory.used` | % |
| `gpu.temperature`, `gpu.hotspot`, `gpu.memory.temperature` | °C |
| `gpu.load`, `gpu.memory.used` | % |
| `gpu.power`, `gpu.fan.speed` | W, rpm |
| `psu.power`, `psu.temperature` | W, °C |
| `coolant.temperature`, `pump.speed` | °C, rpm |

The GPU readings need an AMD card, the PSU readings a Corsair power supply, and the last two
OpenLinkHub. A reading that is missing is shown as a dash.

## The layout file

The layout on the panel is `/var/lib/pumpface-layout/layout.yaml`. The service loads it again when you save
it. If there is a mistake in it, the service says so in its log and keeps the old one.

```yaml
version: 1
name: Example
theme: quantum-dark
background:
  image: {file: loop.png, fit: fill, dim: 0.4}
widgets:
  - type: arc
    id: cpu-temperature
    rect: {x: 40, y: 290, width: 300, height: 300}
    label: CPU
    reading: {sensor: cpu.temperature, min: 20, max: 95, warn: 75, critical: 88, unit: °C}
```

| Part | Choices |
| :-- | :-- |
| `theme` | `quantum-dark`, `quantum-light`, `minimal`, `high-contrast`, `pumpface` |
| `type` | `arc`, `ring`, `bar`, `value`, `graph`, `clock`, `date`, `text` |
| `fit` | `fill`, `fit`, `stretch`, or `{crop: {x, y, width, height}}` in picture pixels |
| `colour` | Replaces one widget's colour: `"#rrggbb"` or `"#rrggbbaa"` |

A picture is a PNG file in the same folder as the layout; a path is refused. A layout holds data
only and cannot run commands.

## Troubleshooting

Start with `pumpface-setup status`. The logs say more:

```bash
journalctl -b -u pumpfaced
journalctl --user -b -u pumpface-broker
```

| Problem | Cause and remedy |
| :-- | :-- |
| The broker says it is "not allowed to reach pumpfaced" | Your session is not in the group `pumpface`. Run `pumpface-setup on`, then restart the computer. Logging out is not always enough |
| The broker waits, and the mouse can reach the panel | The kernel did not get the changed EDID. See [Requirements](#requirements) |
| The panel stays dark after it was switched off and on in software | Unplug its cable and plug it in again. On the tested graphics card the link does not recover by itself |
| A reading is a dash | The sensor is missing on this computer, or OpenLinkHub does not run |
| The panel shows the old layout | The new one has a mistake in it. The log of `pumpfaced` says where |

## Uninstall

```bash
pumpface-setup off
sudo apt purge pumpface
```

Your layouts stay in `/var/lib/pumpface-layout`, and the group `pumpface` stays too. The changed EDID is not
part of the package: until you take it out of the boot settings, the desktop does not use the panel.

## Security

`pumpfaced` runs from the start of the computer, so it can do as little as possible. It has a user of its
own that exists only while it runs, no devices and no capabilities, and it can reach only this computer. A
layout holds data only and cannot run commands. `unsafe` code is forbidden, except where the designer meets
Qt, and everything pumpface reads is fuzzed.

Report a vulnerability as described in [SECURITY.md](SECURITY.md).

## Development

Needs Rust 1.93 or later. The designer also needs a C++ compiler and, on Ubuntu 26.04:

```bash
sudo apt install g++ qt6-base-dev qt6-declarative-dev qml6-module-org-kde-desktop \
  qml6-module-org-kde-kirigami qml6-module-qtcore qml6-module-qttest qml6-module-qtquick-controls \
  qml6-module-qtquick-dialogs qml6-module-qtquick-layouts
```

| Command | What it does |
| :-- | :-- |
| `make test` | Formatting, clippy, the tests and shellcheck |
| `make preview` | Draws the sample layout with made-up readings to `preview.png`. `LAYOUT=` and `THEME=` choose others |
| `make designer` | Opens the designer without installing it |
| `make fuzz TIME=600` | Feeds broken data to everything pumpface reads, for ten minutes. Needs a nightly compiler and `cargo-fuzz` |
| `make audit` | Known holes, licences and origin of the libraries. Needs `cargo-deny` |
| `make deb` | Builds the package in `dist/`. Needs `nfpm` |

| Path | Purpose |
| :-- | :-- |
| `crates/core` | The layout format: reading, checking and writing YAML, and the themes |
| `crates/render` | Draws a layout and a set of readings to an image, on the CPU |
| `crates/screen` | Loads a layout file and draws it, for the service and the designer |
| `crates/sensors` | Reads the kernel's sensors and OpenLinkHub |
| `crates/panel` | Draws on a leased display, and passes the lease between programs |
| `crates/daemon`, `crates/broker`, `crates/designer` | The three programs |
| `layouts/quantum.yaml` | The sample layout, which uses every widget type |
| `packaging` | The `.deb`, the services and `pumpface-setup` |
| `tools` | Scripts for building, fuzzing and the maintainer's own computer |
| `fuzz` | The fuzz targets |
| `site` | The product page, <https://products.lemche.net/pumpface/> |
| `branding` | The logo, icons and colours, and how to use them |
| `docs` | The architecture, the decisions behind it and what was tried on the panel |

See [CONTRIBUTING.md](CONTRIBUTING.md) for how to propose a change and how a release is made.

## Status

Tested on Kubuntu 26.04 with KWin 6.6.7, a Radeon RX 7900 XTX and Rust 1.99.1, on 19 and 20 December
2026:

| What | Result |
| :-- | :-- |
| `make test` | Passes: 67 tests, formatting, clippy and shellcheck. One test uses the designer's real window, off screen, with a simulated mouse and keyboard |
| The panel | Confirmed by eye at the login screen after a restart, and through login, logout and a locked screen, before there was a package |
| Coming back | The panel returned by itself after a restart of either program and after each logout and login (from the logs) |
| The designer | Used by hand on the real panel, including a background picture |
| Themes | The first four drawn with the sample layout and `pumpface` with another one, and checked by eye |
| Processor use | `pumpfaced` and `pumpface-designer` about 3 % of one core each, measured over 20 and 10 seconds |
| `make fuzz` | All eight targets for 20 minutes without a crash, about 120 million inputs, and one more minute after the date library was replaced. An earlier round found a crash on a damaged PNG file, which is fixed and has a test |
| `make audit` | No known vulnerability, and no licence outside the list in `deny.toml`. `ttf-parser` is no longer maintained; `deny.toml` says why it is accepted |
| GitHub | The tests, a minute of fuzzing per target, the audit and the package build pass there. Everything except the designer also passes with Rust 1.93 |
| Release 0.1.0 | Built and published by the `Release` workflow. Installed with apt over a local test build on the real system, and the panel was drawn again about a second later (from the logs) |
| The group | After a restart of the computer, the login screen and the desktop session both handed over the panel as members of `pumpface`. The picture was confirmed by eye in both. The panel was dark for a few seconds at login, while one session handed over to the other |
| The package | Installed and turned on with `pumpface-setup` on the real system. In a container with systemd: installed, reinstalled and purged, and only a member of the group could connect |

**Untested:** the designer with Rust 1.93, the oldest version the project claims; other panels, graphics cards
and desktops.

**Not written yet:** scales, warning limits and the order of widgets in the designer; setting the panel's
EDID on other computers.

**Memory:** `pumpfaced` itself uses about 17 MB. At start it reads every installed font, so after a restart of
the computer systemd can show it at its limit of 256 MB. The rest is file cache, which Linux frees when it
needs the memory.

## Licence

MIT; see [LICENSE](LICENSE). The libraries inside the programs keep their own licences, which the package
installs as `/usr/share/doc/pumpface/THIRD-PARTY.txt`.
