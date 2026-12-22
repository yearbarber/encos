use super::{Pair, World, groups::Slices};
use crate::{
    Invariant,
    archetype::{Archetype, borrow_pair, borrow_rows},
    archlist::ArchList,
    entity::{Entity, EntityKey},
    schema::Schema,
    sealed::Index,
    view::{SplitViews, View},
};
use frunk_core::{
    HList,
    hlist::{HCons, HNil, Selector},
    traits::ToMut,
};
use std::{
    cell::Cell,
    marker::PhantomData,
    ops::{self, Deref, DerefMut},
    slice::GetDisjointMutError,
};

pub type Others<'a, C> = std::iter::Chain<std::slice::IterMut<'a, C>, std::slice::IterMut<'a, C>>;
type Brand<'w, I> = Invariant<(&'w (), I)>;

#[repr(transparent)]
pub struct RowIndex<'a, 'w, I> {
    row: usize,
    _brand: PhantomData<(&'a [usize], Brand<'w, I>)>,
}

impl<I> Copy for RowIndex<'_, '_, I> {}
impl<I> Clone for RowIndex<'_, '_, I> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

#[doc(hidden)]
pub trait Offset<'w, I> {
    fn offset(self, rows: &[usize]) -> usize;
}

impl<'w, I, K: EntityKey<'w, Table = I>> Offset<'w, I> for K {
    #[inline]
    fn offset(self, rows: &[usize]) -> usize {
        rows[self.entity_ref().id().inner()]
    }
}

impl<'w, I> Offset<'w, I> for RowIndex<'_, 'w, I> {
    #[inline]
    fn offset(self, _: &[usize]) -> usize {
        self.row
    }
}

pub struct Indexed<'a, 'w, I, D> {
    rows: &'a [usize],
    data: D,
    brand: PhantomData<Brand<'w, I>>,
}
impl<'a, 'w, I, D> Indexed<'a, 'w, I, D> {
    #[inline]
    pub fn resolve(&self, e: impl EntityKey<'w, Table = I>) -> RowIndex<'a, 'w, I> {
        RowIndex {
            row: e.offset(self.rows),
            _brand: PhantomData,
        }
    }

    #[inline]
    pub fn into_slice(self) -> D {
        self.data
    }
}

impl<'w, I, K: Offset<'w, I>, D: Deref<Target: ops::Index<usize>>> ops::Index<K>
    for Indexed<'_, 'w, I, D>
{
    type Output = <D::Target as ops::Index<usize>>::Output;
    #[inline]
    fn index(&self, e: K) -> &Self::Output {
        &self.data[e.offset(self.rows)]
    }
}

impl<'w, I, K: Offset<'w, I>, D: DerefMut<Target: ops::IndexMut<usize>>> ops::IndexMut<K>
    for Indexed<'_, 'w, I, D>
{
    #[inline]
    fn index_mut(&mut self, e: K) -> &mut Self::Output {
        let i = e.offset(self.rows);
        &mut self.data[i]
    }
}

