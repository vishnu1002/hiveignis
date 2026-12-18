pub mod keyboard;
pub mod layout;
pub mod mouse;
pub mod settings;

use crate::app_state::AppState;
use crate::color::Rgb;
use crate::devices::ignis;
use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        h_flex,
        scroll::ScrollableElement as _,
        slider::{SliderEvent, SliderState, ValueMapping},
        v_flex, ActiveTheme as _, IconName, Sizable as _, StyledExt as _, WindowExt as _,
    },
    *,
};
use std::time::Duration;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    Settings,
    Diagnostics,
    About,
}

impl Overlay {
    fn title(self) -> &'static str {
        match self {
            Overlay::Settings => "Settings",
            Overlay::Diagnostics => "Diagnostics",
            Overlay::About => "About",
        }
    }
}

pub struct Workspace {
    pub(crate) state: Entity<AppState>,
    pub(crate) _sub: Subscription,
    pub(crate) tab: usize,
    pub(crate) overlay: Option<Overlay>,
    pub(crate) selected_key: usize,
    pub(crate) paint: Rgb,
    pub(crate) log: Vec<String>,
    pub(crate) dpi_slider: Entity<SliderState>,
    pub(crate) _dpi_sub: Subscription,
    pub(crate) dpi_generation: u64,
}

impl Workspace {
    pub fn new(state: Entity<AppState>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _sub = cx.observe(&state, |_, _, cx| cx.notify());

        let (dpi, active) = {
            let s = state.read(cx);
            let active = s.settings.mouse.active_stage;
            let dpi = s
                .settings
                .mouse
                .dpi_stages
                .get(active)
                .copied()
                .unwrap_or(1600);
            (dpi, active)
        };
        let _ = active;
        let dpi_slider = cx.new(|_| {
            SliderState::new()
                .min(50.0)
                .max(24000.0)
                .step(50.0)
                .mapping(ValueMapping::Logarithmic)
                .default_value(dpi as f32)
        });
        let _dpi_sub = cx.subscribe(
            &dpi_slider,
            |this, _, event: &SliderEvent, cx| match event {
                SliderEvent::Change(value) => this.on_dpi_change(value.start(), cx),
                SliderEvent::Release(value) => this.on_dpi_release(value.start(), cx),
            },
        );

        Self {
            state,
            _sub,
            tab: 0,
            overlay: None,
            selected_key: 0,
            paint: [255, 120, 40],
            log: Vec::new(),
            dpi_slider,
            _dpi_sub,
            dpi_generation: 0,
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

    pub(crate) fn dpi_ticks(&self, cx: &Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let (min, max) = (50f32, 24000f32);
        let ticks = [400u32, 800, 1600, 3200, 6400, 12000, 24000];

        div()
            .relative()
            .w_full()
            .h(px(15.))
            .children(ticks.into_iter().map(move |value| {
                let frac = ((value as f32) / min).ln() / (max / min).ln();
                let base = div().absolute().top_0().text_size(px(9.)).text_color(muted);
                let base = if frac > 0.93 {
                    base.right_0().text_right()
                } else if frac < 0.07 {
                    base.left_0().text_left()
                } else {
                    base.left(relative(frac))
                        .w(px(32.))
                        .ml(px(-16.))
                        .text_center()
                };
                base.child(value.to_string())
            }))
    }

    fn on_dpi_change(&mut self, value: f32, cx: &mut Context<Self>) {
        let dpi = ignis::snap_dpi(value.round() as u16);
        self.dpi_generation = self.dpi_generation.wrapping_add(1);
        let generation = self.dpi_generation;

        self.state.update(cx, |s, cx| {
            let active = s.settings.mouse.active_stage.min(5);
            if let Some(slot) = s.settings.mouse.dpi_stages.get_mut(active) {
                *slot = dpi;
            }
            s.save();
            cx.notify();
        });

        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            executor.timer(Duration::from_millis(120)).await;
            let _ = this.update(cx, |this, cx| {
                if this.dpi_generation == generation {
                    this.apply_active_dpi(cx);
                }
            });
        })
        .detach();

        cx.notify();
    }

    fn on_dpi_release(&mut self, value: f32, cx: &mut Context<Self>) {
        let dpi = ignis::snap_dpi(value.round() as u16);
        self.dpi_generation = self.dpi_generation.wrapping_add(1);
        self.state.update(cx, |s, cx| {
            let active = s.settings.mouse.active_stage.min(5);
            if let Some(slot) = s.settings.mouse.dpi_stages.get_mut(active) {
                *slot = dpi;
            }
            s.save();
            cx.notify();
        });
        self.apply_active_dpi(cx);
    }

    pub(crate) fn apply_active_dpi(&mut self, cx: &mut Context<Self>) {
        let (stages, active) = {
            let s = self.state.read(cx);
            (
                s.settings.mouse.dpi_stages.clone(),
                s.settings.mouse.active_stage,
            )
        };
        let dpi = stages.get(active).copied().unwrap_or(1600);
        match ignis::send(&ignis::dpi_frame(&stages, active)) {
            Ok(()) => self.state.update(cx, |s, cx| {
                s.status = format!("DPI {dpi} applied");
                cx.notify();
            }),
            Err(e) => self.state.update(cx, |s, cx| {
                s.status = e;
                cx.notify();
            }),
        }
        cx.notify();
    }

