//! Blocks: objects kept together under a name, apart from the drawing.
//!
//! A block is a copy of the objects it was made of, each as it was drawn,
//! on the layer it was on and with what it had of its own, and a base
//! point: the point of them that is put on the point given when the block
//! is put into a drawing. Nothing in it is moved to make the base point
//! the origin, since taking it away from every coordinate would round
//! each of them; the parts are where they were drawn, and the base point
//! says where that is.
//!
//! The parts are copies. The objects the block was made of stay in the
//! drawing and can be changed or deleted without the block changing, and
//! a dimension, a hatch or a leader in a block is as it stood when the
//! block was made: what it was attached to is not in the block.
//!
//! A block is put into a drawing as one object, `Entity::Insert`, which
//! is the block and the point its base point is put on. The parts are
//! not copied into the drawing: they are worked out where they are
//! wanted (`Block::placed`), each moved the way `move` moves an object
//! from the base point to that point, so that the base point lands on
//! it to the last bit and every other point of the block is as far from
//! it as it is from the base point.
//!
//! A block can be put in turned, by an angle about the point it is put
//! at. The parts are then moved as above and turned as `rotate` turns
//! objects about that point by that angle (`array::turned`), so that an
//! inserted block taken apart is, to the last bit, what the block put
//! in unturned, taken apart and rotated would be. The base point is the
//! centre of the turn and stays on the point.

use crate::array;
use crate::drawing::Entity;
use crate::geom::Point;
use crate::props::Own;
use crate::select;

/// The longest name a block can have, in characters: as long as a name
/// can be in the kind of DXF `save` writes.
pub const NAME_MAX: usize = 31;

/// One object of a block.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub entity: Entity,
    /// The layer it is on, by its place in the layers of the drawing.
    pub layer: usize,
    /// What it has of its own in place of what its layer gives it.
    pub own: Own,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub name: String,
    /// The point of the parts that goes on the point the block is put at.
    pub base: Point,
    /// The objects it is made of, in the order they were drawn. There is
    /// one at least.
    pub parts: Vec<Part>,
}

impl Block {
    /// The parts where they are when the block is put at `at`, turned
    /// by `angle` degrees: each moved so that the base point comes to
    /// lie on `at` and then, for an angle other than 0, turned about
    /// `at` the way `rotate` turns it; on its layer and with what it has
    /// of its own.
    pub fn placed(&self, at: Point, angle: f64) -> Vec<Part> {
        let moved: Vec<Entity> = self.parts.iter().map(|part| select::moved(&part.entity, self.base, at)).collect();
        let there = if angle == 0.0 { moved } else { array::turned(&moved, at, angle) };
        there.into_iter().zip(&self.parts).map(|(entity, part)| Part { entity, layer: part.layer, own: part.own }).collect()
    }
}

/// The angle an inserted block keeps for one it is given: the number
/// itself, so that the block is turned by the very angle `rotate` would
/// be given, and 0 for any number of whole turns, which leave it as it
/// is.
pub fn turn(angle: f64) -> f64 {
    if angle.rem_euclid(360.0) == 0.0 { 0.0 } else { angle }
}

/// Why `name` cannot be the name of a block, if it cannot.
pub fn name_fault(name: &str) -> Option<String> {
    let count = name.chars().count();
    if count > NAME_MAX {
        return Some(format!("\"{name}\" has {count} characters; the name of a block has at most {NAME_MAX}."));
    }
    match name.chars().find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))) {
        Some(bad) => Some(format!("The name of a block is made of letters, digits, - _ and . only; \"{name}\" has \"{bad}\" in it.")),
        None if name.is_empty() => Some("A block needs a name.".to_string()),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_named_as_a_layer_is_and_may_be_longer() {
        for name in ["BOLT", "m8", "Door-900_left.2", "0", &"x".repeat(31)] {
            assert_eq!(name_fault(name), None, "{name}");
        }
        assert_eq!(name_fault(""), Some("A block needs a name.".to_string()));
        assert_eq!(
            name_fault("M8 BOLT"),
            Some("The name of a block is made of letters, digits, - _ and . only; \"M8 BOLT\" has \" \" in it.".to_string())
        );
        assert_eq!(
            name_fault("10,20"),
            Some("The name of a block is made of letters, digits, - _ and . only; \"10,20\" has \",\" in it.".to_string())
        );
        let long = "x".repeat(32);
        assert_eq!(name_fault(&long), Some(format!("\"{long}\" has 32 characters; the name of a block has at most 31.")));
    }
}
