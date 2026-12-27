//! A page without a window: the browser draws into a layer of DirectComposition, which lies on our container window.

use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CompositionController;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice2, IDCompositionDesktopDevice, IDCompositionTarget,
    IDCompositionVisual2,
};
use windows::core::Result;

pub(super) struct Layer {
    device: IDCompositionDesktopDevice,
    /// The layer is on the window as long as this lives.
    _target: IDCompositionTarget,
    visual: IDCompositionVisual2,
}

impl Layer {
    pub fn new(window: HWND) -> Result<Self> {
        // SAFETY: the window is ours. Without a device to draw with, as only the browser draws.
        unsafe {
            let device: IDCompositionDesktopDevice = DCompositionCreateDevice2(None)?;
            let target = device.CreateTargetForHwnd(window, true)?;
            let visual = device.CreateVisual()?;
            target.SetRoot(&visual)?;
            Ok(Self {
                device,
                _target: target,
                visual,
            })
        }
    }

    pub fn show(&self, controller: &ICoreWebView2CompositionController) -> Result<()> {
        // SAFETY: plain calls; both sides keep the layer alive by counting.
        unsafe {
            controller.SetRootVisualTarget(&self.visual)?;
            self.device.Commit()
        }
    }
}
