use encos::prelude::*;

#[derive(Debug)]
struct Health(i32);
struct Shield;
struct Flying;
registry!(Game = [Shield?, Health, Flying?]);

#[test]
fn comparisons_use_live_slots_and_the_table() {
    World::<Game>::run(|mut w| {
        let [first, other, last] =
            w.spawn_batch([hlist![Health(0)], hlist![Health(1)], hlist![Health(2)]]);
        let armored = w.spawn(hlist![Shield, Health(0)]);
        let alias = &first;
        assert_eq!(alias, &first);
        assert_ne!(first, other);
        assert_ne!(first, armored);
        assert_ne!(armored, first);

        w.destroy(first);
        let new = w.spawn(hlist![Health(3)]);
        assert_ne!(last, new);
        assert_ne!(armored, new);

        for (id, hlist_pat![hp]) in w.query::<HList![Health], request![&Health]>().with_ids() {
            assert_eq!(id.matches(&other), hp.0 == 1);
            assert_eq!(id.matches(&last), hp.0 == 2);
            assert_eq!(id.matches(&new), hp.0 == 3);
        }
    });
}

#[test]
fn one_borrow_for_self_and_two_in_argument_order_otherwise() {
    World::<Game>::run(|mut w| {
        let [a, b, c] = w.spawn_batch([hlist![Health(1)], hlist![Health(2)], hlist![Health(3)]]);
        let owners = [&a, &b, &c];
        for (i, x) in owners.iter().copied().enumerate() {
            for (j, y) in owners.iter().copied().enumerate() {
                assert_eq!(x == y, i == j);
                match w.get_pair_mut::<Health>(x, y) {
                    Pair::Same(h) => {
                        assert_eq!(i, j);
                        h.0 += 1;
                    }
                    Pair::Distinct(u, v) => {
                        assert_ne!(i, j);
                        u.0 += 10;
                        v.0 -= 1;
                    }
                }
            }
        }
        assert_eq!(owners.map(|e| w.get::<Health>(e).0), [20, 21, 22]);
        assert!(w.get_many_mut::<Health>([&a, &a]).is_err());
    });
}

#[test]
fn distinct_tables_can_both_have_slot_zero() {
    World::<Game>::run(|mut w| {
        let ground = w.spawn(hlist![Health(7)]);
        let air = w.spawn(hlist![Health(19), Flying]);
        let shield = w.spawn(hlist![Shield, Health(11), Flying]);
        let Pair::Distinct(a, b) = w.get_pair_mut::<Health>(&ground, &shield) else {
            panic!()
        };
        assert_eq!((a.0, b.0), (7, 11));
        b.0 *= 3;
        let Pair::Distinct(a, b) = w.get_pair_mut::<Health>(&shield, &air) else {
            panic!()
        };
        assert_eq!((a.0, b.0), (33, 19));
        b.0 -= 3;
        let Pair::Distinct(a, b) = w.get_pair_mut::<Health>(&air, &ground) else {
            panic!()
        };
        assert_eq!((a.0, b.0), (16, 7));
        let Pair::Same(h) = w.get_pair_mut::<Health>(&shield, &shield) else {
            panic!()
        };
        assert_eq!(h.0, 33);
    });
}

#[test]
fn exclusive_owners_work_after_a_swap_and_slot_reuse() {
    World::<Game>::run(|mut w| {
        let [a, mut b, mut c] =
            w.spawn_batch([hlist![Health(1)], hlist![Health(2)], hlist![Health(3)]]);
        drop(a);
        assert_eq!(w.flush(), 1);
        let mut d = w.spawn(hlist![Health(4)]);
        let [x, y, z] = w.get_distinct_mut::<Health>([&mut d, &mut c, &mut b]);
        x.0 += 10;
        y.0 += 20;
        z.0 += 30;
        assert_eq!(w.destroy(b).head.0, 32);
        assert_eq!(w.destroy(c).head.0, 23);
        assert_eq!(w.destroy(d).head.0, 14);
    });
}

#[test]
fn migration_and_reuse_do_not_confuse_new_owners() {
    World::<Game>::run(|mut w| {
        let a = w.spawn(hlist![Shield, Health(1)]);
        let (a, _) = w.pluck::<Shield>(a);
        let b = w.spawn(hlist![Shield, Health(2)]);
        assert_ne!(a, b);
        let Pair::Distinct(x, y) = w.get_pair_mut::<Health>(&b, &a) else {
            panic!()
        };
        assert_eq!((x.0, y.0), (2, 1));
        let (b, _) = w.pluck::<Shield>(b);
        assert_ne!(a, b);
        let Pair::Distinct(x, y) = w.get_pair_mut::<Health>(&a, &b) else {
            panic!()
        };
        assert_eq!((x.0, y.0), (1, 2));
    });
}

#[test]
fn zero_sized_columns_still_have_separate_rows() {
    World::<Game>::run(|mut w| {
        let [mut a, mut b] = w.spawn_batch([hlist![Health(0), Flying], hlist![Health(0), Flying]]);
        assert_ne!(a, b);
        assert!(matches!(
            w.get_pair_mut::<Flying>(&a, &b),
            Pair::Distinct(_, _)
        ));
        assert!(matches!(w.get_pair_mut::<Flying>(&a, &a), Pair::Same(_)));
        let [_, _] = w.get_distinct_mut::<Flying>([&mut a, &mut b]);
    });
}

#[test]
fn no_static_bound_on_columns() {
    type Tables<'c> = HList![HList![&'c str], HList![Shield, &'c str]];
    let words = [String::from("a"), String::from("b")];
    World::<Tables<'_>>::run(|mut w| {
        let a = w.spawn(hlist![words[0].as_str()]);
        let b = w.spawn(hlist![Shield, words[1].as_str()]);
        let Pair::Distinct(x, y) = w.get_pair_mut::<&str>(&a, &b) else {
            panic!()
        };
        std::mem::swap(x, y);
        assert_eq!(*w.get::<&str>(&a), "b");
        assert_eq!(*w.get::<&str>(&b), "a");
    });
}
