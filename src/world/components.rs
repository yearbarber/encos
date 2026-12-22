use crate::archetype::Archetype;
use crate::archlist::ArchList;
use crate::entity::EntityKey;
use crate::schema::Schema;
use crate::sealed::Index;
use crate::world::World;
use frunk_core::hlist::Selector;

pub trait Components<'w, S: Schema, I, I2> {
    fn get<'a, C>(&'a self, e: impl EntityKey<'w, Table = I>) -> &'a C
    where
        S: 'a,
        S::Cols: Selector<Vec<C>, I2>;

    fn get_mut<'a, C>(&'a mut self, e: impl EntityKey<'w, Table = I>) -> &'a mut C
    where
        S: 'a,
        S::Cols: Selector<Vec<C>, I2>;
}

impl<'w, A, S, I, I2> Components<'w, S, I, I2> for World<'w, A>
where
    A: ArchList,
    I: Index,
    I2: Index,
    S: Schema,
    A::Store: Selector<Archetype<S>, I>,
{
    #[inline]
    fn get<'a, C>(&'a self, entity: impl EntityKey<'w, Table = I>) -> &'a C
    where
        S: 'a,
        S::Cols: Selector<Vec<C>, I2>,
    {
        self.store.get().get(entity.entity_ref().id())
    }

    #[inline]
    fn get_mut<'a, C>(&'a mut self, entity: impl EntityKey<'w, Table = I>) -> &'a mut C
    where
        S: 'a,
        S::Cols: Selector<Vec<C>, I2>,
    {
        self.store.get_mut().get_mut(entity.entity_ref().id())
    }
}
