use encos::prelude::*;
use std::panic::{AssertUnwindSafe, catch_unwind};
struct Fragile(bool);
impl Drop for Fragile {
    fn drop(&mut self) {
        assert!(!self.0, "test destructor panic");
    }
}
registry!(Game {
    First: [Fragile],
    Middle: [usize],
    Last: []
});

#[test]
fn a_panicking_first_table_keeps_later_queues_visible() {
    World::<Game>::run(|mut w| {
        let first = w.spawn(hlist![Fragile(true)]);
        let last = w.spawn_nil();
        drop((first, last));
        assert!(catch_unwind(AssertUnwindSafe(|| w.flush())).is_err());
        assert_eq!(w.flush(), 1);
        assert_eq!(w.flush(), 0);
    });
}

#[test]
fn repeated_activation_and_empty_flushes() {
    World::<Game>::run(|mut w| {
        for count in 0usize..50 {
            let batch = w.spawn_batch_from_vec((0..count).map(|x| hlist![x]).collect());
            let entity = w.spawn_nil();
            assert_eq!(w.flush(), 0);
            drop(batch);
            assert_eq!(w.flush(), count);
            drop(entity);
            assert_eq!(w.flush(), 1);
            assert_eq!(w.flush(), 0);
        }
    });
}
