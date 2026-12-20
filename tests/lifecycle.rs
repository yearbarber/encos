use encos::world::Pluck;
use encos::{
    access::{Read, Write},
    world::{WorldViews, with_world},
};
use frunk_core::{HList, hlist};
use std::{
    cell::Cell,
    panic::{AssertUnwindSafe, catch_unwind},
};

struct Counted<'a>(&'a Cell<usize>);

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

#[test]
fn destroy_transfers_the_row_to_the_caller() {
    let drops = Cell::new(0);
    let row = with_world::<HList![HList![Counted<'_>, String]], _, _>(|mut world| {
        let e = world.spawn(hlist![Counted(&drops), String::from("owned")]);
        world.destroy(e)
    });
    assert_eq!(row.tail.head, "owned");
    assert_eq!(drops.get(), 0);
    drop(row);
    assert_eq!(drops.get(), 1);
}

#[test]
fn a_live_view_survives_the_end_of_the_owner_scope() {
    let drops = Cell::new(0);
    with_world::<HList![HList![Counted<'_>, i32]], _, _>(|mut world| {
        let view = {
            let owner = world.spawn(hlist![Counted(&drops), 3]);
            world.view_mut::<HList![Write<i32>]>(&owner)
        };
        *view.head += 1;
        assert_eq!(*view.head, 4);
        assert_eq!(drops.get(), 0);
    });
    assert_eq!(drops.get(), 1);
}

#[test]
fn pluck_moves_each_non_copy_component_exactly_once() {
    struct Label<'a>(Counted<'a>);
    type Source<'a> = HList![Label<'a>, Counted<'a>];
    type Target<'a> = HList![Label<'a>];
    let extracted = Cell::new(0);
    let retained = Cell::new(0);
    with_world::<HList![Source<'_>, Target<'_>], _, _>(|mut world| {
        let e = world.spawn(hlist![Label(Counted(&retained)), Counted(&extracted)]);
        let (next, item): (_, Counted<'_>) = world.pluck(e);
        assert_eq!((extracted.get(), retained.get()), (0, 0));
        drop(item);
        assert_eq!((extracted.get(), retained.get()), (1, 0));
        let Label(label) = world.destroy(next).head;
        drop(label);
    });
    assert_eq!((extracted.get(), retained.get()), (1, 1));
}

#[test]
fn world_teardown_cleans_up_rows_even_if_owners_are_forgotten() {
    let drops = Cell::new(0);
    with_world::<HList![HList![Counted<'_>]], _, _>(|mut world| {
        for _ in 0..128 {
            let _owner = world.spawn(hlist![Counted(&drops)]);
        }
        // Safe Rust permits skipping an owner's destructor.
        let _forgotten = std::mem::ManuallyDrop::new(world.spawn(hlist![Counted(&drops)]));
        assert_eq!(drops.get(), 0);
    });
    assert_eq!(drops.get(), 129);
}

#[cfg(panic = "unwind")]
mod unwind {
    use super::*;

    struct PanicOnDrop;

    impl Drop for PanicOnDrop {
        fn drop(&mut self) {
            panic!("intentional component panic");
        }
    }

    #[test]
    fn a_panicking_removed_row_leaves_its_neighbor_usable() {
        type Row<'a> = HList![Option<PanicOnDrop>, Counted<'a>, String];
        let drops = Cell::new(0);
        with_world::<HList![Row<'_>], _, _>(|mut world| {
            let a = world.spawn(hlist![Some(PanicOnDrop), Counted(&drops), "bad".to_owned()]);
            let b = world.spawn(hlist![None, Counted(&drops), "kept".to_owned()]);
            let row = world.destroy(a);
            let result = catch_unwind(AssertUnwindSafe(|| drop(row)));
            assert!(result.is_err());
            assert_eq!(drops.get(), 1);
            assert_eq!(world.view::<HList![Read<String>]>(&b).head, "kept");
            let c = world.spawn(hlist![None, Counted(&drops), "new".to_owned()]);
            assert_eq!(world.destroy(b).tail.tail.head, "kept");
            assert_eq!(world.destroy(c).tail.tail.head, "new");
        });
        assert_eq!(drops.get(), 3);
    }

    #[test]
    fn a_panicking_extracted_component_leaves_both_tables_usable() {
        type Source = HList![Option<PanicOnDrop>, i32];
        with_world::<HList![Source, HList![i32]], _, _>(|mut world| {
            let a = world.spawn(hlist![Some(PanicOnDrop), 10]);
            let b = world.spawn(hlist![None, 20]);
            let (moved, removed): (_, Option<PanicOnDrop>) = world.pluck(a);
            assert!(catch_unwind(|| drop(removed)).is_err());
            assert_eq!(world.destroy(b).tail.head, 20);
            assert_eq!(world.destroy(moved).head, 10);
        });
    }

    #[test]
    fn unwinding_the_world_closure_drops_every_component() {
        let drops = Cell::new(0);
        let result = catch_unwind(AssertUnwindSafe(|| {
            with_world::<HList![HList![Counted<'_>]], _, _>(|mut world| {
                let _owners: Vec<_> = (0..32)
                    .map(|_| world.spawn(hlist![Counted(&drops)]))
                    .collect();
                panic!("intentional system panic");
            });
        }));
        assert!(result.is_err());
        assert_eq!(drops.get(), 32);
    }
}
