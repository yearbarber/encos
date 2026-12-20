#![forbid(unsafe_code)]
use encos::prelude::*;
use frunk_core::indices::Here;
#[derive(Debug, PartialEq, Eq)]
struct X(usize);
#[derive(Debug, PartialEq, Eq)]
struct V(usize);
type Actor = HList![X, V];
type Stationary = HList![X];
type Tables = HList![Actor, Stationary, HNil];

#[test]
fn getters_infer_and_allow_explicit_hints() {
    World::<Tables>::run(|mut w| {
        let owner = w.spawn(hlist![X(3), V(5)]);
        let x: &X = w.get(&owner);
        assert_eq!(x, &X(3));
        let vx: &mut V = w.get_mut(&owner);
        vx.0 += 1;
        let x = Components::<Actor, Here, Here>::get::<X>(&w, &owner);
        assert_eq!(x, &X(3));
        let (new, v) = w.try_pluck::<V>(owner).unwrap();
        assert_eq!(v, V(6));
        assert_eq!(w.get::<X>(&new), &X(3));
        assert_eq!(w.flush(), 0);
    });
}

#[test]
fn row_counts_follow_partial_consumption_and_deferred_drops() {
    World::<Tables>::run(|mut w| {
        let owners: Vec<_> = (0..7).map(|i| w.spawn(hlist![X(i), V(i)])).collect();
        let mut it = w.query_mut::<Actor, request![&V, &mut X]>();
        assert_eq!(it.len(), 7);
        assert_eq!(it.size_hint(), (7, Some(7)));
        let first = it.next().unwrap();
        assert_eq!(it.len(), 6);
        first.tail.head.0 = 100;
        let r = it.nth(1).unwrap();
        assert_eq!(r.head.0, 2);
        assert_eq!(it.len(), 4);
        let mut identified = it.with_ids();
        for e in &owners[3..] {
            let (id, row) = identified.next().unwrap();
            assert!(id.matches(e));
            row.tail.head.0 += 1;
        }
        assert!(identified.next().is_none());
        drop(identified);
        assert_eq!(w.get::<X>(&owners[0]), &X(100));
        assert_eq!(w.get::<X>(&owners[6]), &X(7));
        let mut q = w.query::<Actor, request![&X]>();
        assert!(q.nth(usize::MAX).is_none());
        assert_eq!(q.len(), 0);
        assert_eq!(q.count(), 0);
        let mut q = w.query::<Actor, HNil>();
        q.next();
        assert_eq!(q.count(), 6);
        drop(owners);
        assert_eq!(w.query::<Actor, request![&X]>().len(), 7);
        assert_eq!(w.flush(), 7);
        assert_eq!(w.query_mut::<Actor, HNil>().count(), 0);
    });
}

#[test]
fn zero_length_empty_and_partially_reused_batches() {
    World::<Tables>::run(|mut w| {
        let no_rows: [Actor; 0] = [];
        let none = w.spawn_batch(no_rows);
        assert!(none.is_empty());
        let [a, b, c] = w.spawn_batch([HNil; 3]);
        assert_eq!(w.query::<HNil, HNil>().len(), 3);
        w.destroy(b);
        let d = w.spawn_nil();
        assert_eq!(w.query::<HNil, HNil>().count(), 3);
        let [first, second] = w.spawn_batch([hlist![X(7), V(8)], hlist![X(9), V(10)]]);
        w.destroy(first);
        let new = w.spawn_batch(std::array::from_fn::<_, 5, _>(|i| hlist![X(i), V(2 * i)]));
        assert_eq!(w.get::<V>(&second), &V(10));
        for (i, e) in new.iter().enumerate() {
            assert_eq!(w.get::<X>(e), &X(i));
            assert_eq!(w.get::<V>(e), &V(i * 2));
        }
        assert_eq!(w.query::<Actor, request![&X]>().len(), 6);
        drop((a, c, d, second, new));
        assert_eq!(w.flush(), 9);
    });
}

#[test]
fn replacement_preserves_order_while_an_exchange_can_reorder_rows() {
    World::<Tables>::run(|mut w| {
        let [a, b, c] = w.spawn_batch(std::array::from_fn(|i| hlist![X(i), V(3)]));
        assert_eq!(std::mem::replace(w.get_mut::<X>(&a), X(10)), X(0));
        assert_eq!(
            w.query::<Actor, request![&X]>()
                .map(|r| r.head.0)
                .collect::<Vec<_>>(),
            [10, 1, 2]
        );
        let (a, previous) = w.exchange::<Actor, HList![X]>(a, hlist![X(100)]);
        assert_eq!(previous.head, X(10));
        assert_eq!(
            w.query::<Actor, request![&X]>()
                .map(|r| r.head.0)
                .collect::<Vec<_>>(),
            [2, 1, 100]
        );
        assert_eq!(w.get::<X>(&a), &X(100));
        assert_eq!(w.get::<X>(&b), &X(1));
        assert_eq!(w.get::<X>(&c), &X(2));
    });
}
