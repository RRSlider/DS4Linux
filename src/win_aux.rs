use std::io;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
// Indexed by the same persistent destination IDs as the Linux backend.
pub const CODES: [u16; 64] = [
    0, 0, 0, 0, 0, 32, 13, 27, 9, 16, 17, 18, 38, 40, 37, 39, 65, 66, 67, 68, 69, 70, 71, 72, 73,
    74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 49, 50, 51, 52, 53, 54, 55,
    56, 57, 48, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123,
];
fn mouse(flags: u32, data: u32, dx: i32, dy: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                mouseData: data,
                dx,
                dy,
                ..Default::default()
            },
        },
    }
}
fn button(i: usize, down: bool) -> INPUT {
    if i < 5 {
        let flags = if down {
            [
                MOUSEEVENTF_LEFTDOWN,
                MOUSEEVENTF_RIGHTDOWN,
                MOUSEEVENTF_MIDDLEDOWN,
                MOUSEEVENTF_XDOWN,
                MOUSEEVENTF_XDOWN,
            ]
        } else {
            [
                MOUSEEVENTF_LEFTUP,
                MOUSEEVENTF_RIGHTUP,
                MOUSEEVENTF_MIDDLEUP,
                MOUSEEVENTF_XUP,
                MOUSEEVENTF_XUP,
            ]
        };
        return mouse(flags[i], i.saturating_sub(2) as u32, 0, 0);
    }
    let mut flags = if down { 0 } else { KEYEVENTF_KEYUP };
    if (12..=15).contains(&i) {
        flags |= KEYEVENTF_EXTENDEDKEY
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: CODES[i],
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}
fn send(event: INPUT) -> io::Result<()> {
    // Each call borrows one fully initialized input record for its duration.
    if unsafe { SendInput(1, &event, std::mem::size_of::<INPUT>() as i32) } == 1 {
        Ok(())
    } else {
        Err(io::Error::other(
            "Windows blocked mapped input. Use a non-elevated target.",
        ))
    }
}
#[derive(Default)]
pub struct Output {
    held: u64,
}
impl Output {
    pub fn absolute(&mut self, xy: Option<[i32; 2]>) -> io::Result<()> {
        if let Some([x, y]) = xy {
            send(mouse(
                MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                0,
                x,
                y,
            ))?;
        }
        Ok(())
    }
    pub fn apply(&mut self, keys: u64, xy: [i32; 2], wheel: i32) -> io::Result<()> {
        let mut error = None;
        // Release modifiers last and press them first.
        for down in [false, true] {
            for modifier in [down, !down] {
                let mut bits = (self.held ^ keys) & if down { keys } else { !keys };
                while bits != 0 {
                    let i = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    if (9..=11).contains(&i) != modifier {
                        continue;
                    }
                    match send(button(i, down)) {
                        Ok(()) => self.held ^= 1u64 << i,
                        Err(e) => error = Some(e),
                    }
                }
            }
        }
        if let Some(e) = error {
            return Err(e);
        }
        if xy != [0, 0] {
            send(mouse(MOUSEEVENTF_MOVE, 0, xy[0], xy[1]))?;
        }
        if wheel != 0 {
            send(mouse(MOUSEEVENTF_WHEEL, (wheel * 120) as u32, 0, 0))?;
        }
        Ok(())
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        let _ = self.apply(0, [0; 2], 0);
    }
}
#[test]
fn win_keys() {
    assert_eq!(CODES.len() + 18, crate::bridge::DEST.len());
    assert_eq!(unsafe { button(63, true).Anonymous.ki.wVk }, VK_F12);
    assert_eq!(unsafe { button(4, false).Anonymous.mi.mouseData }, 2);
    assert_eq!(
        unsafe { button(12, false).Anonymous.ki.dwFlags },
        KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP
    );
}

// Read only the emergency chord. Never capture typed text.
pub fn emergency() -> bool {
    [VK_CONTROL, VK_SHIFT, VK_F12]
        .into_iter()
        .all(|k| unsafe { GetAsyncKeyState(k.into()) } < 0)
}
