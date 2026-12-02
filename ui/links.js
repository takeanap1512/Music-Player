const VIDEO_ID = /^[A-Za-z0-9_-]{11}$/;
const LIST_ID = /^[A-Za-z0-9_-]{12,}$/;
const HOSTS = new Set([
  "youtube.com",
  "www.youtube.com",
  "m.youtube.com",
  "music.youtube.com",
  "youtu.be",
  "www.youtube-nocookie.com",
]);

function toUrl(input) {
  try {
    return new URL(/^https?:\/\//i.test(input) ? input : `https://${input}`);
  } catch {
    return null;
  }
}

const SC_HOSTS = new Set(["soundcloud.com", "www.soundcloud.com", "m.soundcloud.com"]);
const SC_PAGES = new Set(["discover", "search", "stream", "you", "charts", "upload", "settings", "messages", "tags", "pages"]);
const SC_PROFILE_TABS = new Set(["albums", "sets", "tracks", "likes", "reposts", "popular-tracks", "followers", "following", "comments"]);

/**
 * Reads a pasted SoundCloud link.
 * Returns {type: "track" | "set" | "short", url} or null.
 */
export function parseSoundCloud(text) {
  const url = toUrl(text.trim());
  if (!url) return null;
  const host = url.hostname.toLowerCase();
  const parts = url.pathname.split("/").filter(Boolean);

  if (host === "on.soundcloud.com") {
    return parts.length === 1 ? { type: "short", url: `https://on.soundcloud.com/${parts[0]}` } : null;
  }
  if (host === "api.soundcloud.com") {
    const track = parts.length === 2 && parts[0] === "tracks" && /^\d+$/.test(parts[1]);
    return track ? { type: "track", url: `https://api.soundcloud.com/tracks/${parts[1]}` } : null;
  }
  if (!SC_HOSTS.has(host) || parts.length < 2 || SC_PAGES.has(parts[0])) return null;

  // Private share links carry an extra "s-..." segment that has to be kept.
  const ends = (length) => parts.length === length || (parts.length === length + 1 && parts[length].startsWith("s-"));
  const clean = `https://soundcloud.com/${parts.join("/")}`;
  if (parts[1] === "sets") return parts.length > 2 && ends(3) ? { type: "set", url: clean } : null;
  return !SC_PROFILE_TABS.has(parts[1]) && ends(2) ? { type: "track", url: clean } : null;
}

/**
 * Reads a pasted YouTube link or bare video id.
 * Returns {type: "video", id}, {type: "playlist", id, videoId} or null.
 */
export function parseLink(text) {
  const input = text.trim();
  if (VIDEO_ID.test(input)) return { type: "video", id: input };

  const url = toUrl(input);
  if (!url || !HOSTS.has(url.hostname.toLowerCase())) return null;

  const parts = url.pathname.split("/").filter(Boolean);
  let videoId = url.searchParams.get("v");
  if (url.hostname === "youtu.be") videoId = parts[0];
  else if (["shorts", "embed", "live"].includes(parts[0])) videoId = parts[1];
  if (!VIDEO_ID.test(videoId ?? "")) videoId = null;

  const list = url.searchParams.get("list");
  // "RD..." lists are generated mixes that the embedded player cannot enumerate.
  if (list && LIST_ID.test(list) && !(list.startsWith("RD") && videoId)) {
    return { type: "playlist", id: list, videoId };
  }
  return videoId ? { type: "video", id: videoId } : null;
}
