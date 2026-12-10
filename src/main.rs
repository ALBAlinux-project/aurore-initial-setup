mod theme;

use iced::widget::canvas::{self, Frame, Geometry, Path};
use iced::widget::{button, column, container, horizontal_space, pick_list, row, text, text_input};
use iced::{
    mouse, time, Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Renderer,
    Size, Subscription, Task, Theme,
};
use serde::{Deserialize, Serialize};
use std::{
    f32::consts::{PI, TAU},
    fs,
    path::PathBuf,
    process::Command,
    time::Duration,
};
use theme::M3;

const LANGS: &[&str] = &["ja_JP.UTF-8", "en_US.UTF-8"];
const LAYOUTS: &[&str] = &["jp", "us", "uk", "de", "fr"];
const ZONES: &[&str] = &["Asia/Tokyo", "UTC", "Europe/London", "America/New_York"];
const LAST_STEP: usize = 4;
const TITLES: [&str; 5] = ["言語", "キーボード", "タイムゾーン", "ネットワーク", "天気の座標"];
const DESCRIPTIONS: [&str; 5] = [
    "表示と案内に使う言語を選びます。",
    "文字の入力に使う配列を選びます。",
    "時刻の基準になる地域を選びます。",
    "インターネットに接続します。後からでも設定できます。",
    "天気の取得に使う場所です。",
];
const TARGET_PHASE: [f32; 5] = [0.0, 1.0, 3.0, 4.0, 5.0];
const DONE_PHASE: f32 = 6.0;
const KEYS: [(f32, f32); 7] = [
    (5.0, 0.0),
    (5.0, 0.09),
    (5.0, 0.0),
    (8.0, 0.0),
    (4.0, 0.14),
    (6.0, 0.1),
    (6.0, 0.0),
];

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

fn shape_at(phase: f32) -> (f32, f32) {
    let n = KEYS.len() as f32;
    let t = phase.rem_euclid(n);
    let i = t.floor() as usize % KEYS.len();
    let j = (i + 1) % KEYS.len();
    let f = t - t.floor();
    let ease = (1.0 - (PI * f).cos()) / 2.0;
    let k = if f < 0.5 { KEYS[i].0 } else { KEYS[j].0 };
    let a = KEYS[i].1 + (KEYS[j].1 - KEYS[i].1) * ease;
    (k, a)
}

struct Loader {
    phase: f32,
    spin: f32,
    pulse: f32,
    color: Color,
}

impl<Msg> canvas::Program<Msg> for Loader {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let (k, a) = shape_at(self.phase);
        let amp = a + self.pulse;
        let rot = self.phase * 0.5 + self.spin * 40.0;
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let r0 = bounds.width.min(bounds.height) * 0.42;

        let path = Path::new(|b| {
            for s in 0..=240 {
                let th = s as f32 / 240.0 * TAU;
                let r = r0 * (1.0 + amp * (k * (th + rot)).cos());
                let p = Point::new(center.x + r * th.cos(), center.y + r * th.sin());
                if s == 0 {
                    b.move_to(p);
                } else {
                    b.line_to(p);
                }
            }
            b.close();
        });

        frame.fill(&path, self.color);
        vec![frame.into_geometry()]
    }
}

