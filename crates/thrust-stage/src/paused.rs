use crate::session::{STEP, Session};
use crate::widgets::all;
use thrust_core::Result;
use thrust_play::{Clock, Controls, Menu, Photo, Radio, Touches};

impl Session {
    fn does_run_scripts(&mut self) -> Result<bool> {
        if self.world.resource::<Photo>().is_some_and(|photo| photo.frozen) {
            return Ok(true);
        }
        let menus = all::<Menu>(&mut self.world)?;
        Ok(menus.into_iter().any(|menu| {
            let menu = self.world.get::<Menu>(menu);
            menu.is_some_and(|menu| menu.open && menu.pauses && menu.scripts)
        }))
    }

    fn pass(&mut self, delta: f32) {
        if let Some(mut clock) = self.world.resource_mut::<Clock>() {
            clock.delta = delta;
        }
    }

    fn trade_touches(&mut self, touches: Touches) -> Touches {
        let held = self.world.resource_mut::<Touches>();
        held.map(|mut held| std::mem::replace(&mut *held, touches))
            .unwrap_or_default()
    }

    pub(crate) fn stand(&mut self) -> Result<()> {
        let scripts = self.does_run_scripts()?;
        if let Some(mut radio) = self.world.resource_mut::<Radio>().filter(|_| scripts) {
            radio.turn();
        }
        self.use_widgets()?;
        if scripts {
            let touches = self.trade_touches(Touches::default());
            self.pass(0.0);
            let done = self.run_scripts();
            self.pass(STEP);
            self.trade_touches(touches);
            self.forgiven(done)?;
        }
        self.signal(true)?;
        self.sounds.step(&mut self.world, STEP)?;
        self.answer()?;
        if let Some(mut controls) = self.world.resource_mut::<Controls>() {
            controls.settle();
        }
        Ok(())
    }
}
