# pumpface Color Palette & Developer Snippets

Copy-paste color tokens for documentation, the widget designer UI, and `crates/core` themes.

## Color Table

| Token | Hex | RGB | Usage |
| :--- | :--- | :--- | :--- |
| `neon-emerald` | `#00FF88` | `0, 255, 136` | Primary accent, healthy state, active rings |
| `cyber-aqua` | `#00F5D4` | `0, 245, 212` | Secondary accent, graphs, gauge needles |
| `deep-navy` | `#121926` | `18, 25, 38` | LCD background, dark canvas |
| `charcoal` | `#1E293B` | `30, 41, 59` | Widget containers, housing frame |
| `slate-border` | `#334155` | `51, 65, 85` | Hairline borders, inactive gauge tracks |
| `muted-slate` | `#94A3B8` | `148, 163, 184` | Subtitles, units, secondary labels |
| `off-white` | `#F8FAFC` | `248, 250, 252` | Primary text on dark surfaces |

---

## CSS Custom Properties

```css
:root {
  --pf-neon-emerald: #00FF88;
  --pf-cyber-aqua: #00F5D4;
  --pf-deep-navy: #121926;
  --pf-charcoal: #1E293B;
  --pf-slate-border: #334155;
  --pf-muted-slate: #94A3B8;
  --pf-off-white: #F8FAFC;
}
```

---

## Rust Constants (`crates/core`)

```rust
pub mod brand_colors {
    pub const NEON_EMERALD: &str = "#00FF88";
    pub const CYBER_AQUA: &str = "#00F5D4";
    pub const DEEP_NAVY: &str = "#121926";
    pub const CHARCOAL: &str = "#1E293B";
    pub const SLATE_BORDER: &str = "#334155";
    pub const MUTED_SLATE: &str = "#94A3B8";
    pub const OFF_WHITE: &str = "#F8FAFC";
}
```

---

## Sample `pumpface` Layout Override (YAML)

Compatible with the `colour` widget override described in `README.md`:

```yaml
version: 1
name: Brand Accent Example
theme: quantum-dark
widgets:
  - type: arc
    id: cpu-temperature
    rect: {x: 40, y: 290, width: 300, height: 300}
    label: CPU
    colour: "#00FF88"
    reading: {sensor: cpu.temperature, min: 20, max: 95, warn: 75, critical: 88, unit: °C}
  - type: graph
    id: cpu-load
    rect: {x: 40, y: 620, width: 640, height: 220}
    label: LOAD
    colour: "#00F5D4"
```
