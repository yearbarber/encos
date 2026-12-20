use frunk_core::HList;
use frunk_core::hlist::HCons;
use frunk_core::traits::ToMut;
use crate::archetype::Archetype;
use crate::archlist::ArchList;
use crate::schema::Schema;
use crate::view::{Rows, SplitViews, View};
use crate::world::World;

pub struct Tables<'a, T>(&'a mut T);
pub struct Table<'a, S: Schema>(&'a mut Archetype<S>);

impl<A: ArchList> World<'_, A> {
    pub fn __encos_tables(&mut self) -> Tables<'_, A::Store> {
        Tables(&mut self.store)
    }
}

impl<'a, S: Schema, T> Tables<'a, HCons<Archetype<S>, T>> {
    pub fn split(self) -> (Table<'a, S>, Tables<'a, T>) {
        (Table(&mut self.0.head), Tables(&mut self.0.tail))
    }
}

pub trait QueryOne<'a, S: Schema + 'a, Reads, Proof> {
    fn items<V>(self) -> impl Iterator<Item = <V::Output as View>::Items>
    where
        V: ToMut<'a, Output: View>,
        S::Cols: ToMut<'a>,
        HList![V]: SplitViews<
            'a,
            <S::Cols as ToMut<'a>>::Output,
            Reads,
            Proof,
            Selected = HList![<V::Output as View>::Cols],
        >,
        <V::Output as View>::Cols: Rows<Row=<V::Output as View>::Items>;
}

impl<'a, S: Schema + 'a, Reads, Proof> QueryOne<'a, S, Reads, Proof> for Table<'a, S> {
    fn items<V>(self) -> impl Iterator<Item = <V::Output as View>::Items>
    where
        V: ToMut<'a, Output: View>,
        S::Cols: ToMut<'a>,
        HList![V]: SplitViews<
            'a,
            <S::Cols as ToMut<'a>>::Output,
            Reads,
            Proof,
            Selected=HList![<V::Output as View>::Cols],
        >,
        <V::Output as View>::Cols: Rows<Row = <V::Output as View>::Items>,
    {
        let (cols, ids) = self.0.parts_mut();
        let (views, _) = <HList![V] as SplitViews<'a, _, Reads, Proof>>::prepare(cols.to_mut());
        views.head.rows().take(ids.len())
    }
}