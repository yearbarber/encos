use super::*;
use encos::prelude::*;

const RANGE: i32 = 8;

struct Body {
    x: i32,
    y: i32,
    hits: u32,
}

type Actor = HList![Body];
type Game = HList![Actor];

#[inline(always)]
fn close(a: &Body, b: &Body) -> bool {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    dx * dx + dy * dy <= RANGE * RANGE
}

#[inline(always)]
fn count(a: &mut Body, b: &mut Body) {
    if close(a, b) {
        a.hits += 1;
        b.hits += 1;
    }
}

pub(super) fn run(b: Bench) {
    let mut seed = b.seed;
    World::<Game>::run(|mut w| {
        let owners = w.spawn_batch_from_iter((0..b.n).map(|_| {
            hlist![Body {
                x: (random(&mut seed) % 1024) as i32,
                y: (random(&mut seed) % 1024) as i32,
                hits: 0,
            }]
        }));
        let mut order = Vec::with_capacity(b.n);
        let mut bodies = w.indexed_mut::<Actor, request![&mut Body]>().head;
        b.measure(|| {
            let bodies = black_box(&mut bodies);
            match b.method {
                "all" => bodies.for_each_pair(count),
                "sweep" => {
                    order.clear();
                    order.extend(black_box(&owners).iter().map(|e| bodies.resolve(e)));
                    order.sort_unstable_by_key(|&i| bodies[i].x);
                    for (i, &a) in order.iter().enumerate() {
                        let end = bodies[a].x + RANGE;
                        for &other in &order[i + 1..] {
                            if bodies[other].x > end {
                                break;
                            }
                            if let Pair::Distinct(x, y) = bodies.get_pair_mut(a, other) {
                                count(x, y);
                            }
                        }
                    }
                }
                _ => unreachable!(),
            }
        });
        let data = bodies.into_slice();
        let mut expected = vec![0; b.n];
        for (i, a) in data.iter().enumerate() {
            for (j, c) in data.iter().enumerate().skip(i + 1) {
                if close(a, c) {
                    expected[i] += b.passes() as u32;
                    expected[j] += b.passes() as u32;
                }
            }
        }
        assert!(data.iter().map(|e| e.hits).eq(expected));
    });
}
