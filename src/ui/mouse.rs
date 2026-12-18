//! Mouse page: one DPI slider plus auto-applying sensor settings.

use super::Workspace;
use crate::app_state::AppState;
use crate::devices::ignis;
use crate::settings::MouseSettings;
use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        group_box::{GroupBox, GroupBoxVariants as _},
        h_flex,
        slider::Slider,
        switch::Switch,
        v_flex, ActiveTheme as _, IconName, Sizable as _, StyledExt as _,
    },
    *,
};

fn apply(state: &mut AppState, frame: [u8; 32], ok: &str) {
    match ignis::send(&frame) {
        Ok(()) => state.status = ok.to_string(),
        Err(e) => state.status = e,
    }
}

fn setting_row(label: &str, control: impl IntoElement) -> impl IntoElement {
    h_flex()
        .items_center()
        .justify_between()
        .py_1()
        .child(div().text_sm().child(label.to_string()))
        .child(control)
}

impl Workspace {
    pub fn view_mouse(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (mouse, m) = {
            let s = self.state.read(cx);
            (s.mouse.clone(), s.settings.mouse.clone())
        };

        v_flex()
            .gap_3()
            .child(self.mouse_device_card(mouse.as_ref(), cx))
            .child(self.dpi_section(&m, cx))
            .child(self.performance_section(&m, cx))
    }

