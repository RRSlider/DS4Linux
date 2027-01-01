use crate::bridge::{Profile, DEST, SRC};
use std::{io, path::Path};
use xml::reader::{EventReader, XmlEvent};
fn virtual_key(v: &str) -> Option<usize> {
    Some(match v.parse::<u16>().ok()? {
        1 => 18,
        2 => 19,
        4 => 20,
        5 => 21,
        6 => 22,
        32 => 23,
        13 => 24,
        27 => 25,
        9 => 26,
        16 => 27,
        17 => 28,
        18 => 29,
        38 => 30,
        40 => 31,
        37 => 32,
        39 => 33,
        n @ 65..=90 => 34 + (n - 65) as usize,
        n @ 49..=57 => 60 + (n - 49) as usize,
        48 => 69,
        n @ 112..=123 => 70 + (n - 112) as usize,
        _ => return None,
    })
}
fn simple_macro(v: &str) -> Option<Vec<crate::actions::Step>> {
    let mut held = Vec::new();
    let mut changed = std::collections::HashSet::new();
    let mut steps = Vec::new();
    for token in v.split('/') {
        let n = token.parse::<u32>().ok()?;
        if (320..=60300).contains(&n) {
            if steps.len() >= 128 {
                return None;
            }
            changed.clear();
            steps.push(crate::actions::Step {
                ms: (n - 300).into(),
                key: held.first().copied().unwrap_or(17),
                chord: held.iter().skip(1).copied().collect(),
                led: None,
                rumble: [0, 0],
            });
        } else {
            let k = match n {
                256..=260 => 18 + (n - 256) as usize,
                1..=6 => return None,
                _ => virtual_key(token)?,
            };
            // Two changes before a wait cannot be encoded by a single held-state step.
            if !changed.insert(k) {
                return None;
            }
            if let Some(i) = held.iter().position(|x| *x == k) {
                held.remove(i);
            } else if held.len() < 18 {
                held.push(k);
            } else {
                return None;
            }
        }
    }
    (held.is_empty() && !steps.is_empty()).then_some(steps)
}
pub fn load(path: &Path) -> io::Result<(Profile, String)> {
    if !path.is_absolute() || !path.is_file() || path.metadata()?.len() > 1_000_000 {
        return Err(io::Error::other("Select an XML file under 1 MB"));
    }
    let mut s = std::fs::read_to_string(path)?;
    if s.contains("<!DOCTYPE") || s.contains("<!ENTITY") {
        return Err(io::Error::other(
            "DTD and entity declarations are unsupported",
        ));
    }
    if s.starts_with('\u{feff}') {
        s.remove(0);
    }
    let mut p = Profile {
        name: path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .take(25)
            .collect(),
        ..Default::default()
    };
    let mut nodes = Vec::new();
    let mut value = String::new();
    let mut imported = Vec::new();
    let mut skipped = std::collections::BTreeSet::new();
    for ev in EventReader::new(s.as_bytes()) {
        match ev.map_err(io::Error::other)? {
            XmlEvent::StartElement { name, .. } => {
                if nodes.len() > 16 || nodes.is_empty() && name.local_name != "DS4Windows" {
                    return Err(io::Error::other("Expected a DS4Windows profile"));
                }
                nodes.push(name.local_name);
                value.clear();
            }
            XmlEvent::Characters(t) => value.push_str(&t),
            XmlEvent::EndElement { .. } => {
                let v = value.trim();
                let key = nodes.pop().unwrap();
                if v.is_empty() {
                    continue;
                }
                let n = v.parse::<u8>().ok();
                let side = usize::from(key.starts_with('R'));
                let ok = if nodes.len() == 1 {
                    match (key.as_str(), n) {
                        ("RumbleAutostopTime", _) if v.parse::<u16>().is_ok() => {
                            p.cutoff = v.parse().unwrap();
                            true
                        }
                        ("MaxSatRainbow", Some(x)) if x <= 100 => {
                            p.lighting.saturation = x;
                            true
                        }
                        ("TouchpadClickPassthru" | "GyroMouseToggle" | "TrackballMode", _)
                            if matches!(v.to_ascii_lowercase().as_str(), "true" | "false") =>
                        {
                            let on = v.eq_ignore_ascii_case("true");
                            match key.as_str() {
                                "TouchpadClickPassthru" => p.native_click = on,
                                "GyroMouseToggle" => p.actions.motion.toggle = on,
                                _ => p.actions.motion.trackball = on,
                            }
                            true
                        }
                        ("touchSensitivity", Some(x)) => {
                            p.actions.motion.touch_scale = x.into();
                            true
                        }
                        ("GyroMouseStickOutputStick", _)
                            if matches!(v, "LeftStick" | "RightStick") =>
                        {
                            p.actions.motion.left = v == "LeftStick";
                            true
                        }
                        ("GyroMouseStickOutputStickAxes", _) if matches!(v, "X" | "Y" | "XY") => {
                            p.actions.motion.axis = match v {
                                "X" => 1,
                                "Y" => 2,
                                _ => 0,
                            };
                            true
                        }
                        ("LeftTriggerMiddle" | "RightTriggerMiddle", Some(x))
                            if x < p.tuning.trigger_max[side] =>
                        {
                            p.tuning.trigger_min[side] = x;
                            true
                        }
                        ("L2MaxOutput" | "R2MaxOutput", Some(x)) if (1..=100).contains(&x) => {
                            p.tuning.precise[side].trigger_limit = x;
                            true
                        }
                        ("RumbleBoost", Some(x)) if x <= 100 => {
                            p.gain = [x; 2];
                            true
                        }
                        ("Color" | "LowColor" | "ChargingColor" | "FlashColor", _) => {
                            if let Some(c) = v
                                .split(',')
                                .map(|k| k.trim().parse::<u8>())
                                .collect::<Result<Vec<_>, _>>()
                                .ok()
                                .and_then(|x| x.try_into().ok())
                            {
                                match key.as_str() {
                                    "LowColor" => p.lighting.low = c,
                                    "ChargingColor" => p.lighting.charging = c,
                                    "FlashColor" => {
                                        p.lighting.follow_color = c == [0; 3];
                                        p.lighting.warning = c;
                                    }
                                    _ => p.rgb = c,
                                }
                                true
                            } else {
                                false
                            }
                        }
                        ("LSDeadZone" | "RSDeadZone", Some(x)) if x <= 64 => {
                            p.zone[side] = ((x as f32 * 100. / 128.).round() as u8).min(50);
                            true
                        }
                        ("LSAntiDeadZone" | "RSAntiDeadZone", Some(x)) if x <= 75 => {
                            p.tuning.anti[side] = x;
                            true
                        }
                        ("LSMaxZone" | "RSMaxZone", Some(x)) if (51..=100).contains(&x) => {
                            p.tuning.max[side] = x;
                            true
                        }
                        ("LightbarMode", _) if v == "DS4Win" => {
                            if p.lighting.mode == crate::lighting::Mode::Driver {
                                p.lighting.mode = crate::lighting::Mode::Static;
                            }
                            true
                        }
                        ("ledAsBatteryIndicator", _) if v.eq_ignore_ascii_case("true") => {
                            p.lighting.mode = crate::lighting::Mode::Battery;
                            true
                        }
                        ("flashBatteryAt", Some(x)) if x <= 50 => {
                            p.lighting.warn = x;
                            true
                        }
                        ("FlashType", Some(x)) if x <= 1 => {
                            p.lighting.alarm = if x == 0 {
                                crate::lighting::Effect::Flash
                            } else {
                                crate::lighting::Effect::Pulse
                            };
                            true
                        }
                        ("LSVerticalScale" | "RSVerticalScale", Some(x))
                            if (10..=200).contains(&x) =>
                        {
                            p.tuning.precise[side].vertical = x.into();
                            true
                        }
                        ("LSRotation" | "RSRotation", _)
                            if v.parse::<i16>().is_ok_and(|x| (-180..=180).contains(&x)) =>
                        {
                            p.tuning.precise[side].rotation = v.parse().unwrap();
                            true
                        }
                        ("LSFuzz" | "RSFuzz", Some(x)) if x <= 12 => {
                            p.tuning.precise[side].fuzz = x;
                            true
                        }
                        ("LSDeadZoneType" | "RSDeadZoneType", _)
                            if matches!(v, "Radial" | "Axial") =>
                        {
                            p.tuning.precise[side].axial = v == "Axial";
                            true
                        }
                        ("L2MaxZone" | "R2MaxZone", Some(x))
                            if (1..=100).contains(&x)
                                && ((x as u16 * 255 + 50) / 100)
                                    > p.tuning.trigger_min[side] as u16 =>
                        {
                            p.tuning.trigger_max[side] = ((x as u16 * 255 + 50) / 100) as u8;
                            true
                        }
                        ("GyroSensVerticalScale", Some(x)) => {
                            p.actions.motion.pitch = x.into();
                            true
                        }
                        ("OutputContDevice", _) if matches!(v, "DS4" | "X360") => {
                            p.output_mode = usize::from(v == "DS4");
                            true
                        }
                        _ => false,
                    }
                } else if nodes.len() == 3
                    && nodes[1] == "Control"
                    && matches!(nodes[2].as_str(), "Key" | "Button" | "Macro")
                {
                    let src = match key.as_str() {
                        "DpadUp" => "Up",
                        "DpadRight" => "Right",
                        "DpadDown" => "Down",
                        "DpadLeft" => "Left",
                        "TouchButton" => "Touch click",
                        k => k,
                    };
                    let dst = match v {
                        "Left Bumper" => "LB",
                        "Right Bumper" => "RB",
                        "Left Trigger" => "LT",
                        "Right Trigger" => "RT",
                        "Dpad Up" => "Up",
                        "Dpad Down" => "Down",
                        "Dpad Left" => "Left",
                        "Dpad Right" => "Right",
                        "Unbound" => "Off",
                        x => x,
                    };
                    let source = SRC.iter().position(|n| n.eq_ignore_ascii_case(src));
                    if nodes[2] == "Macro" {
                        if let (Some(source), Some(steps)) = (source, simple_macro(v)) {
                            if p.actions.sequences.len() < 16
                                && !p.actions.sequences.iter().any(|s| s.source == source)
                            {
                                p.actions.sequences.push(crate::actions::Sequence {
                                    source,
                                    mode: 0,
                                    steps,
                                    trigger: Default::default(),
                                });
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        }
                    } else if let (Some(i), Some(j)) = (
                        source,
                        if nodes[2] == "Key" {
                            virtual_key(v)
                        } else {
                            DEST[..18].iter().position(|n| n.eq_ignore_ascii_case(dst))
                        },
                    ) {
                        p.map[i] = j;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if ok {
                    imported.push(format!("{key} = {v}"))
                } else {
                    skipped.insert(format!("{}/{}", nodes.join("/"), key));
                }
                value.clear();
            }
            _ => {}
        }
    }
    if imported.is_empty() {
        return Err(io::Error::other("No supported profile fields"));
    }
    Ok((
        p,
        format!(
            "Imported {} values\n{}\n\nSkipped {} fields\n{}",
            imported.len(),
            imported.join("\n"),
            skipped.len(),
            skipped.into_iter().collect::<Vec<_>>().join("\n")
        ),
    ))
}
#[test]
fn windows() {
    let path = std::env::temp_dir().join(format!("ds4-import-{}", std::process::id()));
    let mut file = std::fs::File::create_new(&path).unwrap();
    use std::io::Write;
    write!(file,"<!-- profile --><!-- version --><DS4Windows><LSRotation>-10</LSRotation><RSFuzz>4</RSFuzz><LSDeadZone>16</LSDeadZone><Control><Button><Cross>B</Cross></Button></Control><LaunchProgram>example</LaunchProgram></DS4Windows>").unwrap();
    let (p, s) = load(&path).unwrap();
    assert_eq!(p.tuning.precise[0].rotation, -10);
    assert_eq!(p.tuning.precise[1].fuzz, 4);
    assert_eq!(p.zone[0], 13);
    assert_eq!(p.map[1], 1);
    assert!(s.contains("LaunchProgram"));
    std::fs::write(
        &path,
        "<!DOCTYPE DS4Windows><DS4Windows><Color>1,2,3</Color></DS4Windows>",
    )
    .unwrap();
    assert!(load(&path).is_err());
    std::fs::remove_file(path).unwrap();
}
#[test]
fn supported_xml_actions() {
    let steps = simple_macro("17/65/400/65/17").unwrap();
    assert_eq!((steps[0].key, steps[0].ms), (28, 100));
    assert_eq!(steps[0].chord, [34]);
    for bad in ["65/400", "65/301/65", "999999/65", "65//65"] {
        assert!(simple_macro(bad).is_none());
    }
    assert_eq!(DEST[virtual_key("123").unwrap()], "Key F12");
}
#[test]
fn migration_integration() {
    let path = std::env::temp_dir().join(format!("ds4-keys-{}.xml", std::process::id()));
    use std::io::Write;
    std::fs::File::create_new(&path).unwrap().write_all(br#"<DS4Windows><R2MaxOutput>75</R2MaxOutput><GyroMouseToggle>True</GyroMouseToggle><Control><Key><Square>123</Square></Key><Macro><Cross>17/65/400/65/17</Cross><Circle>999999</Circle></Macro></Control></DS4Windows>"#).unwrap();
    let report = crate::validate(&path).unwrap();
    let (p, _) = load(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(p.tuning.precise[1].trigger_limit, 75);
    assert!(p.actions.motion.toggle);
    assert_eq!(p.map[0], 81);
    assert_eq!(p.actions.sequences.len(), 1);
    assert!(report.contains("Macro/Circle"));
}

#[test]
fn transition_loss_is_rejected() {
    for v in [
        "65/65/400/66/400/66",
        "65/400/65/65/400/65",
        "65/400/65/66/66",
    ] {
        assert!(simple_macro(v).is_none());
    }
    assert_eq!(simple_macro("256/400/256").unwrap()[0].key, 18);
    assert_eq!(simple_macro("65/400/65/400/65/400/65").unwrap().len(), 3);
}
