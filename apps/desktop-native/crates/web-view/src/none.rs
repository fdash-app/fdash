//! Where there is no web view yet.

use raw_window_handle::HasWindowHandle;

use crate::{Answer, Leaving, Place, WebViewEvent, WebViewOptions};

/// Never made here.
#[derive(Debug)]
pub enum Responder {}

impl Responder {
    pub fn answer(self, _: &Answer) -> Result<(), String> {
        match self {}
    }
}

/// Never made here.
#[derive(Debug)]
pub enum WebView {}

impl WebView {
    pub fn open(
        _: &impl HasWindowHandle,
        _: WebViewOptions,
        _: impl Fn(WebViewEvent) + 'static,
    ) -> Result<Self, String> {
        Err("There is no web view on this system yet.".to_owned())
    }

    pub fn is_below(&self) -> bool {
        match *self {}
    }

    pub fn load(&self, _: &str) -> Result<(), String> {
        match *self {}
    }

    pub fn post(&self, _: &str) -> Result<(), String> {
        match *self {}
    }

    pub fn place(&self, _: Place, _: f64) -> Result<(), String> {
        match *self {}
    }

    pub fn cut(&self, _: &[Place]) {
        match *self {}
    }

    pub fn take_mouse(&self, _: bool) {
        match *self {}
    }

    pub fn show(&self, _: bool) -> Result<(), String> {
        match *self {}
    }

    pub fn moved(&self) -> Result<(), String> {
        match *self {}
    }

    pub fn dress(&self, _: [u8; 3], _: bool) -> Result<(), String> {
        match *self {}
    }

    pub fn focus(&self, _: Leaving) -> Result<(), String> {
        match *self {}
    }

    pub fn unfocus(&self) -> Result<(), String> {
        match *self {}
    }

    pub fn picture(&self, _: impl FnOnce(Result<Vec<u8>, String>) + 'static) -> Result<(), String> {
        match *self {}
    }

    pub fn suspend(&self, _: impl FnOnce(bool) + 'static) -> Result<(), String> {
        match *self {}
    }

    pub fn resume(&self) -> Result<(), String> {
        match *self {}
    }

    pub fn browser_process(&self) -> Option<u32> {
        match *self {}
    }
}
