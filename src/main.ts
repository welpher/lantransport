import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { openUrl } from "@tauri-apps/plugin-opener";
import QRCode from "qrcode";

import { LANGUAGES, detectLocale, normalizeLocale, translate } from "./i18n";

interface Settings {
  shares: string[];
  share_title: string;
  port: number;
  password: string | null;
  auto_start: boolean;
  minimize_to_tray: boolean;
  allow_uploads: boolean;
  allow_clipboard: boolean;
  upload_key: string;
  max_upload_mb: number;
  locale: string;
  theme: string;
}

interface RecentUpload {
  name: string;
  bytes: number;
  peer: string;
  dir: string;
  at: number;
  files: number;
  /** The batch a folder row grows from; absent on single files. */
  batch?: string | null;
  /** Older records predate downloads and carry no kind. */
  kind?: "upload" | "download";
  /** A folder batch that stopped before its end. */
  partial?: boolean;
}

interface Snapshot {
  version: string;
  platform: string;
  device_name: string;
  settings: Settings;
  running: boolean;
  port: number | null;
  urls: string[];
  started_at_ms: number | null;
  last_error: string | null;
  recent: RecentUpload[];
  clipboard: { text?: string; peer?: string; at?: number };
}

const $ = <T extends HTMLElement>(id: string): T => {
  const element = document.getElementById(id);
  if (!element) throw new Error(`missing element #${id}`);
  return element as T;
};

const elements = {
  tagline: $("tagline"),
  status: $("status"),
  statusText: $("status-text"),
  locale: $<HTMLSelectElement>("locale"),
  tabShare: $<HTMLButtonElement>("tab-share"),
  tabSettings: $<HTMLButtonElement>("tab-settings"),
  tabClipboard: $<HTMLButtonElement>("tab-clipboard"),
  tabActivity: $<HTMLButtonElement>("tab-activity"),
  sharePanel: $("share-panel"),
  settingsPanel: $("settings-panel"),
  activityPanel: $("activity-panel"),
  clipboardPanel: $("clipboard-panel"),
  clipboardLabel: $("clipboard-label"),
  clipboardHint: $("clipboard-hint"),
  clipboardText: $<HTMLTextAreaElement>("clipboard-text"),
  clipboardMeta: $("clipboard-meta"),
  clipboardPaste: $<HTMLButtonElement>("clipboard-paste"),
  clipboardCopy: $<HTMLButtonElement>("clipboard-copy"),
  clipboardHelp: $("clipboard-help"),
  clipboardSettingsLabel: $("clipboard-settings-label"),
  allowClipboard: $<HTMLInputElement>("allow-clipboard"),
  allowClipboardLabel: $("allow-clipboard-label"),
  clipboardSettingsHint: $("clipboard-settings-hint"),
  activityLabel: $("activity-label"),
  activityHint: $("activity-hint"),
  recent: $("recent"),
  connectionLabel: $("connection-label"),
  uploadsGroupLabel: $("uploads-label"),
  behaviorLabel: $("behavior-label"),
  theme: $<HTMLSelectElement>("theme"),
  settingsLocked: $("settings-locked"),
  setupCard: $("setup-card"),
  foldersLabel: $("folders-label"),
  foldersHint: $("folders-hint"),
  folders: $("folders"),
  addFolder: $<HTMLButtonElement>("add-folder"),
  dropOverlay: $<HTMLElement>("drop-overlay"),
  dropOverlayText: $("drop-overlay-text"),
  dropToast: $<HTMLElement>("drop-toast"),
  pageNameLabel: $("page-name-label"),
  pageName: $<HTMLInputElement>("page-name"),
  pageNameHint: $("page-name-hint"),
  portLabel: $("port-label"),
  portState: $("port-state"),
  port: $<HTMLInputElement>("port"),
  passwordLabel: $("password-label"),
  passwordHint: $("password-hint"),
  password: $<HTMLInputElement>("password"),
  passwordClear: $<HTMLButtonElement>("password-clear"),
  allowUploadsLabel: $("allow-uploads-label"),
  allowUploads: $<HTMLInputElement>("allow-uploads"),
  uploadSettings: $("upload-settings"),
  uploadKeyLabel: $("upload-key-label"),
  uploadKey: $("upload-key"),
  copyKey: $<HTMLButtonElement>("copy-key"),
  regenKey: $<HTMLButtonElement>("regen-key"),
  maxUploadLabel: $("max-upload-label"),
  maxUpload: $<HTMLInputElement>("max-upload"),
  uploadHint: $("upload-hint"),
  error: $("error"),
  run: $<HTMLButtonElement>("run"),
  runningCard: $("running-card"),
  sharingLabel: $("sharing-label"),
  sharingFolder: $("sharing-folder"),
  liveLabel: $("live-label"),
  uploadShare: $("upload-share"),
  shareKeyLabel: $("share-key-label"),
  shareKey: $("share-key"),
  copyShareKey: $<HTMLButtonElement>("copy-share-key"),
  shareUploadLink: $<HTMLButtonElement>("share-upload-link"),
  shareQr: $<HTMLButtonElement>("share-qr"),
  shareQrWrap: $("share-qr-wrap"),
  shareQrImg: $<HTMLImageElement>("share-qr-img"),
  urls: $<HTMLUListElement>("urls"),
  networkNote: $("network-note"),
  qrWrap: $("qr-wrap"),
  qr: $<HTMLImageElement>("qr"),
  open: $<HTMLButtonElement>("open"),
  autoStartLabel: $("auto-start-label"),
  autoStart: $<HTMLInputElement>("auto-start"),
  trayLabel: $("tray-label"),
  tray: $<HTMLInputElement>("tray"),
  security: $("security"),
  sponsor: $<HTMLAnchorElement>("sponsor"),
  project: $<HTMLAnchorElement>("project"),
  version: $("version"),
};

