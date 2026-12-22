use super::World;
use crate::{
    archetype::Archetype,
    archlist::{ArchList, DestroyQueue},
    entity::{Entity, EntityKey},
    schema::Schema,
    sealed::Index,
};

use frunk_core::hlist::{HNil, Sculptor, Selector};
use std::collections::TryReserveError;
use std::ops::Add;
use std::slice::GetDisjointMutError;
use frunk_core::{hlist, HList};
use crate::sealed::Indices;

impl<'w, A: ArchList> World<'w, A> {
    pub(super) fn transition<S, D, From, To, Out>(
        &mut self,
        owner: Entity<'w, From>,
        change: impl FnOnce(S) -> (D, Out),
    ) -> Result<(Entity<'w, To>, Out), (TryReserveError, Entity<'w, From>)>
    where
        S: Schema,
        D: Schema,
        From: Index,
        To: Index,
        A::Store: Selector<Archetype<S>, From> + Selector<Archetype<D>, To>,
        A::Links<'w>: Selector<&'w DestroyQueue<'w>, To>,
    {
        let dest = <A::Store as Selector<Archetype<D>, To>>::get_mut(&mut self.store);
        if let Err(error) = dest.try_reserve(1) {
            return Err((error, owner));
        }

        let source = <A::Store as Selector<Archetype<S>, From>>::get_mut(&mut self.store);
        let row = source.swap_remove(owner.into_id());
        let (new_row, output) = change(row);
        let dest = <A::Store as Selector<Archetype<D>, To>>::get_mut(&mut self.store);
        let id = dest.push(new_row);

        Ok((Entity::new(id, self.destroy.get()), output))
    }
}

pub trait Exchange<
    'w,
    A: ArchList,
    S: Schema,
    From: Index,
    To: Index,
    Added: Schema,
    Take: Indices,
    Make: Indices,
> where
    A::Store: Selector<Archetype<S>, From>,
    A::Links<'w>: Selector<&'w DestroyQueue<'w>, To>
{
    fn exchange<D: Schema, Removed: Schema>(
        &mut self,
        owner: Entity<'w, From>,
        added: Added,
    ) -> (Entity<'w, To>, Removed)
    where
        A::Store: Selector<Archetype<D>, To>,
        S: Sculptor<Removed, Take>,
        S::Cols: Sculptor<Removed::Cols, Take>,
        <S::Cols as Sculptor<Removed::Cols, Take>>::Remainder:
        Add<Added::Cols, Output: Sculptor<D::Cols, Make, Remainder=HNil>>,
        <S as Sculptor<Removed, Take>>::Remainder:
        Add<Added, Output: Sculptor<D, Make, Remainder=HNil>>;
}

impl<
    'w,
    A: ArchList,
    S: Schema,
    From: Index,
    To: Index,
    Added: Schema,
    Take: Indices,
    Make: Indices,
> Exchange<'w, A, S, From, To, Added, Take, Make> for World<'w, A>
where
    A::Store: Selector<Archetype<S>, From>,
    A::Links<'w>: Selector<&'w DestroyQueue<'w>, To>
{
    fn exchange<D: Schema, Removed: Schema>(
        &mut self,
        owner: Entity<'w, From>,
        added: Added,
    ) -> (Entity<'w, To>, Removed)
    where
        A::Store: Selector<Archetype<D>, To>,
        S: Sculptor<Removed, Take>,
        S::Cols: Sculptor<Removed::Cols, Take>,
        <S::Cols as Sculptor<Removed::Cols, Take>>::Remainder:
        Add<Added::Cols, Output: Sculptor<D::Cols, Make, Remainder=HNil>>,
        <S as Sculptor<Removed, Take>>::Remainder:
        Add<Added, Output: Sculptor<D, Make, Remainder = HNil>>,
    {
        self.transition::<S, D, From, To, Removed>(owner, |row| {
            let (removed, remaining) = row.sculpt();
            let (destination, HNil) = (remaining + added).sculpt();
            (destination, removed)
        })
            .unwrap_or_else(|(error, _owner)| panic!("cannot exchange rows: {error}"))
    }
}

pub trait Insert<'w, A: ArchList, S: Schema, From: Index, To: Index, T, Make: Indices>
where
    A::Store: Selector<Archetype<S>, From>,
    A::Links<'w>: Selector<&'w DestroyQueue<'w>, To>
{
    fn insert<D: Schema>(&mut self, owner: Entity<'w, From>, value: T) -> Entity<'w, To>
    where
        A::Store: Selector<Archetype<D>, To>,
        S::Cols: Add<HList![Vec<T>], Output: Sculptor<D::Cols, Make, Remainder=HNil>>,
        S: Add<HList![T], Output: Sculptor<D, Make, Remainder=HNil>>;
}

impl<'w, A: ArchList, S: Schema, From: Index, To: Index, T, Make: Indices>
Insert<'w, A, S, From, To, T, Make> for World<'w, A>
where
    A::Store: Selector<Archetype<S>, From>,
    A::Links<'w>: Selector<&'w DestroyQueue<'w>, To>
{
    #[inline]
    fn insert<D: Schema>(&mut self, owner: Entity<'w, From>, value: T) -> Entity<'w, To>
    where
        A::Store: Selector<Archetype<D>, To>,
        S::Cols: Add<HList![Vec<T>], Output: Sculptor<D::Cols, Make, Remainder=HNil>>,
        S: Add<HList![T], Output: Sculptor<D, Make, Remainder=HNil>>,
    {
        self.exchange::<D, HNil>(owner, hlist![value]).0
    }
}

pub trait Many<'w, A: ArchList, S: Schema, I: Index, J: Index, const N: usize>
where
    A::Store: Selector<Archetype<S>, I>,
{
    fn get_many_mut<'a, C>(
        &'a mut self,
        owners: [impl EntityKey<'w, Table = I>; N],
    ) -> Result<[&'a mut C; N], GetDisjointMutError>
    where
        S: 'a,
        S::Cols: Selector<Vec<C>, J>;

    #[inline]
    fn get_group_mut<'a, C>(
        &'a mut self,
        owners: &[Entity<'w, I>; N],
    ) -> [&'a mut C; N]
    where
        S: 'a,
        S::Cols: Selector<Vec<C>, J>,
    {
        self.get_many_mut::<C>(owners.each_ref())
            .expect("a group of owners must have distinct live rows")
    }

    #[inline]
    fn get_distinct_mut<'a, C>(
        &'a mut self,
        owners: [&mut Entity<'w, I>; N],
    ) -> [&'a mut C; N]
    where
        S: 'a,
        S::Cols: Selector<Vec<C>, J>,
    {
        self.get_many_mut::<C>(owners.map(|e| &*e))
            .expect("distinct live owners must have distinct rows")
    }
}

impl<'w, A: ArchList, S: Schema, I: Index, J: Index, const N: usize> Many<'w, A, S, I, J, N>
for World<'w, A>
where
    A::Store: Selector<Archetype<S>, I>,
{
    #[inline]
    fn get_many_mut<'a, C>(
        &'a mut self,
        owners: [impl EntityKey<'w, Table = I>; N],
    ) -> Result<[&'a mut C; N], GetDisjointMutError>
    where
        S: 'a,
        S::Cols: Selector<Vec<C>, J>,
    {
        self.store
            .get_mut()
            .get_many_mut::<C, J, N>(owners.map(|e| e.entity_ref().id()))
    }
}
