# DS4Linux 5.0.0 preview for Windows x64

USB waveform haptics are currently Linux-only. Windows ignores those profile settings.

Portable, unsigned preview. Extract the whole ZIP and open DS4Linux.exe as a normal user. Use a graphics driver with OpenGL support. No service, installer or driver is bundled. The executable runs on Windows directly. Wine was used for development testing only.

## 5.0 preview

Named layers, tap and hold, quick menus, layout inspection and longer PadScope histories share the Linux editor. Floating menus depend on window focus and compositor behavior. Test with a windowed game first. Full DualSense reports include experimental mute and Edge button mappings. The Linux joystick scan and USB audio editor are unavailable here.

## First session

1. Connect a Sony DualShock 4 by USB using a data cable. Close other remappers while testing. If a device filter hides the pad, allow DS4Linux to see it. Open Controllers and move the sticks. You can also edit profiles without a pad.
2. In PadScope, compare raw input with the predicted output. Monitoring starts without remapping. On a fresh setup the Desktop profile is selected.
3. Click Start. Try moving the pointer with the right stick. Cross clicks, Circle right-clicks and the D-pad sends arrow keys. Test in an empty document. Mapped input goes to the foreground application. Stop before switching to passwords or private windows. Windows can block input to applications running with higher privileges.
4. Click Stop to end the primary mapping. Hold Ctrl+Shift+F12 until output stops. Keep the window visible when testing. Close the application to end the session.
5. Save all after editing profiles. Back up %APPDATA%\DS4Linux\profiles.json and interface.json before importing or downgrading. XML migration is partial. Review skipped fields and recreate missing bindings. For Auto Profiles use executable names such as game.exe, require focus when appropriate and choose a safe fallback.

## Games

For games with built-in PlayStation support, choose Native to let the game read the physical pad directly. This bypasses remapping. Keyboard / mouse output can use mappings, macros, gyro and touch without a virtual driver.

For Xbox 360 or virtual PlayStation 4 emulation open Settings → Check virtual driver. This mode requires an existing compatible ViGEmBus installation. The upstream driver is archived. DS4Linux does not install it. If unavailable, use one of the above modes. There is no physical device hiding. If a game responds twice, stop output and use one input path. Xbox game rumble forwarding is experimental. Basic PS4 sends buttons, sticks and triggers. Extended PS4 adds motion and two contact positions from full reports, using synthesized timing, contact IDs and power status. Physical touch click is optional. Neither PS4 mode forwards game feedback. Xbox readback samples the driver-reported XInput slot at about 10 Hz. Guide is excluded. Timing differences can produce temporary mismatches. Use DSU for compatible motion clients. If you already use HidHide, allow the exact DS4Linux.exe path before hiding the physical pad. Keep the virtual controller visible. No filter settings are changed automatically.

## What changed in 4.0

- **Steam Input**. On Controllers, select **Monitor only** to stop all DS4Linux outputs and block new mappings, DSU, manual effects and idle Bluetooth disconnect. This preference persists across launches and survives backup imports. PadScope stays available. Check Steam looks for the process when clicked. It cannot tell which games have Steam Input enabled. Choose one mapper per game.
- **Share tuning**. In Profiles → Import / export, use Share tuning to write a new JSON file. Use Import tuning only to copy stick and trigger shaping into a Native draft. It resets bindings, macros, effects, calibration, names and game rules. Select a mapped output before using those settings in a game. Full imports can include keyboard and mouse actions.
- **Guided calibration**. Under Controls, start a fresh capture, put the controller down and inspect the resting offsets before applying them. Save all to keep the draft. Basic reports support stick centers only. For device-specific values use Controllers → Calibration.
- **PadScope**. Load a CSV to overlay raw and predicted values against elapsed time from the first sample. Choose By sample order for different capture rates. Arrival times can be batched. Local preview, virtual device readback and what a game consumes are distinct measurements.
- **Auto Profiles**. Use a rule such as `title:practice` to match a case-insensitive substring of the active window title. Titles require a recognized focused window on Windows, X11 or the optional KWin helper. Titles may contain sensitive text and are processed locally. The first matching rule wins. The primary controller can switch temporarily to a uniquely named profile for 1–600 seconds. A new automatic or manual switch cancels the return timer.
- **Output Slots**. Choose DS4Windows motion axes before starting DSU if the client expects those signs. The original orientation remains the default. Idle secondary slots can be swapped for this session. Start controllers in the desired order. Games can assign their own player numbers.
- **Backups**. Settings → Portable backup and restore writes all profiles and preferences to a new file up to 32 MB. Optional device data includes controller identifiers. Backups may contain game paths and macros. Restore only trusted files. With all outputs stopped and edits saved, inspect the file and confirm replacement. A recovery copy named profiles.before-*.json is written beside the profiles file. Omitted device links and calibration stay local. OS startup, drivers and saved traces are separate.
- **Input fixes**. Adjusted touch inertia and Hip trigger timing, added swipe continuation and conflict hints, and synchronized gyro status with the worker. Low-battery effects can follow the current light color. The XML importer skips macro transitions it cannot reproduce faithfully.

## Shared profile features

Auto Profiles player 0 applies to everyone. Choose players 1–4 to give the same game different controls by slot. The keyboard recorder is opt-in and cancels on focus loss. Inspect imported key bindings, macros and skipped XML fields before use. PadScope can save a new CSV and overlay a saved raw trace. Absolute touch maps one finger across the Windows virtual desktop. Profile files are local to your Windows user.

## Scope and testing

Wired DS4 V2 input, local DSU, simulated reconnect and light commands were exercised through Wine. Native Windows, game compatibility, Xbox emulation, keyboard and pointer delivery to other apps, Bluetooth, DualSense and simultaneous pads need physical Windows testing. For experimental Bluetooth, pair through Windows first using Share + PS on the DS4. Basic reports may omit sensors. No Windows tray, login startup, Linux kernel readback, Joy-Con pairing, Steam ID matching or advanced haptics. Light reset requests off. Basic DualSense resistance and trigger reset are experimental. Test only on supported hardware.

## Build from the source ZIP

With stable Rust for Windows x64 and its C++ build tools, run cargo build --release --locked from the directory containing Cargo.toml. The executable is target\release\ds4linux.exe. Run cargo test --release --locked for the ordinary suite. Hardware tests are opt-in. The --check-ui argument exercises the seven pages and exits. For cross-compilation on Linux use the x86_64-pc-windows-gnu Rust target and MinGW-w64 with cargo build --release --locked --target x86_64-pc-windows-gnu.

GPL-3.0-only. See LICENSE and the matching source ZIP.

The Windows build uses a modified MIT-licensed [vigem-client 0.1.4](https://github.com/CasualX/vigem-client) in vendor/vigem-client. It adds a packed extended submission matching [BusShared.h](https://github.com/nefarius/ViGEmClient/blob/master/include/ViGEm/km/BusShared.h#L398-L435) and the [ViGEm client submission](https://github.com/nefarius/ViGEmClient/blob/master/src/ViGEmClient.cpp#L1030-L1055). Native driver testing is outstanding.
