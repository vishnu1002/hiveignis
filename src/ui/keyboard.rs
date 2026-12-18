//! Keyboard page: per-key painting, host-side effects and the 75% key map.

use super::layout::{self, KeyDef, KEY_UNIT};
use super::{rgb_u32, text_on, Workspace, PALETTE};
use crate::color::{hsl_to_rgb, Rgb};
use crate::devices::hive::{self, Effect, HiveConfig};
use crate::settings::{KeyboardSettings, LED_COUNT};
use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        group_box::{GroupBox, GroupBoxVariants as _},
        h_flex, v_flex, ActiveTheme as _, Sizable as _, StyledExt as _,
    },
    *,
};

impl Workspace {
    pub fn view_keyboard(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (info, kb, online) = {
            let s = self.state.read(cx);
            (
                s.keyboard.clone(),
                s.settings.keyboard.clone(),
                s.hive_online,
            )
        };

        v_flex()
            .gap_4()
            .max_w(px(900.))
            .child(self.keyboard_device_card(info.as_ref(), online, cx))
            .child(self.lighting_section(&kb, cx))
            .child(self.keymap_section(&kb, cx))
            .child(self.keyboard_advanced_section(cx))
    }

    fn keyboard_device_card(
        &self,
        info: Option<&hive::HiveInfo>,
        online: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let subtitle = match info {
            Some(i) => format!(
                "{} · {:04X}:{:04X} · {}",
                i.product,
                i.vid,
                i.pid,
                if online { "connected" } else { "idle" }
            ),
            None => "Not connected. Plug in the Hive 75 over USB.".to_string(),
        };
        GroupBox::new().fill().child(
            h_flex()
                .items_center()
                .justify_between()
                .child(
                    v_flex()
                        .gap_1()
                        .child(div().text_lg().font_semibold().child("Kreo Hive 75 v2"))
                        .child(div().text_xs().text_color(muted).child(subtitle)),
                )
                .child(
                    Button::new("keyboard-refresh")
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

    fn lighting_section(
        &mut self,
        kb: &KeyboardSettings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let effect = Effect::from_key(&kb.effect);

        let mut effects = h_flex().gap_1();
        for e in Effect::all() {
            let selected = effect == e;
            let mut b = Button::new(SharedString::from(format!("effect-{}", e.key())))
                .small()
                .label(e.label());
            if selected {
                b = b.primary();
            }
            effects = effects.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.update_state(cx, move |s, _| {
                    s.settings.keyboard.effect = e.key().to_string();
                    s.sync_hive();
                    s.save();
                });
            })));
        }

