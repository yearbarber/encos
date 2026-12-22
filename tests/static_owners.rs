#![forbid(unsafe_code)]
use encos::prelude::*;
use frunk_core::indices::{Here, There};
#[derive(Debug)]
struct Health(usize);
struct Shield;
struct Wings;
registry!(Game = [Wings?, Health, Shield?]);

#[test]
fn argument_order_and_both_paths() {
    World::<Game>::run(|mut w| {
        let hero = w.spawn(hlist![Health(4)]);
        let bat = w.spawn(hlist![Wings, Health(6)]);
        let boss = w.spawn(hlist![Wings, Health(7), Shield]);
        let [a, b] = w.get_cross_mut::<Health>(&boss, &hero);
        a.0 -= 1;
        b.0 += 3;
        let [a, b] = w.get_cross_mut::<Health>(&bat, &boss);
        assert_eq!((a.0, b.0), (6, 6));
        let [a, b] = w.get_cross_mut::<Health>(&hero, &boss);
        assert_eq!((a.0, b.0), (7, 6));
        assert!(matches!(
            w.get_pair_mut::<Health>(&hero, &boss),
            Pair::Distinct(_, _)
        ));
        assert!(matches!(
            w.get_pair_mut::<Health>(&boss, &boss),
            Pair::Same(_)
        ));
    });
}

#[test]
fn matching_raw_schemas_keep_their_own_indices() {
    type Row = HList![u32];
    type Manual = HList![Row, Row];
    World::<Manual>::run(|mut w| {
        let first = w.spawn::<Row, Here>(hlist![5]);
        let second = w.spawn::<Row, There<Here>>(hlist![8]);
        let [b, a] = w.get_cross_mut::<u32>(&second, &first);
        *a += 1;
        *b -= 1;
        assert_eq!(*w.get::<u32>(&first), 6);
        assert_eq!(*w.get::<u32>(&second), 7);
    });
}

#[test]
fn groups_survive_reordering_slot_reuse_and_swaps() {
    World::<Game>::run(|mut w| {
        let doomed = w.spawn(hlist![Health(99)]);
        let mut team = w.spawn_batch([hlist![Health(1)], hlist![Health(2)], hlist![Health(3)]]);
        w.destroy(doomed);
        let replacement = w.spawn(hlist![Health(4)]);
        team.swap(0, 2);
        let [x, y, z] = w.get_group_mut::<Health>(&team);
        assert_eq!((x.0, y.0, z.0), (3, 2, 1));
        y.0 += 11;
        let [a, b, c] = w.get_distinct_mut::<Health>(team.each_mut());
        assert_eq!((a.0, b.0, c.0), (3, 13, 1));
        assert_eq!(w.destroy(replacement).head.0, 4);
        drop(team);
        assert_eq!(w.flush(), 3);
    });
}

#[test]
fn empty_and_zero_sized_groups_work() {
    World::<Game>::run(|mut w| {
        let empty = w.spawn_batch::<HList![Health], _, 0>([]);
        let [] = w.get_group_mut::<Health>(&empty);
        let team = w.spawn_batch([hlist![Wings, Health(1)], hlist![Wings, Health(2)]]);
        let [_, _] = w.get_group_mut::<Wings>(&team);
        let boss = w.spawn(hlist![Wings, Health(3), Shield]);
        let [_, _] = w.get_cross_mut::<Wings>(&team[0], &boss);
    });
}

#[test]
fn borrowed_data_crosses_tables() {
    type Borrowed<'t> = HList![HList![&'t str], HList![Shield, &'t str]];
    let words = ["first".to_owned(), "second".to_owned()];
    World::<Borrowed<'_>>::run(|mut w| {
        let a = w.spawn(hlist![words[0].as_str()]);
        let b = w.spawn(hlist![Shield, words[1].as_str()]);
        let [x, y] = w.get_cross_mut::<&str>(&a, &b);
        std::mem::swap(x, y);
        assert_eq!(*w.get::<&str>(&a), "second");
        assert_eq!(*w.get::<&str>(&b), "first");
    });
}

#[test]
fn the_existing_api_reborrows_named_mut_references() {
    type Table = HList![HList![Health]];
    fn f<'w>(w: &mut World<'w, Table>, a: &mut Entity<'w, Here>, b: &mut Entity<'w, Here>) {
        let [x, y] = w.get_distinct_mut::<Health>([a, b]);
        x.0 += y.0;
        assert_eq!(w.get::<Health>(a).0, 5);
    }
    World::<Table>::run(|mut w| {
        let [mut a, mut b] = w.spawn_batch([hlist![Health(2)], hlist![Health(3)]]);
        f(&mut w, &mut a, &mut b);
    });
}
