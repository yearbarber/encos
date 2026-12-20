use crate::{
    archetype::Archetype, archlist::ArchList, schema::Schema, sealed::Index, view::SplitViews,
    world::World,
};
use frunk_core::{
    hlist::{HCons, HNil, Selector},
    traits::ToMut,
};

pub trait Slices {
    type Output;
    fn slices(self) -> Self::Output;
}

impl Slices for HNil {
    type Output = HNil;
    
    #[inline(always)]
    fn slices(self) -> HNil {
        HNil
    }
}
impl<'a, C> Slices for &'a Vec<C> {
    type Output = &'a [C];
    
    #[inline(always)]
    fn slices(self) -> Self::Output {
        self.as_slice()
    }
}
impl<'a, C> Slices for &'a mut Vec<C> {
    type Output = &'a mut [C];
    
    #[inline(always)]
    fn slices(self) -> Self::Output {
        self.as_mut_slice()
    }
}
impl<H: Slices, T: Slices> Slices for HCons<H, T> {
    type Output = HCons<H::Output, T::Output>;
    
    #[inline]
    fn slices(self) -> Self::Output {
        HCons {
            head: self.head.slices(),
            tail: self.tail.slices(),
        }
    }
}

pub trait Columns<'w, A: ArchList, I: Index, Reads, Proof> {
    fn columns_mut<'a, S, Requests>(
        &'a mut self,
    ) -> (usize, <Requests::Selected as Slices>::Output)
    where
        S: Schema + 'a,
        A::Store: Selector<Archetype<S>, I>,
        S::Cols: ToMut<'a>,
        Requests: SplitViews<'a, <S::Cols as ToMut<'a>>::Output, Reads, Proof>,
        Requests::Selected: Slices;
}

impl<'w, A: ArchList, I: Index, Reads, Proof> Columns<'w, A, I, Reads, Proof> for World<'w, A> {
    #[inline]
    fn columns_mut<'a, S, Requests>(&'a mut self) -> (usize, <Requests::Selected as Slices>::Output)
    where
        S: Schema + 'a,
        A::Store: Selector<Archetype<S>, I>,
        S::Cols: ToMut<'a>,
        Requests: SplitViews<'a, <S::Cols as ToMut<'a>>::Output, Reads, Proof>,
        Requests::Selected: Slices,
    {
        let (cols, ids) = self.store.get_mut().parts_mut();
        let (keys, _) = Requests::prepare(cols.to_mut());
        (ids.len(), keys.slices())
    }
}
