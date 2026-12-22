use encos::prelude::*;

struct Health(u32);
struct Mana(u32);
struct Regen(u32);

type Player = HList![Health, Mana, Regen];
type Game = HList![Player];

type Heal = request![&mut Health, &Regen];
type Restore = request![&mut Mana, &Regen];

fn main() {
    World::<Game>::run(|mut world| {
        let mage = world.spawn(hlist![Health(10), Mana(5), Regen(2)]);
        let knight = world.spawn(hlist![Health(20), Mana(0), Regen(1)]);

        let hlist_pat![heal, restore] = world.views_mut::<HList![Heal, Restore]>(&mage);
        let hlist_pat![health, health_regen] = heal;
        let hlist_pat![mana, mana_regen] = restore;

        health.0 += health_regen.0;
        mana.0 += mana_regen.0;

        println!("health = {}, mana = {}", health.0, mana.0);

        let [from, to] = world.get_many_mut::<Mana>([&mage, &knight]).unwrap();
        from.0 -= 3;
        to.0 += 3;

        println!("mage mana = {}, knight mana = {}", from.0, to.0);
    });
}
