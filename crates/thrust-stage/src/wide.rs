use serde_json::Value;
use thrust_core::math::Affine3A;
use thrust_core::{Error, Result};
use thrust_gl::{Motion, Room, Visibility};

const PLACE: usize = 12;
const NUMBER: usize = 4;

#[derive(Debug)]
pub struct Field {
    pub model: String,
    pub visibility: Visibility,
    pub spots: Vec<(Affine3A, Motion)>,
}

#[derive(Debug, PartialEq)]
pub struct Print {
    pub transform: Affine3A,
    pub material: String,
    pub opacity: f32,
}

fn damaged(what: impl Into<String>) -> Error {
    Error::new("stage.wide", what.into())
}

fn json(bytes: &[u8]) -> Result<Value> {
    serde_json::from_slice(bytes).map_err(|error| damaged(error.to_string()))
}

fn visibility(name: &str) -> Option<Visibility> {
    Some(match name {
        "Solid" => Visibility::Solid,
        "Shadowless" => Visibility::Shadowless,
        "RainOnly" => Visibility::RainOnly,
        "Interior" => Visibility::Interior,
        "Veil" => Visibility::Veil,
        "Glass" => Visibility::Glass,
        _ => return None,
    })
}

fn motion(name: &str, number: impl Fn(&str) -> f32) -> Option<Motion> {
    let on = |name: &str| number(name) > 0.5;
    let strength = number("strength");
    Some(match name {
        "Still" => Motion::Still,
        "Sway" => Motion::Sway { strength },
        "Grass" => Motion::Grass { strength },
        "Shed" => Motion::Shed { strength },
        "Bloom" => Motion::Bloom { strength },
        "Wilt" => Motion::Wilt {
            strength,
            loss: number("loss"),
        },
        "Blanket" => Motion::Blanket {
            depth: number("depth"),
        },
        "Litter" => Motion::Litter {
            share: number("share"),
        },
        "Float" => Motion::Float { roll: number("roll") },
        "Detail" => Motion::Detail {
            size: number("size"),
            range: number("range"),
            finest: on("finest"),
            coarsest: on("coarsest"),
        },
        "Grove" => Motion::Grove {
            size: number("size"),
            range: number("range"),
            finest: on("finest"),
            coarsest: on("coarsest"),
            leaves: on("leaves"),
        },
        "Circle" => Motion::Circle {
            radius: number("radius"),
            speed: number("speed"),
            phase: number("phase"),
            wing: number("wing"),
        },
        "Drift" => Motion::Drift {
            phase: number("phase"),
            life: number("life"),
            turn: number("turn"),
            wander: number("wander"),
        },
        _ => return None,
    })
}

fn needs(motion: &str) -> &'static [&'static str] {
    match motion {
        "Sway" | "Grass" | "Shed" | "Bloom" => &["strength"],
        "Wilt" => &["strength", "loss"],
        "Blanket" => &["depth"],
        "Litter" => &["share"],
        "Float" => &["roll"],
        "Detail" => &["size", "range", "finest", "coarsest"],
        "Grove" => &["size", "range", "finest", "coarsest", "leaves"],
        "Circle" => &["radius", "speed", "phase", "wing"],
        "Drift" => &["phase", "life", "turn", "wander"],
        _ => &[],
    }
}

impl Field {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let line = bytes.iter().position(|byte| *byte == b'\n');
        let (head, rest) = bytes.split_at(line.ok_or_else(|| damaged("the first line is missing"))?);
        let (head, rest) = (json(head)?, &rest[1..]);
        let word = |name: &str| head.get(name).and_then(Value::as_str);
        if head.get("format").and_then(Value::as_u64) != Some(1) {
            return Err(damaged("only format 1 is known"));
        }
        let model = word("model").filter(|model| !model.is_empty());
        let model = model.ok_or_else(|| damaged("the model is missing"))?.to_owned();
        let name = word("visibility").unwrap_or("Solid");
        let visibility =
            visibility(name).ok_or_else(|| damaged(format!("{name} is no kind of visibility")))?;
        let kind = word("motion").unwrap_or("Still");
        let names = head.get("fields").and_then(Value::as_array);
        let names: Vec<_> = names.into_iter().flatten().filter_map(Value::as_str).collect();
        if let Some(missing) = needs(kind).iter().find(|need| !names.contains(need)) {
            return Err(damaged(format!("{kind} needs the field {missing}")));
        }
        let count = head.get("count").and_then(Value::as_u64).unwrap_or(0) as usize;
        let size = (PLACE + names.len()) * NUMBER;
        if count.checked_mul(size) != Some(rest.len()) {
            let found = rest.len() / size;
            return Err(damaged(format!("{count} records are named, {found} are there")));
        }
        let mut spots = Vec::with_capacity(count);
        for record in rest.chunks_exact(size) {
            let numbers: Vec<f32> = words(record).into_iter().map(f32::from_bits).collect();
            if numbers.iter().any(|number| !number.is_finite()) {
                return Err(damaged("a number is not finite"));
            }
            let (place, own) = numbers.split_at(PLACE);
            let number = |name: &str| {
                let at = names.iter().position(|known| *known == name);
                at.and_then(|at| own.get(at)).copied().unwrap_or(0.0)
            };
            let motion =
                motion(kind, number).ok_or_else(|| damaged(format!("{kind} is no motion for a scatter")))?;
            spots.push((Affine3A::from_cols_slice(place), motion));
        }
        Ok(Self {
            model,
            visibility,
            spots,
        })
    }
}

