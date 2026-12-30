use super::{Cell, Slot};
use crate::blocks::{self, Me};

pub struct Cells<'a> {
    pub own: &'a mut [Cell],
    pub all: &'a mut [Cell],
    pub(super) trade: fn(&mut Me, &mut [Cell], &mut [Cell]),
}

impl Cells<'_> {
    pub fn again(&mut self) -> Cells<'_> {
        Cells {
            own: self.own,
            all: self.all,
            trade: self.trade,
        }
    }

    pub fn lent<R>(&mut self, me: &mut Me, work: impl FnOnce(&mut Me) -> R) -> R {
        (self.trade)(me, self.own, self.all);
        let done = work(me);
        (self.trade)(me, self.own, self.all);
        done
    }
}

pub(super) fn trade<const N: usize>(me: &mut Me, own: &mut [Cell], all: &mut [Cell]) {
    let swap = |one: &mut [Cell], two: &mut [Cell]| {
        if one.len() == two.len() {
            one.swap_with_slice(two);
        }
    };
    blocks::trade::<Slot<N>>(
        me,
        |part| swap(own, &mut part.cells),
        |shared| swap(all, &mut shared.cells),
    );
}
