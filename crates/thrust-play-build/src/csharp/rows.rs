#[allow(dead_code)]
#[repr(C)]
struct SharpTouch {
    first: u64,
    second: u64,
    speed: f32,
}

#[allow(dead_code)]
#[repr(C)]
#[derive(Default)]
struct SharpControls {
    held: u32,
    pressed: u32,
    look: [f32; 2],
    names: [u32; 32],
}

#[allow(dead_code)]
impl SharpControls {
    fn of(controls: &::thrust_play::Controls) -> Self {
        use ::thrust_play::Button::*;
        let mut own = Self {
            look: controls.look.to_array(),
            names: controls.names(),
            ..Self::default()
        };
        let buttons = [Forward, Back, Left, Right, Jump, Down, Run, Use, Fire, Aim, Accept, Cancel, Click];
        for button in buttons {
            own.held |= u32::from(controls.held(button)) << button as u32;
            own.pressed |= u32::from(controls.pressed(button)) << button as u32;
        }
        own
    }
}

#[allow(dead_code)]
fn sharp_heard(world: &::thrust_play::ecs::World, wanted: u64) -> i32 {
    let hash = |text: &String| {
        let text: String = ::thrust_play::message_letters(text).collect();
        text.bytes().fold(0xCBF2_9CE4_8422_2325, |hash: u64, one| {
            (hash ^ u64::from(one)).wrapping_mul(0x0100_0000_01B3)
        })
    };
    let radio = world.resource::<::thrust_play::Radio>();
    i32::from(radio.is_some_and(|radio| radio.heard.iter().any(|message| hash(message) == wanted)))
}

#[allow(dead_code)]
fn sharp_deed(
    world: &mut ::thrust_play::ecs::World,
    what: u64,
    text: &str,
) -> ::thrust_play::core::Result<String> {
    let wrong = |text: &str| ::thrust_play::core::Error::new("script.error", text.to_owned());
    if what == 11 {
        let mut words = text.splitn(4, '\n');
        let mut number = || words.next().and_then(|word| word.parse::<i64>().ok()).unwrap_or_default();
        let (columns, rows, seed) = (number(), number(), number());
        let side = |side: i64| side.clamp(1, 1 << 20) as usize;
        let sample = words.next().unwrap_or_default();
        return ::thrust_play::maps::grown(sample, side(columns), side(rows), seed as u64);
    }
    let (thing, rest) = text.split_once('\n').unwrap_or((text, ""));
    let entity = thing.parse().ok().and_then(::thrust_play::ecs::Entity::from_bits);
    let entity = entity.filter(|entity| world.contains(*entity));
    let entity = entity.ok_or_else(|| wrong("this thing is gone"))?;
    if what == 12 {
        let mut words = rest.splitn(3, '\n');
        let mut number = || words.next().and_then(|word| word.parse::<f32>().ok()).unwrap_or_default();
        let look = [number(), number()];
        let name = words.next().unwrap_or_default();
        let seen = ::thrust_play::blocks::sees(world, entity, name, look);
        return Ok(u8::from(seen).to_string());
    }
    if what == 13 {
        let given: Vec<_> = rest.split('\u{1f}').collect();
        return Ok(::thrust_play::blocks::talk_of(world, entity, given[0], &given[1..]));
    }
    if what == 14 {
        let given: Vec<_> = rest.split('\u{1f}').collect();
        return ::thrust_play::blocks::order(world, entity, given[0], &given[1..]);
    }
    if what == 6 && world.get::<::thrust_play::Mind>(entity).is_none() {
        world.insert(entity, (::thrust_play::Mind::default(),))?;
    }
    let Some(mut mind) = world.get_mut::<::thrust_play::Mind>(entity) else {
        return Ok(String::new());
    };
    match what {
        6 => mind.think(rest),
        7 => return Ok(mind.doing.clone()),
        8 => return Ok(mind.given.join("\n")),
        _ => mind.end(what == 9),
    }
    Ok(String::new())
}

#[allow(dead_code)]
fn sharp_rule(
    world: &mut ::thrust_play::ecs::World,
    what: u64,
    text: &str,
) -> ::thrust_play::core::Result<String> {
    if what > 5 {
        return sharp_deed(world, what, text);
    }
    let book = world.resource_mut::<::thrust_play::Rulebook>();
    let missing = || ::thrust_play::core::Error::new("rules.engine", "this game has no rules");
    let mut book = book.ok_or_else(missing)?;
    match what {
        0 => book.know(text)?,
        1 => book.forget(text)?,
        2 => book.change(text)?,
        3 => return Ok(book.count(text)?.to_string()),
        4 => return Ok(book.find(text)?.join("\n")),
        _ => return book.why(text),
    }
    Ok(String::new())
}

