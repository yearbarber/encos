#![forbid(unsafe_code)]
use encos::prelude::*;
struct X(i32);
struct V(i32);
#[derive(Default)]
struct Sleeping;
struct Ghost;
type Resting = Sleeping;
type Speed = V;
type Position = X;
registry!(Game {
    Empty: [],
    Active: [X, V],
    Paused: [V, Sleeping, X],
    Static: [X],
    Elsewhere: [Sleeping],
});
const _: () = {
    assert!(matching_count!(Game, [&Position], with [], without []) == 3);
    assert!(matching_count!(Game, [&mut Position,&Speed], with [], without [Resting]) == 1);
    assert!(matching_count!(Game, [], with [Resting], without []) == 2);
    assert!(matching_count!(Game, [&Ghost], with [], without []) == 0);
    assert!(matching_count!(Game, [], with [], without []) == 5);
};
fn advance(w: &mut World<'_, Game>) {
    for_matching_mut!(w, Game, [&mut Position, &Speed],with [], without [Resting], |row| {
        row.head.0 += row.tail.head.0;
    });
    for_tables_mut!(w, [Static], request![&mut Position], |row| {
        row.head.0 += 10;
    });
}
#[test]
fn declared_types_drive_filters_and_returns() {
    World::<Game>::run(|mut w| {
        let a = w.spawn(hlist![X(1), V(5)]);
        let b = w.spawn(hlist![V(7), Sleeping, X(2)]);
        let c = w.spawn(hlist![X(3)]);
        advance(&mut w);
        assert_eq!(w.get::<X>(&a).0, 6);
        assert_eq!(w.get::<X>(&b).0, 2);
        assert_eq!(w.get::<X>(&c).0, 13);
        let mut selected = Vec::new();
        for_matching_mut!(w,Game,[&mut Position],with [],without [],optional Resting,|row,paused| {
            selected.push((row.head,paused));
        });
        for (x, paused) in selected {
            if paused.is_none() {
                x.0 += 1;
            }
        }
        let mut got = Vec::new();
        for_matching_mut!(w,Game,[&Position],with [],without [],optional Resting,|row,paused| {
            got.push((row.head.0,paused.is_some()));
        });
        assert_eq!(got, [(7, false), (2, true), (14, false)]);
        let mut present = 0;
        for_matching_mut!(w,Game,[],with [Resting],without [],|_row|{present+=1;});
        assert_eq!(present, 1);
        let _ = Ghost;
        let mut ghosts = 0;
        for_matching_mut!(w,Game,[&Ghost],with [],without [],|_row|{ghosts+=1;});
        assert_eq!(ghosts, 0);
    });
}
#[test]
fn same_spelling_in_another_scope_is_a_different_type() {
    struct Sleeping;
    World::<Game>::run(|mut w| {
        let e = w.spawn(hlist![V(1), Resting::default(), X(1)]);
        let mut n = 0;
        for_matching_mut!(w,Game,[],with [],without [Sleeping],|_r|{n+=1;});
        assert_eq!(n, 1);
        drop(e);
    });
}