pub fn words(bytes: &[u8]) -> Vec<u32> {
    let (words, _) = bytes.as_chunks::<NUMBER>();
    words.iter().map(|word| u32::from_le_bytes(*word)).collect()
}

fn list<const COUNT: usize>(value: &Value, name: &str) -> Result<[f32; COUNT]> {
    let wrong = || damaged(format!("{name} needs {COUNT} numbers"));
    let own = value.get(name).and_then(Value::as_array).ok_or_else(wrong)?;
    let own: Vec<_> = own
        .iter()
        .filter_map(Value::as_f64)
        .map(|own| own as f32)
        .collect();
    own.try_into().map_err(|_| wrong())
}

fn each<T>(bytes: &[u8], read: impl Fn(&Value) -> Result<T>) -> Result<Vec<T>> {
    let value = json(bytes)?;
    let all = value.as_array().ok_or_else(|| damaged("a list is expected"))?;
    all.iter().map(read).collect()
}

pub fn prints(bytes: &[u8]) -> Result<Vec<Print>> {
    each(bytes, |value| {
        let opacity = value.get("opacity").and_then(Value::as_f64).unwrap_or(1.0);
        let material = value.get("material").and_then(Value::as_str);
        Ok(Print {
            transform: Affine3A::from_cols_slice(&list::<PLACE>(value, "transform")?),
            material: material
                .ok_or_else(|| damaged("a decal has no material"))?
                .to_owned(),
            opacity: (opacity as f32).clamp(0.0, 1.0),
        })
    })
}

pub fn rooms(bytes: &[u8]) -> Result<Vec<Room>> {
    each(bytes, |value| {
        let number = |name: &str| value.get(name).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        Ok(Room {
            origin: list(value, "origin")?,
            sill: number("sill"),
            lamp: list(value, "lamp")?,
            glow: number("glow"),
            size: list(value, "size")?,
            spacing: number("spacing"),
            window: list(value, "window")?,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use thrust_core::math::Vec3;

    fn file(head: &str, records: &[Vec<f32>]) -> Vec<u8> {
        let numbers = records.iter().flatten().flat_map(|number| number.to_le_bytes());
        head.bytes().chain(*b"\n").chain(numbers).collect()
    }

    fn at(x: f32, more: &[f32]) -> Vec<f32> {
        let place = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, x, 2.0, 3.0];
        place.iter().chain(more).copied().collect()
    }

    #[test]
    fn a_scatter_holds_a_place_and_a_motion_for_each_record() {
        let head = r#"{"format":1,"model":"a.glb","visibility":"Shadowless","motion":"Wilt","fields":["loss","strength"],"count":2}"#;
        let field = Field::read(&file(head, &[at(5.0, &[0.5, 0.25]), at(6.0, &[1.0, 2.0])])).unwrap();
        assert_eq!(
            (field.model.as_str(), field.visibility),
            ("a.glb", Visibility::Shadowless)
        );
        assert_eq!(Vec3::from(field.spots[0].0.translation), Vec3::new(5.0, 2.0, 3.0));
        let wilt = |strength, loss| Motion::Wilt { strength, loss };
        assert_eq!(
            [field.spots[0].1, field.spots[1].1],
            [wilt(0.25, 0.5), wilt(2.0, 1.0)]
        );
    }

    #[test]
    fn a_damaged_scatter_says_what_is_wrong() {
        let wrong = |head: &str, records: &[Vec<f32>]| Field::read(&file(head, records)).unwrap_err().message;
        let plain = r#"{"format":1,"model":"a.glb","count":2}"#;
        assert!(wrong(plain, &[at(0.0, &[])]).contains("2 records"));
        assert!(wrong(r#"{"format":2}"#, &[]).contains("format"));
        let guided = r#"{"format":1,"model":"a.glb","motion":"Guided","count":1}"#;
        assert!(wrong(guided, &[at(0.0, &[])]).contains("Guided"));
        let short = r#"{"format":1,"model":"a.glb","motion":"Sway","count":0}"#;
        assert!(wrong(short, &[]).contains("strength"));
        assert!(wrong(&plain.replace('2', "1"), &[at(f32::NAN, &[])]).contains("finite"));
        assert!(Field::read(b"{}").is_err());
    }

    #[test]
    fn decals_and_rooms_are_lists() {
        let one = br#"[{"transform":[1,0,0,0,1,0,0,0,1,4,5,6],"material":"moss"}]"#;
        let found = prints(one).unwrap();
        assert_eq!((found[0].material.as_str(), found[0].opacity), ("moss", 1.0));
        assert!(prints(br#"[{"transform":[1],"material":"moss"}]"#).is_err());
        let room = br#"[{"origin":[1,2,3],"sill":0.8,"lamp":[0,1,0],"glow":2,"size":[4,3,5],"spacing":0,"window":[1,1.2]}]"#;
        assert_eq!(rooms(room).unwrap()[0].size, [4.0, 3.0, 5.0]);
        assert_eq!(words(&[1, 0, 0, 0, 2, 0, 0, 0, 9]), [1, 2]);
    }
}
