//! The waiting set behind the status icon's attention state.
#![allow(clippy::unwrap_used)]

use super::*;
use crate::rules::parse_device;

fn device(id: u32, rule: &str) -> Device {
    parse_device(DeviceId::new(id), rule.into())
}

#[test]
fn announced_devices_wait_once_and_oldest_first() {
    let mut waiting = Waiting::default();
    assert_eq!((waiting.len(), waiting.first()), (0, None));
    let a = device(3, "block id 1234:0001 hash \"a\"");
    let b = device(5, "block id 1234:0002 hash \"b\"");
    waiting.add(std::slice::from_ref(&a));
    waiting.add(&[b.clone(), a.clone()]);
    assert_eq!(waiting.len(), 2);
    assert_eq!(waiting.first(), Some(DeviceId::new(3)));
    assert!(!waiting.retain_current(&[a, b]));
    assert_eq!(waiting.len(), 2);
}

#[test]
fn removal_allow_elsewhere_and_a_decision_end_the_wait() {
    let mut waiting = Waiting::default();
    let a = device(1, "block id 1234:0001 hash \"a\"");
    let b = device(2, "block id 1234:0002 hash \"b\"");
    let c = device(3, "block id 1234:0003 hash \"c\"");
    waiting.add(&[a.clone(), b.clone(), c.clone()]);
    // Blocked from the window, or allowed by a decision that succeeded.
    waiting.decided(DeviceId::new(1));
    assert_eq!(waiting.first(), Some(DeviceId::new(2)));
    // Allowed by any other means: the CLI, another client, a new rule.
    let b_allowed = device(2, "allow id 1234:0002 hash \"b\"");
    assert!(waiting.retain_current(&[b_allowed, c.clone()]));
    assert_eq!(waiting.first(), Some(DeviceId::new(3)));
    // Unplugged.
    assert!(waiting.retain_current(&[]));
    assert_eq!(waiting.len(), 0);
}

#[test]
fn a_recycled_id_is_a_different_device() {
    let mut waiting = Waiting::default();
    waiting.add(&[device(7, "block id 1234:0001 hash \"old\"")]);
    assert!(waiting.retain_current(&[device(7, "block id 1234:0001 hash \"new\"")]));
    assert_eq!(waiting.len(), 0);
    // Without a hash, the rule text without its target identifies it.
    waiting.add(&[device(8, "block id 1234:0002 serial \"S1\"")]);
    assert!(!waiting.retain_current(&[device(8, "reject id 1234:0002 serial \"S1\"")]));
    assert!(waiting.retain_current(&[device(8, "block id 1234:0002 serial \"S2\"")]));
}
