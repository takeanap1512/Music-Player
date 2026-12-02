import { parseLink } from "./links.js";
import * as Q from "./queue.js";
import { createPlayer, playlistIds } from "./player.js";

const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

const queue = Q.createQueue();
const settings = { volume: 70, alwaysOnTop: false };
let player = null;
let playing = false;
let errorStreak = 0;

const thumbnail = (id) => `https://i.ytimg.com/vi/${id}/default.jpg`;
const label = (track) => track.title || `Video ${track.id}`;

function say(message, isError = false) {
  const status = $("status");
  status.textContent = message;
  status.classList.toggle("error", isError);
}

// ---- playback ----

function load(index, { autoplay = true } = {}) {
  const track = queue.tracks[index];
  if (!track || !player) return;
  if (autoplay) player.loadVideoById(track.id);
  else player.cueVideoById(track.id);
  render();
}

function playAt(index) {
  errorStreak = 0;
  Q.select(queue, index);
  load(index);
}

function stop() {
  player?.stopVideo();
  playing = false;
  render();
}

function skip(auto = false) {
  const index = Q.next(queue, { auto });
  if (index === null) return stop();
  Q.select(queue, index);
  load(index);
}

function back() {
  const index = Q.previous(queue);
  if (index !== null) load(index);
}

function togglePlay() {
  if (!player || !queue.tracks.length) return;
  if (queue.current === null) return playAt(0);
  if (playing) player.pauseVideo();
  else player.playVideo();
}

function onState(state, states) {
  playing = state === states.PLAYING || state === states.BUFFERING;
  if (state === states.PLAYING) {
    errorStreak = 0;
    say("");
    const track = queue.tracks[queue.current];
    const data = player.getVideoData?.();
    if (track && data?.video_id === track.id && data.title && !track.title) {
      track.title = data.title;
      track.channel = data.author ?? "";
    }
  }
  if (state === states.ENDED) skip(true);
  render();
}

function onError(code) {
  const track = queue.tracks[queue.current];
  const reason = code === 101 || code === 150 ? "chủ video không cho phát nhúng" : `lỗi ${code}`;
  say(`Bỏ qua "${track ? label(track) : "video"}": ${reason}.`, true);
  errorStreak += 1;
  // Give up once every track has failed in a row.
  if (errorStreak >= queue.tracks.length) return;
  const index = Q.next(queue);
  if (index !== null && index !== queue.current) {
    Q.select(queue, index);
    load(index);
  }
}

// ---- adding links ----

let resolving = false;

/** Fills in missing titles one request at a time. */
async function resolveTitles() {
  if (resolving) return;
  resolving = true;
  const tried = new Set();
  let track;
  while ((track = queue.tracks.find((t) => !t.title && !tried.has(t.uid)))) {
    tried.add(track.uid);
    try {
      const info = await invoke("video_info", { id: track.id });
      track.title = info.title;
      track.channel = info.channel;
      render();
    } catch {
      // The title is filled from the player when the track is played.
    }
  }
  resolving = false;
}

function enqueue(tracks, { startAt = 0 } = {}) {
  const wasEmpty = queue.tracks.length === 0;
  const first = Q.add(queue, tracks);
  if (wasEmpty) playAt(first + startAt);
  else render();
  resolveTitles();
}

async function addLink(text) {
  const link = parseLink(text);
  if (!link) {
    say("Không nhận ra link YouTube này.", true);
    return false;
  }
  if (link.type === "video") {
    enqueue([{ id: link.id }]);
    say("Đã thêm vào hàng đợi.");
    return true;
  }
  say("Đang đọc playlist…");
  try {
    const ids = await playlistIds(link.id);
    const startAt = Math.max(ids.indexOf(link.videoId), 0);
    enqueue(ids.map((id) => ({ id })), { startAt });
    say(`Đã thêm ${ids.length} bài.`);
    return true;
  } catch (error) {
    say(error.message, true);
    return false;
  }
}

// ---- rendering ----

