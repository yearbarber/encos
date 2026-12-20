use encos::prelude::*;

struct Position(i32);
struct Velocity(i32);
struct Tint(u8);
struct Sleeping;
struct Ghost;

registry!(Game {
    Ball: [Position, Velocity],
    Actor: [Velocity, Tint, Position],
    Wall: [Position],
    Paused: [Position, Velocity, Sleeping],
    Empty: [],
});

#[test]
fn matches_required_extra_excluded_and_optional_columns() {
    World::<Game>::run(|mut w| {
        let b = w.spawn(hlist![Position(10), Velocity(2)]);
        let a = w.spawn(hlist![Velocity(3), Tint(7), Position(20)]);
        let wall = w.spawn(hlist![Position(5)]);
        let paused = w.spawn(hlist![Position(6), Velocity(12), Sleeping]);
        let mut seen = Vec::new();
        for_matching_mut!(w, Game, [&mut Position, &Velocity],
            with [], without [Sleeping], optional Tint, |row, tint| {
                let hlist_pat![p, v] = row;
                p.0 += v.0;
                seen.push((p.0,tint.map(|t| t.0)));
            }
        );
        assert_eq!(seen, [(12, None), (23, Some(7))]);
        let mut explicit = Vec::new();
        for_tables_mut!(w, [Ball, Actor], request![&Position], |row| {
            explicit.push(row.head.0);
        });
        assert_eq!(explicit, [12, 23]);
        assert_eq!(w.get::<Position>(&b).0, 12);
        assert_eq!(w.get::<Position>(&a).0, 23);
        assert_eq!(w.get::<Position>(&wall).0, 5);
        assert_eq!(w.get::<Position>(&paused).0, 6);
    });
}

#[test]
fn extra_requirements_and_unmatched_queries() {
    World::<Game>::run(|mut w| {
        let _b = w.spawn(hlist![Position(10), Velocity(2)]);
        let _a = w.spawn(hlist![Velocity(3), Tint(7), Position(20)]);
        let _e = w.spawn_nil();
        let mut seen = Vec::new();
        for_matching_mut!(w,Game,[&Position,],with [Tint],without [],|row| {
            seen.push(row.head.0);
        });
        assert_eq!(seen, [20]);
        let _ghost = Ghost;
        let mut ghosts = 0;
        for_matching_mut!(w,Game,[&Ghost],with [],without [],|_row| { ghosts+=1; });
        assert_eq!(ghosts, 0);
        let mut all = 0;
        for_matching_mut!(w,Game,[],with [],without [],|_row| {all+=1;});
        assert_eq!(all, 3);
    });
}
