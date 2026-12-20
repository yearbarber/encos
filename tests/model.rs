//! Compare public lookups with values stored alongside owners, independent of row order.
use encos::world::Pluck;
use encos::{
    access::{Read, Write},
    world::{WorldViews, with_world},
};
use frunk_core::{HList, hlist, hlist_pat};

type Moving = HList![i64, i32, u64];
type Stopped = HList![i64, u64];
type Tables = HList![Stopped, Moving];
type Update = HList![HList![Write<i64>, Read<i32>], HList![Read<i32>, Write<u64>]];

// Fixed seeds make a failing sequence reproducible without a random-number dependency.
struct Choices(u64);

impl Choices {
    fn index(&mut self, count: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % count as u64) as usize
    }
}

#[test]
fn owners_follow_their_values_through_a_million_operations() {
    for seed in 1..=32 {
        let mut choices = Choices(seed);
        with_world::<Tables, _, _>(|mut world| {
            let mut moving = Vec::new();
            let mut stopped = Vec::new();
            for step in 0..32_768 {
                let action = choices.index(10);
                if moving.is_empty() || (action < 4 && moving.len() < 128) {
                    let row = hlist![step as i64, step % 17, seed * 100_000 + step as u64];
                    moving.push((world.spawn(row), row));
                } else if action < 6 {
                    let index = choices.index(moving.len());
                    let (owner, expected) = &mut moving[index];
                    let hlist_pat![left, right] = world.views_mut::<Update>(owner);
                    assert_eq!(*left.tail.head, expected.tail.head);
                    assert_eq!(*right.head, expected.tail.head);
                    *left.head += i64::from(*left.tail.head);
                    *right.tail.head += 1;
                    expected.head += i64::from(expected.tail.head);
                    expected.tail.tail.head += 1;
                } else if action < 8 && stopped.len() < 128 {
                    let (owner, expected) = moving.remove(choices.index(moving.len()));
                    let (new_owner, speed): (_, i32) = world.pluck(owner);
                    assert_eq!(speed, expected.tail.head, "seed {seed}, step {step}");
                    stopped.push((new_owner, hlist![expected.head, expected.tail.tail.head]));
                } else if action == 8 || stopped.is_empty() {
                    let (owner, expected) = moving.remove(choices.index(moving.len()));
                    assert_eq!(world.destroy(owner), expected, "seed {seed}, step {step}");
                } else {
                    let (owner, expected) = stopped.remove(choices.index(stopped.len()));
                    assert_eq!(world.destroy(owner), expected, "seed {seed}, step {step}");
                }

                if step % 256 == 0 {
                    for (owner, row) in &moving {
                        let hlist_pat![id, v, x] =
                            world.view::<HList![Read<u64>, Read<i32>, Read<i64>]>(owner);
                        assert_eq!(hlist![*x, *v, *id], *row, "seed {seed}, step {step}");
                    }
                    for (owner, row) in &stopped {
                        let hlist_pat![id, x] = world.view::<HList![Read<u64>, Read<i64>]>(owner);
                        assert_eq!(hlist![*x, *id], *row, "seed {seed}, step {step}");
                    }
                }
            }
            for (owner, row) in moving {
                assert_eq!(world.destroy(owner), row);
            }
            for (owner, row) in stopped {
                assert_eq!(world.destroy(owner), row);
            }
        });
    }
}
