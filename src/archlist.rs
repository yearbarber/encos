use crate::archetype::Archetype;
use crate::entity::EntityId;
use crate::schema::Schema;
use frunk_core::hlist::{HCons, HNil};
use std::cell::Cell;

pub trait ArchList: crate::sealed::ArchList {
    type Store;
    type Destroy<'d>;
    type Links<'w>;

    fn queues(pending: &Cell<usize>) -> Self::Destroy<'_>;

    #[doc(hidden)]
    fn links<'w, 'd: 'w>(queues: &'w Self::Destroy<'d>) -> Self::Links<'w>;

    #[doc(hidden)]
    fn flush(store: &mut Self::Store, queues: &Self::Links<'_>) -> usize;
}

impl crate::sealed::ArchList for HNil {}
impl ArchList for HNil {
    type Store = HNil;
    type Destroy<'d> = HNil;
    type Links<'w> = HNil;

    #[inline(always)]
    fn queues(_: &Cell<usize>) -> HNil {
        HNil
    }

    #[inline(always)]
    fn links<'w, 'd: 'w>(_: &'w HNil) -> HNil {
        HNil
    }

    #[inline(always)]
    fn flush(_: &mut HNil, _: &HNil) -> usize {
        0
    }
}

impl<S: Schema, T: ArchList> crate::sealed::ArchList for HCons<S, T> {}
impl<S: Schema, T: ArchList> ArchList for HCons<S, T> {
    type Store = HCons<Archetype<S>, T::Store>;
    type Destroy<'d> = HCons<DestroyQueue<'d>, T::Destroy<'d>>;
    type Links<'w> = HCons<&'w DestroyQueue<'w>, T::Links<'w>>;

    #[inline]
    fn queues(pending: &Cell<usize>) -> Self::Destroy<'_> {
        HCons {
            head: DestroyQueue {
                inner: Default::default(),
                pending,
            },
            tail: T::queues(pending),
        }
    }

    #[inline]
    fn links<'w, 'd: 'w>(queues: &'w Self::Destroy<'d>) -> Self::Links<'w> {
        HCons {
            head: &queues.head,
            tail: T::links(&queues.tail),
        }
    }

    fn flush(store: &mut Self::Store, queues: &Self::Links<'_>) -> usize {
        let removed = queues.head.flush(&mut store.head);
        if queues.head.pending.get() == 0 {
            return removed;
        }

        removed + T::flush(&mut store.tail, &queues.tail)
    }
}

pub struct DestroyQueue<'d> {
    inner: Cell<Vec<EntityId>>,
    pending: &'d Cell<usize>,
}

impl DestroyQueue<'_> {
    #[inline]
    pub(crate) fn push(&self, id: EntityId) {
        let q = self.inner.take();
        if q.len() == q.capacity() {
            return self.grow(q, id);
        }
        self.append(q, id);
    }

        #[cold]
    #[inline(never)]
    fn grow(&self, mut q: Vec<EntityId>, id: EntityId) {
        q.reserve(1);
        self.append(q, id);
    }

    #[inline(always)]
    fn append(&self, mut q: Vec<EntityId>, id: EntityId) {
        q.push(id);
        let first = q.len() == 1;
        self.inner.set(q);
        if first {
            self.pending.set(self.pending.get() + 1);
        }
    }

    #[inline]
    fn flush<S: Schema>(&self, table: &mut Archetype<S>) -> usize {
        if std::mem::needs_drop::<S>() {
                        let mut removed = 0;
            while let Some(id) = self.pop() {
                let row = table.swap_remove(id);
                removed += 1;
                drop(row);
            }
            return removed;
        }

                let mut q = self.inner.take();
        let removed = q.len();
        if removed != 0 {
            self.pending.set(self.pending.get() - 1);
            table.remove_queued(&mut q);
        }
        self.inner.set(q);
        removed
    }

    #[inline]
    fn pop(&self) -> Option<EntityId> {
        let mut q = self.inner.take();
        let id = q.pop();
        if id.is_some() && q.is_empty() {
            self.pending.set(self.pending.get() - 1);
        }

        self.inner.set(q);
        id
    }
}
