//! Devices as the interface knows them (docs/architecture.md §6.1–§6.2).

use std::collections::HashMap;

use super::error::ParseError;
use super::ids::{DeviceId, InterfaceType, UsbId};
use super::rule::{AttributeName, AttributeValue, Rule, RuleTarget};
use super::target::Target;

/// USB interface class of keyboards, mice and other human interface devices.
const HID_CLASS: u8 = 0x03;

/// Every field optional: a missing attribute is normal, not an error (§6.2).
///
/// Strings here are already converted for display (lossily, if the device
/// supplied bytes that are not UTF-8).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceAttributes {
    /// The product string.
    pub name: Option<String>,
    /// `vendor:product`.
    pub usb_id: Option<UsbId>,
    /// The serial number string.
    pub serial: Option<String>,
    /// The port, e.g. `3-2` or `usb1`.
    pub via_port: Option<String>,
    /// Hash of the device descriptor.
    pub hash: Option<String>,
    /// Hash of the parent device.
    pub parent_hash: Option<String>,
    /// Interface types, in the order reported.
    pub with_interface: Vec<InterfaceType>,
    /// Connection type, e.g. `hotplug`.
    pub with_connect_type: Option<String>,
}

impl DeviceAttributes {
    /// Extracts the attributes of a parsed device rule.
    #[must_use]
    pub fn from_rule(rule: &Rule) -> Self {
        let text = |name| {
            rule.string_value(name)
                .map(|s| s.to_string_lossy().into_owned())
        };
        let usb_id = rule.attribute(AttributeName::Id).and_then(|a| {
            a.values.as_slice().iter().find_map(|v| match v {
                AttributeValue::UsbId(id) => Some(*id),
                _ => None,
            })
        });
        let with_interface = rule
            .attribute(AttributeName::WithInterface)
            .map(|a| {
                a.values
                    .as_slice()
                    .iter()
                    .filter_map(|v| match v {
                        AttributeValue::Interface(i) => Some(*i),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            name: text(AttributeName::Name),
            usb_id,
            serial: text(AttributeName::Serial),
            via_port: text(AttributeName::ViaPort),
            hash: text(AttributeName::Hash),
            parent_hash: text(AttributeName::ParentHash),
            with_interface,
            with_connect_type: text(AttributeName::WithConnectType),
        }
    }

    /// Builds attributes from the `a{ss}` dictionary carried by the device
    /// signals. Unknown keys are ignored; malformed values are dropped, never
    /// fatal.
    #[must_use]
    pub fn from_signal_map(map: &HashMap<String, String>) -> Self {
        let get = |key: &str| map.get(key).cloned();
        Self {
            name: get("name"),
            usb_id: map.get("id").and_then(|v| UsbId::parse(v.as_bytes())),
            serial: get("serial"),
            via_port: get("via-port"),
            hash: get("hash"),
            parent_hash: get("parent-hash"),
            with_interface: map
                .get("with-interface")
                .map(|v| parse_interface_list(v))
                .unwrap_or_default(),
            with_connect_type: get("with-connect-type"),
        }
    }

    /// Whether the device declares a HID interface (class `03`): once allowed it
    /// can type or point by itself. A description of what it declares, not a verdict.
    #[must_use]
    pub fn declares_input(&self) -> bool {
        self.with_interface.iter().any(|i| i.class() == HID_CLASS)
    }

    /// Whether it declares HID together with another function, such as storage:
    /// the usual shape of a "BadUSB" device.
    #[must_use]
    pub fn input_with_other_functions(&self) -> bool {
        self.declares_input() && self.with_interface.iter().any(|i| i.class() != HID_CLASS)
    }

    /// Overlays `newer` on `self`: every field `newer` has wins (§5.4 rule 3).
    pub fn merge_from(&mut self, newer: Self) {
        fn take<T>(slot: &mut Option<T>, newer: Option<T>) {
            if newer.is_some() {
                *slot = newer;
            }
        }
        take(&mut self.name, newer.name);
        take(&mut self.usb_id, newer.usb_id);
        take(&mut self.serial, newer.serial);
        take(&mut self.via_port, newer.via_port);
        take(&mut self.hash, newer.hash);
        take(&mut self.parent_hash, newer.parent_hash);
        take(&mut self.with_connect_type, newer.with_connect_type);
        if !newer.with_interface.is_empty() {
            self.with_interface = newer.with_interface;
        }
    }
}

/// Parses the signal form of `with-interface`: either `cc:ss:pp` or a braced
/// list `{ cc:ss:pp cc:ss:pp }`. Invalid entries are skipped.
fn parse_interface_list(text: &str) -> Vec<InterfaceType> {
    text.split(|c: char| c.is_whitespace() || c == '{' || c == '}')
        .filter(|s| !s.is_empty())
        .filter_map(|s| InterfaceType::parse(s.as_bytes()))
        .collect()
}

/// A mutating operation in flight on a device, and what the row should say
/// about it (docs/architecture.md §5.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PendingKind {
    /// Just started: spinner and a Cancel button.
    Started,
    /// Running for 20 s: "Waiting for authentication".
    WaitingForAuthentication,
    /// Running for 180 s: a warning that no Polkit agent may be running. The
    /// operation is **not** cancelled.
    PossiblyNoAgent,
}

/// One device as the interface knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// The daemon's table index. Not the `id` attribute.
    pub id: DeviceId,
    /// Authorization state.
    pub target: Target,
    /// Rule text as returned by `listDevices`, verbatim.
    pub rule_text: String,
    /// Parsed attributes; empty when the text could not be parsed.
    pub attrs: DeviceAttributes,
    /// Set when the rule text could not be parsed. The row is still shown,
    /// with the raw text: hiding a device is the worst possible failure (§7.2).
    pub parse_error: Option<ParseError>,
    /// Set when a mutating operation on this device is in flight.
    pub pending: Option<PendingKind>,
}

impl Device {
    /// Builds a device from a `listDevices` entry and the result of parsing
    /// its text. Never fails: an unparseable rule still produces a row.
    ///
    /// The parsing itself is done by the caller (see
    /// [`crate::rules::parse_device`]) so that `model` depends on nothing.
    #[must_use]
    pub fn from_parsed(id: DeviceId, rule_text: String, parsed: Result<&Rule, ParseError>) -> Self {
        let (target, attrs, parse_error) = match parsed {
            Ok(rule) => (
                rule.target
                    .map_or(Target::Other(u32::MAX), rule_target_to_target),
                DeviceAttributes::from_rule(rule),
                None,
            ),
            Err(err) => (
                leading_target(&rule_text),
                DeviceAttributes::default(),
                Some(err),
            ),
        };
        Self {
            id,
            target,
            rule_text,
            attrs,
            parse_error,
            pending: None,
        }
    }
}

const fn rule_target_to_target(t: RuleTarget) -> Target {
    match t {
        RuleTarget::Allow => Target::Allow,
        RuleTarget::Block => Target::Block,
        RuleTarget::Reject => Target::Reject,
        RuleTarget::Match => Target::Other(u32::MAX),
    }
}

/// Best-effort target from the first word, for text the parser rejected.
fn leading_target(text: &str) -> Target {
    text.split_whitespace()
        .next()
        .and_then(|w| RuleTarget::from_keyword(w.as_bytes()))
        .map_or(Target::Other(u32::MAX), rule_target_to_target)
}

/// The aggregate produced by one coalescing window for one device (§5.4).
#[derive(Debug, Clone, PartialEq, Eq)]
// Each flag is an independent fact observed in one window, not a state.
#[allow(clippy::struct_excessive_bools)]
pub struct DeviceDelta {
    /// Which device.
    pub id: DeviceId,
    /// The device left during the window: drop its row.
    pub removed: bool,
    /// A `DevicePresenceChanged(Insert)` was observed in this window.
    pub observed_insert: bool,
    /// A `DevicePresenceChanged(Remove)` was observed in this window.
    pub observed_remove: bool,
    /// The latest known target, if any event carried one.
    pub target: Option<Target>,
    /// A policy event (`DevicePolicyApplied` or `DevicePolicyChanged`) set
    /// `target`: it is the daemon's decision, not the provisional target a
    /// presence event carries (§2.4.5).
    pub policy_decided: bool,
    /// The latest rule text, if any event carried one.
    pub rule_text: Option<String>,
    /// Accumulated attributes; later keys win.
    pub attrs: DeviceAttributes,
}

#[cfg(test)]
#[path = "../../tests/unit/model_device.rs"]
mod tests;
