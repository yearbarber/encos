use encos::prelude::*;

type Actor = HList![i32];
type Tables = HList![Actor, HNil];
type Inspect = HList![Read<i32>];

#[test]
fn a_moved_row_matches_the_original_owner() {
    World::<Tables>::run(|mut w| {
        let a = w.spawn(hlist![10]);
        let b = w.spawn(hlist![20]);
        let c = w.spawn(hlist![30]);
        w.destroy(b);
        let d = w.spawn(hlist![40]);
        let mut seen = Vec::new();
        for (id, hlist_pat![value]) in w.query::<Actor, Inspect>().with_ids() {
            assert_eq!(id.matches(&a), *value == 10);
            assert_eq!(id.matches(&c), *value == 30);
            assert_eq!(id.matches(&d), *value == 40);
            seen.push(*value);
        }
        seen.sort();
        assert_eq!(seen, [10, 30, 40]);
    });
}

#[test]
fn switching_to_ids_partway_through_keeps_rows_aligned() {
    World::<Tables>::run(|mut w| {
        let a = w.spawn(hlist![1]);
        let b = w.spawn(hlist![2]);
        let mut q = w.query_mut::<Actor, HList![Write<i32>]>();
        *q.next().unwrap().head += 10;
        let mut rest = q.with_ids();
        let (id, row) = rest.next().unwrap();
        assert!(id.matches(&b));
        assert!(!id.matches(&a));
        *row.head += 20;
        assert!(rest.next().is_none());
        drop(rest);
        assert_eq!(w.destroy(a).head, 11);
        assert_eq!(w.destroy(b).head, 22);
    });
}

#[test]
fn empty_entities_still_have_distinct_identities() {
    World::<Tables>::run(|mut w| {
        let a = w.spawn_nil();
        let b = w.spawn_nil();
        let owners = w
            .query::<HNil, HNil>()
            .with_ids()
            .map(|(id, HNil)| (id.matches(&a), id.matches(&b)))
            .collect::<Vec<_>>();
        assert_eq!(owners, [(true, false), (false, true)]);
    });
}

#[test]
fn skipping_folding_and_switching_to_ids_keep_the_same_remaining_length() {
    World::<Tables>::run(|mut w| {
        let owners = w.spawn_batch_from_iter((0..11).map(|n| hlist![n]));
        let mut query = w.query::<Actor, Inspect>();
        assert_eq!(*query.nth(4).unwrap().head, 4);
        let mut rest = query.with_ids();
        assert_eq!(rest.len(), 6);
        let (key, row) = rest.nth(2).unwrap();
        assert!(key.matches(&owners[7]));
        assert_eq!(*row.head, 7);
        assert_eq!(rest.len(), 3);
        assert_eq!(rest.fold(0, |sum, (_, row)| sum + row.head), 27);
        let mut empty = w.query::<Actor, HNil>();
        assert!(empty.nth(3).is_some());
        assert_eq!(empty.fold(0, |n, _| n + 1), 7);
        let mut exhausted = w.query::<Actor, HNil>();
        assert!(exhausted.nth(usize::MAX).is_none());
        assert!(exhausted.next().is_none());
        assert_eq!(exhausted.with_ids().len(), 0);
    });
}
