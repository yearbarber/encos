use crate::Invariant;
use crate::archlist::DestroyQueue;
use crate::sealed::Index;
use std::marker::PhantomData;

impl<'w, I: Index, J: Index> PartialEq<Entity<'w, J>> for Entity<'w, I> {
    #[inline]
    fn eq(&self, other: &Entity<'w, J>) -> bool {
        I::POSITION == J::POSITION && self.id.inner() == other.id.inner()
    }
}

impl<I: Index> Eq for Entity<'_, I> {}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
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

#[must_use = "keep the owner alive, or its row will be removed at the next flush"]
pub struct Entity<'w, I> {
    queue: &'w DestroyQueue<'w>,
    id: EntityId,
    _phantom: PhantomData<Invariant<(&'w (), I)>>,
}

impl<'w, I> Entity<'w, I> {
    #[inline(always)]
    pub(crate) fn new(id: EntityId, queue: &'w DestroyQueue<'w>) -> Self {
        Self {
            id,
            queue,
            _phantom: PhantomData,
        }
    }

    #[inline(always)]
    pub(crate) fn id(&self) -> EntityId {
        self.id
    }

        #[inline]
    pub fn as_ref(&self) -> EntityRef<'_, 'w, I> {
        EntityRef::new(&self.id)
    }

        #[inline]
    pub fn reborrow(&mut self) -> &mut Self {
        self
    }

    #[inline]
    pub(crate) fn into_id(self) -> EntityId {
                std::mem::ManuallyDrop::new(self).id
    }
}

impl<I> Drop for Entity<'_, I> {
    #[inline]
    fn drop(&mut self) {
        self.queue.push(self.id);
    }
}

impl<I> std::fmt::Debug for Entity<'_, I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entity")
            .field("slot", &self.id.inner())
            .finish_non_exhaustive()
    }
}

#[repr(transparent)]
pub struct EntityRef<'a, 'w, I> {
    id: EntityId,
    _phantom: PhantomData<(&'a EntityId, Invariant<(&'w (), I)>)>,
}

impl<'a, 'w, I> EntityRef<'a, 'w, I> {
    #[inline(always)]
    pub(crate) fn new(id: &'a EntityId) -> Self {
        Self {
            id: *id,
            _phantom: PhantomData,
        }
    }

    #[inline(always)]
    pub fn matches(&self, owner: &Entity<'w, I>) -> bool {
        self.id.inner() == owner.id.inner()
    }

    #[inline(always)]
    pub(crate) fn id(&self) -> EntityId {
        self.id
    }
}

impl<I> Copy for EntityRef<'_, '_, I> {}
impl<I> Clone for EntityRef<'_, '_, I> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, 'w, I> From<&'a Entity<'w, I>> for EntityRef<'a, 'w, I> {
    #[inline]
    fn from(owner: &'a Entity<'w, I>) -> Self {
        owner.as_ref()
    }
}

impl<I> std::fmt::Debug for EntityRef<'_, '_, I> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EntityRef")
            .field("slot", &self.id.inner())
            .finish_non_exhaustive()
    }
}

impl<'w, I: Index, J: Index> PartialEq<EntityRef<'_, 'w, J>> for EntityRef<'_, 'w, I> {
    #[inline]
    fn eq(&self, other: &EntityRef<'_, 'w, J>) -> bool {
        I::POSITION == J::POSITION && self.id == other.id
    }
}

impl<I: Index> Eq for EntityRef<'_, '_, I> {}

impl<I: Index> std::hash::Hash for EntityRef<'_, '_, I> {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state)
    }
}

#[diagnostic::on_unimplemented(
    message = "expected a borrowed entity from this world",
    note = "use &entity or entity.as_ref()"
)]
pub trait EntityKey<'w>: crate::sealed::EntityKey {
    type Table: Index;
    fn entity_ref(&self) -> EntityRef<'_, 'w, Self::Table>;
}

impl<I> crate::sealed::EntityKey for &Entity<'_, I> {}
impl<'w, I: Index> EntityKey<'w> for &Entity<'w, I> {
    type Table = I;
    #[inline]
    fn entity_ref(&self) -> EntityRef<'_, 'w, I> {
        self.as_ref()
    }
}

impl<I> crate::sealed::EntityKey for &mut Entity<'_, I> {}
impl<'w, I: Index> EntityKey<'w> for &mut Entity<'w, I> {
    type Table = I;
    #[inline]
    fn entity_ref(&self) -> EntityRef<'_, 'w, I> {
        self.as_ref()
    }
}

impl<I> crate::sealed::EntityKey for EntityRef<'_, '_, I> {}
impl<'w, I: Index> EntityKey<'w> for EntityRef<'_, 'w, I> {
    type Table = I;
    #[inline]
    fn entity_ref(&self) -> EntityRef<'_, 'w, I> {
        *self
    }
}

impl<K: crate::sealed::EntityKey> crate::sealed::EntityKey for &K {}
impl<'w, K: EntityKey<'w>> EntityKey<'w> for &K {
    type Table = K::Table;
    #[inline]
    fn entity_ref(&self) -> EntityRef<'_, 'w, K::Table> {
        K::entity_ref(*self)
    }
}
