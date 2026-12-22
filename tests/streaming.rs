use encos::prelude::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

type Actor = HList![usize, String];
type Game = HList![Actor, HNil];

#[test]
fn mixed_fresh_and_recycled_slots_with_an_unknown_batch_length() {
    World::<Game>::run(|mut w| {
        let mut keep = vec![];
        let mut values = vec![];
        for turn in 0..50 {
            let range = 100 * turn..100 * turn + 50;
            let new = w.spawn_batch_from_iter(
                range
                    .clone()
                    .filter(|i| i % 3 != 0)
                    .map(|i| hlist![i, i.to_string()]),
            );
            values.extend(range.filter(|i| i % 3 != 0));
            keep.extend(new);
            for n in 0..30 {
                let i = (turn * 17 + n * 5) % keep.len();
                let e = keep.swap_remove(i);
                let value = values.swap_remove(i);
                if n % 2 == 0 {
                    assert_eq!(w.destroy(e).head, value);
                } else {
                    drop(e);
                }
            }
            assert_eq!(w.flush(), 15);
            assert_eq!(w.query::<Actor, HNil>().len(), keep.len());
            for (owner, value) in keep.iter().zip(&values) {
                let hlist_pat![id, name] = w.view::<request![&usize, &String]>(owner.as_ref());
                assert_eq!(id, value);
                assert_eq!(name, &id.to_string());
            }
        }
        let len = keep.len();
        drop(keep);
        assert_eq!(w.flush(), len);
        assert!(
            w.spawn_batch_from_iter(std::iter::empty::<Actor>())
                .is_empty()
        );
    });
}

#[test]
fn a_panicking_generator_queues_only_completed_rows() {
    World::<Game>::run(|mut w| {
        let a = w.spawn(hlist![1usize, String::from("kept")]);
        let result = catch_unwind(AssertUnwindSafe(|| {
            let _batch = w.spawn_batch_from_iter((0..32usize).map(|i| {
                assert_ne!(i, 11);
                hlist![i, i.to_string()]
            }));
        }));
        assert!(result.is_err());
        assert_eq!(w.query::<Actor, HNil>().count(), 12);
        assert_eq!(w.flush(), 11);
        assert_eq!(w.get::<String>(&a), "kept");
        let more = w.spawn_batch_from_iter((0..20usize).map(|i| hlist![i, i.to_string()]));
        assert_eq!(w.get::<usize>(&more[12]), &12);
        let empty = w.spawn_batch_from_iter([HNil; 3]);
        assert_eq!(empty.len(), 3);
    });
}
