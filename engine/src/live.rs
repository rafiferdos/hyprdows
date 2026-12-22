//! Live pictures of single windows (Windows.Graphics.Capture), also of windows on other desktops. A minimized window gives none.
//! Starting a capture takes about 7 ms, so that happens on a thread of its own; the pictures are collected by the worker.
use crate::fx::Tex;
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;
use windows::core::*;
use windows::Graphics::Capture::*;
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::Com::*;
use windows::Win32::System::WinRT::Direct3D11::*;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The capture classes may be used from any thread.
struct Any<T>(T);
unsafe impl<T> Send for Any<T> {}

pub struct Live { pub hwnd: isize, pool: Direct3D11CaptureFramePool, session: GraphicsCaptureSession, dev: IDirect3DDevice, size: SizeInt32, pub tex: Option<Tex>, at: Option<Instant> }

pub struct Starting(Receiver<Any<Live>>);
impl Starting { pub fn next(&self) -> Option<Live> { self.0.try_recv().ok().map(|a| a.0) } }

fn open(dev: &IDirect3DDevice, hwnd: isize) -> Result<Live> {
    let item: GraphicsCaptureItem = unsafe { factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(HWND(hwnd as *mut _))? };
    let size = item.Size()?;
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(dev, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, size)?;
    let session = pool.CreateCaptureSession(&item)?;
    let _ = session.SetIsCursorCaptureEnabled(false); let _ = session.SetIsBorderRequired(false);
    session.StartCapture()?;
    Ok(Live { hwnd, pool, session, dev: dev.clone(), size, tex: None, at: None })
}

/// Start capturing these windows, in this order.
pub fn start(dev: &ID3D11Device, hwnds: Vec<isize>) -> Result<Starting> {
    if let Ok(m) = dev.cast::<ID3D11Multithread>() { unsafe { let _ = m.SetMultithreadProtected(true); } }
    let rt = Any(unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dev.cast::<IDXGIDevice>()?)? }.cast::<IDirect3DDevice>()?);
    let (tx, rx) = channel();
    std::thread::Builder::new().name("capture".into()).spawn(move || {
        let rt = rt; unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        for h in hwnds { if let Ok(l) = open(&rt.0, h) { if let Err(l) = tx.send(Any(l)) { stop(vec![l.0 .0]); break; } } }
    }).map_err(|_| Error::from(E_FAIL))?;
    Ok(Starting(rx))
}

/// Ending a capture takes a moment too.
pub fn stop(v: Vec<Live>) {
    if v.is_empty() { return; }
    let v = Any(v);
    std::thread::spawn(move || { let v = v; unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } for l in v.0 { let _ = l.session.Close(); let _ = l.pool.Close(); } });
}

impl Live {
    /// Take the newest picture, unless the last one is younger than `every` ms. True if there is a new one.
    pub fn poll(&mut self, dev: &ID3D11Device, ctx: &ID3D11DeviceContext, every: u128) -> bool {
        if self.at.is_some_and(|t| t.elapsed().as_millis() < every) { return false; }
        let mut newest = None;
        while let Ok(f) = self.pool.TryGetNextFrame() { newest = Some(f); }
        newest.is_some_and(|f| self.take(&f, dev, ctx).is_ok())
    }

    fn take(&mut self, f: &Direct3D11CaptureFrame, dev: &ID3D11Device, ctx: &ID3D11DeviceContext) -> Result<()> {
        let size = f.ContentSize()?;
        let src: ID3D11Texture2D = unsafe { f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface()? };
        let mut d = D3D11_TEXTURE2D_DESC::default(); unsafe { src.GetDesc(&mut d); }
        let (w, h) = ((size.Width.max(1) as u32).min(d.Width), (size.Height.max(1) as u32).min(d.Height));
        if self.tex.as_ref().is_none_or(|t| t.size() != (w, h)) { self.tex = Some(crate::fx::mipped(dev, w, h).map_err(|_| Error::from(E_FAIL))?); }
        let t = self.tex.as_ref().unwrap();
        unsafe { ctx.CopySubresourceRegion(&t.tex, 0, 0, 0, 0, &src, 0, Some(&D3D11_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 })); ctx.GenerateMips(&t.srv); }
        let _ = f.Close();
        self.at = Some(Instant::now());
        // the window was resized: the next pictures need a pool of the new size
        if size != self.size { self.size = size; self.pool.Recreate(&self.dev, DirectXPixelFormat::B8G8R8A8UIntNormalized, 1, size)?; }
        Ok(())
    }
}

/// The desktop without any window: the wallpaper and its icons.
#[derive(Default)]
pub struct Wall { pub tex: Option<Tex>, starting: Option<Starting>, live: Option<Live>, asked: Option<Instant> }
impl Wall {
    /// Ask for a new picture if the last one is a while old. It arrives some 60 ms later.
    pub fn refresh(&mut self, dev: &ID3D11Device) {
        if self.asked.is_some_and(|t| t.elapsed().as_secs() < 20) { return; }
        let Ok(h) = (unsafe { FindWindowW(w!("Progman"), None) }) else { return };
        self.asked = Some(Instant::now());
        self.starting = start(dev, vec![h.0 as isize]).ok();
    }
    /// True once when a new picture is in.
    pub fn poll(&mut self, dev: &ID3D11Device, ctx: &ID3D11DeviceContext) -> bool {
        if let Some(l) = self.starting.as_ref().and_then(|s| s.next()) { self.live = Some(l); self.starting = None; }
        let Some(l) = self.live.as_mut() else { return false };
        if !l.poll(dev, ctx, 0) { return false; }
        self.tex = l.tex.clone(); stop(self.live.take().into_iter().collect()); true
    }
}
