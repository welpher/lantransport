// LanTransport landing page: language switch, platform-aware download
// buttons, and release data read from release.json (same-origin, written by
// the Packaging workflow on each release).

const REPO = "welpher/lantransport";
const RELEASES_URL = `https://github.com/${REPO}/releases/latest`;
const RELEASE_DATA = "release.json";

const I18N = {
  en: {
    "meta.title": "LanTransport — Share files across your local network",
    "meta.description":
      "A small cross-platform desktop app that turns any folder into a LAN file page. No account, no cloud, no relay — files never leave your network.",
    "nav.features": "Features",
    "nav.screenshots": "Screenshots",
    "nav.download": "Download",
    "nav.faq": "FAQ",
    "hero.title": "Share files across your local network.",
    "hero.lead":
      "Pick a folder, press Start sharing, and anyone on the same Wi-Fi opens the link in a browser to browse and download. No account, no cloud, no relay — the files never leave your network.",
    "hero.download": "Download",
    "hero.download_mac": "Download for macOS",
    "hero.download_win": "Download for Windows",
    "hero.download_linux": "Download for Linux",
    "hero.github": "View on GitHub",
    "hero.demoCaption": "Click to enlarge the demo",
    "hero.demoTitle": "LanTransport demo",
    "features.eyebrow": "Why LanTransport",
    "features.title": "A folder, a link, done.",
    "f1.t": "Your network only",
    "f1.p":
      "Files go straight from your computer to the visitor's browser. Nothing is uploaded to a server, and there is no account to create.",
    "f2.t": "Nothing to install on their side",
    "f2.p":
      "Any phone, tablet or computer on the same Wi-Fi opens the link in a browser — or scans the QR code from your window.",
    "f3.t": "Read-only by default",
    "f3.p":
      "Visitors browse, preview and download. Uploads happen only when you hand out the upload key, and you can rotate it any time.",
    "f4.t": "Uploads land in the right folder",
    "f4.p":
      "Drop files or whole folders anywhere on the page — folder structure is kept, and progress, speed and cancel are built in.",
    "f5.t": "Clipboard and activity",
    "f5.p":
      "Pass a snippet of text between the window and the page, and see the last 50 uploads in the Activity tab — with a desktop notification when files arrive.",
    "f6.t": "Small app, stays out of the way",
    "f6.p":
      "Lives in the tray with the window closed, can start sharing on launch, shares several folders at once, and packs a whole folder into a streamed ZIP.",
    "shots.eyebrow": "Screenshots",
    "shots.title": "A look inside",
    "shots.1": "Sharing — links and QR code",
    "shots.2": "Clipboard — one text slot",
    "shots.3": "Activity — the last 50 uploads",
    "shots.4": "Settings — port, password, uploads",
    "shots.5": "Browser — browse, search, download",
    "shots.6": "Phone — no app needed",
    "download.eyebrow": "Download",
    "download.title": "Get LanTransport",
    "download.note": "Free and open source (MIT).",
    "download.latest": "Latest release: {version}",
    "download.mac.sub": "Universal — Apple Silicon & Intel",
    "download.mac.btn": "Download .dmg",
    "download.mac.note": "First launch: right-click the app → Open (not notarized yet).",
    "download.brew.label": "Or with Homebrew",
    "download.win.sub": "64-bit installer",
    "download.win.btn": "Download .exe",
    "download.win.msi": ".msi installer",
    "download.win.zip": "portable .zip",
    "download.win.note": "SmartScreen may warn on first run: More info → Run anyway.",
    "download.scoop.label": "Or with Scoop",
    "download.linux.sub": "AppImage · deb · rpm",
    "download.linux.btn": "Download .AppImage",
    "download.linux.note": "Make it executable first: chmod +x LanTransport_*.AppImage",
    "download.all": "All releases on GitHub ↗",
    "faq.eyebrow": "FAQ",
    "faq.title": "Questions",
    "faq.q1": "Do I have to install something on the phone?",
    "faq.a1":
      "No. The other side only needs a browser on the same network — scan the QR code or type the link.",
    "faq.q2": "Do the files go through the internet?",
    "faq.a2":
      "No. The app runs a small HTTP server on your local network and serves files straight from the folder you chose.",
    "faq.q3": "Why does macOS or Windows warn on first launch?",
    "faq.a3":
      "Builds are not code-signed yet (that costs money). On macOS, right-click the app → Open. On Windows, click More info → Run anyway.",
    "faq.q4": "Can visitors change or delete my files?",
    "faq.a4":
      "No. Downloads are read-only. With the upload key, visitors can add files, but they never overwrite or delete existing ones.",
    "faq.q5": "Is there a password? Is it safe on public Wi-Fi?",
    "faq.a5":
      "You can set a browsing password in Settings. The page is plain HTTP on a LAN address, so use it on networks you trust — or rotate the keys afterwards.",
    "faq.q6": "Which platforms and languages are supported?",
    "faq.a6": "macOS 12+, Windows 10+ and Linux. English and 中文 are built in.",
    "footer.releases": "Releases",
    "footer.sponsor": "Sponsor",
  },
  zh: {
    "meta.title": "LanTransport — 在局域网里直接分享文件",
    "meta.description":
      "一个小巧的跨平台桌面应用：把任意文件夹变成一个局域网文件页。没有账号、没有云、没有中继——文件不会离开你的网络。",
    "nav.features": "功能",
    "nav.screenshots": "截图",
    "nav.download": "下载",
    "nav.faq": "常见问题",
    "hero.title": "把文件直接分享到局域网里。",
    "hero.lead":
      "选一个文件夹，点「开始共享」，同一个 Wi-Fi 下的任何人用浏览器打开链接就能浏览和下载。没有账号、没有云、没有中继——文件不会离开你的网络。",
    "hero.download": "下载",
    "hero.download_mac": "下载 macOS 版",
    "hero.download_win": "下载 Windows 版",
    "hero.download_linux": "下载 Linux 版",
    "hero.github": "在 GitHub 上查看",
    "hero.demoCaption": "点击放大看演示",
    "hero.demoTitle": "LanTransport 演示",
    "features.eyebrow": "为什么是 LanTransport",
    "features.title": "一个文件夹，一条链接，就这么简单。",
    "f1.t": "只在自己的网络里",
    "f1.p": "文件直接从你的电脑到访客的浏览器，不上传任何服务器，也不用注册账号。",
    "f2.t": "对方什么都不用装",
    "f2.p": "同一 Wi-Fi 下的手机、平板、电脑用浏览器打开链接就能用——扫一下窗口里的二维码也行。",
    "f3.t": "默认只读",
    "f3.p": "访客只能浏览、预览和下载；只有拿到上传 key 的人才能上传，key 随时可以重置。",
    "f4.t": "上传落在正确的文件夹",
    "f4.p": "把文件或整个文件夹拖到页面上任意位置，目录结构原样保留；进度、速度、取消都内置。",
    "f5.t": "剪贴板与活动记录",
    "f5.p": "在窗口和网页之间传一段文字；活动页保留最近 50 条上传记录，有新文件到时会弹桌面通知。",
    "f6.t": "小巧，不占地方",
    "f6.p":
      "关掉窗口后常驻托盘，可以随启动开始共享、同时共享多个文件夹，整个文件夹还能流式打包成 ZIP 下载。",
    "shots.eyebrow": "截图",
    "shots.title": "看一眼界面",
    "shots.1": "共享 — 链接与二维码",
    "shots.2": "剪贴板 — 一个文本位",
    "shots.3": "活动 — 最近 50 条上传",
    "shots.4": "设置 — 端口、密码、上传",
    "shots.5": "浏览器 — 浏览、搜索、下载",
    "shots.6": "手机 — 无需安装",
    "download.eyebrow": "下载",
    "download.title": "下载 LanTransport",
    "download.note": "免费开源（MIT）。",
    "download.latest": "最新版本：{version}",
    "download.mac.sub": "通用版 — Apple Silicon 与 Intel",
    "download.mac.btn": "下载 .dmg",
    "download.mac.note": "首次打开：右键点击应用 → 打开（尚未公证）。",
    "download.brew.label": "或用 Homebrew",
    "download.win.sub": "64 位安装包",
    "download.win.btn": "下载 .exe",
    "download.win.msi": ".msi 安装包",
    "download.win.zip": "便携版 .zip",
    "download.win.note": "首次运行时 SmartScreen 可能提示：更多信息 → 仍要运行。",
    "download.scoop.label": "或用 Scoop",
    "download.linux.sub": "AppImage · deb · rpm",
    "download.linux.btn": "下载 .AppImage",
    "download.linux.note": "先加执行权限：chmod +x LanTransport_*.AppImage",
    "download.all": "在 GitHub 查看所有版本 ↗",
    "faq.eyebrow": "常见问题",
    "faq.title": "几个问题",
    "faq.q1": "手机端需要装 app 吗？",
    "faq.a1": "不需要。对方只要和你在同一个网络里，用浏览器打开链接或扫二维码即可。",
    "faq.q2": "文件会经过互联网吗？",
    "faq.a2": "不会。应用在自己的局域网里起一个小 HTTP 服务，直接从你选的文件夹读取文件。",
    "faq.q3": "为什么 macOS / Windows 首次启动会提示？",
    "faq.a3":
      "目前安装包还没有代码签名（这需要费用）。macOS 上右键点击应用 → 打开；Windows 上点「更多信息 → 仍要运行」。",
    "faq.q4": "访客能改动或删除我的文件吗？",
    "faq.a4": "不能。下载始终只读；拿到上传 key 的访客只能新增文件，不会覆盖或删除已有文件。",
    "faq.q5": "有密码吗？在公共 Wi-Fi 下安全吗？",
    "faq.a5": "可以在设置里加浏览密码。页面是局域网地址上的明文 HTTP，请只在可信网络里使用，或事后重置 key。",
    "faq.q6": "支持哪些平台和语言？",
    "faq.a6": "macOS 12+、Windows 10+ 和 Linux。内置英文和中文。",
    "footer.releases": "版本发布",
    "footer.sponsor": "赞助",
  },
};

