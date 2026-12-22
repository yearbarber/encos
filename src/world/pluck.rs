use crate::archetype::Archetype;
use crate::archlist::{ArchList, DestroyQueue};
use crate::entity::Entity;
use crate::schema::Schema;
use crate::sealed::Index;
use crate::world::World;
use frunk_core::hlist::{Plucker, Selector};

pub trait Pluck<'w, A: ArchList, S: Schema, SourceIndex, PhysicalIndex, TargetIndex> {
    fn try_pluck<T>(
        &mut self,
        entity: Entity<'w, SourceIndex>,
    ) -> Result<
        (Entity<'w, TargetIndex>, T),
        (std::collections::TryReserveError, Entity<'w, SourceIndex>),
    >
    where
        SourceIndex: Index,
        PhysicalIndex: Index,
        TargetIndex: Index,
        A::Links<'w>: Selector<&'w DestroyQueue<'w>, TargetIndex>,
        S: Schema + Plucker<T, PhysicalIndex>,
        S::Cols: Selector<Vec<T>, PhysicalIndex>,
        <S as Plucker<T, PhysicalIndex>>::Remainder: Schema,
        A::Store: Selector<Archetype<S>, SourceIndex>
        + Selector<Archetype<<S as Plucker<T, PhysicalIndex>>::Remainder>, TargetIndex>;

    #[inline]
    fn pluck<T>(&mut self, entity: Entity<'w, SourceIndex>) -> (Entity<'w, TargetIndex>, T)
    where
        SourceIndex: Index,
        PhysicalIndex: Index,
        TargetIndex: Index,
        A::Links<'w>: Selector<&'w DestroyQueue<'w>, TargetIndex>,
        S: Schema + Plucker<T, PhysicalIndex>,
        S::Cols: Selector<Vec<T>, PhysicalIndex>,
        <S as Plucker<T, PhysicalIndex>>::Remainder: Schema,
        A::Store: Selector<Archetype<S>, SourceIndex>
        + Selector<Archetype<<S as Plucker<T, PhysicalIndex>>::Remainder>, TargetIndex>,
    {
        self.try_pluck::<T>(entity)
            .unwrap_or_else(|(error, _owner)| panic!("could not reserve destination: {error}"))
    }
}

impl<'w, A: ArchList, S: Schema, SourceIndex, PhysicalIndex, TargetIndex>
Pluck<'w, A, S, SourceIndex, PhysicalIndex, TargetIndex> for World<'w, A>
{
    #[inline]
    fn try_pluck<T>(
        &mut self,
        entity: Entity<'w, SourceIndex>,
    ) -> Result<
        (Entity<'w, TargetIndex>, T),
        (std::collections::TryReserveError, Entity<'w, SourceIndex>),
    >
    where
        SourceIndex: Index,
        PhysicalIndex: Index,
        TargetIndex: Index,
        A::Links<'w>: Selector<&'w DestroyQueue<'w>, TargetIndex>,
        S: Schema + Plucker<T, PhysicalIndex>,
        S::Cols: Selector<Vec<T>, PhysicalIndex>,
        <S as Plucker<T, PhysicalIndex>>::Remainder: Schema,
        A::Store: Selector<Archetype<S>, SourceIndex>
        + Selector<Archetype<<S as Plucker<T, PhysicalIndex>>::Remainder>, TargetIndex>,
    {
        self.transition::<S, <S as Plucker<T, PhysicalIndex>>::Remainder, SourceIndex, TargetIndex, T>(
            entity,
            |row| {
                let (value, rest) = row.pluck();
                (rest, value)
            },
        )
    }
}
