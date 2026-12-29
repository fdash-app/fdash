//! What stands in the screen itself and in its areas, but not in a line, a bar or a menu.
use std::panic::Location;

use super::arrange::{Barred, Closable, Lined, NewPanel};
use super::content::{Banner, Snippet, Snippets};
use super::ended::Ended;
use super::parts::SpotOf;
use super::{Area, Bar, Line, Row};

impl<S: 'static> Area<S> {
    /// The header of the tab, up to the buttons that fdash has at its end. It takes and does what a [`bar`](Self::bar) does:
    /// `ui.header(|bar| { bar.title(self.file.display_name()); bar.spacer(); bar.menu(self.tools()); })`. Once, and in the screen itself,
    /// wherever in `view`. Without it there is no header, and its room goes to the screen; only a window of its own then has the name of the
    /// file or the page there.
    #[track_caller]
    pub fn header<E: Ended>(&mut self, parts: impl FnOnce(&mut Bar<S>) -> E) -> Barred<S> {
        let is_inside = self.0.is_inside();
        let spot = self.0.spot(Location::caller());
        spot.to.borrow_mut().take_header(&spot.id, is_inside);
        Barred(spot.bar(parts))
    }
}

macro_rules! areas {
    ($($in:ident)+) => {$(
        impl<S: 'static> $in<S> {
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
            pub fn line<E: Ended>(&mut self, parts: impl FnOnce(&mut Line<S>) -> E) -> Lined<S> {
                let spot = self.0.spot(Location::caller());
                let mut inside = Line(spot.parts(""));
                parts(&mut inside);
                Lined(spot.holding("line", inside.0))
            }

            /// One line of buttons and fields.
            #[track_caller]
            pub fn bar<E: Ended>(&mut self, parts: impl FnOnce(&mut Bar<S>) -> E) -> Barred<S> {
                Barred(self.0.spot(Location::caller()).bar(parts))
            }

            /// Controls for one thing that the user opened, such as a search, with a button that closes them. It stays as long as the view writes
            /// it.
            #[track_caller]
            pub fn panel<E: Ended>(
                &mut self,
                label: impl Into<String>,
                parts: impl FnOnce(&mut Area<S>) -> E,
            ) -> NewPanel<S> {
                let spot = self.0.spot(Location::caller());
                spot.closed_by_user("panel", "label", label.into(), parts)
            }

            /// Stands in front of the screen as long as the view writes it, so `on_close` has to take it away.
            #[track_caller]
            pub fn dialog<E: Ended>(
                &mut self,
                title: impl Into<String>,
                parts: impl FnOnce(&mut Area<S>) -> E,
            ) -> NewPanel<S> {
                let spot = self.0.spot(Location::caller());
                spot.closed_by_user("dialog", "title", title.into(), parts)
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
            pub fn step<E: Ended>(&mut self, name: &str, parts: impl FnOnce(&mut Self) -> E) {
                let before = self.0.step.replace(name.to_owned());
                parts(self);
                self.0.step = before;
            }
        }
    )+};
}
areas!(Area Row);

impl<S: 'static> SpotOf<S> {
    fn bar<E: Ended>(self, parts: impl FnOnce(&mut Bar<S>) -> E) -> Self {
        let mut inside = Bar(self.parts(""));
        parts(&mut inside);
        self.holding("bar", inside.0)
    }

    fn closed_by_user<E: Ended>(
        self,
        kind: &str,
        called: &str,
        title: String,
        parts: impl FnOnce(&mut Area<S>) -> E,
    ) -> NewPanel<S> {
        let mut inside = Area(self.parts(""));
        parts(&mut inside);
        let children = self.ids_of(inside.0);
        let says = vec![(called, title.into()), ("children", children.into())];
        NewPanel(Closable::new(self, kind, says))
    }
}