const el = (id) => document.getElementById(id);

const state = {
  lang: "en",
  os: "",
  release: null,
};

const reduceMotion =
  typeof window.matchMedia === "function"
    ? window.matchMedia("(prefers-reduced-motion: reduce)")
    : { matches: false };

function pickLang() {
  try {
    const saved = window.localStorage.getItem("lt-lang");
    if (saved === "en" || saved === "zh") return saved;
  } catch (_) {
    // Private mode or blocked storage: fall through to the browser language.
  }
  const tag = (navigator.language || "en").toLowerCase();
  return tag.startsWith("zh") ? "zh" : "en";
}

function detectOs() {
  const ua =
    (navigator.userAgentData && navigator.userAgentData.platform) ||
    navigator.platform ||
    navigator.userAgent ||
    "";
  if (/mac/i.test(ua)) return "mac";
  if (/win/i.test(ua)) return "win";
  if (/linux/i.test(ua) && !/android/i.test(ua)) return "linux";
  return "";
}

let videoLang = "";

function syncVideo() {
  if (videoLang === state.lang) return;
  videoLang = state.lang;
  const video = el("demo");
  if (!video) return;
  const src = state.lang === "zh" ? "assets/demo-zh.mp4" : "assets/demo-en.mp4";
  const poster = state.lang === "zh" ? "assets/demo-zh-poster.png" : "assets/demo-en-poster.png";
  video.poster = poster;
  el("demo-src").src = src;
  video.load();
  if (reduceMotion.matches) {
    video.removeAttribute("autoplay");
    video.controls = true;
  } else {
    video.play().catch(() => {});
  }
}

