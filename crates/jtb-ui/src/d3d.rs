use jtb_core::damage::{Damage, Tracker};
use jtb_core::scene::Scene;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_FACTORY_TYPE_SINGLE_THREADED,
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

use crate::d2d::ScenePainter;
use crate::Renderer;

/// With `FLIP_SEQUENTIAL` each keeps its frame until it is drawn on again.
const BUFFERS: u32 = 2;

/// Makes the swap chain's back buffer what `context` draws on.
fn set_target(context: &ID2D1DeviceContext, swap_chain: &IDXGISwapChain1) -> Result<()> {
    unsafe {
        let surface: IDXGISurface = swap_chain.GetBuffer(0)?;
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            // Scene coordinates are physical pixels.
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let bitmap = context.CreateBitmapFromDxgiSurface(&surface, Some(&props))?;
        context.SetTarget(&bitmap);
        context.SetDpi(96.0, 96.0);
    }
    Ok(())
}

pub struct D3dRenderer {
    size: (u32, u32),
    swap_chain: IDXGISwapChain1,
    d2d_context: ID2D1DeviceContext,
    _dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    painter: ScenePainter,
    tracker: Tracker,
}

impl D3dRenderer {
    pub fn new(hwnd: HWND, width: u32, height: u32) -> Result<D3dRenderer> {
        unsafe {
            let size = (width.max(1), height.max(1));
            let mut device: Option<ID3D11Device> = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
            let device = device.expect("D3D11CreateDevice returned None device");

            let dxgi_device: IDXGIDevice = device.cast()?;
            let dxgi_adapter = dxgi_device.GetAdapter()?;
            let dxgi_factory: IDXGIFactory2 = dxgi_adapter.GetParent()?;

            let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0,
                Height: size.1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: BUFFERS,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swap_chain =
                dxgi_factory.CreateSwapChainForComposition(&dxgi_device, &sc_desc, None)?;

            let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
            let dcomp_target = dcomp_device.CreateTargetForHwnd(hwnd, true)?;
            let dcomp_visual = dcomp_device.CreateVisual()?;
            dcomp_visual.SetContent(&swap_chain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            dcomp_device.Commit()?;

            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d_device: ID2D1Device = d2d_factory.CreateDevice(&dxgi_device)?;
            let d2d_context = d2d_device.CreateDeviceContext(Default::default())?;
            set_target(&d2d_context, &swap_chain)?;

            Ok(D3dRenderer {
                size,
                swap_chain,
                d2d_context,
                _dcomp_device: dcomp_device,
                _dcomp_target: dcomp_target,
                _dcomp_visual: dcomp_visual,
                painter: ScenePainter::new(1.0)?,
                tracker: Tracker::new(BUFFERS as usize),
            })
        }
    }
}

impl Renderer for D3dRenderer {
    fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        let size = (width.max(1), height.max(1));
        if size == self.size {
            return Ok(());
        }
        self.tracker.reset();
        unsafe {
            // The buffers cannot be resized while the context still holds one.
            self.d2d_context.SetTarget(None);
            self.swap_chain.ResizeBuffers(
                BUFFERS,
                size.0,
                size.1,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                Default::default(),
            )?;
        }
        set_target(&self.d2d_context, &self.swap_chain)?;
        self.size = size;
        Ok(())
    }

    fn measure_text_width(&mut self, font_px: f32, text: &str) -> Result<f32> {
        self.painter.measure_text_width(font_px, text)
    }

    fn draw(&mut self, scene: &Scene) -> Result<()> {
        let damage = self.tracker.next(scene);
        if damage == Damage::None {
            return Ok(());
        }
        let drawn = self
            .painter
            .draw_onto(&self.d2d_context, scene, &damage)
            .and_then(|()| unsafe { self.swap_chain.Present(0, Default::default()).ok() });
        if drawn.is_err() {
            self.tracker.reset();
        }
        drawn
    }
}
