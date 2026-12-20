use std::marker::PhantomData;
use frunk_core::hlist::HCons;

pub struct Read<T>(PhantomData<fn(T) -> T>);
pub struct Write<T>(PhantomData<fn(T) -> T>);

pub trait Access: crate::sealed::Access {
    type Column;
    type Item;
    type Writes<Tail>;

    fn borrow(column: Self::Column, row: usize) -> Self::Item;
}

impl<T> crate::sealed::Access for &Read<T> {}
impl<'a, T> Access for &'a Read<T> {
    type Column = &'a Vec<T>;
    type Item = &'a T;
    type Writes<Tail> = Tail;

    #[inline(always)]
    fn borrow(column: Self::Column, row: usize) -> Self::Item {
        &column[row]
    }
}

impl<T> crate::sealed::Access for &mut Read<T> {}
impl<'a, T> Access for &'a mut Read<T> {
    type Column = &'a Vec<T>;
    type Item = &'a T;
    type Writes<Tail> = Tail;

    #[inline(always)]
    fn borrow(column: Self::Column, row: usize) -> Self::Item {
        &column[row]
    }
}

impl<T> crate::sealed::Access for &mut Write<T> {}
impl<'a, T> Access for &'a mut Write<T> {
    type Column = &'a mut Vec<T>;
    type Item = &'a mut T;
    type Writes<Tail> = HCons<Self::Column, Tail>;

    #[inline(always)]
    fn borrow(column: Self::Column, row: usize) -> Self::Item {
        &mut column[row]
    }
}