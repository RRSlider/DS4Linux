use crate::bridge::{Profile, DEST, SRC};
use std::{io, path::Path};
use xml::reader::{EventReader, XmlEvent};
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
                                    "FlashColor" => p.lighting.warning = c,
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
                        ("L2MaxZone" | "R2MaxZone", Some(x)) if (1..=100).contains(&x) => {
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
                } else if nodes.len() == 3 && nodes[1] == "Control" && nodes[2] == "Button" {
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
                    if let (Some(i), Some(j)) = (
                        SRC.iter().position(|n| n.eq_ignore_ascii_case(src)),
                        DEST[..18].iter().position(|n| n.eq_ignore_ascii_case(dst)),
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
