//! A display of WPE that has no screen and one view. WebKit asks it what it can show and gives it each finished
//! picture.

use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::{CStr, CString};

use fdash_web_engine::FromEngine;
use glib::Object;
use glib::prelude::*;
use glib::subclass::prelude::*;
use glib::translate::ToGlibPtr as _;
use wpe_platform::ffi::WPERectangle;
use wpe_platform::{
    Buffer, BufferExt as _, BufferFormats, BufferSHM, DisplayImpl, InputMethodContext,
    InputMethodContextImpl, PreeditString, ToplevelImpl, View, ViewExt as _, ViewImpl,
};

use super::super::pictures::Pictures;

/// Hears where the caret is, or that no field has it.
type Tell = Box<dyn Fn(Option<[u32; 4]>)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Display {
        pub view: OnceCell<super::PageView>,
        pub typing: OnceCell<super::Typing>,
        /// A node of the graphics card, if frames are to stay on it.
        pub device: OnceCell<CString>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Display {
        const NAME: &'static str = "FdashDisplay";
        type Type = super::Display;
        type ParentType = wpe_platform::Display;

        #[expect(
            unsafe_code,
            reason = "the crate has no safe way to say that there is no card"
        )]
        fn class_init(class: &mut Self::Class) {
            // SAFETY: the parent's part of our own class, before any object of it is made.
            let parent = unsafe {
                &mut *std::ptr::from_mut(class).cast::<wpe_platform::ffi::WPEDisplayClass>()
            };
            // Without a card WebKit draws with the processor and hands over shared memory.
            parent.get_drm_device = None;
            parent.get_preferred_buffer_formats = None;
            parent.create_view = Some(create_view);
            parent.create_input_method_context = Some(create_typing);
        }
    }

    #[expect(
        unsafe_code,
        reason = "called by WebKit, which wants a reference of its own"
    )]
    unsafe extern "C" fn create_view(
        display: *mut wpe_platform::ffi::WPEDisplay,
    ) -> *mut wpe_platform::ffi::WPEView {
        // SAFETY: WebKit passes the object of our class that it was given.
        let display = unsafe { &*display.cast::<<Display as ObjectSubclass>::Instance>() };
        display
            .imp()
            .view
            .get()
            .map_or(std::ptr::null_mut(), |view| {
                view.upcast_ref::<View>().to_glib_full()
            })
    }

    #[expect(
        unsafe_code,
        reason = "called by WebKit, which wants a reference of its own"
    )]
    unsafe extern "C" fn create_typing(
        display: *mut wpe_platform::ffi::WPEDisplay,
        _: *mut wpe_platform::ffi::WPEView,
    ) -> *mut wpe_platform::ffi::WPEInputMethodContext {
        // SAFETY: as above.
        let display = unsafe { &*display.cast::<<Display as ObjectSubclass>::Instance>() };
        display
            .imp()
            .typing
            .get()
            .map_or(std::ptr::null_mut(), |typing| {
                typing.upcast_ref::<InputMethodContext>().to_glib_full()
            })
    }

    impl ObjectImpl for Display {}

    #[expect(clippy::panic, reason = "replaced in `class_init`")]
    impl DisplayImpl for Display {
        fn create_view(&self) -> &View {
            panic!("replaced")
        }
        fn create_input_method_context(&self) -> &InputMethodContext {
            panic!("replaced")
        }
        fn preferred_dmabuf_formats(&self) -> Option<BufferFormats> {
            None
        }
        fn device_node(&self) -> &CStr {
            c""
        }
    }

    #[derive(Default)]
    pub struct PageView {
        pub pictures: RefCell<Option<Pictures>>,
        pub waiting: RefCell<Option<Buffer>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PageView {
        const NAME: &'static str = "FdashPageView";
        type Type = super::PageView;
        type ParentType = View;
    }

    impl ObjectImpl for PageView {}

    impl ViewImpl for PageView {
        fn render_buffer(&self, buffer: Buffer, damage: &[WPERectangle]) {
            let damage: Vec<_> = damage
                .iter()
                .map(|part| {
                    [part.x, part.y, part.width, part.height].map(|n| u32::try_from(n).unwrap_or(0))
                })
                .collect();
            if let Some(pictures) = self.pictures.borrow_mut().as_mut() {
                copy(pictures, &buffer, damage);
            }
            self.waiting.replace(Some(buffer));
        }

        fn set_cursor_from_name(&self, name: &str) {
            if let Some(pictures) = self.pictures.borrow().as_ref() {
                pictures.tell(&FromEngine::Cursor(name.to_owned()));
            }
        }
    }

    fn copy(pictures: &mut Pictures, buffer: &Buffer, damage: Vec<[u32; 4]>) {
        let size = |n: i32| u32::try_from(n).unwrap_or(0);
        if let Some(shared) = buffer.downcast_ref::<BufferSHM>()
            && let Some(data) = shared.data()
        {
            let sizes = (size(buffer.width()), size(buffer.height()), shared.stride());
            pictures.take(sizes, &data, damage);
        }
    }

    #[derive(Default)]
    pub struct Toplevel;

    #[glib::object_subclass]
    impl ObjectSubclass for Toplevel {
        const NAME: &'static str = "FdashToplevel";
        type Type = super::PageToplevel;
        type ParentType = wpe_platform::Toplevel;
    }

    impl ObjectImpl for Toplevel {}
    impl ToplevelImpl for Toplevel {}

    #[derive(Default)]
    pub struct Typing {
        pub tell: OnceCell<Tell>,
        pub has_field: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Typing {
        const NAME: &'static str = "FdashTyping";
        type Type = super::Typing;
        type ParentType = InputMethodContext;
    }

    impl ObjectImpl for Typing {}

    impl InputMethodContextImpl for Typing {
        fn focus_in(&self) {
            self.has_field.set(true);
            self.say(Some([0; 4]));
        }
        fn focus_out(&self) {
            self.has_field.set(false);
            self.say(None);
        }
        fn set_cursor_area(&self, x: i32, y: i32, width: i32, height: i32) {
            if self.has_field.get() {
                self.say(Some(
                    [x, y, width, height].map(|n| u32::try_from(n).unwrap_or(0)),
                ));
            }
        }
        fn set_surrounding(&self, _: &str, _: u32, _: u32) {}
        fn preedit_string(&self) -> Option<PreeditString> {
            None
        }
        fn reset(&self) {}
    }

    impl Typing {
        fn say(&self, caret: Option<[u32; 4]>) {
            if let Some(tell) = self.tell.get() {
                tell(caret);
            }
        }
    }
}

glib::wrapper! {
    pub struct Display(ObjectSubclass<imp::Display>) @extends wpe_platform::Display;
}

glib::wrapper! {
    pub struct PageView(ObjectSubclass<imp::PageView>) @extends View;
}

glib::wrapper! {
    pub struct PageToplevel(ObjectSubclass<imp::Toplevel>) @extends wpe_platform::Toplevel;
}

glib::wrapper! {
    pub struct Typing(ObjectSubclass<imp::Typing>) @extends InputMethodContext;
}

impl Display {
    pub fn new(pictures: Pictures, typing: impl Fn(Option<[u32; 4]>) + 'static) -> Self {
        let display: Self = Object::new();
        let toplevel: PageToplevel = Object::builder().property("display", &display).build();
        let view: PageView = Object::builder().property("display", &display).build();
        view.set_toplevel(Some(&toplevel));
        view.imp().pictures.replace(Some(pictures));
        let context: Typing = Object::new();
        let _ = context.imp().tell.set(Box::new(typing));
        let _ = display.imp().typing.set(context);
        let _ = display.imp().view.set(view);
        display
    }

    pub fn view(&self) -> Option<&PageView> {
        self.imp().view.get()
    }

    /// Puts a text into the field with the focus, as an input method does.
    pub fn commit(&self, text: &str) {
        if let Some(typing) = self.imp().typing.get() {
            typing.emit_by_name::<()>("committed", &[&text]);
        }
    }
}

impl PageView {
    /// The app showed the last picture: WebKit may draw the next one, and gets its buffer back, which was copied.
    pub fn drawn(&self) {
        let buffer = self.imp().waiting.take();
        if let Some(buffer) = buffer {
            self.buffer_rendered(&buffer);
            self.buffer_released(&buffer);
        }
    }

    pub fn free(&self, slot: u32) {
        if let Some(pictures) = self.imp().pictures.borrow_mut().as_mut() {
            pictures.free(slot);
        }
    }
}
