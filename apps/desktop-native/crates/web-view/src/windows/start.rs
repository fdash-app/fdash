//! Starting the browser. Nothing waits for it: Windows calls back on this thread.

use std::rc::Rc;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_COLOR, CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2,
    ICoreWebView2Controller, ICoreWebView2Controller3, ICoreWebView2Controller4,
    ICoreWebView2ControllerOptions3, ICoreWebView2Environment, ICoreWebView2Environment10,
    ICoreWebView2EnvironmentOptions, ICoreWebView2Settings3, ICoreWebView2Settings4,
    ICoreWebView2Settings5, ICoreWebView2Settings8,
};
use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2CompositionControllerCompletedHandler,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
};
use windows::Win32::Foundation::E_POINTER;
use windows::core::{HSTRING, Interface as _, PCWSTR, Result};

use super::{Browser, State, events, input};
use crate::{WebViewEvent, WebViewOptions};

/// No check of addresses at Microsoft (nothing is loaded from there), and no menu over selected text.
const ARGUMENTS: &str = "--disable-features=msSmartScreenProtection,msWebOOUI,msPdfOOUI";

pub(super) fn start(state: &Rc<State>, options: WebViewOptions) -> Result<()> {
    let folder = HSTRING::from(options.user_data.as_os_str());
    let browser_options = CoreWebView2EnvironmentOptions::default();
    let weak = Rc::downgrade(state);
    let created = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
        move |result, environment| {
            // Closed before the browser came.
            let Some(state) = weak.upgrade().filter(|state| !state.is_closed.get()) else {
                return Ok(());
            };
            let started = result
                .and_then(|()| environment.ok_or_else(|| E_POINTER.into()))
                .and_then(|environment| control(&state, options, environment));
            tell_failure(&state, started);
            Ok(())
        },
    ));
    // SAFETY: the options are set before anyone reads them; the texts live through the call.
    unsafe {
        browser_options.set_additional_browser_arguments(ARGUMENTS.to_owned());
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &folder,
            &ICoreWebView2EnvironmentOptions::from(browser_options),
            &created,
        )
    }
}

fn control(
    state: &Rc<State>,
    options: WebViewOptions,
    environment: ICoreWebView2Environment,
) -> Result<()> {
    let weak = Rc::downgrade(state);
    let kept = environment.clone();
    let began = move |result: Result<()>, controller: Option<ICoreWebView2Controller>| {
        let state = weak.upgrade().filter(|state| !state.is_closed.get());
        let controller = result.and_then(|()| controller.ok_or_else(|| E_POINTER.into()));
        match (state, controller) {
            (Some(state), Ok(controller)) => {
                let started = begin(&state, options, &kept, controller);
                let is_started = started.is_ok();
                tell_failure(&state, started);
                if is_started {
                    (state.on_event)(WebViewEvent::Ready);
                }
            }
            (Some(state), Err(error)) => tell_failure(&state, Err(error)),
            // SAFETY: nobody else has this controller.
            (None, Ok(controller)) => unsafe { controller.Close() }?,
            (None, Err(_)) => {}
        }
        Ok(())
    };
    let is_layer = state.layer.is_some();
    let window = state.container.window();
    let ([red, green, blue], _) = state.look.get();
    // SAFETY: the window is ours and lives as long as the state; a controller that comes later is closed above.
    unsafe {
        let environment = environment.cast::<ICoreWebView2Environment10>()?;
        let look = environment.CreateCoreWebView2ControllerOptions()?;
        // Set before the controller is there, or white is seen first.
        look.cast::<ICoreWebView2ControllerOptions3>()?
            .SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                A: 255,
                R: red,
                G: green,
                B: blue,
            })?;
        // Not in private mode: a private profile ignores the preferred colours and follows Windows.
        look.SetIsInPrivateModeEnabled(false)?;
        if is_layer {
            let created = CreateCoreWebView2CompositionControllerCompletedHandler::create(
                Box::new(move |result, controller| {
                    let controller = controller.map(|controller| controller.cast()).transpose()?;
                    began(result, controller)
                }),
            );
            environment.CreateCoreWebView2CompositionControllerWithOptions(window, &look, &created)
        } else {
            let created = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(began));
            environment.CreateCoreWebView2ControllerWithOptions(window, &look, &created)
        }
    }
}

fn begin(
    state: &Rc<State>,
    options: WebViewOptions,
    environment: &ICoreWebView2Environment,
    controller: ICoreWebView2Controller,
) -> Result<()> {
    // SAFETY: plain calls.
    let view = unsafe {
        let scaled = controller.cast::<ICoreWebView2Controller3>()?;
        // The app knows the scale it draws with.
        scaled.SetShouldDetectMonitorScaleChanges(false)?;
        // Dropping a file from Explorer on a page would open it.
        controller
            .cast::<ICoreWebView2Controller4>()?
            .SetAllowExternalDrop(false)?;
        controller.CoreWebView2()?
    };
    restrict(&view)?;
    events::listen(&state.on_event, options, environment, &controller, &view)?;
    if let Some(layer) = &state.layer {
        layer.show(&controller.cast()?)?;
        input::listen(state.container.window(), environment, &controller)?;
    }
    let browser = Browser { controller, view };
    let (place, scale) = state.size.get();
    let (background, is_dark) = state.look.get();
    browser.size(place, scale)?;
    browser.dress(background, is_dark)?;
    // SAFETY: a plain call.
    unsafe { browser.controller.SetIsVisible(state.is_shown.get()) }?;
    state.browser.replace(Some(browser));
    Ok(())
}

/// A page of a plugin is a part of the app and not a browser.
fn restrict(view: &ICoreWebView2) -> Result<()> {
    // SAFETY: plain calls.
    unsafe {
        let settings = view.Settings()?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsBuiltInErrorPageEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        settings
            .cast::<ICoreWebView2Settings3>()?
            .SetAreBrowserAcceleratorKeysEnabled(false)?;
        let forms = settings.cast::<ICoreWebView2Settings4>()?;
        forms.SetIsGeneralAutofillEnabled(false)?;
        forms.SetIsPasswordAutosaveEnabled(false)?;
        settings
            .cast::<ICoreWebView2Settings5>()?
            .SetIsPinchZoomEnabled(false)?;
        settings
            .cast::<ICoreWebView2Settings8>()?
            .SetIsReputationCheckingRequired(false)
    }
}

fn tell_failure(state: &State, result: Result<()>) {
    if let Err(error) = result {
        (state.on_event)(WebViewEvent::Failed(error.to_string()));
    }
}
