# DS4Linux 1.0

A Rust controller monitor and remapper for Linux. The primary test device is a wired DualShock 4 V2. Start in monitor mode, tune a profile against live readings, then enable output when ready.

![Interactive profile editor](Profiles.png)

## Install

Download the [latest release](https://github.com/RRSlider/DS4Linux/releases/latest). The x86-64 binaries require glibc 2.39 or later, a graphical session and OpenGL. For Debian-based distributions open the .deb in your package manager. Alternatively extract the tarball and run `./ds4linux` from its folder. Older systems can try building from source. Check downloaded files with `sha256sum -c SHA256SUMS --ignore-missing` alongside the checksum file.

Run as your desktop user. Device permissions depend on the distribution. The packages do not change permissions, start a service or enable login launch. Monitoring needs controller hidraw read access. Virtual devices require writable /dev/uinput and access to the gamepad event device. Check the Log if Start fails.

## First session

1. Connect a controller. **Controllers** shows the primary pad, transport, battery, driver readings and input history. Choose a fallback profile here. Monitoring alone sends no game controls.
2. Open **Profiles → Controls**. Select a button in the diagram to remap it. The table below includes the same mappings. Stick clicks are the two moving stick circles. Local preview displays predicted virtual axes and held keys. Very short actions may pass between redraws.
3. Create, duplicate or rename profiles. **Save all** writes the entire profile bank and fallback selection. **Revert all** discards unsaved edits. Closing with unsaved edits offers save, discard or cancel. Deletion requires confirmation. Duplicates start without automatic game rules.
4. **Import / export** accepts a full file path, for example /tmp/my-game.json. Export saves the current profile to a new file. Import accepts a single DS4Linux profile bank under 1 MB and clears game rules. Review imported bindings before starting. DS4Windows XML is unsupported.
5. Click **Start** for primary virtual output. Use **Stop** before editing. The application creates an Xbox 360 compatible Linux controller. Select it in the game. If another system such as Steam Input is also remapping your pad, choose one input path. Exclusive mode grabs the physical gamepad event node only. Raw HID, native touchpad and other desktop interfaces may still see input.

![Controller readings](Controllers.png)

## Output options

Xbox 360 is the default. The virtual PlayStation layout uses Linux evdev without a raw HID interface. If SDL cannot see it, set `SDL_JOYSTICK_HIDAPI_PS4=0` for that game (Steam launch option `SDL_JOYSTICK_HIDAPI_PS4=0 %command%`). Native mode leaves the physical pad available and skips mapping. Keyboard and mouse mode skips virtual gamepad creation.

DSU streams the primary controller to local emulator clients via UDP 127.0.0.1 port 26760. Enable only when wanted. Other local applications can subscribe while active. The server uses a synthetic address and expires inactive subscribers after five seconds.

## Motion, sticks and actions

Stick tuning includes anti-dead zones, custom response points, travel limits and snapback filtering. A held shift button can change mappings. Triggers offer independent ranges, curves and full-pull actions. Advanced motion includes smoothing, steering, Flick Stick and touch regions. Match counts per turn to the game. Test changes in preview before enabling output.


- **Center test** measures the maximum raw offset in a ten-second window after a two-second delay. Release each stick from several angles and compare. Raw percentages measure Euclidean distance from (127.5,127.5) divided by 127.5. They can exceed 100% at the corners.
- **Set resting centers** uses 180 stable readings near the midpoint. Keep the pad still and the sticks released. Center correction, radial dead zones, stick swap and independent X/Y inversion apply to virtual output. At curve 0 response is linear. Positive values slow fine motion and negative values accelerate it. Reset centers restores hardware coordinates. No firmware changes.
- **Gyro & touchpad** offers a stationary gyro sample, adjustable noise threshold, sensitivity and an activation button. Full motion reports are required. Mouse source choices include the right stick, gyro and touchpad. Turn on gyro aim when choosing gyro mouse. Right-stick mouse consumes the virtual right stick. Native touchpad movement may coexist with mapped gestures. Taps and directional swipes send a 90 ms press.
- **Controls** can send Xbox inputs, keyboard letters, digits, arrows, modifiers and common controls, or five mouse buttons. Inputs go to the active desktop application. Stop output before switching to sensitive applications. Off disables a source. Trigger thresholds are adjustable. Assignment of multiple sources to one output is combined.
- **Macros** records controller buttons only, including chords and D-pad directions using the current mapping. Finish recording and review the automatically chosen trigger. No system keyboard input is read. Choose Once, Hold to repeat while down, Toggle to repeat until pressed again, or trigger on release. Use Off for pauses. Maximum 16 sequences per profile and 32 steps at 20–3000 ms each. Distinct triggers are required. Stop releases held output. Macros run only with output active. Follow the game's rules.
- **Light bar & rumble** can send an RGB command to a DualShock 4 and test both motors separately. RGB is manually applied per session. Restoration on exit is best effort. Rumble intensity scales new Linux FF_RUMBLE uploads. DualSense support excludes adaptive trigger effects, advanced haptics, light bar and extra buttons.

## Games and controllers

Enter exact executable or Linux process names separated by commas under **Auto Profiles**. Duplicate names block saving and starting. Move up changes priority. A worker checks the current user's running process names once a second while primary output is enabled. Among multiple matches it prefers an identifiable focused X11 window, then list order. The optional KDE helper tries KWin focus over session D-Bus and falls back to process matching if unavailable. Steam IDs are best effort. Add an executable rule if a launch lacks Steam metadata. Process matching reads selected local process information including paths and arguments for supported launchers. Minimized games can match. Proton may expose shortened names. Avoid matching generic launchers. A switch releases pending mapped inputs, cancels macros and retains the virtual gamepad when the output type stays the same.

**Output Slots** offers up to four controllers. The primary pad gets live monitoring, automatic profiles and same-identity resume. Stop while waiting cancels resume. Starting a second DS4Linux output worker for the same device is blocked. Slots 2–4 have separate Start/Stop and use a snapshot of the chosen profile. They try to resume on same-identity reconnect. Restart to load changes. Stop all also shuts down DSU. Exiting the application releases every slot.

Sony DualShock 4 V1/V2 and standard DualSense/Edge reports are recognized. Pair via the desktop Bluetooth settings. For initial DS4 pairing, disconnect USB and hold Share and PS until the light flashes quickly. Minimal Bluetooth packets only carry basic controls. Linux permissions must grant access to the controller's hidraw, gamepad event device and /dev/uinput for output. No pairing, permission or system service changes are made.

## Desktop

Settings offers a manual GitHub release check through curl. Updates are installed manually. Back up all profiles writes profiles.backup.json, replacing the previous backup. Preview backup loads it for review. Save all commits the restoration. Revert all cancels. Settings stores theme, preview, controller readings and diagram preferences in interface.json beside the profile bank. The status notifier provides Show and Quit actions on compatible desktops. Login launch is opt-in and creates a user autostart file. It starts the monitor without output. Log holds 200 recent events in memory. Export visible log saves the filtered list beside profiles.

## Build and test

Use stable Rust with a system linker, desktop libraries and OpenGL.

```sh
cargo test --locked
cargo build --release --locked
./target/release/ds4linux
```

The optional suite also expects SDL2 development headers, a C compiler, Steam manifests, KDE with qdbus6, curl and network access for the release check. With a single wired DS4 V2, close games and stop output first. These additional tests create virtual devices, briefly grab the gamepad, change RGB, pulse the motors and transmit virtual trigger values.

```sh
cargo test --locked -- --ignored --test-threads=1 --nocapture
./target/release/ds4linux --benchmark
```

Independent GPL-3.0-only software. References include [DS4Windows](https://github.com/schmaldeo/DS4Windows) and the [Linux hid-playstation driver](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-playstation.c). See Results.md for test limits.
