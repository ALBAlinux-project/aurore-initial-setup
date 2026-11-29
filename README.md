# aurore-initial-setup
# aurore-initial-setup

Norrsken Linux のインストール後、初回起動時に一度だけ表示される初期設定ツールです。Rust（iced）で書かれています。

## このプログラムでできること

1. **言語**: `ja_JP.UTF-8` / `en_US.UTF-8`
2. **キーボード**: `jp` / `us` / `uk` / `de` / `fr`（`localectl` で設定）
3. **タイムゾーン**: `Asia/Tokyo` など（`timedatectl` で設定）
4. **ネットワーク**: 接続状態の表示と、`nm-connection-editor` の起動
5. **天気の座標**: 緯度と経度（`aurore.toml` に保存し、`aurore-de` が読み込みます）

設定が終わると、`~/.config/aurore/setup.toml` に `done = true` が書かれ、次回からは起動しなくなります。

## ライブ環境では起動しない

archiso のライブ環境（`/run/archiso` が存在する、またはカーネル引数に `archisobasedir=` がある）では、ウインドウを開かずに終了します。ISO から起動したときに、初期設定が割り込まないようにするためです。

## 必要なもの

- Rust（`cargo`）
- NetworkManager（`nmcli`、`nm-connection-editor`）
- polkit（`pkexec`）
- systemd（`localectl`、`timedatectl`）

Arch Linux の場合:

```bash
sudo pacman -S rust networkmanager polkit
```

## ビルド

```bash
git clone https://github.com/ALBAlinux-project/aurore-initial-setup.git
cd aurore-initial-setup
cargo build --release --locked
```

実行ファイルは `target/release/aurore-initial-setup` に作られます。

## 起動の設定

Wayfire の autostart に追加すると、ログイン時に実行されます（`configs/wayfire.ini`）。

```ini
[autostart]
setup = aurore-initial-setup
```

## 設定ファイル

| ファイル | 内容 |
|---|---|
| `~/.config/aurore/setup.toml` | 言語、キーボード、タイムゾーン、完了フラグ |
| `~/.config/aurore/aurore.toml` | 天気の緯度と経度（ほかの項目は残ります） |

やり直す場合は、`setup.toml` を削除してから起動してください。

```bash
rm ~/.config/aurore/setup.toml
aurore-initial-setup
```

## 注意点

- 言語、キーボード、タイムゾーンの変更は、`pkexec` で管理者の確認が出ます。認証しなかった場合、システムの設定は変わりませんが、`setup.toml` は保存されます。
- 言語（`language`）は保存のみで、システムのロケールはまだ変更していません。
- ネットワークの設定は、`nm-connection-editor` で行います。画面上では接続状態の確認だけです。

## ライセンス

GPL-3.0-or-later
