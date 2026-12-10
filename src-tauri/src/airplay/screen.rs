// Draws the mirrored picture with the graphics card: the decoder's own pixels (NV12) go up as they are,
// Direct2D turns them into colours and scales them with a good filter. The bar is drawn on top.
use windows::core::{w, Error, Interface, Result};
use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows_numerics::{Matrix3x2, Vector2};

/// the newest decoded picture, NV12
#[derive(Default)]
pub struct Frame { pub px: Vec<u8>, pub w: u32, pub h: u32, pub space: DXGI_COLOR_SPACE_TYPE, pub no: u64 }
/// the buttons, when the bar is visible: place, text, mouse on it, red
pub type Bar = Vec<(RECT, String, bool, bool)>;

struct Pic { up: ID3D11Texture2D, tex: ID3D11Texture2D, w: u32, h: u32, no: u64 }
pub struct Screen {
    d3d: ID3D11Device, ctx: ID3D11DeviceContext, d2d: ID2D1DeviceContext2, brush: ID2D1SolidColorBrush,
    small: IDWriteTextFormat, big: IDWriteTextFormat, pic: Option<Pic>, swap: Option<IDXGISwapChain1>, size: (u32, u32),
}
fn rgb(c: u32) -> D2D1_COLOR_F { D2D1_COLOR_F { r: (c >> 16 & 255) as f32 / 255.0, g: (c >> 8 & 255) as f32 / 255.0, b: (c & 255) as f32 / 255.0, a: 1.0 } }
fn rect(r: &RECT) -> D2D_RECT_F { D2D_RECT_F { left: r.left as f32, top: r.top as f32, right: r.right as f32, bottom: r.bottom as f32 } }

