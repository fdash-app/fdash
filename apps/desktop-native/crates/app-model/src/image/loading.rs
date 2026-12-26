//! One rendition on its way: the core is asked what it has, asked again when that is the wrong size, and the picture
//! is read. A token that no longer holds is renewed once.

use super::fit::Extent;
use super::sources::{Offer, OfferState, Picture, ask_again};

/// Why there is no picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// Nothing makes pictures of such files.
    NoKind,
    /// It cannot be made or decoded; asking again does not help.
    Damaged,
    /// The token of the picture does not hold any more.
    Token,
    /// The core did not answer, with its words.
    NotRead(String),
}

/// What to ask the core.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Want {
    Offer { edge: u64, with_facts: bool },
    Picture { token: String },
}

#[derive(Debug, Clone, PartialEq)]
enum State {
    ToAsk { edge: u64 },
    Asked { ask: u64 },
    ToRead(Offer),
    Reading { ask: u64, offer: Offer },
    Here { picture: Picture, offer: Offer },
    Failed(Trouble),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Loading {
    state: State,
    /// The image's own size, once the core told it.
    source: Option<Extent>,
    /// Whether the core shall find out the image's size, even if that takes a rendition more.
    with_facts: bool,
    is_asked_again: bool,
    is_renewed: bool,
}

impl Loading {
    pub const fn new(edge: u64, with_facts: bool) -> Self {
        Self {
            state: State::ToAsk { edge },
            source: None,
            with_facts,
            is_asked_again: false,
            is_renewed: false,
        }
    }

    /// Of that size, whatever the core tells of the image.
    pub const fn exactly(edge: u64) -> Self {
        let mut loading = Self::new(edge, false);
        loading.is_asked_again = true;
        loading
    }

    /// What shall be asked now, under the number `ask`.
    pub fn next(&mut self, ask: u64) -> Option<Want> {
        match &self.state {
            State::ToAsk { edge } => {
                let edge = *edge;
                self.state = State::Asked { ask };
                let with_facts = self.with_facts && !self.is_asked_again;
                Some(Want::Offer { edge, with_facts })
            }
            State::ToRead(offer) => {
                let (offer, token) = (offer.clone(), offer.token.clone());
                self.state = State::Reading { ask, offer };
                Some(Want::Picture { token })
            }
            _ => None,
        }
    }

    /// The question under way.
    pub const fn asked(&self) -> Option<u64> {
        match &self.state {
            State::Asked { ask } | State::Reading { ask, .. } => Some(*ask),
            _ => None,
        }
    }

    /// Takes what the core has. `wanted` is the size that fits once the image's own is known.
    pub fn offered(
        &mut self,
        result: Result<OfferState, Trouble>,
        wanted: impl Fn(Option<Extent>) -> u64,
    ) {
        self.state = match result {
            Ok(OfferState::There(offer)) => {
                self.source = offer.source.or(self.source);
                let edge = wanted(self.source);
                let is_wrong = self.source.is_some() && ask_again(edge, &offer);
                if is_wrong && !self.is_asked_again {
                    self.is_asked_again = true;
                    State::ToAsk { edge }
                } else {
                    State::ToRead(offer)
                }
            }
            Ok(OfferState::Failed) => State::Failed(Trouble::Damaged),
            Ok(OfferState::NoKind) => State::Failed(Trouble::NoKind),
            Err(trouble) => State::Failed(trouble),
        };
    }

    /// Takes the picture.
    pub fn read(&mut self, result: Result<Picture, Trouble>) {
        let State::Reading { offer, .. } = &self.state else {
            return;
        };
        self.state = match result {
            Ok(picture) => State::Here {
                picture,
                offer: offer.clone(),
            },
            Err(Trouble::Token) if !self.is_renewed => {
                self.is_renewed = true;
                State::ToAsk { edge: offer.edge }
            }
            Err(trouble) => State::Failed(trouble),
        };
    }

    pub fn fail(&mut self, trouble: Trouble) {
        self.state = State::Failed(trouble);
    }

    /// The size the core offered its rendition at.
    pub const fn edge(&self) -> Option<u64> {
        match &self.state {
            State::ToRead(offer) | State::Reading { offer, .. } | State::Here { offer, .. } => {
                Some(offer.edge)
            }
            _ => None,
        }
    }

    /// The image's own size, as the core told it.
    pub const fn source(&self) -> Option<Extent> {
        self.source
    }

    pub const fn picture(&self) -> Option<&Picture> {
        match &self.state {
            State::Here { picture, .. } => Some(picture),
            _ => None,
        }
    }

    pub const fn trouble(&self) -> Option<&Trouble> {
        match &self.state {
            State::Failed(trouble) => Some(trouble),
            _ => None,
        }
    }
}
