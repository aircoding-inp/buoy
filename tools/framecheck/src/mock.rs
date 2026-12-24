//! A stand-in for a game: a small flip-model window in the screen's corner that presents every refresh.
//! It takes no focus and no clicks. `--stutter=N` holds back one frame in N, so that the report has something to find.
//! `--load=N` copies a large picture N times a frame and lifts the limit, so that the graphics card sets the pace as in a real game.
//! After so many seconds `--rise=N` puts it above all windows once, and `--move=N` moves it.
use crate::win::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, *}};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_core::*;

pub const TITLE: &str = "Buoy mock game";

pub fn main() -> Res<()> {
    let load = arg("load", 0u32);
    let (secs_, stutter, mut rise, mut shift) = (arg("secs", 60.0), arg("stutter", 0u32), qpc() + ticks(arg("rise", 1e6)), qpc() + ticks(arg("move", 1e6)));
    unsafe {
        let desk = GetDesktopWindow();
        let m = screen_of(desk).rect;
        let (w, h) = (800, 450);
        let r = RECT { left: m.right - w - 20, top: m.bottom - h - 80, right: m.right - 20, bottom: m.bottom - 80 };
        let hwnd = window(w!("BuoyMock"), w!("Buoy mock game"), WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, r)?;
        let (mut d, mut c) = (None, None);
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
        let (d3d, ctx) = (d.ok_or("no device")?, c.ok_or("no context")?);
        let f: IDXGIFactory2 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))?;
        let desc = DXGI_SWAP_CHAIN_DESC1 { Width: w as u32, Height: h as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 3, Scaling: DXGI_SCALING_NONE, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, Flags: (DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 | DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0) as u32, ..Default::default() };
        let chain = f.CreateSwapChainForHwnd(&d3d, hwnd, &desc, None, None)?;
        let c2: IDXGISwapChain2 = chain.cast()?;
        c2.SetMaximumFrameLatency(1)?;
        let wait = c2.GetFrameLatencyWaitableObject();
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let ctx: ID3D11DeviceContext1 = ctx.cast()?;
        let mut big: [Option<ID3D11Texture2D>; 2] = [None, None];
        if load > 0 {
            let d = D3D11_TEXTURE2D_DESC { Width: 2560, Height: 1440, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_R16G16B16A16_FLOAT, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32, ..Default::default() };
            for b in &mut big { d3d.CreateTexture2D(&d, None, Some(b))?; }
        }
        let (keep, mut log) = (flag("log"), vec![]);
        let end = qpc() + ticks(secs_);
        let (mut n, mut modes, mut next) = (0u32, [0u32; 4], qpc() + ticks(1.0));
        let media: Option<IDXGISwapChainMedia> = chain.cast().ok();
        while qpc() < end {
            WaitForSingleObject(wait, 100);
            let b: ID3D11Texture2D = chain.GetBuffer(0)?;
            let mut v = None;
            d3d.CreateRenderTargetView(&b, None, Some(&mut v))?;
            let v = v.ok_or("no view")?;
            ctx.ClearRenderTargetView(&v, &[0.30, 0.36, 0.42, 1.0]);
            let x = (n * 2 % (w as u32 - 60)) as i32;
            ctx.ClearView(&v, &[0.45, 0.52, 0.60, 1.0], Some(&[RECT { left: x, top: h - 12, right: x + 60, bottom: h - 4 }]));
            if stutter > 0 && n % stutter == stutter - 1 { std::thread::sleep(std::time::Duration::from_millis(30)); }
            if let [Some(a), Some(b)] = &big { for i in 0..load { if i % 2 == 0 { ctx.CopyResource(a, b) } else { ctx.CopyResource(b, a) } } }
            if load > 0 { chain.Present(0, DXGI_PRESENT_ALLOW_TEARING).ok()? } else { chain.Present(1, DXGI_PRESENT(0)).ok()? }
            n += 1;
            // what DXGI says about how the pictures reach the screen: composed, own plane, not shown
            let mut s = DXGI_FRAME_STATISTICS_MEDIA::default();
            if let Some(Ok(())) = media.as_ref().map(|m| m.GetFrameStatisticsMedia(&mut s)) { modes[(s.CompositionMode.0 as usize).min(3)] += 1; if keep { log.push((qpc(), s.SyncQPCTime, s.CompositionMode.0, s.PresentCount)); } }
            if flag("modes") && qpc() > next { println!("{} {modes:?}", next); modes = [0; 4]; next += ticks(1.0); }
            if qpc() > rise { rise = i64::MAX; SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)?; }
            if qpc() > shift { shift = i64::MAX; SetWindowPos(hwnd, None, r.left - 40, r.top, 0, 0, SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE)?; }
            pump();
        }
        if keep { std::fs::write("mock-modes.csv", log.iter().map(|l| format!("{},{},{},{}\n", l.0, l.1, l.2, l.3)).collect::<String>())?; }
        let _ = DestroyWindow(hwnd);
    }
    Ok(())
}
