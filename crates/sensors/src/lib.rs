//! The readings of this computer, under the names that layouts use.
//!
//! | Name | Unit | From |
//! | :-- | :-- | :-- |
//! | `cpu.temperature` | °C | `k10temp`, `zenpower` or `coretemp` |
//! | `cpu.load` | % | `/proc/stat` |
//! | `memory.used` | % | `/proc/meminfo` |
//! | `gpu.temperature`, `gpu.hotspot`, `gpu.memory.temperature` | °C | `amdgpu` |
//! | `gpu.load`, `gpu.memory.used` | % | `amdgpu` |
//! | `gpu.power` | W | `amdgpu` |
//! | `gpu.fan.speed` | rpm | `amdgpu` |
//! | `psu.power` | W | `corsairpsu` |
//! | `psu.temperature` | °C | `corsairpsu` |
//! | `coolant.temperature` | °C | OpenLinkHub |
//! | `pump.speed` | rpm | OpenLinkHub |
//!
//! A sensor that is missing or cannot be read is left out, and the panel shows a dash.

mod hub;
mod kernel;

pub use hub::{HUB_ADDRESS, HubReader, parse as parse_hub};
pub use kernel::Kernel;

use std::{collections::BTreeMap, net::SocketAddr};

/// Readings by sensor name.
pub type Values = BTreeMap<String, f64>;

/// Every source of readings.
pub struct Sensors {
    kernel: Kernel,
    hub: HubReader,
}

impl Sensors {
    /// The sensors of this computer. Starts a thread that asks the OpenLinkHub at `hub`, which is
    /// normally [`HUB_ADDRESS`], for its readings.
    pub fn new(hub: SocketAddr) -> Self {
        Self { kernel: Kernel::new("/"), hub: HubReader::start(hub) }
    }

    /// The current readings.
    pub fn read(&mut self) -> Values {
        let mut values = self.kernel.read();
        values.extend(self.hub.latest());
        values
    }
}