fn accent_style(bg: Color, fg: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let background = match status {
            button::Status::Hovered | button::Status::Pressed => Color { a: 0.88, ..bg },
            button::Status::Disabled => Color { a: 0.38, ..bg },
            _ => bg,
        };
        button::Style {
            background: Some(Background::Color(background)),
            text_color: fg,
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

fn text_style(fg: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let background = match status {
            button::Status::Hovered | button::Status::Pressed => {
                Some(Background::Color(Color { a: 0.08, ..fg }))
            }
            _ => None,
        };
        button::Style {
            background,
            text_color: fg,
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone)]
enum Msg {
    Next,
    Back,
    Skip,
    PickLang(String),
    PickKeymap(String),
    PickZone(String),
    Lat(String),
    Lon(String),
    OpenNetwork,
    RefreshNetwork,
    PokeLoader,
    Tick,
}

struct App {
    step: usize,
    skipped: [bool; LAST_STEP + 1],
    done: bool,
    lang: String,
    keymap: String,
    zone: String,
    lat: String,
    lon: String,
    network: String,
    status: String,
    palette: M3,
    phase: f32,
    target_phase: f32,
    spin: f32,
    pulse: f32,
}

impl App {
    fn new() -> Self {
        Self {
            step: 0,
            skipped: [false; LAST_STEP + 1],
            done: false,
            lang: LANGS[0].into(),
            keymap: LAYOUTS[0].into(),
            zone: ZONES[0].into(),
            lat: "35.6895".into(),
            lon: "139.6917".into(),
            network: network_state(),
            status: String::new(),
            palette: theme::palette_now(),
            phase: 0.0,
            target_phase: TARGET_PHASE[0],
            spin: 0.02,
            pulse: 0.0,
        }
    }

    fn theme(&self) -> Theme {
        theme::iced_theme(&self.palette)
    }

    fn subscription(&self) -> Subscription<Msg> {
        time::every(Duration::from_millis(16)).map(|_| Msg::Tick)
    }

    fn bump(&mut self) {
        self.pulse = 0.05;
        self.spin = 0.12;
    }

    fn go_to(&mut self, step: usize) {
        self.step = step;
        self.target_phase = TARGET_PHASE[step];
        self.spin = 0.1;
        self.status.clear();
    }

    fn update(&mut self, msg: Msg) -> Task<Msg> {
        match msg {
            Msg::Tick => {
                self.phase += (self.target_phase - self.phase) * 0.06;
                self.spin += (0.02 - self.spin) * 0.03;
                self.pulse *= 0.9;
                if self.done {
                    self.target_phase = DONE_PHASE;
                }
            }
            Msg::PokeLoader => self.bump(),
            Msg::Next => {
                self.skipped[self.step] = false;
                if self.step < LAST_STEP {
                    self.go_to(self.step + 1);
                } else {
                    return self.finish();
                }
            }
            Msg::Skip => {
                self.skipped[self.step] = true;
                if self.step < LAST_STEP {
                    self.go_to(self.step + 1);
                } else {
                    return self.finish();
                }
            }
            Msg::Back => {
                if self.step > 0 {
                    self.skipped[self.step] = false;
                    self.go_to(self.step - 1);
                }
            }
            Msg::PickLang(v) => {
                self.lang = v;
                self.bump();
            }
            Msg::PickKeymap(v) => {
                self.keymap = v;
                self.bump();
            }
            Msg::PickZone(v) => {
                self.zone = v;
                self.bump();
            }
            Msg::Lat(v) => self.lat = v,
            Msg::Lon(v) => self.lon = v,
            Msg::OpenNetwork => {
                let _ = Command::new("nm-connection-editor").spawn();
            }
            Msg::RefreshNetwork => self.network = network_state(),
        }
        Task::none()
    }

    fn save(&self, coords: Option<(f64, f64)>) -> std::io::Result<()> {
        fs::create_dir_all(config_dir())?;

        let setup = SetupFile {
            language: self.lang.clone(),
            keymap: self.keymap.clone(),
            timezone: self.zone.clone(),
            done: true,
        };
        fs::write(
            config_dir().join("setup.toml"),
            toml::to_string(&setup).unwrap_or_default(),
        )?;

        if let Some((lat, lon)) = coords {
            let path = config_dir().join("aurore.toml");
            let mut table: toml::Table = fs::read_to_string(&path)
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or_default();
            table.insert("lat".into(), toml::Value::Float(lat));
            table.insert("lon".into(), toml::Value::Float(lon));
            fs::write(&path, toml::to_string(&table).unwrap_or_default())?;
        }
        Ok(())
    }

    fn finish(&mut self) -> Task<Msg> {
        let coords = if self.skipped[4] {
            None
        } else {
            match (self.lat.parse::<f64>(), self.lon.parse::<f64>()) {
                (Ok(lat), Ok(lon)) => Some((lat, lon)),
                _ => {
                    self.status = "座標は数値で入力してください".into();
                    return Task::none();
                }
            }
        };

        if let Err(e) = self.save(coords) {
            self.status = format!("保存に失敗: {e}");
            return Task::none();
        }

        if !self.skipped[1] {
            let _ = Command::new("pkexec")
                .args(["localectl", "set-x11-keymap", &self.keymap])
                .status();
        }
        if !self.skipped[2] {
            let _ = Command::new("pkexec")
                .args(["timedatectl", "set-timezone", &self.zone])
                .status();
        }

        self.done = true;
        self.target_phase = DONE_PHASE;
        self.spin = 0.3;
        Task::none()
    }

    fn step_body(&self) -> Element<'_, Msg> {
        let p = &self.palette;
        match self.step {
            0 => pick_list(owned(LANGS), Some(self.lang.clone()), Msg::PickLang)
                .width(Length::Fill)
                .into(),
            1 => pick_list(owned(LAYOUTS), Some(self.keymap.clone()), Msg::PickKeymap)
                .width(Length::Fill)
                .into(),
            2 => pick_list(owned(ZONES), Some(self.zone.clone()), Msg::PickZone)
                .width(Length::Fill)
                .into(),
            3 => column![
                text(format!("状態: {}", self.network))
                    .size(14)
                    .color(p.on_surface_variant),
                row![
                    button(text("ネットワークを設定").size(14))
                        .on_press(Msg::OpenNetwork)
                        .padding([10.0, 18.0])
                        .style(accent_style(p.primary_container, p.on_primary_container)),
                    button(text("状態を更新").size(14))
                        .on_press(Msg::RefreshNetwork)
                        .padding([10.0, 18.0])
                        .style(accent_style(p.primary_container, p.on_primary_container)),
                ]
                .spacing(12),
            ]
            .spacing(16)
            .into(),
            _ => column![
                text_input("緯度", &self.lat).on_input(Msg::Lat).padding(14),
                text_input("経度", &self.lon).on_input(Msg::Lon).padding(14),
            ]
            .spacing(12)
            .into(),
        }
    }

    fn view(&self) -> Element<'_, Msg> {
        let p = self.palette;

        let dots = row((0..=LAST_STEP).map(|i| {
            let color = if i <= self.step { p.primary } else { p.outline };
            container(horizontal_space())
                .width(Length::Fixed(if i == self.step { 24.0 } else { 8.0 }))
                .height(Length::Fixed(8.0))
                .style(move |_: &Theme| container::Style {
                    background: Some(Background::Color(color)),
                    border: Border {
                        radius: 4.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
        }))
        .spacing(6)
        .align_y(Alignment::Center);

        let loader = canvas::Canvas::new(Loader {
            phase: self.phase,
            spin: self.spin,
            pulse: self.pulse,
            color: p.primary,
        })
        .width(Length::Fixed(110.0))
        .height(Length::Fixed(110.0));

        let mark = button(loader)
            .on_press(Msg::PokeLoader)
            .padding(0)
            .style(text_style(p.primary));

        let (title, desc, body): (String, String, Element<'_, Msg>) = if self.done {
            (
                "設定が完了しました".into(),
                "いつでも設定から変更できます。".into(),
                horizontal_space().into(),
            )
        } else {
            (
                TITLES[self.step].into(),
                DESCRIPTIONS[self.step].into(),
                self.step_body(),
            )
        };

        let footer: Element<'_, Msg> = if self.done {
            horizontal_space().into()
        } else {
            let last = self.step == LAST_STEP;
            row![
                button(text("戻る").size(15))
                    .on_press_maybe((self.step > 0).then_some(Msg::Back))
                    .padding([12.0, 20.0])
                    .style(text_style(p.primary)),
                horizontal_space(),
                button(text("スキップ").size(15))
                    .on_press(Msg::Skip)
                    .padding([12.0, 20.0])
                    .style(text_style(p.on_surface_variant)),
                button(text(if last { "完了" } else { "次へ" }).size(15))
                    .on_press(Msg::Next)
                    .padding([12.0, 28.0])
                    .style(accent_style(p.primary, p.on_primary)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        };

        let content = column![
            dots,
            container(mark).center_x(Length::Fill).padding([16.0, 0.0]),
            text(title).size(28),
            text(desc).size(15).color(p.on_surface_variant),
            body,
            text(self.status.as_str()).size(13).color(p.error),
            horizontal_space().height(Length::Fill),
            footer,
        ]
        .spacing(18)
        .width(Length::Fill)
        .height(Length::Fill);

        container(
            container(content)
                .width(Length::Fixed(440.0))
                .height(Length::Fill)
                .padding([28.0, 0.0]),
        )
        .padding([24.0, 24.0])
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .style(move |_: &Theme| container::Style {
            background: Some(Background::Color(p.surface)),
            text_color: Some(p.on_surface),
            ..Default::default()
        })
        .into()
    }
}

fn main() -> iced::Result {
    if is_live() || already_done() {
        return Ok(());
    }
    iced::application("Aurore 初期設定", App::update, App::view)
        .theme(App::theme)
        .subscription(App::subscription)
        .window_size(Size::new(600.0, 640.0))
        .run_with(|| (App::new(), Task::none()))
}
