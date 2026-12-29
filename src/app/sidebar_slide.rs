//! The sidebar in the window: shown and hidden by hand (sliding, `sidebar_slide`), its width and the
//! handle that drags it, a phone's drawer, and the header over it.
use crate::app::Workspace;
use crate::theme::{self, Theme};
use crate::ui::{TipExt, TitleBarExt};
use crate::sidebar::{LIST_LIFT, SB_X, TOUCH_BUTTON_X, toggle_glyph};
#[cfg(target_family = "wasm")]
use crate::{shell::View, sidebar::SNAP_FOOT};
use gpui::{prelude::FluentBuilder, *};
use web_time::Instant;
use crate::sidebar_slide::{Slide, reduce_motion};

/// The fixed rail of spaces (top-level folders) at the window's left in the main window (docs/research/spaces-and-tabs.md).
pub(crate) const SPACE_RAIL_W: f32 = 56.;

impl Workspace {
    /// The space rail: shown in the main window's library view when two or more top-level folders are open.
    pub(crate) fn space_rail_on(&self) -> bool {
        !cfg!(mobile) && !cfg!(target_family = "wasm") && self.frame == crate::quick_note::Frame::Main && !self.focus_mode.on() && self.notes.width <= 0.
            && !matches!(self.view, crate::shell::View::Settings | crate::shell::View::Trash) && self.store.shown_tops().len() >= 2
    }

    /// Width of the fixed space rail, 0 when it is not shown.
    pub(crate) fn space_rail_w(&self) -> f32 { if self.space_rail_on() { SPACE_RAIL_W } else { 0. } }

    /// The directory panel is floating / auto-hidden: not in the layout; shown over the page while the pointer is on the rail or the panel.
    pub(crate) fn space_rail_auto(&self) -> bool { self.space_rail_on() && crate::prefs::prefs().sidebar_auto_hide }

    /// The directory panel takes room in the layout (pinned open).
    pub(crate) fn dir_pinned(&self) -> bool { self.sidebar_open && !self.space_rail_auto() }

    /// The directory panel can be used right now: pinned open, or the rail's auto-hidden panel while it is shown.
    pub(crate) fn dir_shown(&self) -> bool { self.dir_pinned() || (self.space_rail_auto() && self.auto_dir_open) }

    /// The space the rail and the directory show: the top-level folder of the page in front, else the active one, else the first.
    pub(crate) fn space_active(&self) -> Option<String> {
        let tops = self.store.shown_tops();
        let page = match self.view { crate::shell::View::Doc => self.current.as_deref(), crate::shell::View::Folder => self.folder_current.as_deref(), _ => None }
            .and_then(|id| self.store.top_of(id));
        page.or_else(|| self.store.active_top()).filter(|k| tops.iter().any(|t| t.0 == *k)).or_else(|| tops.first().map(|t| t.0.clone()))
    }

    /// How far the main pane's header keeps clear of the traffic lights: with the rail they stand over the rail, so only what sticks out past it.
    pub(crate) fn traffic_inset(&self) -> f32 {
        if self.space_rail_on() { (theme::traffic_lights_w() - SPACE_RAIL_W).max(12.) } else { theme::traffic_lights_w() }
    }

    /// The sidebar is about to be shown or hidden by hand (`set_sidebar`).
    pub(crate) fn begin_slide(&mut self, open: bool) {
        if self.space_rail_on() { self.slide = None; return }
        if open == self.sidebar_open { return }
        let now = Instant::now();
        let from = self.slide.and_then(|s| s.out(now - s.since)).unwrap_or(if open { 0. } else { 1. });
        self.slide = (crate::prefs::motion_high() && !cfg!(mobile) && !reduce_motion()).then_some(Slide { open, from, since: now });
    }

    /// Each frame: how much of the sidebar shows while it slides; None at rest, in a phone-sized window (its drawer
    /// slides by itself) and when something else has shown or hidden it meanwhile.
    pub(crate) fn slide_out(&mut self, window: &mut Window) -> Option<f32> {
        let s = self.slide.filter(|s| s.open == self.sidebar_open && !self.drawer(window) && !self.space_rail_on());
        let out = s.and_then(|s| s.out(s.since.elapsed()));
        if out.is_some() { window.request_animation_frame(); } else { self.slide = None; }
        out
    }

    /// The sidebar shown or hidden by hand: new main windows open as it was left (#510). A window
    /// too narrow for it, 专注模式 and a rename revealing a row change it for the moment only.
    pub(crate) fn set_sidebar(&mut self, open: bool, cx: &mut Context<Self>) {
        // The rail's 自动隐藏 directory is not part of the layout: opening it shows the overlay, closing it hides the overlay.
        if self.space_rail_auto() {
            if self.auto_dir_open != open { self.auto_dir_open = open; cx.notify(); }
            return;
        }
        self.begin_slide(open);
        self.sidebar_open = open;
        if crate::prefs::prefs().sidebar_closed == open { self.set_pref(|p| p.sidebar_closed = !open, cx) } else { cx.notify() }
    }

