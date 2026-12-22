use encos::prelude::*;
use std::{
    future::poll_fn,
    pin::pin,
    task::{Context, Poll, Waker},
};

struct Health(i32);
type Player = HList![Health];
type Game = HList![Player];

async fn play(incoming: impl Future<Output = i32>) -> i32 {
    World::<Game>::run_async(async move |mut world| {
        let player = world.spawn(hlist![Health(10)]);
        let target = player.as_ref();

        world
            .run_system(async |w| {
                                let damage = incoming.await;
                w.get_mut::<Health>(target).0 -= damage;
            })
            .await;

        let heal = world.async_system(async |w| {
            w.get_mut::<Health>(target).0 += 1;
        });
        let report = world.async_system(async |w| {
            println!("{} health left", w.get::<Health>(target).0);
        });
        world.run_schedule_async(&mut hlist![heal, report]).await;
        world.destroy(player).head.0
    })
    .await
}

fn main() {
        let mut waiting = true;
    let hit = poll_fn(|cx| {
        if std::mem::take(&mut waiting) {
            cx.waker().wake_by_ref();
            Poll::Pending
        } else {
            Poll::Ready(4)
        }
    });

        let mut game = pin!(play(hit));
    let cx = &mut Context::from_waker(Waker::noop());
    assert_eq!(game.as_mut().poll(cx), Poll::Pending);
    assert_eq!(game.as_mut().poll(cx), Poll::Ready(7));
}
