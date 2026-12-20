use crate::archetype::Archetype;
use crate::entity::EntityId;
use crate::schema::Schema;
use frunk_core::hlist::{HCons, HNil};
use std::cell::Cell;

pub trait ArchList: crate::sealed::ArchList {
    type Store;
    type Destroy;

    #[doc(hidden)]
    fn flush(store: &mut Self::Store, destroy: &Self::Destroy) -> usize;
}

impl crate::sealed::ArchList for HNil {}
impl ArchList for HNil {
    type Store = HNil;
    type Destroy = HNil;

    #[inline(always)]
    fn flush(_store: &mut Self::Store, _destroy: &Self::Destroy) -> usize {
        0
    }
}

impl<S: Schema, T: ArchList> crate::sealed::ArchList for HCons<S, T> {}
impl<S: Schema, T: ArchList> ArchList for HCons<S, T> {
    type Store = HCons<Archetype<S>, T::Store>;
    type Destroy = HCons<DestroyQueue, T::Destroy>;

    fn flush(store: &mut Self::Store, destroy: &Self::Destroy) -> usize {
        let mut removed = 0;
        while let Some(id) = destroy.head.pop() {
            let row = store.head.swap_remove(id);
            removed += 1;
            drop(row);
        }

        removed + T::flush(&mut store.tail, &destroy.tail)
    }
}

pub struct DestroyQueue {
    inner: Cell<Vec<EntityId>>
}

impl Default for DestroyQueue {
    #[inline]
    fn default() -> Self {
        Self {
            inner: Default::default(),
        }
    }
}

impl DestroyQueue {
    #[inline]
    pub(crate) fn push(&self, id: EntityId) {
        let mut pending = self.inner.take();

        pending.push(id);

        self.inner.set(pending);
    }

    #[inline]
    fn pop(&self) -> Option<EntityId> {
        let mut pending = self.inner.take();

        let id = pending.pop();

        self.inner.set(pending);

        id
    }
}
