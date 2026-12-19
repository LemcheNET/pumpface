# pumpface README & Asset Snippets

Drop the `svg/` folder into `docs/brand/` (or `assets/brand/`) in your repository, then use the snippets below.

---

## GitHub README Header (Auto Dark / Light Mode)

GitHub automatically switches between the dark and light horizontal lockups based on the reader's theme:

```html
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/svg/pumpface-logo-horizontal-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/brand/svg/pumpface-logo-horizontal-light.svg">
    <img alt="pumpface — 9:16 LCD Display Manager" src="docs/brand/svg/pumpface-logo-horizontal-dark.svg" width="460">
  </picture>
</p>
```

---

## Centered Stacked Header (Auto Dark / Light Mode)

```html
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/svg/pumpface-logo-stacked-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/brand/svg/pumpface-logo-stacked-light.svg">
    <img alt="pumpface — Open Source Linux" src="docs/brand/svg/pumpface-logo-stacked-dark.svg" width="240">
  </picture>
</p>
```

---

## Brand-Matched README Badges

```markdown
![Rust](https://img.shields.io/badge/Rust-1.93%2B-121926?style=flat-square&logo=rust&logoColor=00FF88)
![Linux](https://img.shields.io/badge/KDE_Plasma-Linux-121926?style=flat-square&logo=kde&logoColor=00F5D4)
![Display](https://img.shields.io/badge/LCD-720×1280_(9:16)-1E293B?style=flat-square&labelColor=121926&color=00FF88)
![License](https://img.shields.io/badge/License-MIT-1E293B?style=flat-square&labelColor=121926&color=00F5D4)
```

---

## Recommended Repository Structure

```text
docs/
└── brand/
    ├── BRAND_GUIDELINES.md
    ├── PALETTE.md
    ├── ASSETS.md
    └── svg/
        ├── pumpface-icon.svg
        ├── pumpface-app-icon.svg
        ├── pumpface-icon-mono-light.svg
        ├── pumpface-icon-mono-dark.svg
        ├── pumpface-logo-horizontal-dark.svg
        ├── pumpface-logo-horizontal-light.svg
        ├── pumpface-logo-stacked-dark.svg
        └── pumpface-logo-stacked-light.svg
```
