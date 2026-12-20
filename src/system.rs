use crate::{archlist::ArchList, world::World};
use frunk_core::hlist::{HCons, HNil};

impl<'w, A: ArchList> World<'w, A> {
    pub fn run_system<R>(&mut self, system: impl FnOnce(&mut Self) -> R) -> R {
        self.flush();
        system(self)
    }

    #[inline]
    pub fn run_schedule(&mut self, systems: &mut impl Schedule<'w, A>) {
        systems.run(self);
    }
}

pub trait Schedule<'w, A: ArchList> {
    fn run(&mut self, world: &mut World<'w, A>);
}

impl<'w, A: ArchList> Schedule<'w, A> for HNil {
    #[inline(always)]
    fn run(&mut self, _world: &mut World<'w, A>) {}
}

impl<'w, A, Head, Tail> Schedule<'w, A> for HCons<Head, Tail>
where
    A: ArchList,
    Head: FnMut(&mut World<'w, A>),
    Tail: Schedule<'w, A>,
{
    #[inline]
    fn run(&mut self, world: &mut World<'w, A>) {
        world.run_system(&mut self.head);
        self.tail.run(world);
    }
}