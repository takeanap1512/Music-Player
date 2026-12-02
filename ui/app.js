import { parseLink } from "./links.js";
import * as Q from "./queue.js";
import { createPlayer, playlistIds } from "./player.js";
import { setIcon } from "./icons.js";

const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

let queue = Q.createQueue();
const settings = { volume: 70, alwaysOnTop: false, compact: false };
let hasApiKey = false;
let player = null;
let playing = false;
let errorStreak = 0;

const thumbnail = (id) => `https://i.ytimg.com/vi/${id}/default.jpg`;
const label = (track) => track.title || `Video ${track.id}`;

let statusTimer;

/** Shows a short message that goes away by itself. Messages ending in "…" stay until replaced. */
function say(message, isError = false) {
  const status = $("status");
  status.textContent = message;
  status.classList.toggle("error", isError);
  clearTimeout(statusTimer);
  if (message && !message.endsWith("…")) statusTimer = setTimeout(() => say(""), isError ? 6000 : 3000);
}

// ---- persistence ----

let savedState = null; // stays null until loading succeeds, so a failed load never overwrites the file
let saveTimer;

const snapshot = () => ({
  ...settings,
  shuffle: queue.shuffle,
  repeat: queue.repeat,
  current: queue.current,
  queue: queue.tracks.map(({ id, title, channel }) => ({ id, title, channel })),
});

function persist() {
  if (savedState === null) return;
  clearTimeout(saveTimer);
  saveTimer = setTimeout(async () => {
    const state = snapshot();
    const text = JSON.stringify(state);
    if (text === savedState) return;
    try {
      await invoke("save_state", { player: state });
      savedState = text;
    } catch (error) {
      say(String(error), true);
    }
  }, 400);
}

async function restore() {
  try {
    const { player: saved, hasApiKey: key } = await invoke("load_state");
    const { volume, alwaysOnTop, compact } = saved;
    Object.assign(settings, { volume, alwaysOnTop, compact });
    queue = Q.createQueue(saved);
    hasApiKey = key;
    savedState = JSON.stringify(snapshot());
  } catch (error) {
    say(String(error), true);
  }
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
  say(`Bỏ qua "${track ? label(track) : "video"}": ${reason}`, true);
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
    say("Không nhận ra link YouTube này", true);
    return false;
  }
  if (link.type === "video") {
    enqueue([{ id: link.id }]);
    say("Đã thêm vào hàng đợi");
    return true;
  }
  say("Đang đọc playlist…");
  try {
    const ids = await playlistIds(link.id);
    const startAt = Math.max(ids.indexOf(link.videoId), 0);
    enqueue(ids.map((id) => ({ id })), { startAt });
    say(`Đã thêm ${ids.length} bài`);
    return true;
  } catch (error) {
    say(error.message, true);
    return false;
  }
}

// ---- rendering ----

function describe(element, text) {
  element.title = text;
  element.setAttribute("aria-label", text);
}

function iconButton(icon, text, onClick) {
  const el = document.createElement("button");
  el.type = "button";
  el.className = "icon";
  setIcon(el, icon);
  describe(el, text);
  el.addEventListener("click", onClick);
  return el;
}

/** Thumbnail with title and channel, shared by the queue and the search results. */
function media(element, id) {
  element.classList.add("media");
  const image = document.createElement("img");
  image.src = thumbnail(id);
  image.alt = "";
  image.loading = "lazy";
  const words = document.createElement("span");
  words.className = "words";
  const title = document.createElement("strong");
  const channel = document.createElement("small");
  words.append(title, channel);
  element.append(image, words);
  return { element, title, channel };
}

