use super::World;
use crate::{
    archetype::Archetype,
    archlist::{ArchList, DestroyQueue},
    entity::Entity,
    schema::Schema,
    sealed::Index,
};
use frunk_core::hlist::Selector;

pub trait Fresh<'w, S: Schema, I: Index, J: Index, const N: usize> {
    fn spawn_with_mut<'a, C>(&'a mut self, rows: [S; N]) -> ([Entity<'w, I>; N], &'a mut [C; N])
    where
        S: 'a,
        S::Cols: Selector<Vec<C>, J>;
}

impl<'w, A: ArchList, S: Schema, I: Index, J: Index, const N: usize> Fresh<'w, S, I, J, N>
    for World<'w, A>
where
    A::Store: Selector<Archetype<S>, I>,
    A::Links<'w>: Selector<&'w DestroyQueue<'w>, I>,
{
    #[inline]
    fn spawn_with_mut<'a, C>(&'a mut self, rows: [S; N]) -> ([Entity<'w, I>; N], &'a mut [C; N])
    where
        S: 'a,
        S::Cols: Selector<Vec<C>, J>,
    {
        let owners = self.spawn_batch::<S, I, N>(rows);
        let (cols, _) = self.store.get_mut().parts_mut();
        let fresh = S::get_mut::<C, J>(cols)
            .last_chunk_mut::<N>()
            .expect("the batch was just appended");
        (owners, fresh)
    }
}
