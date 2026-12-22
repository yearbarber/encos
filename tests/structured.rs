#![forbid(unsafe_code)]
use encos::prelude::*;
use frunk_core::indices::{Here, There};
use std::{array, slice::GetDisjointMutError};

#[derive(Copy, Clone, Debug)]
struct Health(i32);
struct Power(i32);
struct Shield;
struct Wings;
registry!(Game = [Wings?, Health, Power, Shield?]);
type Ground = HList![Health, Power];
type Stats = request![&Power, &mut Health];
fn actor(n: i32) -> Ground {
    hlist![Health(n), Power(2 * n)]
}

#[test]
fn two_columns_work_with_the_same_or_different_owners() {
    World::<Game>::run(|mut w| {
        let [a, b, c] = w.spawn_batch([actor(3), actor(4), actor(5)]);
        w.destroy(b);
        let d = w.spawn(actor(6));
        let hlist_pat![p, mut h] = w.indexed_mut::<Ground, Stats>();
        h[&a].0 += p[&c].0;
        h[&d].0 += p[&d].0;
        let [me, other] = h.cells([&c, &c]);
        me.set(Health(22));
        assert_eq!(other.get().0, 22);
        let [x, y] = h.cells([&a, &d]);
        x.swap(y);
        assert_eq!(w.get::<Health>(&c).0, 22);
        assert_eq!(w.get::<Health>(&a).0, 18);
        assert_eq!(w.get::<Health>(&d).0, 13);
    });
}
#[test]
fn dropping_a_pivot_does_not_move_its_row() {
    World::<Game>::run(|mut w| {
        let [a, b] = w.spawn_batch([actor(1), actor(2)]);
        let hlist_pat![mut h] = w.indexed_mut::<Ground, request![&mut Health]>();
        let (me, mut rest) = h.focus(&a);
        drop(a);
        me.0 += 1;
        rest.next().unwrap().0 += me.0;
        assert!(rest.next().is_none());
        drop(rest);
        assert_eq!(w.flush(), 1);
        assert_eq!(w.get::<Health>(&b).0, 4);
    });
}
#[test]
fn every_pivot_and_unordered_pair() {
    World::<Game>::run(|mut w| {
        let team = w.spawn_batch([actor(0), actor(1), actor(2), actor(3), actor(4)]);
        let mut h = w.indexed_mut::<Ground, request![&mut Health]>().head;
        for (i, pivot) in team.iter().enumerate() {
            let (me, others) = h.focus(pivot);
            assert_eq!(me.0, i as i32);
            let seen = others.map(|x| x.0).collect::<Vec<_>>();
            assert_eq!(seen, (0..5).filter(|&j| j != i as i32).collect::<Vec<_>>());
        }
        let mut seen = vec![];
        h.for_each_pair(|x, y| seen.push((x.0, y.0)));
        assert_eq!(
            seen,
            (0..5)
                .flat_map(|x| (x + 1..5).map(move |y| (x, y)))
                .collect::<Vec<_>>()
        );
    });
}
#[test]
fn empty_single_and_zero_sized_columns() {
    World::<Game>::run(|mut w| {
        type Air = HList![Wings, Health, Power];
        type V = request![&mut Wings];
        w.indexed_mut::<Air, V>()
            .head
            .for_each_pair(|_, _| panic!());
        let a = w.spawn(hlist![Wings, Health(0), Power(0)]);
        let mut col = w.indexed_mut::<Air, V>().head;
        assert_eq!(col.focus(&a).1.count(), 0);
        col.for_each_pair(|_, _| panic!());
        let b = w.spawn(hlist![Wings, Health(1), Power(2)]);
        let mut col = w.indexed_mut::<Air, V>().head;
        let mut n = 0;
        col.for_each_pair(|_, _| n += 1);
        assert_eq!(n, 1);
        assert_ne!(a, b);
        assert_eq!(col.into_slice().len(), 2);
    });
}
#[test]
fn indexed_borrowed_data() {
    type Row<'a> = HList![&'a str];
    let text = String::from("sample");
    World::<HList![Row<'_>]>::run(|mut w| {
        let a = w.spawn(hlist![text.as_str()]);
        let col = w.indexed_mut::<Row<'_>, request![&&str]>().head;
        assert_eq!(col[&a], "sample");
    });
}
#[test]
fn across_supports_arbitrary_order_and_checked_or_proven_groups() {
    World::<Game>::run(|mut w| {
        let mut team = w.spawn_batch([actor(1), actor(2)]);
        let bat = w.spawn(hlist![Wings, Health(3), Power(0)]);
        let guard = w.spawn(hlist![Health(4), Power(0), Shield]);
        let boss = w.spawn(hlist![Wings, Health(5), Power(0), Shield]);
        let hlist_pat![g, [a, b], c, d] =
            w.across_mut::<Health>(hlist![&guard, &team, &bat, &boss]);
        assert_eq!((a.0, b.0, c.0, g.0, d.0), (1, 2, 3, 4, 5));
        b.0 += g.0;
        let hlist_pat![b, xs] = w.across_mut::<Health>(hlist![&boss, [&team[0], &team[0]]]);
        assert_eq!(b.0, 5);
        assert!(matches!(xs, Err(GetDisjointMutError::OverlappingIndices)));
        let hlist_pat![[x, y], b] = w.across_mut::<Health>(hlist![team.each_mut(), &bat]);
        x.0 += b.0;
        assert_eq!((x.0, y.0), (4, 6));
        let hlist_pat![ordered] = w.across_mut::<Health>(hlist![[&team[1], &team[0]]]);
        let [u, v] = ordered.unwrap();
        assert_eq!((u.0, v.0), (6, 4));
        let HNil = w.across_mut::<Health>(HNil);
    });
}
#[test]
fn raw_duplicate_tables_use_the_original_indices() {
    type Manual = HList![Ground, Ground];
    World::<Manual>::run(|mut w| {
        let first = w.spawn::<Ground, Here>(actor(5));
        let second = w.spawn::<Ground, There<Here>>(actor(8));
        let hlist_pat![b, a] = w.across_mut::<Health>(hlist![&second, &first]);
        a.0 += 1;
        b.0 -= 1;
        assert_eq!(w.get::<Health>(&first).0, 6);
        assert_eq!(w.get::<Health>(&second).0, 7);
    });
}
#[test]
fn borrowing_the_end_of_a_column_works_with_reused_slots() {
    World::<Game>::run(|mut w| {
        let [old, keep, old2] = w.spawn_batch([actor(7), actor(8), actor(9)]);
        w.destroy(old);
        w.destroy(old2);
        let (team, [x, y, z]) = w.spawn_with_mut::<Health>([actor(1), actor(2), actor(3)]);
        x.0 += 12;
        y.0 += 22;
        z.0 += 32;
        assert_eq!(team.each_ref().map(|e| w.get::<Health>(e).0), [13, 24, 35]);
        w.destroy(keep);
        assert_eq!(team.each_ref().map(|e| w.get::<Health>(e).0), [13, 24, 35]);
        let empty: [Ground; 0] = [];
        let ([], []) = w.spawn_with_mut::<Power>(empty);
    });
}

