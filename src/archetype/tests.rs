use super::{Archetype, EntityId, borrow_rows};
use frunk_core::{HList, hlist};
use std::{
    array,
    slice::GetDisjointMutError::{IndexOutOfBounds, OverlappingIndices},
};

fn check<const N: usize>(mut rows: [usize; N]) {
    let len = rows.iter().max().copied().unwrap_or(0) + 1;
    let mut col: Vec<_> = (0..len).collect();
    let mut seed = 12345u64;
    for visit in 0..20 {
        let items = borrow_rows(&mut col, rows).unwrap();
        for (i, x) in items.into_iter().enumerate() {
            assert_eq!(*x, rows[i] + visit);
            *x += 1;
        }
        if N > 1 {
            let mut duplicate = rows;
            duplicate[N - 1] = rows[N / 3];
            assert_eq!(
                borrow_rows(&mut col, duplicate).unwrap_err(),
                OverlappingIndices
            );
        }
        if N != 0 {
            let mut bad = rows;
            bad[N - 1] = len;
            assert_eq!(borrow_rows(&mut col, bad).unwrap_err(), IndexOutOfBounds);
        }
        for i in (1..N).rev() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            rows.swap(i, seed as usize % (i + 1));
        }
    }
}

#[test]
fn ordered_and_shuffled_groups_preserve_the_input_order() {
    check([]);
    check([1]);
    check(array::from_fn::<_, 23, _>(|i| i * 3));
    check(array::from_fn::<_, 24, _>(|i| i * 2));
    check(array::from_fn::<_, 32, _>(|i| 3 + i));
    check(array::from_fn::<_, 33, _>(|i| 5 + i * 3));
    check(array::from_fn::<_, 45, _>(|i| 1 + i * 17));
    check(array::from_fn::<_, 129, _>(|i| 5 + i * 29));
    check(array::from_fn::<_, 257, _>(|i| i * 8));
}

#[test]
fn bit_and_span_boundaries() {
    check(array::from_fn::<_, 1024, _>(|i| 91 + i));
    check(array::from_fn::<_, 1025, _>(|i| 91 + i));
    for last in [254, 255, 256, 257, 1023, 1024] {
        let mut rows = array::from_fn::<_, 64, _>(|i| i);
        rows[63] = last;
        check(rows);
    }
    for last in [1023, 1024, 1025] {
        let mut rows = array::from_fn::<_, 256, _>(|i| i);
        rows[255] = last;
        check(rows);
    }
}

#[test]
fn very_large_row_numbers_arent_truncated() {
        let base = usize::MAX / 16;
    let mut col = vec![(); base + 80];
    let mut rows = array::from_fn::<_, 40, _>(|i| base + i);
    rows[39] = 0;
    assert!(borrow_rows(&mut col, rows).is_ok());
    rows[39] = base + 80;
    assert_eq!(borrow_rows(&mut col, rows).unwrap_err(), IndexOutOfBounds);
    rows[39] = 0;
    rows[35] = base + 5;
    assert_eq!(borrow_rows(&mut col, rows).unwrap_err(), OverlappingIndices);
}

#[test]
fn the_maps_are_inverses_for_live_and_vacant_slots() {
    type Row = HList![usize, u64];
    let mut table = Archetype::<Row>::default();
    let check = |t: &Archetype<Row>| {
        assert_eq!(t.parts().1.len(), t.len);
        assert_eq!(t.cols.head.len(), t.len);
        assert_eq!(t.cols.tail.head.len(), t.len);
        assert_eq!(t.id_to_row.len(), t.row_to_id.len());
        assert!(t.cols.head.capacity() >= t.row_to_id.len());
        assert!(t.cols.tail.head.capacity() >= t.row_to_id.len());
        for (row, id) in t.row_to_id.iter().enumerate() {
            assert_eq!(t.id_to_row[id.inner()], row);
        }
    };
    for n in [1024, 7, 203, 128, 2000] {
        table.try_reserve(n).unwrap();
        let mut ids: Vec<EntityId> = (0..n).map(|i| table.push(hlist![i, i as u64])).collect();
        check(&table);
        for i in 0..n / 2 {
            let index = (17 * i + 1) % ids.len();
            let slot = ids.swap_remove(index);
            table.swap_remove(slot);
            assert_eq!(table.row_to_id[table.len].inner(), slot.inner());
            check(&table);
        }
        let mut some = ids.split_off(ids.len() / 2);
        table.remove_queued(&mut some);
        assert!(some.is_empty());
        check(&table);
        ids.reverse();
        table.remove_queued(&mut ids);
        assert!(ids.is_empty());
        assert_eq!(table.len, 0);
        check(&table);
    }
}