function findAsset(key) {
  const release = state.release;
  if (!release || !release.assets) return null;
  return release.assets[key] || null;
}

const assetUrl = {
  mac: () => findAsset("dmg"),
  win: () => findAsset("exe"),
  winMsi: () => findAsset("msi"),
  winZip: () => findAsset("zip"),
  linux: () => findAsset("appimage"),
  deb: () => findAsset("deb"),
  rpm: () => findAsset("rpm"),
};

function setHref(id, url) {
  const node = el(id);
  if (node) node.href = url || RELEASES_URL;
}

function renderRelease() {
  const dict = I18N[state.lang];
  const byOs =
    state.os === "mac"
      ? assetUrl.mac()
      : state.os === "win"
        ? assetUrl.win()
        : state.os === "linux"
          ? assetUrl.linux()
          : null;

  const hero = el("hero-download");
  if (hero) {
    if (byOs) {
      hero.href = byOs;
      hero.textContent = dict[`hero.download_${state.os}`];
    } else {
      hero.href = "#download";
      hero.textContent = dict["hero.download"];
    }
  }

  setHref("dl-mac", assetUrl.mac());
  setHref("dl-win", assetUrl.win());
  setHref("dl-win-msi", assetUrl.winMsi());
  setHref("dl-win-zip", assetUrl.winZip());
  setHref("dl-linux", assetUrl.linux());
  setHref("dl-deb", assetUrl.deb());
  setHref("dl-rpm", assetUrl.rpm());

  const note = el("release-line");
  if (!note) return;
  const release = state.release;
  if (release && release.tag) {
    const version = release.tag;
    const date = release.published_at
      ? new Date(release.published_at).toLocaleDateString(state.lang === "zh" ? "zh-CN" : "en-US", {
          year: "numeric",
          month: "short",
          day: "numeric",
        })
      : "";
    const latest = dict["download.latest"].replace("{version}", date ? `${version} · ${date}` : version);
    const sep = state.lang === "zh" ? "" : " ";
    note.textContent = `${dict["download.note"]}${sep}${latest}`;
  } else {
    note.textContent = dict["download.note"];
  }
}

