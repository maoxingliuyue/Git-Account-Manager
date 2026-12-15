const REPO = "maoxingliuyue/Git-Account-Manager";
const FALLBACK_VERSION = "v0.1.0";

function classifyAssets(assets) {
  const result = {
    winExe: null,
    winMsi: null,
    macArm: null,
    macIntel: null,
    all: [],
  };

  for (const a of assets || []) {
    const name = String(a.name || "");
    const lower = name.toLowerCase();
    const item = {
      name,
      size: a.size || 0,
      downloads: a.download_count || 0,
      url: a.browser_download_url,
    };
    result.all.push(item);

    if (lower.endsWith(".exe")) {
      result.winExe = item;
    } else if (lower.endsWith(".msi")) {
      result.winMsi = item;
    } else if (lower.endsWith(".dmg")) {
      if (lower.includes("aarch64") || lower.includes("arm64")) {
        result.macArm = item;
      } else if (lower.includes("x64") || lower.includes("x86_64") || lower.includes("intel")) {
        result.macIntel = item;
      } else if (!result.macArm) {
        result.macArm = item;
      }
    }
  }
  return result;
}

async function fetchLatestRelease() {
  const headers = {
    Accept: "application/vnd.github+json",
    "User-Agent": "Git-Account-Manager-Website/1.0 (+https://github.com/maoxingliuyue/Git-Account-Manager)",
  };

  const ghOpts = { headers, cf: { cacheTtl: 300, cacheEverything: true } };

  let release = null;
  const latestRes = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, ghOpts);
  if (latestRes.ok) {
    release = await latestRes.json();
  } else if (latestRes.status === 404) {
    // 兼容仅存在 prerelease 的情况
    const listRes = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=1`, ghOpts);
    if (listRes.ok) {
      const list = await listRes.json();
      if (Array.isArray(list) && list.length > 0) {
        release = list[0];
      }
    }
  }

  let stars = null;
  try {
    const repoRes = await fetch(`https://api.github.com/repos/${REPO}`, ghOpts);
    if (repoRes.ok) {
      const repoJson = await repoRes.json();
      stars = typeof repoJson.stargazers_count === "number" ? repoJson.stargazers_count : null;
    }
  } catch {
    // 忽略星标获取失败
  }

  if (!release) {
    return {
      hasRelease: false,
      repo: REPO,
      tag: FALLBACK_VERSION,
      name: `Git Account Manager ${FALLBACK_VERSION}`,
      publishedAt: null,
      releaseUrl: `https://github.com/${REPO}/releases`,
      stars,
      assets: classifyAssets([]),
    };
  }

  return {
    hasRelease: true,
    repo: REPO,
    tag: release.tag_name || FALLBACK_VERSION,
    name: release.name || release.tag_name || FALLBACK_VERSION,
    publishedAt: release.published_at || null,
    releaseUrl: release.html_url || `https://github.com/${REPO}/releases`,
    stars,
    assets: classifyAssets(release.assets),
  };
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);

    if (url.pathname === "/api/release") {
      if (request.method !== "GET" && request.method !== "HEAD") {
        return new Response("Method Not Allowed", { status: 405 });
      }
      try {
        const data = await fetchLatestRelease();
        return new Response(JSON.stringify(data), {
          headers: {
            "Content-Type": "application/json; charset=utf-8",
            "Cache-Control": "public, max-age=300, stale-while-revalidate=600",
          },
        });
      } catch (err) {
        console.error(
          JSON.stringify({
            event: "release_fetch_failed",
            message: err instanceof Error ? err.message : String(err),
          })
        );
        return new Response(
          JSON.stringify({
            hasRelease: false,
            repo: REPO,
            tag: FALLBACK_VERSION,
            name: `Git Account Manager ${FALLBACK_VERSION}`,
            publishedAt: null,
            releaseUrl: `https://github.com/${REPO}/releases`,
            stars: null,
            assets: classifyAssets([]),
          }),
          {
            status: 200,
            headers: {
              "Content-Type": "application/json; charset=utf-8",
              "Cache-Control": "public, max-age=60",
            },
          }
        );
      }
    }

    if (env.ASSETS) {
      return env.ASSETS.fetch(request);
    }

    return new Response("Not Found", { status: 404 });
  },
};
