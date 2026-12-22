use super::{Columns, World, groups::Slices};
use crate::{
    archetype::Archetype,
    archlist::ArchList,
    schema::Schema,
    sealed::Index,
    view::{Rows, SplitViews, View},
};
use frunk_core::{
    HList, hlist,
    hlist::{HCons, HNil, Selector},
    hlist_pat,
    traits::ToMut,
};
use std::ops::Range;

#[doc(hidden)]
pub trait Split: Sized {
    fn split(self, at: usize) -> (Self, Self);
}

impl Split for HNil {
    #[inline]
    fn split(self, _: usize) -> (Self, Self) {
        (HNil, HNil)
    }
}

impl<C> Split for &[C] {
    #[inline]
    fn split(self, at: usize) -> (Self, Self) {
        self.split_at(at)
    }
}

impl<C> Split for &mut [C] {
    #[inline]
    fn split(self, at: usize) -> (Self, Self) {
        self.split_at_mut(at)
    }
}

impl<H: Split, T: Split> Split for HCons<H, T> {
    #[inline]
    fn split(self, at: usize) -> (Self, Self) {
        let (x, y) = self.head.split(at);
        let (xs, ys) = self.tail.split(at);
        (hlist![x, ...xs], hlist![y, ...ys])
    }
}

fn chunks<C: Split + Send>(
    cols: C,
    rows: Range<usize>,
    min_rows: usize,
    visit: &(impl Fn(Range<usize>, C) + Sync),
) {
    let half = rows.len() / 2;
    if half < min_rows {
        visit(rows, cols);
        return;
    }
    let (a, b) = cols.split(half);
    let mid = rows.start + half;
    rayon::join(
        || chunks(a, rows.start..mid, min_rows, visit),
        || chunks(b, mid..rows.end, min_rows, visit),
    );
}

type Batch<'a, V> = <<<V as ToMut<'a>>::Output as View>::Cols as Slices>::Output;

pub trait Parallel<'w, A: ArchList, I: Index, Reads, Proof>:
    Columns<'w, A, I, Reads, Proof>
{
            #[inline]
    fn par_chunks_mut<'a, S, V>(
        &'a mut self,
        min_rows: usize,
        visit: impl Fn(Range<usize>, Batch<'a, V>) + Sync,
    ) where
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
        <V::Output as View>::Cols: Slices,
        Batch<'a, V>: Split + Send,
    {
        let (n, hlist_pat![cols]) = self.columns_mut::<S, HList![V]>();
        if n == 0 {
            return;
        }
        let min_rows = min_rows.max(1);
        if n / 2 < min_rows {
            visit(0..n, cols);
            return;
        }

                let workers = rayon::current_num_threads();
        if workers == 1 {
            visit(0..n, cols);
            return;
        }
        chunks(cols, 0..n, min_rows.max(n / (workers * 4)), &visit);
    }

        #[inline]
    fn par_for_each_mut<'a, S, V>(
        &'a mut self,
        min_rows: usize,
        visit: impl Fn(<V::Output as View>::Items) + Sync,
    ) where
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
        <V::Output as View>::Cols: Slices,
        Batch<'a, V>: Split + Send + Rows<Row = <V::Output as View>::Items>,
    {
        self.par_chunks_mut::<S, V>(min_rows, |range, cols| {
                        cols.rows().take(range.len()).for_each(&visit);
        });
    }
}

impl<'w, A: ArchList, I: Index, Reads, Proof> Parallel<'w, A, I, Reads, Proof> for World<'w, A> {}

#[doc(hidden)]
pub trait Jobs<Inputs> {
    type Output;
    fn run(self, inputs: Inputs) -> Self::Output;
}

impl Jobs<HNil> for HNil {
    type Output = HNil;
    #[inline]
    fn run(self, _: HNil) -> HNil {
        HNil
    }
}

impl<F: FnOnce(H) -> R, H, R> Jobs<HList![H]> for HList![F] {
    type Output = HList![R];
    #[inline]
    fn run(self, inputs: HList![H]) -> Self::Output {
        hlist![(self.head)(inputs.head)]
    }
}

impl<F, G, Rest, H, T, R> Jobs<HCons<H, T>> for HCons<F, HCons<G, Rest>>
where
    H: Send,
    T: Send,
    F: FnOnce(H) -> R + Send,
    R: Send,
    HCons<G, Rest>: Jobs<T, Output: Send> + Send,
{
    type Output = HCons<R, <HCons<G, Rest> as Jobs<T>>::Output>;
    #[inline]
    fn run(self, inputs: HCons<H, T>) -> Self::Output {
        let (head, tail) = rayon::join(|| (self.head)(inputs.head), || self.tail.run(inputs.tail));
        HCons { head, tail }
    }
}

pub trait RunParallel<'w, A: ArchList, I: Index, Reads, Proof, Systems> {
            fn run_parallel<'a, S, Requests>(&'a mut self, systems: Systems) -> Systems::Output
    where
        S: Schema + 'a,
        A::Store: Selector<Archetype<S>, I>,
        S::Cols: ToMut<'a>,
        Requests: SplitViews<'a, <S::Cols as ToMut<'a>>::Output, Reads, Proof>,
        Requests::Selected: Slices,
        Systems: Jobs<<Requests::Selected as Slices>::Output>;
}

impl<'w, A: ArchList, I: Index, Reads, Proof, Systems> RunParallel<'w, A, I, Reads, Proof, Systems>
    for World<'w, A>
{
    #[inline]
    fn run_parallel<'a, S, Requests>(&'a mut self, systems: Systems) -> Systems::Output
    where
        S: Schema + 'a,
        A::Store: Selector<Archetype<S>, I>,
        S::Cols: ToMut<'a>,
        Requests: SplitViews<'a, <S::Cols as ToMut<'a>>::Output, Reads, Proof>,
        Requests::Selected: Slices,
        Systems: Jobs<<Requests::Selected as Slices>::Output>,
    {
        self.flush();
        let (_, inputs) = self.columns_mut::<S, Requests>();
        systems.run(inputs)
    }
}
