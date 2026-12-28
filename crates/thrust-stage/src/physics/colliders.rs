use super::{Form, Key, Solid, pose, shape};
use rapier3d::prelude::ColliderBuilder;
use thrust_play::{Collider, Figure, Look, Place, Shape, Sprite};

pub fn form(own: &Collider, flat: bool, look: Option<&Look>, sprite: Option<&Sprite>) -> Form {
    if flat {
        return Form::Flat(match own.shape {
            Shape::Ball => Figure::Circle,
            Shape::Cone => Figure::Triangle,
            Shape::Model => sprite.map_or(Figure::Square, |sprite| sprite.figure),
            _ => Figure::Square,
        });
    }
    Form::Solid(match own.shape {
        Shape::Model => look.map_or(Shape::Box, |look| look.shape),
        other => other,
    })
}

pub fn place(own: &Collider, flat: bool) -> Place {
    let mut place = Place {
        position: own.offset,
        rotation: own.rotation,
        scale: own.size,
    };
    if flat {
        place.position.z = 0.0;
        (place.rotation.x, place.rotation.y) = (0.0, 0.0);
    }
    place
}

pub fn build(key: &Key, solid: Option<&Solid>) -> Option<ColliderBuilder> {
    let Some(own) = &key.own else {
        return shape(key, solid);
    };
    let own = place(own, key.form.is_flat());
    let scaled = Key {
        size: key.size * own.scale,
        ..key.clone()
    };
    let mut made = shape(&scaled, solid)?;
    made.position = pose((own.position * key.size, own.turn())) * made.position;
    Some(made)
}
