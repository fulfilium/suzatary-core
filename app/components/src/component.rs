use viewtree::Node;

/// A part of a page. `Lent` is a reading of the page's state, borrowed for one draw. `State` is `()`
/// unless the part owns a state that nobody else does.
pub trait Component {
    type Lent<'a>
    where
        Self: 'a;
    type State;
    /// What the part's nodes say.
    type Ev: Clone;
    /// What the part tells its page: a decision, never an effect.
    type Out;

    fn step(state: &mut Self::State, lent: Self::Lent<'_>, ev: Self::Ev) -> Vec<Self::Out>;

    /// Reads no clock: a part's view is a function of its state and what it is lent.
    fn view(state: &Self::State, lent: Self::Lent<'_>) -> Node<Self::Ev>;
}
