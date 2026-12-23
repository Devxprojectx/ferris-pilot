#![allow(dead_code)]
mod config;
mod overlay;
mod protocol;
mod target_lock;
mod tools;
mod transport;
mod windows;
use config::GithubConnection;
use eframe::egui::{self, Color32, RichText, TextEdit};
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
            &self.endpoint,
            (!self.pairing_code.is_empty()).then_some(self.pairing_code.as_str()),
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
            .trim_end_matches("/ws/client")
            .replace("wss://", "https://")
            .replace("ws://", "http://");
        let mut q = self
            .client
            .post(format!("{b}/api/pair"))
            .header("Accept", "application/json")
            .json(&serde_json::json!({"code":c.pairing_code}));
        if let Some(t) = self.keys.get("github").filter(|v| !v.is_empty()) {
            q = q.header("X-Github-Token", t);
        }
        match q.send() {
            Ok(r) if r.status().is_success() => match r.json::<serde_json::Value>() {
                Ok(v) if v.get("ok") == Some(&serde_json::Value::Bool(true)) => {
                    self.session_token = v["session_token"].as_str().unwrap_or_default().into();
                    self.connected = true;
                    self.status = "Connected and verified".into();
                    self.status_error = false
                }
                _ => {
                    self.status = "HTTP 200 but invalid pairing JSON".into();
                    self.status_error = true
                }
            },
            Ok(r) => {
                self.status = format!("HTTP {}: {}", r.status(), r.text().unwrap_or_default());
                self.status_error = true;
                self.connected = false
            }
            Err(e) => {
                self.status = format!("HTTP request failed: {e}");
                self.status_error = true;
                self.connected = false
            }
        }
    }
    fn base(&self) -> String {
        self.endpoint
            .trim_end_matches('/')
            .trim_end_matches("/ws/client")
            .replace("wss://", "https://")
            .replace("ws://", "http://")
    }

    fn send_chat(&mut self) {
        let m = self.input.trim().to_string();
        if m.is_empty() {
            return;
        }
        self.chat.push(ChatMessage {
            role: "user".into(),
            content: m.clone(),
        });
        self.input.clear();
        if self.mode_github && self.connected {
            let result = self
                .client
                .post(format!("{}/api/chat", self.base()))
                .header("Accept", "application/json")
                .json(
                    &serde_json::json!({"session_token":self.session_token,"message":m,"tools":[]}),
                )
                .send();
            match result {
                Ok(r) if r.status().is_success() => {
                    if let Ok(v) = r.json::<serde_json::Value>() {
                        self.chat.push(ChatMessage {
                            role: "assistant".into(),
                            content: v["reply"].as_str().unwrap_or("Empty reply").into(),
                        });
                    }
                }
                Ok(r) => {
                    self.status = format!("HTTP {}: {}", r.status(), r.text().unwrap_or_default());
                    self.status_error = true;
                }
                Err(e) => {
                    self.status = format!("HTTP request failed: {e}");
                    self.status_error = true;
                }
            }
        } else {
            self.chat.push(ChatMessage {
                role: "assistant".into(),
                content: format!("Local deterministic response: {m}"),
            });
        }
        let _ = save_config(self);
    }
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.heading("FerrisPilot");
        ui.horizontal(|ui| {
            ui.label(if self.connected { "●" } else { "○" });
            ui.colored_label(
                if self.connected {
                    Color32::GREEN
                } else {
                    Color32::YELLOW
                },
                if self.connected {
                    "Verified connection"
                } else {
                    "Not connected"
                },
            );
        });
        ui.separator();
        if ui.selectable_label(!self.mode_github, "Local").clicked() {
            self.mode_github = false;
        }
        if ui.selectable_label(self.mode_github, "GitHub").clicked() {
            self.mode_github = true;
        }
        ui.add_space(16.);
        if ui.button("＋ New chat").clicked() {
            self.chat.clear();
        }
        ui.separator();
        ui.label(RichText::new("Workspace").small().color(Color32::GRAY));
        ui.label("Current session");
        ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
            ui.small(windows::native_status());
        });
    }
    fn panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(if self.mode_github {
                "GitHub Mode"
            } else {
                "Local Mode"
            });
            if ui.button("Floating Pill").clicked() {
                self.status = windows::floating_pill();
            }
        });
        ui.separator();
        if self.mode_github {
            ui.horizontal(|ui| {
                ui.label("Portal URL");
                ui.text_edit_singleline(&mut self.endpoint);
                ui.label("Code");
                ui.add(TextEdit::singleline(&mut self.pairing_code).desired_width(90.));
                if ui.button("Connect").clicked() {
                    self.connect();
                }
            });
        }
        ui.add_space(8.);
        ui.horizontal(|ui| {
            for (i, n) in [
                "Chat",
                "Agent / API Keys",
                "MCP & Roblox Studio",
                "Settings",
            ]
            .iter()
            .enumerate()
            {
                if ui.selectable_label(self.tab == i, *n).clicked() {
                    self.tab = i;
                }
            }
        });
        ui.separator();
        match self.tab {
            0 => self.chat_tab(ui),
            1 => self.keys_tab(ui),
            2 => self.mcp_tab(ui),
            _ => {
                ui.label("Settings");
                ui.label("Configuration is stored locally; secrets are never logged.");
            }
        }
    }
    fn chat_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .max_height(390.)
            .show(ui, |ui| {
                for m in &self.chat {
                    ui.group(|ui| {
                        ui.label(RichText::new(&m.role).strong());
                        ui.label(&m.content);
                    });
                }
            });
        ui.add(
            TextEdit::multiline(&mut self.input)
                .desired_rows(3)
                .hint_text("Message FerrisPilot…"),
        );
        ui.horizontal(|ui| {
            if ui.button("Send").clicked() {
                self.send_chat();
            }
            ui.checkbox(&mut self.capture, "Capture Screen");
            ui.checkbox(&mut self.voice, "Voice Mic");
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
                    Color32::RED
                } else {
                    Color32::GRAY
                },
                &self.status,
            );
        }
    }
    fn keys_tab(&mut self, ui: &mut egui::Ui) {
        ui.label("Provider API keys (masked and stored locally)");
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
                    TextEdit::singleline(v).password(!n.ends_with("url") && !n.ends_with("model")),
                );
            });
        }
        if ui.button("Save Keys").clicked() {
            self.status = save_config(self)
                .map(|_| "Keys saved locally".into())
                .unwrap_or_else(|e| e);
            self.status_error = false;
        }
    }
    fn mcp_tab(&mut self, ui: &mut egui::Ui) {
        if ui.button("Connect Roblox Studio").clicked() {
            self.mcp_status = windows::connect_roblox_mcp();
        }
        ui.label(&self.mcp_status);
        ui.separator();
        ui.label("Custom MCP");
        ui.label("Active tools: none");
    }
}
impl eframe::App for FerrisPilotApp {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .default_width(220.)
            .show(ctx, |ui| self.sidebar(ui));
        egui::CentralPanel::default().show(ctx, |ui| self.panel(ui));
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "FerrisPilot",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1100., 720.]),
            ..Default::default()
        },
        Box::new(|_| Ok(Box::new(FerrisPilotApp::default()))),
    )
}
