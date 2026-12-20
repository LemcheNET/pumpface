//! What can be added to a layout: the sensors with sensible scales, and the widgets' first sizes.

use pumpface_core::{Clock, Date, Gauge, Reading, Rect, Text, Widget};

/// A sensor, ready to use in a widget.
pub struct Sensor {
    pub name: &'static str,
    /// In the list of sensors.
    pub title: &'static str,
    /// On the panel, where there is less room.
    pub label: &'static str,
    unit: &'static str,
    range: (f64, f64),
    /// Warning and critical.
    limits: Option<(f64, f64)>,
    decimals: u8,
}

const fn sensor(
    name: &'static str,
    title: &'static str,
    label: &'static str,
    unit: &'static str,
    range: (f64, f64),
    limits: Option<(f64, f64)>,
) -> Sensor {
    Sensor { name, title, label, unit, range, limits, decimals: 0 }
}

/// Every reading the `sensors` crate can give.
pub const SENSORS: [Sensor; 14] = {
    const PERCENT: (f64, f64) = (0.0, 100.0);
    [
        sensor("cpu.temperature", "CPU temperature", "CPU", "°C", (20.0, 95.0), Some((75.0, 88.0))),
        sensor("cpu.load", "CPU load", "CPU load", "%", PERCENT, None),
        sensor("memory.used", "Memory used", "Memory", "%", PERCENT, Some((85.0, 95.0))),
        sensor(
            "gpu.temperature",
            "GPU temperature",
            "GPU",
            "°C",
            (20.0, 110.0),
            Some((85.0, 100.0)),
        ),
        sensor("gpu.hotspot", "GPU hot spot", "Hot spot", "°C", (20.0, 110.0), Some((95.0, 105.0))),
        sensor(
            "gpu.memory.temperature",
            "Video memory temperature",
            "Video memory",
            "°C",
            (20.0, 110.0),
            Some((95.0, 105.0)),
        ),
        sensor("gpu.load", "GPU load", "GPU load", "%", PERCENT, None),
        sensor(
            "gpu.memory.used",
            "Video memory used",
            "Video memory",
            "%",
            PERCENT,
            Some((85.0, 95.0)),
        ),
        sensor("gpu.power", "GPU power", "GPU", "W", (0.0, 400.0), None),
        sensor("gpu.fan.speed", "GPU fan speed", "GPU fan", "rpm", (0.0, 3500.0), None),
        sensor(
            "psu.power",
            "Power supply output",
            "Power",
            "W",
            (0.0, 1200.0),
            Some((900.0, 1100.0)),
        ),
        sensor(
            "psu.temperature",
            "Power supply temperature",
            "Power supply",
            "°C",
            (20.0, 80.0),
            Some((60.0, 70.0)),
        ),
        Sensor {
            decimals: 1,
            ..sensor(
                "coolant.temperature",
                "Coolant temperature",
                "Coolant",
                "°C",
                (20.0, 60.0),
                Some((45.0, 55.0)),
            )
        },
        sensor("pump.speed", "Pump speed", "Pump", "rpm", (0.0, 3500.0), None),
    ]
};

impl Sensor {
    pub fn reading(&self) -> Reading {
        Reading {
            sensor: self.name.into(),
            min: self.range.0,
            max: self.range.1,
            warn: self.limits.map(|l| l.0),
            critical: self.limits.map(|l| l.1),
            unit: self.unit.into(),
            decimals: self.decimals,
        }
    }
}

/// The kind of a widget, as in the YAML.
pub fn kind(widget: &Widget) -> &'static str {
    match widget {
        Widget::Arc(_) => "arc",
        Widget::Ring(_) => "ring",
        Widget::Bar(_) => "bar",
        Widget::Value(_) => "value",
        Widget::Graph(_) => "graph",
        Widget::Clock(_) => "clock",
        Widget::Date(_) => "date",
        Widget::Text(_) => "text",
    }
}

/// A new widget of this kind, in the top left corner.
pub fn widget(kind: &str, id: String) -> Option<Widget> {
    let rect = |width, height| Rect { x: 0.0, y: 0.0, width, height };
    let gauge = |id, rect, sensor: &Sensor| Gauge {
        id,
        rect,
        reading: sensor.reading(),
        label: sensor.label.into(),
        colour: None,
    };
    Some(match kind {
        "arc" => Widget::Arc(gauge(id, rect(300.0, 300.0), &SENSORS[0])),
        "ring" => Widget::Ring(gauge(id, rect(200.0, 200.0), &SENSORS[0])),
        "bar" => Widget::Bar(gauge(id, rect(640.0, 56.0), &SENSORS[2])),
        "value" => Widget::Value(gauge(id, rect(190.0, 180.0), &SENSORS[0])),
        "graph" => Widget::Graph(gauge(id, rect(640.0, 150.0), &SENSORS[1])),
        "clock" => Widget::Clock(Clock {
            id,
            rect: rect(640.0, 170.0),
            seconds: false,
            twelve_hour: false,
            colour: None,
        }),
        "date" => Widget::Date(Date {
            id,
            rect: rect(640.0, 50.0),
            format: pumpface_core::DateFormat::default(),
            colour: None,
        }),
        "text" => Widget::Text(Text {
            id,
            rect: rect(640.0, 50.0),
            text: "Text".into(),
            align: pumpface_core::Align::default(),
            bold: false,
            colour: None,
        }),
        _ => return None,
    })
}
