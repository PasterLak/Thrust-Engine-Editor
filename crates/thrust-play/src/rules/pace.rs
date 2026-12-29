use crate::Clock;
use thrust_ecs::World;

const HEAD: &str = "pace(rules,";

pub fn read(text: &str) -> Option<f32> {
    let mut lines = text.lines().map(|line| line.replace(char::is_whitespace, ""));
    let number = lines.find_map(|line| {
        let rest = line.strip_prefix(HEAD)?;
        rest.split_once(')')?.0.parse().ok()
    });
    number.filter(|pace: &f32| *pace >= 1.0)
}

pub fn rests(pace: Option<f32>, world: &World) -> bool {
    let Some((pace, clock)) = pace.zip(world.resource::<Clock>()) else {
        return false;
    };
    let steps = (1.0 / (pace * clock.delta.max(0.001))).round().max(1.0) as u32;
    !clock.step.is_multiple_of(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pace_is_read_from_the_rules() {
        assert_eq!(read("% pace(rules, 5).\npace(rules, 10).\n"), Some(10.0));
        assert_eq!(read("pace( rules , 4 ). % calm"), Some(4.0));
        assert_eq!(read("pace(fox, 10).\npace(rules, 0)."), None);
    }
}
