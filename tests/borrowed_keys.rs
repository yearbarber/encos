#![forbid(unsafe_code)]
use encos::prelude::*;
use std::{collections::HashSet, mem, slice::GetDisjointMutError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hp(i32);
struct Armor;
type Actor = HList![Hp];
type Game = HList![Actor, HList![Hp, Armor]];
type WriteHp = request![&mut Hp];

#[test]
fn keys_follow_compaction_queue_drain_and_slot_reuse() {
    World::<Game>::run(|mut w| {
        let [removed, queued, a, b] = w.spawn_batch([1, 2, 3, 4].map(|n| hlist![Hp(n)]));
        let (x, y) = (a.as_ref(), EntityRef::from(&b));
        assert_eq!(mem::size_of_val(&x), mem::size_of::<usize>());
        assert!(x.matches(&a));
        assert_ne!(x, y);
        assert_ne!(x, w.spawn(hlist![Hp(3), Armor]).as_ref());
        w.destroy(removed);
        drop(queued);
        assert_eq!(w.flush(), 2);
        let others = w.spawn_batch([5, 6].map(|n| hlist![Hp(n)]));
        assert_eq!(w.get::<Hp>(x), &Hp(3));
        assert_eq!(w.view::<request![&Hp]>(y).head, &Hp(4));
        w.view_mut::<WriteHp>(x).head.0 += 1;
        w.views_mut::<HList![WriteHp]>(y).head.head.0 += 2;
        assert_eq!(w.get::<Hp>(&a), &Hp(4));
        assert_eq!(w.get::<Hp>(&b), &Hp(6));
        let keys = [x, y, others[0].as_ref(), others[1].as_ref()];
        let query: HashSet<_> = w
            .query::<Actor, HNil>()
            .with_ids()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(query, HashSet::from(keys));
        for (id, hlist_pat![hp]) in w.query::<Actor, request![&Hp]>().with_ids() {
            assert!(std::ptr::eq(w.get::<Hp>(id), hp));
        }
        assert_eq!(w.destroy(a).head, Hp(4));
    });
}

#[test]
fn shared_keys_can_coincide_and_different_tables_stay_distinct() {
    World::<Game>::run(|mut w| {
        let [mut a, b] = w.spawn_batch([hlist![Hp(7)], hlist![Hp(9)]]);
        let boss = w.spawn(hlist![Hp(11), Armor]);
        let y = b.as_ref();
        let z = boss.as_ref();
        let [p, q] = w.fetch_mut::<Hp>((&mut a, y));
        p.0 += q.0;
        let x = a.as_ref();
        assert_ne!(x, z);
        assert!(matches!(w.fetch_mut::<Hp>((y, &b)), Pair::Same(Hp(9))));
        assert!(matches!(w.get_pair_mut::<Hp>(&a, x), Pair::Same(Hp(16))));
        assert!(matches!(w.fetch_mut::<Hp>((x, y)), Pair::Distinct(..)));
        let [hero, enemy] = w.fetch_mut::<Hp>((x, z));
        assert_eq!((hero.0, enemy.0), (16, 11));
        let [enemy, hero] = w.get_cross_mut::<Hp>(z, &a);
        assert_eq!((hero.0, enemy.0), (16, 11));
        let duplicate = x;
        assert_eq!(
            w.get_many_mut::<Hp>([x, duplicate]).unwrap_err(),
            GetDisjointMutError::OverlappingIndices
        );
        assert!(w.fetch_mut::<Hp>([x, x]).is_err());
        let [p, q] = w.fetch_mut::<Hp>([y, x]).unwrap();
        assert_eq!((p.0, q.0), (9, 16));
        w.fetch_mut::<Hp>(y).0 -= 1;
        let hlist_pat![enemy, group] = w.across_mut::<Hp>(hlist![z, [x, y]]);
        let [p, q] = group.unwrap();
        assert_eq!((p.0, q.0, enemy.0), (16, 8, 11));
    });
}

#[test]
fn lookups_finish_borrowing_the_key_before_returning_the_component() {
    World::<Game>::run(|mut w| {
        let [a, b] = w.spawn_batch([hlist![Hp(10)], hlist![Hp(20)]]);
        let values = [a.as_ref(), b.as_ref()];
        let mut hp = w.indexed_mut::<Actor, WriteHp>().head;
        hp[values[0]].0 += hp[values[1]].0;
        let [one, same] = hp.cells([values[0]; 2]);
        one.set(Hp(same.get().0 + 1));
        let (me, mut others) = hp.focus(values[0]);
        drop(a);
        others.next().unwrap().0 += me.0;
        assert_eq!(w.flush(), 1);
        let v = w.get_mut::<Hp>(b.as_ref());
        drop(b);
        assert_eq!(v.0, 51);
        assert_eq!(w.flush(), 1);
    });
}

#[test]
fn iterating_over_targets_doesnt_require_copying_them_out() {
    World::<Game>::run(|mut w| {
        let [a, b] = w.spawn_batch([hlist![Hp(2)], hlist![Hp(3)]]);
        let owners = [&a, &b];
        let keys = [a.as_ref(), b.as_ref()];
        for (owner, key) in owners.iter().zip(&keys) {
            let Pair::Same(hp) = w.fetch_mut::<Hp>((owner, key)) else {
                panic!("both refer to the same entity")
            };
            hp.0 += 2;
        }
        let hp = w.indexed_mut::<Actor, WriteHp>().head;
        assert_eq!(owners.iter().map(|e| hp[e].0).sum::<i32>(), 9);
        assert_eq!(keys.iter().map(|e| hp[e].0).sum::<i32>(), 9);
    });
}

#[test]
fn workers_can_read_keys_without_sharing_the_destroy_queue() {
    World::<Game>::run(|mut w| {
        let a = w.spawn(hlist![Hp(5)]);
        let key = a.as_ref();
        let mut hp = w.indexed_mut::<Actor, WriteHp>().head;
        std::thread::scope(|s| {
            s.spawn(move || hp[key].0 += 2);
        });
        assert_eq!(w.destroy(a).head, Hp(7));
    });
}

#[test]
fn a_resolved_row_works_across_columns_until_the_next_layout_change() {
    type Stats = HList![Hp, i32];
    World::<HList![Stats]>::run(|mut w| {
        let [gone, a, b] = w.spawn_batch([1, 2, 3].map(|i| hlist![Hp(i), 10 * i]));
        w.destroy(gone);
        let hlist_pat![power, mut hp] = w.indexed_mut::<Stats, request![&i32, &mut Hp]>();
        let x = power.resolve(&a);
        let y = hp.resolve(b.as_ref());
        assert_eq!(mem::size_of_val(&x), mem::size_of::<usize>());
        hp[x].0 += power[y];
        hp[y].0 += power[x];
        assert!(matches!(hp.get_pair_mut(x, a.as_ref()), Pair::Same(Hp(32))));
        assert!(matches!(
            hp.get_pair_mut(x, y),
            Pair::Distinct(Hp(32), Hp(23))
        ));
        assert!(hp.get_many_mut([x, x]).is_err());
        let [p, q] = hp.get_many_mut([y, x]).unwrap();
        assert_eq!((p.0, q.0), (23, 32));
        drop(b);
        let [p, q] = hp.cells([x, y]);
        p.swap(q);
        let (me, mut others) = hp.focus(x);
        me.0 += others.next().unwrap().0;
        assert_eq!(w.flush(), 1);
        assert_eq!(w.destroy(a).head, Hp(55));
    });
}

#[test]
fn either_owner_can_be_exclusive() {
    World::<Game>::run(|mut w| {
        let [mut a, mut b] = w.spawn_batch([hlist![Hp(5)], hlist![Hp(10)]]);
        let [x, y] = w.fetch_mut::<Hp>((a.as_ref(), &mut b));
        x.0 += y.0;
        let [y, x] = w.fetch_mut::<Hp>((&b, &mut a));
        y.0 += x.0;
        let [x, y] = w.fetch_mut::<Hp>((&mut a, &mut b));
        assert_eq!((x.0, y.0), (15, 25));
    });
}

#[test]
fn a_list_of_cells_can_repeat_targets_and_hold_non_copy_components() {
    type Name = HList![String];
    World::<HList![Name]>::run(|mut w| {
        let [a, b] = w.spawn_batch(["alice", "bob"].map(|s| hlist![s.to_owned()]));
        let names = w
            .indexed_mut::<Name, request![&mut String]>()
            .head
            .into_cells();
        let ops: Vec<_> = [&a, &b, &a].map(|e| &names[e.as_ref()]).into();
        assert!(std::ptr::eq(ops[0], ops[2]));
        assert_eq!(ops[0].replace(String::from("ann")), "alice");
        ops[2].swap(ops[1]);
        assert_eq!(w.destroy(a).head, "bob");
        assert_eq!(w.destroy(b).head, "ann");
    });
}
