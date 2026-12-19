# pumpface Brand Guidelines

**pumpface** is an open-source status display manager for the Corsair iCUE LINK 5" LCD (720×1280, 9:16 portrait) on KDE Plasma / Linux.

This guide defines the visual identity, logo usage, color system, and desktop integration standards for the project.

---

## 1. Visual Concept

The **Compact Vector** emblem represents the hardware it drives:

- **9:16 Portrait Housing:** Mirrors the exact 720×1280 vertical aspect ratio of the Corsair iCUE LINK 5" LCD.
- **Side Fittings:** Twin right-hand AIO cooling tube connectors anchor the silhouette immediately to liquid-cooled PC hardware.
- **Gauge Face:** Two radial sensor arcs with needles form the eyes, paired with dual telemetry dots and an emerald smile—giving the pump block a friendly, readable personality at any size.

---

## 2. Logo Suite

All official assets are provided in scalable vector format (`svg/`).

| File | Variant | Best Used For |
| :--- | :--- | :--- |
| `svg/pumpface-logo-horizontal-dark.svg` | Primary horizontal (dark mode) | GitHub README (dark theme), docs header, website hero |
| `svg/pumpface-logo-horizontal-light.svg` | Primary horizontal (light mode) | GitHub README (light theme), light documentation sites |
| `svg/pumpface-logo-stacked-dark.svg` | Stacked lockup (dark mode) | Social preview cards, release banners, centered splash screens |
| `svg/pumpface-logo-stacked-light.svg` | Stacked lockup (light mode) | Print handouts, light-theme cards, stickers |
| `svg/pumpface-icon.svg` | Standalone mark (full color) | Small headers, badges, inline mentions, dark/slate UI |
| `svg/pumpface-app-icon.svg` | App icon & favicon (512×512) | KDE Plasma launcher, `.desktop` icon, browser favicon, Flathub/AUR |
| `svg/pumpface-icon-mono-light.svg` | Monochrome white (`#F8FAFC`) | Dark monochrome UI, terminal/CLI assets, dark overlays |
| `svg/pumpface-icon-mono-dark.svg` | Monochrome navy (`#121926`) | Light monochrome UI, single-color print, documentation diagrams |

---

## 3. Color Palette

The palette balances deep hardware surfaces with high-contrast emissive accents designed to read cleanly on an LCD behind tempered glass.

| Name | Hex | RGB | Role |
| :--- | :--- | :--- | :--- |
| **Neon Emerald** | `#00FF88` | `rgb(0, 255, 136)` | Primary accent, active status, smile arc, healthy sensor state |
| **Cyber Aqua** | `#00F5D4` | `rgb(0, 245, 212)` | Secondary accent, gauge needles, data waves, telemetry dots |
| **Deep Navy** | `#121926` | `rgb(18, 25, 38)` | Primary LCD screen background & dark-mode canvas |
| **Charcoal** | `#1E293B` | `rgb(30, 41, 59)` | Component frames, app icon tile, widget card backgrounds |
| **Off-White** | `#F8FAFC` | `rgb(248, 250, 252)` | Primary typography on dark surfaces & outer bezel highlights |
| **Muted Slate** | `#94A3B8` | `rgb(148, 163, 184)` | Subtitles, secondary labels, inactive ticks |

See [`PALETTE.md`](PALETTE.md) for CSS variables, Rust constants, and `pumpface` YAML theme mappings.

---

## 4. Typography

- **Wordmark:** Always set in **lowercase** (`pumpface`), bold (`700`), with tight tracking (`-0.025em`).
- **Primary UI / Heading Stack:** `'Inter', 'Plus Jakarta Sans', 'Cantarell', 'Noto Sans', system-ui, sans-serif`
- **Subtitles / Hardware Labels:** Uppercase, medium/semibold (`500`–`600`), wide tracking (`0.18em`–`0.22em`), e.g. `9:16 LCD DISPLAY MANAGER`.
- **Sensor Readouts & Code:** `'JetBrains Mono', 'Hack', 'Fira Code', monospace` with tabular numerals (`font-variant-numeric: tabular-nums`) so live temperatures and clocks do not jitter.

---

## 5. Clear Space & Sizing

- **Clear Space:** Maintain a minimum padding around any lockup equal to **25% of the icon's width** (the height of the lowercase `p` in `pumpface`).
- **Minimum Widths:**
  - Horizontal lockup: `160px` wide
  - Stacked lockup: `96px` wide
  - Standalone icon / App icon: `16px` (use `pumpface-icon-mono-*` or `pumpface-app-icon.svg` at `16px`–`24px` for crisp rendering)

### Do's & Don'ts

- **Do** keep the wordmark strictly lowercase (`pumpface`).
- **Do** use the `-dark` and `-light` variants to match the viewer's color scheme.
- **Don't** stretch or squash the 9:16 housing into a square or 16:9 ratio.
- **Don't** recolor the Neon Emerald / Cyber Aqua accents into low-contrast pastels on dark backgrounds.
- **Don't** place the full-color `-dark` horizontal logo directly on a white background.

---

## 6. KDE Plasma / Linux Desktop Integration

When packaging `pumpface` for Linux distributions (DEB, RPM, Arch, Flatpak):

- Install `svg/pumpface-app-icon.svg` to:
  ```text
  /usr/share/icons/hicolor/scalable/apps/pumpface.svg
  ```
- Reference it in `pumpface.desktop`:
  ```ini
  [Desktop Entry]
  Name=pumpface
  Comment=9:16 LCD display designer and manager for Corsair iCUE LINK
  Exec=pumpface
  Icon=pumpface
  Type=Application
  Categories=System;Monitor;Utility;Qt;KDE;
  ```
- For monochrome KDE Plasma system tray icons (Breeze Dark / Breeze Light), install `pumpface-icon-mono-light.svg` or use symbolic icon styling (`pumpface-symbolic.svg`).
