use crate::player::Player;
use thrust_play::prelude::*;

pub struct Portal {
    pub scene: String,
}
part!(Portal { scene: "main".into() });

pub fn enter(
    touches: Res<Touches>,
    mut level: ResMut<Level>,
    portals: Query<(Entity, &Portal)>,
    players: Query<Entity, With<Player>>,
) {
    for (entity, portal) in portals.iter() {
        let mut guests = touches.list.iter().filter_map(|touch| touch.other(entity));
        if guests.any(|guest| players.get(guest).is_some()) {
            level.go(&portal.scene);
        }
    }
}
