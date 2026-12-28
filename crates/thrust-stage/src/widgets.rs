use crate::eye::Eye;
use crate::screen::Screen;
use crate::session::Session;
use serde_json::Value;
use thrust_core::Result;
use thrust_core::math::{Vec2, Vec3};
use thrust_ecs::{Entity, World};
use thrust_play::lua::slots::find_part;
use thrust_play::{
    Answers, Bar, Binds, Button, Controls, Field, Level, Menu, Mix, Name, Photo, Press, Radio, Rows, Saves,
    Sprite, Text, Thing, Widgets, asked, is_exactly,
};
use thrust_reflect::Registry;

const EVERYONE: &str = "Everyone";
const PULL: f32 = 0.05;

fn recalled(world: &World, name: &str) -> Option<Value> {
    let words = world.resource::<Saves>()?.recall(name)?;
    let number = words.parse::<f64>().ok().map(Value::from);
    number.or_else(|| Some(words.into()))
}

pub fn all<T: thrust_ecs::Component>(world: &mut World) -> Result<Vec<Entity>> {
    let mut query = world.query::<Entity, thrust_ecs::With<T>>()?;
    Ok(query.on(world)?.iter().collect())
}

fn usable(world: &World, entity: Entity) -> bool {
    world.get::<Press>(entity).is_some()
        || world.get::<Field>(entity).is_some()
        || world.get::<Bar>(entity).is_some_and(|bar| bar.slides)
}

fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => {
            let rounded = (number.as_f64().unwrap_or(0.0) * 100.0).round() / 100.0;
            format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
        }
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn thing_named(world: &World, name: &str) -> Option<Entity> {
    let same = |entity: &Entity| {
        world
            .get::<Name>(*entity)
            .is_some_and(|own| own.text.eq_ignore_ascii_case(name))
            || is_exactly(world, *entity, name)
    };
    world.entities().find(same)
}

fn variable(name: &str) -> String {
    name.trim().to_lowercase().replace(' ', "_")
}

pub fn look_up(world: &World, registry: &Registry, name: &str) -> Option<Value> {
    let mut path = name.split('.').map(str::trim);
    let first = path.next()?;
    let rest: Vec<_> = path.collect();
    if first == "Keys" {
        return world.resource::<Binds>()?.shown(rest.first()?).map(Value::from);
    }
    if rest.is_empty() {
        let kind = registry.find_resource(EVERYONE).ok()?;
        return (kind.pick)(world, &[variable(first).as_str()]);
    }
    if let Some(entity) = thing_named(world, first)
        && let Some(value) = find_part(registry, rest[0])
            .ok()
            .and_then(|kind| (kind.pick)(world, entity, &rest[1..]))
    {
        return Some(value);
    }
    (registry.find_resource(first).ok()?.pick)(world, &rest)
}

fn write_back(world: &mut World, registry: &Registry, name: &str, value: f32) -> Option<()> {
    let path: Vec<_> = name.split('.').map(str::trim).collect();
    let field = |field: &str| Value::Object([(field.to_owned(), Value::from(value))].into_iter().collect());
    match path[..] {
        [own] => {
            let kind = registry.find_resource(EVERYONE).ok()?;
            (kind.patch)(world, &field(&variable(own))).ok()
        }
        [thing, part, own] => {
            let entity = thing_named(world, thing)?;
            (find_part(registry, part).ok()?.patch)(world, entity, &field(own)).ok()
        }
        [resource, own] => (registry.find_resource(resource).ok()?.patch)(world, &field(own)).ok(),
        _ => None,
    }
}

pub fn above(world: &World, things: &crate::eye::Known, entity: Entity) -> Vec<Entity> {
    let mut path = Vec::new();
    let mut next = world.get::<Thing>(entity).map_or(0, |thing| thing.parent);
    while let Some(parent) = things.get(&next).filter(|_| next != 0 && path.len() < 32) {
        path.push(*parent);
        next = world.get::<Thing>(*parent).map_or(0, |thing| thing.parent);
    }
    path
}

