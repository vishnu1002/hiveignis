//! Settings and the HID diagnostics console.

use super::Workspace;
use crate::devices::{hive, ignis};
use crate::settings::{Backdrop, Settings};
use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        group_box::{GroupBox, GroupBoxVariants as _},
        h_flex,
        scroll::ScrollableElement as _,
        switch::Switch,
        v_flex, ActiveTheme as _, Sizable as _,
    },
    *,
};
use std::process::Command;

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "HiveIgnis";

fn set_run_at_login(enable: bool) -> Result<(), String> {
    let mut cmd = Command::new("reg");
    if enable {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        cmd.args([
            "add",
            RUN_KEY,
            "/v",
            RUN_VALUE,
            "/t",
            "REG_SZ",
            "/d",
            &format!("\"{}\"", exe.display()),
            "/f",
        ]);
    } else {
        cmd.args(["delete", RUN_KEY, "/v", RUN_VALUE, "/f"]);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() || !enable {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

impl Workspace {
    pub fn view_settings(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let (settings, muted, battery) = {
            let s = self.state.read(cx);
            (s.settings.clone(), cx.theme().muted_foreground, s.battery)
        };

        let mut backdrops = h_flex().gap_1();
        for backdrop in [Backdrop::Solid, Backdrop::Mica, Backdrop::MicaAlt] {
            let selected = settings.app.backdrop == backdrop;
            let mut button =
                Button::new(SharedString::from(format!("backdrop-{}", backdrop.label())))
                    .small()
                    .label(backdrop.label());
            if selected {
                button = button.primary();
            }
            backdrops =
                backdrops.child(button.on_click(cx.listener(move |this, _, window, cx| {
                    window.set_background_appearance(backdrop.appearance());
                    this.update_state(cx, move |s, _| {
                        s.settings.app.backdrop = backdrop;
                        s.save();
                    });
                })));
        }

        v_flex()
            .gap_4()
            .max_w(px(720.))
            .child(
                GroupBox::new()
                    .fill()
                    .title("Startup")
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .py_1()
                            .child(
                                v_flex()
                                    .child(div().text_sm().child("Run at Windows login"))
                                    .child(div().text_xs().text_color(muted).child(
                                        "Adds the app to your user Run key. No administrator rights needed.",
                                    )),
                            )
                            .child(
                                Switch::new("run-at-login")
                                    .checked(settings.app.run_at_login)
                                    .on_change(cx.listener(|this, on, _, cx| {
                                        let on = *on;
                                        let result = set_run_at_login(on);
                                        this.update_state(cx, move |s, _| {
                                            match result {
                                                Ok(()) => {
                                                    s.settings.app.run_at_login = on;
                                                    s.status = if on {
                                                        "Enabled start at login".into()
                                                    } else {
                                                        "Disabled start at login".into()
                                                    };
                                                    s.save();
                                                }
                                                Err(e) => s.status = format!("Startup change failed: {e}"),
                                            }
                                        });
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .py_1()
                            .child(
                                v_flex()
                                    .child(div().text_sm().child("Start minimized to tray"))
                                    .child(div().text_xs().text_color(muted).child(
                                        "Open without showing the window; use the tray icon to open it.",
                                    )),
                            )
                            .child(
                                Switch::new("start-minimized")
                                    .checked(settings.app.start_minimized)
                                    .on_change(cx.listener(|this, on, _, cx| {
                                        let on = *on;
                                        this.update_state(cx, move |s, _| {
                                            s.settings.app.start_minimized = on;
                                            s.save();
                                        });
                                    })),
                            ),
                    )
                    .footer("The tray icon starts with the app; close the window to keep running in the background."),
            )
            .child(
                GroupBox::new()
                    .fill()
                    .title("Appearance")
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .py_1()
                            .child(div().text_sm().child("Window backdrop"))
                            .child(backdrops),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("Mica and Mica Alt need Windows 11 22H2 or newer."),
                    ),
            )
            .child(
                GroupBox::new()
                    .fill()
                    .title("Notifications")
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .py_1()
                            .child(div().text_sm().child("Low mouse battery alert"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child("Below 20% · re-arms above 25%"),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .py_1()
                            .child(div().text_sm().child("Current Ignis battery"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(
                                        battery
                                            .map(|p| format!("{p}%"))
                                            .unwrap_or_else(|| "not read yet".into()),
                                    ),
                            ),
                    )
                    .child(
                        h_flex().justify_end().child(
                            Button::new("test-notification")
                                .small()
                                .label("Send test notification")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    crate::tray::notify(
                                        "Ignis battery low",
                                        "This is a test notification from HiveIgnis.",
                                    );
                                    this.update_state(cx, |s, _| {
                                        s.status = "Test notification sent".into();
                                    });
                                })),
                        ),
                    ),
            )
            .child(
                GroupBox::new()
                    .fill()
                    .title("Configuration")
                    .child(
                        v_flex()
                            .gap_1()
                            .child(div().text_sm().child("Settings file"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(crate::settings::config_path().display().to_string()),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .pt_2()
                            .child(
                                Button::new("save-settings")
                                    .small()
                                    .primary()
                                    .label("Save now")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.update_state(cx, |s, _| {
                                            s.save();
                                            s.status = "Settings saved".into();
                                        });
                                    })),
                            )
                            .child(
                                Button::new("reload-settings")
                                    .small()
                                    .label("Reload from disk")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.update_state(cx, |s, _| {
                                            s.settings = Settings::load();
                                            s.settings.keyboard.ensure_len();
                                            s.sync_hive();
                                            s.status = "Settings reloaded".into();
                                        });
                                    })),
                            )
                            .child(
                                Button::new("reset-settings")
                                    .small()
                                    .danger()
                                    .label("Reset everything")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.update_state(cx, |s, _| {
                                            s.settings = Settings::default();
                                            s.settings.keyboard.ensure_len();
                                            s.sync_hive();
                                            s.save();
                                            s.status = "Settings reset to defaults".into();
                                        });
                                    })),
                            ),
                    ),
            )
            .child(
                GroupBox::new()
                    .fill()
                    .title("About")
                    .child(div().text_sm().child("HiveIgnis v0.1.0"))
                    .child(div().text_xs().text_color(muted).child(
                        "A tray utility for the Cosmic Byte Ignis mouse and the Kreo Hive 75 v2 keyboard, built with GPUI and GPUI Kit.",
                    ))
                    .child(div().text_xs().text_color(muted).child(
                        "Mouse protocol recovered from Cosmic Byte Orbit; keyboard lighting from the SinoWealth 010C direct-mode protocol.",
                    )),
            )
    }

    pub fn view_diagnostics(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let log = self.log.clone();

        v_flex()
            .gap_4()
            .max_w(px(900.))
            .child(
                GroupBox::new()
                    .fill()
                    .title("HID inventory")
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("list-hid")
                                    .small()
                                    .label("List matching interfaces")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        match hidapi::HidApi::new() {
                                            Ok(api) => {
                                                let mut n = 0;
                                                for d in api.device_list() {
                                                    let vid = d.vendor_id();
                                                    if !matches!(vid, 0x248A | 0x249A | 0x258A) {
                                                        continue;
                                                    }
                                                    n += 1;
                                                    this.push_log(format!(
                                                        "{:04X}:{:04X} usage {:04X}:{:04X} iface {} {:?}",
                                                        vid,
                                                        d.product_id(),
                                                        d.usage_page(),
                                                        d.usage(),
                                                        d.interface_number(),
                                                        d.product_string().unwrap_or("?")
                                                    ));
                                                }
                                                this.push_log(format!("{n} matching interface(s)"));
                                            }
                                            Err(e) => this.push_log(format!("HID init failed: {e}")),
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("clear-log")
                                    .small()
                                    .label("Clear log")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.log.clear();
                                        cx.notify();
                                    })),
                            ),
                    )
                    .footer("Uses the hidapi enumeration, the same path the app uses to talk to both devices."),
            )
            .child(
                GroupBox::new()
                    .fill()
                    .title("Mouse probes")
                    .child(
                        h_flex()
                            .gap_2()
                            .child(self.probe_button("Read page 2", 2, cx))
                            .child(self.probe_button("Read page 3", 3, cx))
                            .child(self.probe_button("Read page 4", 4, cx))
                            .child(
                                Button::new("ignis-factory-dpi")
                                    .small()
                                    .label("Factory DPI")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.update_state(cx, |s, _| {
                                            s.settings.mouse = crate::settings::MouseSettings::default();
                                            s.save();
                                            s.apply_mouse();
                                        });
                                    })),
                            ),
                    )
                    .footer("Read replies are best effort: the Ignis firmware does not document its reply layout."),
            )
            .child(
                GroupBox::new()
                    .fill()
                    .title("Keyboard probes")
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new("diag-read-kb")
                                    .small()
                                    .label("Read lighting frame")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        match hive::read_frame() {
                                            Ok(frame) => this.push_log(format!(
                                                "keyboard frame: {} bytes, header {:02X?}",
                                                frame.len(),
                                                &frame[..frame.len().min(12)]
                                            )),
                                            Err(e) => this.push_log(format!("keyboard read failed: {e}")),
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("diag-kb-off")
                                    .small()
                                    .label("Lighting off")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.update_state(cx, |s, _| {
                                            s.settings.keyboard.effect = "off".into();
                                            s.sync_hive();
                                            s.save();
                                        });
                                    })),
                            ),
                    )
                    .footer("The keyboard exposes the lighting buffer as feature report 6 (520 bytes)."),
            )
            .child(
                GroupBox::new()
                    .fill()
                    .title("Log")
                    .child(
                        div()
                            .h(px(220.))
                            .overflow_y_scrollbar()
                            .font_family("Consolas")
                            .text_xs()
                            .text_color(muted)
                            .children(
                                log.iter()
                                    .rev()
                                    .take(60)
                                    .map(|line| div().child(line.clone())),
                            ),
                    ),
            )
    }

    fn probe_button(
        &self,
        label: &'static str,
        page: u8,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        Button::new(SharedString::from(format!("probe-{page}")))
            .small()
            .label(label)
            .on_click(cx.listener(move |this, _, _, cx| {
                match ignis::raw_read_page(page) {
                    Ok(Some(reply)) => this.push_log(format!("page {page}: {:02X?}", reply)),
                    Ok(None) => this.push_log(format!("page {page}: no reply")),
                    Err(e) => this.push_log(format!("page {page} failed: {e}")),
                }
                cx.notify();
            }))
    }

    pub fn view_about(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .gap_3()
            .child(
                GroupBox::new()
                    .fill()
                    .title("HiveIgnis")
                    .child(div().text_sm().child(format!("Version {}", env!("CARGO_PKG_VERSION"))))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("A tray utility for the Cosmic Byte Ignis mouse and the Kreo Hive 75 v2 keyboard, built with GPUI and GPUI Kit."),
                    ),
            )
            .child(
                GroupBox::new()
                    .fill()
                    .title("Hardware")
                    .child(div().text_xs().child("Cosmic Byte Ignis · 248A/249A · HID FF01/10"))
                    .child(div().text_xs().child("Kreo Hive 75 v2 · 258A:010C · HID FF00"))
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("Bluetooth is play-only; configuration uses USB or the 2.4 GHz dongle."),
                    ),
            )
            .child(
                GroupBox::new()
                    .fill()
                    .title("Credits")
                    .child(div().text_xs().child("GPUI and GPUI Kit (Zed Industries, Longbridge)"))
                    .child(div().text_xs().child("OpenRGB SinoWealth 010C lighting protocol (GPL-2.0-or-later)"))
                    .child(div().text_xs().child("Cosmic Byte Orbit protocol documentation")),
            )
    }
}
