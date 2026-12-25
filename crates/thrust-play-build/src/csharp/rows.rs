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
}

#[allow(dead_code)]
impl SharpControls {
    fn of(controls: &::thrust_play::Controls) -> Self {
        use ::thrust_play::Button::*;
        let mut own = Self {
            look: controls.look.to_array(),
            ..Self::default()
        };
        let buttons = [Forward, Back, Left, Right, Jump, Down, Run, Use, Fire, Aim, Accept, Cancel];
        for button in buttons {
            own.held |= u32::from(controls.held(button)) << button as u32;
            own.pressed |= u32::from(controls.pressed(button)) << button as u32;
        }
        own
    }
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
            _ => ::thrust_play::ecs::Entity::from_bits(order.entity),
        };
        let Some(entity) = entity.filter(|entity| world.contains(*entity)) else {
            continue;
        };
        match order.order {
            1 | 2 => sharp::give(world, entity, order.part, order.data)?,
            3 => sharp::take(world, entity, order.part)?,
            _ => {
                world.despawn(entity);
            }
        }
    }
    Ok(())
}
