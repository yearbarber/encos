use super::*;
pub(super) fn run(b: Bench) {
    if b.job == "move" {
        if b.method == "flat" {
            let (mut ps, vs): (Vec<_>, Vec<_>) = (0..b.n)
                .map(|i| {
                    let (p, v) = coords(i);
                    (p.0, v.0)
                })
                .unzip();
            b.measure(|| {
                let p = black_box(&mut ps).as_flattened_mut();
                let v = black_box(&vs).as_flattened();
                for (x, u) in p.iter_mut().zip(v) {
                    *x += u;
                }
            });
            b.verify_pos(ps.into_iter().map(Position));
            return;
        }
        let (mut ps, vs): (Vec<_>, Vec<_>) = (0..b.n).map(coords).unzip();
        b.measure(|| movement(black_box(&mut ps), black_box(&vs)));
        b.verify_pos(ps);
    } else {
        let mut items = (0..b.n).map(hp).collect::<Vec<_>>();
        if b.job == "all_pairs" {
            b.measure(|| pairs(black_box(&mut items)));
        } else {
            let ops = b.ops_for(|i| i);
            b.measure(|| {
                let p = black_box(&mut items);
                for &(a, c) in black_box(&ops) {
                    p[a].0 += 1;
                    p[c].0 -= 1;
                }
            });
        }
        b.verify_hp(items);
    }
}
