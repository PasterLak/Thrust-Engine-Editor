use thrust_play::blocks::Me;
use thrust_play::prelude::*;

pub struct ByRust {
    pub speed: f32,
    pub robot: f32,
    pub robots: f32,
    pub mixed: f32,
    pub news: String,
    pub digs: f32,
    pub word: String,
    pub told: bool,
    pub chosen: String,
    pub begun: bool,
    pub left: f32,
}
part!(ByRust {
    speed: 0.0,
    robot: 0.0,
    robots: 0.0,
    mixed: 0.0,
    news: String::new(),
    digs: 0.0,
    word: String::new(),
    told: false,
    chosen: String::new(),
    begun: false,
    left: 0.5,
});

fn mix(one: f32, two: f32) -> f32 {
    (one + two) / 2.0
}

pub fn go(world: &mut World) -> Result<()> {
    Me::each::<ByRust>(world, step)
}

fn step(own: &mut ByRust, me: &mut Me) {
    if !own.begun {
        own.begun = true;
        own.speed = me.value_at("Legs.speed").parse().unwrap_or_default();
        me.put_value("Legs.speed", "8");
        let robot = me.nearest("Robot");
        own.robot = robot.map_or(0.0, |robot| me.other(robot).position().x);
        own.robots = me.all("Robot").len() as f32;
        let coins = me.value_at("coins").parse::<f32>().unwrap_or_default();
        me.put_value("coins", &(coins + 1.0).to_string());
        own.mixed = mix(1.0, 2.0) + 8.0;
        let mut names = me.list_at("names");
        names.push("rust".into());
        me.put_list("names", &names);
    }
    if own.left > 0.0 {
        me.glide(own.left, [3.0, 4.0, me.position().z]);
        me.swing(own.left, me.axis("y"), 180.0);
        own.left -= me.delta;
    }
    if !own.told && me.tell("Hello", None, 0.1, None) {
        own.told = true;
        me.send("done");
    } else if own.told && own.chosen.is_empty() {
        let names = ["Ada", "Bruno"].map(str::to_owned);
        if let Some(place) = me.ask(names.to_vec()) {
            own.chosen = names[place - 1].clone();
        }
    }
    for message in me.messages() {
        own.news += &format!("{message} ");
    }
    if me.is_doing("dig") {
        own.word = me.deed_word(1.0) + &me.deed_word(2.0);
        own.digs += 1.0;
        if own.digs == 3.0 {
            me.end_deed(true);
        }
    }
    if me.is_doing("rest") {
        me.end_deed(false);
    }
}
