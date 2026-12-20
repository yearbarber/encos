use encos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Table {
    People,
    Particles,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Column {
    Position,
    Speed,
    Frame,
}

#[derive(Clone, Copy)]
struct Access {
    table: Table,
    column: Column,
    write: bool,
}

fn conflict(a: &[Access], b: &[Access]) -> bool {
    a.iter().any(|x| {
        b.iter()
            .any(|y| x.table == y.table && x.column == y.column && (x.write || y.write))
    })
}

#[test]
fn a_shared_read_is_compatible_but_a_writer_conflicts_in_the_same_table() {
    let read = Access {
        table: Table::People,
        column: Column::Speed,
        write: false,
    };
    let movement = [
        read,
        Access {
            column: Column::Position,
            write: true,
            ..read
        },
    ];
    let animation = [
        read,
        Access {
            column: Column::Frame,
            write: true,
            ..read
        },
    ];
    let change_speed = [Access {
        write: true,
        ..read
    }];
    let elsewhere = [Access {
        table: Table::Particles,
        write: true,
        ..read
    }];
    assert!(!conflict(&movement, &animation));
    assert!(conflict(&movement, &change_speed));
    assert!(conflict(&change_speed, &animation));
    assert!(conflict(&movement, &movement));
    assert!(!conflict(&movement, &elsewhere));
}

// A real job needs exclusive rows. Build the iterator on the world thread.
// Collecting references costs memory, so measure before adopting this approach.
#[test]
fn workers_update_disjoint_rows_and_join_before_flush() {
    struct Pos(i32);
    struct Speed(i32);
    type Actor = HList![Pos, Speed];
    World::<HList![Actor]>::run(|mut w| {
        let owners: Vec<_> = (0..1025)
            .map(|i| w.spawn(hlist![Pos(i), Speed(3)]))
            .collect();
        let mut rows: Vec<_> = w.query_mut::<Actor, request![&mut Pos, &Speed]>().collect();
        std::thread::scope(|scope| {
            for batch in rows.chunks_mut(256) {
                scope.spawn(move || {
                    for row in batch {
                        row.head.0 += row.tail.head.0;
                    }
                });
            }
        });
        drop(rows);
        for (i, e) in owners.iter().enumerate() {
            assert_eq!(w.get::<Pos>(e).0, i as i32 + 3);
        }
        drop(owners);
        assert_eq!(w.flush(), 1025);
    });
}
