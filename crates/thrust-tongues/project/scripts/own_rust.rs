use thrust_play::blocks::Me;
use thrust_play::prelude::*;

pub fn push_up(me: &mut Me, far: f32) -> f32 {
    me.shift(0.0, far, 0.0);
    me.position().y
}

pub fn greet(name: &str, times: usize, loud: bool) -> String {
    let word = if loud { "HEY " } else { "hey " };
    word.repeat(times) + name
}

pub fn middle(one: Vec3, two: Vec3) -> Vec3 {
    (one + two) * 0.5
}

pub fn is_even(value: i32) -> bool {
    value % 2 == 0
}

pub fn backwards(list: Vec<String>) -> Vec<String> {
    list.into_iter().rev().collect()
}

pub fn rename(me: &mut Me, text: &str) {
    me.write(text);
}
