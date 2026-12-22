use super::World;
use crate::{
    Invariant,
    archetype::Archetype,
    archlist::ArchList,
    schema::Schema,
    sealed::{Index, Indices},
    view::{Rows, SplitViews, View},
};
use std::marker::PhantomData;

use crate::entity::{EntityId, EntityRef};
use frunk_core::{
    HList,
    hlist::{Sculptor, Selector},
    traits::{ToMut, ToRef},
};

pub trait Query<'w, A: ArchList, I: Index, Reads, Proof> {
    fn query<'a, S, V>(
        &'a self,
    ) -> QueryRows<'a, 'w, I, impl Iterator<Item = <V::Output as View>::Items>>
    where
        S: Schema + 'a,
        A::Store: Selector<Archetype<S>, I>,
        Proof: Indices,
        V: ToRef<'a, Output: View>,
        S::Cols: ToRef<'a, Output = Reads>,
        Reads: Sculptor<<V::Output as View>::Cols, Proof>,
        <V::Output as View>::Cols: Rows<Row = <V::Output as View>::Items>;

    fn query_mut<'a, S, V>(
        &'a mut self,
    ) -> QueryRows<'a, 'w, I, impl Iterator<Item = <V::Output as View>::Items>>
    where
        S: Schema + 'a,
        A::Store: Selector<Archetype<S>, I>,
        V: ToMut<'a, Output: View>,
        S::Cols: ToMut<'a>,
        HList![V]: SplitViews<
                'a,
                <S::Cols as ToMut<'a>>::Output,
                Reads,
                Proof,
                Selected = HList![<V::Output as View>::Cols],
            >,
        <V::Output as View>::Cols: Rows<Row = <V::Output as View>::Items>;
}

impl<'w, A: ArchList, I: Index, Reads, Proof> Query<'w, A, I, Reads, Proof> for World<'w, A> {
    fn query<'a, S, V>(
        &'a self,
    ) -> QueryRows<'a, 'w, I, impl Iterator<Item = <V::Output as View>::Items>>
    where
        S: Schema + 'a,
        A::Store: Selector<Archetype<S>, I>,
        Proof: Indices,
        V: ToRef<'a, Output: View>,
        S::Cols: ToRef<'a, Output = Reads>,
        Reads: Sculptor<<V::Output as View>::Cols, Proof>,
        <V::Output as View>::Cols: Rows<Row = <V::Output as View>::Items>,
    {
        let (cols, ids) = self.store.get().parts();
        let selected = cols.to_ref().sculpt().0;
        QueryRows::new(selected.rows(), ids)
    }

    fn query_mut<'a, S, V>(
        &'a mut self,
    ) -> QueryRows<'a, 'w, I, impl Iterator<Item = <V::Output as View>::Items>>
    where
        S: Schema + 'a,
        A::Store: Selector<Archetype<S>, I>,
        V: ToMut<'a, Output: View>,
        S::Cols: ToMut<'a>,
        HList![V]: SplitViews<
                'a,
                <S::Cols as ToMut<'a>>::Output,
                Reads,
                Proof,
                Selected = HList![<V::Output as View>::Cols],
            >,
        <V::Output as View>::Cols: Rows<Row = <V::Output as View>::Items>,
    {
        let (cols, ids) = self.store.get_mut().parts_mut();
        let (views, _) = <HList![V] as SplitViews<'a, _, Reads, Proof>>::prepare(cols.to_mut());

        QueryRows::new(views.head.rows(), ids)
    }
}

pub struct QueryRows<'a, 'w, I, R> {
    rows: R,
    ids: &'a [EntityId],
    _brand: PhantomData<Invariant<(&'w (), I)>>,
}

impl<'a, 'w, I, R: Iterator> QueryRows<'a, 'w, I, R> {
    #[inline(always)]
    fn new(rows: R, ids: &'a [EntityId]) -> Self {
        Self {
            rows,
            ids,
            _brand: PhantomData,
        }
    }

    #[inline]
    pub fn with_ids(
        self,
    ) -> impl ExactSizeIterator<Item = (EntityRef<'a, 'w, I>, R::Item)> + std::iter::FusedIterator
    {
        self.ids
            .iter()
            .zip(self)
            .map(|(id, items)| (EntityRef::new(id), items))
    }
}

impl<I, R: Iterator> Iterator for QueryRows<'_, '_, I, R> {
    type Item = R::Item;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.ids = self.ids.get(1..)?;
        self.rows.next()
    }

    #[inline]
    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        if n >= self.ids.len() {
            self.ids = &[];
            return None;
        }
        self.ids = &self.ids[n + 1..];
        self.rows.nth(n)
    }

    #[inline]
    fn fold<B, F: FnMut(B, Self::Item) -> B>(self, init: B, f: F) -> B {
        self.rows.take(self.ids.len()).fold(init, f)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.ids.len();

        (n, Some(n))
    }

    #[inline]
    fn count(self) -> usize {
        self.ids.len()
    }
}

impl<I, R: Iterator> ExactSizeIterator for QueryRows<'_, '_, I, R> {}
impl<I, R: Iterator> std::iter::FusedIterator for QueryRows<'_, '_, I, R> {}
