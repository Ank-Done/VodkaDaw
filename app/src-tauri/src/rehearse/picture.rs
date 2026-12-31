//! A picture of our own window, taken from the window itself (not from the screen, so nothing else of the
//! person's desktop is in it, and it works while the window lies behind others). Written as a plain BMP.
use std::path::Path;

#[cfg(windows)]
pub fn take(hwnd: isize, file: &Path) -> Result<(u32, u32), String> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SelectObject};
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;
    /// Also what the browser part draws with the graphics card.
    const PW_RENDERFULLCONTENT: u32 = 2;
    const PW_CLIENTONLY: u32 = 1;
    // SAFETY: plain GDI calls on a window of this process; every handle that is made here is released here.
    unsafe {
        let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetClientRect(hwnd, &mut rect) == 0 || rect.right <= 0 || rect.bottom <= 0 {
            return Err("the window has no size".into());
        }
        let (w, h) = (rect.right, rect.bottom);
        let screen = GetDC(hwnd);
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let before = SelectObject(memory, bitmap);
        let printed = PrintWindow(hwnd, memory, PW_CLIENTONLY | PW_RENDERFULLCONTENT);
        SelectObject(memory, before);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB as u32, biSizeImage: 0, biXPelsPerMeter: 0, biYPelsPerMeter: 0, biClrUsed: 0, biClrImportant: 0 };
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(memory, bitmap, 0, h as u32, pixels.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(hwnd, screen);
        if printed == 0 || lines == 0 {
            return Err("the system gave no picture of the window".into());
        }
        // A BMP is this header and the lines from the bottom up, exactly as GDI gave them.
        let mut out = Vec::with_capacity(pixels.len() + 54);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&(54 + pixels.len() as u32).to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&w.to_le_bytes());
        out.extend_from_slice(&h.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&[0; 24]);
        out.extend_from_slice(&pixels);
        std::fs::write(file, out).map_err(|e| e.to_string())?;
        Ok((w as u32, h as u32))
    }
}

#[cfg(not(windows))]
pub fn take(_hwnd: isize, _file: &Path) -> Result<(u32, u32), String> {
    Err("pictures of the window are only made on Windows".into())
}
