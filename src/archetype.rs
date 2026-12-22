use crate::entity::EntityId;
use crate::schema::Schema;
use crate::view::{SplitViews, View};
use crate::world::Pair;
use frunk_core::hlist::{Sculptor, Selector};
use frunk_core::traits::{ToMut, ToRef};
use std::collections::TryReserveError;

pub struct Archetype<S: Schema> {
    cols: S::Cols,

        len: usize,
    id_to_row: Vec<usize>,
    row_to_id: Vec<EntityId>,
}

impl<S: Schema> Default for Archetype<S>
where
    S::Cols: Default,
{
    #[inline]
    fn default() -> Self {
        Self {
            cols: S::Cols::default(),
            len: 0,
            id_to_row: vec![],
            row_to_id: vec![],
        }
    }
}

impl<S: Schema> Archetype<S> {
    #[inline]
    fn alloc_id(&mut self) -> EntityId {
        let row = self.len;
        let id = if let Some(&id) = self.row_to_id.get(row) {
            id
        } else {
            let id = EntityId::new(row);
            self.id_to_row.push(row);
            self.row_to_id.push(id);
            id
        };
        self.len += 1;
        id
    }

    #[inline]
    pub(crate) fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
        let vacant = self.row_to_id.len() - self.len;
                if additional <= vacant {
            return Ok(());
        }
        let fresh = additional - vacant;
        self.id_to_row.try_reserve(fresh)?;
        self.row_to_id.try_reserve(fresh)?;
        S::try_reserve(&mut self.cols, additional)
    }

    pub(crate) fn push(&mut self, row: S) -> EntityId {
        S::push(&mut self.cols, row);

        self.alloc_id()
    }

    pub(crate) fn get<C, I>(&self, id: EntityId) -> &C
    where
        S::Cols: Selector<Vec<C>, I>,
    {
        let row = self.id_to_row[id.inner()];

        &S::get(&self.cols)[row]
    }

    pub(crate) fn get_mut<C, I>(&mut self, id: EntityId) -> &mut C
    where
        S::Cols: Selector<Vec<C>, I>,
    {
        let row = self.id_to_row[id.inner()];

        &mut S::get_mut(&mut self.cols)[row]
    }

    pub(crate) fn view<'a, V, Proof>(&'a self, id: EntityId) -> V::Items
    where
        V: View,
        S::Cols: ToRef<'a, Output: Sculptor<V::Cols, Proof>>,
    {
        let row = self.id_to_row[id.inner()];
        let cols = self.cols.to_ref().sculpt().0;

        V::borrow(cols, row)
    }

    pub(crate) fn views_mut<'a, Requests, Reads, Proof>(
        &'a mut self,
        id: EntityId,
    ) -> Requests::Items
    where
        S::Cols: ToMut<'a>,
        Requests: SplitViews<'a, <S::Cols as ToMut<'a>>::Output, Reads, Proof>,
    {
        let row = self.id_to_row[id.inner()];

        let (selected, _) = Requests::prepare(self.cols.to_mut());
        Requests::borrow_all(selected, row)
    }

    #[inline]
    pub(crate) fn get_many_mut<C, J, const N: usize>(
        &mut self,
        ids: [EntityId; N],
    ) -> Result<[&mut C; N], std::slice::GetDisjointMutError>
    where
        S::Cols: Selector<Vec<C>, J>,
    {
        let rows = ids.map(|id| self.id_to_row[id.inner()]);

        borrow_rows(S::get_mut(&mut self.cols), rows)
    }

    #[inline]
    pub(crate) fn get_pair_mut<C, K>(&mut self, a: EntityId, b: EntityId) -> Pair<&mut C>
    where
        S::Cols: Selector<Vec<C>, K>,
    {
        let [i, j] = [a, b].map(|id| self.id_to_row[id.inner()]);
        borrow_pair(S::get_mut::<C, K>(&mut self.cols), i, j)
    }

    #[inline]
    pub(crate) fn indexed_parts_mut(&mut self) -> (&mut S::Cols, &[usize]) {
        (&mut self.cols, &self.id_to_row)
    }

    pub(crate) fn parts(&self) -> (&S::Cols, &[EntityId]) {
        (&self.cols, &self.row_to_id[..self.len])
    }

    pub(crate) fn parts_mut(&mut self) -> (&mut S::Cols, &[EntityId]) {
        (&mut self.cols, &self.row_to_id[..self.len])
    }

    pub(crate) fn remove_queued(&mut self, ids: &mut Vec<EntityId>) {
        debug_assert!(!std::mem::needs_drop::<S>());
                if ids.len() == self.len {
            S::clear(&mut self.cols);
            self.len = 0;
            ids.clear();
        } else {
            while let Some(id) = ids.pop() {
                self.swap_remove(id);
            }
        }
    }

    #[inline]
    pub(crate) fn swap_remove(&mut self, id: EntityId) -> S {
        let row = self.id_to_row[id.inner()];

        let value = S::swap_remove(&mut self.cols, row);
        let last = self.len - 1;
        if row != last {
            let moved = self.row_to_id[last];
            self.row_to_id[row] = moved;
            self.id_to_row[moved.inner()] = row;

                        self.row_to_id[last] = id;
            self.id_to_row[id.inner()] = last;
        }
        self.len = last;

        value
    }
}

