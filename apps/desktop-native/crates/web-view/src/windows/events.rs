//! What the browser tells, as events for the app, and what it may not do.

use std::rc::Rc;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
    COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS, COREWEBVIEW2_PERMISSION_STATE_DENY,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
    ICoreWebView2, ICoreWebView2_4, ICoreWebView2_22, ICoreWebView2AcceleratorKeyPressedEventArgs,
    ICoreWebView2Controller, ICoreWebView2Environment, ICoreWebView2NavigationStartingEventArgs,
};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, DownloadStartingEventHandler, FocusChangedEventHandler,
    MoveFocusRequestedEventHandler, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler,
    PermissionRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler,
    WebResourceRequestedEventHandler, take_pwstr,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::core::{Interface as _, PWSTR, Result, w};

use super::requests::{Responder, request_of};
use crate::{Answer, Key, Leaving, WebViewEvent, WebViewOptions};

type OnEvent = Rc<dyn Fn(WebViewEvent)>;

/// Everything lives as long as the controller, so no token to stop listening is kept.
pub(super) fn listen(
    on_event: &OnEvent,
    options: WebViewOptions,
    environment: &ICoreWebView2Environment,
    controller: &ICoreWebView2Controller,
    view: &ICoreWebView2,
) -> Result<()> {
    let origin = format!("{}/", options.origin);
    pages(on_event, &origin, view)?;
    requests(on_event, origin, environment, view)?;
    refuse(on_event, view)?;
    focus(on_event, controller)?;
    keys(on_event, options.is_app_key, controller)
}

fn pages(on_event: &OnEvent, origin: &str, view: &ICoreWebView2) -> Result<()> {
    let guard = |on_event: OnEvent, origin: String| {
        NavigationStartingEventHandler::create(Box::new(move |_, arguments| {
            let Some(arguments) = arguments else {
                return Ok(());
            };
            let url = url_of(&arguments)?;
            // The browser's PDF viewer makes itself a frame out of an empty one.
            if !url.starts_with(&origin) && url != "about:blank" {
                // SAFETY: called while the event is told.
                unsafe { arguments.SetCancel(true) }?;
                on_event(WebViewEvent::Refused(url));
            }
            Ok(())
        }))
    };
    let loaded = Rc::clone(on_event);
    let message = Rc::clone(on_event);
    let failed = Rc::clone(on_event);
    let mut token = 0;
    // SAFETY: called while the events are told, and each text is taken over once.
    unsafe {
        view.add_NavigationStarting(
            &guard(Rc::clone(on_event), origin.to_owned()),
            &raw mut token,
        )?;
        view.add_FrameNavigationStarting(
            &guard(Rc::clone(on_event), origin.to_owned()),
            &raw mut token,
        )?;
        view.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, arguments| {
                let (mut is_loaded, mut status) = Default::default();
                if let Some(arguments) = arguments {
                    arguments.IsSuccess(&raw mut is_loaded)?;
                    arguments.WebErrorStatus(&raw mut status)?;
                }
                let result = is_loaded.as_bool().then_some(()).ok_or(status.0);
                loaded(WebViewEvent::Loaded(result));
                Ok(())
            })),
            &raw mut token,
        )?;
        view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, arguments| {
                if let Some(arguments) = arguments {
                    let mut json = PWSTR::null();
                    arguments.WebMessageAsJson(&raw mut json)?;
                    message(WebViewEvent::Message(take_pwstr(json)));
                }
                Ok(())
            })),
            &raw mut token,
        )?;
        view.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, arguments| {
                let mut kind = Default::default();
                if let Some(arguments) = arguments {
                    arguments.ProcessFailedKind(&raw mut kind)?;
                }
                failed(WebViewEvent::Failed(format!("process, kind {}", kind.0)));
                Ok(())
            })),
            &raw mut token,
        )
    }
}

