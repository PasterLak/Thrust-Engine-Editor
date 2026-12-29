use thrust_play::blocks::Me;
use thrust_play::prelude::*;

pub struct DoorRust {
    pub door: String,
    pub coins: f32,
}
part!(DoorRust {
    door: String::new(),
    coins: 0.0,
});

pub fn enter(world: &mut World) -> Result<()> {
    Me::each::<DoorRust>(world, |own, me| {
        if own.coins == 0.0 {
            own.door = me.scene_value("door");
            own.coins = me.scene_value("coins").parse().unwrap_or(0.0) + 1.0;
            let data = format!("{{\"coins\":{},\"door\":\"{}\"}}", own.coins, own.door);
            me.load_scene_with("scenes/cave.scene.json", &data);
        }
    })
}
