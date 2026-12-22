use super::*;
const TABLE: usize = 2048;
const BATCHES: usize = 32;

fn targets<const N: usize, T>(b: Bench, mut id: impl FnMut(usize) -> T) -> Vec<[T; N]> {
    let mut rng = b.seed | 1;
    (0..BATCHES)
        .map(|m| {
            if matches!(b.method, "scattered" | "nearby") {
                let width = if b.method == "nearby" { 4 * N } else { TABLE };
                let mut pool: [usize; TABLE] = std::array::from_fn(|i| i);
                return std::array::from_fn(|i| {
                    let j = i + random(&mut rng) % (width - i);
                    pool.swap(i, j);
                    id(pool[i])
                });
            }
            let mut rows: [usize; N] = std::array::from_fn(|i| m * 19 + 3 * i);
            if b.method != "ordered" {
                for i in (1..N).rev() {
                    rows.swap(i, random(&mut rng) % (i + 1));
                }
            }
            rows.map(&mut id)
        })
        .collect()
}
fn verify<const N: usize>(b: Bench, iter: impl IntoIterator<Item = Health>) {
    let mut want = vec![Health(0); TABLE];
    for group in targets::<N, _>(b, |i| i) {
        for (i, index) in group.into_iter().enumerate() {
            want[index].0 += (b.passes() * (i + 1)) as u64;
        }
    }
    assert!(iter.into_iter().eq(want), "{b:?}");
}
#[inline(always)]
fn apply<const N: usize>(rows: [&mut Health; N]) {
    for (i, item) in rows.into_iter().enumerate() {
        item.0 += i as u64 + 1;
    }
}

fn group<const N: usize>(b: Bench) {
    match b.engine {
        "encos" => {
            use encos::prelude::*;
            type S = HList![Health];
            World::<HList![S]>::run(|mut w| {
                let ids = w.spawn_batch_from_vec((0..TABLE).map(|_| hlist![Health(0)]).collect());
                let ops = targets::<N, _>(b, |i| &ids[i]);
                b.measure(|| {
                    let w = black_box(&mut w);
                    for &group in black_box(&ops) {
                        apply(w.get_many_mut::<Health>(group).unwrap());
                    }
                });
                verify::<N>(b, w.query::<S, request![&Health]>().map(|r| *r.head));
            });
        }
        "vec" => {
            let mut data = vec![Health(0); TABLE];
            let ops = targets::<N, _>(b, |i| i);
            b.measure(|| {
                let data = black_box(&mut data);
                for &group in black_box(&ops) {
                    apply(data.get_disjoint_mut(group).unwrap());
                }
            });
            verify::<N>(b, data);
        }
        "hecs" => {
            let mut w = hecs::World::new();
            let ids: Vec<_> = w.spawn_batch((0..TABLE).map(|_| (Health(0),))).collect();
            let ops = targets::<N, _>(b, |i| ids[i]);
            let mut q = hecs::PreparedQuery::<&mut Health>::new();
            b.measure(|| {
                let mut v = q.view_mut(black_box(&mut w));
                for &group in black_box(&ops) {
                    apply(v.get_disjoint_mut(group).map(Option::unwrap));
                }
            });
            verify::<N>(b, w.query_mut::<&Health>().into_iter().copied());
        }
        "bevy" => {
            use bevy_ecs::prelude::*;
            let mut w = World::new();
            let ids: Vec<_> = w.spawn_batch((0..TABLE).map(|_| Health(0))).collect();
            let ops = targets::<N, _>(b, |i| ids[i]);
            let mut q = w.query::<&mut Health>();
            b.measure(|| {
                let mut v = q.query_mut(black_box(&mut w));
                for &group in black_box(&ops) {
                    apply(v.get_many_mut(group).unwrap().map(|x| x.into_inner()));
                }
            });
            verify::<N>(b, w.query::<&Health>().iter(&w).copied());
        }
        "gecs" => static_group::run::<N>(b),
        _ => unreachable!(),
    }
}

mod static_group {
    use super::*;
    use gecs::prelude::*;
    ecs_world! { ecs_archetype!(Group,dyn,Health); }
    pub(super) fn run<const N: usize>(b: Bench) {
        let mut w = EcsWorld::default();
        let ids: Vec<_> = (0..TABLE)
            .map(|_| w.create::<Group>((Health(0),)))
            .collect();
        let ops = targets::<N, _>(b, |i| ids[i]);
        b.measure(|| {
            let tab = black_box(&mut w).archetype_mut::<Group>();
            for &group in black_box(&ops) {
                let idx = group.map(|e| tab.resolve(e).unwrap());
                apply(tab.get_slice_mut::<Health>().get_disjoint_mut(idx).unwrap());
            }
        });
        verify::<N>(
            b,
            w.archetype_mut::<Group>()
                .get_slice::<Health>()
                .iter()
                .copied(),
        );
    }
}
pub(super) fn run(b: Bench) {
    match b.n {
        8 => group::<8>(b),
        32 => group::<32>(b),
        48 => group::<48>(b),
        64 => group::<64>(b),
        96 => group::<96>(b),
        128 => group::<128>(b),
        256 => group::<256>(b),
        _ => unreachable!(),
    }
}
