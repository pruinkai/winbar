//! Full-monitor blur and dim backdrop behind the Scratchpad overlay, rendered with
//! `Windows.UI.Composition` so live host-backdrop blur and opacity work reliably on Windows 11.
use smooth_compose::Gfx;
use smooth_core::config::{ScratchpadBlur, TileCorners, WindowBlur};
use smooth_core::Rect;
use smooth_platform::Post;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use windows::core::*;
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::HBRUSH;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

thread_local! {
    static BACKDROP_CLICK: RefCell<Option<Post<()>>> = const { RefCell::new(None) };
}

struct Inner {
    hwnd: HWND,
    // `Drop for Backdrop` drops `Inner` (and this `DesktopWindowTarget`) before calling `DestroyWindow(hwnd)`.
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    blur_visual: SpriteVisual,
    tint_brush: CompositionColorBrush,
    soft_brush: Option<CompositionBrush>,
    acrylic_brush: Option<CompositionBrush>,
    shown_monitor: Option<isize>,
}

pub struct Backdrop {
    gfx: Rc<Gfx>,
    inner: Option<Inner>,
}

impl Backdrop {
    pub fn new(gfx: &Rc<Gfx>, on_click: Post<()>) -> Self {
        BACKDROP_CLICK.set(Some(on_click));
        Self { gfx: gfx.clone(), inner: None }
    }

    pub fn hwnd(&self) -> isize {
        self.inner.as_ref().map_or(0, |i| i.hwnd.0 as isize)
    }

