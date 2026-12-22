use crate::{archlist::ArchList, world::World};
use frunk_core::hlist::{HCons, HNil};

impl<'w, A: ArchList> World<'w, A> {
            #[inline]
    pub fn system<F: FnMut(&mut Self)>(&self, system: F) -> F {
        system
    }

        #[inline]
    pub fn async_system<F: AsyncFnMut(&mut Self)>(&self, system: F) -> F {
        system
    }

            #[inline]
    pub fn run_system<'a, R>(&'a mut self, system: impl FnOnce(&'a mut Self) -> R) -> R {
        self.flush();
        system(self)
    }

    #[inline]
    pub fn run_schedule(&mut self, systems: &mut impl Schedule<'w, A>) {
        systems.run(self);
    }

        #[inline]
    pub fn run_schedule_async(
        &mut self,
        systems: &mut impl AsyncSchedule<'w, A>,
    ) -> impl Future<Output = ()> {
        systems.run_async(self)
    }
}

pub trait AsyncSchedule<'w, A: ArchList> {
    fn run_async(&mut self, world: &mut World<'w, A>) -> impl Future<Output = ()>;
}

impl<'w, A: ArchList> AsyncSchedule<'w, A> for HNil {
    #[inline]
    fn run_async(&mut self, _: &mut World<'w, A>) -> impl Future<Output = ()> {
        std::future::ready(())
    }
}

impl<'w, A, Head, Tail> AsyncSchedule<'w, A> for HCons<Head, Tail>
where
    A: ArchList,
    Head: AsyncFnMut(&mut World<'w, A>),
    Tail: AsyncSchedule<'w, A>,
{
    async fn run_async(&mut self, world: &mut World<'w, A>) {
        world.run_system(|world| (self.head)(world)).await;
        self.tail.run_async(world).await;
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
