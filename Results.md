# DS4Linux 1.4.1 verification

| Milestone | Ordinary tests | Scope |
| --- | ---: | --- |
| 1.0.1 | 33 | Neutral and anti-dead zone, shifted recorder and trigger, gyro roll bias, flick duration |
| 1.1 | 35 | Lighting state transitions and bounded PadScope history |
| 1.2 | 37 | XML migration, modifier, long-press and double-tap actions |
| 1.3 | 40 | Geometry, filtering, staged triggers, touch and steering |
| 1.4 | 43 | DS3, paired frame merge, DualSense output bytes, DS4 USB mapping, DSU slot selection |
| 1.4.1 | 46 | Calibrated stick noise filtering, stale update responses and tray stop during reconnect |

On Ubuntu 26.10 x86-64, 14 additional checks passed on a release candidate with a wired DualShock 4 V2. The ten-second sample received 2,498 reports. The KWin script received a real focus callback. Automatic switching and restoration passed with a temporary process. Steam discovery saw 53 entries. The optional KWin helper uses [KDE scripting](https://develop.kde.org/docs/plasma/kwin/api/) and can fall back to process matching.

The DS4 light test sent a static color, switched to Off and released the worker. No optical measurement was made. The USB replay read 30,001 reports. The release build averaged 187 ns over one million synthetic default mappings on the test machine. This measures CPU processing only.

The SDL2 client moved, triggered a gate and returned to neutral in both evdev layouts. A separate compatibility run using an installed older SDL2 library also passed both layouts. Virtual PS4 required disabling SDL PS4 HIDAPI for the client. No commercial game session, Proton session or Steam Input comparison was completed.

## Experimental paths

- Extended DS4 USB packet mapping has synthetic coverage only. This machine restricts /dev/uhid. Kernel enumeration and game feedback remain unverified. The interface follows the [Linux UHID event format](https://www.kernel.org/doc/html/latest/hid/uhid.html).
- DualSense effects, DS3, Nintendo and selected Hori, Razer and Nacon identifiers have no physical validation here. Third-party support requires compatible DS4 reports. DualSense resistance is basic and RGB depends on driver LED nodes.
- Bluetooth, suspend and resume, persistent physical reconnect, multiple physical controllers and real emulator compatibility need further testing. DSU subscription and checksums passed on the wired pad. A synthetic second-slot request passed.
- Device links select a saved profile, including its calibration. There is no separate cross-profile hardware calibration database. DS4Windows XML migration covers a subset. Check the import report.
