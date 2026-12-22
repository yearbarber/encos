use encos::prelude::*;

struct Name(&'static str);
struct Health(u32);
struct Poison(u32);
struct Resistance(u32);
struct Immune;

registry!(Game {
    Slime: [Name, Health, Poison],
    Knight: [Name, Health, Resistance, Poison],
    Skeleton: [Name, Health, Poison, Immune],
});

type Status = request![&Name, &Health];

const SUSCEPTIBLE: usize = matching_count!(Game, [&mut Health, &Poison],
    with [], without [Immune]);
const _: () = assert!(SUSCEPTIBLE == 2);

fn poison(world: &mut World<'_, Game>) {
    for_matching_mut!(world, Game, [&mut Health, &Poison],
        with [], without [Immune], optional Resistance, |row, resistance| {
            let hlist_pat![health, poison] = row;
            let damage = poison.0.saturating_sub(resistance.map_or(0, |r| r.0));

            health.0 = health.0.saturating_sub(damage);
        }
    );
}

fn print_health(world: &mut World<'_, Game>) {
    for_tables_mut!(world, [Slime, Knight, Skeleton], Status, |row| {
        let hlist_pat![name, health] = row;
        println!("{} has {} hp", name.0, health.0);
    });
}

fn main() {
    World::<Game>::run(|mut world| {
        let _slime = world.spawn(hlist![Name("slime"), Health(10), Poison(5)]);
        let _knight = world.spawn(hlist![Name("knight"), Health(10), Resistance(3), Poison(5)]);
        let _skeleton = world.spawn(hlist![Name("skeleton"), Health(10), Poison(5), Immune]);

        let mut systems = hlist![poison, print_health];
        world.run_schedule(&mut systems);
    });
}
