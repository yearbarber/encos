use encos::prelude::*;

struct X(i32);
struct V(i32);
struct Color;
type Ball = HList![X, V];
type Actor = HList![V, Color, X];
type Movement = request![&mut X, &V,];

#[test]
fn an_explicit_list_visits_different_layouts_in_the_given_order() {
    World::<HList![Ball, Actor]>::run(|mut w| {
        let a = w.spawn(hlist![X(9), V(2)]);
        let b = w.spawn(hlist![V(1), Color, X(15)]);
        let mut positions = Vec::new();
        for_tables_mut!(w, [Actor, Ball], Movement, |row| {
            let hlist_pat![x, v] = row;
            x.0 += v.0;
            positions.push(x.0);
        });
        assert_eq!(positions, [16, 11]);
        assert_eq!(w.get::<X>(&a).0, 11);
        assert_eq!(w.get::<X>(&b).0, 16);
    });
}

#[test]
fn shorthand_handles_paths_generics_empty_and_trailing_commas() {
    type Row = HList![Option<String>, i32];
    World::<HList![Row]>::run(|mut w| {
        let e = w.spawn(hlist![Some("hi".to_string()), 1]);
        let hlist_pat![s, n] = w.view_mut::<request![&std::option::Option<String>, &mut i32,]>(&e);
        *n += s.as_ref().unwrap().len() as i32;
        assert_eq!(w.view::<request![]>(&e), HNil);
        assert_eq!(w.get::<i32>(&e), &3);
    });
}
