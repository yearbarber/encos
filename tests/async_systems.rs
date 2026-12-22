#![forbid(unsafe_code)]
use encos::prelude::*;
use std::{
    cell::Cell,
    future::{pending, poll_fn},
    pin::pin,
    task::{Context, Poll, Waker},
};

struct Hp(i32);
type Player = HList![Hp];
type Game = HList![Player];

async fn pause() {
    let mut first = true;
    poll_fn(|cx| {
        if std::mem::take(&mut first) {
            cx.waker().wake_by_ref();
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    })
    .await
}

async fn heal(world: &mut World<'_, Game>) {
    pause().await;
    for hlist_pat![hp] in world.query_mut::<Player, request![&mut Hp]>() {
        hp.0 += 3;
    }
}

#[test]
fn an_owner_and_key_can_survive_a_pause_and_compaction() {
    let started = Cell::new(false);
    let mut game = pin!(World::<Game>::run_async(async |mut world| {
        started.set(true);
        let [gone, player] = world.spawn_batch([hlist![Hp(0)], hlist![Hp(5)]]);
        let key = player.as_ref();
        drop(gone);
        world.run_system(heal).await;
        let total = world
            .run_system(async |w| {
                assert_eq!(w.query::<Player, HNil>().len(), 1);
                let hp = w.get_mut::<Hp>(key);
                pause().await;
                hp.0 *= 2;
                hp.0
            })
            .await;
        assert_eq!(world.destroy(player).head.0, total);
        total
    }));
    let cx = &mut Context::from_waker(Waker::noop());
    assert!(!started.get());
    assert_eq!(game.as_mut().poll(cx), Poll::Pending);
    assert!(started.get());
    assert_eq!(game.as_mut().poll(cx), Poll::Pending);
    assert_eq!(game.as_mut().poll(cx), Poll::Ready(16));
}

#[test]
fn borrowing_components_and_captures_doesnt_require_static_or_send() {
    let name = String::from("alice");
    let mut calls = 0;
    type Names<'a> = HList![HList![&'a str, i32]];
    let value = {
        let mut game = pin!(World::<Names<'_>>::run_async(async |mut w| {
            let player = w.spawn(hlist![name.as_str(), 9]);
            w.run_system(async |w| {
                pause().await;
                calls += 1;
                *w.get::<&str>(&player)
            })
            .await
        }));
        let cx = &mut Context::from_waker(Waker::noop());
        assert_eq!(game.as_mut().poll(cx), Poll::Pending);
        game.as_mut().poll(cx)
    };
    assert_eq!(calls, 1);
    assert_eq!(value, Poll::Ready("alice"));
}

#[test]
fn a_schedule_can_borrow_state_and_flushes_between_systems_on_every_run() {
    let mut game = pin!(World::<Game>::run_async(async |mut w| {
        let player = w.spawn(hlist![Hp(1)]);
        let key = player.as_ref();
        let mut calls = 0;
        {
            let temp = w.async_system(async |w| {
                calls += 1;
                let extra = w.spawn(hlist![Hp(calls)]);
                pause().await;
                w.get_mut::<Hp>(key).0 += calls;
                assert_eq!(w.query::<Player, HNil>().len(), 2);
                drop(extra);
            });
            let check = w.async_system(async |w| {
                assert_eq!(w.query::<Player, HNil>().len(), 1);
                assert_eq!(w.flush(), 0);
            });
            let mut systems = hlist![temp, check, heal];
            w.run_schedule_async(&mut systems).await;
            w.run_schedule_async(&mut systems).await;
        }
        assert_eq!(calls, 2);
        assert_eq!(w.get::<Hp>(key).0, 10);
        drop(player);
        w.run_schedule_async(&mut HNil).await;
        w.flush()
    }));
    let cx = &mut Context::from_waker(Waker::noop());
    for _ in 0..4 {
        assert_eq!(game.as_mut().poll(cx), Poll::Pending);
    }
    assert_eq!(game.as_mut().poll(cx), Poll::Ready(1));
}

