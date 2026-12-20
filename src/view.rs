mod split;
mod rows;

pub(crate) use rows::Rows;
pub(crate) use split::SplitViews;

use crate::access::Access;
use frunk_core::hlist::{HCons, HNil};

pub trait View: crate::sealed::View {
    type Cols;
    type Items;
    type Writes;

    fn borrow(raw: Self::Cols, row: usize) -> Self::Items;
}

impl crate::sealed::View for HNil {}
impl View for HNil {
    type Cols = HNil;
    type Items = HNil;
    type Writes = HNil;

    #[inline(always)]
    fn borrow(_cols: Self::Cols, _row: usize) -> Self::Items {
        HNil
    }
}

impl<H: Access, T: View> crate::sealed::View for HCons<H, T> {}
impl<H, T> View for HCons<H, T>
where H: Access, T: View {
    type Cols = HCons<H::Column, T::Cols>;
    type Items = HCons<H::Item, T::Items>;
    type Writes = H::Writes<T::Writes>;

    #[inline]
    fn borrow(cols: Self::Cols, row: usize) -> Self::Items {
        HCons {
            head: H::borrow(cols.head, row),
            tail: T::borrow(cols.tail, row),
        }
    }
}