    fn ensure(&mut self) -> Option<&mut Inner> {
        if self.inner.as_ref().is_some_and(|i| smooth_platform::wins::exists(i.hwnd.0 as isize)) {
            return self.inner.as_mut();
        }
        self.inner = None;

        unsafe extern "system" fn wndproc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            match msg {
                WM_ERASEBKGND => LRESULT(1),
                WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
                WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
                    BACKDROP_CLICK.with_borrow(|cb| {
                        if let Some(f) = cb {
                            f(());
                        }
                    });
                    LRESULT(0)
                }
                _ => unsafe { DefWindowProcW(h, msg, w, l) },
            }
        }

        let h = unsafe {
            let hinst = GetModuleHandleW(None).ok()?;
            let cls = w!("SmoothScratchpadBackdrop");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: hinst.into(),
                lpszClassName: cls,
                hbrBackground: HBRUSH::default(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                cls,
                w!(""),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .ok()?
        };

        unsafe {
            let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
            let on = BOOL(1);
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
            let _ = DwmSetWindowAttribute(h, DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
            let _ = smooth_platform::util::see_behind(h.0 as isize);
        }

        let made = (|| -> Option<Inner> {
            let c = &self.gfx.compositor;
            let target = unsafe { c.cast::<ICompositorDesktopInterop>().ok()?.CreateDesktopWindowTarget(h, false).ok()? };
            let root = c.CreateContainerVisual().ok()?;
            root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 }).ok()?;
            target.SetRoot(&root).ok()?;

            let blur_visual = c.CreateSpriteVisual().ok()?;
            blur_visual.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 }).ok()?;
            blur_visual.SetIsVisible(false).ok()?;

            let tint_visual = c.CreateSpriteVisual().ok()?;
            tint_visual.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 }).ok()?;
            let tint_brush = c.CreateColorBrushWithColor(windows::UI::Color { A: 0, R: 0, G: 0, B: 0 }).ok()?;
            tint_visual.SetBrush(&tint_brush).ok()?;

            let kids = root.Children().ok()?;
            kids.InsertAtTop(&blur_visual).ok()?;
            kids.InsertAtTop(&tint_visual).ok()?;

            let soft_brush: Option<CompositionBrush> = c.CreateHostBackdropBrush().ok().and_then(|b| b.cast().ok());
            let acrylic_brush: Option<CompositionBrush> = c
                .CreateHostBackdropBrush()
                .ok()
                .and_then(|behind| {
                    let src = CompositionEffectSourceParameter::Create(h!("behind")).ok()?;
                    let fx = smooth_compose::effect::Effect::saturation(src.cast::<IGraphicsEffectSource>().ok()?, 1.35);
                    let brush = c.CreateEffectFactory(&fx).ok()?.CreateBrush().ok()?;
                    brush.SetSourceParameter(h!("behind"), &behind).ok()?;
                    brush.cast().ok()
                })
                .or_else(|| soft_brush.clone());

            Some(Inner { hwnd: h, _target: target, root, blur_visual, tint_brush, soft_brush, acrylic_brush, shown_monitor: None })
        })();

        let Some(inner) = made else {
            unsafe {
                let _ = DestroyWindow(h);
            }
            return None;
        };

        self.inner = Some(inner);
        self.inner.as_mut()
    }

    fn apply_visual(i: &Inner, blur: ScratchpadBlur, opacity: u8, progress: f32) {
        let alpha = ((opacity.min(90) as f32 / 100.0) * 255.0).round() as u8;
        let _ = i.tint_brush.SetColor(windows::UI::Color { A: alpha, R: 0, G: 0, B: 0 });
        match blur {
            ScratchpadBlur::Off => {
                let _ = i.blur_visual.SetIsVisible(false);
            }
            ScratchpadBlur::Soft => {
                if let Some(b) = &i.soft_brush {
                    let _ = i.blur_visual.SetBrush(b);
                    let _ = i.blur_visual.SetOpacity(0.55);
                    let _ = i.blur_visual.SetIsVisible(true);
                } else {
                    let _ = i.blur_visual.SetIsVisible(false);
                }
            }
            ScratchpadBlur::Acrylic => {
                if let Some(b) = &i.acrylic_brush {
                    let _ = i.blur_visual.SetBrush(b);
                    let _ = i.blur_visual.SetOpacity(1.0);
                    let _ = i.blur_visual.SetIsVisible(true);
                } else {
                    let _ = i.blur_visual.SetIsVisible(false);
                }
            }
        }
        let _ = i.root.SetOpacity(progress.clamp(0.0, 1.0));
    }

    /// Shows or updates the backdrop. Returns `true` only when the window was newly shown or moved
    /// to another monitor, so callers can adjust Z-order without fighting Settings while dragging sliders.
    pub fn show(&mut self, monitor: isize, blur: ScratchpadBlur, opacity: u8, progress: f32) -> bool {
        let Some(m) = smooth_platform::util::monitors().into_iter().find(|m| m.id == monitor) else { return false };
        let Some(i) = self.ensure() else { return false };
        Self::apply_visual(i, blur, opacity, progress);
        let newly_shown = i.shown_monitor != Some(monitor);
        if newly_shown {
            unsafe {
                let _ = SetWindowPos(i.hwnd, Some(HWND_TOPMOST), m.x, m.y, m.w, m.h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
            i.shown_monitor = Some(monitor);
        }
        newly_shown
    }

    pub fn set_progress(&self, progress: f32) {
        if let Some(i) = &self.inner {
            let _ = i.root.SetOpacity(progress.clamp(0.0, 1.0));
        }
    }

    pub fn hide(&mut self) {
        if let Some(i) = &mut self.inner {
            i.shown_monitor = None;
            if smooth_platform::wins::exists(i.hwnd.0 as isize) {
                unsafe {
                    let _ = ShowWindow(i.hwnd, SW_HIDE);
                }
            }
        }
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        if let Some(i) = self.inner.take() {
            let h = i.hwnd;
            // Drop the DesktopWindowTarget before destroying its HWND.
            drop(i);
            if smooth_platform::wins::exists(h.0 as isize) {
                unsafe {
                    let _ = DestroyWindow(h);
                }
            }
        }
    }
}

struct BlurPane {
    hwnd: HWND,
    // Dropped before `DestroyWindow(hwnd)` in `Drop for BlurPane`.
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    blur_visual: SpriteVisual,
    last_rect: Option<(i32, i32, i32, i32)>,
    last_blur: WindowBlur,
    last_corners: TileCorners,
    has_corners: bool,
}

impl Drop for BlurPane {
    fn drop(&mut self) {
        // Composition target must be disconnected/dropped before destroying its HWND.
        if smooth_platform::wins::exists(self.hwnd.0 as isize) {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }
}

/// Manages lightweight click-through `Windows.UI.Composition` blur panes positioned
/// immediately behind translucent windows so frosted blur works on opaque Win32/Electron apps.
pub struct WindowBlurs {
    gfx: Rc<Gfx>,
    host_brush: Option<CompositionBrush>,
    mica_brush: Option<CompositionBrush>,
    acrylic_brush: Option<CompositionBrush>,
    brushes_ready: bool,
    panes: HashMap<isize, BlurPane>,
}

impl WindowBlurs {
    pub fn new(gfx: &Rc<Gfx>) -> Self {
        Self {
            gfx: gfx.clone(),
            host_brush: None,
            mica_brush: None,
            acrylic_brush: None,
            brushes_ready: false,
            panes: HashMap::new(),
        }
    }

    fn ensure_brushes(&mut self) {
        if self.brushes_ready {
            return;
        }
        self.brushes_ready = true;
        let c = &self.gfx.compositor;
        self.host_brush = c
            .CreateHostBackdropBrush()
            .ok()
            .and_then(|behind| {
                let src = CompositionEffectSourceParameter::Create(h!("behind")).ok()?;
                let fx = smooth_compose::effect::Effect::saturation(src.cast::<IGraphicsEffectSource>().ok()?, 1.35);
                let brush = c.CreateEffectFactory(&fx).ok()?.CreateBrush().ok()?;
                brush.SetSourceParameter(h!("behind"), &behind).ok()?;
                brush.cast().ok()
            })
            .or_else(|| c.CreateHostBackdropBrush().ok().and_then(|b| b.cast().ok()));

        let make_blur = |sigma: f32| -> Option<CompositionBrush> {
            let below = c.CreateBackdropBrush().ok()?;
            let src = CompositionEffectSourceParameter::Create(h!("below")).ok()?;
            let fx = smooth_compose::effect::Effect::blur(src.cast::<IGraphicsEffectSource>().ok()?, sigma);
            let brush = c.CreateEffectFactory(&fx).ok()?.CreateBrush().ok()?;
            brush.SetSourceParameter(h!("below"), &below).ok()?;
            brush.cast().ok()
        };
        self.mica_brush = make_blur(10.0);
        self.acrylic_brush = make_blur(24.0);
    }

    fn destroy_pane(pane: BlurPane) {
        let h = pane.hwnd;
        drop(pane);
        if smooth_platform::wins::exists(h.0 as isize) {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }

    fn create_pane(&self, corners: TileCorners) -> Option<BlurPane> {
        unsafe extern "system" fn wndproc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            match msg {
                WM_ERASEBKGND => LRESULT(1),
                WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
                _ => unsafe { DefWindowProcW(h, msg, w, l) },
            }
        }

        let h = unsafe {
            let hinst = GetModuleHandleW(None).ok()?;
            let cls = w!("SmoothWindowBlur");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: hinst.into(),
                lpszClassName: cls,
                hbrBackground: HBRUSH::default(),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                cls,
                w!(""),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .ok()?
        };

        unsafe {
            let _ = SetPropW(h, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
            let on = BOOL(1);
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
            let _ = DwmSetWindowAttribute(h, DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
            let _ = smooth_platform::util::see_behind(h.0 as isize);
        }

        let made = (|| -> Option<BlurPane> {
            let c = &self.gfx.compositor;
            let target = unsafe { c.cast::<ICompositorDesktopInterop>().ok()?.CreateDesktopWindowTarget(h, false).ok()? };
            let root = c.CreateContainerVisual().ok()?;
            root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 }).ok()?;
            target.SetRoot(&root).ok()?;

            let host_visual = c.CreateSpriteVisual().ok()?;
            host_visual.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 }).ok()?;
            if let Some(hb) = &self.host_brush {
                let _ = host_visual.SetBrush(hb);
            } else {
                host_visual.SetIsVisible(false).ok()?;
            }

            let blur_visual = c.CreateSpriteVisual().ok()?;
            blur_visual.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 }).ok()?;
            blur_visual.SetIsVisible(false).ok()?;

            let kids = root.Children().ok()?;
            kids.InsertAtTop(&host_visual).ok()?;
            kids.InsertAtTop(&blur_visual).ok()?;

            Some(BlurPane {
                hwnd: h,
                _target: target,
                root,
                blur_visual,
                last_rect: None,
                last_blur: WindowBlur::Off,
                last_corners: corners,
                has_corners: false,
            })
        })();

        if made.is_none() {
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
        made
    }

    fn apply_corners(pane: &mut BlurPane, corners: TileCorners) {
        if pane.has_corners && pane.last_corners == corners {
            return;
        }
        let pref = match corners {
            TileCorners::Square => DWMWCP_DONOTROUND,
            TileCorners::Small => DWMWCP_ROUNDSMALL,
            TileCorners::Default | TileCorners::Round => DWMWCP_ROUND,
        };
        unsafe {
            let _ = DwmSetWindowAttribute(
                pane.hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const DWM_WINDOW_CORNER_PREFERENCE as _,
                size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );
        }
        pane.last_corners = corners;
        pane.has_corners = true;
    }

    fn apply_brush(pane: &mut BlurPane, blur: WindowBlur, mica: Option<&CompositionBrush>, acrylic: Option<&CompositionBrush>) {
        if pane.last_blur == blur {
            return;
        }
        let chosen = match blur {
            WindowBlur::Off => None,
            WindowBlur::Mica => mica,
            WindowBlur::Acrylic => acrylic,
        };
        match chosen {
            Some(b) => {
                let _ = pane.blur_visual.SetBrush(b);
                let _ = pane.blur_visual.SetIsVisible(true);
            }
            None => {
                let _ = pane.blur_visual.SetIsVisible(false);
            }
        }
        pane.last_blur = blur;
    }

    fn position_behind(pane: &mut BlurPane, target: isize, r: Rect) {
        let x = r.x.round() as i32;
        let y = r.y.round() as i32;
        let w = r.w.round().max(1.0) as i32;
        let h = r.h.round().max(1.0) as i32;
        let next = (x, y, w, h);
        unsafe {
            let _ = SetWindowPos(pane.hwnd, Some(HWND(target as _)), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        pane.last_rect = Some(next);
    }

    pub fn sync(&mut self, desired: &[(isize, Rect, WindowBlur, f32)], corners: TileCorners) {
        if desired.is_empty() {
            self.clear();
            return;
        }
        self.ensure_brushes();
        let wanted: HashSet<isize> = desired.iter().map(|(h, _, _, _)| *h).collect();
        let stale: Vec<isize> = self
            .panes
            .keys()
            .copied()
            .filter(|h| !wanted.contains(h) || !smooth_platform::wins::exists(*h))
            .collect();
        for h in stale {
            if let Some(p) = self.panes.remove(&h) {
                Self::destroy_pane(p);
            }
        }
        for &(target, r, blur, alpha) in desired {
            if !smooth_platform::wins::exists(target) {
                continue;
            }
            if !self.panes.contains_key(&target) {
                if let Some(p) = self.create_pane(corners) {
                    self.panes.insert(target, p);
                } else {
                    continue;
                }
            }
            let mica = self.mica_brush.as_ref();
            let acrylic = self.acrylic_brush.as_ref();
            if let Some(pane) = self.panes.get_mut(&target) {
                if !smooth_platform::wins::exists(pane.hwnd.0 as isize) {
                    if let Some(p) = self.panes.remove(&target) {
                        Self::destroy_pane(p);
                    }
                    continue;
                }
                Self::apply_corners(pane, corners);
                Self::apply_brush(pane, blur, mica, acrylic);
                Self::position_behind(pane, target, r);
                let _ = pane.root.SetOpacity(alpha.clamp(0.0, 1.0));
            }
        }
    }

    pub fn set_opacity(&mut self, target: isize, opacity: f32) {
        if opacity <= 0.001 {
            if let Some(p) = self.panes.remove(&target) {
                Self::destroy_pane(p);
            }
            return;
        }
        if let Some(pane) = self.panes.get(&target) {
            if smooth_platform::wins::exists(pane.hwnd.0 as isize) {
                let _ = pane.root.SetOpacity(opacity.clamp(0.0, 1.0));
            }
        }
    }

    pub fn update_rects(&mut self, moves: &[(isize, Rect)]) {
        for &(target, r) in moves {
            if let Some(pane) = self.panes.get_mut(&target) {
                if smooth_platform::wins::exists(pane.hwnd.0 as isize) && smooth_platform::wins::exists(target) {
                    Self::position_behind(pane, target, r);
                }
            }
        }
    }

    pub fn refresh_positions(&mut self) {
        let stale: Vec<isize> = self
            .panes
            .keys()
            .copied()
            .filter(|h| !smooth_platform::wins::exists(*h))
            .collect();
        for h in stale {
            if let Some(p) = self.panes.remove(&h) {
                Self::destroy_pane(p);
            }
        }
        for (&target, pane) in &mut self.panes {
            if let Some(r) = smooth_platform::wins::visible_rect(target) {
                if smooth_platform::wins::exists(pane.hwnd.0 as isize) {
                    Self::position_behind(pane, target, r);
                }
            }
        }
    }

    pub fn clear(&mut self) {
        for (_, pane) in self.panes.drain() {
            Self::destroy_pane(pane);
        }
    }
}

impl Drop for WindowBlurs {
    fn drop(&mut self) {
        self.clear();
    }
}
