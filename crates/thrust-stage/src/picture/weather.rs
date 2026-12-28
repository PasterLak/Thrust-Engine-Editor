use thrust_gl::Environment;
use thrust_play::Weather;

const HOURS: f32 = 0.5;
const SHARE: f32 = 0.2;

fn own(value: f32, usual: f32) -> f32 {
    let value = if value < 0.0 { usual } else { value };
    value.clamp(0.0, 1.0)
}

pub fn environment(weather: &Weather) -> Environment {
    let (sin, cos) = weather.wind_turn.to_radians().sin_cos();
    Environment {
        hour: weather.hour.rem_euclid(24.0),
        cloud_cover: weather.clouds.clamp(0.0, 1.0),
        rain: weather.rain.clamp(0.0, 1.0),
        wetness: own(weather.wetness, weather.rain),
        wind: weather.wind.max(0.0),
        wind_heading: [cos, -sin],
        mist: weather.mist.max(0.0),
        aurora: weather.aurora.max(0.0),
        snow: weather.snow.clamp(0.0, 1.0),
        snowfall: own(weather.snowfall, weather.snow),
        rainbow: weather.rainbow.clamp(0.0, 1.0),
        autumn: weather.autumn.clamp(0.0, 1.0),
        ..Environment::default()
    }
}

pub fn jumped(from: &Environment, to: &Environment) -> bool {
    let apart = (from.hour - to.hour).abs();
    let pairs = [
        (from.cloud_cover, to.cloud_cover),
        (from.rain, to.rain),
        (from.wetness, to.wetness),
        (from.mist, to.mist),
        (from.aurora, to.aurora),
        (from.snow, to.snow),
        (from.snowfall, to.snowfall),
        (from.rainbow, to.rainbow),
        (from.autumn, to.autumn),
    ];
    apart.min(24.0 - apart) > HOURS || pairs.iter().any(|(from, to)| (from - to).abs() > SHARE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snow_and_rain_fall_and_lie_by_themselves_until_told_otherwise() {
        let mut weather = Weather {
            snow: 0.8,
            rain: 0.6,
            ..Weather::default()
        };
        let usual = environment(&weather);
        assert_eq!((usual.snowfall, usual.wetness), (0.8, 0.6));
        assert_eq!(usual.wind_heading, [1.0, 0.0]);
        (weather.snowfall, weather.wetness) = (0.0, 1.0);
        let told = environment(&weather);
        assert_eq!((told.snow, told.snowfall, told.wetness), (0.8, 0.0, 1.0));
    }

    #[test]
    fn a_passing_day_does_not_start_the_picture_anew() {
        let at = |hour: f32| {
            environment(&Weather {
                hour,
                ..Weather::default()
            })
        };
        assert!(!jumped(&at(23.99), &at(0.01)));
        assert!(!jumped(&at(12.0), &at(12.01)));
        assert!(jumped(&at(8.0), &at(20.0)));
    }
}
