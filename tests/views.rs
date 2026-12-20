use encos::world::Pluck;
use encos::{
    access::{Read, Write},
    world::{WorldViews, with_world},
};
use frunk_core::{HList, hlist, hlist::HNil, hlist_pat};

#[derive(Debug, PartialEq)]
struct Position(i32);
#[derive(Debug, PartialEq)]
struct Velocity(i32);
#[derive(Debug, PartialEq)]
struct Sprite(i32);

type Actor = HList![Velocity, Sprite, Position];
type Ball = HList![Position, Velocity];
type Tables = HList![HNil, Actor, Ball, HList![Velocity, Position]];
type Movement = HList![Write<Position>, Read<Velocity>];
type Animation = HList![Read<Velocity>, Write<Sprite>];
type Speed = HList![Read<Velocity>];

fn actor() -> Actor {
    hlist![Velocity(3), Sprite(7), Position(10)]
}

#[test]
fn reordered_read_mixed_write_and_two_views_share_a_single_velocity() {
    with_world::<Tables, _, _>(|mut world| {
        let entity = world.spawn(actor());
        let hlist_pat![p, s] = world.view::<HList![Read<Position>, Read<Sprite>]>(&entity);
        assert_eq!((p.0, s.0), (10, 7));

        let hlist_pat![position, velocity] = world.view_mut::<Movement>(&entity);
        position.0 += velocity.0;

        let hlist_pat![movement, animation] =
            world.views_mut::<HList![Movement, Animation]>(&entity);
        let hlist_pat![position, v1] = movement;
        let hlist_pat![v2, sprite] = animation;
        assert!(std::ptr::eq(v1, v2));
        position.0 += v1.0;
        sprite.0 -= v2.0;
        assert_eq!(
            world.destroy(entity),
            hlist![Velocity(3), Sprite(4), Position(16)]
        );
    });
}

#[test]
fn one_view_and_a_one_item_request_list_agree() {
    with_world::<Tables, _, _>(|mut world| {
        let entity = world.spawn(actor());
        let hlist_pat![p, v] = world.view_mut::<Movement>(&entity);
        p.0 += v.0;
        let hlist_pat![single] = world.views_mut::<HList![Movement]>(&entity);
        let hlist_pat![p, v] = single;
        assert_eq!(p.0, 13);
        p.0 -= v.0;
        assert_eq!(world.destroy(entity), actor());
    });
}

#[test]
fn readers_before_and_after_writers_can_share_the_same_column() {
    type Requests = HList![Speed, Animation, HNil, Movement, Speed];
    with_world::<Tables, _, _>(|mut world| {
        let entity = world.spawn(actor());
        let hlist_pat![first, animation, HNil, movement, last] =
            world.views_mut::<Requests>(&entity);
        assert!(std::ptr::eq(first.head, animation.head));
        assert!(std::ptr::eq(first.head, movement.tail.head));
        assert!(std::ptr::eq(first.head, last.head));
        animation.tail.head.0 += first.head.0;
        movement.head.0 *= last.head.0;
        assert_eq!(
            world.destroy(entity),
            hlist![Velocity(3), Sprite(10), Position(30)]
        );
    });
}

#[test]
fn every_column_can_be_written_even_with_no_shared_columns_left() {
    type Requests = HList![
        HList![Write<Position>, Write<Velocity>],
        HList![Write<Sprite>]
    ];
    with_world::<Tables, _, _>(|mut world| {
        let entity = world.spawn(actor());
        let hlist_pat![motion, sprite] = world.views_mut::<Requests>(&entity);
        let hlist_pat![p, v] = motion;
        p.0 = 11;
        v.0 = 12;
        sprite.head.0 = 13;
        assert_eq!(
            world.destroy(entity),
            hlist![Velocity(12), Sprite(13), Position(11)]
        );
    });
}

#[test]
fn empty_views_preserve_the_requested_shape() {
    with_world::<Tables, _, _>(|mut world| {
        let empty = world.spawn_nil();
        let full = world.spawn(actor());
        assert_eq!(world.views_mut::<HNil>(&full), HNil);
        assert_eq!(world.view_mut::<HNil>(&empty), HNil);
        assert_eq!(
            world.views_mut::<HList![HNil, HNil]>(&empty),
            hlist![HNil, HNil]
        );
        assert_eq!(world.views_mut::<HList![HNil]>(&full), hlist![HNil]);
        assert_eq!(world.destroy(full), actor());
    });
}

#[test]
fn a_view_works_in_both_layouts_and_after_a_migration() {
    with_world::<Tables, _, _>(|mut world| {
        let actor = world.spawn(actor());
        let ball = world.spawn(hlist![Position(5), Velocity(2)]);
        let hlist_pat![p, v] = world.view_mut::<Movement>(&actor);
        p.0 += v.0;
        let hlist_pat![p, v] = world.view_mut::<Movement>(&ball);
        p.0 += v.0;
        let (moved, sprite): (_, Sprite) = world.pluck(actor);
        assert_eq!(sprite, Sprite(7));
        let hlist_pat![p, v] = world.view_mut::<Movement>(&moved);
        p.0 += v.0;
        assert_eq!(world.destroy(moved), hlist![Velocity(3), Position(16)]);
        assert_eq!(world.destroy(ball), hlist![Position(7), Velocity(2)]);
    });
}

#[test]
fn borrowed_data_can_be_read_and_updated_without_a_static_lifetime() {
    let name = String::from("blue");
    let mut total = 8_usize;
    type Row<'a> = HList![&'a str, &'a mut usize];
    type Update<'a> = HList![Write<&'a mut usize>, Read<&'a str>];
    with_world::<HList![Row<'_>], _, _>(|mut world| {
        let e = world.spawn(hlist![name.as_str(), &mut total]);
        let hlist_pat![update, check] =
            world.views_mut::<HList![Update<'_>, HList![Read<&str>]]>(&e);
        assert!(std::ptr::eq(update.tail.head, check.head));
        **update.head += check.head.len();
    });
    assert_eq!(total, 12);
}

#[test]
fn scoped_workers_can_receive_split_items_without_the_world_or_owner() {
    with_world::<Tables, _, _>(|mut world| {
        let entity = world.spawn(actor());
        let hlist_pat![motion, animation] = world.views_mut::<HList![Movement, Animation]>(&entity);
        std::thread::scope(|scope| {
            scope.spawn(move || motion.head.0 += motion.tail.head.0);
            scope.spawn(move || animation.tail.head.0 *= animation.head.0);
        });
        assert_eq!(
            world.destroy(entity),
            hlist![Velocity(3), Sprite(21), Position(13)]
        );
    });
}

#[test]
fn eight_readers_infer_a_single_shared_pool() {
    type Eight = HList![Speed, Speed, Speed, Speed, Speed, Speed, Speed, Speed];
    with_world::<Tables, _, _>(|mut world| {
        let e = world.spawn(actor());
        let hlist_pat![a, b, c, d, e, f, g, h] = world.views_mut::<Eight>(&e);
        for reference in [b.head, c.head, d.head, e.head, f.head, g.head, h.head] {
            assert!(std::ptr::eq(a.head, reference));
        }
    });
}