    fn tab_button(
        &self,
        index: usize,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = self.tab == index && self.overlay.is_none();
        let mut button = Button::new(SharedString::from(format!("tab-{index}")))
            .small()
            .label(label);
        button = if selected {
            button.primary()
        } else {
            button.ghost()
        };
        div()
            .flex_1()
            .child(button.w_full().on_click(cx.listener(move |this, _, _, cx| {
                this.tab = index;
                this.overlay = None;
                cx.notify();
            })))
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (mouse, keyboard, battery, charging) = {
            let s = self.state.read(cx);
            (
                s.mouse.is_some(),
                s.keyboard.is_some(),
                s.battery,
                s.battery_charging,
            )
        };
        let success = cx.theme().success;
        let danger = cx.theme().danger;
        let muted = cx.theme().muted_foreground;
        let secondary = cx.theme().secondary;

        let battery_color = match battery {
            Some(p) if p < 20 => danger,
            Some(p) if p < 50 => cx.theme().yellow,
            Some(_) => success,
            None => muted,
        };
        let battery_text = battery
            .map(|p| format!("{p}%"))
            .unwrap_or_else(|| "--".into());
        let battery_icon = match (battery, charging) {
            (Some(_), true) => IconName::BatteryCharging,
            (Some(p), false) if p < 20 => IconName::BatteryLow,
            (Some(p), false) if p < 50 => IconName::BatteryMedium,
            (Some(_), false) => IconName::BatteryFull,
            (None, _) => IconName::Battery,
        };
        let device_dot = |on: bool| {
            div()
                .size(px(6.))
                .rounded_full()
                .bg(if on { success } else { danger })
        };

        h_flex()
            .items_center()
            .justify_between()
            .px_3()
            .py_2()
            .flex_shrink_0()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_base().font_semibold().child("HiveIgnis"))
                    .child(device_dot(mouse))
                    .child(device_dot(keyboard)),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .py_1()
                            .rounded_full()
                            .bg(secondary)
                            .child(div().text_color(battery_color).child(battery_icon))
                            .child(div().text_xs().text_color(muted).child(battery_text)),
                    )
                    .child(
                        Button::new("gear")
                            .small()
                            .ghost()
                            .icon(IconName::Settings)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_menu(window, cx);
                            })),
                    ),
            )
    }

    fn nav_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(overlay) = self.overlay {
            h_flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_2()
                .flex_shrink_0()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    Button::new("overlay-back")
                        .small()
                        .ghost()
                        .icon(IconName::ArrowLeft)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.overlay = None;
                            cx.notify();
                        })),
                )
                .child(div().text_sm().font_semibold().child(overlay.title()))
        } else {
            h_flex()
                .items_center()
                .gap_1()
                .px_3()
                .py_2()
                .flex_shrink_0()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(self.tab_button(0, "Mouse", cx))
                .child(self.tab_button(1, "Keyboard", cx))
        }
    }

    fn open_menu(&self, window: &mut Window, cx: &mut Context<Self>) {
        let weak = cx.entity().downgrade();

        window.open_dialog(cx, move |dialog, _, dialog_cx| {
            let settings_target = weak.clone();
            let diagnostics_target = weak.clone();
            let about_target = weak.clone();

            dialog.title("Menu").child(
                v_flex()
                    .gap_1()
                    .w_full()
                    .child(
                        Button::new("menu-settings")
                            .small()
                            .ghost()
                            .icon(IconName::Settings)
                            .label("Settings")
                            .w_full()
                            .on_click(move |_, window, cx| {
                                let _ = settings_target.update(cx, |this, cx| {
                                    this.overlay = Some(Overlay::Settings);
                                    cx.notify();
                                });
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("menu-diagnostics")
                            .small()
                            .ghost()
                            .icon(IconName::Cpu)
                            .label("Diagnostics")
                            .w_full()
                            .on_click(move |_, window, cx| {
                                let _ = diagnostics_target.update(cx, |this, cx| {
                                    this.overlay = Some(Overlay::Diagnostics);
                                    cx.notify();
                                });
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("menu-about")
                            .small()
                            .ghost()
                            .icon(IconName::Info)
                            .label("About")
                            .w_full()
                            .on_click(move |_, window, cx| {
                                let _ = about_target.update(cx, |this, cx| {
                                    this.overlay = Some(Overlay::About);
                                    cx.notify();
                                });
                                window.close_dialog(cx);
                            }),
                    )
                    .child(div().h(px(1.)).my_1().bg(dialog_cx.theme().border))
                    .child(
                        Button::new("menu-quit")
                            .small()
                            .ghost()
                            .icon(IconName::Close)
                            .label("Quit")
                            .w_full()
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                                cx.quit();
                            }),
                    ),
            )
        });
    }

    fn status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.state.read(cx).status.clone();
        h_flex()
            .h(px(24.))
            .flex_shrink_0()
            .items_center()
            .justify_between()
            .px_3()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(div().overflow_hidden().text_ellipsis().child(status))
            .child("v0.1.0")
    }
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.overlay {
            Some(Overlay::Settings) => self.view_settings(cx).into_any_element(),
            Some(Overlay::Diagnostics) => self.view_diagnostics(cx).into_any_element(),
            Some(Overlay::About) => self.view_about(cx).into_any_element(),
            None => match self.tab {
                0 => self.view_mouse(cx).into_any_element(),
                _ => self.view_keyboard(cx).into_any_element(),
            },
        };
        let backdrop = self.state.read(cx).settings.app.backdrop;
        let background = if backdrop.is_translucent() {
            // Let the Mica material show through while keeping text readable.
            cx.theme().background.opacity(0.55)
        } else {
            cx.theme().background
        };

        v_flex()
            .relative()
            .size_full()
            .bg(background)
            .text_color(cx.theme().foreground)
            .child(self.header(cx))
            .child(self.nav_bar(cx))
            .child(
                div()
                    .id("content")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .p_3()
                    .child(content),
            )
            .child(self.status_bar(cx))
    }
}
