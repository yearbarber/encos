use encos::prelude::*;

#[derive(PartialEq, Debug)]
struct Health(i32);
struct Speed(i32);
struct Tag;
type Base = HList![Health];
type Moving = HList![Speed, Health];
type Named = HList![Health, String, Tag];
type Tables = HList![Named, Base, Moving];

#[test]
fn insert_then_pluck_preserves_both_neighbors_and_the_recycled_slot() {
    World::<Tables>::run(|mut w| {
        let a = w.spawn(hlist![Health(1)]);
        let b = w.spawn(hlist![Health(2)]);
        let c = w.spawn(hlist![Speed(3), Health(3)]);
        let a = w.insert::<Moving>(a, Speed(7));
        let d = w.spawn(hlist![Health(4)]);
        assert_eq!(w.flush(), 0);
        let (a, s) = w.pluck::<Speed>(a);
        assert_eq!(s.0, 7);
        assert_eq!(w.flush(), 0);
        for (e, value) in [(&a, 1), (&b, 2), (&d, 4)] {
            assert_eq!(w.get::<Health>(e).0, value);
        }
        assert_eq!(w.get::<Health>(&c).0, 3);
        drop(c);
        assert_eq!(w.flush(), 1);
    });
}

#[test]
fn exchange_moves_directly_and_reorders_the_added_bundle() {
    World::<HList![Moving, Named]>::run(|mut w| {
        let e = w.spawn(hlist![Speed(8), Health(9)]);
        let (e, old) = w.exchange::<Named, HList![Speed]>(e, hlist![Tag, String::from("hero")]);
        assert_eq!(old.head.0, 8);
        assert_eq!(w.get::<String>(&e), "hero");
        let (e, old) = w.exchange::<Moving, HList![Tag, String]>(e, hlist![Speed(12)]);
        assert_eq!(old.tail.head, "hero");
        assert_eq!(w.get::<Speed>(&e).0, 12);
        assert_eq!(w.get::<Health>(&e).0, 9);
        assert_eq!(w.flush(), 0);
        drop(e);
        assert_eq!(w.flush(), 1);
    });
}

#[test]
fn exchange_within_one_table_can_replace_a_value() {
    World::<Tables>::run(|mut w| {
        let a = w.spawn(hlist![Health(20)]);
        let b = w.spawn(hlist![Health(30)]);
        let (a, old) = w.exchange::<Base, Base>(a, hlist![Health(4)]);
        assert_eq!(old.head.0, 20);
        assert_eq!(w.flush(), 0);
        assert_eq!(w.destroy(a).head.0, 4);
        assert_eq!(w.destroy(b).head.0, 30);
    });
}

#[test]
fn transfer_after_a_swap_rejects_repeated_owners_and_preserves_order() {
    World::<Tables>::run(|mut w| {
        let a = w.spawn(hlist![Health(10)]);
        let b = w.spawn(hlist![Health(20)]);
        let c = w.spawn(hlist![Health(30)]);
        let _ = w.destroy(b);
        assert!(w.get_many_mut::<Health>([&a, &a]).is_err());
        let [from, to] = w.get_many_mut::<Health>([&c, &a]).unwrap();
        from.0 -= 7;
        to.0 += 7;
        assert_eq!(w.get::<Health>(&a).0, 17);
        assert_eq!(w.get::<Health>(&c).0, 23);
    });
}
