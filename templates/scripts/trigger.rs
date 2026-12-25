use thrust_play::prelude::*;

pub struct @KIND@ {
    pub count: u32,
}
part!(@KIND@ { count: 0 });

pub fn update(touches: Res<Touches>, mut things: Query<(Entity, &mut @KIND@)>) {
    things.each(|(entity, own)| {
        let entered = touches.list.iter().filter(|touch| touch.other(entity).is_some());
        own.count += entered.count() as u32;
    });
}