struct Clicked {
    entity: Entity,
    scene: String,
    message: String,
    opens: String,
    closes: bool,
    quits: bool,
    saves: String,
    loads: String,
    rebinds: String,
}

impl Session {
    pub fn hover(
        &mut self,
        screen: &Screen,
        frame: &crate::flat::Frame,
        (held, look, cursor): (u32, [f32; 2], [f32; 2]),
        typed: &str,
    ) -> Result<bool> {
        let point = frame.point(cursor);
        let open = self.open_menus()?;
        let things = crate::eye::places(&mut self.world)?;
        let world = &self.world;
        let fits = |entity: Entity| {
            let inside = || {
                let path = above(world, &things, entity);
                path.iter().any(|parent| open.contains(parent))
            };
            usable(world, entity) && (open.is_empty() || inside())
        };
        let list: Vec<_> = screen.spots(point).filter(|widget| fits(widget.entity)).collect();
        let under = screen.widget(point, fits);
        let mut widgets = std::mem::take(&mut self.widgets);
        if widgets.cursor != cursor {
            (widgets.cursor, widgets.by_keys) = (cursor, false);
        }
        widgets.typed.push_str(typed);
        widgets.list = list;
        let shown = |entity| widgets.list.iter().any(|own| own.entity == entity);
        widgets.chosen = widgets.chosen.filter(|own| shown(*own));
        for entity in all::<Press>(&mut self.world)? {
            let asks = self.world.get::<Press>(entity).is_some_and(|press| press.choose);
            if asks
                && widgets.list.iter().any(|own| own.entity == entity)
                && let Some(mut press) = self.world.get_mut::<Press>(entity)
            {
                press.choose = false;
                (widgets.chosen, widgets.by_keys) = (Some(entity), true);
            }
        }
        let over = if widgets.by_keys { widgets.chosen } else { under };
        if !widgets.by_keys {
            widgets.chosen = over;
        }
        for entity in all::<Press>(&mut self.world)? {
            if let Some(mut press) = self.world.get_mut::<Press>(entity) {
                press.over = over == Some(entity);
            }
        }
        for entity in all::<Bar>(&mut self.world)? {
            if let Some(mut bar) = self.world.get_mut::<Bar>(entity) {
                bar.over = over == Some(entity);
            }
        }
        for entity in all::<Field>(&mut self.world)? {
            if let Some(mut field) = self.world.get_mut::<Field>(entity) {
                field.over = over == Some(entity);
            }
        }
        let held = if self.is_typing()? {
            held & (1 << Button::Click as u32)
        } else {
            held
        };
        let any = !widgets.list.is_empty();
        self.widgets = widgets;
        self.feed(held, look, cursor, frame);
        Ok(any)
    }

    pub fn wheel(&mut self, screen: &Screen, point: Vec2, lines: f32) -> Result<()> {
        if lines == 0.0 {
            return Ok(());
        }
        let world = &self.world;
        let rolls = |entity| world.get::<Rows>(entity).is_some_and(|rows| rows.shown > 0);
        if let Some(list) = screen.widget(point, rolls) {
            self.roll(list, if lines > 0.0 { -1 } else { 1 })?;
        }
        Ok(())
    }

    fn roll(&mut self, list: Entity, by: i32) -> Result<bool> {
        let Some(id) = self.world.get::<Thing>(list).map(|thing| thing.id) else {
            return Ok(false);
        };
        let mut query = self
            .world
            .query::<(&Thing, Option<&Sprite>, Option<&Text>), ()>()?;
        let found = query.on(&mut self.world)?;
        let count = found.iter().filter(|(thing, sprite, text)| {
            let hidden = sprite.map_or(text.is_some_and(|text| text.hidden), |sprite| sprite.hidden);
            thing.parent == id && !hidden
        });
        let count = count.count();
        let Some(mut rows) = self.world.get_mut::<Rows>(list) else {
            return Ok(false);
        };
        let last = rows.last(count);
        let old = rows.first.min(last);
        rows.first = old.saturating_add_signed(by).min(last);
        Ok(rows.first != old)
    }

