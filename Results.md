# DS4Linux 4.0.0 verification

Milestones are ordered source commits. The release bundles all six changesets. Ordinary tests overlap across platforms and versions. Windows-target tests ran through Wine on Linux.

| Version | Linux | Windows x64 | Focus |
| --- | ---: | ---: | --- |
| 3.0.2 | 73 | 69 | XML macro transitions, flash color and gyro state |
| 3.1 | 75 | 71 | Touch inertia across report intervals and both DSU axis conventions |
| 3.2 | 77 | 73 | Extended PS4 report round trip and window title matching |
| 3.3 | 78 | 74 | Backup privacy, bounds checking and trace timestamps |
| 3.4 | 79 | 75 | Tuning exchange without imported actions |
| 4.0 | 81 | 78 | Restore rollback, title conflicts and Windows XInput decoding |

Clippy passed on both targets with warnings denied. The 4.0 Linux suite also passed 15 opt-in checks. The same physical controller passed four opt-in checks through Wine. Linux SDL2 checks repeated with a second runtime. The light test checks outgoing reports and errors. Wine retried short HID writes using the output-report fallback.

| Device or path | Evidence | Remaining checks |
| --- | --- | --- |
| Wired Sony DS4 V2 | USB monitoring on Linux and through Wine, local DSU packets in both orientations, simulated reconnect, light commands | Deliberate rotations in a motion client, manual calibration, actual cable loss, optical color and motor response |
| Virtual Linux Xbox and evdev PS4 | Independent event-device readback and SDL2 client transitions | Game-specific input, feedback and Steam Input interaction |
| Extended Linux USB DS4 | Packet tests | Kernel device creation restricted on test host |
| Windows virtual Xbox and PS4 | Cross-build, packet tests, XInput decoding and extended report layout | Native Windows driver, feedback, HidHide, game and player ordering |
| Bluetooth and DS4 V1 | Parser tests for wireless DS4 data | Physical wireless reconnect, radio interference and device version differences |
| DualSense and Edge | Synthetic reports and command construction | Hardware output, trigger reset, extra controls and haptics |
| Switch controllers and multiple physical players | Parser and slot logic, simultaneous Linux virtual outputs | Physical pairing and independent gameplay |

No competitive performance or latency claims follow from these checks. The editor and monitor use arrival times, and virtual device samples can lag a submitted state. Use one active remapper per game.

# DS4Linux 3.0.1 verification

The milestones are source commits in order. The release bundles them in one Linux build and a Windows x64 preview. Ordinary tests include shared tests on both targets. Windows tests ran in an isolated Wine environment on Linux.

| Version | Linux | Windows target | Main checks |
| --- | ---: | ---: | --- |
| 2.0.1 | 58 | — | Exclusive trigger threshold, chord release, slow pointer motion, native click masking |
| 2.1 | 58 | 53 | Windows port, executable selection and key codes |
| 2.2 | 59 | 56 | Virtual PS4 packets and motor cutoff with repeated reports |
| 2.3 | 60 | 57 | Keyboard chords, release order and long waits in recordings |
| 2.4 | 62 | 59 | Per-player game rules, virtual keys and balanced macros |
| 2.5 | 64 | 61 | Independent stick axes, trigger caps, absolute touch and gyro chords |
| 2.6 | 65 | 62 | Bounded CSV export, round trip, invalid input, existing file protection |
| 2.7 | 67 | 64 | Corrupt and truncated Bluetooth packets, recovery and DualSense reset |
| 3.0 | 69 | 65 | Keyboard modifier ordering and XML migration integration |
| 3.0.1 | 70 | 66 | Modifier-first release of each D-pad direction and adjacent diagonals |

Both targets passed Clippy with warnings denied. The wired DS4 V2 run on Linux passed 15 extra checks, including virtual layouts, SDL2, evdev, peripheral creation, local DSU, simulated reconnect, KDE callback and controller I/O. The virtual pen registered. Desktop cursor placement still depends on the compositor. System SDL2 and a second SDL2 runtime both passed Xbox and PS4 movement, button and neutral checks in the test client. The controller was idle. No commercial game was launched. The Linux build replayed 30,001 captured USB reports.

