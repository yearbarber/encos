use frunk_core::hlist::{HCons, HList, HNil, Selector};
use std::collections::TryReserveError;

pub trait Schema: Sized + super::sealed::Schema {
    type Cols: HList;

    fn push(cols: &mut Self::Cols, row: Self);

    fn get<C, I>(cols: &Self::Cols) -> &[C]
    where
        Self::Cols: Selector<Vec<C>, I>,
    {
        cols.get()
    }

    fn get_mut<C, I>(cols: &mut Self::Cols) -> &mut [C]
    where
        Self::Cols: Selector<Vec<C>, I>,
    {
        cols.get_mut()
    }

    fn swap_remove(cols: &mut Self::Cols, i: usize) -> Self;

    #[doc(hidden)]
    fn clear(cols: &mut Self::Cols);

    fn try_reserve(cols: &mut Self::Cols, additional: usize) -> Result<(), TryReserveError>;
}

impl super::sealed::Schema for HNil {}
impl Schema for HNil {
    type Cols = HNil;

    #[inline(always)]
    fn push(_: &mut HNil, _: HNil) {}

    #[inline(always)]
    fn swap_remove(_: &mut HNil, _: usize) -> HNil {
        HNil
    }

    #[inline(always)]
    fn clear(_: &mut HNil) {}

    #[inline(always)]
    fn try_reserve(_cols: &mut Self::Cols, _additional: usize) -> Result<(), TryReserveError> {
        Ok(())
    }
}

impl<H, T: Schema> super::sealed::Schema for HCons<H, T> {}
impl<H, T: Schema> Schema for HCons<H, T> {
    type Cols = HCons<Vec<H>, T::Cols>;

    #[inline]
    fn push(cols: &mut Self::Cols, row: Self) {
        cols.head.push(row.head);

        T::push(&mut cols.tail, row.tail);
    }

    #[inline]
    fn swap_remove(cols: &mut Self::Cols, i: usize) -> Self {
        HCons {
            head: cols.head.swap_remove(i),
            tail: T::swap_remove(&mut cols.tail, i),
        }
    }

    #[inline]
    fn clear(cols: &mut Self::Cols) {
        cols.head.clear();
        T::clear(&mut cols.tail);
    }

    #[inline]
    fn try_reserve(cols: &mut Self::Cols, additional: usize) -> Result<(), TryReserveError> {
        cols.head.try_reserve(additional)?;

        T::try_reserve(&mut cols.tail, additional)
    }
}