let snapshot: Snapshot | null = null;
let locale = "en";
let tab: "share" | "clipboard" | "activity" | "settings" = "share";
let busy = false;
let localError: string | null = null;
let qrFor: string | null = null;
let shareQrUrl: string | null = null;
let selectedUrl: string | null = null;
let passwordTimer: number | null = null;
let pageNameTimer: number | null = null;
let networkNoteTimer: number | null = null;
let networkNote = false;
let portTimer: number | null = null;
let portStatus: "unknown" | "free" | "used" = "unknown";

const portValue = (): number => Number(elements.port.value);

async function checkPort(): Promise<void> {
  if (snapshot?.running) return;
  const port = portValue();
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    portStatus = "unknown";
    apply();
    return;
  }
  try {
    const free = await invoke<boolean>("check_port", { port });
    if (portValue() !== port) return;
    portStatus = free ? "free" : "used";
  } catch {
    portStatus = "unknown";
  }
  apply();
}

function schedulePortCheck(): void {
  if (portTimer !== null) window.clearTimeout(portTimer);
  portTimer = window.setTimeout(() => void checkPort(), 350);
}

async function persistPassword(password: string | null): Promise<void> {
  try {
    snapshot = await invoke<Snapshot>("update_password", { password });
    apply();
  } catch {
    /* keep the field as the user typed it */
  }
}

async function persistPageName(title: string): Promise<void> {
  try {
    snapshot = await invoke<Snapshot>("update_share_title", { title });
    apply();
  } catch {
    /* keep the field as the user typed it */
  }
}

function schedulePasswordSave(): void {
  draft.password = elements.password.value;
  updatePasswordClear();
  if (passwordTimer !== null) window.clearTimeout(passwordTimer);
  const value = elements.password.value || null;
  passwordTimer = window.setTimeout(() => void persistPassword(value), 350);
}

const draft = {
  shares: [] as string[],
  port: 8787,
  password: "",
};

const t = (key: string, vars?: Record<string, string | number>): string =>
  translate(locale, key, vars);

function text() {
  return {
    tagline: t("ui.tagline"),
    running: t("ui.status.running"),
    stopped: t("ui.status.stopped"),
    stopping: t("ui.status.stopping"),
    starting: t("ui.status.starting"),
    folder: t("ui.folder"),
    choose: t("ui.choose"),
    reveal: t("ui.reveal"),
    noFolder: t("ui.no_folder"),
    dropHint: t("ui.drop_hint"),
    port: t("ui.port"),
    portAvailable: t("ui.port_available"),
    portInUse: t("ui.port_in_use"),
    password: t("ui.password"),
    passwordHint: t("ui.password_hint"),
    clear: t("ui.clear"),
    start: t("ui.start"),
    stop: t("ui.stop"),
    urls: t("ui.urls"),
    copy: t("ui.copy"),
    copied: t("ui.copied"),
    qr: t("ui.qr"),
    open: t("ui.open_browser"),
    badgeLan: t("ui.badge_lan"),
    badgeLocal: t("ui.badge_local"),
    autoStart: t("ui.auto_start"),
    tray: t("ui.tray"),
    uploads: t("ui.uploads"),
    uploadKey: t("ui.upload_key"),
    regenerate: t("ui.regenerate"),
    copyLink: t("ui.copy_link"),
    uploadQr: t("ui.upload_qr"),
    maxUpload: t("ui.max_upload"),
    uploadHint: t("ui.upload_hint"),
    sharing: t("ui.sharing"),
    live: t("ui.live"),
    copyKey: t("ui.copy_key"),
    folders: t("ui.folders"),
    addFolder: t("ui.add_folder"),
    remove: t("ui.remove"),
    foldersHint: t("ui.folders_hint"),
    dropAdded: t("ui.drop_added"),
    dropAddedMany: t("ui.drop_added_many"),
    dropKnown: t("ui.drop_known"),
    dropRejected: t("ui.drop_rejected"),
    dropFilesOnly: t("ui.drop_files_only"),
    dropRelease: t("ui.drop_release"),
    tabShare: t("ui.tab_share"),
    tabSettings: t("ui.tab_settings"),
    tabClipboard: t("ui.tab_clipboard"),
    tabActivity: t("ui.tab_activity"),
    clipboardTitle: t("ui.clipboard_title"),
    clipboardHint: t("ui.clipboard_hint"),
    clipboardPaste: t("ui.clipboard_paste"),
    clipboardCopy: t("ui.clipboard_copy"),
    clipboardEmpty: t("ui.clipboard_empty"),
    clipboardOff: t("ui.clipboard_off"),
    clipboardFrom: t("ui.clipboard_from"),
    clipboardMe: t("ui.clipboard_me"),
    clipboardHelp: t("ui.clipboard_help"),
    clipboardSettings: t("ui.clipboard_settings"),
    clipboardSettingsAllow: t("ui.clipboard_settings_allow"),
    clipboardSettingsHint: t("ui.clipboard_settings_hint"),
    activityTitle: t("ui.recent_title"),
    activityHint: t("ui.recent_hint"),
    recentEmpty: t("ui.recent_empty"),
    recentFiles: t("ui.recent_files"),
    recentReceived: t("ui.recent_received"),
    recentDownloaded: t("ui.recent_downloaded"),
    recentPartial: t("ui.recent_partial"),
    groupConnection: t("ui.group_connection"),
    pageName: t("ui.page_name"),
    pageNameHint: t("ui.page_name_hint"),
    groupUploads: t("ui.group_uploads"),
    groupBehavior: t("ui.group_behavior"),
    theme: t("ui.theme"),
    themeAuto: t("ui.theme_auto"),
    themeLight: t("ui.theme_light"),
    themeDark: t("ui.theme_dark"),
    settingsLocked: t("ui.settings_locked"),
    networkChanged: t("ui.network_changed"),
    security: t("ui.security"),
    version: t("ui.version"),
  };
}