Windows passed four extra checks through Wine with the same physical pad. DSU loopback, simulated reconnect, sampling and light commands passed. Short light writes used the output-report fallback. No optical measurements were made.

The default DS4Windows XML test fixture with comments produced 38 imported values and 181 distinct skipped paths. The older release imported 26. These counts include defaults and do not measure feature parity. Test imports before enabling output.

Native Windows, ViGEmBus, HidHide, actual game feedback, foreground keyboard delivery, multiple physical controllers, Bluetooth radios, DualSense hardware, extended Linux UHID and end-to-end latency remain unverified. Device support varies by operating system. See README.md and WINDOWS.md for limits.

---

# DS4Linux 2.0.0 verification

| Milestone | Ordinary tests | Scope |
| --- | ---: | --- |
| 1.0.1 | 33 | Neutral and anti-dead zone, shifted recorder and trigger, gyro roll bias, flick duration |
| 1.1 | 35 | Lighting state transitions and bounded PadScope history |
| 1.2 | 37 | XML migration, modifier, long-press and double-tap actions |
| 1.3 | 40 | Geometry, filtering, staged triggers, touch and steering |
| 1.4 | 43 | DS3, paired frame merge, DualSense output bytes, DS4 USB mapping, DSU slot selection |
| 1.4.1 | 46 | Calibrated stick noise filtering, stale update responses and tray stop during reconnect |
| 1.4.2 | 49 | Alternate layer device discovery, XML comments, diagonal macros, exclusive pulls, conflicts and simultaneous actions |
| 1.5 | 50 | Stable profile links and additional XML fields |
| 1.6 | 53 | F-key migration, outer ring and lighting options |
| 1.7 | 54 | PadScope baselines and additional live evdev test |
| 1.8 | 55 | Gyro swipe, tap-to-drag and DualSense packet checks |
| 2.0 | 57 | Profile upgrade fixture, repeated macro motors and desktop checks |

On Ubuntu 26.10 x86-64, 15 additional checks passed on a release candidate with a wired DualShock 4 V2. The ten-second sample received 2,498 reports. The KWin script received a real focus callback. Automatic switching and restoration passed with a temporary process. Steam discovery saw 53 entries. The optional KWin helper uses [KDE scripting](https://develop.kde.org/docs/plasma/kwin/api/) and can fall back to process matching.

The DS4 light test sent a static color, switched to Off and released the worker. No optical measurement was made. The USB replay read 30,001 reports. The release build averaged 199 ns over one million synthetic default mappings on the test machine. This measures CPU processing only.

The SDL2 client moved, triggered a gate and returned to neutral in both evdev layouts. A separate compatibility run using an installed older SDL2 library also passed both layouts. Virtual PS4 required disabling SDL PS4 HIDAPI for the client. No commercial game session, Proton session or Steam Input comparison was completed.

The 1.4.1 fixture was generated by the earlier application code with synthetic mappings. Both shifted layers and macro settings loaded successfully. A separate test with a DS4Windows default XML fixture and representative export comments imported 26 values. The entire Windows format is not covered.

The readback test opened each virtual controller through its own evdev node. All 19 fields matched after a synthetic change and a return to neutral on both layouts. In older SDL2 the client checks model, revision and a complete input sequence because device path lookup is unavailable.

## Experimental paths

- Extended DS4 USB packet mapping has synthetic coverage only. This machine restricts /dev/uhid. Kernel enumeration and game feedback remain unverified. The interface follows the [Linux UHID event format](https://www.kernel.org/doc/html/latest/hid/uhid.html).
- DualSense effects, DS3, Nintendo and selected Hori, Razer and Nacon identifiers have no physical validation here. Third-party support requires compatible DS4 reports. DualSense resistance is basic and RGB depends on driver LED nodes.
- Bluetooth, suspend and resume, persistent physical reconnect, multiple physical controllers and real emulator compatibility need further testing. DSU subscription and checksums passed on the wired pad. A synthetic second-slot request passed.
- Device links select a saved profile, including its calibration. The local calibration store copies values to selected profiles on request. DS4Windows XML migration covers a subset. Check the import report.
