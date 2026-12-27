import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";

// Writes the landing page's release.json (live on the gh-pages branch) from a
// published release, so the site shows the latest versions and direct asset
// links without calling the GitHub API from the visitor's browser.

const tag = process.argv[2] ?? process.env.RELEASE_TAG;
const out = process.argv[3];
if (!tag || !out) {
  console.error("usage: node scripts/update-site.mjs v0.1.1 release.json");
  process.exit(1);
}

const repo = process.env.GITHUB_REPOSITORY ?? "welpher/lantransport";
const release = JSON.parse(
  execFileSync("gh", ["api", `repos/${repo}/releases/tags/${tag}`], { encoding: "utf8" }),
);

const find = (suffix) =>
  release.assets.find((entry) => entry.name.endsWith(suffix))?.browser_download_url ?? null;

const assets = {
  dmg: find("_universal.dmg"),
  exe: find("_x64-setup.exe"),
  msi: find("_x64_en-US.msi"),
  zip: find("_x64-portable.zip"),
  appimage: find("_amd64.AppImage"),
  deb: find("_amd64.deb"),
  rpm: find(".x86_64.rpm"),
};
for (const [key, value] of Object.entries(assets)) {
  if (!value) delete assets[key];
}

const data = {
  tag: release.tag_name,
  published_at: release.published_at,
  assets,
};

writeFileSync(out, `${JSON.stringify(data, null, 2)}\n`);
console.log(`wrote ${out} for ${data.tag}`);
