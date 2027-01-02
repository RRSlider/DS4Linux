# DS4Linux 5.0.0

**Windows x64 preview** — see [Windows setup and limitations](WINDOWS.md). The rest of this guide covers Linux.

A Rust controller monitor and remapper for Linux. The primary test device is a wired DualShock 4 V2. Start in monitor mode, tune a profile against live readings, then enable output when ready.

![Interactive profile editor](Profiles.png)

## Install

Download the [latest release](https://github.com/RRSlider/DS4Linux/releases/latest). The x86-64 binaries require glibc 2.39 or later, a graphical session and OpenGL. For Debian-based distributions open the .deb in your package manager. Alternatively extract the tarball and run `./ds4linux` from its folder. Older systems can try building from source. Check downloaded files with `sha256sum -c SHA256SUMS --ignore-missing` alongside the checksum file.

Run as your desktop user. Device permissions depend on the distribution. The packages do not change permissions, start a service or enable login launch. Monitoring needs controller hidraw read access. Virtual devices require writable /dev/uinput and access to the gamepad event device. Check the Log if Start fails.

## Using 5.0

Back up settings before saving with this version. Older versions ignore new fields. Check imported timing values if a file is rejected. Monitor only is the simplest option when using Steam Input.

- **Profiles → Controls** offers up to eight named layers. Hold a modifier or toggle it on press. The last active override wins. Tap and hold gives a button two separate bindings. A short press fires for 70 ms on release. Avoid sharing triggers with macros. Use Trigger response to compare the selected curve with raw and mapped values.
- **Quick menu** offers an eight-way right-stick wheel or a touch grid. Center the stick before releasing the modifier to cancel. In the grid, move to the center or use two fingers to cancel. The grid replaces mapped touch gestures. Disable absolute touch before using it. Selection sends a 90 ms press. An optional floating window follows the primary controller preview. Use windowed games and check focus before relying on overlays. Compositors can restrict floating windows.
- **Gyro & touchpad** has a turn-distance calculator. Use a known 90° flick or a physical quarter turn with gyro mouse. Enter the resulting angle and apply the appropriate adjustment. Confirm in the game.
- **Output Slots** keeps secondary selections by ID when available, with name fallback. Fixed secondary slots can apply profile edits directly. Automatic secondary slots show pending changes and require a restart. Stop DSU before reordering. On Linux, check joystick order after starting the virtual pads. The optional SDL launch argument hides all instances of selected models for that game. It does not edit Steam or system settings.
- **PadScope** supports independent recordings for active secondary slots while this page stays open. Expand a player and tick Record. A 2,048-report transfer queue drops the oldest samples if the UI falls behind. The counter measures queue overflow only. Long history retains up to 30,000 samples. The chart skips points on long traces. CSV retains all buffered samples.
- **DualSense** has per-channel waveform frequency, attack and release controls under Light bar & rumble on Linux. The 100 ms preview is synthesized. Audio underruns and hardware errors appear in PadScope. Resistance presets adjust strength and onset. Full input reports can map mute and the Edge function and paddle buttons separately. The extra report bits follow [SDL’s PS5 input handler](https://github.com/libsdl-org/SDL/blob/main/src/joystick/hidapi/SDL_hidapi_ps5.c). Physical Edge testing is outstanding.
- **Import / export** adds Share layout and Inspect file. Inspection accepts a version 1 layout, profile JSON or DS4Windows XML up to 4 MB. Review the reported differences before appending drafts. Drafts start in Native mode with device links, calibration, rules, rumble strength and automatic lighting removed. They retain key bindings, mouse actions and macros. Use Share tuning when sharing shaping alone. Only use trusted imports.
- **Settings** can enable L1 and R1 page navigation and D-pad left and right for profile tabs when the app is focused and output is stopped.

## DualSense waveform haptics in 4.1.0

On Linux, connect a standard DualSense by USB. Open **Profiles → Light bar & rumble → DualSense • USB waveform haptics**. Start around 25% intensity. Balanced gives a steady vibration, Crisp emphasizes the start of a hit and Rolling varies its strength. Enable the optional face-button click for a short tap even in games without rumble.

Assign the profile to the DualSense and start Xbox or PS4 output. Check PadScope and use Pulse. For player two, check **Output Slots** for USB haptics and use the slot test. Game rumble and macro pulses drive separate left and right waveforms. Each waveform lasts at most five seconds. This is a conversion of standard rumble, without game-specific DualSense audio effects.

The experimental feature defaults to zero (ordinary rumble). While active it reserves the controller's ALSA playback device, so avoid using the controller as a headset output. Stop the slot to release it. If it is busy, DS4Linux reports the problem and falls back to rumble. Free the device and restart the slot to retry. No default sound settings change. Monitor Only leaves the device alone. Bluetooth, Edge and Windows do not use waveform output.

## DualSense on Linux in 4.0.2

Light bar control now supports Linux multicolor indicators as well as individual RGB channels. Wired DS4 and DualSense tests cover independent outputs and simultaneous DSU streaming. See Results.md for the hardware checks.

## Game compatibility in 4.0.1

- If an older game ignores the D-pad, enable **Profiles → Controls → Use D-pad as left stick**. Directions temporarily override stick output. Releasing all directions restores normal stick control.
- On Linux with a DS4 V2 attached, virtual PS4 output uses the V1 product ID to avoid SDL hiding a second pad with the same ID. Games may ask you to select the new device.
- If movement cuts out, open **Profiles → Controls → SDL games** and copy the per-game Steam launch option. It filters the physical model, including other controllers of that model. Use it only with a separate virtual output. Remove it before switching to native controls. No Steam configuration is changed automatically.

## What changed in 4.0

- **Steam Input**. On Controllers, select **Monitor only** to stop all DS4Linux outputs and block new mappings, DSU, manual effects and idle Bluetooth disconnect. This preference persists across launches and survives backup imports. PadScope stays available. Check Steam looks for the process when clicked. It cannot tell which games have Steam Input enabled. Choose one mapper per game.
- **Share tuning**. In Profiles → Import / export, use Share tuning to write a new JSON file. Use Import tuning only to copy stick and trigger shaping into a Native draft. It resets bindings, macros, effects, calibration, names and game rules. Select a mapped output before using those settings in a game. Full imports can include keyboard and mouse actions.
- **Guided calibration**. Under Controls, start a fresh capture, put the controller down and inspect the resting offsets before applying them. Save all to keep the draft. Basic reports support stick centers only. For device-specific values use Controllers → Calibration.
- **PadScope**. Load a CSV to overlay raw and predicted values against elapsed time from the first sample. Choose By sample order for different capture rates. Arrival times can be batched. Local preview, virtual device readback and what a game consumes are distinct measurements.
- **Auto Profiles**. Use a rule such as `title:practice` to match a case-insensitive substring of the active window title. Titles require a recognized focused window on Windows, X11 or the optional KWin helper. Titles may contain sensitive text and are processed locally. The first matching rule wins. The primary controller can switch temporarily to a uniquely named profile for 1–600 seconds. A new automatic or manual switch cancels the return timer.
- **Output Slots**. Choose DS4Windows motion axes before starting DSU if the client expects those signs. The original orientation remains the default. Idle secondary slots can be swapped for this session. Start controllers in the desired order. Games can assign their own player numbers.
- **Backups**. Settings → Portable backup and restore writes all profiles and preferences to a new file up to 32 MB. Optional device data includes controller identifiers. Backups may contain game paths and macros. Restore only trusted files. With all outputs stopped and edits saved, inspect the file and confirm replacement. A recovery copy named profiles.before-*.json is written beside the profiles file. Omitted device links and calibration stay local. OS startup, drivers and saved traces are separate.
- **Input fixes**. Adjusted touch inertia and Hip trigger timing, added swipe continuation and conflict hints, and synchronized gyro status with the worker. Low-battery effects can follow the current light color. The XML importer skips macro transitions it cannot reproduce faithfully.

## Features introduced in 3.0

Start with output stopped. The Linux and Windows builds share the editor and the JSON format. Before starting on another OS, check the output mode, game rules, device links and all keyboard or mouse mappings. The PlayStation preset uses Linux evdev or Windows basic virtual PS4. Native bypasses mapping. The Desktop preset is a driver-free starting point on Windows.

- **PadScope** can save the latest 1,000 samples (30,000 in Long history) to a new CSV and overlay a saved raw trace. Use an absolute path under Compare sessions. Clear samples preserves the reference. Reset all removes it. Monitor timestamps can be batched. P95 and P99 describe worker report intervals, not end-to-end input lag.
- **Controls** offers independent axial X/Y dead and anti-dead zones, separate trigger curves and an analog output cap. The full-pull action still uses the configured input maximum. Extended USB requires explicit opt-in to send physical touch clicks. This avoids sending two actions when the click is mapped elsewhere.
- **Motion** adds a second gyro activation button with either/both logic. Absolute touch positions the pointer across the virtual desktop on Windows. On Linux it creates an absolute pen device and depends on compositor support.
- **Auto Profiles** accepts a player number per rule. Use 0 for all or 1–4 for individual slots. The same executable can select different profiles on different players. Enable Follow game rules on additional slots and restart them after edits. A fallback remains active outside matched games.
- **Macros** can stop all outputs or select the previous or fallback profile from the primary slot. Focused keyboard recording is opt-in. Use the mouse to finish before leaving the window. Check recorded keys and timings before starting.
- **Migration** accepts common virtual keys, balanced simple key macros with supported delays, trigger limits and selected gyro and touch settings. Review every import. Complex macros, shifted controls and program launches are not translated. To inspect a profile without starting output, run `./ds4linux --check-profile FILE` with a JSON bank or DS4Windows XML file.

## Upgrading from 1.x or 2.x

Before saving new settings, back up profiles.json and interface.json in the padscope folder under XDG_CONFIG_HOME (normally ~/.config). Restore both before downgrading. Version 2 migrates legacy shift inheritance automatically. Review any trigger conflict before starting. Use **Allow normal and timed actions to fire together** only if you intend to run both.

## First session

Where a system tray is available, choose **Stop all outputs** from the DS4Linux menu to stop virtual controllers, motion streaming and effects, and cancel pending reconnects.

1. Connect a controller. **Controllers** shows the primary pad, transport, battery, driver readings and input history. Choose a fallback profile here. Monitoring alone sends no game controls.
2. Open **Profiles → Controls**. Select a button in the diagram to remap it. The table below includes the same mappings. Stick clicks are the two moving stick circles. Local preview displays predicted virtual axes and held keys. Very short actions may pass between redraws.
3. Create, duplicate or rename profiles. **Save all** writes the entire profile bank and fallback selection. **Revert all** discards unsaved edits. Closing with unsaved edits offers save, discard or cancel. Deletion requires confirmation. Duplicates start without automatic game rules.
4. **Import / export** accepts a full file path, for example /tmp/my-game.json. Export saves the current profile to a new file. Import accepts a single DS4Linux profile bank up to 4 MB and clears game rules. Review imported bindings before starting. DS4Windows XML import accepts files up to 1 MB and supports common pad mappings, RGB, rumble, output mode and basic stick zones, rotation, fuzz, trigger maximums and selected battery lighting options. The report lists imported values and skipped paths. Imports that set DS4Win lighting or battery mode enable automatic lighting when started. Program launches are ignored. Review mappings before enabling output.
5. Click **Start** for primary virtual output. Use **Stop** before editing. The application creates an Xbox 360 compatible Linux controller. Select it in the game. If another system such as Steam Input is also remapping your pad, choose one input path. Exclusive mode grabs the physical gamepad event node only. Raw HID, native touchpad and other desktop interfaces may still see input.

![Controller readings](Controllers.png)

## Lighting and PadScope

Under **Profiles → Light bar & rumble**, Driver leaves the controller alone. Choose Battery for low, half and full colors. Try the preview slider without changing hardware. Select charging effects, warning threshold, brightness and idle dimming. Set rainbow saturation, scale brightness with charge or speed up low-battery flashes. Power effects can take priority over game and macro colors. Select Player for editable per-slot colors or Reactive for stick, button and trigger feedback. The Game color option requires Extended USB HID. Start applies automation and Stop attempts to restore the original driver color. A manually applied color lasts until Restore, Start, disconnection or exit.

![Battery and charging preview](Lighting.png)

**PadScope** compares raw samples and profile predictions. Clear and rotate a stick around its edge to fill 32 directions. With output active, the input worker reports its observed timing and last sent axes. For Xbox and evdev PS4 outputs, a separate device handle samples the kernel state at about 10 Hz and compares it with the matching sent state in device units. Game processing and end-to-end latency remain outside this measurement. Set baseline stores peak raw offset in memory. Clear samples preserves that reference. Reset all removes it.

![PadScope](PadScope.png)

## Profile setup

Use **Create from preset** for a starting layout. Give it a unique name and save. Link to pad stores a local reference to a new stable profile identifier. Save all after linking. Relink older name-based links once before renaming. The Calibration menu on Controllers stores resting centers and gyro bias per pad. Apply these values to each desired profile and save. Device links are stored in interface preferences outside the profile backup. Earlier profiles load with the new features off. Back up before downgrading because earlier versions ignore new settings.

Under **Advanced sticks and two-stage triggers**, set independent axial or radial shaping, vertical scaling, rotation, noise filtering and Bézier control points. Hair mode fires from movement. Hip delays the first stage. Exclusive replaces the first action on full pull when an extra action is set. Button debounce is off by default. Outer ring assigns a control to movement past a configurable radius. Function keys F1–F12 are available in the mapping lists.

Macro triggers include directions, modifiers, double taps and holds. The default 300 ms and 450 ms windows are editable. Each step can pulse the heavy and light motors. The motor limit caps individual evdev rumble uploads and macro effects. Extended USB and Windows Xbox game feedback respect the motor cutoff. Add LED steps with automatic lighting enabled. Battery status, next profile and rumble shortcuts target the primary slot. Gyro toggle lasts until a profile change. Touchpad pointer mode supports two-finger scrolling and optional inertia. Touch to stick uses one contact for right-stick position. The mouse response menu adds rotation, sensitivity, inversion, jitter control and a tap followed by a second touch for dragging. Gyro swipes fire once until the motion falls below the rearm threshold. Flick Stick entry and release thresholds are independent.

## Output options

Xbox 360 is the default. The evdev PlayStation layout uses Linux evdev without a raw HID interface. If SDL cannot see it, set `SDL_JOYSTICK_HIDAPI_PS4=0` for that game (Steam launch option `SDL_JOYSTICK_HIDAPI_PS4=0 %command%`). Native mode leaves the physical pad available and skips mapping. Keyboard and mouse mode skips virtual gamepad creation.

**Hardware and reconnect** offers a 30-second or until-Stop virtual slot hold for Xbox or evdev output on a single controller. It releases inputs while waiting for the same device. Joy-Con joining requires exactly one opposite controller. Pair both in Linux first. DSU uses the selected slot order on startup and retries the same identities. Restart DSU after adding or replacing a pad.

**Extended USB HID** is experimental and requires access to /dev/uhid and a wired DS4. It uses the connected controller descriptor, maps controls and retains touch and sensor bytes. No permissions are changed by the app. Prefer Xbox or evdev if unavailable. Do not run the GUI as root.

Under Output Slots, DSU streams the primary controller, or optionally up to four connected controllers, to local emulator clients via UDP 127.0.0.1 (default port 26760). Enable only when wanted. Other local applications can subscribe while active. The server uses a synthetic address and expires inactive subscribers after five seconds.

## Motion, sticks and actions

Stick tuning includes anti-dead zones, custom response points, travel limits and snapback filtering. Two held shift layers can change mappings. The second takes precedence. Triggers offer independent ranges, curves and full-pull actions. Advanced motion includes smoothing, steering, Flick Stick and touch regions. Match counts per turn to the game. Test changes in preview before enabling output.


- **Center test** measures the maximum raw offset in a ten-second window after a two-second delay. Release each stick from several angles and compare. Raw percentages measure Euclidean distance from (127.5,127.5) divided by 127.5. They can exceed 100% at the corners.
- **Set resting centers** uses 180 stable readings near the midpoint. Keep the pad still and the sticks released. Center correction, radial dead zones, stick swap and independent X/Y inversion apply to virtual output. At curve 0 response is linear. Positive values slow fine motion and negative values accelerate it. Reset centers restores hardware coordinates. No firmware changes.
- **Gyro & touchpad** offers a stationary gyro sample, adjustable noise threshold, sensitivity and an activation button. Full motion reports are required. Mouse source choices include the right stick, gyro and touchpad. Turn on gyro aim when choosing gyro mouse. Right-stick mouse consumes the virtual right stick. Native touchpad movement may coexist with mapped gestures. Taps and directional swipes send a 90 ms press.
- **Controls** can send Xbox inputs, keyboard letters, digits, arrows, modifiers and common controls, or five mouse buttons. Inputs go to the active desktop application. Stop output before switching to sensitive applications. Off disables a source. Trigger thresholds are adjustable. Assignment of multiple sources to one output is combined.
- **Macros** supports controller buttons and focused keyboard input, including chords and D-pad directions using the current mapping. Finish recording and review the automatically chosen trigger. Keyboard recording only reads supported keys while the recorder has focus. Choose Once, Hold to repeat while down, Toggle to repeat until pressed again, or trigger on release. Use Off for pauses. Maximum 16 sequences per profile and 128 steps at 20–60,000 ms each. Distinct triggers are required. Stop releases held output. Macros run only with output active. Follow the game's rules.
- **Light bar & rumble** can send an RGB command to a DualShock 4 and test both motors separately. Manual RGB is available when stopped. Opt into profile lighting for automatic changes. Restoration on exit is best effort. Rumble intensity scales new Linux FF_RUMBLE uploads. DualSense RGB and basic trigger resistance are experimental. USB waveform haptics require a standard wired DualSense. Edge extra buttons require full reports and are experimental.

## Games and controllers

Enter exact executable or Linux process names separated by commas under **Auto Profiles**. Duplicate names for the same player block saving and starting. Move up changes priority. A worker checks the current user's running process names once a second while primary output is enabled. Among multiple matches it prefers an identifiable focused X11 window, then list order. Require focus limits an individual rule to confirmed foreground matches. Choose a neutral fallback profile because fallback remains active even without a match. The optional KDE helper tries KWin focus over session D-Bus and falls back to process matching if unavailable. Steam IDs are best effort. Add an executable rule if a launch lacks Steam metadata. Process matching reads selected local process information including paths and arguments for supported launchers. Minimized games can match. Proton may expose shortened names. Avoid matching generic launchers. A switch releases pending mapped inputs, cancels macros and retains the virtual gamepad when the output type stays the same.

**Output Slots** offers up to four controllers. The primary pad gets live monitoring, automatic profiles and same-identity resume. Stop while waiting cancels resume. Starting a second DS4Linux output worker for the same device is blocked. Slots 2–4 have separate Start/Stop and use a snapshot of the chosen profile. Enable Follow game rules before starting an additional slot to use automatic switching with that slot’s chosen fallback and a snapshot of the profile bank. They try to resume on same-identity reconnect. Restart to load changes. Stop all also shuts down DSU. Exiting the application releases every slot.

Sony DualShock 4 V1/V2 and standard DualSense/Edge reports are recognized. Pair via the desktop Bluetooth settings. For initial DS4 pairing, disconnect USB and hold Share and PS until the light flashes quickly. Minimal Bluetooth packets only carry basic controls. Linux permissions must grant access to the controller's hidraw, gamepad event device and /dev/uinput for output. Optional idle disconnect uses bluetoothctl. It is disabled by default. Pairing and permissions stay under desktop control.

## Desktop

Settings offers a manual GitHub release check through curl. Updates are installed manually. Back up all profiles writes profiles.backup.json, replacing the previous backup. Preview backup loads it for review. Save all commits the restoration. Revert all cancels. Settings stores theme, preview, controller readings and diagram preferences in interface.json beside the profile bank. The tray provides Show, Stop all outputs, Next active profile and Quit. Cycling changes primary output until the next automatic switch. Start minimized requires a tray. Alt+1 through Alt+7 navigate pages. Ctrl+Shift+Esc stops all outputs while the app has focus. Settings → Compatibility and diagnostics checks permissions and can copy a summary without profile names or device identifiers. Login launch is opt-in and creates a user autostart file. It starts the monitor without output. Log holds 200 recent events in memory. Export visible log saves the filtered list beside profiles.

## Build and test

Use stable Rust with a system linker, desktop libraries, OpenGL, pkg-config and ALSA development headers (libasound2-dev on Ubuntu). The Linux binary needs libasound.so.2.

```sh
cargo test --locked
cargo build --release --locked
./target/release/ds4linux
```

The optional suite also expects SDL2 development headers, a C compiler, Steam manifests, KDE with qdbus6, curl and network access for the release check. Connect a wired DS4 V2 and a standard USB DualSense. Close games, free the DualSense audio output and stop virtual outputs first. These additional tests create virtual devices, briefly grab the gamepad, change RGB, pulse the motors and transmit virtual trigger values.

```sh
cargo test --locked -- --ignored --test-threads=1 --nocapture
./target/release/ds4linux --benchmark
```

Independent GPL-3.0-only software. References include [DS4Windows](https://github.com/schmaldeo/DS4Windows) and the [Linux hid-playstation driver](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-playstation.c). See Results.md for test limits.
