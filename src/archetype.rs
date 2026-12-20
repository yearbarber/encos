use std::collections::TryReserveError;
use frunk_core::hlist::{Sculptor, Selector};
use frunk_core::traits::{ToMut, ToRef};
use crate::entity::{EntityId};
use crate::schema::Schema;
use crate::view::{SplitViews, View};

// maybe we can combine free_ids and id_to_row here?
pub struct Archetype<S: Schema> {
    cols: S::Cols,

    free_ids: Vec<EntityId>,

    id_to_row: Vec<usize>,
    row_to_id: Vec<EntityId>,
}

impl<S: Schema> Default for Archetype<S>
where S::Cols: Default
{
    #[inline]
    fn default() -> Self {
        Self {
            cols: S::Cols::default(),
            free_ids: vec![],
            id_to_row: vec![],
            row_to_id: vec![],
        }
    }
}

impl<S: Schema> Archetype<S> {
    fn alloc_id(&mut self) -> EntityId {
        match self.free_ids.pop() {
            Some(id) => {
                self.id_to_row[id.inner()] = self.row_to_id.len();
                self.row_to_id.push(id.clone());

                id
            },
            None => {
                let id = self.id_to_row.len();
                self.id_to_row.push(
                    self.row_to_id.len()
                );

                let id = EntityId::new(id);
                self.row_to_id.push(id.clone());

                id
            }
        }
    }

    pub(crate) fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
        let fresh = additional.saturating_sub(self.free_ids.len());

        self.row_to_id.try_reserve(additional)?;
        self.id_to_row.try_reserve(fresh)?;
        self.free_ids.try_reserve(self.row_to_id.len() + fresh)?;

        S::try_reserve(&mut self.cols, additional)
    }

    pub(crate) fn push(&mut self, row: S) -> EntityId {
        S::push(&mut self.cols, row);

        self.alloc_id()
    }

    pub(crate) fn get<C, I>(&self, id: &EntityId) -> &C
    where S::Cols: Selector<Vec<C>, I> {
        let row = self.id_to_row[id.inner()];

        &S::get(&self.cols)[row]
    }

    pub(crate) fn get_mut<C, I>(&mut self, id: &EntityId) -> &mut C
    where S::Cols: Selector<Vec<C>, I> {
        let row = self.id_to_row[id.inner()];

        &mut S::get_mut(&mut self.cols)[row]
    }

    pub(crate) fn view<'a, V, Proof>(&'a self, id: &EntityId) -> V::Items
    where
        V: View,
        S::Cols: ToRef<'a, Output: Sculptor<V::Cols, Proof>>
    {
        let row = self.id_to_row[id.inner()];
        let cols = self.cols.to_ref()
            .sculpt()
            .0;

        V::borrow(cols, row)
    }

    pub(crate) fn views_mut<'a, Requests, Reads, Proof>(
        &'a mut self,
        id: &EntityId,
    ) -> Requests::Items
    where
        S::Cols: ToMut<'a>,
        Requests: SplitViews<'a, <S::Cols as ToMut<'a>>::Output, Reads, Proof>,
    {
        let row = self.id_to_row[id.inner()];

        let (selected, _) = Requests::prepare(self.cols.to_mut());
        Requests::borrow_all(selected, row)
    }

    pub(crate) fn get_many_mut<C, J, const N: usize>(
        &mut self,
        ids: [&EntityId; N],
    ) -> Result<[&mut C; N], std::slice::GetDisjointMutError>
    where
        S::Cols: Selector<Vec<C>, J>,
    {
        let rows = ids.map(|id| self.id_to_row[id.inner()]);
        S::get_mut(&mut self.cols).get_disjoint_mut(rows)
    }

    pub(crate) fn parts(&self) -> (&S::Cols, &[EntityId]) {
        (&self.cols, &self.row_to_id)
    }

    pub(crate) fn parts_mut(&mut self) -> (&mut S::Cols, &[EntityId]) {
        (&mut self.cols, &self.row_to_id)
    }

    pub(crate) fn swap_remove(&mut self, id: EntityId) -> S {
        let row = self.id_to_row[id.inner()];

        let value = S::swap_remove(&mut self.cols, row);
        self.row_to_id.swap_remove(row);

        if let Some(moved) = self.row_to_id.get(row) {
            self.id_to_row[moved.inner()] = row;
        }

        self.free_ids.push(id);

        value
    }
}
