use std::time::Duration;

pub trait Component {
    type Message;
    type Action;

    fn update(&mut self, message: Self::Message, now: Duration) -> Self::Action;
}

pub trait Viewed {
    type View<'view>
    where
        Self: 'view;

    fn view(&self, now: Duration) -> Self::View<'_>;
}
