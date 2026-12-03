# Recover when USBGuard blocks your keyboard

USBGuard started without a policy, or with one that does not list your keyboard and mouse, blocks
them too. The [Quickstart](../tutorials/quickstart.md#2-start-usbguard-safely) avoids this by
generating a policy first. If it happened anyway, use whichever of these you still can.

## If another input still works

A built-in laptop keyboard or touchpad is often not a USB device, and USBGuard does not block it.
With any working input, allow the blocked devices in USBGuardGUI, **Permanently** so that they
also work after the next restart. Or, from a terminal:

```bash
sudo usbguard list-devices --blocked
sudo usbguard allow-device --permanent <number>
```

`<number>` is the first field of the device's line.

## From another computer

If the machine accepts SSH connections, log in from another computer and run the same two
commands.

## At the next boot

The boot menu runs before Linux, so a USB keyboard usually works there. Edit the boot entry,
add this to the kernel command line, and boot:

```text
systemd.mask=usbguard.service
```

USBGuard does not start for that boot only. Generate a policy that allows what is connected, then
start the daemon again:

```bash
sudo sh -c 'umask 077; usbguard generate-policy > /etc/usbguard/rules.conf'
sudo systemctl start usbguard.service
```

## Avoid it next time

- Generate the policy before starting USBGuard for the first time.
- Allow a new keyboard or mouse **Permanently** when you plug it in, not only for this session.
- Since 0.3.0, USBGuardGUI asks for confirmation before allowing any device that declares a
  keyboard or mouse interface, so read that question before answering.