impl Screen {
    /// the graphics card, or Windows' own software renderer when that doesn't work
    pub unsafe fn new() -> Result<Screen> { Self::with(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| Self::with(D3D_DRIVER_TYPE_WARP)) }
    pub unsafe fn with(kind: D3D_DRIVER_TYPE) -> Result<Screen> {
        let (mut d3d, mut ctx) = (None, None);
        D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut d3d), None, Some(&mut ctx))?;
        let (Some(d3d), Some(ctx)): (Option<ID3D11Device>, Option<ID3D11DeviceContext>) = (d3d, ctx) else { return Err(Error::empty()) };
        if d3d.CheckFormatSupport(DXGI_FORMAT_NV12)? & D3D11_FORMAT_SUPPORT_SHADER_SAMPLE.0 as u32 == 0 { return Err(Error::empty()); }
        let d2d: ID2D1DeviceContext2 = D2D1CreateDevice(&d3d.cast::<IDXGIDevice>()?, None)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?.cast()?;
        d2d.SetUnitMode(D2D1_UNIT_MODE_PIXELS);
        d2d.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let font = |weight, size| -> Result<IDWriteTextFormat> {
            let f = dw.CreateTextFormat(w!("Segoe UI"), None, weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!(""))?;
            f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            Ok(f)
        };
        Ok(Screen {
            brush: d2d.CreateSolidColorBrush(&rgb(0xFFFFFF), None)?, small: font(DWRITE_FONT_WEIGHT_SEMI_BOLD, 13.0)?, big: font(DWRITE_FONT_WEIGHT_MEDIUM, 17.0)?,
            d3d, ctx, d2d, pic: None, swap: None, size: (0, 0),
        })
    }

    /// copies a new picture to the graphics card; nothing to do when it is there already
    pub unsafe fn load(&mut self, f: &Frame) -> Result<()> {
        if f.w == 0 || f.px.len() != (f.w * f.h * 3 / 2) as usize { self.pic = None; return Ok(()); }
        if !self.pic.as_ref().is_some_and(|p| (p.w, p.h) == (f.w, f.h)) {
            let make = |usage, bind: i32, cpu: i32| -> Result<ID3D11Texture2D> {
                let d = D3D11_TEXTURE2D_DESC {
                    Width: f.w, Height: f.h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: usage, BindFlags: bind as u32, CPUAccessFlags: cpu as u32, MiscFlags: 0,
                };
                let mut t = None;
                self.d3d.CreateTexture2D(&d, None, Some(&mut t))?;
                t.ok_or_else(Error::empty)
            };
            self.pic = Some(Pic { up: make(D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_WRITE.0)?, tex: make(D3D11_USAGE_DEFAULT, D3D11_BIND_SHADER_RESOURCE.0, 0)?, w: f.w, h: f.h, no: u64::MAX });
        }
        let Some(p) = self.pic.as_mut() else { return Ok(()) };
        if p.no == f.no { return Ok(()); }
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        self.ctx.Map(&p.up, 0, D3D11_MAP_WRITE, 0, Some(&mut m))?;
        // brightness rows, then half as many colour rows; the card may want longer rows
        let (w, pitch) = (f.w as usize, m.RowPitch as usize);
        for (y, row) in f.px.chunks_exact(w).enumerate() {
            std::ptr::copy_nonoverlapping(row.as_ptr(), (m.pData as *mut u8).add(y * pitch), w);
        }
        self.ctx.Unmap(&p.up, 0);
        self.ctx.CopyResource(&p.tex, &p.up);
        p.no = f.no;
        Ok(())
    }

    /// `place`: where the picture goes; `text`: shown as long as there is none
    pub unsafe fn draw(&self, target: &IDXGISurface, size: (u32, u32), space: DXGI_COLOR_SPACE_TYPE, place: RECT, text: &str, bar: &Bar) -> Result<()> {
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default()
        };
        let bmp = self.d2d.CreateBitmapFromDxgiSurface(target, Some(&props))?;
        let img = match &self.pic {
            Some(p) => Some((self.d2d.CreateImageSourceFromDxgi(&[Some(p.tex.cast()?)], space, D2D1_IMAGE_SOURCE_FROM_DXGI_OPTIONS_NONE)?, p.w as f32, p.h as f32)),
            None => None,
        };
        self.d2d.SetTarget(&bmp);
        self.d2d.BeginDraw();
        self.d2d.SetTransform(&Matrix3x2::identity());
        self.d2d.Clear(Some(&rgb(0)));
        if let Some((img, w, h)) = &img {
            let (sx, sy) = ((place.right - place.left) as f32 / w, (place.bottom - place.top) as f32 / h);
            self.d2d.SetTransform(&Matrix3x2 { M11: sx, M12: 0.0, M21: 0.0, M22: sy, M31: place.left as f32, M32: place.top as f32 });
            // 1:1 needs no filter at all
            let how = if sx == 1.0 && sy == 1.0 { D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
            self.d2d.DrawImage(img, Some(&Vector2::default()), None, how, D2D1_COMPOSITE_MODE_SOURCE_OVER);
            self.d2d.SetTransform(&Matrix3x2::identity());
        } else {
            self.text(text, &self.big, 0xA0A0A0, &D2D_RECT_F { left: 0.0, top: 0.0, right: size.0 as f32, bottom: size.1 as f32 });
        }
        if let (Some(a), Some(b)) = (bar.first(), bar.last()) {
            self.round(0x1C1C1E, &D2D_RECT_F { left: a.0.left as f32 - 8.0, top: a.0.top as f32 - 6.0, right: b.0.right as f32 + 8.0, bottom: b.0.bottom as f32 + 6.0 }, 13.0);
            for (r, label, lit, red) in bar {
                if *lit { self.round(0x343436, &rect(r), 9.0); }
                self.text(label, &self.small, if *red { 0xFF6B6B } else { 0xF0F0F0 }, &rect(r));
            }
        }
        let done = self.d2d.EndDraw(None, None);
        self.d2d.SetTarget(None);
        done
    }
    unsafe fn round(&self, color: u32, r: &D2D_RECT_F, radius: f32) {
        self.brush.SetColor(&rgb(color));
        self.d2d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: *r, radiusX: radius, radiusY: radius }, &self.brush);
    }
    unsafe fn text(&self, s: &str, f: &IDWriteTextFormat, color: u32, r: &D2D_RECT_F) {
        self.brush.SetColor(&rgb(color));
        let t: Vec<u16> = s.encode_utf16().collect();
        self.d2d.DrawText(&t, f, r, &self.brush, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
    }

    /// draws into the window
    pub unsafe fn show(&mut self, h: HWND, size: (u32, u32), space: DXGI_COLOR_SPACE_TYPE, place: RECT, text: &str, bar: &Bar) -> Result<()> {
        if self.swap.is_none() {
            let f: IDXGIFactory2 = self.d3d.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let d = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0, Height: size.1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2, Scaling: DXGI_SCALING_NONE, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..Default::default()
            };
            self.swap = Some(f.CreateSwapChainForHwnd(&self.d3d, h, &d, None, None)?);
            f.MakeWindowAssociation(h, DXGI_MWA_NO_ALT_ENTER)?; // fullscreen is our own business
            let _ = self.d3d.cast::<IDXGIDevice1>()?.SetMaximumFrameLatency(1);
            self.size = size;
        }
        let Some(swap) = &self.swap else { return Ok(()) };
        if self.size != size {
            self.ctx.ClearState();
            self.ctx.Flush();
            swap.ResizeBuffers(0, size.0, size.1, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            self.size = size;
        }
        self.draw(&swap.GetBuffer::<IDXGISurface>(0)?, size, space, place, text, bar)?;
        swap.Present(1, DXGI_PRESENT(0)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    /// draws a picture off-screen and reads it back (BGRA)
    unsafe fn shot(s: &mut Screen, f: &Frame, size: (u32, u32), place: RECT, bar: &Bar) -> Vec<u8> {
        let make = |usage, bind: i32, cpu: i32| {
            let d = D3D11_TEXTURE2D_DESC {
                Width: size.0, Height: size.1, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: usage, BindFlags: bind as u32, CPUAccessFlags: cpu as u32, MiscFlags: 0,
            };
            let mut t = None;
            s.d3d.CreateTexture2D(&d, None, Some(&mut t)).unwrap();
            t.unwrap()
        };
        let (t, back) = (make(D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0, 0), make(D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0));
        s.load(f).unwrap();
        s.draw(&t.cast().unwrap(), size, f.space, place, "Connecting …", bar).unwrap();
        s.ctx.CopyResource(&back, &t);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        s.ctx.Map(&back, 0, D3D11_MAP_READ, 0, Some(&mut m)).unwrap();
        let mut out = vec![];
        for y in 0..size.1 as usize { out.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), size.0 as usize * 4)); }
        s.ctx.Unmap(&back, 0);
        out
    }
    fn flat(w: u32, h: u32, yuv: [u8; 3], space: DXGI_COLOR_SPACE_TYPE, no: u64) -> Frame {
        let mut px = vec![yuv[0]; (w * h) as usize];
        for _ in 0..w * h / 4 { px.extend_from_slice(&yuv[1..]); }
        Frame { px, w, h, space, no }
    }
    #[test]
    fn colours_and_new_pictures() {
        let (tv, pc) = (DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709, DXGI_COLOR_SPACE_YCBCR_FULL_G22_LEFT_P709);
        for kind in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
            unsafe {
                let Ok(mut s) = Screen::with(kind) else { eprintln!("no {kind:?}"); continue };
                let all = RECT { left: 0, top: 0, right: 64, bottom: 64 };
                // (yuv, space, expected b g r): white, black, mid grey, red in BT.709, full range white and grey
                let cases = [([235, 128, 128], tv, [255, 255, 255]), ([16, 128, 128], tv, [0, 0, 0]), ([126, 128, 128], tv, [128, 128, 128]),
                    ([63, 102, 240], tv, [0, 0, 255]), ([255, 128, 128], pc, [255, 255, 255]), ([100, 128, 128], pc, [100, 100, 100])];
                for (i, (yuv, space, want)) in cases.into_iter().enumerate() {
                    let px = shot(&mut s, &flat(128, 128, yuv, space, i as u64), (64, 64), all, &vec![]);
                    let at = (32 * 64 + 32) * 4;
                    for k in 0..3 { assert!((px[at + k] as i32 - want[k]).abs() <= 3, "{kind:?} {yuv:?}: {:?} instead of {want:?}", &px[at..at + 3]); }
                }
            }
        }
    }
    /// PCD_TEST_NV12=<file, 2880x2160> PCD_TEST_OUT=<folder>: pictures to look at, and the speed
    #[test]
    fn real_picture() {
        let Ok(px) = std::fs::read(std::env::var("PCD_TEST_NV12").unwrap_or_default()) else { return };
        let out = std::env::var("PCD_TEST_OUT").unwrap();
        unsafe {
            let mut s = Screen::new().unwrap();
            let mut f = Frame { px, w: 2880, h: 2160, space: DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709, no: 1 };
            let place = RECT { left: 240, top: 0, right: 1680, bottom: 1080 };
            let b = |i: i32, t: &str, lit, red| (RECT { left: 762 + i * 132, top: 1018, right: 762 + (i + 1) * 132, bottom: 1058 }, t.to_string(), lit, red);
            let bar = vec![b(0, "Vollbild", true, false), b(1, "✓ Im Vordergrund", false, false), b(2, "Trennen", false, true)];
            std::fs::write(format!("{out}/shot.bgra"), shot(&mut s, &f, (1920, 1080), place, &bar)).unwrap();
            let mut s2 = Screen::new().unwrap();
            std::fs::write(format!("{out}/wait.bgra"), shot(&mut s2, &Frame::default(), (1920, 1080), place, &vec![])).unwrap();
            let t = Instant::now();
            for i in 0..120 { f.no = 2 + i; shot(&mut s, &f, (1920, 1080), place, &bar); }
            eprintln!("{:.1} pictures per second", 120.0 / t.elapsed().as_secs_f64());
        }
    }
}
