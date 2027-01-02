# DS4Linux 5.0.0 local verification

This build includes the 4.1.1 through 4.7 changes. The standard Linux suite passed at each milestone (88, 89, 90, 91, 92, 93, 94 and 95 tests respectively). The final Windows preview passed 86 standard tests under Wine. Both targets passed Clippy with warnings denied.

## Regression checks

- The release executable rejected all six invalid profiles from the 4.1 audit and accepted the unmodified 1.4.1 fixture. Invalid saves preserve the previous file.
- Waveform tests check two distinct 80 ms envelopes after a 40 ms delay. The Edge parser test processed 30,000 synthetic full Bluetooth frames and rejected the corresponding 30,000 corrupted frames. This measures packet handling only.
- Independent Linux evdev readback passed. The SDL test client passed against the installed and older SDL2 runtime for virtual Xbox and PS4 output. The Linux build replayed 30,001 recorded reports. A million default synthetic mappings averaged 212.9 ns per mapping in one run. That figure excludes device, rendering and game delay.

## Game checks

I used a separate game display and a temporary test executable, with two virtual Xbox controllers. It parsed previously recorded reports, supplied scripted button and axis states and ran separate mapping engines and virtual output paths. The test executable is excluded from distribution.

Blobby Volley 2 initially assigned the first virtual controller to the right player because an unrelated joystick occupied index zero. A game-only SDL exclusion for that model restored individual left and right jumps and simultaneous jumps. This prompted the joystick-order tool under Output Slots. SuperTux accepted horizontal movement and jumping on Welcome to Antarctica. These are brief input checks. No physical two-player or game-authored haptics tests were run on 5.0.

## Remaining checks

Sony controllers were unavailable during this pass. Previous 4.1 hardware results below are historical. The updated Bluetooth path, Edge hardware, adaptive trigger feel, USB audio and simultaneous physical reconnect still need hardware checks. Windows was cross-compiled and run through Wine. Native Windows driver behavior, a sustained multiplayer session, real emulator hotplug and floating overlays in fullscreen games remain unverified.

# DS4Linux 4.1.0 verification

## DualSense USB haptics

The first prototype wrote samples with no measurable vibration. Correcting the USB mode command enabled actuator output. With the controller resting on a surface, a separate test client sent a 420 ms weak-motor effect through the virtual Xbox pad at 35% waveform intensity. Vertical acceleration standard deviation in raw sensor units was 6.4 before, 353.1 during and 6.3 after. A repeat measured 6.2, 410.4 and 7.1. These readings are specific to this setup. The automated check logs them without a fixed threshold.

