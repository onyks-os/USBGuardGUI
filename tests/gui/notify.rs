use super::super::tests::pump;
use super::*;
use crate::rules::parse_device;

pub(in crate::ui) fn exercise(app: &adw::Application) {
    let notifier = Notifier::new(app);
    pump();
    // The quick-allow guard, shared by both buttons: no button for a device
    // that could type on its own, none while locked, none where the server
    // said it has no actions capability; unknown capability still offers one.
    assert!(quick_allow(false, false, Some(true)));
    assert!(quick_allow(false, false, None));
    assert!(!quick_allow(true, false, Some(true)));
    assert!(!quick_allow(false, true, Some(true)));
    assert!(!quick_allow(false, false, Some(false)));
    let mut d = parse_device(
        DeviceId::new(3),
        "block name \" Test \" hash \"hash-a\"".into(),
    );
    assert_eq!(display_name(&d), "Test");
    assert!(!notifier.still_offered(&d));
    notifier.announce(&[], false, false);
    notifier.announce(&[d.clone()], false, false);
    pump();
    assert!(notifier.still_offered(&d));
    let mut reused = d.clone();
    reused.attrs.hash = Some("different-device".into());
    assert!(
        !notifier.still_offered(&reused),
        "recycled ids must not authorize another device"
    );
    notifier.actions.set(Some(false));
    d.attrs.hash = None;
    d.attrs.name = Some("  ".into());
    assert_eq!(display_name(&d), "USB device 3");
    // Opt-in on, but the server said it has no actions capability: no
    // button, and the device is still recorded as offered.
    notifier.announce(&[d.clone()], false, true);
    assert!(notifier.still_offered(&d));
    reused = d.clone();
    reused.rule_text = "block name \"new\"".into();
    assert!(!notifier.still_offered(&reused));
    notifier.announce(&[d.clone(), reused.clone()], false, false);
    assert!(
        !notifier.still_offered(&d),
        "a group notification has no per-device allow action"
    );
    notifier.announce(&vec![d.clone(); 6], false, false);
    // An input device is announced without the one-click allow button.
    let keyboard = parse_device(
        DeviceId::new(4),
        "block name \"Stick\" with-interface { 08:06:50 03:01:01 }".into(),
    );
    notifier.actions.set(Some(true));
    notifier.announce(std::slice::from_ref(&keyboard), false, true);
    assert!(notifier.still_offered(&keyboard));
    notifier.withdraw();
    assert!(!notifier.still_offered(&d));
    d.rule_text = "block".into();
    assert_eq!(identity(&d), "");
}
