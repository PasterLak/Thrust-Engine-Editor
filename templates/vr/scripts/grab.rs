use thrust_play::prelude::*;

pub struct Grab {
    pub reach: f32,
    pub holds: u32,
    pub apart: Vec3,
    pub last: Vec3,
    pub closed: bool,
}
part!(Grab {
    reach: 0.25,
    holds: 0,
    apart: Vec3::ZERO,
    last: Vec3::ZERO,
    closed: false
});

pub struct Handy {
    pub count: u32,
}
part!(Handy { count: 0 });

type Hand<'a> = (&'a Place, &'a mut Tracked, &'a mut Grab);
type Solid<'a> = (&'a Thing, &'a Place, &'a mut Body, &'a mut Handy);

pub fn grab(
    clock: Res<Clock>,
    mut hands: Query<Hand<'static>>,
    mut solids: Query<Solid<'static>, Without<Tracked>>,
) {
    hands.each(|(hand, tracked, grab)| {
        let closed = tracked.squeeze > 0.5 || tracked.trigger > 0.5;
        let fresh = closed && !grab.closed;
        let speed = (hand.position - grab.last) / clock.delta.max(0.001);
        (grab.closed, grab.last) = (closed, hand.position);
        if fresh {
            let mut nearest = grab.reach;
            solids.each(|(thing, place, _, _)| {
                let off = place.position - hand.position;
                if off.length() < nearest {
                    nearest = off.length();
                    grab.holds = thing.id;
                    grab.apart = hand.turn().inverse() * off;
                }
            });
            if grab.holds != 0 {
                tracked.shake = 0.6;
            }
        }
        if grab.holds == 0 {
            return;
        }
        solids.each(|(thing, place, body, handy)| {
            if thing.id != grab.holds {
                return;
            }
            if closed {
                let goal = hand.position + hand.turn() * grab.apart;
                body.velocity = (goal - place.position) * 30.0;
                body.spin *= 0.6;
            } else {
                body.velocity = speed.clamp_length_max(12.0);
                handy.count += 1;
            }
        });
        if !closed {
            grab.holds = 0;
        }
    });
}
