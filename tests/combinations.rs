use encos::prelude::*;

struct Position(i32);
struct Velocity(i32);
struct Health(u32);

registry_all!(All, [Position, Velocity, Health]);
registry!(Game = [Velocity?, Position]);
registry_all!(Empty, []);

type Moving = HList![Velocity, Position];
type Still = HList![Position];

const _: () = assert!(matching_count!(All, [], with [], without []) == 8);
const _: () = assert!(matching_count!(All, [&Position], with [], without []) == 4);
const _: () = assert!(matching_count!(All, [&Position, &Velocity], with [], without [Health]) == 1);
const _: () = assert!(matching_count!(Game, [], with [], without []) == 2);
const _: () = assert!(matching_count!(Empty, [], with [], without []) == 1);

#[test]
fn subset_registry() {
    World::<All>::run(|mut world| {
        let a = world.spawn_nil();
        let b = world.spawn(hlist![Position(0)]);
        let c = world.spawn(hlist![Velocity(1)]);
        let d = world.spawn(hlist![Position(1), Velocity(2)]);
        let e = world.spawn(hlist![Health(10)]);
        let f = world.spawn(hlist![Position(4), Health(10)]);
        let g = world.spawn(hlist![Velocity(1), Health(10)]);
        let h = world.spawn(hlist![Position(2), Velocity(3), Health(10)]);

        for_matching_mut!(world, All, [&mut Position, &Velocity], with [], without [], optional Health, |row, hp| {
            let hlist_pat![pos, vel] = row;
            pos.0 += vel.0;
            if let Some(hp) = hp { pos.0 += hp.0 as i32; }
        });
        assert_eq!(world.get::<Position>(&d).0, 3);
        assert_eq!(world.get::<Position>(&h).0, 15);
        let (h, v) = world.pluck::<Velocity>(h);
        let h = world.insert::<HList![Position, Velocity, Health]>(h, v);
        assert_eq!(world.get::<Position>(&h).0, 15);
        drop((a, b, c, d, e, f, g, h));
        assert_eq!(world.flush(), 8);
    });
}

#[test]
fn required_component_keeps_its_position() {
    World::<Game>::run(|mut world| {
        let ball = world.spawn(hlist![Velocity(3), Position(2)]);
        for_tables_mut!(world, [Moving, Still], request![&mut Position], |r| {
            r.head.0 += 1;
        });
        let (ball, v) = world.pluck::<Velocity>(ball);
        let ball = world.insert::<Moving>(ball, v);
        assert_eq!(world.get::<Position>(&ball).0, 3);
    });
    World::<Empty>::run(|mut w| {
        let e = w.spawn_nil();
        w.destroy(e);
    });
}

#[test]
fn optionals_define_bit_positions_and_required_components_do_not() {
    struct A;
    struct B;
    struct C;
    registry!(Mixed = [A?, B, C?,]);
    type Expected = HList![HList![B], HList![A, B], HList![B, C], HList![A, B, C]];
    let _: std::marker::PhantomData<Expected> = std::marker::PhantomData::<Mixed>;

    registry!(Fixed = [A, B, C]);
    type OneLayout = HList![HList![A, B, C]];
    let _: std::marker::PhantomData<OneLayout> = std::marker::PhantomData::<Fixed>;
    registry_all!(Everything, [A, B, C,]);
    const _: () = assert!(matching_count!(Everything, [], with[A], without[C]) == 2);
    const _: () = assert!(matching_count!(Everything, [], with [], without [A, B, C]) == 1);
    const _: () = assert!(matching_count!(Mixed, [], with [], without [B]) == 0);
}

#[test]
fn every_single_component_removal_has_a_destination_in_the_full_set() {
    World::<All>::run(|mut w| {
        let [a, b, c] = w.spawn_batch(std::array::from_fn(|_| {
            hlist![Position(7), Velocity(5), Health(11)]
        }));
        let (a, _) = w.pluck::<Position>(a);
        let (b, _) = w.pluck::<Velocity>(b);
        let (c, _) = w.pluck::<Health>(c);
        assert_eq!(w.get::<Velocity>(&a).0, 5);
        assert_eq!(w.get::<Health>(&b).0, 11);
        assert_eq!(w.get::<Position>(&c).0, 7);
        let (a, _) = w.pluck::<Velocity>(a);
        let (b, _) = w.pluck::<Health>(b);
        let (c, _) = w.pluck::<Position>(c);
        let (a, _) = w.pluck::<Health>(a);
        let (b, _) = w.pluck::<Position>(b);
        let (c, _) = w.pluck::<Velocity>(c);
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_ne!(b, c);
        assert_eq!(w.query::<HNil, HNil>().len(), 3);
        drop((a, b, c));
        assert_eq!(w.flush(), 3);
    });
}

#[test]
fn helper_names_do_not_hide_components_or_table_aliases() {
    struct OneComponent;
    struct OneColumn;
    registry_all!(Generated, [OneComponent, OneColumn]);
    registry!(Named {
        OneTable: [OneColumn]
    });
    World::<Generated>::run(|mut w| {
        let e = w.spawn(hlist![OneComponent, OneColumn]);
        w.destroy(e);
    });
    World::<Named>::run(|mut w| {
        let e = w.spawn(hlist![OneColumn]);
        w.destroy(e);
    });
}