    pub fn aim(&mut self, eye: &Eye, [x, y]: [f32; 2], [wide, high]: [u32; 2]) {
        let clicks = self.world.resource::<Controls>();
        if clicks.is_none_or(|controls| !controls.pressed(Button::Click)) {
            return;
        }
        let covered = self.widgets.chosen.is_some() && !self.widgets.by_keys;
        let aimed = if covered {
            None
        } else {
            let tall = (eye.angle * 0.5).tan();
            let side = tall * wide as f32 / high.max(1) as f32;
            let right = eye.forward.cross(Vec3::Y).normalize_or(Vec3::X);
            let up = right.cross(eye.forward).normalize_or(Vec3::Y);
            let way = eye.forward.normalize_or(Vec3::NEG_Z)
                + right * (x * 2.0 - 1.0) * side
                + up * (1.0 - y * 2.0) * tall;
            self.physics.aimed(eye.from, way)
        };
        if let Some(mut controls) = self.world.resource_mut::<Controls>() {
            controls.aimed = aimed;
        }
    }

    pub fn is_typing(&mut self) -> Result<bool> {
        let fields = all::<Field>(&mut self.world)?;
        Ok(fields
            .into_iter()
            .any(|entity| self.world.get::<Field>(entity).is_some_and(|field| field.active)))
    }

    pub fn has_menu(&mut self) -> Result<bool> {
        let menus = all::<Menu>(&mut self.world)?;
        let keyed = |menu: &Entity| self.world.get::<Menu>(*menu).is_some_and(|menu| menu.by_key);
        Ok(menus.iter().any(keyed))
    }

    fn open_menus(&mut self) -> Result<Vec<Entity>> {
        let menus = all::<Menu>(&mut self.world)?;
        let open = |menu: &Entity| self.world.get::<Menu>(*menu).is_some_and(|menu| menu.open);
        Ok(menus.into_iter().filter(open).collect())
    }

    pub fn is_paused(&mut self) -> Result<bool> {
        if self.world.resource::<Photo>().is_some_and(|photo| photo.frozen) {
            return Ok(true);
        }
        let menus = all::<Menu>(&mut self.world)?;
        let stops = |menu: Entity| {
            self.world
                .get::<Menu>(menu)
                .is_some_and(|menu| menu.open && menu.pauses)
        };
        Ok(menus.into_iter().any(stops))
    }

    pub(crate) fn use_widgets(&mut self) -> Result<()> {
        self.repeat_keys()?;
        let controls = self.world.resource::<Controls>().copied().unwrap_or_default();
        let mut widgets = std::mem::take(&mut self.widgets);
        self.walk(&mut widgets, &controls)?;
        let keys = widgets.by_keys;
        let button = if keys { Button::Accept } else { Button::Click };
        let (mut pressed, mut held) = (controls.pressed(button), controls.held(button));
        self.type_in(&mut widgets, pressed)?;
        if !keys && widgets.chosen.is_some() && !self.open_menus()?.is_empty() {
            pressed |= controls.pressed(Button::Accept);
            held |= controls.held(Button::Accept);
        }
        self.pull(&widgets, pressed, held)?;
        self.press(pressed, held)?;
        if controls.pressed(Button::Cancel) {
            self.toggle_menu()?;
        }
        self.widgets = widgets;
        Ok(())
    }

    fn wraps(&mut self) -> Result<bool> {
        let open = self.open_menus()?;
        let wraps = |menu: &Entity| self.world.get::<Menu>(*menu).is_some_and(|menu| menu.wraps);
        Ok(open.iter().any(wraps))
    }

