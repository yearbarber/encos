use super::{
    World, across,
    pair::{Fetch, Ids, Pair},
};
use crate::{
    archetype::Archetype,
    archlist::ArchList,
    entity::{Entity, EntityKey},
    schema::Schema,
    sealed::Index,
};
use frunk_core::hlist::Selector;

pub trait FetchMut<'w, A: ArchList, T, Proof> {
    fn fetch_mut<'a, C: 'a>(&'a mut self, targets: T) -> T::Output
    where
        T: Targets<'a, 'w, A, C, Proof>;
}

impl<'w, A: ArchList, T, P> FetchMut<'w, A, T, P> for World<'w, A> {
    #[inline]
    fn fetch_mut<'a, C: 'a>(&'a mut self, targets: T) -> T::Output
    where
        T: Targets<'a, 'w, A, C, P>,
    {
        targets.fetch(self)
    }
}

#[diagnostic::on_unimplemented(
    message = "invalid targets for this component",
    note = "use a key, a pair, &team, or an array of borrowed entities"
)]
pub trait Targets<'a, 'w, A: ArchList, C, P> {
    type Output;
    fn fetch(self, world: &'a mut World<'w, A>) -> Self::Output;
}

pub struct Single<S, J>(std::marker::PhantomData<(S, J)>);
pub struct Shared<P>(std::marker::PhantomData<P>);
pub struct Exclusive<P>(std::marker::PhantomData<P>);
pub struct ExclusiveRight<P>(std::marker::PhantomData<P>);

impl<'a, 'w, A: ArchList, C: 'a, T, S: Schema + 'a, J: Index> Targets<'a, 'w, A, C, Single<S, J>>
    for T
where
    T: across::Targets<'a, 'w, C, S, J>,
    A::Store: Selector<Archetype<S>, T::Table>,
{
    type Output = T::Output;

    #[inline]
    fn fetch(self, w: &'a mut World<'w, A>) -> Self::Output {
        self.fetch(w.store.get_mut())
    }
}

impl<'a, 'w, A: ArchList, C: 'a, L: EntityKey<'w> + Copy, R: EntityKey<'w> + Copy, P>
    Targets<'a, 'w, A, C, Shared<P>> for (L, R)
where
    A::Store: Fetch<'a, C, L::Table, R::Table, P>,
{
    type Output = <A::Store as Fetch<'a, C, L::Table, R::Table, P>>::Output;
    #[inline]
    fn fetch(self, w: &'a mut World<'w, A>) -> Self::Output {
        w.store
            .fetch(Ids(self.0.entity_ref().id(), self.1.entity_ref().id()))
    }
}

impl<'a, 'w, A: ArchList, C: 'a, I: Index, R: EntityKey<'w>, P> Targets<'a, 'w, A, C, Exclusive<P>>
    for (&mut Entity<'w, I>, R)
where
    A::Store: Fetch<'a, C, I, R::Table, P>,
{
    type Output = [&'a mut C; 2];
    #[inline]
    fn fetch(self, w: &'a mut World<'w, A>) -> Self::Output {
        distinct(w.store.fetch(Ids(self.0.id(), self.1.entity_ref().id())))
    }
}

impl<'a, 'w, A: ArchList, C: 'a, L: EntityKey<'w> + Copy, J: Index, P>
    Targets<'a, 'w, A, C, ExclusiveRight<P>> for (L, &mut Entity<'w, J>)
where
    A::Store: Fetch<'a, C, L::Table, J, P>,
{
    type Output = [&'a mut C; 2];
    #[inline]
    fn fetch(self, w: &'a mut World<'w, A>) -> Self::Output {
        distinct(w.store.fetch(Ids(self.0.entity_ref().id(), self.1.id())))
    }
}

#[inline]
fn distinct<T>(pair: impl Into<Pair<T>>) -> [T; 2] {
    match pair.into() {
        Pair::Distinct(x, y) => [x, y],
        Pair::Same(_) => unreachable!("one owner is exclusively borrowed"),
    }
}
