use std::ops::Add;
use frunk_core::hlist::{HCons, HNil, Sculptor};
use frunk_core::traits::ToMut;
use crate::sealed::Indices;
use crate::view::View;

pub trait Share {
    type Output: Copy;

    fn share(self) -> Self::Output;
}

impl Share for HNil {
    type Output = HNil;

    #[inline(always)]
    fn share(self) -> Self::Output {
        HNil
    }
}

impl<'a, X, T> Share for HCons<&'a mut Vec<X>, T>
where T: Share
{
    type Output = HCons<&'a Vec<X>, T::Output>;

    #[inline]
    fn share(self) -> Self::Output {
        HCons {
            head: self.head,
            tail: self.tail.share()
        }
    }
}

pub trait SplitViews<'a, C, Reads, Proof> {
    type Selected;
    type Items;

    fn prepare(cols: C) -> (Self::Selected, Reads);
    fn borrow_all(selected: Self::Selected, row: usize) -> Self::Items;
}

impl<'a, C, Reads> SplitViews<'a, C, Reads, HNil> for HNil
where C: Share<Output=Reads>
{
    type Selected = HNil;
    type Items = HNil;

    #[inline]
    fn prepare(cols: C) -> (HNil, Reads) {
        (HNil, cols.share())
    }

    #[inline(always)]
    fn borrow_all(_selected: HNil, _rows: usize) -> HNil {
        HNil
    }
}

impl<'a, V, B, Tail, C, Rest, W, P, Reads, TailProof>
SplitViews<'a, C, Reads, HCons<(W, P), TailProof>> for HCons<V, Tail>
where
    V: ToMut<'a, Output = B>,
    B: View,
    W: Indices,
    P: Indices,
    C: Sculptor<B::Writes, W, Remainder = Rest>,
    Reads: Copy,
    Tail: SplitViews<'a, Rest, Reads, TailProof>,
    B::Writes: Add<Reads, Output: Sculptor<B::Cols, P>>,
{
    type Selected = HCons<B::Cols, Tail::Selected>;
    type Items = HCons<B::Items, Tail::Items>;

    fn prepare(cols: C) -> (Self::Selected, Reads) {
        let (writes, remaining) = cols.sculpt();
        let (tail, shared) = Tail::prepare(remaining);
        let head = (writes + shared).sculpt().0;
        (HCons { head, tail }, shared)
    }

    fn borrow_all(selected: Self::Selected, row: usize) -> Self::Items {
        HCons {
            head: B::borrow(selected.head, row),
            tail: Tail::borrow_all(selected.tail, row),
        }
    }
}