#[inline]
pub(crate) fn borrow_pair<C>(column: &mut [C], i: usize, j: usize) -> Pair<&mut C> {
    if i == j {
        return Pair::Same(&mut column[i]);
    }

    let [left, right] = column
        .get_disjoint_mut([i, j])
        .expect("distinct live rows must be in bounds");
    Pair::Distinct(left, right)
}

#[inline]
pub(crate) fn borrow_rows<C, const N: usize>(
    column: &mut [C],
    rows: [usize; N],
) -> Result<[&mut C; N], std::slice::GetDisjointMutError> {
    if N < 24 {
        return column.get_disjoint_mut(rows);
    }
    borrow_large_rows(column, rows)
}

#[inline(never)]
fn borrow_large_rows<C, const N: usize>(
    column: &mut [C],
    rows: [usize; N],
) -> Result<[&mut C; N], std::slice::GetDisjointMutError> {
    use std::slice::GetDisjointMutError::{IndexOutOfBounds, OverlappingIndices};

        if rows.is_sorted_by(|a, b| a < b) {
        if rows[N - 1] >= column.len() {
            return Err(IndexOutOfBounds);
        }
        let mut remaining = column;
        let mut start = 0;
        return Ok(rows.map(|row| {
            let (prefix, tail) = std::mem::take(&mut remaining).split_at_mut(row + 1 - start);
            remaining = tail;
            start = row + 1;
            prefix.last_mut().expect("rows are strictly increasing")
        }));
    }

    if N <= 32 {
        return column.get_disjoint_mut(rows);
    }

    let mut output: [Option<&mut C>; N] = [const { None }; N];
    let mut remaining = column;
    let mut start = 0;
    let mut take = |row: usize, original: usize| {
        let offset = row.checked_sub(start).ok_or(OverlappingIndices)?;
        let (item, tail) = std::mem::take(&mut remaining)
            .get_mut(offset..)
            .and_then(<[_]>::split_first_mut)
            .ok_or(IndexOutOfBounds)?;
        output[original] = Some(item);
        remaining = tail;
        start = row + 1;
        Ok(())
    };

        let lo = *rows.iter().min().unwrap();
    let hi = *rows.iter().max().unwrap();
    let bits = N.next_power_of_two().ilog2();
    if N <= 1024 && hi - lo < (4 * N).min(1024) {
        let mut slots = [[0u16; N]; 4];
        let positions = slots.as_flattened_mut();
        let mut occupied = [0u64; 16];
        for (i, row) in rows.into_iter().enumerate() {
            let relative = row - lo;
            let word = &mut occupied[relative / 64];
            let bit = 1 << (relative % 64);
            if *word & bit != 0 {
                return Err(OverlappingIndices);
            }
            *word |= bit;
            positions[relative] = i as u16;
        }

        for (i, &word) in occupied[..=(hi - lo) / 64].iter().enumerate() {
            let mut bits = word;
            while bits != 0 {
                let relative = i * 64 + bits.trailing_zeros() as usize;
                take(lo + relative, positions[relative] as usize)?;
                bits &= bits - 1;
            }
        }
    } else if hi <= usize::MAX >> bits {
                let mut order: [_; N] = std::array::from_fn(|i| (rows[i] << bits) | i);
        order.sort_unstable();
        for entry in order {
            take(entry >> bits, entry & ((1 << bits) - 1))?;
        }
    } else {
                let mut order: [_; N] = std::array::from_fn(|i| i);
        order.sort_unstable_by_key(|&i| rows[i]);
        for i in order {
            take(rows[i], i)?;
        }
    }

    Ok(output.map(|item| item.expect("all positions were visited")))
}

#[cfg(test)]
mod tests;
