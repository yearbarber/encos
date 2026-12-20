use frunk_core::hlist::{HCons, HNil};

pub trait Rows {
    type Row;
    
    fn rows(self) -> impl Iterator<Item = Self::Row>;
}

impl Rows for HNil {
    type Row = HNil;
    
    #[inline(always)]
    fn rows(self) -> impl Iterator<Item = HNil> {
        std::iter::repeat(HNil)
    }
}

impl<H: IntoIterator, T: Rows> Rows for HCons<H, T> {
    type Row = HCons<H::Item, T::Row>;
    
    fn rows(self) -> impl Iterator<Item = Self::Row> {
        self.head
            .into_iter()
            .zip(self.tail.rows())
            .map(|(head, tail)| HCons { head, tail })
    }
}