fn requests(
    on_event: &OnEvent,
    origin: String,
    environment: &ICoreWebView2Environment,
    view: &ICoreWebView2,
) -> Result<()> {
    let on_event = Rc::clone(on_event);
    let environment = environment.clone();
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, arguments| {
        let Some(arguments) = arguments else {
            return Ok(());
        };
        let request = request_of(&arguments)?;
        let responder = Responder::new(environment.clone(), arguments)?;
        if request.url.starts_with(&origin) {
            on_event(WebViewEvent::Requested(request, responder));
        } else {
            let answer = Answer {
                status: 403,
                ..Answer::default()
            };
            let _ = responder.answer(&answer);
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: plain calls. All kinds of sources, since a sandboxed frame is of another origin than its page.
    unsafe {
        view.cast::<ICoreWebView2_22>()?
            .AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("http*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )?;
        view.add_WebResourceRequested(&handler, &raw mut token)
    }
}

/// No windows, no downloads, no camera.
fn refuse(on_event: &OnEvent, view: &ICoreWebView2) -> Result<()> {
    let wanted = Rc::clone(on_event);
    let mut token = 0;
    // SAFETY: called while the events are told.
    unsafe {
        view.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, arguments| match arguments {
                Some(arguments) => arguments.SetHandled(true),
                None => Ok(()),
            })),
            &raw mut token,
        )?;
        view.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, arguments| match arguments {
                Some(arguments) => arguments.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY),
                None => Ok(()),
            })),
            &raw mut token,
        )?;
        view.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(move |_, arguments| {
                if let Some(arguments) = arguments {
                    arguments.SetCancel(true)?;
                    let mut url = PWSTR::null();
                    arguments.DownloadOperation()?.Uri(&raw mut url)?;
                    wanted(WebViewEvent::Download(take_pwstr(url)));
                }
                Ok(())
            })),
            &raw mut token,
        )
    }
}

fn focus(on_event: &OnEvent, controller: &ICoreWebView2Controller) -> Result<()> {
    let came = Rc::clone(on_event);
    let went = Rc::clone(on_event);
    let leaves = Rc::clone(on_event);
    let mut token = 0;
    // SAFETY: called while the events are told.
    unsafe {
        controller.add_GotFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
                came(WebViewEvent::FocusCame);
                Ok(())
            })),
            &raw mut token,
        )?;
        controller.add_LostFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
                went(WebViewEvent::FocusWent);
                Ok(())
            })),
            &raw mut token,
        )?;
        controller.add_MoveFocusRequested(
            &MoveFocusRequestedEventHandler::create(Box::new(move |_, arguments| {
                let Some(arguments) = arguments else {
                    return Ok(());
                };
                let mut reason = Default::default();
                arguments.Reason(&raw mut reason)?;
                arguments.SetHandled(true)?;
                leaves(WebViewEvent::FocusLeaves(
                    if reason == COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS {
                        Leaving::Backwards
                    } else {
                        Leaving::Forwards
                    },
                ));
                Ok(())
            })),
            &raw mut token,
        )
    }
}

fn keys(
    on_event: &OnEvent,
    is_app_key: Box<dyn Fn(&Key) -> bool>,
    controller: &ICoreWebView2Controller,
) -> Result<()> {
    let on_event = Rc::clone(on_event);
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, arguments| {
        let Some(arguments) = arguments else {
            return Ok(());
        };
        if let Some(key) = key_down(&arguments)?.filter(&is_app_key) {
            // The page waits for this answer, so the app is told of the key but decides nothing now.
            // SAFETY: called while the event is told.
            unsafe { arguments.SetHandled(true) }?;
            on_event(WebViewEvent::Key(key));
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: a plain call.
    unsafe { controller.add_AcceleratorKeyPressed(&handler, &raw mut token) }
}

fn key_down(arguments: &ICoreWebView2AcceleratorKeyPressedEventArgs) -> Result<Option<Key>> {
    let is_held = |key: VIRTUAL_KEY| {
        // SAFETY: a plain call.
        unsafe { GetKeyState(i32::from(key.0)) < 0 }
    };
    let (mut kind, mut code) = (Default::default(), 0);
    // SAFETY: called while the event is told; the values are written to places of ours.
    unsafe {
        arguments.KeyEventKind(&raw mut kind)?;
        arguments.VirtualKey(&raw mut code)?;
    }
    let is_down = kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
        || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN;
    Ok(is_down.then(|| Key {
        code: u16::try_from(code).unwrap_or_default(),
        ctrl: is_held(VK_CONTROL),
        alt: is_held(VK_MENU),
        shift: is_held(VK_SHIFT),
    }))
}

fn url_of(arguments: &ICoreWebView2NavigationStartingEventArgs) -> Result<String> {
    let mut url = PWSTR::null();
    // SAFETY: called while the event is told, and the text is taken over once.
    unsafe {
        arguments.Uri(&raw mut url)?;
        Ok(take_pwstr(url))
    }
}
