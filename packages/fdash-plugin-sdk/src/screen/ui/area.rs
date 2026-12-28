//! What stands only in the screen itself, in a column or in what has parts below each other.
use std::panic::Location;

use super::arrange::{Barred, Closable, NewPanel, Split};
use super::content::{Banner, Snippet, Snippets};
use super::parts::SpotOf;
use super::{Area, Bar, Line};

impl<S: 'static> Area<S> {
    /// Something the user should not miss.
    #[track_caller]
    pub fn banner(&mut self, text: impl Into<String>) -> Banner<S> {
        let mut spot = self.0.spot(Location::caller());
        spot.add(
            "banner",
            vec![("tone", "info".into()), ("text", text.into().into())],
        );
        Banner(spot)
    }

    /// One low line of small things, such as a status.
    #[track_caller]
    pub fn line(&mut self, parts: impl FnOnce(&mut Line<S>)) {
        let spot = self.0.spot(Location::caller());
        let mut inside = Line(spot.parts(""));
        parts(&mut inside);
        spot.holding("line", inside.0);
    }

    /// One line of buttons and fields.
    #[track_caller]
    pub fn bar(&mut self, parts: impl FnOnce(&mut Bar<S>)) -> Barred<S> {
        Barred(self.bar_of("bar", Location::caller(), parts))
    }

    fn bar_of(
        &mut self,
        kind: &str,
        at: &'static Location<'static>,
        parts: impl FnOnce(&mut Bar<S>),
    ) -> SpotOf<S> {
        let spot = self.0.spot(at);
        let mut inside = Bar(spot.parts(""));
        parts(&mut inside);
        spot.holding(kind, inside.0)
    }

    /// Controls for one thing that the user opened, such as a search, with a button that closes them. It stays as long as the view writes
    /// it.
    #[track_caller]
    pub fn panel(
        &mut self,
        label: impl Into<String>,
        parts: impl FnOnce(&mut Self),
    ) -> NewPanel<S> {
        self.closed_by_user("panel", "label", label.into(), Location::caller(), parts)
    }

    /// Stands in front of the screen as long as the view writes it, so `on_close` has to take it away.
    #[track_caller]
    pub fn dialog(
        &mut self,
        title: impl Into<String>,
        parts: impl FnOnce(&mut Self),
    ) -> NewPanel<S> {
        self.closed_by_user("dialog", "title", title.into(), Location::caller(), parts)
    }

    fn closed_by_user(
        &mut self,
        kind: &str,
        called: &str,
        title: String,
        at: &'static Location<'static>,
        parts: impl FnOnce(&mut Self),
    ) -> NewPanel<S> {
        let spot = self.0.spot(at);
        let mut inside = Self(spot.parts(""));
        parts(&mut inside);
        let children = spot.ids_of(inside.0);
        let says = vec![(called, title.into()), ("children", children.into())];
        NewPanel(Closable::new(spot, kind, says))
    }

    /// Texts to pick, written at the cursor of the field with `snippets` that had the focus last.
    #[track_caller]
    pub fn snippets(
        &mut self,
        label: impl Into<String>,
        snippets: impl IntoIterator<Item = Snippet>,
    ) -> Snippets<S> {
        let mut spot = self.0.spot(Location::caller());
        let items: Vec<_> = snippets.into_iter().map(|Snippet(says)| says).collect();
        spot.add(
            "snippets",
            vec![("label", label.into().into()), ("items", items.into())],
        );
        Snippets(spot)
    }

    /// The parts of one step of a flow. Another `name` makes all of them new ones, although the same lines write them: a double-click on
    /// "Next" does not press the "Next" of the step after, and no text or error stays behind.
    pub fn step(&mut self, name: &str, parts: impl FnOnce(&mut Self)) {
        let before = self.0.step.replace(name.to_owned());
        parts(self);
        self.0.step = before;
    }

    #[doc(hidden)]
    #[track_caller]
    pub fn toolbar(&mut self, parts: impl FnOnce(&mut Bar<S>)) {
        self.bar_of("toolbar", Location::caller(), parts);
    }

    #[doc(hidden)]
    #[track_caller]
    pub fn footer(&mut self, parts: impl FnOnce(&mut Bar<S>)) {
        self.bar_of("footer", Location::caller(), parts);
    }

    #[doc(hidden)]
    #[track_caller]
    pub fn split(&mut self, main: impl FnOnce(&mut Self)) -> Split<S> {
        let mut spot = self.0.spot(Location::caller());
        let mut inside = Self(spot.parts(".main"));
        main(&mut inside);
        let main = spot.ids_of(inside.0);
        spot.add("split", vec![("main", main.into())]);
        Split(spot)
    }
}
