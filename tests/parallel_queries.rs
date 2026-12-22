#![cfg(feature = "parallel")]
#![forbid(unsafe_code)]

use encos::prelude::*;
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    rc::Rc,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

type Actor = HList![i32, i16, u32, Rc<()>];
type Game = HList![Actor, HNil];
type Move = request![&mut i32, &i16];
type Count = request![&mut u32, &i16];
type Inspect = request![&i16];

fn actor(i: i32) -> Actor {
    hlist![i, 3i16, 0u32, Rc::new(())]
}

fn movement(hlist_pat![xs, vs]: HList![&mut [i32], &[i16]]) -> usize {
    for (x, v) in xs.iter_mut().zip(vs) {
        *x += i32::from(*v);
    }
    xs.len()
}

fn count(hlist_pat![ds, vs]: HList![&mut [u32], &[i16]]) -> u32 {
    for (d, v) in ds.iter_mut().zip(vs) {
        *d += u32::from(v.unsigned_abs());
    }
    ds.iter().sum()
}

#[test]
fn one_flush_before_the_group_and_results_in_request_order() {
    World::<Game>::run(|mut w| {
        let [a, b, c] = w.spawn_batch([actor(1), actor(2), actor(3)]);
        drop(b);
        let inspect = |hlist_pat![vs]: HList![&[i16]]| vs.to_vec();
        let hlist_pat![len, sum, speeds] =
            w.run_parallel::<Actor, HList![Move, Count, Inspect]>(hlist![movement, count, inspect]);
        assert_eq!((len, sum, speeds), (2, 6, vec![3, 3]));
        assert_eq!(w.flush(), 0);
        assert_eq!(*w.get::<i32>(&a), 4);
        assert_eq!(*w.get::<i32>(&c), 6);
        assert_eq!(
            w.run_parallel::<Actor, HList![Count]>(hlist![count]).head,
            12
        );
        drop(c);
        let HNil = w.run_parallel::<Actor, HNil>(HNil);
        assert_eq!(w.query::<Actor, HNil>().count(), 1);
    });
}

#[test]
fn uneven_chunks_cover_the_column_once_even_with_unrelated_rc() {
    for threads in [1, 2, 4] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            for (n, min) in [
                (0, 1),
                (1, 1),
                (7, 0),
                (21, 11),
                (22, 11),
                (1031, 47),
                (73, usize::MAX),
            ] {
                World::<Game>::run(|mut w| {
                    let all = w.spawn_batch_from_vec((0..n).map(|i| actor(i as i32)).collect());
                    let seen = Mutex::new(Vec::new());
                    w.par_chunks_mut::<Actor, Move>(min, |range, hlist_pat![xs, vs]| {
                        assert_eq!(range.len(), xs.len());
                        assert_eq!(xs.len(), vs.len());
                        assert!(!range.is_empty());
                        assert!(xs.len() >= min || xs.len() == n);
                        for (row, (x, v)) in range.clone().zip(xs.iter_mut().zip(vs)) {
                            assert_eq!(*x, row as i32);
                            *x += i32::from(*v);
                        }
                        seen.lock().unwrap().push(range);
                    });
                    let mut seen = seen.into_inner().unwrap();
                    if n == 1031 && threads > 1 {
                        assert!(seen.len() > 1);
                    }
                    seen.sort_by_key(|r| r.start);
                    assert!(seen.into_iter().flatten().eq(0..n));
                    w.par_for_each_mut::<Actor, Move>(min, |hlist_pat![x, v]| {
                        *x *= i32::from(*v);
                    });
                    for (i, owner) in all.iter().enumerate() {
                        assert_eq!(*w.get::<i32>(owner), (i as i32 + 3) * 3);
                    }
                });
            }
        });
    }
}

#[test]
fn empty_views_use_the_live_count_and_queries_do_not_flush() {
    World::<Game>::run(|mut w| {
        let owners: Vec<_> = (0..33).map(|_| w.spawn_nil()).collect();
        drop(owners);
        let n = AtomicUsize::new(0);
        w.par_for_each_mut::<HNil, HNil>(3, |HNil| {
            n.fetch_add(1, Ordering::Relaxed);
        });
        assert_eq!(n.load(Ordering::Relaxed), 33);
        assert_eq!(w.flush(), 33);
        w.par_chunks_mut::<HNil, HNil>(1, |_, _| panic!("empty table"));
    });
}

#[test]
fn non_static_components_and_captures() {
    let names = [String::from("one"), String::from("four")];
    let extra = [9u32; 8];
    World::<HList![HList![&str, u32]]>::run(|mut w| {
        let team = w.spawn_batch(names.each_ref().map(|s| hlist![s.as_str(), 0u32]));
        w.par_for_each_mut::<HList![&str, u32], request![&&str, &mut u32]>(
            1,
            |hlist_pat![s, n]| *n = s.len() as u32 + extra[0],
        );
        assert_eq!(*w.get::<u32>(&team[0]), 12);
        assert_eq!(*w.get::<u32>(&team[1]), 13);
    });
}

#[test]
fn panics_rejoin_the_other_job_and_release_the_borrow() {
    World::<Game>::run(|mut w| {
        let a = w.spawn(actor(1));
        let result = catch_unwind(AssertUnwindSafe(|| {
            let fail = |_: HList![&[i16]]| -> () { panic!("fail") };
            w.run_parallel::<Actor, HList![Inspect, Move]>(hlist![fail, movement]);
        }));
        assert!(result.is_err());
        assert_eq!(*w.get::<i32>(&a), 4);
        assert_eq!(w.destroy(a).head, 4);
    });
}

#[test]
fn two_systems_can_make_progress_at_the_same_time() {
    use std::{sync::mpsc::channel, thread, time::Duration};

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .unwrap();
    pool.install(|| {
        World::<Game>::run(|mut w| {
            let a = w.spawn(actor(4));
            let (sent_x, got_x) = channel();
            let (sent_d, got_d) = channel();
            let x = move |cols: HList![&mut [i32], &[i16]]| {
                sent_x.send(thread::current().id()).unwrap();
                let other = got_d.recv_timeout(Duration::from_secs(5)).unwrap();
                assert_ne!(other, thread::current().id());
                movement(cols)
            };
            let d = move |cols: HList![&mut [u32], &[i16]]| {
                sent_d.send(thread::current().id()).unwrap();
                got_x.recv_timeout(Duration::from_secs(5)).unwrap();
                count(cols)
            };
            let hlist_pat![len, total] = w.run_parallel::<Actor, HList![Move, Count]>(hlist![x, d]);
            assert_eq!((len, total), (1, 3));
            assert_eq!(*w.get::<i32>(&a), 7);
        });
    });
}
