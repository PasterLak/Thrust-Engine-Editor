use thrust_play::blocks::Me;
use thrust_play::prelude::*;
use thrust_play::reflect::Value;

pub struct PostRust {
    pub power: f32,
    pub note: String,
    pub sends: bool,
}
part!(PostRust {
    power: 0.0,
    note: String::new(),
    sends: false,
});

pub fn go(world: &mut World) -> Result<()> {
    Me::each::<PostRust>(world, step)
}

fn step(own: &mut PostRust, me: &mut Me) {
    if own.sends {
        own.sends = false;
        me.send_with("hit", r#"{"power":5,"words":"a \"б\""}"#);
        me.send_to("One", "hit", r#"{"power":2.5,"words":"a \"б\""}"#);
    }
    for letter in me.letters("hit") {
        let letter: Value = letter.parse().unwrap_or_default();
        own.power += letter["power"].as_f64().unwrap_or_default() as f32;
        own.note = letter["words"].as_str().unwrap_or_default().into();
    }
}
