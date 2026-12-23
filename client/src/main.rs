#![allow(dead_code)]
mod config;
mod overlay;
mod protocol;
mod target_lock;
mod tools;
mod transport;
mod windows;

use config::GithubConnection;
use eframe::egui::{self, Color32, Frame, Margin, RichText, Rounding, Stroke, TextEdit, Visuals};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf};
use target_lock::TargetLock;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ChatMessage {
    role: String,
    content: String,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct StoredConfig {
    keys: BTreeMap<String, String>,
    chat: Vec<ChatMessage>,
}
struct FerrisPilotApp {
    mode_github: bool,
    connected: bool,
    endpoint: String,
    pairing_code: String,
    session_token: String,
    status: String,
    status_error: bool,
    input: String,
    chat: Vec<ChatMessage>,
    keys: BTreeMap<String, String>,
    tab: usize,
    capture: bool,
    voice: bool,
    mcp_status: String,
    lock: TargetLock,
    client: Client,
}
fn config_path() -> PathBuf {
    #[cfg(windows)]
    {
        return std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("%APPDATA%"))
            .join("FerrisPilot")
            .join("config.json");
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/tmp/ferrispilot/config.json")
    }
}
fn load_config() -> StoredConfig {
    fs::read(config_path())
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default()
}
fn save_config(a: &FerrisPilotApp) -> Result<(), String> {
    let p = config_path();
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    fs::write(
        p,
        serde_json::to_vec_pretty(&StoredConfig {
            keys: a.keys.clone(),
            chat: a.chat.clone(),
        })
        .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}
impl Default for FerrisPilotApp {
    fn default() -> Self {
        let s = load_config();
        Self {
            mode_github: true,
            connected: false,
            endpoint: String::new(),
            pairing_code: String::new(),
            session_token: String::new(),
            status: windows::native_status().into(),
            status_error: false,
            input: String::new(),
            chat: s.chat,
            keys: s.keys,
            tab: 0,
            capture: false,
            voice: false,
            mcp_status: "Not connected".into(),
            lock: TargetLock::default(),
            client: Client::new(),
        }
    }
}
impl FerrisPilotApp {
    fn connect(&mut self) {
        let result = GithubConnection::parse(
            self.endpoint.trim(),
            (!self.pairing_code.is_empty()).then_some(self.pairing_code.trim()),
        );
        let c = match result {
            Ok(c) => c,
            Err(e) => {
                self.status = e;
                self.status_error = true;
                return;
            }
        };
        let b = c
            .endpoint
            .trim()
            .trim_end_matches('/')
            .trim_end_matches("/ws/client")
            .replace("wss://", "https://")
            .replace("ws://", "http://")
            .trim_end_matches('/')
            .to_owned();
        let mut q = self
            .client
            .post(format!("{b}/api/pair"))
            .header("Accept", "application/json")
            .json(&serde_json::json!({"code": c.pairing_code}));
        if let Some(t) = self.keys.get("github").filter(|v| !v.is_empty()) {
            q = q.header("X-Github-Token", t);
        }
        match q.send() {
            Ok(r) if r.status().is_success() => match r.json::<serde_json::Value>() {
                Ok(v) if v.get("ok") == Some(&serde_json::Value::Bool(true)) => {
                    self.session_token = v["session_token"].as_str().unwrap_or_default().into();
                    self.connected = true;
                    self.status = "Connected and verified".into();
                    self.status_error = false;
                }
                _ => {
                    self.status = "HTTP 200 but invalid pairing JSON".into();
                    self.status_error = true;
                }
            },
            Ok(r) => {
                let status = r.status();
                let body = r.text().unwrap_or_default();
                self.status = if status.as_u16() == 401
                    && (!body.trim_start().starts_with('{') || body.contains("<html"))
                {
                    "GitHub Proxy 401: In your Codespace Ports tab, right-click port 8080 -> Port Visibility -> Public".into()
                } else if status.as_u16() == 401 {
                    serde_json::from_str::<serde_json::Value>(&body)
                        .ok()
                        .and_then(|v| v["detail"].as_str().map(str::to_owned))
                        .unwrap_or_else(|| format!("HTTP 401: {body}"))
                } else {
                    format!("HTTP {status}: {body}")
                };
                self.status_error = true;
                self.connected = false;
            }
            Err(e) => {
                self.status = format!("HTTP request failed: {e}");
                self.status_error = true;
                self.connected = false;
            }
        }
    }
    fn base(&self) -> String {
        self.endpoint
            .trim()
            .trim_end_matches('/')
            .trim_end_matches("/ws/client")
            .replace("wss://", "https://")
            .replace("ws://", "http://")
            .trim_end_matches('/')
            .to_owned()
    }
    fn send_chat(&mut self) {
        let m = self.input.trim().to_owned();
        if m.is_empty() {
            return;
        }
        self.chat.push(ChatMessage {
            role: "user".into(),
            content: m.clone(),
        });
        self.input.clear();
        if self.mode_github && self.connected {
            match self.client.post(format!("{}/api/chat", self.base())).header("Accept", "application/json").json(&serde_json::json!({"session_token": self.session_token, "message": m, "tools": []})).send() {
                Ok(r) if r.status().is_success() => if let Ok(v) = r.json::<serde_json::Value>() { self.chat.push(ChatMessage { role: "assistant".into(), content: v["reply"].as_str().unwrap_or("Empty reply").into() }); },
                Ok(r) => { let status = r.status(); let body = r.text().unwrap_or_default(); self.status = format!("Chat request failed ({status}): {body}"); self.status_error = true; },
                Err(e) => { self.status = format!("HTTP request failed: {e}"); self.status_error = true; }
            }
        } else {
            self.chat.push(ChatMessage {
                role: "assistant".into(),
                content: format!("Local deterministic response: {m}"),
            });
        }
        let _ = save_config(self);
    }
    fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) {
        Frame::none()
            .fill(Color32::from_rgb(22, 27, 39))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(48, 58, 78)))
            .rounding(Rounding::same(12.0))
            .inner_margin(Margin::same(16.0))
            .show(ui, add);
    }
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.);
        ui.heading(RichText::new("◈ FerrisPilot").color(Color32::from_rgb(226, 232, 240)));
        ui.horizontal(|ui| {
            ui.colored_label(
                if self.connected {
                    Color32::from_rgb(52, 211, 153)
                } else {
                    Color32::from_rgb(251, 191, 36)
                },
                "●",
            );
            ui.label(if self.connected {
                "Live · verified"
            } else {
                "Offline · ready"
            });
        });
        ui.add_space(14.);
        ui.horizontal(|ui| {
            if ui.selectable_label(!self.mode_github, "Local").clicked() {
                self.mode_github = false;
            }
            if ui.selectable_label(self.mode_github, "GitHub").clicked() {
                self.mode_github = true;
            }
        });
        ui.add_space(18.);
        if ui.button("＋  New Chat").clicked() {
            self.chat.clear();
            let _ = save_config(self);
            self.status = "New chat started".into();
            self.status_error = false;
        }
        ui.separator();
        ui.label(RichText::new("HISTORY").small().color(Color32::GRAY));
        ui.label(if self.chat.is_empty() {
            "No messages yet"
        } else {
            "Current session"
        });
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.small(windows::native_status());
        });
    }
    fn top_nav(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for (i, n) in ["Chat", "API Keys", "MCP & Roblox", "Settings"]
                .iter()
                .enumerate()
            {
                if ui.selectable_label(self.tab == i, *n).clicked() {
                    self.tab = i;
                }
            }
        });
    }
    fn connection_card(&mut self, ui: &mut egui::Ui) {
        if self.connected {
            Self::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(Color32::from_rgb(52, 211, 153), "●");
                    ui.strong("Connected to GitHub Codespace");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.small("HTTP pairing verified");
                    });
                });
            });
            return;
        }
        Self::card(ui, |ui| {
            ui.label(RichText::new("Connect a Codespace").strong());
            ui.add_space(6.);
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.endpoint)
                        .hint_text("https://forwarded-8080-url")
                        .desired_width(330.),
                );
                ui.add(
                    TextEdit::singleline(&mut self.pairing_code)
                        .hint_text("6-char code")
                        .desired_width(110.0),
                );
                if ui.button("Connect").clicked() {
                    self.connect();
                }
            });
        });
    }
    fn chat_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("messages")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.chat.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Start a conversation with FerrisPilot")
                                .color(Color32::GRAY),
                        );
                    });
                }
                for m in &self.chat {
                    Self::card(ui, |ui| {
                        ui.label(RichText::new(&m.role).small().strong().color(
                            if m.role == "user" {
                                Color32::from_rgb(147, 197, 253)
                            } else {
                                Color32::from_rgb(52, 211, 153)
                            },
                        ));
                        ui.label(&m.content);
                    });
                    ui.add_space(8.);
                }
            });
        ui.add_space(8.);
        Self::card(ui, |ui| {
            ui.add(
                TextEdit::multiline(&mut self.input)
                    .desired_rows(2)
                    .hint_text("Message FerrisPilot…"),
            );
            ui.horizontal(|ui| {
                if ui.button("Send  ↵").clicked() {
                    self.send_chat();
                }
                ui.checkbox(&mut self.capture, "Capture");
                ui.checkbox(&mut self.voice, "Voice");
            });
        });
        if self.capture {
            ui.small(windows::capture_status());
        }
        if self.voice {
            ui.small("Voice microphone requires the Windows native hook.");
        }
        if !self.status.is_empty() {
            ui.colored_label(
                if self.status_error {
                    Color32::from_rgb(248, 113, 113)
                } else {
                    Color32::GRAY
                },
                &self.status,
            );
        }
    }
    fn keys_tab(&mut self, ui: &mut egui::Ui) {
        Self::card(ui, |ui| {
            ui.label(RichText::new("Provider keys").strong());
            ui.small("Stored locally and never logged.");
            for n in [
                "openai",
                "anthropic",
                "google",
                "github",
                "custom_url",
                "custom_key",
                "custom_model",
            ] {
                let v = self.keys.entry(n.into()).or_default();
                ui.horizontal(|ui| {
                    ui.label(n);
                    ui.add(
                        TextEdit::singleline(v)
                            .password(!n.ends_with("url") && !n.ends_with("model")),
                    );
                });
            }
            if ui.button("Save Keys").clicked() {
                self.status = save_config(self)
                    .map(|_| "Keys saved locally".into())
                    .unwrap_or_else(|e| e);
                self.status_error = false;
            }
        });
    }
    fn mcp_tab(&mut self, ui: &mut egui::Ui) {
        Self::card(ui, |ui| {
            ui.label(RichText::new("MCP & Roblox Studio").strong());
            if ui.button("Connect Roblox Studio").clicked() {
                self.mcp_status = windows::connect_roblox_mcp();
            }
            ui.label(&self.mcp_status);
            ui.separator();
            ui.label("Custom MCP");
            ui.small("Active tools: none");
        });
    }
    fn settings_tab(&mut self, ui: &mut egui::Ui) {
        Self::card(ui, |ui| {
            ui.label(RichText::new("Settings").strong());
            ui.label("Configuration is stored locally; secrets are never logged.");
            ui.small("Windows-only capture, voice, overlays, and Roblox integrations remain unavailable on Linux.");
        });
    }
}
impl eframe::App for FerrisPilotApp {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .default_width(240.)
            .frame(
                Frame::none()
                    .fill(Color32::from_rgb(13, 17, 27))
                    .inner_margin(Margin::same(18.0)),
            )
            .show(ctx, |ui| self.sidebar(ui));
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(Color32::from_rgb(8, 11, 18))
                    .inner_margin(Margin::same(24.0)),
            )
            .show(ctx, |ui| {
                self.connection_card(ui);
                ui.add_space(18.);
                self.top_nav(ui);
                ui.separator();
                match self.tab {
                    0 => self.chat_tab(ui),
                    1 => self.keys_tab(ui),
                    2 => self.mcp_tab(ui),
                    _ => self.settings_tab(ui),
                }
            });
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "FerrisPilot",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1120., 740.]),
            ..Default::default()
        },
        Box::new(|cc| {
            let mut visuals = Visuals::dark();
            visuals.window_fill = Color32::from_rgb(8, 11, 18);
            visuals.panel_fill = Color32::from_rgb(13, 17, 27);
            visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(22, 27, 39);
            cc.egui_ctx.set_visuals(visuals);
            Ok(Box::new(FerrisPilotApp::default()))
        }),
    )
}
