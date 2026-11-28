use windows::{
    core::w,
    Win32::{
        Foundation::{COLORREF, POINT, RECT},
        Graphics::Gdi::*,
        UI::{
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON},
            WindowsAndMessaging::*,
        },
    },
};

// Keep the sampling surface fixed while the preview moves over it.
pub fn pick() -> Result<Option<String>, String> {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let screen = GetDC(None);
        let image = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let previous = SelectObject(image, bitmap.into());
        let captured = BitBlt(
            image,
            0,
            0,
            width,
            height,
            Some(screen),
            x,
            y,
            SRCCOPY | CAPTUREBLT,
        );
        ReleaseDC(None, screen);
        let result = (|| {
            captured.map_err(|e| e.to_string())?;
            let window = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                w!("STATIC"),
                None,
                WS_POPUP | WS_VISIBLE | WINDOW_STYLE(0x100), // SS_NOTIFY enables hit testing on the static control.
                x,
                y,
                width,
                height,
                None,
                None,
                None,
                None,
            )
            .map_err(|e| e.to_string())?;
            let dc = GetDC(Some(window));
            let result = (|| {
                BitBlt(dc, 0, 0, width, height, Some(image), 0, 0, SRCCOPY)
                    .map_err(|e| e.to_string())?;
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
                let mut old = None;
                let mut selected = None;
                while std::time::Instant::now() < deadline {
                    // Discard mouse activation messages. The overlay consumes both halves of the click.
                    let mut msg = MSG::default();
                    while PeekMessageW(&mut msg, Some(window), WM_MOUSEFIRST, WM_MOUSELAST, PM_REMOVE).as_bool() {}
                    let mut point = POINT::default();
                    GetCursorPos(&mut point).map_err(|e| e.to_string())?;
                    let (px, py) = (point.x - x, point.y - y);
                    let color = GetPixel(image, px, py).0;
                    let pressed = GetAsyncKeyState(VK_LBUTTON.0.into()) < 0;
                    if selected.is_some() {
                        if !pressed {
                            return Ok(selected);
                        }
                    } else if GetAsyncKeyState(VK_ESCAPE.0.into()) < 0 {
                        return Ok(None);
                    } else if pressed && color != u32::MAX {
                        selected = Some(format!(
                            "#{:02x}{:02x}{:02x}",
                            color & 255,
                            (color >> 8) & 255,
                            (color >> 16) & 255
                        ));
                    }
                    if let Some((left, top)) = old {
                        BitBlt(dc, left, top, 26, 26, Some(image), left, top, SRCCOPY)
                            .map_err(|e| e.to_string())?;
                    }
                    let left = if px + 44 < width {
                        px + 16
                    } else {
                        (px - 42).max(0)
                    };
                    let top = if py + 44 < height {
                        py + 16
                    } else {
                        (py - 42).max(0)
                    };
                    for (inset, shade) in [(0, 0), (1, 0xffffff), (2, color)] {
                        let brush = CreateSolidBrush(COLORREF(shade));
                        FillRect(
                            dc,
                            &RECT {
                                left: left + inset,
                                top: top + inset,
                                right: left + 26 - inset,
                                bottom: top + 26 - inset,
                            },
                            brush,
                        );
                        let _ = DeleteObject(brush.into());
                    }
                    old = Some((left, top));
                    std::thread::sleep(std::time::Duration::from_millis(8));
                }
                Ok(None)
            })();
            ReleaseDC(Some(window), dc);
            let _ = DestroyWindow(window);
            result
        })();
        SelectObject(image, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(image);
        result
    }
}