function applyLang() {
  const dict = I18N[state.lang] || I18N.en;
  document.documentElement.lang = state.lang === "zh" ? "zh-CN" : "en";
  document.title = dict["meta.title"];
  const desc = document.querySelector('meta[name="description"]');
  if (desc) desc.setAttribute("content", dict["meta.description"]);

  document.querySelectorAll("[data-i18n]").forEach((node) => {
    const key = node.getAttribute("data-i18n");
    if (dict[key] != null) node.textContent = dict[key];
  });

  const langButton = el("lang");
  if (langButton) {
    langButton.textContent = state.lang === "zh" ? "English" : "中文";
    langButton.setAttribute(
      "aria-label",
      state.lang === "zh" ? "Switch to English" : "Switch to 中文",
    );
  }

  syncVideo();
  renderRelease();
}

async function loadRelease() {
  // release.json sits next to this page (written by the Packaging workflow
  // into the gh-pages branch), so the fetch is same-origin — no CORS and no
  // GitHub API rate limit. While it is in flight the buttons fall back to the
  // releases page.
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 8000);
  try {
    const response = await fetch(RELEASE_DATA, { cache: "no-cache", signal: controller.signal });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    state.release = await response.json();
  } catch (_) {
    state.release = null;
  } finally {
    clearTimeout(timer);
  }
  renderRelease();
}

state.lang = pickLang();
state.os = detectOs();

const langButton = el("lang");
if (langButton) {
  langButton.addEventListener("click", () => {
    state.lang = state.lang === "zh" ? "en" : "zh";
    try {
      window.localStorage.setItem("lt-lang", state.lang);
    } catch (_) {
      // Storage unavailable: the choice just won't be remembered.
    }
    applyLang();
  });
}

applyLang();
loadRelease();

// Lightbox: click a screenshot or the hero video to see it full size.
const lightbox = el("lightbox");
const lightboxImg = el("lightbox-img");
const lightboxVideo = el("lightbox-video");
const lightboxCaption = el("lightbox-caption");
const lightboxClose = el("lightbox-close");
const demoButton = document.querySelector(".demo-open");
let lightboxReturnFocus = null;

function stopLightboxVideo() {
  if (!lightboxVideo) return;
  lightboxVideo.pause();
  lightboxVideo.removeAttribute("src");
  lightboxVideo.load();
  lightboxVideo.hidden = true;
}

function openLightbox({ src, alt, caption, video }) {
  if (!lightbox) return;
  lightboxReturnFocus = document.activeElement;
  if (video) {
    if (lightboxImg) {
      lightboxImg.hidden = true;
      lightboxImg.removeAttribute("src");
    }
    lightboxVideo.hidden = false;
    lightboxVideo.src = src;
    lightboxVideo.currentTime = 0;
    lightboxVideo.play().catch(() => {});
  } else {
    stopLightboxVideo();
    lightboxImg.hidden = false;
    lightboxImg.src = src;
    lightboxImg.alt = alt || "";
  }
  if (lightboxCaption) {
    lightboxCaption.textContent = caption || "";
    lightboxCaption.hidden = !caption;
  }
  lightbox.setAttribute("aria-label", caption || "Screenshot");
  lightbox.hidden = false;
  document.body.classList.add("lightbox-open");
  if (lightboxClose) lightboxClose.focus();
}

function closeLightbox() {
  if (!lightbox || lightbox.hidden) return;
  lightbox.hidden = true;
  document.body.classList.remove("lightbox-open");
  stopLightboxVideo();
  lightboxImg.removeAttribute("src");
  if (lightboxReturnFocus && typeof lightboxReturnFocus.focus === "function") {
    lightboxReturnFocus.focus();
  }
  lightboxReturnFocus = null;
}

document.querySelectorAll(".shot-open").forEach((link) => {
  link.addEventListener("click", (event) => {
    // Modified clicks should still open the image in a new tab like any link.
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button !== 0) return;
    event.preventDefault();
    const caption = link.parentElement
      ? link.parentElement.querySelector("figcaption")
      : null;
    openLightbox({
      src: link.getAttribute("href"),
      alt: caption ? caption.textContent : "",
      caption: caption ? caption.textContent : "",
      video: false,
    });
  });
});

if (demoButton) {
  demoButton.addEventListener("click", () => {
    const dict = I18N[state.lang] || I18N.en;
    openLightbox({
      src: state.lang === "zh" ? "assets/demo-zh.mp4" : "assets/demo-en.mp4",
      caption: dict["hero.demoTitle"],
      video: true,
    });
  });
}

if (lightbox) {
  lightbox.addEventListener("click", (event) => {
    if (event.target === lightbox) closeLightbox();
  });
}
if (lightboxClose) {
  lightboxClose.addEventListener("click", closeLightbox);
}
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") closeLightbox();
});