#[test]
fn repeated_cells_drop_each_value_once() {
    use std::cell::Cell;
    struct Count<'a>(&'a Cell<usize>);
    impl Drop for Count<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    let n = Cell::new(0);
    type A<'a> = HList![Count<'a>];
    World::<HList![A<'_>]>::run(|mut w| {
        let a = w.spawn(hlist![Count(&n)]);
        let mut c = w.indexed_mut::<A<'_>, request![&mut Count<'_>]>().head;
        let [x, y] = c.cells([&a, &a]);
        drop(x.replace(Count(&n)));
        y.set(Count(&n));
        assert_eq!(n.get(), 2);
        drop(a);
        assert_eq!(w.flush(), 1);
    });
    assert_eq!(n.get(), 3);
}

fn exercise<const N: usize>() {
    type Row = HList![usize];
    World::<HList![Row]>::run(|mut w| {
        let before = w.spawn_batch_from_vec((0..73usize).map(|i| hlist![i]).collect());
        let mut owners = w.spawn_batch(array::from_fn::<_, N, _>(|i| hlist![i + 100]));
        for e in before {
            w.destroy(e);
        }
        let mut seed = 1495u64;
        for pass in 0..24 {
            if pass == 1 {
                owners.reverse();
            }
            if pass > 1 {
                for j in (1..N).rev() {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    owners.swap(j, (seed as usize) % (j + 1));
                }
            }
            let expected = owners.each_ref().map(|e| *w.get::<usize>(e));
            let picked = w.get_many_mut::<usize>(owners.each_ref()).unwrap();
            for (i, item) in picked.into_iter().enumerate() {
                assert_eq!(*item, expected[i]);
                *item += i + 1;
            }
            let mut indexed = w.indexed_mut::<Row, request![&mut usize]>().head;
            let out = indexed.group(&owners);
            for (i, item) in out.into_iter().enumerate() {
                assert_eq!(*item, expected[i] + i + 1);
            }
            if N > 1 {
                let mut same = owners.each_ref();
                same[N - 1] = same[0];
                assert!(matches!(
                    w.get_many_mut::<usize>(same),
                    Err(GetDisjointMutError::OverlappingIndices)
                ));
            }
        }
        drop(owners);
        assert_eq!(w.flush(), N);
    });
}
#[test]
fn groups_follow_caller_order_after_compaction() {
    exercise::<0>();
    exercise::<1>();
    exercise::<2>();
    exercise::<32>();
    exercise::<63>();
    exercise::<64>();
    exercise::<65>();
    exercise::<128>();
    exercise::<256>();
}
#[test]
fn zero_sized_elements_still_check_indices() {
    struct Flag;
    World::<HList![HList![Flag]]>::run(|mut w| {
        let owners = w.spawn_batch(array::from_fn::<_, 80, _>(|_| hlist![Flag]));
        let _ = w.get_group_mut::<Flag>(&owners);
        let mut duplicates = owners.each_ref();
        duplicates[0] = duplicates[79];
        assert!(matches!(
            w.get_many_mut::<Flag>(duplicates),
            Err(GetDisjointMutError::OverlappingIndices)
        ));
    });
}
