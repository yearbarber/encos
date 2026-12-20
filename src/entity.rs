use std::marker::PhantomData;
use crate::archlist::DestroyQueue;
use crate::Invariant;

#[derive(Clone)]
pub(crate) struct EntityId(usize);

impl EntityId {
    #[inline]
    pub(crate) fn new(inner: usize) -> Self {
        Self(inner)
    }

    #[inline]
    pub(crate) fn inner(&self) -> usize {
        self.0
    }
}

// 'w = branding
// I = index of archetype
#[must_use = "keep the owner alive, or its row will be removed at the next flush"]
pub struct Entity<'w, I> {
    queue: Option<&'w DestroyQueue>,
    id: EntityId,
    _phantom: PhantomData<Invariant<(&'w (), I)>>,
}

impl<'w, I> Entity<'w, I> {
    #[inline(always)]
    pub(crate) fn new(id: EntityId, queue: &'w DestroyQueue) -> Self {
        Self {
            id,
            queue: Some(queue),
            _phantom: PhantomData
        }
    }

    #[inline(always)]
    pub(crate) fn id(&self) -> &EntityId { &self.id }

    #[inline]
    pub(crate) fn into_id(mut self) -> EntityId {
        self.queue = None;
        self.id.clone()
    }
}

impl<I> Drop for Entity<'_, I> {
    fn drop(&mut self) {
        if let Some(queue) = self.queue {
            queue.push(self.id.clone());
        }
    }
}

impl<I> std::fmt::Debug for Entity<'_, I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entity")
            .field("slot", &self.id.inner())
            .finish_non_exhaustive()
    }
}

pub struct EntityRef<'a, 'w, I> {
    id: &'a EntityId,
    _phantom: PhantomData<Invariant<(&'w (), I)>>,
}

impl<'a, 'w, I> EntityRef<'a, 'w, I> {
    #[inline(always)]
    pub(crate) fn new(id: &'a EntityId) -> Self {
        Self {
            id,
            _phantom: PhantomData,
        }
    }

    #[inline(always)]
    pub fn matches(&self, owner: &Entity<'w, I>) -> bool {
        self.id.inner() == owner.id.inner()
    }

    #[inline(always)]
    pub(crate) fn id(&self) -> &EntityId { self.id }
}