The hardware checks exercised left and right pulses, busy-device fallback, release and reopening. Changing profiles now rescales cached effects from the original request and invalidates stale motor handles. Waveform generation uses playback channels three and four, leaving channels one and two silent. See the [DualSense actuator notes](https://github.com/RamazanKara/Rubylight/blob/main/docs/dualsense-haptics.md) and [Linux PlayStation driver](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-playstation.c).

## Local multiplayer

Two wired devices supplied live reports to separate virtual Xbox outputs. A temporary test harness added scripted button and stick inputs before mapping. The games ran in an isolated desktop session with both physical models excluded through SDL_GAMECONTROLLER_IGNORE_DEVICES for those processes only.

- Blobby Volley 2 accepted independent left and right jumps and simultaneous jumps. Repeating with the second slot using Crisp at 28% and face-button clicks kept playback running until the slot stopped.
- SuperTuxKart accepted both players in split-screen at Cocoa Temple. Each kart accelerated separately, then both received throttle with opposite steering. This check covered the opening section of the race.

These sessions checked input routing. Manual two-person play, native game-specific haptic tracks, latency and endurance remain untested. No Bluetooth testing was performed in this pass.

## Regression tests

Linux passed 86 standard and 20 opt-in tests, plus the older SDL2 client rerun. The Windows preview passed 79 standard and four opt-in tests under Wine. Wine used the existing HID output-report fallback after short light writes. Native Windows hardware remains unverified.

# DS4Linux 4.0.2 controller verification

## Hardware findings

Both wired controllers reported full batteries and delivered 1,251 USB reports each in a five-second sample. At rest, the DualSense stick ranges were 127–128, 125–126, 128 and 128. The DS4 V2 ranges were 120–125, 120–121, 123–124 and 123–124. Both sets of triggers read zero. The centered value is about 128. Small offsets can be covered by the existing dead zone. This resting sample cannot establish full travel or diagnose wear.

## Compatibility fix

Linux exposed the DualSense light bar through one multicolor indicator. The older path required separate red, green and blue entries. The new path reads the channel order, intensity and brightness and restores the resulting color on exit. Separate RGB nodes remain supported on the DS4. Both accepted the test color and restore commands. The DualSense also completed the profile light cycle with no reported write error. No optical measurement was made.

## Two-controller checks

- The DS4 drove a virtual Xbox pad in slot one. The DualSense drove a virtual PS4 pad in slot two. Both virtual states matched their neutral output in independent evdev readback. The DualSense kept reporting after stopping slot one.
- A local DSU client received 250 packets per slot. The 500 checksums, slot identifiers and monotonic per-slot sequence checks passed.
- DualSense status bytes moved from [9, 9] to [3, 3] with both adaptive triggers enabled and returned to [9, 9]. Isolated left and right tests produced [9, 3] and [3, 9], each followed by [9, 9]. A 180 ms low-intensity rumble command completed.
- The Linux test suite passed 85 ordinary and 18 opt-in checks. System SDL2 and an older runtime exercised virtual Xbox and PS4 layouts.

These tests cover wired input, output commands and driver feedback. They do not verify subjective resistance, vibration strength, advanced audio haptics, deliberate touch gestures, physical button travel, two-player gameplay or Bluetooth behavior.
# DS4Linux 4.0.1 game and stability checks

## What changed

Linux now waits on controller and feedback descriptors with an eight-millisecond timeout for housekeeping. Reports wake the worker immediately. Unchanged output skips event construction and changed events use a fixed buffer. Local DSU streaming also waits on the socket and active devices. Switching to Native or waiting for reconnect releases absolute pen contact as well as keys and mouse buttons. PadScope clears stale output status on profile changes.

## Games

I used a separate Linux display, isolated saves and scripted input through DS4Linux. The game harness is separate from the packaged app.

- **SuperTux 0.6.3**. In Welcome to Antarctica, Xbox output moved the character, reversed direction and jumped. With the wired DS4 V2 attached and default SDL HIDAPI, 4.0.0 virtual PS4 output was missing. The game opened only the physical pad. Using the other DS4 revision for the virtual controller restored detection and jumping. In a follow-up run I added scripted stick and button changes to incoming physical reports before mapping. With both pads visible, continuous movement could still be interrupted. Filtering the physical controller in the game restored sustained walking and jumping. The filter applies to every matching controller model.
- **Neverball 1.6**. Tested menu navigation, confirmation and steering on Easy level 01 using Xbox output. The floor tilted and the ball rolled into the rail. Mouse and keyboard were used for setup and level selection. With the optional D-pad conversion, Down then confirm selected Replay. Independent evdev capture showed full-scale stick output followed by neutral on release.

## Wired performance

Three six-second runs per build in interleaved order with a stationary USB DS4 V2. Each optimized test process received 1,500 reports. Timing comes from the last 1,000 intervals per run. Numbers below are medians across runs. The comparison uses 4.0.0 and the candidate with the new Linux worker. Subsequent changes concerned profile transitions, DSU and UI. CPU time includes test startup and teardown and was recorded to 0.01 s.

| Metric | 4.0.0 | New worker |
| --- | ---: | ---: |
| Median report gap | 4.312 ms | 4.000 ms |
| 95th percentile | 4.628 ms | 4.121 ms |
| 99th percentile | 4.703 ms | 4.178 ms |
| Voluntary context switches | 5,449 | 1,516 |
| CPU time per run | 0.15 s | 0.05 s |

The controller delivered 250 reports per second in both builds. These are worker timing and CPU measurements. They do not measure button-to-screen latency or game frame rates.

## Scope

The tests used Linux game builds outside Steam. Steam Input, Proton games, multiplayer, Bluetooth, DualSense, mixed DS4 revisions and native Windows still need separate validation. The rumble path was exercised at zero motor gain to check upload, update, play, stop and erase handling. Physical vibration strength was not measured.

## Test suites

Linux passed 84 ordinary tests and 16 opt-in tests. Windows x64 passed 79 ordinary and four opt-in tests through Wine. Both targets passed Clippy with warnings denied. System SDL2 and an older SDL2 runtime passed Xbox and PS4 output checks with the connected DS4 V2. PS4 tests ran with SDL HIDAPI both enabled and disabled. Hardware tests included 12 rumble effect upload cycles and five output-mode changes in one session.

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
