#[cfg(target_os = "linux")]
pub fn set(win: &tauri::WebviewWindow, x0: i32, y0: i32, x1: i32, y1: i32) {
    use gtk::prelude::WidgetExt;
    let w = win.clone();
    let _ = win.run_on_main_thread(move || {
        if let Ok(g) = w.gtk_window() {
            g.input_shape_combine_region(Some(&gtk::cairo::Region::create_rectangle(&gtk::cairo::RectangleInt::new(x0, y0, x1 - x0, y1 - y0))));
        }
    });
}

#[cfg(not(target_os = "linux"))]
pub use polled::set;

#[cfg(not(target_os = "linux"))]
mod polled {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use std::sync::{Mutex, Once};
    use std::{thread, time::Duration};
    use tauri::WebviewWindow;

    static PANEL: Mutex<Option<(f64, f64, f64, f64)>> = Mutex::new(None);
    const RESIZE_MARGIN: f64 = 12.0;

    pub fn set(win: &WebviewWindow, x0: i32, y0: i32, x1: i32, y1: i32) {
        static WATCH: Once = Once::new();
        *PANEL.lock().unwrap() = Some((x0.into(), y0.into(), x1.into(), y1.into()));
        WATCH.call_once(|| watch(win.clone()));
    }

    fn pointer_outside(w: &WebviewWindow) -> Option<bool> {
        let (x0, y0, x1, y1) = (*PANEL.lock().unwrap())?;
        let primary_scale = w.primary_monitor().ok()??.scale_factor();
        let pointer = w.cursor_position().ok()?.to_logical::<f64>(primary_scale);
        let origin = w.inner_position().ok()?.to_logical::<f64>(w.scale_factor().ok()?);
        let (x, y) = (pointer.x - origin.x, pointer.y - origin.y);
        Some(x < x0 - RESIZE_MARGIN || x > x1 + RESIZE_MARGIN || y < y0 - RESIZE_MARGIN || y > y1 + RESIZE_MARGIN)
    }

    fn watch(win: WebviewWindow) {
        static CLICK_THROUGH: AtomicBool = AtomicBool::new(false);
        thread::spawn(move || loop {
            if !win.is_visible().unwrap_or(false) {
                thread::sleep(Duration::from_millis(500));
                continue;
            }
            thread::sleep(Duration::from_millis(50));
            let w = win.clone();
            let _ = win.run_on_main_thread(move || {
                let outside = pointer_outside(&w).unwrap_or(false);
                if outside != CLICK_THROUGH.load(Relaxed) && w.set_ignore_cursor_events(outside).is_ok() {
                    CLICK_THROUGH.store(outside, Relaxed);
                }
            });
        });
    }
}
