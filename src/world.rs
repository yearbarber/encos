mod across;
mod components;
mod fetch;
mod fresh;
mod groups;
mod indexed;
mod moves;
mod pair;
#[cfg(feature = "parallel")]
mod parallel;
mod pluck;
mod query;
mod view;

#[doc(hidden)]
pub mod tables;

pub use across::Across;
pub use components::Components;
pub use fetch::FetchMut;
pub use fresh::Fresh;
pub use groups::Columns;
pub use indexed::{Indexed, IndexedColumns, RowIndex};
pub use moves::{Exchange, Insert, Many};
pub use pair::{Pair, Pairs};
#[cfg(feature = "parallel")]
pub use parallel::{Parallel, RunParallel};
pub use pluck::Pluck;
pub use query::{Query, QueryRows};
pub use view::WorldViews;

use crate::archetype::Archetype;
use crate::archlist::{ArchList, DestroyQueue};
use crate::entity::Entity;
use crate::schema::Schema;
use crate::sealed::Index;
use frunk_core::hlist::{HNil, Selector};
use std::cell::Cell;
use std::marker::PhantomData;

pub struct World<'w, A: ArchList> {
    store: A::Store,
    destroy: A::Links<'w>,
    pending: &'w Cell<usize>,

    _brand: PhantomData<fn(&'w ()) -> &'w ()>,
}

impl<A: ArchList> World<'_, A>
where
    A::Store: Default,
{
    #[inline]
    pub fn run<R>(f: impl for<'w> FnOnce(World<'w, A>) -> R) -> R {
        with_world::<A, _, _>(f)
    }

    pub async fn run_async<R>(f: impl for<'w> AsyncFnOnce(World<'w, A>) -> R) -> R {
        let pending = Cell::new(0);
        let queues = A::queues(&pending);
        f(World::new(&pending, &queues)).await
    }
}

impl<'w, A: ArchList> World<'w, A> {
    #[inline]
    fn new<'d: 'w>(pending: &'w Cell<usize>, queues: &'w A::Destroy<'d>) -> Self
    where
        A::Store: Default,
    {
        Self {
            store: A::Store::default(),
            destroy: A::links(queues),
            pending,
            _brand: PhantomData,
        }
    }

    #[doc(hidden)]
    pub fn __encos_reborrow(&mut self) -> &mut Self {
        self
    }

    #[inline(always)]
    pub fn spawn<S: Schema, I>(&mut self, row: S) -> Entity<'w, I>
    where
        I: Index,
        A::Store: Selector<Archetype<S>, I>,
        A::Links<'w>: Selector<&'w DestroyQueue<'w>, I>,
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
        A::Links<'w>: Selector<&'w DestroyQueue<'w>, I>,
    {
        self.spawn(HNil)
    }

    #[inline]
    pub fn spawn_batch<S: Schema, I, const N: usize>(&mut self, rows: [S; N]) -> [Entity<'w, I>; N]
    where
        I: Index,
        A::Store: Selector<Archetype<S>, I>,
        A::Links<'w>: Selector<&'w DestroyQueue<'w>, I>,
    {
        let table = self.store.get_mut();
        table.try_reserve(N).expect("cannot reserve rows");

        let queue = *self.destroy.get();
        rows.map(|row| Entity::new(table.push(row), queue))
    }

    #[inline]
    pub fn spawn_batch_from_vec<S: Schema, I>(&mut self, rows: Vec<S>) -> Vec<Entity<'w, I>>
    where
        I: Index,
        A::Store: Selector<Archetype<S>, I>,
        A::Links<'w>: Selector<&'w DestroyQueue<'w>, I>,
    {
        self.spawn_batch_from_iter(rows)
    }

            #[inline]
    pub fn spawn_batch_from_iter<S: Schema, I>(
        &mut self,
        rows: impl IntoIterator<Item = S>,
    ) -> Vec<Entity<'w, I>>
    where
        I: Index,
        A::Store: Selector<Archetype<S>, I>,
        A::Links<'w>: Selector<&'w DestroyQueue<'w>, I>,
    {
        let rows = rows.into_iter();
        let table = self.store.get_mut();
        table
            .try_reserve(rows.size_hint().0)
            .expect("cannot reserve rows");
        let queue = *self.destroy.get();

        rows.map(|row| Entity::new(table.push(row), queue))
            .collect()
    }

    #[inline]
    pub fn flush(&mut self) -> usize {
        if self.pending.get() == 0 {
            return 0;
        }

        A::flush(&mut self.store, &self.destroy)
    }

    #[inline]
    pub fn destroy<S, I>(&mut self, e: Entity<'w, I>) -> S
    where
        S: Schema,
        A::Store: Selector<Archetype<S>, I>,
    {
        self.store.get_mut().swap_remove(e.into_id())
    }
}

#[inline]
pub fn with_world<A: ArchList, F, R>(f: F) -> R
where
    F: for<'w> FnOnce(World<'w, A>) -> R,
    A::Store: Default,
{
    let pending = Cell::new(0);
    let queues = A::queues(&pending);
    f(World::new(&pending, &queues))
}
