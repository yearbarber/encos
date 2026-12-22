use super::World;
use crate::{
    archetype::Archetype,
    archlist::ArchList,
    entity::{EntityId, EntityKey},
    schema::Schema,
    sealed::Index,
};

use frunk_core::{
    hlist::{HCons, Selector},
    indices::{Here, There},
};

#[derive(Debug)]
pub enum Pair<T> {
    Same(T),
    Distinct(T, T),
}

impl<T> From<[T; 2]> for Pair<T> {
    #[inline]
    fn from([left, right]: [T; 2]) -> Self {
        Self::Distinct(left, right)
    }
}

pub trait Pairs<'w, A: ArchList, I: Index, J: Index, Proof> {
    fn get_pair_mut<'a, C: 'a>(
        &'a mut self,
        a: impl EntityKey<'w, Table = I>,
        b: impl EntityKey<'w, Table = J>,
    ) -> Pair<&'a mut C>
    where
        A::Store: Fetch<'a, C, I, J, Proof>;

    fn get_cross_mut<'a, C: 'a>(
        &'a mut self,
        a: impl EntityKey<'w, Table = I>,
        b: impl EntityKey<'w, Table = J>,
    ) -> [&'a mut C; 2]
    where
        A::Store: Fetch<'a, C, I, J, Proof, Output = [&'a mut C; 2]>;
}

impl<'w, A: ArchList, I: Index, J: Index, Proof> Pairs<'w, A, I, J, Proof> for World<'w, A> {
    #[inline]
    fn get_pair_mut<'a, C: 'a>(
        &'a mut self,
        a: impl EntityKey<'w, Table = I>,
        b: impl EntityKey<'w, Table = J>,
    ) -> Pair<&'a mut C>
    where
        A::Store: Fetch<'a, C, I, J, Proof>,
    {
        self.store
            .fetch(Ids(a.entity_ref().id(), b.entity_ref().id()))
            .into()
    }

    #[inline]
    fn get_cross_mut<'a, C: 'a>(
        &'a mut self,
        a: impl EntityKey<'w, Table = I>,
        b: impl EntityKey<'w, Table = J>,
    ) -> [&'a mut C; 2]
    where
        A::Store: Fetch<'a, C, I, J, Proof, Output = [&'a mut C; 2]>,
    {
        self.store
            .fetch(Ids(a.entity_ref().id(), b.entity_ref().id()))
    }
}

pub struct Ids(pub(super) EntityId, pub(super) EntityId);

pub trait Fetch<'a, C: 'a, I, J, Proof> {
    type Output: Into<Pair<&'a mut C>>;

    fn fetch(&'a mut self, ids: Ids) -> Self::Output;
}

impl<'a, C: 'a, K: Index, S: Schema, T> Fetch<'a, C, Here, Here, K> for HCons<Archetype<S>, T>
where
    S::Cols: Selector<Vec<C>, K>,
{
    type Output = Pair<&'a mut C>;

    #[inline]
    fn fetch(&'a mut self, Ids(a, b): Ids) -> Self::Output {
        self.head.get_pair_mut::<C, K>(a, b)
    }
}

impl<'a, C: 'a, K: Index, L: Index, J: Index, S: Schema, B: Schema + 'a, T>
    Fetch<'a, C, Here, There<J>, (K, B, L)> for HCons<Archetype<S>, T>
where
    S::Cols: Selector<Vec<C>, K>,
    T: Selector<Archetype<B>, J>,
    B::Cols: Selector<Vec<C>, L>,
{
    type Output = [&'a mut C; 2];

    #[inline]
    fn fetch(&'a mut self, Ids(a, b): Ids) -> Self::Output {
        let left = self.head.get_mut::<C, K>(a);
        let right = self.tail.get_mut().get_mut::<C, L>(b);
        [left, right]
    }
}

impl<'a, C: 'a, K: Index, L: Index, I: Index, S: Schema, B: Schema + 'a, T>
    Fetch<'a, C, There<I>, Here, (K, B, L)> for HCons<Archetype<S>, T>
where
    S::Cols: Selector<Vec<C>, K>,
    T: Selector<Archetype<B>, I>,
    B::Cols: Selector<Vec<C>, L>,
{
    type Output = [&'a mut C; 2];

    #[inline]
    fn fetch(&'a mut self, Ids(a, b): Ids) -> Self::Output {
        let left = self.tail.get_mut().get_mut::<C, L>(a);
        let right = self.head.get_mut::<C, K>(b);
        [left, right]
    }
}

impl<'a, C: 'a, P, I: Index, J: Index, H, T> Fetch<'a, C, There<I>, There<J>, P> for HCons<H, T>
where
    T: Fetch<'a, C, I, J, P>,
{
    type Output = T::Output;

    #[inline]
    fn fetch(&'a mut self, ids: Ids) -> Self::Output {
        self.tail.fetch(ids)
    }
}
