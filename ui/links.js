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

/**
 * Reads a pasted YouTube link or bare video id.
 * Returns {type: "video", id}, {type: "playlist", id, videoId} or null.
 */
export function parseLink(text) {
  const input = text.trim();
  if (VIDEO_ID.test(input)) return { type: "video", id: input };

  let url;
  try {
    url = new URL(/^https?:\/\//i.test(input) ? input : `https://${input}`);
  } catch {
    return null;
  }
  if (!HOSTS.has(url.hostname.toLowerCase())) return null;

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