    fn walk(&mut self, widgets: &mut Widgets, controls: &Controls) -> Result<()> {
        let ways = [
            (Button::Left, Vec2::NEG_X),
            (Button::Right, Vec2::X),
            (Button::Forward, Vec2::Y),
            (Button::Back, Vec2::NEG_Y),
        ];
        let Some((_, way)) = ways.into_iter().find(|(button, _)| controls.pressed(*button)) else {
            return Ok(());
        };
        if widgets.list.len() < 2 && !widgets.by_keys {
            return Ok(());
        }
        let slides = widgets.chosen.filter(|_| widgets.by_keys && way.x != 0.0);
        if let Some(mut bar) = slides.and_then(|chosen| self.world.get_mut::<Bar>(chosen)) {
            bar.nudge(way.x);
            return Ok(());
        }
        let wraps = way.y != 0.0 && self.wraps()?;
        let next = widgets.next(way);
        let next = next.or_else(|| widgets.farthest(way).filter(|_| wraps));
        widgets.by_keys = true;
        let list_of = |entity: Option<Entity>| {
            let parent = self.world.get::<Thing>(entity?)?.parent;
            Some(parent).filter(|parent| *parent != 0)
        };
        let place = |own: Option<Entity>| {
            let found = widgets.list.iter().find(|widget| Some(widget.entity) == own);
            found.map(|widget| widget.at)
        };
        let ahead = place(next)
            .zip(place(widgets.chosen))
            .is_some_and(|(next, own)| (next - own).dot(way) > 0.0);
        let list =
            list_of(widgets.chosen).filter(|list| way.y != 0.0 && !(ahead && list_of(next) == Some(*list)));
        if let Some(list) = list {
            let list = crate::eye::places(&mut self.world)?.get(&list).copied();
            let by = if way.y > 0.0 { -1 } else { 1 };
            let rolls = |list: &Entity| self.world.get::<Rows>(*list).is_some_and(|rows| rows.shown > 0);
            if let Some(list) = list.filter(rolls)
                && self.roll(list, by)?
            {
                return Ok(());
            }
        }
        widgets.chosen = next.or(widgets.chosen);
        Ok(())
    }

    fn type_in(&mut self, widgets: &mut Widgets, pressed: bool) -> Result<()> {
        let typed = std::mem::take(&mut widgets.typed);
        let mut told = Vec::new();
        for entity in all::<Field>(&mut self.world)? {
            let Some(mut words) = self.world.get::<Text>(entity).map(|text| text.words.clone()) else {
                continue;
            };
            let Some(mut field) = self.world.get_mut::<Field>(entity) else {
                continue;
            };
            let known = words.clone();
            field.done = false;
            field.take(&mut words, &typed);
            if field.done && !field.message.is_empty() {
                told.push(field.message.clone());
            }
            if pressed && !field.done {
                field.active = field.over;
            }
            if words != known
                && let Some(mut text) = self.world.get_mut::<Text>(entity)
            {
                text.words = words;
            }
        }
        self.hear(told);
        Ok(())
    }

    fn pull(&mut self, widgets: &Widgets, pressed: bool, held: bool) -> Result<()> {
        let (mut told, mut tuned, mut written) = (Vec::new(), Vec::new(), Vec::new());
        for entity in all::<Bar>(&mut self.world)? {
            let shows = self
                .world
                .get::<Bar>(entity)
                .map(|bar| bar.shows.clone())
                .unwrap_or_default();
            let (world, registry) = self.parts();
            let shown = (!shows.is_empty()).then(|| look_up(world, registry, &shows));
            let shown = shown.flatten().and_then(|value| value.as_f64());
            let mixed = world.resource::<Mix>().copied().unwrap_or_default();
            let Some(mut bar) = world.get_mut::<Bar>(entity) else {
                continue;
            };
            if !bar.changed && !bar.down {
                if let Some(shown) = shown {
                    bar.value = shown as f32;
                }
                if let Some(level) = { mixed }.of(bar.tunes) {
                    let span = bar.most - bar.least;
                    bar.value = bar.least + *level * span;
                }
            }
            if bar.slides {
                bar.down = held && (bar.down || (pressed && bar.over));
                let spot = widgets.list.iter().find(|widget| widget.entity == entity);
                if let Some(spot) = spot.filter(|_| bar.down && !widgets.by_keys) {
                    bar.set_share((spot.share - PULL) / (1.0 - PULL * 2.0));
                }
            }
            if std::mem::take(&mut bar.changed) {
                if !bar.message.is_empty() {
                    told.push(bar.message.clone());
                }
                tuned.push((bar.tunes, bar.share()));
                if !shows.is_empty() {
                    written.push((shows, bar.value));
                }
            }
        }
        if let Some(mut mix) = self.world.resource_mut::<Mix>() {
            for (tunes, share) in tuned {
                if let Some(level) = mix.of(tunes) {
                    *level = share;
                }
            }
        }
        let (world, registry) = self.parts();
        for (name, value) in written {
            let _ = write_back(world, registry, &name, value);
        }
        self.hear(told);
        Ok(())
    }

