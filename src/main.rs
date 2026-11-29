use iced::widget::{
    button, column, container, horizontal_space, pick_list, row, text, text_input,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Shadow, Task, Theme, Vector};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, process::Command};

const LANGS: &[&str] = &["ja_JP.UTF-8", "en_US.UTF-8"];
const LAYOUTS: &[&str] = &["jp", "us", "uk", "de", "fr"];
const ZONES: &[&str] = &["Asia/Tokyo", "UTC", "Europe/London", "America/New_York"];
const LAST_STEP: usize = 4;

// Myou+2 の配色
const BG: u32 = 0xf8f9fa;
const CARD: u32 = 0xffffff;
const TEXT: u32 = 0x1f1f1f;
const MUTED: u32 = 0x5f6368;
const ACCENT: u32 = 0x0b57d0;
const ACCENT_HOVER: u32 = 0x0842a8;
const TONAL: u32 = 0xd3e3fd;
const TONAL_HOVER: u32 = 0xc2d7fb;
const TONAL_TEXT: u32 = 0x041e49;
const DIVIDER: u32 = 0xdadce0;
const DANGER: u32 = 0xb3261e;

fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// ---- スタイル ----

fn page_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(rgb(BG))),
        text_color: Some(rgb(TEXT)),
        ..Default::default()
    }
}

// M2 風の影 + M3 風の角丸カード
fn card_style(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(rgb(CARD))),
        border: Border {
            radius: 24.0.into(),
            ..Default::default()
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.10),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 16.0,
        },
        ..Default::default()
    }
}