    /// Sidebar width for the current window: the dragged width, kept between
    /// 268 and min(800, window − 540).
    /// The web client keeps a picture of the sidebar for the next visit's first moment (web/boot.js
    /// `quietSnap`): what it shows, hashed, and whether it is at rest now (nothing open or moving,
    /// the pointer elsewhere), so a picture is only taken of the sidebar as the next visit opens it.
    #[cfg(target_family = "wasm")]
    pub(crate) fn note_snap(&self, window: &Window, cx: &App) {
        use std::hash::{Hash, Hasher};
        let w = self.sidebar_w(window);
        let mut h = std::hash::DefaultHasher::new();
        let mut open: Vec<&String> = self.sidebar.read(cx).expanded.iter().chain(self.sidebar.read(cx).folded_tops.iter()).collect();
        open.sort();
        (self.list_key(), open, &self.current, &self.folder_current, self.view == View::Doc, self.sidebar.read(cx).folded, self.sidebar_open, w.to_bits(), theme::dark(), theme::ui_font().to_bits()).hash(&mut h);
        format!("{:?}", crate::cloud::Cloud::status(cx).account).hash(&mut h);
        let size = window.viewport_size();
        let mouse = window.mouse_position();
        let away = !self.sidebar_open || f32::from(mouse.x) > w + 16. || mouse.y < px(0.) || mouse.y > size.height;
        let rest = away && matches!(self.view, View::Doc | View::Folder | View::Default) && self.row_menu.is_none() && self.account_menu.is_none()
            && self.create.read(cx).open.is_none() && self.rename.is_none() && !self.batch.read(cx).on() && self.sidebar.read(cx).drag.active.is_none()
            && self.sidebar.read(cx).drag.pins.active.is_none() && !crate::loading::phase(cx).moving();
        crate::web_boot::note_snap(h.finish(), rest, if self.sidebar_open { w } else { 0. }, SNAP_FOOT);
    }

    pub(crate) fn sidebar_w(&self, window: &Window) -> f32 {
        let vw = f32::from(window.viewport_size().width);
        // A phone's drawer, as Material's and iOS's: 56 of the page left showing beside it, 320 at most.
        if self.drawer(window) { return (vw - 56.).min(320.) }
        let max = theme::SIDEBAR_MAX.min(vw - theme::SIDEBAR_MIN_CONTENT).max(theme::SIDEBAR_MIN);
        self.sidebar_width.clamp(theme::SIDEBAR_MIN, max)
    }

    /// A phone (`theme::compact`): the sidebar is a drawer over the note
    /// instead of a column beside it.
    pub(crate) fn drawer(&self, window: &Window) -> bool { theme::compact(f32::from(window.viewport_size().width)) }

    /// What the sidebar takes from the pane's width: nothing when closed or a drawer.
    pub(crate) fn sidebar_room(&self, window: &Window) -> f32 {
        self.notes.width + if self.space_rail_on() && !self.drawer(window) { SPACE_RAIL_W } else { 0. } + if self.dir_pinned() && !self.drawer(window) { self.sidebar_w(window) } else { 0. }
    }

