# Allow or block a device, for now or for good

Every row in the device list has three actions: **Allow**, **Block**, and **Reject**. Each asks how
long the decision should last.

![A device row with its Allow, Block, and Reject buttons](../assets/screenshots/02-device-action.png)

| Choice | What USBGuard does | After USBGuard restarts |
| :----- | :----------------- | :---------------------- |
| **This session only** | Changes the device's state in memory. | The policy applies again. |
| **Permanently** | Writes a rule for this device to the policy. | The rule still applies. |

*This session only* is preselected, because the less destructive choice is the one whose effect
disappears. To change the preselection: **Main menu → Preferences → Preselected choice for device
actions**.

- **Block** keeps the device connected but unusable.
- **Reject** removes it from the system; it can only be used again after it is unplugged and
  plugged back in. The program asks for confirmation first.

## Devices that act as a keyboard or mouse

A device that declares a HID interface (USB class `03`) can type or click on its own once
allowed. Such devices show a keyboard icon next to their state, and **Details** explains what
they declare. A device that declares HID *and* another function, such as storage, is the usual
shape of a "BadUSB" attack, and the details say so.

**Allow** asks for confirmation for these devices, and their notification has no
**Allow for this session** button. The marking describes what the device declares; it is not a
verdict on whether it is malicious. Your new keyboard is an input device too: confirm it, and
allow it **Permanently** so that it still works after USBGuard restarts.

If a blocked keyboard leaves you without input, see
[Recover when USBGuard blocks your keyboard](recover-keyboard.md).

Each action asks for the administrator password unless your system is configured otherwise (see
[Change policy with your own password](polkit-rule.md)). While the prompt is open, the row shows a
spinner and **Cancel**. After 20 seconds it says *Waiting for authentication*; after three minutes
it suggests that no Polkit agent may be running — but it never gives up on its own, because a slow
agent and a person fetching a password look the same.

!!! warning "Cancel stops waiting, not USBGuard"
    If you cancel after entering the password, USBGuard may already have made the change. The list
    always shows what USBGuard reports, so check the row after cancelling.

## Inspect a device

Click **Details** on its row to see USB interfaces, the physical port path, connection type,
and the state and device rule text reported by USBGuard. Missing attributes are shown explicitly.

The device rule text describes that device. The `listDevices` response does not identify the
effective policy rule, so the details view states that the matched rule is unavailable rather
than guessing from similar rules.
