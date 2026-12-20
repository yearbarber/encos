#![forbid(unsafe_code)]
use encos::prelude::*;
struct X(u64);
struct V(u64);
struct Frame(u64);
struct Unshared(std::rc::Rc<i32>);
type Actor = HList![Frame, Unshared, V, X];
type Tables = HList![Actor, HNil];
type Move = request![&mut X, &V];
type Animate = request![&V, &mut Frame];
#[test]
fn share_only_the_selected_inputs() {
    World::<Tables>::run(|mut w| {
        let owners: Vec<_> = (0..1025)
            .map(|i| {
                w.spawn(hlist![
                    Frame(i * 2),
                    Unshared(std::rc::Rc::new(1)),
                    V(i + 1),
                    X(i)
                ])
            })
            .collect();
        assert_eq!(*w.get::<Unshared>(&owners[0]).0, 1);
        let (n, hlist_pat![motion, animation]) = w.columns_mut::<Actor, HList![Move, Animate]>();
        let hlist_pat![x, v] = motion;
        let hlist_pat![speed, frame] = animation;
        assert_eq!(
            (n, x.len(), v.len(), speed.len(), frame.len()),
            (1025, 1025, 1025, 1025, 1025)
        );
        assert!(std::ptr::eq(v, speed));
        std::thread::scope(|s| {
            s.spawn(move || {
                for (x, v) in x.iter_mut().zip(v) {
                    x.0 += v.0;
                }
            });
            s.spawn(move || {
                for (f, v) in frame.iter_mut().zip(speed) {
                    f.0 += v.0;
                }
            });
        });
        for (i, e) in owners.iter().enumerate() {
            assert_eq!(w.get::<X>(e).0, (i * 2 + 1) as u64);
            assert_eq!(w.get::<Frame>(e).0, (i * 3 + 1) as u64);
        }
        let (n, hlist_pat![many]) = w.columns_mut::<Actor, HList![Move]>();
        let hlist_pat![xs, vs] = many;
        std::thread::scope(|s| {
            for (x, v) in xs.chunks_mut(256).zip(vs.chunks(256)) {
                s.spawn(move || {
                    for (x, v) in x.iter_mut().zip(v) {
                        x.0 += v.0;
                    }
                });
            }
        });
        assert_eq!(n, owners.len());
        for (i, e) in owners.iter().enumerate() {
            assert_eq!(w.get::<X>(e).0, (i * 3 + 2) as u64);
        }
        let a = w.spawn_nil();
        let b = w.spawn_nil();
        let (n, hlist_pat![HNil, HNil]) = w.columns_mut::<HNil, HList![HNil, HNil]>();
        assert_eq!(n, 2);
        drop((a, b, owners));
        assert_eq!(w.flush(), 1027);
    });
}

#[test]
fn non_static_and_reused_rows() {
    let words = String::from("hello");
    type T<'a> = HList![&'a str, usize];
    World::<HList![T<'_>]>::run(|mut w| {
        let a = w.spawn(hlist![words.as_str(), 1usize]);
        let b = w.spawn(hlist![&words[..3], 2usize]);
        w.destroy(a);
        let (n, hlist_pat![cols]) = w.columns_mut::<T<'_>, HList![request![&mut usize, &&str]]>();
        let hlist_pat![sizes, strings] = cols;
        assert_eq!(n, 1);
        sizes[0] = strings[0].len();
        assert_eq!(w.get::<usize>(&b), &3);
    });
}
