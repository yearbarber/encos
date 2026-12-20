use encos::prelude::*;
use frunk_core::indices::{Here, There};
use std::marker::PhantomData;

type Brand<'d> = PhantomData<fn(&'d ()) -> &'d ()>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key<'d> {
    slot: usize,
    generation: u64,
    brand: Brand<'d>,
}

struct Directory<'d, T> {
    entries: Vec<(u64, Option<T>)>,
    free: Vec<usize>,
    brand: Brand<'d>,
}

fn with_directory<T, R>(f: impl for<'d> FnOnce(Directory<'d, T>) -> R) -> R {
    f(Directory {
        entries: Vec::new(),
        free: Vec::new(),
        brand: PhantomData,
    })
}

impl<'d, T> Directory<'d, T> {
    fn insert(&mut self, value: T) -> Key<'d> {
        let slot = self.free.pop().unwrap_or_else(|| {
            self.entries.push((0, None));
            self.entries.len() - 1
        });
        let (generation, entry) = &mut self.entries[slot];
        *entry = Some(value);
        Key {
            slot,
            generation: *generation,
            brand: PhantomData,
        }
    }

    fn get(&self, key: Key<'d>) -> Option<&T> {
        let (generation, entry) = self.entries.get(key.slot)?;
        if *generation != key.generation {
            return None;
        }
        entry.as_ref()
    }

    fn change(&mut self, key: Key<'d>, f: impl FnOnce(T) -> T) -> bool {
        let Some((generation, entry)) = self.entries.get_mut(key.slot) else {
            return false;
        };
        if *generation != key.generation {
            return false;
        }
        let Some(old) = entry.take() else {
            return false;
        };
        // A panic here retires the vacant slot. It never enters the free list.
        *entry = Some(f(old));
        true
    }

    fn remove(&mut self, key: Key<'d>) -> Option<T> {
        let (generation, entry) = self.entries.get_mut(key.slot)?;
        if *generation != key.generation {
            return None;
        }
        let old = entry.take()?;
        if let Some(next) = generation.checked_add(1) {
            *generation = next;
            self.free.push(key.slot);
        }
        Some(old)
    }
}

struct Position(i32);
struct Speed;
type Moving = HList![Position, Speed];
type Parked = HList![Position];
type Tables = HList![Moving, Parked];

enum Owner<'w> {
    Moving(Entity<'w, Here>),
    Parked(Entity<'w, There<Here>>),
}

#[test]
fn a_relationship_follows_migration_but_never_a_new_occupant() {
    World::<Tables>::run(|mut world| {
        with_directory(|mut actors| {
            let parent = actors.insert(Owner::Moving(world.spawn(hlist![Position(9), Speed])));
            let child = actors.insert(Owner::Moving(world.spawn(hlist![Position(4), Speed])));
            let relationship = (child, parent);

            assert!(actors.change(parent, |owner| match owner {
                Owner::Moving(e) => Owner::Parked(world.pluck::<Speed>(e).0),
                parked => parked,
            }));
            let Some(Owner::Parked(e)) = actors.get(relationship.1) else {
                panic!("lost the parent")
            };
            assert_eq!(world.get::<Position>(e).0, 9);

            drop(actors.remove(parent));
            assert_eq!(world.flush(), 1);
            let other = actors.insert(Owner::Parked(world.spawn(hlist![Position(99)])));
            assert_eq!(other.slot, parent.slot);
            assert_ne!(other.generation, parent.generation);
            assert!(actors.get(relationship.1).is_none());
            assert!(actors.remove(parent).is_none());
            assert!(actors.get(relationship.0).is_some());
            assert!(actors.get(other).is_some());
        });
        assert_eq!(world.flush(), 2);
    });
}

#[test]
fn a_generation_never_wraps_back_to_an_old_key() {
    with_directory(|mut d| {
        let mut last = d.insert(4);
        d.entries[last.slot].0 = u64::MAX;
        last.generation = u64::MAX;
        assert_eq!(d.remove(last), Some(4));
        let next = d.insert(5);
        assert_ne!(last.slot, next.slot);
        assert!(d.get(last).is_none());
    });
}