    fn mouse_device_card(
        &self,
        info: Option<&ignis::IgnisInfo>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let subtitle = match info {
            Some(i) => format!("{} · {:04X}:{:04X}", i.transport, i.vid, i.pid),
            None => "Not connected".to_string(),
        };
        GroupBox::new().fill().child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    v_flex()
                        .gap_0p5()
                        .child(div().text_sm().font_semibold().child("Cosmic Byte Ignis"))
                        .child(div().text_xs().text_color(muted).child(subtitle)),
                )
                .child(
                    Button::new("mouse-refresh")
                        .xsmall()
                        .label("Rescan")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.update(cx, |s, cx| {
                                s.refresh_devices();
                                cx.notify();
                            });
                        })),
                ),
        )
    }

    fn dpi_section(&mut self, m: &MouseSettings, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let active = m.active_stage.min(m.dpi_stages.len().saturating_sub(1));
        let dpi = m.dpi_stages.get(active).copied().unwrap_or(1600);

        GroupBox::new()
            .fill()
            .title("DPI")
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        h_flex()
                            .items_baseline()
                            .gap_1()
                            .child(div().text_lg().font_semibold().child(format!("{dpi}")))
                            .child(div().text_xs().text_color(muted).child("DPI")),
                    )
                    .child(
                        Button::new("dpi-reset")
                            .xsmall()
                            .ghost()
                            .icon(IconName::RefreshCw)
                            .accessibility_label("Reset DPI to factory values")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.reset_dpi(window, cx);
                            })),
                    ),
            )
            .child(
                Slider::new(&self.dpi_slider)
                    .accessibility_label("Mouse DPI")
                    .my_1(),
            )
            .child(self.dpi_ticks(cx))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("Drag to change · applies automatically"),
            )
    }

    fn performance_section(
        &mut self,
        m: &MouseSettings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;

        let mut polling = h_flex().gap_1();
        for hz in [125u16, 250, 500, 1000] {
            let selected = m.polling_hz == hz;
            let mut b = Button::new(SharedString::from(format!("poll-{hz}")))
                .xsmall()
                .label(format!("{hz} Hz"));
            if selected {
                b = b.primary();
            }
            polling = polling.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.update_state(cx, move |s, _| {
                    s.settings.mouse.polling_hz = hz;
                    s.save();
                    match ignis::polling_frame(hz) {
                        Some(frame) => apply(s, frame, "Polling rate applied"),
                        None => s.status = "Unsupported polling rate".into(),
                    }
                });
            })));
        }

        let mut lod = h_flex().gap_1();
        for mm in [1u8, 2] {
            let selected = m.lod_mm == mm;
            let mut b = Button::new(SharedString::from(format!("lod-{mm}")))
                .xsmall()
                .label(format!("{mm} mm"));
            if selected {
                b = b.primary();
            }
            lod = lod.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.update_state(cx, move |s, _| {
                    s.settings.mouse.lod_mm = mm;
                    s.save();
                    apply(s, ignis::lod_frame(mm), "Lift-off distance applied");
                });
            })));
        }

        let mut sleep = h_flex().gap_1();
        for min in [1u8, 2, 5, 10, 20, 30] {
            let selected = m.sleep_min == min;
            let mut b = Button::new(SharedString::from(format!("sleep-{min}")))
                .xsmall()
                .label(format!("{min}m"));
            if selected {
                b = b.primary();
            }
            sleep = sleep.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.update_state(cx, move |s, _| {
                    s.settings.mouse.sleep_min = min;
                    s.save();
                    let m = &s.settings.mouse;
                    apply(
                        s,
                        ignis::settings_frame(
                            m.sleep_min,
                            m.move_to_wake,
                            m.move_close_light,
                            m.debounce_ms,
                        ),
                        "Sleep timer applied",
                    );
                });
            })));
        }

        GroupBox::new()
            .fill()
            .title("Performance")
            .child(setting_row("Polling rate", polling))
            .child(setting_row("Lift-off distance", lod))
            .child(setting_row("Sleep timer", sleep))
            .child(setting_row(
                "Debounce",
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("debounce-minus")
                            .xsmall()
                            .label("-")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adjust_debounce(-2, cx);
                            })),
                    )
                    .child(
                        div()
                            .w(px(46.))
                            .text_center()
                            .text_xs()
                            .child(format!("{} ms", m.debounce_ms)),
                    )
                    .child(
                        Button::new("debounce-plus")
                            .xsmall()
                            .label("+")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adjust_debounce(2, cx);
                            })),
                    ),
            ))
            .child(setting_row(
                "Move to wake",
                Switch::new("move-wake")
                    .checked(m.move_to_wake)
                    .on_change(cx.listener(|this, on, _, cx| {
                        let on = *on;
                        this.update_state(cx, move |s, _| {
                            s.settings.mouse.move_to_wake = on;
                            s.save();
                            let m = &s.settings.mouse;
                            apply(
                                s,
                                ignis::settings_frame(
                                    m.sleep_min,
                                    m.move_to_wake,
                                    m.move_close_light,
                                    m.debounce_ms,
                                ),
                                "Wake behaviour applied",
                            );
                        });
                    })),
            ))
            .child(setting_row(
                "Light off on move",
                Switch::new("move-close-light")
                    .checked(m.move_close_light)
                    .on_change(cx.listener(|this, on, _, cx| {
                        let on = *on;
                        this.update_state(cx, move |s, _| {
                            s.settings.mouse.move_close_light = on;
                            s.save();
                            let m = &s.settings.mouse;
                            apply(
                                s,
                                ignis::settings_frame(
                                    m.sleep_min,
                                    m.move_to_wake,
                                    m.move_close_light,
                                    m.debounce_ms,
                                ),
                                "Move light behaviour applied",
                            );
                        });
                    })),
            ))
            .child(div().text_xs().text_color(muted).child(
                "Changes apply immediately. The Ignis has no RGB, so there are no light settings.",
            ))
    }

    fn reset_dpi(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let defaults = MouseSettings::default();
        let dpi = defaults
            .dpi_stages
            .get(defaults.active_stage)
            .copied()
            .unwrap_or(1600);
        let stages = defaults.dpi_stages.clone();
        let active = defaults.active_stage;

        self.dpi_generation = self.dpi_generation.wrapping_add(1);
        self.state.update(cx, |s, cx| {
            s.settings.mouse.dpi_stages = stages;
            s.settings.mouse.active_stage = active;
            s.save();
            cx.notify();
        });
        self.dpi_slider
            .update(cx, |state, cx| state.set_value(dpi as f32, window, cx));
        self.apply_active_dpi(cx);
    }

    fn adjust_debounce(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.update_state(cx, move |s, _| {
            let v = s.settings.mouse.debounce_ms as i32 + delta;
            s.settings.mouse.debounce_ms = v.clamp(0, 20) as u8;
            s.save();
            let m = &s.settings.mouse;
            apply(
                s,
                ignis::settings_frame(
                    m.sleep_min,
                    m.move_to_wake,
                    m.move_close_light,
                    m.debounce_ms,
                ),
                "Debounce applied",
            );
        });
    }
}
