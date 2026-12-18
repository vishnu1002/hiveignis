//! Mouse page: DPI stages, polling rate, sensor settings and button remap.

use super::{color_dot, rgb_u32, text_on, Workspace, PALETTE};
use crate::color::Rgb;
use crate::devices::ignis;
use crate::settings::MouseSettings;
use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        group_box::{GroupBox, GroupBoxVariants as _},
        h_flex, switch::Switch, v_flex, ActiveTheme as _, Sizable as _, StyledExt as _,
    },
    prelude::FluentBuilder as _,
    *,
};

const BUTTON_PRESETS: &[(&str, [u8; 3])] = &[
    ("Left click", [0x10, 0x01, 0x00]),
    ("Right click", [0x10, 0x02, 0x00]),
    ("Middle click", [0x10, 0x04, 0x00]),
    ("Backward", [0x10, 0x08, 0x00]),
    ("Forward", [0x10, 0x10, 0x00]),
    ("DPI loop", [0x40, 0x01, 0x00]),
    ("DPI +", [0x40, 0x02, 0x00]),
    ("DPI -", [0x40, 0x03, 0x00]),
    ("Disabled", [0x60, 0x00, 0x00]),
];

fn preset_name(v: [u8; 3]) -> &'static str {
    BUTTON_PRESETS
        .iter()
        .find(|(_, p)| *p == v)
        .map(|(n, _)| *n)
        .unwrap_or("Custom")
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
            .gap_4()
            .max_w(px(820.))
            .child(self.mouse_device_card(mouse.as_ref(), cx))
            .child(self.dpi_section(&m, cx))
            .child(self.performance_section(&m, cx))
            .child(self.buttons_section(&m, cx))
    }

    fn mouse_device_card(
        &self,
        info: Option<&ignis::IgnisInfo>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let subtitle = match info {
            Some(i) => format!(
                "Connected · {} · {:04X}:{:04X} · {}",
                i.transport, i.vid, i.pid, i.product
            ),
            None => "Not connected. Plug in the USB cable or the 2.4 GHz dongle.".to_string(),
        };
        GroupBox::new().fill().child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    v_flex()
                        .gap_1()
                        .child(div().text_lg().font_semibold().child("Cosmic Byte Ignis"))
                        .child(div().text_xs().text_color(muted).child(subtitle)),
                )
                .child(
                    Button::new("mouse-refresh")
                        .small()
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
        let border = cx.theme().border;

        let mut stages = h_flex().gap_1();
        for i in 0..m.dpi_stages.len().min(6) {
            let selected = m.active_stage == i;
            let mut b = Button::new(SharedString::from(format!("active-{i}")))
                .small()
                .label(format!("{}", i + 1));
            if selected {
                b = b.primary();
            }
            stages = stages.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.set_active_stage(i, cx);
            })));
        }

        let mut rows = v_flex();
        for i in 0..m.dpi_stages.len().min(6) {
            rows = rows.child(self.dpi_row(i, m, cx));
        }

        let selected_color = m.stage_rgb(self.stage);
        let mut palette = h_flex().gap_1().items_center();
        for (pi, c) in PALETTE.iter().copied().enumerate() {
            palette = palette.child(
                div()
                    .id(SharedString::from(format!("stage-palette-{pi}")))
                    .size(px(18.))
                    .rounded_sm()
                    .bg(rgb(rgb_u32(c)))
                    .border_1()
                    .border_color(rgb(0x707070))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_stage_color(c, cx);
                    })),
            );
        }

        GroupBox::new()
            .fill()
            .title("DPI stages")
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(muted).child("Active stage"))
                    .child(stages),
            )
            .child(div().h(px(1.)).bg(border))
            .child(rows)
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(muted).child(format!(
                        "Stage {} colour",
                        self.stage + 1
                    )))
                    .child(color_dot(selected_color, 14.))
                    .child(palette),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("mouse-apply-dpi")
                            .primary()
                            .small()
                            .label("Apply to mouse")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.update_state(cx, |s, _| s.apply_mouse());
                            })),
                    )
                    .child(
                        Button::new("mouse-reset-dpi")
                            .small()
                            .label("Factory DPI")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.update_state(cx, |s, _| {
                                    let defaults = MouseSettings::default();
                                    s.settings.mouse.dpi_stages = defaults.dpi_stages;
                                    s.settings.mouse.active_stage = defaults.active_stage;
                                    s.settings.mouse.stage_hex = defaults.stage_hex;
                                    s.save();
                                    s.apply_mouse();
                                });
                            })),
                    ),
            )
    }

    fn dpi_row(&self, i: usize, m: &MouseSettings, cx: &mut Context<Self>) -> impl IntoElement {
        let value = m.dpi_stages.get(i).copied().unwrap_or(0);
        let active = m.active_stage == i;
        let editing = self.stage == i;

        h_flex()
            .items_center()
            .gap_2()
            .py_1()
            .child(
                div()
                    .id(SharedString::from(format!("stage-color-{i}")))
                    .p(px(2.))
                    .rounded_full()
                    .cursor_pointer()
                    .when(editing, |d| d.border_1().border_color(cx.theme().primary))
                    .child(color_dot(m.stage_rgb(i), 14.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.stage = i;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .w(px(82.))
                    .text_sm()
                    .child(format!("Stage {}", i + 1)),
            )
            .child(
                Button::new(SharedString::from(format!("dpi-{i}-minus")))
                    .xsmall()
                    .label("-")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.adjust_dpi(i, -1, cx);
                    })),
            )
            .child(
                div()
                    .w(px(86.))
                    .text_center()
                    .text_sm()
                    .child(format!("{value} DPI")),
            )
            .child(
                Button::new(SharedString::from(format!("dpi-{i}-plus")))
                    .xsmall()
                    .label("+")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.adjust_dpi(i, 1, cx);
                    })),
            )
            .child(div().flex_1())
            .child(if active {
                div()
                    .text_xs()
                    .text_color(cx.theme().primary)
                    .child("active")
                    .into_any_element()
            } else {
                Button::new(SharedString::from(format!("dpi-{i}-activate")))
                    .xsmall()
                    .label("Make active")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_active_stage(i, cx);
                    }))
                    .into_any_element()
            })
    }

    fn performance_section(&mut self, m: &MouseSettings, cx: &mut Context<Self>) -> impl IntoElement {
        let mut polling = h_flex().gap_1();
        for hz in [125u16, 250, 500, 1000] {
            let selected = m.polling_hz == hz;
            let mut b = Button::new(SharedString::from(format!("poll-{hz}")))
                .small()
                .label(format!("{hz} Hz"));
            if selected {
                b = b.primary();
            }
            polling = polling.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.update_state(cx, move |s, _| {
                    s.settings.mouse.polling_hz = hz;
                    s.save();
                });
            })));
        }

        let mut lod = h_flex().gap_1();
        for mm in [1u8, 2] {
            let selected = m.lod_mm == mm;
            let mut b = Button::new(SharedString::from(format!("lod-{mm}")))
                .small()
                .label(format!("{mm} mm"));
            if selected {
                b = b.primary();
            }
            lod = lod.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.update_state(cx, move |s, _| {
                    s.settings.mouse.lod_mm = mm;
                    s.save();
                });
            })));
        }

        let mut sleep = h_flex().gap_1();
        for min in [1u8, 2, 5, 10, 20, 30] {
            let selected = m.sleep_min == min;
            let mut b = Button::new(SharedString::from(format!("sleep-{min}")))
                .small()
                .label(format!("{min}m"));
            if selected {
                b = b.primary();
            }
            sleep = sleep.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.update_state(cx, move |s, _| {
                    s.settings.mouse.sleep_min = min;
                    s.save();
                });
            })));
        }

        GroupBox::new()
            .fill()
            .title("Sensor and performance")
            .child(setting_row("Polling rate", polling))
            .child(setting_row("Lift-off distance", lod))
            .child(setting_row("Sleep timer", sleep))
            .child(setting_row(
                "Debounce",
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("debounce-minus")
                            .xsmall()
                            .label("-")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adjust_debounce(-4, cx);
                            })),
                    )
                    .child(
                        div()
                            .w(px(56.))
                            .text_center()
                            .text_sm()
                            .child(format!("{} ms", m.debounce_ms)),
                    )
                    .child(
                        Button::new("debounce-plus")
                            .xsmall()
                            .label("+")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adjust_debounce(4, cx);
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
                        });
                    })),
            ))
            .child(setting_row(
                "Turn light off on move",
                Switch::new("move-close-light")
                    .checked(m.move_close_light)
                    .on_change(cx.listener(|this, on, _, cx| {
                        let on = *on;
                        this.update_state(cx, move |s, _| {
                            s.settings.mouse.move_close_light = on;
                            s.save();
                        });
                    })),
            ))
            .child(
                h_flex().justify_end().child(
                    Button::new("mouse-apply-perf")
                        .primary()
                        .small()
                        .label("Apply to mouse")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.update_state(cx, |s, _| s.apply_mouse());
                        })),
                ),
            )
    }

    fn buttons_section(&mut self, m: &MouseSettings, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = v_flex();
        for i in 0..6 {
            let slot = m.buttons.get(i).copied().unwrap_or([0; 3]);
            rows = rows.child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .py_1()
                    .child(div().text_sm().child(format!("Slot {}", i + 1)))
                    .child(
                        Button::new(SharedString::from(format!("btn-{i}")))
                            .small()
                            .label(preset_name(slot))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.cycle_button(i, cx);
                            })),
                    ),
            );
        }

        GroupBox::new()
            .fill()
            .title("Button remap (experimental)")
            .child(rows)
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        v_flex()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("OEM factory order: 1 Left · 2 Right · 3 Middle · 4 Forward · 5 Backward · 6 DPI Loop"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("If a mapping makes a button unusable, recover with every button set to left click."),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("mouse-recover-left")
                                    .small()
                                    .danger()
                                    .outline()
                                    .label("Recover left click")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        match crate::devices::ignis::recover_left_click() {
                                            Ok(()) => this.update_state(cx, |s, _| {
                                                s.status = "Recovery mapping sent: every button acts as left click".into();
                                            }),
                                            Err(e) => this.update_state(cx, move |s, _| s.status = e),
                                        }
                                    })),
                            )
                            .child(
                                Button::new("mouse-apply-buttons")
                                    .primary()
                                    .small()
                                    .label("Apply buttons")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.update_state(cx, |s, _| s.apply_mouse_buttons());
                                    })),
                            ),
                    ),
            )
    }

    fn adjust_dpi(&mut self, stage: usize, delta: i32, cx: &mut Context<Self>) {
        self.update_state(cx, move |s, _| {
            if let Some(v) = s.settings.mouse.dpi_stages.get_mut(stage) {
                let cur = *v as i32;
                let step = if cur <= 10000 {
                    50
                } else if cur <= 12000 {
                    100
                } else {
                    1000
                };
                *v = ignis::snap_dpi((cur + delta * step).clamp(50, 24000) as u16);
            }
            s.save();
        });
    }

    fn set_active_stage(&mut self, stage: usize, cx: &mut Context<Self>) {
        self.stage = stage;
        self.update_state(cx, move |s, _| {
            s.settings.mouse.active_stage = stage;
            s.save();
        });
    }

    fn set_stage_color(&mut self, color: Rgb, cx: &mut Context<Self>) {
        let stage = self.stage;
        self.update_state(cx, move |s, _| {
            if let Some(slot) = s.settings.mouse.stage_hex.get_mut(stage) {
                *slot = crate::color::rgb_to_hex(color);
            }
            s.save();
        });
    }

    fn adjust_debounce(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.update_state(cx, move |s, _| {
            let v = s.settings.mouse.debounce_ms as i32 + delta;
            s.settings.mouse.debounce_ms = v.clamp(0, 20) as u8;
            s.save();
        });
    }

    fn cycle_button(&mut self, slot: usize, cx: &mut Context<Self>) {
        self.update_state(cx, move |s, _| {
            if let Some(current) = s.settings.mouse.buttons.get(slot).copied() {
                let idx = BUTTON_PRESETS
                    .iter()
                    .position(|(_, p)| *p == current)
                    .map(|i| (i + 1) % BUTTON_PRESETS.len())
                    .unwrap_or(0);
                s.settings.mouse.buttons[slot] = BUTTON_PRESETS[idx].1;
            }
            s.save();
        });
    }
}

// Keep `text_on` referenced from this module: the keyboard page uses it, and
// this import keeps the helper's ownership obvious when only this file changes.
#[allow(dead_code)]
fn _text_on(c: Rgb) -> u32 {
    text_on(c)
}
