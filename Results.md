# DS4Linux 1.0.0 validation

Each milestone ran the growing offline Rust test suite before the next round.

| Version | Work | Tests passed |
| --- | --- | --- |
| 0.7 | Center correction, macro recording and reconnect fixes | 23 |
| 0.8 | Stick and trigger tuning, shift mappings | 25 |
| 0.9 | Steam discovery, process rules and desktop integration | 26 |
| 0.10 | Advanced motion, touch regions and sequences | 27 |
| 0.11 | Output layouts, additional parsers and DSU | 29 |
| 0.12 | Backup preview, release checks and desktop controls | 31 |
| 1.0 | Controller diagram geometry and integration review | 32 |

On Ubuntu 26.10 x86-64 with a USB DualShock 4 V2, 12 additional integration checks passed before publication. The online release check is separate. A ten-second hands-off sample received 2,498 reports. The release binary replayed 30,001 USB reports. One million synthetic default mappings averaged 164 ns per mapping in one local run. This measures software processing only. End-to-end game latency was not measured.

The SDL2 test client moved a player, activated a gate and checked return to neutral in both output layouts. Virtual PS4 required disabling SDL PS4 HIDAPI for the test client. Local DSU subscription received 50 checksum-verified packets. Checks included virtual axes, multiple virtual outputs, physical input grabbing and release, rumble, light control, automatic profile switching and simulated reconnect.

## Limits

- The KWin focus callback did not respond in the test session. The fallback worked. Steam discovery found 53 manifest entries. Individual Steam and Proton games remain unverified.
- Bluetooth, DualShock 4 V1, DualSense, Edge, Switch Pro and individual Joy-Con support are experimental. Only one physical USB DS4 V2 was available. Nintendo support expects standard full input reports and does not pair two Joy-Cons.
- No commercial game session, wireless endurance run, physical multiplayer test or emulator motion calibration was performed. The virtual PlayStation layout does not implement raw HID. Some games can read the physical device alongside a virtual pad.
- Profile files are native JSON. Windows XML profiles, adaptive triggers and advanced haptics are outside this release.