function button(text, title, onClick) {
  const el = document.createElement("button");
  el.type = "button";
  el.textContent = text;
  el.title = title;
  el.setAttribute("aria-label", title);
  el.addEventListener("click", onClick);
  return el;
}

function createRow(track) {
  const item = document.createElement("li");
  const at = () => queue.tracks.indexOf(track);

  const pick = button("", "Phát", () => playAt(at()));
  pick.className = "pick";
  const image = document.createElement("img");
  image.src = thumbnail(track.id);
  image.alt = "";
  image.loading = "lazy";
  const text = document.createElement("span");
  const title = document.createElement("strong");
  const channel = document.createElement("small");
  text.append(title, channel);
  pick.append(image, text);

  item.append(
    pick,
    button("↑", "Đưa lên", () => { Q.move(queue, at(), -1); render(); }),
    button("↓", "Đưa xuống", () => { Q.move(queue, at(), 1); render(); }),
    button("✕", "Xoá khỏi hàng đợi", () => removeAt(at())),
  );
  return { item, pick, title, channel };
}

const rows = new WeakMap();

// Rows are reused so that long playlists are not rebuilt on every player event.
function renderQueue() {
  const items = queue.tracks.map((track, index) => {
    let row = rows.get(track);
    if (!row) rows.set(track, (row = createRow(track)));
    if (row.title.textContent !== label(track)) {
      row.title.textContent = label(track);
      row.pick.title = `Phát ${label(track)}`;
      row.pick.setAttribute("aria-label", row.pick.title);
    }
    if (row.channel.textContent !== track.channel) row.channel.textContent = track.channel;
    row.item.toggleAttribute("aria-current", index === queue.current);
    return row.item;
  });
  const list = $("queue");
  const changed = list.children.length !== items.length || items.some((item, i) => list.children[i] !== item);
  if (changed) list.replaceChildren(...items);
}

function removeAt(index) {
  const wasPlaying = playing;
  if (Q.remove(queue, index)) {
    if (queue.current === null) return stop();
    return load(queue.current, { autoplay: wasPlaying });
  }
  render();
}

const REPEAT_LABEL = { off: "Lặp: tắt", all: "Lặp: tất cả", one: "Lặp: 1 bài" };

function render() {
  const track = queue.tracks[queue.current];
  $("now").textContent = track ? label(track) : "Chưa phát bài nào";
  $("toggle").textContent = playing ? "Tạm dừng" : "Phát";
  $("shuffle").setAttribute("aria-pressed", String(queue.shuffle));
  $("repeat").textContent = REPEAT_LABEL[queue.repeat];
  $("pin").setAttribute("aria-pressed", String(settings.alwaysOnTop));
  renderQueue();
  $("empty").hidden = queue.tracks.length > 0;
}

// ---- wiring ----

$("add").addEventListener("submit", async (event) => {
  event.preventDefault();
  const input = $("link");
  if (await addLink(input.value)) input.value = "";
});
$("toggle").addEventListener("click", togglePlay);
$("next").addEventListener("click", () => skip());
$("prev").addEventListener("click", back);
$("shuffle").addEventListener("click", () => {
  queue.shuffle = !queue.shuffle;
  queue.history = [];
  render();
});
$("repeat").addEventListener("click", () => {
  queue.repeat = { off: "all", all: "one", one: "off" }[queue.repeat];
  render();
});
$("volume").addEventListener("input", (event) => {
  settings.volume = Number(event.target.value);
  player?.setVolume(settings.volume);
});
$("pin").addEventListener("click", async () => {
  const enabled = !settings.alwaysOnTop;
  await invoke("set_always_on_top", { enabled });
  settings.alwaysOnTop = enabled;
  render();
});

async function start() {
  $("volume").value = settings.volume;
  render();
  try {
    player = await createPlayer($("player"), { onState, onError });
    player.setVolume(settings.volume);
    if (queue.current !== null) load(queue.current, { autoplay: false });
  } catch (error) {
    say(error.message, true);
  }
}

start();
