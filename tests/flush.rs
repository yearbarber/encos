use encos::world::Pluck;
use encos::{
    access::{Read, Write},
    world::WorldViews,
    world::with_world,
};
use frunk_core::{HList, hlist, hlist::HNil};
use std::{
    cell::Cell,
    panic::{AssertUnwindSafe, catch_unwind},
};
struct Count<'a>(&'a Cell<usize>);
impl Drop for Count<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}
struct Panics(bool);
impl Drop for Panics {
    fn drop(&mut self) {
        if self.0 {
            panic!("deliberate unwind")
        }
    }
}
type Both<'a> = HList![Count<'a>, i32];
type Tables<'a> = HList![HNil, Both<'a>, HList![Count<'a>], HList![i32]];
#[test]
fn dropped_under_view() {
    let n = Cell::new(0);
    with_world::<Tables<'_>, _, _>(|mut w| {
        let e = w.spawn(hlist![Count(&n), 9i32]);
        let p = w.view_mut::<HList![Write<i32>]>(&e);
        drop(e);
        assert_eq!(n.get(), 0);
        *p.head += 4;
        assert_eq!(*p.head, 13);
        assert_eq!(w.flush(), 1);
        assert_eq!(n.get(), 1);
        assert_eq!(w.flush(), 0);
    });
    assert_eq!(n.get(), 1);
}
#[test]
fn explicit_avoids_deferred_removal() {
    let n = Cell::new(0);
    with_world::<Tables<'_>, _, _>(|mut w| {
        for _ in 0..10000 {
            let e = w.spawn(hlist![Count(&n), 2i32]);
            let val = w.destroy(e);
            assert_eq!(w.flush(), 0);
            let b = w.spawn(hlist![Count(&n), 3i32]);
            assert_eq!(w.flush(), 0);
            assert_eq!(w.destroy(b).tail.head, 3);
            drop(val);
        }
    });
    assert_eq!(n.get(), 20000);
}
#[test]
fn migrate_disarms_source() {
    let n = Cell::new(0);
    with_world::<Tables<'_>, _, _>(|mut w| {
        let e = w.spawn(hlist![Count(&n), 12i32]);
        let (e, _): (_, i32) = w.pluck(e);
        let replacement = w.spawn(hlist![Count(&n), 99i32]);
        assert_eq!(w.flush(), 0);
        drop(e);
        assert_eq!(w.flush(), 1);
        assert_eq!(n.get(), 1);
        assert_eq!(w.destroy(replacement).tail.head, 99);
        assert_eq!(w.flush(), 0);
    });
    assert_eq!(n.get(), 2);
}
#[test]
fn pending_slot_is_moved() {
    let n = Cell::new(0);
    with_world::<Tables<'_>, _, _>(|mut w| {
        let a = w.spawn(hlist![Count(&n), 1i32]);
        let b = w.spawn(hlist![Count(&n), 2i32]);
        let c = w.spawn(hlist![Count(&n), 3i32]);
        drop(c);
        drop(w.destroy(a));
        let d = w.spawn(hlist![Count(&n), 4i32]);
        assert_eq!(w.flush(), 1);
        assert_eq!(n.get(), 2);
        assert_eq!(*w.view::<HList![Read<i32>]>(&d).head, 4);
        assert_eq!(w.destroy(b).tail.head, 2);
        assert_eq!(w.destroy(d).tail.head, 4);
    });
    assert_eq!(n.get(), 4);
}
#[test]
fn queues_with_equal_ids() {
    let n = Cell::new(0);
    with_world::<Tables<'_>, _, _>(|mut w| {
        let a = w.spawn(hlist![Count(&n), 1i32]);
        let b = w.spawn(hlist![Count(&n)]);
        let c = w.spawn_nil();
        let d = w.spawn(hlist![4i32]);
        drop(b);
        drop(c);
        drop(d);
        assert_eq!(w.flush(), 3);
        assert_eq!(n.get(), 1);
        drop(a);
        assert_eq!(w.flush(), 1);
        assert_eq!(n.get(), 2);
    });
}
#[test]
fn preserve_pending_during_panic() {
    let n = Cell::new(0);
    with_world::<HList![HList![Panics, Count<'_>, u32]], _, _>(|mut w| {
        let a = w.spawn(hlist![Panics(true), Count(&n), 1u32]);
        let b = w.spawn(hlist![Panics(false), Count(&n), 2u32]);
        let c = w.spawn(hlist![Panics(false), Count(&n), 3u32]);
        drop(b);
        drop(a);
        assert!(catch_unwind(AssertUnwindSafe(|| w.flush())).is_err());
        assert_eq!(n.get(), 1);
        assert_eq!(w.flush(), 1);
        assert_eq!(n.get(), 2);
        assert_eq!(w.destroy(c).tail.tail.head, 3);
        assert_eq!(w.flush(), 0);
    });
    assert_eq!(n.get(), 3);
}

#[test]
fn a_fully_queued_table_still_drops_one_row_at_a_time_when_it_needs_to() {
    let drops = Cell::new(0);
    type Row<'a> = HList![Panics, Count<'a>, u32];
    with_world::<HList![Row<'_>], _, _>(|mut w| {
        let first = w.spawn(hlist![Panics(false), Count(&drops), 1u32]);
        let second = w.spawn(hlist![Panics(true), Count(&drops), 2u32]);
        let third = w.spawn(hlist![Panics(false), Count(&drops), 3u32]);
        drop(first);
        drop(second);
        drop(third);
        assert!(catch_unwind(AssertUnwindSafe(|| w.flush())).is_err());
        assert_eq!(drops.get(), 2);
        let new = w.spawn(hlist![Panics(false), Count(&drops), 4u32]);
        assert_eq!(w.flush(), 1);
        assert_eq!(drops.get(), 3);
        assert_eq!(w.flush(), 0);
        drop(w.destroy(new));
        assert_eq!(drops.get(), 4);
    });
}
#[test]
fn world_before_owner() {
    let n = Cell::new(0);
    with_world::<Tables<'_>, _, _>(|mut w| {
        let a = w.spawn(hlist![Count(&n), 3i32]);
        drop(w);
        assert_eq!(n.get(), 1);
        drop(a);
    });
    assert_eq!(n.get(), 1);
}
#[test]
fn many_owners_deferred() {
    let n = Cell::new(0);
    with_world::<Tables<'_>, _, _>(|mut w| {
        for it in 0..200 {
            let es = (0..1000)
                .map(|i| w.spawn(hlist![Count(&n), i]))
                .collect::<Vec<_>>();
            for (i, e) in es.into_iter().enumerate() {
                if i % 5 == 0 {
                    assert_eq!(w.destroy(e).tail.head, i as i32);
                } else {
                    drop(e);
                }
            }
            assert_eq!(w.flush(), 800);
            assert_eq!(n.get(), (it + 1) * 1000);
        }
    });
}

#[test]
fn the_empty_registry_has_no_work() {
    with_world::<HNil, _, _>(|mut w| assert_eq!(w.flush(), 0));
}
