use encos::prelude::Components;
use encos::world::Pluck;
use encos::world::{WorldViews, with_world};
use frunk_core::{HList, hlist, hlist::HNil};

#[derive(Debug, PartialEq)]
struct Position(i32);
#[derive(Debug, PartialEq)]
struct Velocity(i32);
#[derive(Debug, PartialEq)]
struct Name(String);

type Actor = HList![Position, Velocity, Name];
type Stationary = HList![Position, Name];
type Point = HList![Position];
type Tables = HList![Stationary, HNil, Actor, Point];

fn actor(i: i32) -> Actor {
    hlist![Position(i), Velocity(i + 100), Name(format!("actor {i}"))]
}

#[test]
fn removing_a_middle_row_repairs_the_moved_owner_and_keeps_columns_together() {
    with_world::<Tables, _, _>(|mut world| {
        let a = world.spawn(actor(1));
        let b = world.spawn(actor(2));
        let c = world.spawn(actor(3));

        assert_eq!(world.destroy(b), actor(2));
        let position: &Position = world.get(&c);
        let velocity: &Velocity = world.get(&c);
        assert_eq!((position.0, velocity.0), (3, 103));

        let d = world.spawn(actor(4));
        let velocity: &mut Velocity = world.get_mut(&d);
        velocity.0 += 5;

        assert_eq!(world.destroy(a), actor(1));
        assert_eq!(world.destroy(c), actor(3));
        assert_eq!(
            world.destroy(d),
            hlist![Position(4), Velocity(109), Name("actor 4".into())]
        );
    });
}

#[test]
fn removing_first_last_and_only_rows_allows_a_fresh_start() {
    with_world::<Tables, _, _>(|mut world| {
        for i in 0..128 {
            let a = world.spawn(actor(i));
            let b = world.spawn(actor(i + 1));
            let c = world.spawn(actor(i + 2));
            assert_eq!(world.destroy(a), actor(i));
            // C moved into A's row, so B is now last.
            assert_eq!(world.destroy(b), actor(i + 1));
            assert_eq!(world.destroy(c), actor(i + 2));
        }
    });
}

#[test]
fn pluck_to_empty_preserves_existing_owners_in_every_table() {
    with_world::<Tables, _, _>(|mut world| {
        let moving = world.spawn(actor(7));
        let other_actor = world.spawn(actor(8));
        let stationary = world.spawn(hlist![Position(9), Name("parked".into())]);
        let point = world.spawn(hlist![Position(10)]);
        let empty = world.spawn_nil();

        let (moving, velocity): (_, Velocity) = world.pluck(moving);
        assert_eq!(velocity, Velocity(107));
        let replacement = world.spawn(actor(11));
        let (moving, name): (_, Name) = world.pluck(moving);
        assert_eq!(name.0, "actor 7");
        let (moving, position): (_, Position) = world.pluck(moving);
        assert_eq!(position, Position(7));

        assert_eq!(world.destroy(empty), HNil);
        assert_eq!(world.destroy(moving), HNil);
        assert_eq!(world.destroy(point), hlist![Position(10)]);
        assert_eq!(
            world.destroy(stationary),
            hlist![Position(9), Name("parked".into())]
        );
        assert_eq!(world.destroy(other_actor), actor(8));
        assert_eq!(world.destroy(replacement), actor(11));
    });
}

#[test]
fn pluck_selects_the_requested_component_when_both_destinations_exist() {
    type Both = HList![Position, Velocity];
    type Choices = HList![Both, Point, HList![Velocity]];
    with_world::<Choices, _, _>(|mut world| {
        let a = world.spawn(hlist![Position(1), Velocity(2)]);
        let b = world.spawn(hlist![Position(3), Velocity(4)]);
        let (a, position): (_, Position) = world.pluck(a);
        let (b, velocity): (_, Velocity) = world.pluck(b);
        assert_eq!((position.0, velocity.0), (1, 4));
        assert_eq!(world.destroy(a), hlist![Velocity(2)]);
        assert_eq!(world.destroy(b), hlist![Position(3)]);
    });
}

#[test]
fn empty_registry_and_zero_column_rows_work() {
    assert_eq!(with_world::<HNil, _, _>(|_| 42), 42);
    with_world::<Tables, _, _>(|mut world| {
        let a = world.spawn_nil();
        let b = world.spawn(HNil);
        assert_eq!(world.view::<HNil>(&a), HNil);
        assert_eq!(world.destroy(a), HNil);
        let c = world.spawn_nil();
        assert_eq!(world.destroy(b), HNil);
        assert_eq!(world.destroy(c), HNil);
    });
}

#[test]
fn zero_sized_tags_and_overaligned_components_survive_growth_and_swaps() {
    struct Tag;
    #[repr(align(256))]
    struct Aligned(u32);
    type Tagged = HList![Tag, Aligned];
    with_world::<HList![Tagged], _, _>(|mut world| {
        let mut owners: Vec<_> = (0..257)
            .map(|i| (i, world.spawn(hlist![Tag, Aligned(i)])))
            .collect();
        while !owners.is_empty() {
            let (expected, entity) = owners.swap_remove(owners.len() / 3);
            let stored: &Aligned = world.get(&entity);
            assert!(std::ptr::from_ref(stored).is_aligned());
            assert_eq!(stored.0, expected);
            assert_eq!(world.destroy(entity).tail.head.0, expected);
        }
    });
}
