mod query;
mod view;
mod components;
mod pluck;
mod groups;
mod moves;

#[doc(hidden)]
pub mod tables;

pub use groups::Columns;
pub use moves::{Insert, Many, Exchange};
pub use pluck::Pluck;
pub use components::Components;
pub use query::{Query, QueryRows};
pub use view::WorldViews;

use crate::archetype::Archetype;
use crate::archlist::{ArchList, DestroyQueue};
use crate::entity::Entity;
use crate::schema::Schema;
use crate::sealed::Index;
use frunk_core::hlist::{HNil, Selector};
use std::marker::PhantomData;

pub struct World<'w, A: ArchList> {
    store: A::Store,
    destroy: &'w A::Destroy,

    _brand: PhantomData<fn(&'w ()) -> &'w ()>,
}

impl<A: ArchList> World<'_, A>
where
    A::Store: Default,
    A::Destroy: Default,
{
    #[inline]
    pub fn run<R>(f: impl for<'w> FnOnce(World<'w, A>) -> R) -> R {
        with_world::<A, _, _>(f)
    }
}

impl<'w, A: ArchList> World<'w, A> {
    #[doc(hidden)]
    pub fn __encos_reborrow(&mut self) -> &mut Self {
        self
    }

    #[inline]
    pub fn spawn<S: Schema, I>(&mut self, row: S) -> Entity<'w, I>
    where
        I: Index,
        A::Store: Selector<Archetype<S>, I>,
        A::Destroy: Selector<DestroyQueue, I>
    {
        let table = self.store.get_mut();
        table.try_reserve(1).expect("cannot reserve a row");
        let id = table.push(row);

        Entity::new(id, self.destroy.get())
    }

    #[inline(always)]
    pub fn spawn_nil<I>(&mut self) -> Entity<'w, I>
    where
        I: Index,
        A::Store: Selector<Archetype<HNil>, I>,
        A::Destroy: Selector<DestroyQueue, I>
    {
        self.spawn(HNil)
    }

    #[inline]
    pub fn spawn_batch<S: Schema, I, const N: usize>(&mut self, rows: [S; N]) -> [Entity<'w, I>; N]
    where
        I: Index,
        A::Store: Selector<Archetype<S>, I>,
        A::Destroy: Selector<DestroyQueue, I>,
    {
        let table = self.store.get_mut();
        table.try_reserve(N).expect("cannot reserve rows");
        let queue = self.destroy.get();
        rows.map(|row| Entity::new(table.push(row), queue))
    }

    #[inline]
    pub fn spawn_batch_from_vec<S: Schema, I>(&mut self, rows: Vec<S>) -> Vec<Entity<'w, I>>
    where
        I: Index,
        A::Store: Selector<Archetype<S>, I>,
        A::Destroy: Selector<DestroyQueue, I>,
    {
        let table = self.store.get_mut();
        table.try_reserve(rows.len()).expect("cannot reserve rows");
        let queue = self.destroy.get();

        rows.into_iter()
            .map(|row| Entity::new(table.push(row), queue))
            .collect()
    }

    #[inline]
    pub fn flush(&mut self) -> usize {
        A::flush(&mut self.store, self.destroy)
    }

    #[inline]
    pub fn destroy<S, I>(&mut self, e: Entity<'w, I>) -> S
    where
        S: Schema,
        A::Store: Selector<Archetype<S>, I>
    {
        self.store.get_mut()
            .swap_remove(e.into_id())
    }
}

#[inline]
pub fn with_world<A: ArchList, F, R>(f: F) -> R
where
    F: for<'w> FnOnce(World<'w, A>) -> R,
    A::Store: Default,
    A::Destroy: Default
{
    let destroy = A::Destroy::default();

    f(World {
        store: A::Store::default(),
        destroy: &destroy,

        _brand: PhantomData,
    })
}