function updatePasswordClear(): void {
  elements.passwordClear.hidden = elements.password.value.length === 0;
}

function syncInputs(): void {
  const settings = snapshot?.settings;
  const device = snapshot?.device_name || "LanTransport";
  elements.pageName.placeholder = t("page.share_default", { name: device });
  if (document.activeElement !== elements.pageName) {
    elements.pageName.value = settings?.share_title ?? "";
  }
  elements.port.value = String(settings?.port ?? draft.port);
  elements.password.value = draft.password;
  updatePasswordClear();
  elements.autoStart.checked = settings?.auto_start ?? false;
  elements.tray.checked = settings?.minimize_to_tray ?? true;
  renderFolders();
}

function folderName(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

async function openFolder(path: string): Promise<void> {
  try {
    await invoke("open_folder_command", { path });
  } catch (error) {
    localError = String(error);
    apply();
  }
}

async function revealFile(dir: string, name: string): Promise<void> {
  try {
    await invoke("reveal_path_command", { dir, name });
  } catch (error) {
    localError = String(error);
    apply();
  }
}

function humanSize(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${unit === 0 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`;
}

const FOLDER_GLYPH = '<svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7.5A2.5 2.5 0 0 1 5.5 5h3.4l2 2h7.6A2.5 2.5 0 0 1 21 9.5v8A2.5 2.5 0 0 1 18.5 20h-13A2.5 2.5 0 0 1 3 17.5v-10z"/></svg>';
const FILE_GLYPH = '<svg viewBox="0 0 24 24" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/></svg>';
// Direction lives in an icon so the row stays quiet: an arrow into the tray
// for a file that arrived, out of it for one a visitor downloaded.
const RECEIVED_GLYPH = '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 4v11"/><path d="m7 10 5 5 5-5"/><path d="M5 20h14"/></svg>';
const DOWNLOADED_GLYPH = '<svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 20V9"/><path d="m7 14 5-5 5 5"/><path d="M5 4h14"/></svg>';

function renderRecent(): void {
  const label = text();
  const recent = snapshot?.recent ?? [];
  const rows = recent.map((item) => {
    const files = item.files || 1;
    const row = document.createElement("div");
    row.className = "recent-item";

    const icon = document.createElement("span");
    icon.className = "recent-icon";
    icon.innerHTML = files > 1 ? FOLDER_GLYPH : FILE_GLYPH;

    const name = document.createElement("span");
    name.className = "recent-name";
    name.textContent = item.name || label.recentFiles.replace("{n}", String(files));
    name.title = name.textContent;

    const partial = document.createElement("span");
    partial.className = "recent-partial";
    partial.textContent = label.recentPartial;
    partial.hidden = !item.partial;

    const meta = document.createElement("span");
    meta.className = "recent-meta";
    // Rows survive a restart, so anything older than today needs a date.
    const when = new Date(item.at * 1000);
    const today = new Date();
    const sameDay =
      when.getFullYear() === today.getFullYear() &&
      when.getMonth() === today.getMonth() &&
      when.getDate() === today.getDate();
    const time = sameDay
      ? when.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" })
      : when.toLocaleString(locale, {
          month: "short",
          day: "numeric",
          hour: "2-digit",
          minute: "2-digit",
        });
    const parts = [];
    if (item.name && files > 1) parts.push(label.recentFiles.replace("{n}", String(files)));
    parts.push(humanSize(item.bytes), item.peer, time);
    meta.textContent = parts.join(" · ");
    meta.title = meta.textContent;

    const direction = document.createElement("span");
    direction.className = "recent-dir";
    direction.setAttribute("role", "img");
    direction.setAttribute(
      "aria-label",
      item.kind === "download" ? label.recentDownloaded : label.recentReceived,
    );
    direction.title = direction.getAttribute("aria-label") ?? "";
    direction.innerHTML =
      item.kind === "download" ? DOWNLOADED_GLYPH : RECEIVED_GLYPH;

    const reveal = document.createElement("button");
    reveal.className = "icon-btn";
    reveal.textContent = "↗";
    reveal.title = label.reveal;
    reveal.setAttribute("aria-label", label.reveal);
    reveal.addEventListener("click", () => {
      // A single file is revealed and selected; a folder is opened.
      if (!item.batch && files <= 1) void revealFile(item.dir, item.name);
      else void openFolder(item.dir);
    });

    row.append(icon, name, partial, direction, meta, reveal);
    return row;
  });
  if (!rows.length) {
    const empty = document.createElement("div");
    empty.className = "folders-empty";
    empty.textContent = label.recentEmpty;
    rows.push(empty);
  }
  elements.recent.replaceChildren(...rows);
}

function renderClipboard(): void {
  const label = text();
  const slot = snapshot?.clipboard ?? {};
  const running = snapshot?.running ?? false;
  elements.clipboardText.value = slot.text ?? "";
  elements.clipboardText.placeholder = running ? label.clipboardEmpty : label.clipboardOff;
  if (slot.text) {
    const peer =
      slot.peer === "mac" || !slot.peer ? label.clipboardMe : slot.peer;
    const time = slot.at
      ? new Date(slot.at * 1000).toLocaleTimeString(locale, {
          hour: "2-digit",
          minute: "2-digit",
        })
      : "";
    elements.clipboardMeta.textContent = label.clipboardFrom
      .replace("{peer}", peer)
      .replace("{time}", time);
  } else {
    elements.clipboardMeta.textContent = "";
  }
  elements.clipboardCopy.disabled = !slot.text || !running;
  elements.clipboardPaste.disabled = !running || !elements.allowClipboard.checked;
}

function renderFolders(): void {
  const label = text();
  const rows = draft.shares.map((path, index) => {
    const row = document.createElement("div");
    row.className = "folder-item";
    const name = document.createElement("span");
    name.className = "folder-name";
    name.textContent = folderName(path);
    const full = document.createElement("span");
    full.className = "folder-path";
    full.textContent = path;
    full.title = path;
    row.append(name, full);
    const open = document.createElement("button");
    open.className = "icon-btn";
    open.textContent = "↗";
    open.title = label.reveal;
    open.setAttribute("aria-label", label.reveal);
    open.addEventListener("click", () => void openFolder(path));
    const remove = document.createElement("button");
    remove.className = "icon-btn";
    remove.textContent = "×";
    remove.title = label.remove;
    remove.setAttribute("aria-label", label.remove);
    remove.addEventListener("click", () => {
      draft.shares.splice(index, 1);
      void persistShares();
    });
    row.append(open, remove);
    return row;
  });
  if (!rows.length) {
    const empty = document.createElement("div");
    empty.className = "folders-empty";
    empty.id = "folders-empty";
    const icon = document.createElement("span");
    icon.className = "empty-icon";
    icon.innerHTML = '<svg viewBox="0 0 24 24" width="26" height="26" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7.5A2.5 2.5 0 0 1 5.5 5h3.4l2 2h7.6A2.5 2.5 0 0 1 21 9.5v8A2.5 2.5 0 0 1 18.5 20h-13A2.5 2.5 0 0 1 3 17.5v-10z"/><path d="M12 11v5"/><path d="M9.8 13.8 12 16l2.2-2.2"/></svg>';
    const primary = document.createElement("span");
    primary.className = "empty-title";
    primary.textContent = label.noFolder;
    const hint = document.createElement("span");
    hint.className = "empty-hint";
    hint.textContent = label.dropHint;
    empty.append(icon, primary, hint);
    rows.push(empty);
  }
  elements.folders.replaceChildren(...rows);
}

function apply(): void {
  const label = text();
  const running = snapshot?.running ?? false;
  document.documentElement.lang = locale;
  elements.locale.value = locale;

  elements.tagline.textContent = label.tagline;
  elements.tabShare.textContent = label.tabShare;
  elements.tabClipboard.textContent = label.tabClipboard;
  elements.tabSettings.textContent = label.tabSettings;
  elements.tabActivity.textContent = label.tabActivity;
  elements.activityLabel.textContent = label.activityTitle;
  elements.activityHint.textContent = label.activityHint;
  renderRecent();
  renderClipboard();
  for (const [name, element] of [
    ["share", elements.tabShare],
    ["clipboard", elements.tabClipboard],
    ["activity", elements.tabActivity],
    ["settings", elements.tabSettings],
  ] as const) {
    element.classList.toggle("active", tab === name);
    element.setAttribute("aria-selected", String(tab === name));
  }
  elements.sharePanel.hidden = tab !== "share";
  elements.clipboardPanel.hidden = tab !== "clipboard";
  elements.settingsPanel.hidden = tab !== "settings";
  elements.activityPanel.hidden = tab !== "activity";
  elements.connectionLabel.textContent = label.groupConnection;
  elements.pageNameLabel.textContent = label.pageName;
  elements.pageNameHint.textContent = label.pageNameHint;
  elements.uploadsGroupLabel.textContent = label.groupUploads;
  elements.behaviorLabel.textContent = label.groupBehavior;
  elements.settingsLocked.textContent = label.settingsLocked;
  elements.settingsLocked.hidden = !running;
  elements.foldersLabel.textContent = label.folders;
  elements.foldersHint.textContent = label.foldersHint;
  elements.addFolder.textContent = label.addFolder;
  elements.portLabel.textContent = label.port;
  elements.portState.textContent =
    portStatus === "free" ? label.portAvailable : portStatus === "used" ? label.portInUse : "";
  elements.portState.classList.toggle("warn", portStatus === "used");
  elements.passwordLabel.textContent = label.password;
  elements.passwordHint.textContent = label.passwordHint;
  elements.passwordClear.textContent = "×";
  elements.passwordClear.title = label.clear;
  elements.passwordClear.setAttribute("aria-label", label.clear);
  elements.allowUploadsLabel.textContent = label.uploads;
  elements.uploadKeyLabel.textContent = label.uploadKey;
  elements.regenKey.textContent = label.regenerate;
  elements.maxUploadLabel.textContent = label.maxUpload;
  elements.uploadHint.textContent = label.uploadHint;
  elements.sharingLabel.textContent = label.sharing;
  elements.liveLabel.textContent = label.live;
  elements.shareKeyLabel.textContent = label.uploadKey;
  elements.copyShareKey.textContent = label.copyKey;
  elements.shareUploadLink.textContent = label.copyLink;
  elements.networkNote.hidden = !(running && networkNote);
  elements.networkNote.textContent = label.networkChanged;
  elements.shareQr.textContent = label.uploadQr;
  elements.run.textContent = running ? label.stop : label.start;
  elements.run.classList.toggle("stop", running);
  elements.open.textContent = label.open;
  elements.clipboardLabel.textContent = label.clipboardTitle;
  elements.clipboardHint.textContent = label.clipboardHint;
  elements.clipboardPaste.textContent = label.clipboardPaste;
  elements.clipboardCopy.textContent = label.clipboardCopy;
  elements.clipboardHelp.textContent = label.clipboardHelp;
  elements.clipboardSettingsLabel.textContent = label.clipboardSettings;
  elements.allowClipboardLabel.textContent = label.clipboardSettingsAllow;
  elements.clipboardSettingsHint.textContent = label.clipboardSettingsHint;
  elements.allowClipboard.checked = snapshot?.settings.allow_clipboard ?? true;
  elements.autoStartLabel.textContent = label.autoStart;
  elements.trayLabel.textContent = label.tray;
  elements.theme.setAttribute("aria-label", label.theme);
  const themeOptions: Array<[string, string]> = [
    ["auto", label.themeAuto],
    ["light", label.themeLight],
    ["dark", label.themeDark],
  ];
  for (const [value, text] of themeOptions) {
    const option = elements.theme.querySelector(`option[value="${value}"]`);
    if (option) option.textContent = text;
  }
  elements.theme.value = snapshot?.settings.theme ?? "auto";
  elements.security.textContent = label.security;
  elements.version.textContent = snapshot
    ? `${label.version} ${snapshot.version} · ${snapshot.platform}`
    : "";

  const settings = snapshot?.settings;
  elements.setupCard.hidden = running;
  elements.runningCard.hidden = !running;
  const shares = settings?.shares ?? [];
  elements.sharingFolder.textContent = shares.length > 1
    ? `${folderName(shares[0])} +${shares.length - 1}`
    : (shares[0] ?? "");
  const shareUploads = running
    && (settings?.allow_uploads ?? false)
    && Boolean(settings?.upload_key);
  elements.uploadShare.hidden = !shareUploads;
  if (!shareUploads) {
    elements.shareQrWrap.hidden = true;
    shareQrUrl = null;
  }
  elements.shareKey.textContent = settings?.upload_key ?? "";
  elements.allowUploads.checked = settings?.allow_uploads ?? false;
  elements.uploadSettings.hidden = !(settings?.allow_uploads ?? false);
  elements.uploadKey.textContent = settings?.upload_key || "—";
  elements.copyKey.textContent = label.copy;
  elements.copyKey.disabled = !settings?.upload_key;
  if (document.activeElement !== elements.maxUpload) {
    elements.maxUpload.value = String(settings?.max_upload_mb ?? 4096);
  }

  elements.status.classList.toggle("on", running);
  elements.statusText.textContent = busy
    ? running
      ? label.stopping
      : label.starting
    : running
      ? label.running
      : label.stopped;

  const portInvalid = !Number.isInteger(portValue()) || portValue() < 1 || portValue() > 65535;
  elements.run.disabled =
    busy || (!running && (draft.shares.length === 0 || portInvalid || portStatus === "used"));

  for (const control of [
    elements.addFolder,
    elements.port,
    elements.password,
  ]) {
    (control as HTMLInputElement | HTMLButtonElement).disabled = running || busy;
  }

  renderUrls();
  renderError();
  renderFolders();

  if (running) {
    const current = selectedUrlValue();
    if (current) void ensureQr(current, label.qr);
  }
  document.title = running && snapshot?.port ? `LanTransport · :${snapshot.port}` : "LanTransport";
}

function isLoopback(url: string): boolean {
  return url.includes("127.0.0.1") || url.includes("localhost") || url.includes("[::1]");
}

function selectedUrlValue(): string | null {
  const urls = snapshot?.urls ?? [];
  if (selectedUrl && urls.includes(selectedUrl)) return selectedUrl;
  return urls.find((url) => !isLoopback(url)) ?? urls[0] ?? null;
}

async function ensureQr(url: string, alt: string): Promise<void> {
  if (qrFor === url && elements.qr.src) return;
  try {
    const dataUrl = await QRCode.toDataURL(url, {
      margin: 1,
      width: 336,
      color: { dark: "#101828", light: "#ffffff" },
    });
    elements.qr.src = dataUrl;
    elements.qr.alt = alt;
    qrFor = url;
  } catch {
    qrFor = null;
  }
}

function renderUrls(): void {
  const urls = snapshot?.urls ?? [];
  const current = selectedUrlValue();
  const key = `${urls.join("|")}#${current ?? ""}`;
  if (elements.urls.dataset.key === key) return;
  elements.urls.dataset.key = key;
  const label = text();
  elements.urls.replaceChildren(
    ...urls.map((url) => {
      const item = document.createElement("li");
      item.classList.toggle("selected", url === current);
      item.tabIndex = 0;
      item.setAttribute("role", "button");
      item.setAttribute("aria-selected", String(url === current));
      item.addEventListener("click", (event) => {
        if ((event.target as HTMLElement).closest("button")) return;
        selectedUrl = url;
        apply();
      });
      item.addEventListener("keydown", (event) => {
        if (event.key !== "Enter" && event.key !== " ") return;
        event.preventDefault();
        selectedUrl = url;
        apply();
      });
      const text = document.createElement("span");
      text.className = "url";
      text.textContent = url;
      const badge = document.createElement("span");
      badge.className = "src";
      badge.textContent = isLoopback(url) ? label.badgeLocal : label.badgeLan;
      const button = document.createElement("button");
      button.className = "btn copy";
      button.dataset.url = url;
      button.textContent = label.copy;
      item.append(text, badge, button);
      return item;
    }),
  );
  qrFor = null;
}

function renderError(): void {
  const code = localError ?? snapshot?.last_error ?? null;
  if (!code) {
    elements.error.hidden = true;
    return;
  }
  elements.error.hidden = false;
  const message = t(`error.${code}`);
  elements.error.textContent = message === `error.${code}` ? code : message;
}

async function start(): Promise<void> {
  if (!draft.shares.length) {
    localError = "no_folder";
    apply();
    return;
  }
  busy = true;
  localError = null;
  apply();
  try {
    snapshot = await invoke<Snapshot>("start_sharing", {
      shares: draft.shares,
      port: Number(elements.port.value),
      password: elements.password.value || null,
    });
    syncInputs();
  } catch (error) {
    localError = String(error);
  }
  busy = false;
  apply();
}

async function stop(): Promise<void> {
  busy = true;
  localError = null;
  apply();
  try {
    snapshot = await invoke<Snapshot>("stop_sharing");
    syncInputs();
    void checkPort();
  } catch (error) {
    localError = String(error);
  }
  busy = false;
  apply();
}

function applyTheme(theme: string): void {
  const root = document.documentElement;
  if (theme === "light" || theme === "dark") {
    root.dataset.theme = theme;
  } else {
    delete root.dataset.theme;
  }
  // Match the native title bar too; unavailable on some platforms, hence the catch.
  void (async () => {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await getCurrentWindow().setTheme(theme === "auto" ? null : (theme as "light" | "dark"));
    } catch {
      /* preview browser or platform without theming */
    }
  })();
}

async function persistShares(): Promise<void> {
  try {
    snapshot = await invoke<Snapshot>("update_prefs", { shares: [...draft.shares] });
    draft.shares = [...snapshot.settings.shares];
    localError = null;
  } catch (error) {
    localError = String(error);
  }
  apply();
}

async function updatePrefs(patch: Record<string, unknown>): Promise<void> {
  try {
    snapshot = await invoke<Snapshot>("update_prefs", patch);
    apply();
  } catch (error) {
    localError = String(error);
    apply();
  }
}

async function addFolder(): Promise<void> {
  const selected = await open({
    directory: true,
    multiple: false,
    title: text().folders,
    defaultPath: draft.shares[draft.shares.length - 1] ?? undefined,
  });
  if (typeof selected === "string" && !draft.shares.includes(selected)) {
    draft.shares.push(selected);
    localError = null;
    void persistShares();
  }
}

async function flashCopy(value: string, button: HTMLButtonElement): Promise<void> {
  try {
    await writeText(value);
    const original = button.textContent;
    button.textContent = text().copied;
    button.classList.remove("pop");
    void button.offsetWidth; // restart the animation if it is already running
    button.classList.add("pop");
    window.setTimeout(() => {
      button.textContent = original;
      button.classList.remove("pop");
    }, 1200);
  } catch {
    localError = "io";
    apply();
  }
}

async function updateUpload(regenerate = false): Promise<void> {
  try {
    snapshot = await invoke<Snapshot>("update_upload", {
      allowUploads: elements.allowUploads.checked,
      maxUploadMb: Math.max(1, Math.min(1048576, Number(elements.maxUpload.value) || 4096)),
      regenerate,
    });
    localError = null;
  } catch (error) {
    localError = String(error);
  }
  apply();
}

function copyUploadLink(): void {
  const key = snapshot?.settings.upload_key;
  const urls = snapshot?.urls ?? [];
  if (!snapshot?.running || !key) {
    localError = "not_running";
    apply();
    return;
  }
  const base = urls.find((value) => !isLoopback(value)) ?? urls[0];
  void flashCopy(`${base}/?key=${encodeURIComponent(key)}`, elements.shareUploadLink);
}



async function boot(): Promise<void> {
  snapshot = await invoke<Snapshot>("get_snapshot");
  const stored = snapshot.settings.locale;
  locale = stored === "auto" ? detectLocale() : normalizeLocale(stored);
  draft.shares = [...snapshot.settings.shares];
  draft.port = snapshot.settings.port;
  draft.password = snapshot.settings.password ?? "";

  if (stored !== locale) {
    snapshot = await invoke<Snapshot>("update_prefs", { locale });
  }

  applyTheme(snapshot.settings.theme);

  elements.theme.replaceChildren(
    ...["auto", "light", "dark"].map((value) => {
      const option = document.createElement("option");
      option.value = value;
      return option;
    }),
  );

  elements.locale.replaceChildren(
    ...LANGUAGES.map((language) => {
      const option = document.createElement("option");
      option.value = language.code;
      option.textContent = language.name;
      return option;
    }),
  );

  syncInputs();
  apply();
  void checkPort();

  // The unit of sharing is a folder, but a drag carries files just as happily.
  // Answer the whole window while the item still hovers — the same overlay the
  // shared page uses — and confirm the drop with a short toast.
  const showDropOverlay = (mode: "accept" | "reject" | null): void => {
    if (mode === null) {
      elements.dropOverlay.hidden = true;
      return;
    }
    elements.dropOverlay.hidden = false;
    elements.dropOverlay.classList.toggle("reject", mode === "reject");
    elements.dropOverlayText.textContent =
      mode === "reject" ? text().dropFilesOnly : text().dropRelease;
  };
  let toastTimer: number | null = null;
  const showDropToast = (message: string, reject = false): void => {
    elements.dropToast.textContent = message;
    elements.dropToast.classList.toggle("reject", reject);
    elements.dropToast.classList.add("show");
    if (toastTimer !== null) window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(() => {
      toastTimer = null;
      elements.dropToast.classList.remove("show");
    }, reject ? 2600 : 1400);
  };

  await listen<{ paths?: string[] }>("tauri://drag-enter", (event) => {
    const paths = event.payload?.paths ?? [];
    if (!paths.length) {
      showDropOverlay(null);
      return;
    }
    void invoke<[number, number]>("inspect_drop", { paths }).then(([folders]) => {
      showDropOverlay(folders > 0 ? "accept" : "reject");
    });
  });
  await listen("tauri://drag-leave", () => showDropOverlay(null));

  await listen<[string[], number, number]>("drop-result", (event) => {
    const [added, known, rejected] = event.payload;
    const label = text();
    showDropOverlay(null);
    if (rejected > 0) {
      showDropToast(label.dropRejected.replace("{count}", String(rejected)), true);
    } else if (added.length === 1) {
      showDropToast(label.dropAdded.replace("{name}", folderName(added[0])));
    } else if (added.length > 1) {
      showDropToast(label.dropAddedMany.replace("{count}", String(added.length)));
    } else if (known > 0) {
      showDropToast(label.dropKnown);
    }
  });

  await listen<Snapshot>("snapshot", (event) => {
    const previous = snapshot;
    const wasRunning = previous?.running ?? false;
    const previousShares = JSON.stringify(previous?.settings.shares ?? []);
    snapshot = event.payload;
    if (wasRunning !== snapshot.running) {
      syncInputs();
    } else if (
      previousShares !== JSON.stringify(snapshot.settings.shares) &&
      // Only adopt the external list when the fields on screen have no edits of
      // their own; a folder dropped on the window must not wipe a half-typed key.
      JSON.stringify(draft.shares) === previousShares
    ) {
      draft.shares = [...snapshot.settings.shares];
      renderFolders();
    }
    const urlsChanged =
      wasRunning && JSON.stringify(previous?.urls ?? []) !== JSON.stringify(snapshot.urls);
    if (urlsChanged) {
      networkNote = true;
      if (networkNoteTimer !== null) window.clearTimeout(networkNoteTimer);
      networkNoteTimer = window.setTimeout(() => {
        networkNote = false;
        apply();
      }, 8000);
    }
    apply();
  });
  elements.locale.addEventListener("change", () => {
    locale = normalizeLocale(elements.locale.value);
    void updatePrefs({ locale });
  });
}

elements.addFolder.addEventListener("click", () => void addFolder());
elements.port.addEventListener("input", schedulePortCheck);
elements.port.addEventListener("blur", () => void checkPort());
elements.password.addEventListener("input", schedulePasswordSave);
elements.pageName.addEventListener("input", () => {
  if (pageNameTimer !== null) window.clearTimeout(pageNameTimer);
  const value = elements.pageName.value;
  pageNameTimer = window.setTimeout(() => void persistPageName(value), 350);
});
elements.passwordClear.addEventListener("click", () => {
  elements.password.value = "";
  draft.password = "";
  updatePasswordClear();
  if (passwordTimer !== null) window.clearTimeout(passwordTimer);
  void persistPassword(null);
  elements.password.focus();
});
elements.tabClipboard.addEventListener("click", () => {
  tab = "clipboard";
  apply();
});
elements.allowClipboard.addEventListener("change", () => {
  void invoke("update_clipboard", { allow: elements.allowClipboard.checked })
    .then((next) => {
      snapshot = next as Snapshot;
      localError = null;
    })
    .catch((error) => {
      localError = String(error);
    })
    .finally(() => apply());
});
elements.clipboardPaste.addEventListener("click", () => {
  void invoke("clipboard_paste")
    .then((next) => {
      snapshot = next as Snapshot;
      localError = null;
    })
    .catch((error) => {
      localError = String(error);
    })
    .finally(() => apply());
});
elements.clipboardCopy.addEventListener("click", () => {
  void invoke("clipboard_copy")
    .then((next) => {
      snapshot = next as Snapshot;
      localError = null;
    })
    .catch((error) => {
      localError = String(error);
    })
    .finally(() => apply());
});
elements.tabShare.addEventListener("click", () => {
  tab = "share";
  apply();
});
elements.tabSettings.addEventListener("click", () => {
  tab = "settings";
  apply();
});
elements.tabActivity.addEventListener("click", () => {
  tab = "activity";
  apply();
});
elements.run.addEventListener("click", () => {
  if (snapshot?.running) void stop();
  else void start();
});
elements.password.addEventListener("keydown", (event) => {
  if (event.key === "Enter" && !snapshot?.running) void start();
});
elements.urls.addEventListener("click", (event) => {
  const button = (event.target as HTMLElement).closest<HTMLButtonElement>("button.copy");
  if (button?.dataset.url) void flashCopy(button.dataset.url, button);
});
elements.sponsor.addEventListener("click", (event) => {
  event.preventDefault();
  void openUrl("https://github.com/welpher/lantransport/blob/main/SUPPORT.md");
});
elements.project.addEventListener("click", (event) => {
  event.preventDefault();
  void openUrl("https://github.com/welpher/lantransport");
});
elements.open.addEventListener("click", () => {
  const url = selectedUrlValue();
  if (url) void openUrl(url);
});
elements.allowUploads.addEventListener("change", () => void updateUpload());
elements.regenKey.addEventListener("click", () => void updateUpload(true));
elements.maxUpload.addEventListener("change", () => void updateUpload());
elements.copyKey.addEventListener("click", () => {
  const key = snapshot?.settings.upload_key;
  if (key) void flashCopy(key, elements.copyKey);
});
elements.copyShareKey.addEventListener("click", () => {
  const key = snapshot?.settings.upload_key;
  if (key) void flashCopy(key, elements.copyShareKey);
});
elements.shareUploadLink.addEventListener("click", copyUploadLink);
elements.shareQr.addEventListener("click", () => {
  void (async () => {
    if (shareQrUrl) {
      elements.shareQrWrap.hidden = true;
      shareQrUrl = null;
      return;
    }
    const key = snapshot?.settings.upload_key;
    const base = selectedUrlValue();
    if (!key || !base) {
      localError = "not_running";
      apply();
      return;
    }
    const url = `${base}/?key=${encodeURIComponent(key)}`;
    const dataUrl = await QRCode.toDataURL(url, {
      margin: 1,
      width: 336,
      color: { dark: "#101828", light: "#ffffff" },
    });
    elements.shareQrImg.src = dataUrl;
    elements.shareQrWrap.hidden = false;
    shareQrUrl = url;
  })();
});
elements.autoStart.addEventListener("change", () => {
  void updatePrefs({ autoStart: elements.autoStart.checked });
});
elements.tray.addEventListener("change", () => {
  void updatePrefs({ minimizeToTray: elements.tray.checked });
});
elements.theme.addEventListener("change", () => {
  applyTheme(elements.theme.value);
  void updatePrefs({ theme: elements.theme.value });
});

void boot();
