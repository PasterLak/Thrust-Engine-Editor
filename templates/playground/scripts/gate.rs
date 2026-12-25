use thrust_play::prelude::*;

pub struct Plate {
    pub gate: String,
    pub seconds: f32,
}
part!(Plate {
    gate: "Gate".into(),
    seconds: 6.0
});

pub struct Gate {
    pub height: f32,
    pub speed: f32,
    pub raised: f32,
    pub left: f32,
}
part!(Gate {
    height: 3.2,
    speed: 2.5,
    raised: 0.0,
    left: 0.0
});

pub fn open(
    clock: Res<Clock>,
    touches: Res<Touches>,
    plates: Query<(Entity, &Plate)>,
    mut gates: Query<(&Name, &mut Place, &mut Gate, Option<&mut Sound>)>,
) {
    let stepped: Vec<_> = plates
        .iter()
        .filter(|(entity, _)| touches.list.iter().any(|touch| touch.other(*entity).is_some()))
        .map(|(_, plate)| (plate.gate.clone(), plate.seconds))
        .collect();
    gates.each(|(name, place, gate, sound)| {
        if let Some((_, seconds)) = stepped.iter().find(|(wanted, _)| *wanted == name.text) {
            if let Some(sound) = sound.filter(|_| gate.left <= 0.0) {
                sound.start();
            }
            gate.left = *seconds;
        }
        gate.left = (gate.left - clock.delta).max(0.0);
        let goal = if gate.left > 0.0 { gate.height } else { 0.0 };
        let most = gate.speed * clock.delta;
        let step = (goal - gate.raised).clamp(-most, most);
        gate.raised += step;
        place.position.y += step;
    });
}