#[test]
fn cancelling_a_schedule_skips_the_rest_and_allows_a_fresh_run() {
    World::<Game>::run(|mut world| {
        let starts = Cell::new(0);
        let finishes = Cell::new(0);
        let start = async |w: &mut World<'_, Game>| {
            assert_eq!(w.query::<Player, HNil>().len(), 0);
            starts.set(starts.get() + 1);
        };
        let wait = async |w: &mut World<'_, Game>| {
            let _temp = w.spawn(hlist![Hp(1)]);
            pause().await;
        };
        let finish = async |w: &mut World<'_, Game>| {
            assert_eq!(w.query::<Player, HNil>().len(), 0);
            finishes.set(finishes.get() + 1);
        };
        let mut systems = hlist![start, wait, finish];
        let cx = &mut Context::from_waker(Waker::noop());

        drop(world.spawn(hlist![Hp(0)]));
        drop(world.run_schedule_async(&mut systems));
        assert_eq!(world.query::<Player, HNil>().len(), 1);
        {
            let mut run = pin!(world.run_schedule_async(&mut systems));
            assert_eq!(run.as_mut().poll(cx), Poll::Pending);
        }
        assert_eq!((starts.get(), finishes.get()), (1, 0));
        assert_eq!(world.query::<Player, HNil>().len(), 1);
        {
            let mut run = pin!(world.run_schedule_async(&mut systems));
            assert_eq!(run.as_mut().poll(cx), Poll::Pending);
            assert_eq!(run.as_mut().poll(cx), Poll::Ready(()));
        }
        assert_eq!((starts.get(), finishes.get()), (2, 1));
        assert_eq!(world.flush(), 0);
    });
}

#[test]
fn run_system_flushes_on_call_even_if_the_future_is_never_polled() {
    World::<Game>::run(|mut world| {
        drop(world.spawn(hlist![Hp(1)]));
        let future = world.run_system(async |_| panic!("unpolled"));
        drop(future);
        assert_eq!(world.query::<Player, HNil>().len(), 0);
        assert_eq!(world.flush(), 0);
    });
}

#[test]
fn cancelling_a_system_releases_the_world_and_queues_its_owners() {
    World::<Game>::run(|mut world| {
        let player = world.spawn(hlist![Hp(0)]);
        {
            let mut update = pin!(world.run_system(async |w| {
                let _temp = w.spawn(hlist![Hp(42)]);
                let hp = w.get_mut::<Hp>(&player);
                hp.0 += 1;
                pending::<()>().await;
                hp.0 += 2;
            }));
            let cx = &mut Context::from_waker(Waker::noop());
            assert_eq!(update.as_mut().poll(cx), Poll::Pending);
        }
        assert_eq!(world.get::<Hp>(&player).0, 1);
        assert_eq!(world.query::<Player, HNil>().len(), 2);
        assert_eq!(world.flush(), 1);
        assert_eq!(world.destroy(player).head.0, 1);
    });
}

#[test]
fn dropping_the_world_future_drops_live_and_queued_components_once() {
    struct Count<'a>(&'a Cell<usize>);
    impl Drop for Count<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }
    let drops = Cell::new(0);
    {
        let mut game = pin!(World::<HList![HList![Count<'_>]]>::run_async(
            async |mut world| {
                let _alive = world.spawn(hlist![Count(&drops)]);
                drop(world.spawn(hlist![Count(&drops)]));
                pending::<()>().await;
            }
        ));
        let cx = &mut Context::from_waker(Waker::noop());
        assert_eq!(game.as_mut().poll(cx), Poll::Pending);
        assert_eq!(drops.get(), 0);
    }
    assert_eq!(drops.get(), 2);
}

#[cfg(feature = "parallel")]
#[test]
fn a_local_async_system_can_split_a_query_across_workers() {
    World::<Game>::run(|mut world| {
        let team = world.spawn_batch_from_iter((0..1024).map(|i| hlist![Hp(i)]));
        {
            let mut system = pin!(world.run_system(async |w| {
                pause().await;
                w.par_for_each_mut::<Player, request![&mut Hp]>(32, |hlist_pat![hp]| {
                    hp.0 *= 2;
                });
            }));
            let cx = &mut Context::from_waker(Waker::noop());
            assert_eq!(system.as_mut().poll(cx), Poll::Pending);
            assert_eq!(system.as_mut().poll(cx), Poll::Ready(()));
        }
        for (i, owner) in team.iter().enumerate() {
            assert_eq!(world.get::<Hp>(owner).0, 2 * i as i32);
        }
    });
}