fn sharp_orders(world: &mut ::thrust_play::ecs::World, mut orders: &[u8]) -> ::thrust_play::core::Result<()> {
    let mut made = Vec::new();
    while let Some(order) = sharp_host::next(&mut orders) {
        let entity = match order.order {
            0 => {
                made.push(world.spawn(())?);
                continue;
            }
            1 => made.get(order.entity as usize).copied(),
            5 => {
                if let Some(mut log) = world.resource_mut::<::thrust_play::core::EventLog>() {
                    log.push("script.log", String::from_utf8_lossy(order.data));
                }
                continue;
            }
            6 => {
                if let Some(mut radio) = world.resource_mut::<::thrust_play::Radio>() {
                    radio.send(&String::from_utf8_lossy(order.data));
                }
                continue;
            }
            8 => {
                SHARP_SAID.set(String::from_utf8_lossy(order.data).into_owned());
                continue;
            }
            _ => ::thrust_play::ecs::Entity::from_bits(order.entity),
        };
        let Some(entity) = entity.filter(|entity| world.contains(*entity)) else {
            continue;
        };
        match order.order {
            1 | 2 => sharp::give(world, entity, order.part, order.data)?,
            3 => sharp::take(world, entity, order.part)?,
            7 => {
                let text = String::from_utf8_lossy(order.data);
                let given: Vec<_> = text.split('\u{1f}').collect();
                ::thrust_play::blocks::order(world, entity, given[0], &given[1..])?;
            }
            9 => {
                let wrong = || ::thrust_play::core::Error::new("script.error", "an order came broken");
                let (numbers, words) = order.data.split_first_chunk::<16>().ok_or_else(wrong)?;
                let numbers: [f32; 4] = ::std::array::from_fn(|place| {
                    f32::from_le_bytes(::std::array::from_fn(|index| numbers[place * 4 + index]))
                });
                let words = ::std::str::from_utf8(words).map_err(|_| wrong())?;
                let (name, text) = words.split_once('\u{1f}').unwrap_or((words, ""));
                let numbers = &numbers[..numbers.len().min(order.part as usize)];
                ::thrust_play::blocks::brief_order(world, entity, name, text, numbers)?;
            }
            _ => {
                world.despawn(entity);
            }
        }
    }
    Ok(())
}

thread_local! {
    static SHARP_SAID: ::std::cell::Cell<String> = const { ::std::cell::Cell::new(String::new()) };
}

#[allow(dead_code)]
fn sharp_offer(
    index: usize,
    me: &mut ::thrust_play::blocks::Me,
    given: &::thrust_play::lua::Handed,
    kind: &str,
) -> ::std::result::Result<::thrust_play::lua::Said, String> {
    use ::thrust_play::lua::Said;
    let spot = |place: &[f32]| place.iter().map(f32::to_string).collect::<Vec<_>>().join("\u{1e}");
    let words = given.all().iter().map(|own| match own {
        Said::Nothing => String::new(),
        Said::Number(value) => value.to_string(),
        Said::Flag(flag) => u8::from(*flag).to_string(),
        Said::Text(text) => text.clone(),
        Said::Spot(place) => spot(&place.to_array()),
        Said::List(list) => list.join("\u{1e}"),
    });
    let mut text = words.collect::<Vec<_>>().join("\u{1f}").into_bytes();
    let (world, entity) = me.whole();
    let columns = [text.as_mut_ptr().cast()];
    let counts = [text.len(), entity.to_bits() as usize];
    SHARP_SAID.take();
    sharp_host::call(index, world, &columns, &counts, sharp::sharp_get, |_| {})
        .map_err(|error| error.message.to_string())?;
    let answer = SHARP_SAID.take();
    let number = |text: &str| text.parse::<f32>().unwrap_or_default();
    let list = || answer.split('\u{1e}').filter(|_| !answer.is_empty());
    Ok(match kind {
        "number" => Said::Number(number(&answer)),
        "flag" => Said::Flag(answer == "1"),
        "text" => Said::Text(answer),
        "list" => Said::List(list().map(str::to_owned).collect()),
        "spot" => {
            let mut all = list().map(number);
            let mut next = || all.next().unwrap_or_default();
            Said::Spot(::thrust_play::core::math::Vec3::new(next(), next(), next()))
        }
        _ => Said::Nothing,
    })
}
