use std::ffi::c_void;
use std::mem::size_of;

use jtb_core::lens::{BULGE_OVERHANG_FRACTION, MAX_LENSES};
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

const SUPERSAMPLE: u32 = 2;

const HLSL_SHADER: &str = r#"
struct Lens {
    float4 center_radius;
    float4 state;
    float4 ripple;
};

cbuffer LensParams : register(b0) {
    float2 bar_origin;
    float2 bar_size;
    float2 inner_dir;
    float max_bulge;
    uint lens_count;
    Lens lenses[8];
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
    float2 b = input.pos.xy - bar_origin;
    float2 out_n = inner_dir;
    float2 along_dir = float2(abs(out_n.y), abs(out_n.x));

    float along = dot(b, along_dir);
    float span = dot(bar_size, along_dir);
    if (along < -8.0 || along > span + 8.0) {
        return float4(0.0, 0.0, 0.0, 0.0);
    }

    float thickness = abs(dot(bar_size, out_n));
    float2 b_rel = b - bar_size * 0.5;
    float cross_coord = dot(b_rel, out_n);
    float t_cross = (cross_coord + thickness * 0.5) / max(thickness, 1.0);
    if (t_cross < 0.0) {
        return float4(0.0, 0.0, 0.0, 0.0);
    }

    float bulge_px = 0.0;
    float shadow_strength = 0.0;
    for (uint i = 0; i < lens_count; ++i) {
        float2 c = lenses[i].center_radius.xy;
        float2 r = max(lenses[i].center_radius.zw, float2(1.0, 1.0));
        float z = lenses[i].state.x;
        float p_val = lenses[i].state.w;
        float rad_along = max(dot(r, along_dir), 1.0);
        float u = (along - dot(c, along_dir)) / rad_along;
        if (abs(u) < 1.0) {
            float t = 1.0 - u * u;
            float hover_bell = t * t;
            float rubber_bell = t * t * t;
            bulge_px += max_bulge * (z * 0.75 * hover_bell + p_val * rubber_bell);
            shadow_strength = max(shadow_strength, max(saturate(z) * hover_bell, saturate(p_val) * rubber_bell));
        }
        float p_rip = lenses[i].ripple.x;
        if (p_rip > 0.001 && p_rip < 0.999) {
            float max_r = max(max(r.x, r.y) * 2.2, 165.0);
            float wave_r = pow(p_rip, 0.78) * max_r;
            float wl = clamp(min(r.x, r.y) * 0.45, 18.0, 32.0);
            float d_along = along - dot(c, along_dir);
            float d_cross = thickness * 0.5 - dot(c - bar_size * 0.5, out_n);
            float edge_dist = sqrt(d_along * d_along + d_cross * d_cross);
            float behind = wave_r - edge_dist;
            if (behind > -4.0 && behind < wl * 3.5) {
                float env = smoothstep(-4.0, 6.0, behind)
                    * exp(-max(behind, 0.0) / (wl * 1.45))
                    * smoothstep(0.0, 0.10, p_rip)
                    * (1.0 - smoothstep(0.38, 1.0, p_rip));
                float k = 6.2831853 / wl;
                bulge_px += max_bulge * 0.14 * sin(behind * k) * env;
            }
        }
    }
    bulge_px = clamp(bulge_px, -max_bulge * 0.45, max_bulge * 1.25);
    float t_edge = 1.0 + bulge_px / max(thickness, 1.0);

    float along_cov = saturate(min(along, span - along) + 0.5);
    float edge_cov = saturate((t_edge - t_cross) * thickness + 0.5) * along_cov;

    if (edge_cov <= 0.001) {
        float dist_out = max(t_cross - t_edge, 0.0) * thickness;
        float span_fade = saturate(min(along + 6.0, span - along + 6.0) / 6.0);
        float shadow = exp(-dist_out * 0.22) * 0.55 * shadow_strength * span_fade;
        return float4(0.0, 0.0, 0.0, shadow);
    }

    float2 b_unbulged = b - out_n * (t_cross * bulge_px / max(t_edge, 1.0));
    float pin_outer = smoothstep(0.0, 0.20, t_cross);
    float2 disp = float2(0.0, 0.0);
    float2 grad = float2(0.0, 0.0);
    float light_strength = 0.0;
    float ripple_wave = 0.0;

    for (uint j = 0; j < lens_count; ++j) {
        float2 c = lenses[j].center_radius.xy;
        float2 r = max(lenses[j].center_radius.zw, float2(1.0, 1.0));
        float z = clamp(lenses[j].state.x, -0.40, 1.45);
        float p_val = clamp(lenses[j].state.w, -0.55, 1.60);
        float2 sway = lenses[j].state.yz;
        float2 d = (b_unbulged - c) / r;
        float r2 = dot(d, d);
        if (r2 < 1.0) {
            float dome = 1.0 - r2;
            float weight = dome * dome;
            float eff_z = clamp(z * 0.90 + p_val * 1.15, -0.55, 1.75);
            float2 squash = along_dir * dot(b_unbulged - c, along_dir) * (0.16 * p_val * weight);
            disp += (b_unbulged - c) * (-0.45 * eff_z * weight * pin_outer) + squash - sway * weight;
            grad += (-4.0 * dome * d / r) * (z * 20.0 + p_val * 28.0);
            light_strength = max(light_strength, saturate(abs(z) + abs(p_val) * 1.2) * weight);
        }
        float p_rip = lenses[j].ripple.x;
        if (p_rip > 0.001 && p_rip < 0.999) {
            float2 delta_r = b_unbulged - c;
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
    }

    float2 src_b = b_unbulged + disp;
    float2 uv = clamp(src_b / max(bar_size, float2(1.0, 1.0)), float2(0.0005, 0.0005), float2(0.9995, 0.9995));
    float4 col = bar_tex.Sample(bar_samp, uv);

    if (light_strength > 0.001) {
        float3 n = normalize(float3(grad.x, grad.y, 1.0));
        float3 l = normalize(float3(-0.35, -0.55, 1.0));
        float3 v = float3(0.0, 0.0, 1.0);
        float3 h = normalize(l + v);
        float diff = dot(n, l);
        float spec = pow(max(dot(n, h), 0.0), 24.0) * 0.22 * light_strength;
        col.rgb = col.rgb * (1.0 + (diff - 0.85) * 0.24 * light_strength) + spec * col.a;
    }

    float rim = smoothstep(t_edge - 2.5 / max(thickness, 1.0), t_edge, t_cross) * 0.20 * shadow_strength;
    col.rgb += rim * col.a;
    col.rgb = col.rgb * (1.0 + clamp(ripple_wave, -0.8, 0.8) * 0.10)
        + float3(1.0, 0.96, 0.90) * max(ripple_wave, 0.0) * 0.14 * col.a;

    return col * edge_cov;
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ShaderLens {
    center_radius: [f32; 4],
    state: [f32; 4],
    ripple: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ShaderConstants {
    bar_origin: [f32; 2],
    bar_size: [f32; 2],
    inner_dir: [f32; 2],
    max_bulge: f32,
    lens_count: u32,
    lenses: [ShaderLens; MAX_LENSES],
}

fn bar_dimensions(edge: Edge, sw_w: u32, sw_h: u32, overhang: i32) -> (u32, u32, f32, f32) {
    let over = overhang.max(0) as u32;
    if edge.is_horizontal() {
        let bar_h = sw_h.saturating_sub(over).max(1);
        let oy = if edge == Edge::Bottom {
            over as f32
        } else {
            0.0
        };
        (sw_w.max(1), bar_h, 0.0, oy)
    } else {
        let bar_w = sw_w.saturating_sub(over).max(1);
        let ox = if edge == Edge::Right {
            over as f32
        } else {
            0.0
        };
        (bar_w, sw_h.max(1), ox, 0.0)
    }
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

struct Targets {
    rtv: ID3D11RenderTargetView,
    offscreen_srv: ID3D11ShaderResourceView,
    offscreen_d2d: ID2D1Bitmap1,
}

fn create_targets(
    device: &ID3D11Device,
    d2d_context: &ID2D1DeviceContext,
    swap_chain: &IDXGISwapChain1,
    bar_w: u32,
    bar_h: u32,
) -> Result<Targets> {
    unsafe {
        let backbuffer: ID3D11Texture2D = swap_chain.GetBuffer(0)?;
        let mut rtv: Option<ID3D11RenderTargetView> = None;
        device.CreateRenderTargetView(&backbuffer, None, Some(&mut rtv))?;
        let rtv = rtv.expect("CreateRenderTargetView returned None");

        let tex_desc = D3D11_TEXTURE2D_DESC {
            Width: (bar_w * SUPERSAMPLE).max(1),
            Height: (bar_h * SUPERSAMPLE).max(1),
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
        device.CreateTexture2D(&tex_desc, None, Some(&mut tex))?;
        let tex = tex.expect("CreateTexture2D returned None");

        let mut offscreen_srv: Option<ID3D11ShaderResourceView> = None;
        device.CreateShaderResourceView(&tex, None, Some(&mut offscreen_srv))?;
        let offscreen_srv = offscreen_srv.expect("CreateShaderResourceView returned None");

        let dxgi_surface: IDXGISurface = tex.cast()?;
        let dpi = 96.0 * SUPERSAMPLE as f32;
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: dpi,
            dpiY: dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: std::mem::ManuallyDrop::new(None),
        };
        let offscreen_d2d = d2d_context.CreateBitmapFromDxgiSurface(&dxgi_surface, Some(&props))?;
        d2d_context.SetTarget(&offscreen_d2d);
        d2d_context.SetDpi(dpi, dpi);

        Ok(Targets {
            rtv,
            offscreen_srv,
            offscreen_d2d,
        })
    }
}

pub struct D3dRenderer {
    edge: Edge,
    overhang: i32,
    sw_w: u32,
    sw_h: u32,
    bar_w: u32,
    bar_h: u32,
    bar_ox: f32,
    bar_oy: f32,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    swap_chain: IDXGISwapChain1,
    d2d_context: ID2D1DeviceContext,
    _dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    targets: Option<Targets>,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    sampler: ID3D11SamplerState,
    cbuffer: ID3D11Buffer,
    painter: ScenePainter,
}

impl D3dRenderer {
    pub fn new(hwnd: HWND, sw_w: u32, sw_h: u32, edge: Edge, overhang: i32) -> Result<D3dRenderer> {
        unsafe {
            let sw_w = sw_w.max(1);
            let sw_h = sw_h.max(1);
            let (bar_w, bar_h, bar_ox, bar_oy) = bar_dimensions(edge, sw_w, sw_h, overhang);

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
                Width: sw_w,
                Height: sw_h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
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

            let targets = create_targets(&device, &d2d_context, &swap_chain, bar_w, bar_h)?;

            Ok(D3dRenderer {
                edge,
                overhang,
                sw_w,
                sw_h,
                bar_w,
                bar_h,
                bar_ox,
                bar_oy,
                device,
                context,
                swap_chain,
                d2d_context,
                _dcomp_device: dcomp_device,
                _dcomp_target: dcomp_target,
                _dcomp_visual: dcomp_visual,
                targets: Some(targets),
                vs: vs.expect("CreateVertexShader returned None"),
                ps: ps.expect("CreatePixelShader returned None"),
                sampler: sampler.expect("CreateSamplerState returned None"),
                cbuffer: cbuffer.expect("CreateBuffer returned None"),
                painter: ScenePainter::new(SUPERSAMPLE as f32)?,
            })
        }
    }
}

impl Renderer for D3dRenderer {
    fn resize(&mut self, sw_w: u32, sw_h: u32) -> Result<()> {
        let sw_w = sw_w.max(1);
        let sw_h = sw_h.max(1);
        if sw_w == self.sw_w && sw_h == self.sw_h {
            return Ok(());
        }
        self.sw_w = sw_w;
        self.sw_h = sw_h;
        let (bar_w, bar_h, bar_ox, bar_oy) = bar_dimensions(self.edge, sw_w, sw_h, self.overhang);
        self.bar_w = bar_w;
        self.bar_h = bar_h;
        self.bar_ox = bar_ox;
        self.bar_oy = bar_oy;
        unsafe {
            self.d2d_context.SetTarget(None);
            self.targets = None;
            self.context.OMSetRenderTargets(None, None);
            self.swap_chain.ResizeBuffers(
                2,
                sw_w,
                sw_h,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                Default::default(),
            )?;
            let targets = create_targets(
                &self.device,
                &self.d2d_context,
                &self.swap_chain,
                bar_w,
                bar_h,
            )?;
            self.targets = Some(targets);
        }
        Ok(())
    }

    fn measure_text_width(&mut self, font_px: f32, text: &str) -> Result<f32> {
        self.painter.measure_text_width(font_px, text)
    }

    fn draw(&mut self, scene: &Scene) -> Result<()> {
        self.painter.draw_onto(&self.d2d_context, scene)?;
        let Some(targets) = &self.targets else {
            return Ok(());
        };
        let _keep = &targets.offscreen_d2d;
        let inner_dir = match self.edge {
            Edge::Bottom => [0.0, -1.0],
            Edge::Top => [0.0, 1.0],
            Edge::Right => [-1.0, 0.0],
            Edge::Left => [1.0, 0.0],
        };
        let count = scene.lenses.len().min(MAX_LENSES);
        let mut lenses = [ShaderLens::default(); MAX_LENSES];
        for (dst, src) in lenses.iter_mut().zip(scene.lenses.iter().take(count)) {
            *dst = ShaderLens {
                center_radius: [src.center_x, src.center_y, src.radius_x, src.radius_y],
                state: [src.zoom, src.sway_x, src.sway_y, src.protrude],
                ripple: [src.ripple, 0.0, 0.0, 0.0],
            };
        }
        let constants = ShaderConstants {
            bar_origin: [self.bar_ox, self.bar_oy],
            bar_size: [self.bar_w as f32, self.bar_h as f32],
            inner_dir,
            max_bulge: self.overhang.max(0) as f32 * BULGE_OVERHANG_FRACTION,
            lens_count: count as u32,
            lenses,
        };
        unsafe {
            let rtv = Some(targets.rtv.clone());
            self.context.OMSetRenderTargets(Some(&[rtv]), None);
            self.context
                .ClearRenderTargetView(&targets.rtv, &[0.0, 0.0, 0.0, 0.0]);
            let viewport = D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: self.sw_w as f32,
                Height: self.sw_h as f32,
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
                .PSSetShaderResources(0, Some(&[Some(targets.offscreen_srv.clone())]));
            self.context
                .PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            self.context.Draw(3, 0);
            self.context.PSSetShaderResources(0, Some(&[None]));
            let _ = self.swap_chain.Present(0, Default::default());
        }
        Ok(())
    }
}