        let mut brightness = h_flex().gap_1();
        for pct in [20u32, 40, 60, 80, 100] {
            let value = pct as f32 / 100.0;
            let selected = (kb.brightness - value).abs() < 0.01;
            let mut b = Button::new(SharedString::from(format!("bright-{pct}")))
                .small()
                .label(format!("{pct}%"));
            if selected {
                b = b.primary();
            }
            brightness = brightness.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.update_state(cx, move |s, _| {
                    s.settings.keyboard.brightness = value;
                    s.sync_hive();
                    s.save();
                });
            })));
        }

        let mut speed = h_flex().gap_1();
        for (label, value) in [("0.5x", 0.5f32), ("1x", 1.0), ("2x", 2.0)] {
            let selected = (kb.speed - value).abs() < 0.01;
            let mut b = Button::new(SharedString::from(format!("speed-{label}")))
                .small()
                .label(label);
            if selected {
                b = b.primary();
            }
            speed = speed.child(b.on_click(cx.listener(move |this, _, _, cx| {
                this.update_state(cx, move |s, _| {
                    s.settings.keyboard.speed = value;
                    s.sync_hive();
                    s.save();
                });
            })));
        }

        let mut palette = h_flex().gap_1().items_center().flex_wrap();
        for (i, c) in PALETTE.iter().copied().enumerate() {
            let selected = self.paint == c;
            palette = palette.child(
                div()
                    .id(SharedString::from(format!("paint-{i}")))
                    .size(px(16.))
                    .rounded_sm()
                    .bg(rgb(rgb_u32(c)))
                    .cursor_pointer()
                    .border_1()
                    .border_color(if selected {
                        cx.theme().primary
                    } else {
                        cx.theme().border
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.paint = c;
                        cx.notify();
                    })),
            );
        }

        GroupBox::new()
            .fill()
            .title("Lighting")
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(div().w(px(78.)).text_sm().text_color(muted).child("Effect"))
                    .child(effects),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(78.))
                            .text_sm()
                            .text_color(muted)
                            .child("Brightness"),
                    )
                    .child(brightness),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(div().w(px(78.)).text_sm().text_color(muted).child("Speed"))
                    .child(speed),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(div().w(px(78.)).text_sm().text_color(muted).child("Paint"))
                    .child(palette),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(div().w(px(78.)))
                    .child(self.paint_stepper(cx)),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(78.)))
                    .child(
                        Button::new("fill-all")
                            .small()
                            .label("Fill all")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let color = this.paint;
                                this.update_state(cx, move |s, _| {
                                    s.settings.keyboard.colors.fill(color);
                                    s.sync_hive();
                                    s.save();
                                });
                            })),
                    )
                    .child(
                        Button::new("gradient")
                            .small()
                            .label("Gradient")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.update_state(cx, |s, _| {
                                    let n = s.settings.keyboard.colors.len().max(1);
                                    for (i, c) in s.settings.keyboard.colors.iter_mut().enumerate()
                                    {
                                        *c = hsl_to_rgb(i as f32 / n as f32, 0.85, 0.55);
                                    }
                                    s.sync_hive();
                                    s.save();
                                });
                            })),
                    )
                    .child(Button::new("clear-colors").small().label("Clear").on_click(
                        cx.listener(|this, _, _, cx| {
                            this.update_state(cx, |s, _| {
                                s.settings.keyboard.colors.fill([0, 0, 0]);
                                s.sync_hive();
                                s.save();
                            });
                        }),
                    )),
            )
    }

    fn keymap_section(
        &mut self,
        kb: &KeyboardSettings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let mut rows = v_flex().gap(px(2.));
        for row in layout::rows() {
            let mut r = h_flex().gap(px(2.));
            for key in row {
                r = r.child(self.keycap(key, kb.color(key.led), cx));
            }
            rows = rows.child(r);
        }

        let selected = kb.color(self.selected_key);
        let key_name = layout::key_at_led(self.selected_key)
            .map(|k| k.label)
            .unwrap_or("?");
        GroupBox::new().fill().title("Key map").child(rows).child(
            h_flex()
                .items_center()
                .gap_2()
                .pt_2()
                .text_xs()
                .text_color(muted)
                .child(super::color_dot(selected, 12.))
                .child(format!(
                    "Selected {} · LED {} · click a key to paint it with the current colour",
                    key_name, self.selected_key
                )),
        )
    }

    fn keycap(&self, key: KeyDef, color: Rgb, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected_key == key.led;
        let border = if selected {
            cx.theme().primary
        } else {
            cx.theme().border
        };
        let width = key.units * KEY_UNIT - layout::KEY_GAP;
        let arrow = matches!(key.label, "←" | "↓" | "→" | "↑");
        let base = div()
            .id(SharedString::from(format!("key-{}", key.led)))
            .flex()
            .items_center()
            .justify_center()
            .w(px(width))
            .h(px(22.))
            .rounded(px(5.))
            .bg(rgb(rgb_u32(color)))
            .text_color(rgb(text_on(color)))
            .cursor_pointer()
            .border_2()
            .border_color(border)
            .hover(|s| s.opacity(0.85));
        let base = if arrow {
            base.text_size(px(10.))
        } else {
            base.text_size(px(9.))
        };
        base.child(key.label)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.selected_key = key.led;
                this.paint_key(cx);
            }))
    }

    fn keyboard_advanced_section(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        GroupBox::new()
            .fill()
            .title("Lighting channel")
            .child(div().text_xs().text_color(muted).child(format!(
                "Feature report 6 · 520 bytes · {} LEDs in the current map",
                LED_COUNT
            )))
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(
                        Button::new("read-frame")
                            .small()
                            .label("Read frame")
                            .on_click(cx.listener(|this, _, _, cx| {
                                match hive::read_frame() {
                                    Ok(frame) => this.push_log(format!(
                                        "read: {} bytes {:02X?}",
                                        frame.len(),
                                        &frame[..frame.len().min(12)]
                                    )),
                                    Err(e) => this.push_log(format!("read failed: {e}")),
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("send-frame")
                            .small()
                            .label("Send current frame")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let cfg = HiveConfig::from_settings(
                                    &this.state.read(cx).settings.keyboard,
                                );
                                match hive::send_frame(&cfg.render(0.0)) {
                                    Ok(()) => this.push_log("frame sent"),
                                    Err(e) => this.push_log(format!("send failed: {e}")),
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("lights-off")
                            .small()
                            .label("All LEDs off")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.update_state(cx, |s, _| {
                                    s.settings.keyboard.effect = Effect::Off.key().to_string();
                                    s.sync_hive();
                                    s.save();
                                });
                            })),
                    )
                    .child(
                        Button::new("light-selected")
                            .small()
                            .label("Light selected LED")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let led = this.selected_key;
                                this.update_state(cx, move |s, _| {
                                    s.settings.keyboard.colors.fill([0, 0, 0]);
                                    if let Some(c) = s.settings.keyboard.colors.get_mut(led) {
                                        *c = [255, 255, 255];
                                    }
                                    s.settings.keyboard.effect = Effect::Static.key().to_string();
                                    s.sync_hive();
                                    s.save();
                                });
                            })),
                    ),
            )
            .child(
                v_flex()
                    .gap_1()
                    .pt_2()
                    .text_xs()
                    .text_color(muted)
                    .children(kb_note()),
            )
    }

    fn paint_stepper(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = h_flex().items_center().gap_2();
        for (channel, label) in [(0usize, "R"), (1, "G"), (2, "B")] {
            let value = self.paint[channel];
            row = row.child(
                h_flex()
                    .items_center()
                    .gap_1()
                    .child(div().text_xs().child(format!("{label}{value:03}")))
                    .child(
                        Button::new(SharedString::from(format!("paint-{label}-minus")))
                            .xsmall()
                            .label("-")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.paint[channel] = this.paint[channel].saturating_sub(16);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new(SharedString::from(format!("paint-{label}-plus")))
                            .xsmall()
                            .label("+")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.paint[channel] = this.paint[channel].saturating_add(16);
                                cx.notify();
                            })),
                    ),
            );
        }
        row
    }

    fn paint_key(&mut self, cx: &mut Context<Self>) {
        let led = self.selected_key;
        let color = self.paint;
        self.update_state(cx, move |s, _| {
            if let Some(c) = s.settings.keyboard.colors.get_mut(led) {
                *c = color;
            }
            s.sync_hive();
            s.save();
        });
    }
}

fn kb_note() -> Vec<&'static str> {
    vec![
        "The Hive 75 v2 firmware reverts to its built-in effect about a second after the last packet;",
        "the app keeps a background thread streaming the frame while it runs.",
    ]
}
