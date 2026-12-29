//! Devices waiting for a decision: plugged in during this run, not allowed,
//! and not yet answered. The status icon shows them (`NeedsAttention`), so a
//! muted notification does not leave a blocked device unnoticed (#104).
//!
//! Pure bookkeeping, no GTK: the window feeds it device lists and decisions.

use crate::model::{Device, DeviceId, Target};

use super::notify::identity;

/// The waiting devices, oldest first, each with the identity it had when it
/// arrived: daemon ids are recycled (§2.4.1).
#[derive(Debug, Default)]
pub(super) struct Waiting(Vec<(DeviceId, String)>);

impl Waiting {
    /// Devices just announced (or held until unlock) start waiting.
    pub(super) fn add(&mut self, devices: &[Device]) {
        for device in devices {
            if !self.0.iter().any(|(id, _)| *id == device.id) {
                self.0.push((device.id, identity(device)));
            }
        }
    }

    /// The user's own policy change on `id` succeeded: it was answered.
    pub(super) fn decided(&mut self, id: DeviceId) {
        self.0.retain(|(waiting, _)| *waiting != id);
    }

    /// Keeps only devices still connected, still the same device, and still
    /// not allowed. Returns whether anything left.
    pub(super) fn retain_current(&mut self, devices: &[Device]) -> bool {
        let before = self.0.len();
        self.0.retain(|(id, expected)| {
            devices.iter().any(|device| {
                device.id == *id && device.target != Target::Allow && identity(device) == *expected
            })
        });
        self.0.len() != before
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    /// The device that has waited longest.
    pub(super) fn first(&self) -> Option<DeviceId> {
        self.0.first().map(|(id, _)| *id)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui_waiting.rs"]
mod tests;
