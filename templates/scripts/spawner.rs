use thrust_play::prelude::*;

pub struct @KIND@ {
    pub pause: f32,
    pub left: f32,
    pub most: u32,
}
part!(@KIND@ {
    pause: 1.0,
    left: 0.0,
    most: 20
});

pub fn update(clock: Res<Clock>, mut commands: Commands, mut things: Query<(&Place, &mut @KIND@)>) {
    things.each(|(place, own)| {
        own.left -= clock.delta;
        if own.left > 0.0 || own.most == 0 {
            return;
        }
        own.left = own.pause;
        own.most -= 1;
        let look = Look {
            shape: Shape::Ball,
            ..Look::default()
        };
        commands.spawn((Place::at(place.position), look, Body::default()));
    });
}
