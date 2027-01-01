# DS4Linux 3.0.0 preview for Windows x64

Portable, unsigned preview. Extract the whole ZIP and open DS4Linux.exe as a normal user. Use a graphics driver with OpenGL support. No service, installer or driver is bundled. The executable runs on Windows directly. Wine was used for development testing only.

## First session

1. Connect a Sony DualShock 4 by USB using a data cable. Close other remappers while testing. If a device filter hides the pad, allow DS4Linux to see it. Open Controllers and move the sticks. You can also edit profiles without a pad.
2. In PadScope, compare raw input with the predicted output. Monitoring starts without remapping. On a fresh setup the Desktop profile is selected.
3. Click Start. Try moving the pointer with the right stick. Cross clicks, Circle right-clicks and the D-pad sends arrow keys. Test in an empty document. Mapped input goes to the foreground application. Stop before switching to passwords or private windows. Windows can block input to applications running with higher privileges.
4. Click Stop to end the primary mapping. Hold Ctrl+Shift+F12 until output stops. Keep the window visible when testing. Close the application to end the session.
5. Save all after editing profiles. Back up %APPDATA%\DS4Linux\profiles.json and interface.json before importing or downgrading. XML migration is partial. Review skipped fields and recreate missing bindings. For Auto Profiles use executable names such as game.exe, require focus when appropriate and choose a safe fallback.

## Games

For games with built-in PlayStation support, choose Native to let the game read the physical pad directly. This bypasses remapping. Keyboard / mouse output can use mappings, macros, gyro and touch without a virtual driver.

For Xbox 360 or basic virtual PlayStation 4 emulation open Settings → Check virtual driver. This mode requires an existing compatible ViGEmBus installation. The upstream driver is archived. DS4Linux does not install it. If unavailable, use one of the above modes. There is no physical device hiding. If a game responds twice, stop output and use one input path. Xbox game rumble forwarding is experimental. The virtual PS4 sends basic controls without touch coordinates, motion or game feedback. Use DSU for compatible motion clients. If you already use HidHide, allow the exact DS4Linux.exe path before hiding the physical pad. Keep the virtual controller visible. No filter settings are changed automatically.

## Shared profile features

Auto Profiles player 0 applies to everyone. Choose players 1–4 to give the same game different controls by slot. The keyboard recorder is opt-in and cancels on focus loss. Inspect imported key bindings, macros and skipped XML fields before use. PadScope can save a new CSV and overlay a saved raw trace. Absolute touch maps one finger across the Windows virtual desktop. Profile files are local to your Windows user.

## Scope and testing

Wired DS4 V2 input, local DSU, simulated reconnect and light commands were exercised through Wine. Native Windows, game compatibility, Xbox emulation, keyboard and pointer delivery to other apps, Bluetooth, DualSense and simultaneous pads need physical Windows testing. For experimental Bluetooth, pair through Windows first using Share + PS on the DS4. Basic reports may omit sensors. No Windows tray, login startup, Linux kernel readback, Joy-Con pairing, Steam ID matching or advanced haptics. Light reset requests off. Basic DualSense resistance and trigger reset are experimental. Test only on supported hardware.

## Build from the source ZIP

With stable Rust for Windows x64 and its C++ build tools, run cargo build --release --locked from the directory containing Cargo.toml. The executable is target\release\ds4linux.exe. Run cargo test --release --locked for the ordinary suite. Hardware tests are opt-in. The --check-ui argument exercises the seven pages and exits. For cross-compilation on Linux use the x86_64-pc-windows-gnu Rust target and MinGW-w64 with cargo build --release --locked --target x86_64-pc-windows-gnu.

GPL-3.0-only. See LICENSE and the matching source ZIP.
