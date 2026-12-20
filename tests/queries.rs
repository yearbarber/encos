use encos::world::Pluck;
use encos::{
    access::{Read, Write},
    world::{Query, WorldViews, with_world},
};
use frunk_core::{HList, hlist, hlist::HNil, hlist_pat};

struct Pos(i32);
struct Vel(i32);
struct Tag;
type Actor = HList![Vel, Tag, Pos];
type Ball = HList![Vel, Pos];
type Tables = HList![Actor, HNil, Ball];
type Move = HList![Write<Pos>, Read<Vel>];
type ReadBoth = HList![Read<Pos>, Read<Vel>];

fn actor(x: i32) -> Actor {
    hlist![Vel(x + 1), Tag, Pos(x)]
}

#[test]
fn empty_requests_stop_at_the_live_count_even_for_zero_columns() {
    with_world::<Tables, _, _>(|mut w| {
        assert_eq!(w.query::<Actor, ReadBoth>().count(), 0);
        assert_eq!(w.query_mut::<HNil, HNil>().take(10).count(), 0);
        let owners = (0..5).map(|_| w.spawn_nil()).collect::<Vec<_>>();
        let full = w.spawn(actor(2));
        assert_eq!(w.query::<HNil, HNil>().take(10).count(), 5);
        assert_eq!(w.query_mut::<HNil, HNil>().take(10).count(), 5);
        assert_eq!(w.query::<Actor, HNil>().take(10).count(), 1);
        drop(owners);
        assert_eq!(w.query::<HNil, HNil>().take(10).count(), 5);
        assert_eq!(w.flush(), 5);
        assert_eq!(w.query::<HNil, HNil>().take(10).count(), 0);
        drop(full);
    });
}

#[test]
fn two_mutable_results_can_both_remain_live() {
    with_world::<Tables, _, _>(|mut w| {
        let a = w.spawn(actor(1));
        let b = w.spawn(actor(4));
        {
            let mut rows = w.query_mut::<Actor, Move>();
            let hlist_pat![x, v] = rows.next().unwrap();
            let hlist_pat![y, u] = rows.next().unwrap();
            assert!(rows.next().is_none());
            x.0 += v.0;
            y.0 -= u.0;
        }
        assert_eq!(w.view::<ReadBoth>(&a).head.0, 3);
        assert_eq!(w.view::<ReadBoth>(&b).head.0, -1);
    });
}

#[test]
fn selected_table_matches_point_lookups_after_swap_and_migration() {
    with_world::<Tables, _, _>(|mut w| {
        let a = w.spawn(actor(10));
        let b = w.spawn(actor(20));
        let c = w.spawn(actor(30));
        let d = w.spawn(actor(40));
        let _ = w.destroy(b);
        let (ball, _): (_, Tag) = w.pluck(c);
        for hlist_pat![x, v] in w.query_mut::<Actor, Move>() {
            x.0 += v.0;
        }
        let mut actual = w
            .query::<Actor, ReadBoth>()
            .map(|hlist_pat![x, v]| (x.0, v.0))
            .collect::<Vec<_>>();
        actual.sort();
        let expected = [&a, &d].map(|owner| {
            let hlist_pat![x, v] = w.view::<ReadBoth>(owner);
            (x.0, v.0)
        });
        assert_eq!(actual, expected);
        assert_eq!(actual, [(21, 11), (81, 41)]);
        assert_eq!(w.view::<ReadBoth>(&ball).head.0, 30);
        assert_eq!(w.query::<Ball, ReadBoth>().count(), 1);
    });
}

#[test]
fn delayed_rows_are_visible_until_a_flush() {
    with_world::<Tables, _, _>(|mut w| {
        let e = w.spawn(actor(6));
        drop(e);
        assert_eq!(w.query::<Actor, ReadBoth>().next().unwrap().head.0, 6);
        assert_eq!(w.flush(), 1);
        assert!(w.query::<Actor, ReadBoth>().next().is_none());
    });
}

#[test]
fn borrowed_components_can_feed_a_query() {
    let label = String::from("rust");
    type Data<'a> = HList![usize, &'a str];
    with_world::<HList![Data<'_>], _, _>(|mut w| {
        let e = w.spawn(hlist![0usize, label.as_str()]);
        for hlist_pat![s, n] in w.query_mut::<Data<'_>, HList![Read<&str>, Write<usize>]>() {
            *n = s.len();
        }
        assert_eq!(w.destroy(e).head, 4);
    });
}
