use encos::prelude::*;

struct Health(u32);
struct Armor(u32);
type Hero = HList![Health, Armor];
type Reverse = HList![Armor, Health];
type Tables = HList![Hero, Reverse, HList![Health], HList![Armor]];

#[test]
fn users_only_name_the_component() {
    let remaining = World::<Tables>::run(|mut world| {
        let hero = world.spawn(hlist![Health(12), Armor(5)]);
        let boss = world.spawn(hlist![Armor(7), Health(20)]);
        world.get_mut::<Health>(&hero).0 += 1;
        assert_eq!(world.get::<Health>(&boss).0, 20);
        let (hero, armor) = world.pluck::<Armor>(hero);
        let (boss, health) = world.pluck::<Health>(boss);
        assert_eq!((armor.0, health.0), (5, 20));
        assert_eq!(world.get::<Armor>(&boss).0, 7);
        assert_eq!(world.flush(), 0);
        world.destroy(hero).head.0
    });
    assert_eq!(remaining, 13);
}
