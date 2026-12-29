//! What Bevy's reflection does with the types that user code stores.
#![cfg(all(test, feature = "reflect"))]

use bevy::reflect::PartialReflect;
use ghx_grid::cartesian::direction::CartesianDirection;
use ghx_grid::grid::CellIndex;
use ghx_grid::hex::axial_position::AxialPosition;
use ghx_grid::hex::direction::HexDirection;
use ghx_grid::position::{CellPosition, GridDelta};

/// A Bevy scene contains `4` instead of `(4)`, because `CellIndex` reflects `Serialize` and
/// `Deserialize`, and is `serde(transparent)`.
#[cfg(feature = "serde")]
#[test]
fn a_scene_contains_an_index_as_a_number() {
    use std::any::TypeId;

    use bevy::reflect::{ReflectDeserialize, ReflectSerialize, TypeRegistry};
    use serde::de::value::{Error, UsizeDeserializer};
    use serde::Deserialize;

    let mut registry = TypeRegistry::new();
    registry.register::<CellIndex>();
    let index = TypeId::of::<CellIndex>();
    assert!(registry.get_type_data::<ReflectSerialize>(index).is_some());
    assert!(registry
        .get_type_data::<ReflectDeserialize>(index)
        .is_some());

    // JSON would not show the difference: it writes `4` in both cases.
    let number = UsizeDeserializer::<Error>::new(4);
    assert_eq!(CellIndex::deserialize(number), Ok(CellIndex::new(4)));
}

#[test]
fn cells_and_directions_can_be_the_keys_of_a_reflected_map() {
    /// Bevy panics when it loads a map whose keys have no hash.
    fn check(key: &dyn PartialReflect) {
        assert!(key.reflect_hash().is_some(), "{key:?}");
    }
    check(&CellIndex::new(4));
    check(&CellPosition::new(1, 2, 3));
    check(&GridDelta::new(1, 2, 3));
    check(&AxialPosition::new(1, 2, 3));
    check(&CartesianDirection::XForward);
    check(&HexDirection::Side0);
}
