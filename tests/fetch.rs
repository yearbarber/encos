#![forbid(unsafe_code)]
use encos::prelude::*;
use frunk_core::indices::{Here, There};
use std::slice::GetDisjointMutError;

struct Health(i32);
struct Shield;
struct Armor;
registry!(Game = [Shield?, Health, Armor?]);

#[test]
fn the_same_or_different_table_selects_the_result() {
    World::<Game>::run(|mut w| {
        let mut hero = w.spawn(hlist![Health(8)]);
        let rival = w.spawn(hlist![Health(7)]);
        let boss = w.spawn(hlist![Shield, Health(20), Armor]);
        let guard = w.spawn(hlist![Health(1), Armor]);
        let [a, b]: [&mut Health; 2] = w.fetch_mut((&boss, &guard));
        a.0 -= 1;
        b.0 += 3;
        let [a, b] = w.fetch_mut::<Health>((&guard, &boss));
        assert_eq!((a.0, b.0), (4, 19));
        let [a, b] = w.fetch_mut::<Health>((&mut hero, &guard));
        a.0 += b.0;
        let [a, b] = w.fetch_mut::<Health>((&mut hero, &rival));
        a.0 += 1;
        b.0 -= 1;
        let item: &mut Health = w.fetch_mut(&hero);
        assert_eq!(item.0, 13);
        let same: Pair<&mut Health> = w.fetch_mut((&hero, &hero));
        assert!(matches!(same, Pair::Same(_)));
        let pair: Pair<&mut Health> = w.fetch_mut((&hero, &rival));
        let Pair::Distinct(x, y) = pair else { panic!() };
        assert_eq!((x.0, y.0), (13, 6));
    });
}

#[test]
fn references_are_checked_but_an_array_of_owners_is_unique() {
    World::<Game>::run(|mut w| {
        let mut team = w.spawn_batch([hlist![Health(1)], hlist![Health(2)], hlist![Health(3)]]);
        let [a, b, c] = w.fetch_mut::<Health>(&team);
        a.0 += b.0 + c.0;
        let [a, b, c] = w.fetch_mut::<Health>(team.each_mut());
        assert_eq!((a.0, b.0, c.0), (6, 2, 3));
        assert!(matches!(
            w.fetch_mut::<Health>([&team[1], &team[1]]),
            Err(GetDisjointMutError::OverlappingIndices)
        ));
        let [x, y] = w.fetch_mut::<Health>([&team[1], &team[0]]).unwrap();
        assert_eq!((x.0, y.0), (2, 6));
        let empty = w.spawn_batch::<HList![Health], _, 0>([]);
        let [] = w.fetch_mut::<Health>(&empty);
    });
}

#[test]
fn borrowed_components_zsts_and_explicit_table_indices() {
    let words = [String::from("hello"), String::from("world")];
    type S<'t> = HList![&'t str, Shield];
    type T<'t> = HList![S<'t>, S<'t>];
    World::<T<'_>>::run(|mut w| {
        let x = w.spawn::<S<'_>, Here>(hlist![words[0].as_str(), Shield]);
        let y = w.spawn::<S<'_>, There<Here>>(hlist![words[1].as_str(), Shield]);
        let [a, b] = w.fetch_mut::<&str>((&x, &y));
        std::mem::swap(a, b);
        assert_eq!(*w.get::<&str>(&x), "world");
        let [_, _] = w.fetch_mut::<Shield>((&x, &y));
        let Pair::Same(_) = w.fetch_mut::<Shield>((&y, &y)) else {
            panic!()
        };
    });
}

#[test]
fn a_named_reborrow_survives_an_update_and_table_compaction() {
    type T = HList![HList![Health]];
    fn transfer<'w>(w: &mut World<'w, T>, a: &mut Entity<'w, Here>, b: &Entity<'w, Here>) {
        let [x, y] = w.fetch_mut::<Health>((a.reborrow(), b));
        x.0 += y.0;
        assert_eq!(w.get::<Health>(a).0, 7);
    }
    World::<T>::run(|mut w| {
        let [d, b, mut a] =
            w.spawn_batch([hlist![Health(0)], hlist![Health(5)], hlist![Health(2)]]);
        w.destroy(d);
        let replacement = w.spawn(hlist![Health(17)]);
        transfer(&mut w, &mut a, &b);
        assert_eq!(w.get::<Health>(&replacement).0, 17);
    });
}

#[test]
fn named_mutable_owners_can_be_used_on_either_side_more_than_once() {
    type Player = HList![Health];
    type T = HList![Player];
    fn trade<'w>(w: &mut World<'w, T>, a: &mut Entity<'w, Here>, b: &mut Entity<'w, Here>) {
        for _ in 0..3 {
            let [x, y] = w.fetch_mut::<Health>((a.reborrow(), &b));
            x.0 += 1;
            y.0 -= 1;
            let [x, y] = w.fetch_mut::<Health>((&a, b.reborrow()));
            x.0 += 1;
            y.0 -= 1;
        }
        let [x, y] = w.fetch_mut::<Health>([a.reborrow(), b.reborrow()]);
        assert_eq!((x.0, y.0), (8, 4));
        let [x, y] = w.get_distinct_mut::<Health>([a, b]);
        std::mem::swap(x, y);
        assert_eq!(w.get::<Health>(&a).0, 4);
        w.view_mut::<request![&mut Health]>(&b).head.0 += 2;
        let [x, y] = w.fetch_mut::<Health>((a.reborrow(), b.as_ref()));
        assert_eq!((x.0, y.0), (4, 10));
        assert!(matches!(w.fetch_mut::<Health>((&a, &a)), Pair::Same(_)));
        let mut hp = w.indexed_mut::<Player, request![&mut Health]>().head;
        hp[&a].0 += hp[&b].0;
        assert_eq!(hp[a.reborrow()].0, 14);
        assert_eq!(w.get::<Health>(&a).0, 14);
        assert_eq!(w.get::<Health>(&b).0, 10);
    }
    World::<T>::run(|mut w| {
        let [mut a, mut b] = w.spawn_batch([hlist![Health(2)], hlist![Health(10)]]);
        trade(&mut w, &mut a, &mut b);
        assert_eq!(w.destroy(a).head.0, 14);
        assert_eq!(w.destroy(b).head.0, 10);
        assert_eq!(w.flush(), 0);
    });
}
