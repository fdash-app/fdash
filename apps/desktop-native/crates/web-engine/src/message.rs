//! The messages of the link.

use crate::bytes::{Reader, Writer};

/// The size of the page in units of the page, and how many pixels one has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub background: [u8; 3],
    pub is_dark: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerKind {
    Move,
    Leave,
    /// The button: 1 left, 2 middle, 3 right; and which click of a row it is.
    Down(u32, u32),
    Up(u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    pub kind: PointerKind,
    /// In units of the page.
    pub x: f64,
    pub y: f64,
    /// The left button is held.
    pub is_held: bool,
    pub modifiers: Modifiers,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub id: u32,
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub id: u32,
    pub status: u32,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

macro_rules! messages {
    ($(#[$doc:meta])* $name:ident {
        $($(#[$about:meta])* $kind:literal $variant:ident ($value:ty) $write:expr, $read:expr;)*
    }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq)]
        pub enum $name {
            $($(#[$about])* $variant($value)),*
        }

        impl $name {
            pub(crate) fn write(&self) -> (u8, Vec<u8>) {
                let mut writer = Writer::default();
                let kind = match self {
                    $(Self::$variant(value) => {
                        let write: fn(&mut Writer, &$value) = $write;
                        write(&mut writer, value);
                        $kind
                    })*
                };
                (kind, writer.0)
            }

            pub(crate) fn read(kind: u8, body: &[u8]) -> Option<Self> {
                let mut reader = Reader(body);
                match kind {
                    $($kind => {
                        let read: fn(&mut Reader<'_>) -> Option<$value> = $read;
                        read(&mut reader).map(Self::$variant)
                    })*
                    _ => None,
                }
            }
        }
    };
}

messages!(
    /// From the app to the engine.
    ToEngine {
        1 Open((View, Look)) |w, (view, look)| { write_view(w, view); write_look(w, look); },
            |r| Some((read_view(r)?, read_look(r)?));
        2 Load(String) |w, url| { w.text(url); }, |r| r.text();
        /// JSON for the page.
        3 Post(String) |w, json| { w.text(json); }, |r| r.text();
        4 Answer(Answer) |w, a| { w.u32(a.id).u32(a.status).pairs(&a.headers).bytes(&a.body); },
            |r| Some(Answer { id: r.u32()?, status: r.u32()?, headers: r.pairs()?, body: r.bytes()? });
        5 View(View) write_view, read_view;
        6 Look(Look) write_look, read_look;
        /// Whether the page is seen. An unseen page draws nothing.
        7 Shown(bool) |w, is_shown| { w.bool(*is_shown); }, |r| r.bool();
        8 Focus(bool) |w, has_focus| { w.bool(*has_focus); }, |r| r.bool();
        9 Pointer(Pointer) write_pointer, read_pointer;
        /// Pixels right and down, and where the pointer is.
        10 Scroll((f64, f64, f64, f64, Modifiers))
            |w, (dx, dy, x, y, m)| { w.f64(*dx).f64(*dy).f64(*x).f64(*y); write_modifiers(w, *m); },
            |r| Some((r.f64()?, r.f64()?, r.f64()?, r.f64()?, read_modifiers(r)?));
        /// Down or up, the X11 number of the sign and that of the key.
        11 Key((bool, u32, u32, Modifiers))
            |w, (is_down, sign, code, m)| { w.bool(*is_down).u32(*sign).u32(*code); write_modifiers(w, *m); },
            |r| Some((r.bool()?, r.u32()?, r.u32()?, read_modifiers(r)?));
        /// What an input method made.
        12 Text(String) |w, text| { w.text(text); }, |r| r.text();
        /// The last picture is on the screen; the page may draw the next one.
        13 Drawn(u32) |w, time| { w.u32(*time); }, |r| r.u32();
        /// Nothing reads this part of the memory any more.
        14 Free(u32) |w, slot| { w.u32(*slot); }, |r| r.u32();
    }
);

messages!(
    /// From the engine to the app.
    FromEngine {
        1 Ready(String) |w, version| { w.text(version); }, |r| r.text();
        2 Request(Request) |w, r| { w.u32(r.id).text(&r.method).text(&r.url).pairs(&r.headers); },
            |r| Some(Request { id: r.u32()?, method: r.text()?, url: r.text()?, headers: r.pairs()? });
        3 Refused(String) |w, url| { w.text(url); }, |r| r.text();
        /// Loaded, or why not.
        4 Loaded(Option<String>) |w, error| { w.text(error.as_deref().unwrap_or_default()); },
            |r| r.text().map(|error| Some(error).filter(|error| !error.is_empty()));
        /// JSON from the page.
        5 Message(String) |w, json| { w.text(json); }, |r| r.text();
        /// New shared memory for the pictures, beside it the descriptor: width, height, bytes of a row, parts.
        6 Memory((u32, u32, u32, u32)) |w, (a, b, c, d)| { w.u32(*a).u32(*b).u32(*c).u32(*d); },
            |r| Some((r.u32()?, r.u32()?, r.u32()?, r.u32()?));
        /// A picture: the part of the memory, and what changed since the last one (x, y, width, height).
        7 Picture((u32, Vec<[u32; 4]>))
            |w, (slot, damage)| {
                w.u32(*slot).u32(u32::try_from(damage.len()).unwrap_or(0));
                for part in damage.iter().flatten() { w.u32(*part); }
            },
            |r| {
                let slot = r.u32()?;
                let damage = (0..r.u32()?).map(|_| Some([r.u32()?, r.u32()?, r.u32()?, r.u32()?]));
                Some((slot, damage.collect::<Option<_>>()?))
            };
        /// The name of the pointer's shape, as in CSS.
        8 Cursor(String) |w, name| { w.text(name); }, |r| r.text();
        /// The process of the page ended; the engine is alive and can load again.
        9 Crashed(String) |w, why| { w.text(why); }, |r| r.text();
        /// A text field has the focus, and where its caret is.
        /// The focus went past the end of the page (`true`) or before its start.
        11 Leaves(bool) |w, is_forwards| { w.bool(*is_forwards); }, |r| r.bool();
        10 Typing(Option<[u32; 4]>)
            |w, caret| {
                w.bool(caret.is_some());
                for part in caret.iter().flatten() { w.u32(*part); }
            },
            |r| if r.bool()? { Some(Some([r.u32()?, r.u32()?, r.u32()?, r.u32()?])) } else { Some(None) };
    }
);

fn write_view(w: &mut Writer, view: &View) {
    w.u32(view.width).u32(view.height).f64(view.scale);
}

fn read_view(r: &mut Reader<'_>) -> Option<View> {
    Some(View {
        width: r.u32()?,
        height: r.u32()?,
        scale: r.f64()?,
    })
}

fn write_look(w: &mut Writer, look: &Look) {
    let [red, green, blue] = look.background;
    w.u32(u32::from_be_bytes([0, red, green, blue]))
        .bool(look.is_dark);
}

fn read_look(r: &mut Reader<'_>) -> Option<Look> {
    let [_, red, green, blue] = r.u32()?.to_be_bytes();
    Some(Look {
        background: [red, green, blue],
        is_dark: r.bool()?,
    })
}

fn write_modifiers(w: &mut Writer, m: Modifiers) {
    w.u32(
        [m.ctrl, m.alt, m.shift, m.meta]
            .iter()
            .fold(0, |bits, is_on| bits * 2 + u32::from(*is_on)),
    );
}

fn read_modifiers(r: &mut Reader<'_>) -> Option<Modifiers> {
    let bits = r.u32()?;
    Some(Modifiers {
        ctrl: bits & 8 != 0,
        alt: bits & 4 != 0,
        shift: bits & 2 != 0,
        meta: bits & 1 != 0,
    })
}

fn write_pointer(w: &mut Writer, pointer: &Pointer) {
    let (kind, button, count) = match pointer.kind {
        PointerKind::Move => (0, 0, 0),
        PointerKind::Leave => (1, 0, 0),
        PointerKind::Down(button, count) => (2, button, count),
        PointerKind::Up(button) => (3, button, 0),
    };
    w.u32(kind)
        .u32(button)
        .u32(count)
        .f64(pointer.x)
        .f64(pointer.y)
        .bool(pointer.is_held);
    write_modifiers(w, pointer.modifiers);
}

fn read_pointer(r: &mut Reader<'_>) -> Option<Pointer> {
    let (kind, button, count) = (r.u32()?, r.u32()?, r.u32()?);
    Some(Pointer {
        kind: match kind {
            0 => PointerKind::Move,
            1 => PointerKind::Leave,
            2 => PointerKind::Down(button, count),
            3 => PointerKind::Up(button),
            _ => return None,
        },
        x: r.f64()?,
        y: r.f64()?,
        is_held: r.bool()?,
        modifiers: read_modifiers(r)?,
    })
}

#[cfg(test)]
mod tests {
    use super::{Answer, FromEngine, Modifiers, Pointer, PointerKind, ToEngine, View};

    #[test]
    fn messages_come_back_as_they_were() {
        let modifiers = Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::default()
        };
        let view = View {
            width: 800,
            height: 600,
            scale: 1.5,
        };
        let pointer = Pointer {
            kind: PointerKind::Down(3, 2),
            x: 1.5,
            y: -2.0,
            is_held: true,
            modifiers,
        };
        let answer = Answer {
            id: 7,
            status: 206,
            headers: vec![("a".into(), "b".into())],
            body: vec![1, 2, 3],
        };
        for message in [
            ToEngine::View(view),
            ToEngine::Pointer(pointer),
            ToEngine::Answer(answer),
            ToEngine::Key((true, 0xe9, 26, modifiers)),
        ] {
            let (kind, body) = message.write();
            assert_eq!(ToEngine::read(kind, &body), Some(message));
        }
        for message in [
            FromEngine::Picture((1, vec![[1, 2, 3, 4], [5, 6, 7, 8]])),
            FromEngine::Loaded(None),
            FromEngine::Typing(Some([1, 2, 3, 4])),
        ] {
            let (kind, body) = message.write();
            assert_eq!(FromEngine::read(kind, &body), Some(message.clone()));
            assert_eq!(FromEngine::read(kind, body.split_last().unwrap().1), None);
        }
    }
}
