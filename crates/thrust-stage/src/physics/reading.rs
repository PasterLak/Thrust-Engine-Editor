use super::{Form, Found, Key, State, colliders, layers};
use thrust_core::QuickMap;
use thrust_ecs::Entity;
use thrust_play::{Body, Collider, Figure, Look, Motion, Place, Shape, Sprite, Text, Thing, Tiles};

pub type Row<'a> = (
    Entity,
    &'a Place,
    &'a Body,
    Option<&'a Look>,
    Option<&'a Thing>,
    Option<&'a Sprite>,
    Option<&'a Tiles>,
    Option<&'a Text>,
);

pub type Loose<'a> = (
    Entity,
    &'a Place,
    &'a Collider,
    Option<&'a Look>,
    Option<&'a Thing>,
    Option<&'a Sprite>,
    Option<&'a Tiles>,
    Option<&'a Text>,
);

pub struct Reader {
    pub characters: QuickMap<Entity, Form>,
    pub shapes: QuickMap<Entity, Collider>,
    pub flat: bool,
    pub edition: u32,
    pub layers: layers::Layers,
    pub nested: bool,
}

impl Reader {
    pub fn read(&mut self, (entity, place, body, look, thing, sprite, tiles, text): Row) -> Found {
        self.nested |= thing.is_some_and(|thing| thing.parent != 0);
        let character = self.characters.get(&entity);
        let shape = look.map_or(Shape::Box, |look| look.shape);
        let model = look.filter(|_| shape == Shape::Model);
        let own = self.shapes.get(&entity).copied();
        let own = own.filter(|_| character.is_none() && (tiles.is_none() || look.is_some()));
        let form = match (look, tiles, sprite) {
            _ if let Some(form) = character => *form,
            _ if let Some(own) = &own => colliders::form(own, self.flat, look, sprite),
            (None, Some(_), _) => Form::Tiles,
            (None, None, Some(sprite)) => Form::Flat(sprite.figure),
            (None, None, None) if text.is_some() => Form::Flat(Figure::Square),
            _ => Form::Solid(shape),
        };
        let tiles = tiles.filter(|_| form == Form::Tiles);
        let map = tiles.map(|tiles| tiles.map.clone());
        Found {
            entity,
            key: Key {
                form,
                own,
                model: map
                    .or_else(|| model.map(|look| look.model.clone()))
                    .unwrap_or_default(),
                kinds: tiles.map(|tiles| tiles.kinds.clone()).unwrap_or_default(),
                size: place.scale,
                motion: if character.is_some() && body.motion == Motion::Free {
                    Motion::Carried
                } else {
                    body.motion
                },
                numbers: [body.density, body.friction, body.bounce, body.drag],
                weight: [body.mass, body.spin_drag],
                upright: body.upright || character.is_some(),
                trigger: body.trigger,
                one_way: body.one_way,
                layers: self.layers.of(body),
                edition: if model.is_some() { self.edition } else { 0 },
                away: false,
                pieces: Vec::new(),
            },
            state: State {
                place: (place.position, place.turn()),
                velocity: body.velocity,
                spin: body.spin,
            },
            shown: (place.position, place.rotation),
            nested: false,
            through: body.through,
            asleep: body.asleep,
            buoyancy: body.buoyancy,
        }
    }
}
