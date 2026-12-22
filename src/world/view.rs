use crate::archetype::Archetype;
use crate::archlist::ArchList;
use crate::entity::EntityKey;
use crate::schema::Schema;
use crate::sealed::{Index, Indices};
use crate::view::{SplitViews, View};
use crate::world::World;
use frunk_core::HList;
use frunk_core::hlist::{Sculptor, Selector};
use frunk_core::traits::{ToMut, ToRef};

pub trait WorldViews<'w, S: Schema, I, Reads, Proof> {
    fn view<'a, V>(&'a self, entity: impl EntityKey<'w, Table = I>) -> <V::Output as View>::Items
    where
        S: 'a,
        Proof: Indices,
        V: ToRef<'a, Output: View>,
        S::Cols: ToRef<'a, Output = Reads>,
        Reads: Sculptor<<V::Output as View>::Cols, Proof>;

    #[inline(always)]
    fn view_mut<'a, V>(
        &'a mut self,
        entity: impl EntityKey<'w, Table = I>,
    ) -> <V::Output as View>::Items
    where
        S: 'a,
        S::Cols: ToMut<'a>,
        V: ToMut<'a, Output: View>,
        HList!(V): SplitViews<
                'a,
                <S::Cols as ToMut<'a>>::Output,
                Reads,
                Proof,
                Items = HList!(<V::Output as View>::Items),
            >,
    {
        self.views_mut::<HList!(V)>(entity).head
    }

    fn views_mut<'a, Requests>(
        &'a mut self,
        entity: impl EntityKey<'w, Table = I>,
    ) -> Requests::Items
    where
        S: 'a,
        S::Cols: ToMut<'a>,
        Requests: SplitViews<'a, <S::Cols as ToMut<'a>>::Output, Reads, Proof>;
}

impl<'w, A, S, I, Reads, Proof> WorldViews<'w, S, I, Reads, Proof> for World<'w, A>
where
    I: Index,
    A: ArchList,
    S: Schema,
    A::Store: Selector<Archetype<S>, I>,
{
    fn view<'a, V>(&'a self, entity: impl EntityKey<'w, Table = I>) -> <V::Output as View>::Items
    where
        S: 'a,
        Proof: Indices,
        V: ToRef<'a, Output: View>,
        S::Cols: ToRef<'a, Output = Reads>,
        Reads: Sculptor<<V::Output as View>::Cols, Proof>,
    {
        self.store
            .get()
            .view::<V::Output, _>(entity.entity_ref().id())
    }

    fn views_mut<'a, Requests>(
        &'a mut self,
        entity: impl EntityKey<'w, Table = I>,
    ) -> Requests::Items
    where
        S: 'a,
        S::Cols: ToMut<'a>,
        Requests: SplitViews<'a, <S::Cols as ToMut<'a>>::Output, Reads, Proof>,
    {
        self.store
            .get_mut()
            .views_mut::<Requests, _, _>(entity.entity_ref().id())
    }
}
