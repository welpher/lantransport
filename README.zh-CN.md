# LanTransport

[English](README.md) · 简体中文

把文件分享到局域网，从一个小巧的桌面应用开始。

选一个文件夹，点 **开始共享**，同一个 Wi‑Fi 下的任何人用浏览器打开链接就能
浏览和下载。默认只读。拿到 **上传 key** 的人还可以把文件放进他们正在浏览的
文件夹。

没有账号、没有云、没有中继：文件不会离开你的网络。

![LanTransport 演示](docs/media/lan-demo.gif)

```
┌──────────────────────────────────────────────────────────┐
│  ▪ LanTransport            ● 共享中    自动  中文        │
│    把任意文件夹变成一个局域网文件页                      │
│                                                          │
│    共享  剪贴板  活动  设置        [停止共享]            │
│                                                          │
│    文件夹                            [添加文件夹]        │
│    /Users/me/Downloads               [打开] [×]          │
│                                                          │
│    共享中  /Users/me/Downloads            ● 在线         │
│    ┌──────┐  链接                      [复制]            │
│    │ ▓▓▓▓ │  http://192.168.1.24:8787                    │
│    │ ▓▓▓▓ │  http://192.168.1.31:8787                    │
│    │ ▓▓▓▓ │  [在浏览器中打开]                            │
│    └──────┘                                              │
│    上传 key  k7m3qp9x2f  [复制 key] [复制上传链接]       │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

## 功能

- **一次共享多个文件夹** —— 内容合并成一个列表；同名文件会标注来源文件夹
- **浏览器界面**，手机、平板、电脑都能用 —— 对方不需要装任何东西
- **默认只读**：浏览、预览、下载；支持 Range 请求，下载可以续传
- **文件夹行一键 ZIP** —— 流式打包，2 GB 的文件夹立刻开始，不写磁盘
- **勾选文件，只把选中的打包下载**
- **可排序、可搜索的列表**：名称、大小或修改时间，升降序，选择会被记住。
  边输入边按名称过滤；按 Enter 搜索当前文件夹及其下面所有内容。**刷新**
  重新读取文件夹，不重载页面
- **可选浏览密码**（HTTP Basic，用户名固定 `share`）；端口默认 8787，
  在设置里改
- **上传要 key**：key 随时可以轮换；文件落在访客正在浏览的文件夹（旧链接
  使用第一个文件夹的 `uploads/`）。单文件大小上限在设置里，默认 4096 MB
- **任意位置拖放上传**：输入上传 key 后，可以把文件或文件夹拖到分享页的
  任何位置，不必对准拖放区。上传弹窗显示进度、速度和剩余时间，带取消按钮；
  取消会保留已经到达的部分
- **文件夹上传**：把文件夹拖到分享页，目录结构会被重建，空文件夹也会创建。
  一次拖放最多 2000 个文件，超出会明确提示
- **活动页**：最近 50 次上传，保存在 `recent.json`，重启后还在。每行显示
  大小、发送者和时间，行尾的打开箭头直达接收上传的文件夹；文件夹拖放显示
  为一行并带文件数
- **桌面通知**：有上传到达时弹出，带发送者和大小
- **剪贴板页**：窗口和分享页之间的一个文本位——一边粘贴，另一边复制，
  复制后两端同时清空。只支持文本，最多 8 KB，只存在内存里，1 小时后过期；
  默认开启，可以在设置里关掉
- **二维码**：局域网链接一键复制
- **托盘常驻**：关掉窗口也继续共享；可以在启动时自动开始共享，也可以从
  托盘开始 / 停止
- **只监听局域网**：服务只绑定本地网络；没有容易配错的「仅本机」模式
- **跨平台**：macOS 12+（Intel 与 Apple Silicon）、Windows 10+、Linux
- **明暗主题**跟随系统，也可以在页头钉住；目前支持 English 与 中文，
  更多语言走 [Weblate](docs/TRANSLATING.md)
- 安装包很小：用系统 WebView，不打包浏览器

## 截图

| 共享 | 剪贴板 |
|---|---|
| ![共享](docs/screenshots/app-running.png) | ![剪贴板](docs/screenshots/app-clipboard.png) |

| 活动 | 设置 |
|---|---|
| ![活动](docs/screenshots/app-activity.png) | ![设置](docs/screenshots/app-settings.png) |

| 手机 | 桌面 |
|---|---|
| ![手机](docs/screenshots/web-mobile.png) | ![桌面](docs/screenshots/web-desktop.png) |

## 安装

### Homebrew（macOS）

```bash
brew install --cask welpher/tap/lantransport
```

### winget（Windows）

```powershell
winget install welpher.LanTransport
```

清单在 [`packaging/winget`](packaging/winget)，随每次发布自动更新。

### Scoop（Windows）

```powershell
scoop install https://raw.githubusercontent.com/welpher/lantransport/main/packaging/scoop/lantransport.json
```

Scoop 安装的是 portable 版本，所以没有安装器，也没有 SmartScreen 提示。
[`packaging/scoop`](packaging/scoop) 里的清单每次 release 都会按产物重写，
`scoop update lantransport` 会拿到下一个版本。

### Arch Linux —— 附了 PKGBUILD，还没进 AUR

[`packaging/aur/PKGBUILD`](packaging/aur/PKGBUILD) 从 AppImage 构建；还没有
提交到 AUR。先用 AppImage 或 `.deb`。

### 直接下载

| 平台 | 文件 |
|---|---|
| macOS | `.dmg`（universal） |
| Windows | `.exe`（NSIS）、`.msi`，或 portable `.zip` |
| Linux | `.AppImage`、`.deb`、`.rpm` |

构建产物还没有代码签名，所以 macOS Gatekeeper 和 Windows SmartScreen 会在
首次启动时警告。macOS 上：右键点应用 → **打开**。

## 工作原理

应用里嵌了一个小的 HTTP 服务（Rust，不需要另外装运行时）。界面是 Tauri 2 +
系统 WebView。请求直接从选中的文件夹读取；不复制、不建索引。

安全模型、限制和已知注意事项在 [SECURITY.md](SECURITY.md)。

### 浏览器为什么说「不安全」？

因为页面是本地地址上的普通 HTTP。数据没有离开你的网络，但浏览器无从知道
这一点：所有非 HTTPS 页面它都会标记，而局域网 IP 拿不到手机信任的证书
（自签名证书会把小小的灰色标签变成整页的「此连接不私密」警告，对访客
更糟）。

实际意味着：

- **家里或办公室的 Wi‑Fi** —— 流量留在你的网络里，标签只是观感问题。
  访客只需要链接。
- **公共 Wi‑Fi**（咖啡店、酒店、会议）—— 同一网络里的人可以读到浏览密码
  和上传 key，两者都是明文传输。请设置密码、事后轮换上传 key，或者改用
  你信任的网络分享。

可验证的 HTTPS 证书需要一个指向局域网地址的域名，所以这里不提供。

### 为什么我文件夹里的有些文件被跳过了？

两件事是浏览器自己做的，还没到应用这一步：

- **空（0 字节）文件会被跳过** —— 服务端拒绝零长度上传，所以页面会把它们
  过滤掉，并在结果里说明（`已跳过 2 个空文件`）。
- **不跟随符号链接** —— `webkitdirectory` 和拖放根本不会列出它们，所以
  依赖符号链接的文件夹上传后会缺这些内容。

## 开发

前置：Node 20+、pnpm、Rust stable，以及对应系统的
[Tauri 前置依赖](https://tauri.app/start/prerequisites/)。

```bash
pnpm install
pnpm tauri dev          # 桌面应用，热重载
pnpm tauri build        # 安装包在 src-tauri/target/release/bundle
cargo test --manifest-path src-tauri/Cargo.toml
pnpm icons              # 从 assets/*.svg 重新生成应用 / 托盘图标
pnpm preview:ui         # 只跑界面，IPC 用 mock → http://localhost:1421/?mode=running&uploads=1
pnpm i18n:check         # 校验 locales/*.json 的键与占位符
```

目录：

```
src/                     UI（vanilla TypeScript + Vite）
locales/                 每种语言一个词表，应用和分享页共用
                         （放进新的 <code>.json，语言选择器会自动出现）
src-tauri/src/server/    内嵌 HTTP 服务（列表、下载、上传、鉴权）
src-tauri/src/           Tauri 外壳：托盘、设置、命令
```

## 赞助

LanTransport 免费，MIT 许可。赞助完全自愿，用来付那些让发布更可信的无聊
开销：macOS 公证、Windows 代码签名和发布基础设施。

- [支付宝 / 微信收款码及其它支持方式](SUPPORT.md)

[![Sponsor](https://img.shields.io/badge/Sponsor-%E2%99%A5-ea4aaa?logo=github&style=flat-square)](SUPPORT.md)

## 路线图

见 [docs/ROADMAP.md](docs/ROADMAP.md)。近期：代码签名、自动更新、按文件夹
的上传链接和上传历史。

## 许可

MIT © 2026 welpher
