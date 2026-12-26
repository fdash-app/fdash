//! The requests of the pages, answered by the app when it can.

use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2Deferral, ICoreWebView2Environment, ICoreWebView2WebResourceRequestedEventArgs,
};
use webview2_com::take_pwstr;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{HSTRING, PWSTR, Result};

use crate::{Answer, Request};

/// Answers one request. Dropped without an answer, the request fails.
pub struct Responder {
    environment: ICoreWebView2Environment,
    arguments: ICoreWebView2WebResourceRequestedEventArgs,
    deferral: Option<ICoreWebView2Deferral>,
}

impl Responder {
    pub(super) fn new(
        environment: ICoreWebView2Environment,
        arguments: ICoreWebView2WebResourceRequestedEventArgs,
    ) -> Result<Self> {
        // SAFETY: called while the event is told.
        let deferral = Some(unsafe { arguments.GetDeferral() }?);
        Ok(Self {
            environment,
            arguments,
            deferral,
        })
    }

    pub fn answer(self, answer: &Answer) -> std::result::Result<(), String> {
        self.set(answer).map_err(|error| error.to_string())
        // Dropping it tells the browser to go on.
    }

    fn set(&self, answer: &Answer) -> Result<()> {
        let headers = answer.headers.iter();
        // A header with a line break would be two.
        let headers =
            headers.filter(|(name, value)| !format!("{name}{value}").contains(['\r', '\n']));
        let headers: Vec<_> = headers
            .map(|(name, value)| format!("{name}: {value}"))
            .collect();
        // SAFETY: on the thread of the web view, as all of this crate; the stream copies the bytes.
        unsafe {
            let body = (!answer.body.is_empty()).then(|| SHCreateMemStream(Some(&answer.body)));
            let response = self.environment.CreateWebResourceResponse(
                body.flatten().as_ref(),
                i32::from(answer.status),
                &HSTRING::from(if answer.status < 400 { "OK" } else { "Error" }),
                &HSTRING::from(headers.join("\r\n")),
            )?;
            self.arguments.SetResponse(&response)
        }
    }
}

impl Drop for Responder {
    fn drop(&mut self) {
        if let Some(deferral) = self.deferral.take() {
            // SAFETY: completed once. It fails when the web view is gone, and then nobody waits.
            let _ = unsafe { deferral.Complete() };
        }
    }
}

pub(super) fn request_of(
    arguments: &ICoreWebView2WebResourceRequestedEventArgs,
) -> Result<Request> {
    // SAFETY: each text the browser allocates is taken over once by `take_pwstr`.
    unsafe {
        let request = arguments.Request()?;
        let (mut method, mut url) = (PWSTR::null(), PWSTR::null());
        request.Method(&raw mut method)?;
        request.Uri(&raw mut url)?;
        let mut headers = Vec::new();
        let all = request.Headers()?.GetIterator()?;
        let mut has_one = Default::default();
        all.HasCurrentHeader(&raw mut has_one)?;
        while has_one.as_bool() {
            let (mut name, mut value) = (PWSTR::null(), PWSTR::null());
            all.GetCurrentHeader(&raw mut name, &raw mut value)?;
            headers.push((take_pwstr(name), take_pwstr(value)));
            all.MoveNext(&raw mut has_one)?;
        }
        Ok(Request {
            method: take_pwstr(method),
            url: take_pwstr(url),
            headers,
        })
    }
}
