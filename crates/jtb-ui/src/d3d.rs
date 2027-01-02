use std::ffi::c_void;
use std::mem::size_of;

use jtb_core::damage::{Damage, Tracker};
use jtb_core::effect::WaterRipple;
use jtb_core::scene::Scene;
use jtb_core::Edge;
use windows::core::{s, Error, Interface, Result, HRESULT};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext, ID2D1Factory1,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_FACTORY_TYPE_SINGLE_THREADED,
};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{
    ID3DBlob, D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11PixelShader,
    ID3D11RenderTargetView, ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D,
    ID3D11VertexShader, D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_RENDER_TARGET,
    D3D11_BIND_SHADER_RESOURCE, D3D11_BUFFER_DESC, D3D11_COMPARISON_NEVER,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_SAMPLER_DESC,
    D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_USAGE_DEFAULT,
    D3D11_VIEWPORT,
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

const BUFFERS: u32 = 2;
const MAX_RIPPLES: usize = 8;

const HLSL_SHADER: &str = r#"
struct Ripple {
    float4 center_radius;
    float4 phase;
};

cbuffer RippleParams : register(b0) {
    float2 bar_size;
    float2 inner_dir;
    uint ripple_count;
    uint3 _pad;
    Ripple ripples[8];
};

Texture2D bar_tex : register(t0);
SamplerState bar_samp : register(s0);

struct VsOut {
    float4 pos : SV_Position;
};

VsOut vs_main(uint id : SV_VertexID) {
    VsOut o;
    float2 uv = float2((id << 1) & 2, id & 2);
    o.pos = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    return o;
}

float4 ps_main(VsOut input) : SV_Target {
    float2 b = input.pos.xy;
    if (ripple_count == 0) {
        float2 uv0 = clamp(b / max(bar_size, float2(1.0, 1.0)), float2(0.0005, 0.0005), float2(0.9995, 0.9995));
        return bar_tex.Sample(bar_samp, uv0);
    }

    float2 out_n = inner_dir;
    float thickness = abs(dot(bar_size, out_n));
    float cross_coord = dot(b - bar_size * 0.5, out_n);
    float t_cross = (cross_coord + thickness * 0.5) / max(thickness, 1.0);
    float pin_outer = smoothstep(0.0, 0.20, t_cross);

    float2 disp = float2(0.0, 0.0);
    float2 grad = float2(0.0, 0.0);
    float light_strength = 0.0;
    float ripple_wave = 0.0;

    for (uint i = 0; i < ripple_count; ++i) {
        float p_rip = ripples[i].phase.x;
        if (p_rip <= 0.001 || p_rip >= 0.999) {
            continue;
        }
        float2 c = ripples[i].center_radius.xy;
        float2 r = max(ripples[i].center_radius.zw, float2(1.0, 1.0));
        float2 delta_r = b - c;
        float dist = length(delta_r);
        float max_r = max(max(r.x, r.y) * 2.2, 165.0);
        float wave_r = pow(p_rip, 0.78) * max_r;
        float wl = clamp(min(r.x, r.y) * 0.45, 18.0, 32.0);
        float behind = wave_r - dist;
        if (behind > -4.0 && behind < wl * 3.5) {
            float env = smoothstep(-4.0, 6.0, behind)
                * exp(-max(behind, 0.0) / (wl * 1.45))
                * smoothstep(0.0, 0.10, p_rip)
                * (1.0 - smoothstep(0.38, 1.0, p_rip));
            float k = 6.2831853 / wl;
            float ang = behind * k;
            float wave = sin(ang) * env;
            float slope = cos(ang) * env;
            float2 rdir = dist > 0.001 ? delta_r / dist : float2(0.0, 0.0);
            disp += rdir * (-wave * 4.5 * pin_outer);
            grad += rdir * (-slope * 8.0);
            light_strength = max(light_strength, saturate(abs(wave) * 0.7 + abs(slope) * 0.6) * 0.85);
            ripple_wave += wave * 0.8 + slope * 0.4;
        }
    }

    float2 src_b = b + disp;
    float2 uv = clamp(src_b / max(bar_size, float2(1.0, 1.0)), float2(0.0005, 0.0005), float2(0.9995, 0.9995));
    float4 col = bar_tex.Sample(bar_samp, uv);

    if (light_strength > 0.001) {
        float3 n = normalize(float3(grad.x, grad.y, 1.0));
        float3 l = normalize(float3(-0.35, -0.55, 1.0));
        float3 v = float3(0.0, 0.0, 1.0);
        float3 h = normalize(l + v);
        float diff = dot(n, l);
        float spec = pow(max(dot(n, h), 0.0), 24.0) * 0.24 * light_strength;
        col.rgb = col.rgb * (1.0 + (diff - 0.85) * 0.24 * light_strength) + spec * col.a;
    }

    col.rgb = col.rgb * (1.0 + clamp(ripple_wave, -0.8, 0.8) * 0.12)
        + float3(1.0, 0.96, 0.90) * max(ripple_wave, 0.0) * 0.16 * col.a;
    return col;
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ShaderRipple {
    center_radius: [f32; 4],
    phase: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ShaderConstants {
    bar_size: [f32; 2],
    inner_dir: [f32; 2],
    ripple_count: u32,
    _pad: [u32; 3],
    ripples: [ShaderRipple; MAX_RIPPLES],
}

fn compile_shader(entry: windows::core::PCSTR, target: windows::core::PCSTR) -> Result<ID3DBlob> {
    let mut code: Option<ID3DBlob> = None;
    let mut errors: Option<ID3DBlob> = None;
    let res = unsafe {
        D3DCompile(
            HLSL_SHADER.as_ptr() as *const c_void,
            HLSL_SHADER.len(),
            None,
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut code,
            Some(&mut errors),
        )
    };
    if let Err(err) = res {
        if let Some(blob) = errors {
            let msg = unsafe {
                let ptr = blob.GetBufferPointer() as *const u8;
                let len = blob.GetBufferSize();
                std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).unwrap_or("shader error")
            };
            return Err(Error::new(HRESULT(err.code().0), msg));
        }
        return Err(err);
    }
    Ok(code.expect("D3DCompile succeeded without blob"))
}

struct Offscreen {
    srv: ID3D11ShaderResourceView,
    d2d: ID2D1Bitmap1,
}

fn create_offscreen(
    device: &ID3D11Device,
    d2d_context: &ID2D1DeviceContext,
    width: u32,
    height: u32,
) -> Result<Offscreen> {
    unsafe {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width.max(1),
            Height: height.max(1),
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut tex: Option<ID3D11Texture2D> = None;
        device.CreateTexture2D(&desc, None, Some(&mut tex))?;
        let tex = tex.expect("CreateTexture2D returned None");

        let mut srv: Option<ID3D11ShaderResourceView> = None;
        device.CreateShaderResourceView(&tex, None, Some(&mut srv))?;
        let srv = srv.expect("CreateShaderResourceView returned None");

        let dxgi_surface: IDXGISurface = tex.cast()?;
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let d2d = d2d_context.CreateBitmapFromDxgiSurface(&dxgi_surface, Some(&props))?;
        d2d_context.SetTarget(&d2d);
        d2d_context.SetDpi(96.0, 96.0);
        Ok(Offscreen { srv, d2d })
    }
}

pub struct D3dRenderer {
    size: (u32, u32),
    edge: Edge,
    ripples: Vec<WaterRipple>,
    last_ripples: Vec<WaterRipple>,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    swap_chain: IDXGISwapChain1,
    d2d_context: ID2D1DeviceContext,
    _dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    offscreen: Option<Offscreen>,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    cbuffer: ID3D11Buffer,
    painter: ScenePainter,
    tracker: Tracker,
}

impl D3dRenderer {
    pub fn new(hwnd: HWND, width: u32, height: u32) -> Result<D3dRenderer> {
        unsafe {
            let size = (width.max(1), height.max(1));
            let mut device: Option<ID3D11Device> = None;
            let mut context: Option<ID3D11DeviceContext> = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device = device.expect("D3D11CreateDevice returned None device");
            let context = context.expect("D3D11CreateDevice returned None context");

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

            let vs_blob = compile_shader(s!("vs_main"), s!("vs_5_0"))?;
            let ps_blob = compile_shader(s!("ps_main"), s!("ps_5_0"))?;
            let vs_bytes = std::slice::from_raw_parts(
                vs_blob.GetBufferPointer() as *const u8,
                vs_blob.GetBufferSize(),
            );
            let ps_bytes = std::slice::from_raw_parts(
                ps_blob.GetBufferPointer() as *const u8,
                ps_blob.GetBufferSize(),
            );
            let mut vs: Option<ID3D11VertexShader> = None;
            device.CreateVertexShader(vs_bytes, None, Some(&mut vs))?;
            let mut ps: Option<ID3D11PixelShader> = None;
            device.CreatePixelShader(ps_bytes, None, Some(&mut ps))?;

            let sampler_desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                ComparisonFunc: D3D11_COMPARISON_NEVER,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            let mut sampler: Option<ID3D11SamplerState> = None;
            device.CreateSamplerState(&sampler_desc, Some(&mut sampler))?;

            let cb_desc = D3D11_BUFFER_DESC {
                ByteWidth: size_of::<ShaderConstants>() as u32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                ..Default::default()
            };
            let mut cbuffer: Option<ID3D11Buffer> = None;
            device.CreateBuffer(&cb_desc, None, Some(&mut cbuffer))?;

            let offscreen = create_offscreen(&device, &d2d_context, size.0, size.1)?;

            Ok(D3dRenderer {
                size,
                edge: Edge::Bottom,
                ripples: Vec::new(),
                last_ripples: Vec::new(),
                device,
                context,
                swap_chain,
                d2d_context,
                _dcomp_device: dcomp_device,
                _dcomp_target: dcomp_target,
                _dcomp_visual: dcomp_visual,
                offscreen: Some(offscreen),
                vs: vs.expect("CreateVertexShader returned None"),
                ps: ps.expect("CreatePixelShader returned None"),
                sampler: sampler.expect("CreateSamplerState returned None"),
                cbuffer: cbuffer.expect("CreateBuffer returned None"),
                painter: ScenePainter::new(1.0)?,
                tracker: Tracker::new(1),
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
            self.d2d_context.SetTarget(None);
            self.offscreen = None;
            self.context.OMSetRenderTargets(None, None);
            self.swap_chain.ResizeBuffers(
                BUFFERS,
                size.0,
                size.1,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                Default::default(),
            )?;
            let offscreen = create_offscreen(&self.device, &self.d2d_context, size.0, size.1)?;
            self.offscreen = Some(offscreen);
        }
        self.size = size;
        Ok(())
    }

    fn set_ripples(&mut self, edge: Edge, ripples: &[WaterRipple]) {
        self.edge = edge;
        self.ripples.clear();
        self.ripples.extend_from_slice(ripples);
    }

    fn measure_text_width(&mut self, font_px: f32, text: &str) -> Result<f32> {
        self.painter.measure_text_width(font_px, text)
    }

    fn draw(&mut self, scene: &Scene) -> Result<()> {
        let damage = self.tracker.next(scene);
        if damage == Damage::None && self.ripples == self.last_ripples {
            return Ok(());
        }
        if damage != Damage::None {
            if let Err(err) = self.painter.draw_onto(&self.d2d_context, scene, &damage) {
                self.tracker.reset();
                return Err(err);
            }
        }
        let Some(offscreen) = &self.offscreen else {
            return Ok(());
        };
        let _keep = &offscreen.d2d;
        let inner_dir = match self.edge {
            Edge::Bottom => [0.0, -1.0],
            Edge::Top => [0.0, 1.0],
            Edge::Right => [-1.0, 0.0],
            Edge::Left => [1.0, 0.0],
        };
        let count = self.ripples.len().min(MAX_RIPPLES);
        let mut ripples = [ShaderRipple::default(); MAX_RIPPLES];
        for (dst, src) in ripples.iter_mut().zip(self.ripples.iter().take(count)) {
            *dst = ShaderRipple {
                center_radius: [src.center_x, src.center_y, src.radius_x, src.radius_y],
                phase: [src.phase, 0.0, 0.0, 0.0],
            };
        }
        let constants = ShaderConstants {
            bar_size: [self.size.0 as f32, self.size.1 as f32],
            inner_dir,
            ripple_count: count as u32,
            _pad: [0; 3],
            ripples,
        };
        let presented = unsafe {
            let backbuffer: ID3D11Texture2D = self.swap_chain.GetBuffer(0)?;
            let mut rtv: Option<ID3D11RenderTargetView> = None;
            self.device
                .CreateRenderTargetView(&backbuffer, None, Some(&mut rtv))?;
            let rtv_handle = rtv.as_ref().cloned();
            self.context.OMSetRenderTargets(Some(&[rtv_handle]), None);
            if let Some(rtv_ref) = &rtv {
                self.context
                    .ClearRenderTargetView(rtv_ref, &[0.0, 0.0, 0.0, 0.0]);
            }
            let viewport = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: self.size.0 as f32,
                Height: self.size.1 as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            self.context.RSSetViewports(Some(&[viewport]));
            self.context.UpdateSubresource(
                &self.cbuffer,
                0,
                None,
                &constants as *const _ as *const c_void,
                0,
                0,
            );
            self.context
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.IASetInputLayout(None);
            self.context.VSSetShader(&self.vs, None);
            self.context.PSSetShader(&self.ps, None);
            self.context
                .PSSetConstantBuffers(0, Some(&[Some(self.cbuffer.clone())]));
            self.context
                .PSSetShaderResources(0, Some(&[Some(offscreen.srv.clone())]));
            self.context
                .PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            self.context.Draw(3, 0);
            self.context.PSSetShaderResources(0, Some(&[None]));
            self.context.OMSetRenderTargets(None, None);
            self.swap_chain.Present(0, Default::default()).ok()
        };
        if presented.is_err() {
            self.tracker.reset();
        } else {
            self.last_ripples.clear();
            self.last_ripples.extend_from_slice(&self.ripples);
        }
        presented
    }
}