    /// The drawer: the sidebar over the note, a scrim behind it that closes it when tapped.
    /// It follows a finger and slides (`phone::drawer_pan`): `drawer_out` of it showing, the scrim as dark as that.
    pub(crate) fn render_drawer(&self, sidebar: AnyElement, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let w = self.sidebar_w(window);
        let out = self.drawer_out(w);
        div().absolute().inset_0()
            .child(div().id("drawer-scrim").absolute().inset_0().bg(crate::design::color::overlay()).opacity(if w > 0. { out / w } else { 1. }).occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(|w, _, window, cx| { cx.stop_propagation(); w.slide_drawer(false, window, cx); })))
            .child(div().id("drawer").absolute().top_0().left(px(out - w)).h_full().w(px(w)).flex()
                .bg(Theme::window()).shadow(crate::design::shadow::dialog()).occlude()
                // The window's own press tracking sits behind the scrim: a row's tap opens it here.
                .on_mouse_move(cx.listener(|w, ev: &MouseMoveEvent, window, cx| w.track_sidebar_press(ev, window, cx)))
                .on_mouse_up(MouseButton::Left, cx.listener(|w, _, window, cx| {
                    // A document tapped closes the drawer even when it is the one open.
                    let doc = w.pressed_row(cx).is_some_and(|id| w.entries.iter().any(|e| e.id == id && e.meta.folder.is_none()));
                    w.finish_sidebar_click(window, cx);
                    if doc { w.sidebar_open = false; cx.notify(); }
                }))
                .child(sidebar))
            // last, so a row's own sideways pan (its actions) is heard first: a pan left elsewhere puts it back
            .child(self.drawer_gesture(false, cx))
            .into_any_element()
    }

    /// The window's header over the sidebar (macOS Finder and Notes): the toggle that hides the
    /// sidebar right after the traffic lights, where it waits with the sidebar hidden too, then
    /// room to drag the window by, and at the sidebar's right end `first` (添加文件夹; 设置's and
    /// 回收站's 返回). The toggle sits in the same spot in every sidebar.
    /// Windows and Linux have no traffic lights (their caption buttons are at the right): the
    /// toggle starts the row at the window's left padding, where it also waits with the sidebar
    /// hidden, 添加文件夹 after it, the 更新 pill after that. A phone's drawer has no `first`.
    pub(crate) fn sidebar_header(&self, first: Option<impl IntoElement>, cx: &mut Context<Self>) -> Div {
        let toggle = crate::ui::header_icon("collapse-sidebar", toggle_glyph(true))
            .tip(crate::l10n::tr("收起侧栏", "Hide sidebar"), Some(crate::shortcuts::hint("workspace::ToggleSidebar", "⌘ + ⌥ + B")))
            .on_click(cx.listener(|w, _, _, cx| w.set_sidebar(false, cx)));
        let head = div()
            .h(px(crate::design::HEADER_H))
            .mb(px(-LIST_LIFT))
            .flex_none()
            .flex()
            .items_center()
            .title_bar();
        if crate::design::touch() { return head.pl(px(TOUCH_BUTTON_X)).pr(px(SB_X + 4.)).child(div().flex_1())
            .child(div().flex_none().flex().items_center().gap(px(crate::design::HEADER_ACTIONS_GAP)).children(first).child(toggle)); }
        if !theme::traffic_lights() {
            return head.pl(px(theme::traffic_lights_w() + 4.)).pr(px(SB_X + 4.))
                .child(div().flex_none().flex().items_center().gap(px(crate::design::HEADER_ACTIONS_GAP)).child(toggle).children(first))
                .children(crate::app::settings::update_pill(cx).map(|p| div().ml(px(crate::design::HEADER_ACTIONS_GAP)).flex().child(p)))
                .child(div().flex_1());
        }
        // macOS: the toggle right after the traffic lights (Finder, Notes), the very spot where the
        // page's 展开侧栏 waits with the sidebar hidden (`sidebar_opener`, 4 past the lights), so it
        // stays put as the sidebar opens and closes; `first` keeps the sidebar's right end.
        let toggle = crate::ui::sidebar_opener("collapse-sidebar").ml(px(4.)).icon(toggle_glyph(true))
            .tip(crate::l10n::tr("收起侧栏", "Hide sidebar"), Some(crate::shortcuts::hint("workspace::ToggleSidebar", "⌘ + ⌥ + B")))
            .on_click(cx.listener(|w, _, _, cx| w.set_sidebar(false, cx)));
        head.pl(px(if self.space_rail_on() { (theme::traffic_lights_w() - SPACE_RAIL_W).max(SB_X) } else { theme::traffic_lights_w() }))
            .pr(px(SB_X + 4.))
            .child(toggle)
            .child(div().flex_1())
            .children(crate::app::settings::update_pill(cx))
            .child(div().flex_none().flex().items_center().gap(px(crate::design::HEADER_ACTIONS_GAP))
                .children(first))
    }

    /// Width handle: a 15px hit strip straddling the sidebar edge (6px inside,
    /// 9px over the note's margin). Borderless like the sidebar: only the
    /// cursor changes, and a faint line shows while dragging.
    pub(crate) fn render_resize_handle(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let w = self.sidebar_w(window);
        let dragging = self.sidebar_drag;
        div()
            .id("sidebar-resize")
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(self.space_rail_w() + w - 6.))
            .w(px(15.))
            .group("sidebar-resize")
            .cursor(CursorStyle::ResizeLeftRight)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(5.))
                    .w(px(2.))
                    .rounded(px(1.))
                    .when(dragging, |d| d.bg(Theme::primary()))
                    .group_hover("sidebar-resize", |s| s.bg(Theme::primary())),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |ws, _, window, cx| {
                    cx.stop_propagation();
                    ws.sidebar_width = ws.sidebar_w(window);
                    ws.sidebar_drag = true;
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    /// While dragging, a transparent full-window layer keeps the resize cursor
    /// and follows the mouse.
    pub(crate) fn render_resize_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.sidebar_drag {
            return None;
        }
        let end = |ws: &mut Workspace, cx: &mut Context<Workspace>| {
            ws.sidebar_drag = false;
            let mut s = ws.store.settings();
            s.sidebar_width = Some(ws.sidebar_width);
            let _ = ws.store.save_settings(&s);
            cx.notify();
        };
        Some(
            deferred(
                div()
                    .id("sidebar-resize-overlay")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_move(cx.listener(move |ws, ev: &MouseMoveEvent, window, cx| {
                        // The release can land before this layer exists.
                        if ev.pressed_button != Some(MouseButton::Left) {
                            return end(ws, cx);
                        }
                        ws.sidebar_width = f32::from(ev.position.x) - ws.space_rail_w();
                        ws.sidebar_width = ws.sidebar_w(window);
                        cx.notify();
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(move |ws, _, _, cx| end(ws, cx)))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(move |ws, _, _, cx| end(ws, cx))),
            )
            .with_priority(crate::design::layer::LIFT)
            .into_any_element(),
        )
    }
}