impl<'a, 'w, 'data, I: Index, C> Indexed<'a, 'w, I, &'data mut [C]> {
    #[inline]
    pub fn into_cells(self) -> Indexed<'a, 'w, I, &'data [Cell<C>]> {
        Indexed {
            rows: self.rows,
            data: Cell::from_mut(self.data).as_slice_of_cells(),
            brand: self.brand,
        }
    }

    #[inline]
    pub fn get_pair_mut(&mut self, a: impl Offset<'w, I>, b: impl Offset<'w, I>) -> Pair<&mut C> {
        borrow_pair(self.data, a.offset(self.rows), b.offset(self.rows))
    }

    #[inline]
    pub fn get_many_mut<const N: usize>(
        &mut self,
        targets: [impl Offset<'w, I>; N],
    ) -> Result<[&mut C; N], GetDisjointMutError> {
        borrow_rows(self.data, targets.map(|e| e.offset(self.rows)))
    }

    #[inline]
    pub fn group<const N: usize>(&mut self, owners: &[Entity<'w, I>; N]) -> [&mut C; N] {
        self.get_many_mut(owners.each_ref())
            .expect("distinct owners must have distinct live rows")
    }

    #[inline]
    pub fn focus(&mut self, pivot: impl Offset<'w, I>) -> (&mut C, Others<'_, C>) {
        let row = pivot.offset(self.rows);
        let (before, rest) = self.data.split_at_mut(row);
        let (me, after) = rest.split_first_mut().expect("missing live row");
        (me, before.iter_mut().chain(after))
    }

    #[inline]
    pub fn for_each_pair(&mut self, mut visit: impl FnMut(&mut C, &mut C)) {
        let mut rows = &mut *self.data;
        while let Some((one, others)) = rows.split_first_mut() {
            for other in &mut *others {
                visit(one, other)
            }
            rows = others;
        }
    }

    #[inline]
    pub fn cells<const N: usize>(&mut self, owners: [impl Offset<'w, I>; N]) -> [&Cell<C>; N] {
        let ids = owners.map(|e| e.offset(self.rows));
        let cells = Cell::from_mut(&mut *self.data).as_slice_of_cells();
        ids.map(|i| &cells[i])
    }
}

#[doc(hidden)]
pub trait Bind<'a, 'w, I> {
    type Bound;
    fn bind(self, rows: &'a [usize]) -> Self::Bound;
}

impl<'a, 'w, I> Bind<'a, 'w, I> for HNil {
    type Bound = HNil;
    #[inline]
    fn bind(self, _: &'a [usize]) -> HNil {
        HNil
    }
}
impl<'a, 'w, I, H: Slices, T: Bind<'a, 'w, I>> Bind<'a, 'w, I> for HCons<H, T> {
    type Bound = HCons<Indexed<'a, 'w, I, H::Output>, T::Bound>;
    #[inline]
    fn bind(self, rows: &'a [usize]) -> Self::Bound {
        HCons {
            head: Indexed {
                rows,
                data: self.head.slices(),
                brand: PhantomData,
            },
            tail: self.tail.bind(rows),
        }
    }
}

pub trait IndexedColumns<'w, A: ArchList, I: Index, Reads, Proof> {
    fn indexed_mut<'a, S, V>(&'a mut self) -> <<V::Output as View>::Cols as Bind<'a, 'w, I>>::Bound
    where
        S: Schema + 'a,
        A::Store: Selector<Archetype<S>, I>,
        S::Cols: ToMut<'a>,
        V: ToMut<'a, Output: View>,
        HList![V]: SplitViews<
                'a,
                <S::Cols as ToMut<'a>>::Output,
                Reads,
                Proof,
                Selected = HList![<V::Output as View>::Cols],
            >,
        <V::Output as View>::Cols: Bind<'a, 'w, I>;
}
impl<'w, A: ArchList, I: Index, Reads, Proof> IndexedColumns<'w, A, I, Reads, Proof>
    for World<'w, A>
{
    #[inline]
    fn indexed_mut<'a, S, V>(&'a mut self) -> <<V::Output as View>::Cols as Bind<'a, 'w, I>>::Bound
    where
        S: Schema + 'a,
        A::Store: Selector<Archetype<S>, I>,
        S::Cols: ToMut<'a>,
        V: ToMut<'a, Output: View>,
        HList![V]: SplitViews<
                'a,
                <S::Cols as ToMut<'a>>::Output,
                Reads,
                Proof,
                Selected = HList![<V::Output as View>::Cols],
            >,
        <V::Output as View>::Cols: Bind<'a, 'w, I>,
    {
        let (cols, rows) = self.store.get_mut().indexed_parts_mut();
        let (selected, _) = <HList![V] as SplitViews<'a, _, Reads, Proof>>::prepare(cols.to_mut());
        selected.head.bind(rows)
    }
}
