use iced::widget::{button, column, container, pick_list, row, text, text_input};
use iced::{Alignment, Element, Length, Task, Theme};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, process::Command};

const LANGS: &[&str] = &["ja_JP.UTF-8", "en_US.UTF-8"];
const LAYOUTS: &[&str] = &["jp", "us", "uk", "de", "fr"];
const ZONES: &[&str] = &["Asia/Tokyo", "UTC", "Europe/London", "America/New_York"];
const LAST_STEP: usize = 4;

fn config_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config/aurore")
}

#[derive(Serialize, Deserialize, Default)]
struct SetupFile {
    language: String,
    keymap: String,
    timezone: String,
    done: bool,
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
        let path = config_dir().join("aurore.toml");
        let mut table: toml::Table = fs::read_to_string(&path)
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
            .and_then(|_| {
                fs::write(&path, toml::to_string(&table).unwrap_or_default())
            });

        match result {
            Ok(()) => {
                // システム設定は polkit 経由で変更する。失敗しても初期設定は完了扱い
                let _ = Command::new("pkexec")
                    .args(["localectl", "set-x11-keymap", &self.keymap])
                    .status();
                let _ = Command::new("pkexec")
                    .args(["timedatectl", "set-timezone", &self.zone])
                    .status();
                iced::window::get_latest().and_then(iced::window::close)
            }
            Err(e) => {
                self.status = format!("保存に失敗: {e}");
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Msg> {
        let body: Element<'_, Msg> = match self.step {
            0 => column![
                text("言語").size(20),
                pick_list(owned(LANGS), Some(self.lang.clone()), Msg::PickLang),
            ]
            .spacing(12)
            .into(),
            1 => column![
                text("キーボード").size(20),
                pick_list(owned(LAYOUTS), Some(self.keymap.clone()), Msg::PickKeymap),
            ]
            .spacing(12)
            .into(),
            2 => column![
                text("タイムゾーン").size(20),
                pick_list(owned(ZONES), Some(self.zone.clone()), Msg::PickZone),
            ]
            .spacing(12)
            .into(),
            3 => column![
                text("ネットワーク").size(20),
                text(format!("状態: {}", self.network)),
                row![
                    button("ネットワークを設定").on_press(Msg::OpenNetwork),
                    button("状態を更新").on_press(Msg::RefreshNetwork),
                ]
                .spacing(12),
            ]
            .spacing(12)
            .into(),
            _ => column![
                text("天気の座標").size(20),
                text("天気の取得に使う緯度と経度です。").size(13),
                text_input("緯度", &self.lat).on_input(Msg::Lat),
                text_input("経度", &self.lon).on_input(Msg::Lon),
            ]
            .spacing(12)
            .into(),
        };

        let nav = row![
            button("戻る").on_press_maybe((self.step > 0).then_some(Msg::Back)),
            iced::widget::horizontal_space(),
            button(if self.step == LAST_STEP { "完了" } else { "次へ" }).on_press(Msg::Next),
        ]
        .align_y(Alignment::Center);

        container(
            column![
                text(format!("初期設定 {}/{}", self.step + 1, LAST_STEP + 1)).size(13),
                body,
                text(self.status.as_str()).size(13),
                nav,
            ]
            .spacing(24),
        )
        .padding(32)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn main() -> iced::Result {
    if already_done() {
        return Ok(());
    }
    iced::application("Aurore 初期設定", App::update, App::view)
        .theme(|_| Theme::Light)
        .window_size(iced::Size::new(560.0, 420.0))
        .run_with(|| (App::new(), Task::none()))
}