    fn hear(&mut self, told: Vec<String>) {
        if let Some(mut radio) = self.world.resource_mut::<Radio>() {
            radio.heard.extend(told);
        }
    }

    fn press(&mut self, pressed: bool, held: bool) -> Result<()> {
        let mut clicked = Vec::new();
        for entity in all::<Press>(&mut self.world)? {
            let Some(mut press) = self.world.get_mut::<Press>(entity) else {
                continue;
            };
            press.feel(pressed, held);
            if press.clicked {
                clicked.push(Clicked {
                    entity,
                    scene: press.scene.clone(),
                    message: press.message.clone(),
                    opens: press.opens.clone(),
                    closes: press.closes,
                    quits: press.quits,
                    saves: press.saves.clone(),
                    loads: press.loads.clone(),
                    rebinds: press.rebinds.clone(),
                });
            }
        }
        for click in clicked {
            if let Some(mut level) = self.world.resource_mut::<Level>() {
                if !click.scene.is_empty() {
                    level.next = click.scene;
                }
                level.quit |= click.quits;
            }
            if let Some(mut saves) = self.world.resource_mut::<Saves>() {
                if !click.saves.is_empty() {
                    saves.save(&click.saves);
                }
                if !click.loads.is_empty() {
                    saves.load(&click.loads);
                }
            }
            if !click.rebinds.is_empty()
                && let Some(mut binds) = self.world.resource_mut::<Binds>()
            {
                binds.wait_for(&click.rebinds);
            }
            if !click.message.is_empty() {
                self.hear(vec![click.message]);
            }
            if click.closes {
                let things = crate::eye::places(&mut self.world)?;
                for parent in above(&self.world, &things, click.entity) {
                    self.open(parent, false);
                }
            }
            if let Some(menu) = thing_named(&self.world, &click.opens).filter(|_| !click.opens.is_empty()) {
                self.open(menu, true);
            }
        }
        Ok(())
    }

    fn open(&mut self, menu: Entity, open: bool) {
        if let Some(mut menu) = self.world.get_mut::<Menu>(menu) {
            menu.open = open;
        }
    }

    fn toggle_menu(&mut self) -> Result<()> {
        let menus = all::<Menu>(&mut self.world)?;
        let find = |fits: fn(&Menu) -> bool| {
            let mut known = menus.iter().copied();
            known.find(|menu| self.world.get::<Menu>(*menu).is_some_and(&fits))
        };
        if let Some(open) = find(|menu| menu.open) {
            if self.world.get::<Menu>(open).is_some_and(|menu| menu.by_key) {
                self.open(open, false);
            }
        } else if let Some(closed) = find(|menu| menu.by_key) {
            self.open(closed, true);
        }
        Ok(())
    }

    pub fn answer(&mut self) -> Result<()> {
        let mut names = Vec::new();
        for entity in all::<Text>(&mut self.world)? {
            if let Some(text) = self.world.get::<Text>(entity) {
                names.extend(asked(&text.words).map(str::to_owned));
            }
        }
        let (world, registry) = self.parts();
        let mut answers = Answers::default();
        for name in names {
            if answers.of(&name).is_none()
                && let Some(value) = look_up(world, registry, &name).or_else(|| recalled(world, &name))
            {
                answers.names.push(name);
                answers.words.push(plain(&value));
            }
        }
        world.insert_resource(answers);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_short() {
        let shown = [7.0, 0.1 + 0.2, -0.0001, 2.5].map(|value| plain(&Value::from(value)));
        assert_eq!(shown, ["7", "0.3", "0", "2.5"]);
        assert_eq!(plain(&Value::from("hi")), "hi");
    }
}