function createRow(track) {
  const item = document.createElement("li");
  const at = () => queue.tracks.indexOf(track);

  const pick = document.createElement("button");
  pick.type = "button";
  pick.className = "pick";
  pick.addEventListener("click", () => playAt(at()));
  const { title, channel } = media(pick, track.id);

  const actions = document.createElement("span");
  actions.className = "actions";
  actions.append(
    iconButton("up", "Đưa lên", () => { Q.move(queue, at(), -1); render(); }),
    iconButton("down", "Đưa xuống", () => { Q.move(queue, at(), 1); render(); }),
    iconButton("remove", "Xoá khỏi hàng đợi", () => removeAt(at())),
  );
  item.append(pick, actions);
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
      describe(row.pick, `Phát ${label(track)}`);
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
  $("now").title = track ? label(track) : "";
  $("now-channel").textContent = track?.channel ?? "";
  setIcon($("toggle"), playing ? "pause" : "play");
  describe($("toggle"), playing ? "Tạm dừng" : "Phát");
  $("shuffle").setAttribute("aria-pressed", String(queue.shuffle));
  setIcon($("repeat"), queue.repeat === "one" ? "repeatOne" : "repeat");
  describe($("repeat"), REPEAT_LABEL[queue.repeat]);
  $("repeat").setAttribute("aria-pressed", String(queue.repeat !== "off"));
  $("pin").setAttribute("aria-pressed", String(settings.alwaysOnTop));
  document.body.classList.toggle("compact", settings.compact);
  setIcon($("compact"), settings.compact ? "expand" : "shrink");
  describe($("compact"), settings.compact ? "Phóng to video" : "Thu nhỏ video");
  $("compact").setAttribute("aria-pressed", String(settings.compact));
  renderQueue();
  $("empty").hidden = queue.tracks.length > 0;
  $("key-state").textContent = hasApiKey ? "Đã lưu một API key" : "Chưa có API key";
  $("key-clear").hidden = !hasApiKey;
  persist();
}

// ---- search ----

function resultRow(track) {
  const item = document.createElement("li");
  const info = media(document.createElement("div"), track.id);
  info.title.textContent = track.title;
  info.channel.textContent = track.channel;
  info.element.title = track.title;
  item.append(
    info.element,
    iconButton("play", `Phát ngay ${track.title}`, () => playAt(Q.add(queue, [track]))),
    iconButton("add", `Thêm ${track.title} vào hàng đợi`, () => {
      enqueue([track]);
      say("Đã thêm vào hàng đợi");
    }),
  );
  return item;
}

let searchRun = 0;

async function runSearch(query) {
  const run = ++searchRun;
  const note = $("search-note");
  note.textContent = "Đang tìm…";
  note.classList.remove("error");
  $("results").replaceChildren();
  try {
    const tracks = await invoke("search", { query });
    if (run !== searchRun) return;
    note.textContent = tracks.length ? "" : "Không có kết quả";
    $("results").replaceChildren(...tracks.map(resultRow));
  } catch (error) {
    if (run !== searchRun) return;
    note.textContent = String(error);
    note.classList.add("error");
  }
}

async function saveKey(key) {
  try {
    await invoke("set_api_key", { key });
    hasApiKey = key.trim() !== "";
    say(hasApiKey ? "Đã lưu API key" : "Đã xoá API key");
    render();
    return true;
  } catch (error) {
    say(String(error), true);
    return false;
  }
}

// ---- wiring ----

for (const element of document.querySelectorAll("[data-icon]")) setIcon(element, element.dataset.icon);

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
$("compact").addEventListener("click", () => {
  settings.compact = !settings.compact;
  render();
});
$("volume").addEventListener("input", (event) => {
  settings.volume = Number(event.target.value);
  player?.setVolume(settings.volume);
  persist();
});
$("search").addEventListener("submit", (event) => {
  event.preventDefault();
  runSearch($("query").value);
});
$("key-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const input = $("api-key");
  if (await saveKey(input.value)) input.value = "";
});
$("key-clear").addEventListener("click", () => saveKey(""));
for (const tab of document.querySelectorAll("[data-tab]")) {
  tab.addEventListener("click", () => {
    for (const other of document.querySelectorAll("[data-tab]")) {
      const active = other === tab;
      other.setAttribute("aria-pressed", String(active));
      $(other.dataset.tab).hidden = !active;
    }
  });
}
$("pin").addEventListener("click", async () => {
  const enabled = !settings.alwaysOnTop;
  await invoke("set_always_on_top", { enabled });
  settings.alwaysOnTop = enabled;
  render();
});

async function start() {
  await restore();
  $("volume").value = settings.volume;
  render();
  resolveTitles();
  try {
    player = await createPlayer($("player"), { onState, onError });
    player.setVolume(settings.volume);
    if (queue.current !== null) load(queue.current, { autoplay: false });
  } catch (error) {
    say(error.message, true);
  }
}

start();