// 次へ・完了（塗りつぶし、カプセル型）
fn accent_button(_: &Theme, status: button::Status) -> button::Style {
    let bg = match status {
        button::Status::Hovered | button::Status::Pressed => ACCENT_HOVER,
        button::Status::Disabled => DIVIDER,
        _ => ACCENT,
    };
    button::Style {
        background: Some(Background::Color(rgb(bg))),
        text_color: rgb(0xffffff),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

// 戻る（トーナル、カプセル型）
fn tonal_button(_: &Theme, status: button::Status) -> button::Style {
    let (bg, text_color) = match status {
        button::Status::Hovered | button::Status::Pressed => (TONAL_HOVER, rgb(TONAL_TEXT)),
        button::Status::Disabled => (BG, rgb(DIVIDER)),
        _ => (TONAL, rgb(TONAL_TEXT)),
    };
    button::Style {
        background: Some(Background::Color(rgb(bg))),
        text_color,
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn field_input(_: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused => rgb(ACCENT),
        _ => rgb(DIVIDER),
    };
    text_input::Style {
        background: Background::Color(rgb(CARD)),
        border: Border {
            radius: 12.0.into(),
            width: 1.0,
            color: border_color,
        },
        icon: rgb(MUTED),
        placeholder: rgb(MUTED),
        value: rgb(TEXT),
        selection: rgb(TONAL),
    }
}

// ---- 設定ファイル ----

#[derive(Serialize, Deserialize, Default)]
struct SetupFile {
    language: String,
    keymap: String,
    timezone: String,
    done: bool,
}

fn config_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config/aurore")
}

// ライブ環境（archiso）では初期設定を出さない
fn is_live() -> bool {
    if std::path::Path::new("/run/archiso").exists() {
        return true;
    }
    fs::read_to_string("/proc/cmdline")
        .map(|s| s.contains("archisobasedir="))
        .unwrap_or(false)
}

fn already_done() -> bool {
    fs::read_to_string(config_dir().join("setup.toml"))
        .ok()
        .and_then(|s| toml::from_str::<SetupFile>(&s).ok())
        .map(|s| s.done)
        .unwrap_or(false)
}

fn network_state() -> String {
    Command::new("nmcli")
        .args(["-t", "-f", "STATE", "general"])
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "不明".into())
}

fn owned(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

// ---- アプリ ----

#[derive(Debug, Clone)]
enum Msg {
    Next,
    Back,
    PickLang(String),
    PickKeymap(String),
    PickZone(String),
    Lat(String),
    Lon(String),
    OpenNetwork,
    RefreshNetwork,
}

struct App {
    step: usize,
    lang: String,
    keymap: String,
    zone: String,
    lat: String,
    lon: String,
    network: String,
    status: String,
}

impl App {
    fn new() -> Self {
        Self {
            step: 0,
            lang: LANGS[0].into(),
            keymap: LAYOUTS[0].into(),
            zone: ZONES[0].into(),
            lat: "35.6895".into(),
            lon: "139.6917".into(),
            network: network_state(),
            status: String::new(),
        }
    }

    fn theme(&self) -> Theme {
        Theme::custom(
            "Myou+2".to_string(),
            iced::theme::Palette {
                background: rgb(BG),
                text: rgb(TEXT),
                primary: rgb(ACCENT),
                success: rgb(ACCENT),
                danger: rgb(DANGER),
            },
        )
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Next => {
                if self.step < LAST_STEP {
                    self.step += 1;
                } else {
                    return self.finish();
                }
            }
            Msg::Back => self.step = self.step.saturating_sub(1),
            Msg::PickLang(v) => self.lang = v,
            Msg::PickKeymap(v) => self.keymap = v,
            Msg::PickZone(v) => self.zone = v,
            Msg::Lat(v) => self.lat = v,
            Msg::Lon(v) => self.lon = v,
            Msg::OpenNetwork => {
                let _ = Command::new("nm-connection-editor").spawn();
            }
            Msg::RefreshNetwork => self.network = network_state(),
        }
        Task::none()
    }

    fn finish(&mut self) -> Task<Msg> {
        let (Ok(lat), Ok(lon)) = (self.lat.parse::<f64>(), self.lon.parse::<f64>()) else {
            self.status = "座標は数値で入力してください".into();
            return Task::none();
        };

        // 天気の座標は aurore.toml に書く（aurore-de が読み直す）
        let toml_path = config_dir().join("aurore.toml");
        let mut table: toml::Table = fs::read_to_string(&toml_path)
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or_default();
        table.insert("lat".into(), toml::Value::Float(lat));
        table.insert("lon".into(), toml::Value::Float(lon));

        let setup = SetupFile {
            language: self.lang.clone(),
            keymap: self.keymap.clone(),
            timezone: self.zone.clone(),
            done: true,
        };

        let result = fs::create_dir_all(config_dir())
            .and_then(|_| {
                fs::write(
                    config_dir().join("setup.toml"),
                    toml::to_string(&setup).unwrap_or_default(),
                )
            })
            .and_then(|_| fs::write(&toml_path, toml::to_string(&table).unwrap_or_default()));

        match result {
            Ok(()) => {
                // システム設定は polkit 経由で変更する。失敗しても保存済みの設定は残る
                let _ = Command::new("pkexec")
                    .args(["localectl", "set-x11-keymap", &self.keymap])
                    .status();
                let _ = Command::new("pkexec")
                    .args(["timedatectl", "set-timezone", &self.zone])
                    .status();
                iced::window::get_latest().and_then(|id| match id {
                    Some(id) => iced::window::close(id),
                    None => Task::none(),
                })
            }
            Err(e) => {
                self.status = format!("保存に失敗: {e}");
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Msg> {
        let (title, body): (&str, Element<'_, Msg>) = match self.step {
            0 => (
                "言語",
                pick_list(owned(LANGS), Some(self.lang.clone()), Msg::PickLang).into(),
            ),
            1 => (
                "キーボード",
                pick_list(owned(LAYOUTS), Some(self.keymap.clone()), Msg::PickKeymap).into(),
            ),
            2 => (
                "タイムゾーン",
                pick_list(owned(ZONES), Some(self.zone.clone()), Msg::PickZone).into(),
            ),
            3 => (
                "ネットワーク",
                column![
                    text(format!("状態: {}", self.network)).color(rgb(MUTED)),
                    row![
                        button(text("ネットワークを設定").size(14))
                            .on_press(Msg::OpenNetwork)
                            .style(tonal_button),
                        button(text("状態を更新").size(14))
                            .on_press(Msg::RefreshNetwork)
                            .style(tonal_button),
                    ]
                    .spacing(12),
                ]
                .spacing(16)
                .into(),
            ),
            _ => (
                "天気の座標",
                column![
                    text("天気の取得に使う緯度と経度です。")
                        .size(13)
                        .color(rgb(MUTED)),
                    text_input("緯度", &self.lat)
                        .on_input(Msg::Lat)
                        .padding(12)
                        .style(field_input),
                    text_input("経度", &self.lon)
                        .on_input(Msg::Lon)
                        .padding(12)
                        .style(field_input),
                ]
                .spacing(12)
                .into(),
            ),
        };

        let card = container(
            column![
                text(format!("初期設定 {} / {}", self.step + 1, LAST_STEP + 1))
                    .size(13)
                    .color(rgb(MUTED)),
                text(title).size(22),
                body,
                text(self.status.as_str()).size(13).color(rgb(DANGER)),
                row![
                    button(text("戻る").size(14))
                        .on_press_maybe((self.step > 0).then_some(Msg::Back))
                        .padding([10.0, 22.0])
                        .style(tonal_button),
                    horizontal_space(),
                    button(
                        text(if self.step == LAST_STEP { "完了" } else { "次へ" }).size(14)
                    )
                    .on_press(Msg::Next)
                    .padding([10.0, 26.0])
                    .style(accent_button),
                ]
                .align_y(Alignment::Center),
            ]
            .spacing(20),
        )
        .padding(32)
        .width(Length::Fill)
        .style(card_style);

        container(card)
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(page_style)
            .into()
    }
}

fn main() -> iced::Result {
    if is_live() || already_done() {
        return Ok(());
    }
    iced::application("Aurore 初期設定", App::update, App::view)
        .theme(App::theme)
        .window_size(iced::Size::new(560.0, 420.0))
        .run_with(|| (App::new(), Task::none()))
}
