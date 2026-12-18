pub mod keyboard;
pub mod layout;
pub mod mouse;
pub mod settings;

use crate::app_state::AppState;
use crate::color::Rgb;
use gpui_kit::{
    component::{
        button::Button,
        h_flex, scroll::ScrollableElement as _, v_flex, ActiveTheme as _, Sizable as _,
        StyledExt as _,
    },
    prelude::FluentBuilder as _,
    *,
};

pub const PALETTE: [Rgb; 18] = [
    [255, 255, 255],
    [255, 0, 0],
    [255, 64, 0],
    [255, 128, 0],
    [255, 192, 0],
    [255, 255, 0],
    [160, 255, 0],
    [0, 255, 0],
    [0, 255, 128],
    [0, 255, 255],
    [0, 128, 255],
    [0, 0, 255],
    [128, 0, 255],
    [255, 0, 255],
    [255, 0, 128],
    [64, 64, 64],
    [128, 128, 128],
    [0, 0, 0],
];

pub fn rgb_u32(c: Rgb) -> u32 {
    ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32
}

pub fn text_on(c: Rgb) -> u32 {
    let l = 0.2126 * c[0] as f32 + 0.7152 * c[1] as f32 + 0.0722 * c[2] as f32;
    if l > 150.0 {
        0x111111
    } else {
        0xFFFFFF
    }
}

pub fn color_dot(color: Rgb, size: f32) -> impl IntoElement {
    div()
        .size(px(size))
        .flex_shrink_0()
        .rounded_full()
        .bg(rgb(rgb_u32(color)))
        .border_1()
        .border_color(rgb(0x707070))
}

pub struct Workspace {
    pub(crate) state: Entity<AppState>,
    pub(crate) _sub: Subscription,
    pub(crate) tab: usize,
    pub(crate) selected_key: usize,
    pub(crate) stage: usize,
    pub(crate) paint: Rgb,
    pub(crate) log: Vec<String>,
}

impl Workspace {
    pub fn new(state: Entity<AppState>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _sub = cx.observe(&state, |_, _, cx| cx.notify());
        let stage = state.read(cx).settings.mouse.active_stage.min(5);
        Self {
            state,
            _sub,
            tab: 0,
            selected_key: 0,
            stage,
            paint: [255, 120, 40],
            log: Vec::new(),
        }
    }

    pub(crate) fn update_state(
        &self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut AppState, &mut Context<AppState>),
    ) {
        self.state.update(cx, |state, state_cx| {
            f(state, state_cx);
            state_cx.notify();
        });
        cx.notify();
    }

    pub(crate) fn push_log(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
        if self.log.len() > 100 {
            self.log.remove(0);
        }
    }

    fn nav_item(&self, index: usize, label: &'static str, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.tab == index;
        let hover_bg = cx.theme().secondary;
        let selected_bg = cx.theme().primary.opacity(0.12);
        let selected_fg = cx.theme().primary;
        div()
            .id(SharedString::from(format!("nav-{index}")))
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .rounded_md()
            .cursor_pointer()
            .when(selected, |d| d.bg(selected_bg).text_color(selected_fg))
            .hover(move |s| s.bg(hover_bg))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.tab = index;
                cx.notify();
            }))
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (mouse, keyboard, battery) = {
            let s = self.state.read(cx);
            (s.mouse.is_some(), s.keyboard.is_some(), s.battery)
        };
        let success = cx.theme().success;
        let danger = cx.theme().danger;
        let muted = cx.theme().muted_foreground;
        let secondary = cx.theme().secondary;

        let pill = |label: &'static str, on: bool| {
            let color = if on { success } else { danger };
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .px_2()
                .py_1()
                .rounded_full()
                .bg(secondary)
                .child(div().size(px(7.)).rounded_full().bg(color))
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("{label} {}", if on { "connected" } else { "offline" })),
                )
        };

        h_flex()
            .items_center()
            .justify_between()
            .px_5()
            .py_3()
            .flex_shrink_0()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .child(div().text_lg().font_semibold().child("HiveIgnis"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("Mouse and keyboard control center"),
                    ),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(pill("Ignis", mouse))
                    .child(pill("Hive 75", keyboard))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .px_2()
                            .py_1()
                            .rounded_full()
                            .bg(secondary)
                            .child(
                                div()
                                    .size(px(7.))
                                    .rounded_full()
                                    .bg(match battery {
                                        Some(p) if p < 20 => danger,
                                        Some(p) if p < 50 => cx.theme().yellow,
                                        Some(_) => success,
                                        None => muted,
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(format!(
                                        "Battery {}",
                                        battery
                                            .map(|p| format!("{p}%"))
                                            .unwrap_or_else(|| "--".into())
                                    )),
                            ),
                    )
                    .child(
                        Button::new("refresh-devices")
                            .small()
                            .label("Refresh")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.update(cx, |s, cx| {
                                    s.refresh_devices();
                                    cx.notify();
                                });
                            })),
                    ),
            )
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w(px(205.))
            .h_full()
            .flex_shrink_0()
            .border_r_1()
            .border_color(cx.theme().border)
            .p_3()
            .gap_1()
            .child(self.nav_item(0, "Mouse", cx))
            .child(self.nav_item(1, "Keyboard", cx))
            .child(self.nav_item(2, "Diagnostics", cx))
            .child(self.nav_item(3, "Settings", cx))
            .child(div().flex_1())
            .child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("v0.1.0 · lives in the tray"),
            )
    }

    fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.state.read(cx).status.clone();
        h_flex()
            .h(px(28.))
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .px_4()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(status)
            .child("Closing this window keeps the app in the system tray")
    }
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.tab {
            0 => self.view_mouse(cx).into_any_element(),
            1 => self.view_keyboard(cx).into_any_element(),
            2 => self.view_diagnostics(cx).into_any_element(),
            _ => self.view_settings(cx).into_any_element(),
        };

        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.header(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scrollbar()
                            .p_5()
                            .child(content),
                    ),
            )
            .child(self.status_bar(cx))
    }
}
