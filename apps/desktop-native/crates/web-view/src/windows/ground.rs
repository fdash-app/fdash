//! The colour under a page that lies below the window: until the browser draws, the desktop would be seen there. A window
//! as GPUI makes it shows nothing its children paint, only layers, so the colour is a layer too.

use windows::Win32::Foundation::{HMODULE, HWND, POINT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BOX, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice,
    ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::DirectComposition::{
    DCOMPOSITION_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, DCOMPOSITION_BORDER_MODE_HARD,
    DCompositionCreateDevice2, IDCompositionDesktopDevice, IDCompositionSurface,
    IDCompositionTarget,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT_B8G8R8A8_UNORM};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::core::{Interface as _, Result};

/// A small square is stretched over more than any screen; the window cuts it.
const SIDE: u32 = 16;
const STRETCH: f32 = 2048.0;

pub(super) struct Ground {
    device: IDCompositionDesktopDevice,
    context: ID3D11DeviceContext,
    surface: IDCompositionSurface,
    /// The layer is on the window as long as this lives.
    _target: IDCompositionTarget,
}

impl Ground {
    /// Below the child windows of `window` and below its layer.
    pub fn new(window: HWND, color: [u8; 3]) -> Result<Self> {
        // SAFETY: the window is ours; what is made is written to places of ours.
        let ground = unsafe {
            let (mut drawing, mut context): (Option<ID3D11Device>, _) = (None, None);
            // By the processor: a graphics card can be lost, and one square needs none.
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&raw mut drawing),
                None,
                Some(&raw mut context),
            )?;
            let missing = windows::core::Error::from_thread;
            let drawing: IDXGIDevice = drawing.ok_or_else(missing)?.cast()?;
            let device: IDCompositionDesktopDevice = DCompositionCreateDevice2(&drawing)?;
            let surface = device.CreateSurface(
                SIDE,
                SIDE,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_IGNORE,
            )?;
            let visual = device.CreateVisual()?;
            let stretch = device.CreateScaleTransform()?;
            stretch.SetScaleX2(STRETCH)?;
            stretch.SetScaleY2(STRETCH)?;
            visual.SetTransform(&stretch)?;
            visual.SetBitmapInterpolationMode(
                DCOMPOSITION_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
            )?;
            visual.SetBorderMode(DCOMPOSITION_BORDER_MODE_HARD)?;
            visual.SetContent(&surface)?;
            let target = device.CreateTargetForHwnd(window, false)?;
            target.SetRoot(&visual)?;
            Self {
                device,
                context: context.ok_or_else(missing)?,
                surface,
                _target: target,
            }
        };
        ground.color(color)?;
        Ok(ground)
    }

    pub fn color(&self, [red, green, blue]: [u8; 3]) -> Result<()> {
        let pixels = [blue, green, red, 255].repeat((SIDE * SIDE) as usize);
        let mut at = POINT::default();
        // SAFETY: the box lies in the part of the texture we were given, and `pixels` holds all of it.
        unsafe {
            let texture: ID3D11Texture2D = self.surface.BeginDraw(None, &raw mut at)?;
            let (left, top) = (at.x.cast_unsigned(), at.y.cast_unsigned());
            let part = D3D11_BOX {
                left,
                top,
                front: 0,
                right: left + SIDE,
                bottom: top + SIDE,
                back: 1,
            };
            self.context.UpdateSubresource(
                &texture,
                0,
                Some(&raw const part),
                pixels.as_ptr().cast(),
                SIDE * 4,
                0,
            );
            self.surface.EndDraw()?;
            self.device.Commit()
        }
    }
}
