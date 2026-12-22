use super::World;
use crate::{
    archetype::Archetype,
    archlist::ArchList,
    entity::{Entity, EntityKey},
    schema::Schema,
    sealed::Index,
};
use frunk_core::{
    hlist::{HCons, HNil, Selector},
    indices::{Here, There},
    traits::ToMut,
};
use std::slice::GetDisjointMutError;

#[diagnostic::on_unimplemented(
    message = "this table is already in use",
    note = "group owners of the same table in an array, or use get_pair_mut for a possible self-target"
)]
pub trait Take<I> {
    type Item;
    type Rest;
    fn take(self) -> (Self::Item, Self::Rest);
}

impl<'a, H, T> Take<Here> for HCons<&'a mut H, T> {
    type Item = &'a mut H;
    type Rest = HCons<(), T>;
    #[inline]
    fn take(self) -> (Self::Item, Self::Rest) {
        (
            self.head,
            HCons {
                head: (),
                tail: self.tail,
            },
        )
    }
}

impl<H, T: Take<I>, I> Take<There<I>> for HCons<H, T> {
    type Item = T::Item;
    type Rest = HCons<H, T::Rest>;
    #[inline]
    fn take(self) -> (Self::Item, Self::Rest) {
        let (item, tail) = self.tail.take();
        (
            item,
            HCons {
                head: self.head,
                tail,
            },
        )
    }
}

pub trait Targets<'a, 'w, C, S: Schema, J> {
    type Table: Index;
    type Output;
    fn fetch(self, table: &'a mut Archetype<S>) -> Self::Output;
}

impl<'a, 'w, K: EntityKey<'w>, C: 'a, S: Schema + 'a, J: Index> Targets<'a, 'w, C, S, J> for K
where
    S::Cols: Selector<Vec<C>, J>,
{
    type Table = K::Table;
    type Output = &'a mut C;
    #[inline]
    fn fetch(self, table: &'a mut Archetype<S>) -> Self::Output {
        table.get_mut::<C, J>(self.entity_ref().id())
    }
}

impl<'a, 'w, I: Index, C: 'a, S: Schema + 'a, J: Index, const N: usize> Targets<'a, 'w, C, S, J>
    for &[Entity<'w, I>; N]
where
    S::Cols: Selector<Vec<C>, J>,
{
    type Table = I;
    type Output = [&'a mut C; N];
    #[inline]
    fn fetch(self, table: &'a mut Archetype<S>) -> Self::Output {
        table
            .get_many_mut::<C, J, N>(self.each_ref().map(Entity::id))
            .expect("distinct owners must have distinct live rows")
    }
}

impl<'a, 'w, I: Index, C: 'a, S: Schema + 'a, J: Index, const N: usize> Targets<'a, 'w, C, S, J>
    for [&mut Entity<'w, I>; N]
where
    S::Cols: Selector<Vec<C>, J>,
{
    type Table = I;
    type Output = [&'a mut C; N];
    #[inline]
    fn fetch(self, table: &'a mut Archetype<S>) -> Self::Output {
        table
            .get_many_mut::<C, J, N>(self.map(|e| e.id()))
            .expect("exclusive owners must have distinct live rows")
    }
}

impl<'a, 'w, K: EntityKey<'w> + Copy, C: 'a, S: Schema + 'a, J: Index, const N: usize>
    Targets<'a, 'w, C, S, J> for [K; N]
where
    S::Cols: Selector<Vec<C>, J>,
{
    type Table = K::Table;
    type Output = Result<[&'a mut C; N], GetDisjointMutError>;
    #[inline]
    fn fetch(self, table: &'a mut Archetype<S>) -> Self::Output {
        table.get_many_mut::<C, J, N>(self.map(|e| e.entity_ref().id()))
    }
}

pub trait Resolve<'a, 'w, C, Left, Proof> {
    type Output;
    fn resolve(self, left: Left) -> Self::Output;
}

impl<'a, 'w, C, Left> Resolve<'a, 'w, C, Left, HNil> for HNil {
    type Output = HNil;
    #[inline]
    fn resolve(self, _: Left) -> HNil {
        HNil
    }
}

impl<'a, 'w, C: 'a, Left, H, S: Schema + 'a, J: Index, Tail, P>
    Resolve<'a, 'w, C, Left, HCons<(S, J), P>> for HCons<H, Tail>
where
    H: Targets<'a, 'w, C, S, J>,
    Left: Take<H::Table, Item = &'a mut Archetype<S>>,
    Tail: Resolve<'a, 'w, C, Left::Rest, P>,
{
    type Output = HCons<H::Output, Tail::Output>;
    #[inline]
    fn resolve(self, left: Left) -> Self::Output {
        let (head, remaining) = left.take();
        HCons {
            head: self.head.fetch(head),
            tail: self.tail.resolve(remaining),
        }
    }
}

pub trait Across<'w, A: ArchList, Inputs, Proof> {
    fn across_mut<'a, C: 'a>(&'a mut self, owners: Inputs) -> Inputs::Output
    where
        A::Store: ToMut<'a>,
        Inputs: Resolve<'a, 'w, C, <A::Store as ToMut<'a>>::Output, Proof>;
}

impl<'w, A: ArchList, Inputs, Proof> Across<'w, A, Inputs, Proof> for World<'w, A> {
    #[inline]
    fn across_mut<'a, C: 'a>(&'a mut self, owners: Inputs) -> Inputs::Output
    where
        A::Store: ToMut<'a>,
        Inputs: Resolve<'a, 'w, C, <A::Store as ToMut<'a>>::Output, Proof>,
    {
        owners.resolve(self.store.to_mut())
    }
}
