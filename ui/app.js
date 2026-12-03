import { parseLink, parseSoundCloud } from "./links.js";
import * as Q from "./queue.js";
import { createPlayer, playlistIds } from "./player.js";
import { createSoundCloud, setTracks } from "./soundcloud.js";
import { setIcon } from "./icons.js";

const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

const settings = { volume: 70, alwaysOnTop: false, compact: false, source: "youtube" };
let hasApiKey = false;
let youtubeTab = "queue-tab";

const thumbnail = (id) => `https://i.ytimg.com/vi/${id}/default.jpg`;

/** Each source has its own queue and player. Only the one on screen is allowed to play. */
function createSource(options) {
  return {
    queue: Q.createQueue(),
    player: null,
    starting: null,
    playing: false,
    errorStreak: 0,
    resolving: false,
    rows: new WeakMap(),
    ...options,
  };
}

const sources = {
  youtube: createSource({
    elements: { list: "queue", empty: "empty", clear: "clear" },
    create: (events) => createPlayer($("player"), events),
    info: (track) => invoke("video_info", { id: track.id }),
    fallbackName: (track) => `Video ${track.id}`,
  }),
  soundcloud: createSource({
    elements: { list: "sc-queue", empty: "sc-empty", clear: "sc-clear" },
    create: async (events) => createSoundCloud($("sc-widget"), events),
    info: (track) => invoke("soundcloud_info", { url: track.id }),
    // The last part of a permalink is a readable slug; set entries may only have a number.
    fallbackName: (track) => `Bài ${decodeURIComponent(track.id.split("/").filter(Boolean).pop())}`,
  }),
};

const active = () => sources[settings.source];
const label = (source, track) => track.title || source.fallbackName(track);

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

const queueState = ({ queue }) => ({
  shuffle: queue.shuffle,
  repeat: queue.repeat,
  current: queue.current,
  queue: queue.tracks.map(({ id, title, channel, art }) => ({ id, title, channel, art })),
});

// The YouTube queue stays at the top level so that older settings files still load.
const snapshot = () => ({
  ...settings,
  ...queueState(sources.youtube),
  soundcloud: queueState(sources.soundcloud),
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
    const { volume, alwaysOnTop, compact, source } = saved;
    Object.assign(settings, { volume, alwaysOnTop, compact, source });
    sources.youtube.queue = Q.createQueue(saved);
    sources.soundcloud.queue = Q.createQueue(saved.soundcloud);
    hasApiKey = key;
    savedState = JSON.stringify(snapshot());
  } catch (error) {
    say(String(error), true);
  }
}

// ---- playback ----

/** Creates the source's player on first use. Resolves to null if it cannot be loaded. */
function ensurePlayer(source) {
  source.starting ??= source
    .create({
      onState: (state, details) => onState(source, state, details),
      onError: (reason) => onError(source, reason),
    })
    .then((player) => {
      player.setVolume(settings.volume);
      source.player = player;
      return player;
    })
    .catch((error) => {
      source.starting = null;
      say(error.message, true);
      return null;
    });
  return source.starting;
}

async function load(source, index, { autoplay = true } = {}) {
  const track = source.queue.tracks[index];
  if (!track) return;
  render();
  const player = await ensurePlayer(source);
  // The queue may have moved on, or the user switched tabs, while the player was starting.
  if (player && source.queue.tracks[source.queue.current] === track) {
    player.load(track, { autoplay: autoplay && source === active() });
  }
}

function playAt(source, index) {
  source.errorStreak = 0;
  Q.select(source.queue, index);
  load(source, index);
}

function stop(source) {
  if (source.queue.current === null) source.player?.clear();
  else source.player?.stop();
  source.playing = false;
  render();
}

function skip(source, auto = false) {
  const index = Q.next(source.queue, { auto });
  if (index === null) return stop(source);
  Q.select(source.queue, index);
  load(source, index);
}

function back(source) {
  const index = Q.previous(source.queue);
  if (index !== null) load(source, index);
}

function togglePlay() {
  const source = active();
  const { queue } = source;
  if (!queue.tracks.length) return;
  if (queue.current === null) return playAt(source, 0);
  if (!source.player) return load(source, queue.current);
  if (source.playing) source.player.pause();
  else source.player.play();
}

function onState(source, state, details) {
  const busy = state === "playing" || state === "buffering";
  // A load that finishes after the user has switched tabs must not play out of sight.
  if (busy && source !== active()) {
    source.player?.pause();
    return;
  }
  source.playing = busy;
  if (state === "playing") {
    source.errorStreak = 0;
    const track = source.queue.tracks[source.queue.current];
    if (details && track?.id === details.id) {
      track.title ||= details.title;
      track.channel ||= details.channel;
      track.art ||= details.art ?? "";
    }
  }
  if (state === "ended") skip(source, true);
  render();
}

function onError(source, reason) {
  const { queue } = source;
  const track = queue.tracks[queue.current];
  say(`Bỏ qua "${track ? label(source, track) : "bài"}": ${reason}`, true);
  source.playing = false;
  source.errorStreak += 1;
  // Give up once every track has failed in a row.
  if (source.errorStreak >= queue.tracks.length) return render();
  const index = Q.next(queue);
  if (index !== null && index !== queue.current) {
    Q.select(queue, index);
    load(source, index);
  }
}

// ---- adding links ----

/** Fills in missing titles one request at a time. */
async function resolveTitles(source) {
  if (source.resolving) return;
  source.resolving = true;
  const tried = new Set();
  let track;
  while ((track = source.queue.tracks.find((t) => !t.title && !tried.has(t.uid)))) {
    tried.add(track.uid);
    try {
      const info = await source.info(track);
      track.title = info.title;
      track.channel = info.channel;
      track.art = info.art ?? "";
      render();
    } catch {
      // The title is filled from the player when the track is played.
    }
  }
  source.resolving = false;
}

function enqueue(source, tracks, { startAt = 0 } = {}) {
  const wasEmpty = source.queue.tracks.length === 0;
  const first = Q.add(source.queue, tracks);
  if (wasEmpty) playAt(source, first + startAt);
  else render();
  resolveTitles(source);
}

async function addYouTube(text) {
  const link = parseLink(text);
  if (!link) {
    say(parseSoundCloud(text) ? "Đây là link SoundCloud, hãy dán ở tab SoundCloud" : "Không nhận ra link YouTube này", true);
    return false;
  }
  if (link.type === "video") {
    enqueue(sources.youtube, [{ id: link.id }]);
    say("Đã thêm vào hàng đợi");
    return true;
  }
  say("Đang đọc playlist…");
  // "RD..." lists are generated mixes, so their contents can differ between requests.
  const mix = link.id.startsWith("RD") && link.videoId;
  try {
    let ids = await playlistIds(link.id);
    if (mix) {
      // Start the queue at the linked video; whatever the list put before it goes to the end.
      const at = ids.indexOf(link.videoId);
      ids = at < 0 ? [link.videoId, ...ids] : [...ids.slice(at), ...ids.slice(0, at)];
    }
    const startAt = Math.max(ids.indexOf(link.videoId), 0);
    enqueue(sources.youtube, ids.map((id) => ({ id })), { startAt });
    say(`Đã thêm ${ids.length} bài`);
    return true;
  } catch (error) {
    if (!mix) {
      say(error.message, true);
      return false;
    }
    enqueue(sources.youtube, [{ id: link.videoId }]);
    say("Không đọc được Mix, chỉ thêm video trong link", true);
    return true;
  }
}

async function addSoundCloud(text) {
  let link = parseSoundCloud(text);
  if (!link) {
    say(parseLink(text) ? "Đây là link YouTube, hãy dán ở tab YouTube" : "Không nhận ra link SoundCloud này", true);
    return false;
  }
  try {
    if (link.type === "short") {
      say("Đang mở link rút gọn…");
      link = parseSoundCloud(await invoke("soundcloud_resolve", { url: link.url }));
      if (!link) throw new Error("Link rút gọn không dẫn tới bài hay playlist");
    }
    if (link.type === "track") {
      enqueue(sources.soundcloud, [{ id: link.url }]);
      say("Đã thêm vào hàng đợi");
      return true;
    }
    say("Đang đọc playlist…");
    const tracks = await setTracks(link.url);
    enqueue(sources.soundcloud, tracks);
    say(`Đã thêm ${tracks.length} bài`);
    return true;
  } catch (error) {
    say(error.message ?? String(error), true);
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

/** Title over channel, shared by the queues and the search results. */
function wording() {
  const words = document.createElement("span");
  words.className = "words";
  const title = document.createElement("strong");
  const channel = document.createElement("small");
  words.append(title, channel);
  return { words, title, channel };
}

/** Cover with title and channel, for search results. */
function media(element) {
  element.classList.add("media");
  const image = document.createElement("img");
  image.alt = "";
  image.loading = "lazy";
  const { words, title, channel } = wording();
  element.append(image, words);
  return { element, image, title, channel };
}

function createRow(source, track) {
  const item = document.createElement("li");
  const { queue } = source;
  const at = () => queue.tracks.indexOf(track);

  const pick = document.createElement("button");
  pick.type = "button";
  pick.className = "pick";
  pick.addEventListener("click", () => playAt(source, at()));
  pick.classList.add("media");
  const number = document.createElement("span");
  number.className = "index";
  const { words, title, channel } = wording();
  pick.append(number, words);

  const actions = document.createElement("span");
  actions.className = "actions";
  actions.append(
    iconButton("up", "Đưa lên", () => { Q.move(queue, at(), -1); render(); }),
    iconButton("down", "Đưa xuống", () => { Q.move(queue, at(), 1); render(); }),
    iconButton("remove", "Xoá khỏi hàng đợi", () => removeAt(source, at())),
  );
  item.append(pick, actions);
  return { item, pick, number, title, channel };
}

// Rows are reused so that long playlists are not rebuilt on every player event.
function renderQueue(source) {
  const { queue, rows } = source;
  const items = queue.tracks.map((track, index) => {
    let row = rows.get(track);
    if (!row) rows.set(track, (row = createRow(source, track)));
    const name = label(source, track);
    if (row.title.textContent !== name) {
      row.title.textContent = name;
      describe(row.pick, `Phát ${name}`);
    }
    if (row.channel.textContent !== track.channel) row.channel.textContent = track.channel;
    const position = String(index + 1).padStart(2, "0");
    if (row.number.textContent !== position) row.number.textContent = position;
    row.item.toggleAttribute("aria-current", index === queue.current);
    return row.item;
  });
  const list = $(source.elements.list);
  const changed = list.children.length !== items.length || items.some((item, i) => list.children[i] !== item);
  if (changed) list.replaceChildren(...items);
  $(source.elements.empty).hidden = queue.tracks.length > 0;
  $(source.elements.clear).hidden = queue.tracks.length === 0;
}

function clearQueue(source) {
  Q.clear(source.queue);
  source.errorStreak = 0;
  stop(source);
}

function removeAt(source, index) {
  const wasPlaying = source.playing;
  if (Q.remove(source.queue, index)) {
    if (source.queue.current === null) return stop(source);
    return load(source, source.queue.current, { autoplay: wasPlaying });
  }
  render();
}

const REPEAT_LABEL = { off: "Lặp: tắt", all: "Lặp: tất cả", one: "Lặp: 1 bài" };

function renderSections() {
  const youtube = settings.source === "youtube";
  for (const button of document.querySelectorAll("[data-source]")) {
    button.setAttribute("aria-pressed", String(button.dataset.source === settings.source));
  }
  $("yt-screen").hidden = !youtube;
  $("sc-screen").hidden = youtube;
  $("sc-placeholder").hidden = sources.soundcloud.queue.current !== null;
  $("yt-tabs").hidden = !youtube;
  for (const button of document.querySelectorAll("[data-tab]")) {
    const selected = button.dataset.tab === youtubeTab;
    button.setAttribute("aria-pressed", String(selected));
    $(button.dataset.tab).hidden = !(youtube && selected);
  }
  $("sc-tab").hidden = youtube;
}

function render() {
  const source = active();
  const { queue } = source;
  const track = queue.tracks[queue.current];
  $("now").textContent = track ? label(source, track) : "Chưa phát bài nào";
  $("now").title = track ? label(source, track) : "";
  $("now-channel").textContent = track?.channel ?? "";
  setIcon($("toggle"), source.playing ? "pause" : "play");
  describe($("toggle"), source.playing ? "Tạm dừng" : "Phát");
  $("shuffle").setAttribute("aria-pressed", String(queue.shuffle));
  setIcon($("repeat"), queue.repeat === "one" ? "repeatOne" : "repeat");
  describe($("repeat"), REPEAT_LABEL[queue.repeat]);
  $("repeat").setAttribute("aria-pressed", String(queue.repeat !== "off"));
  $("pin").setAttribute("aria-pressed", String(settings.alwaysOnTop));
  document.body.classList.toggle("compact", settings.compact);
  setIcon($("compact"), settings.compact ? "expand" : "shrink");
  describe($("compact"), settings.compact ? "Phóng to trình phát" : "Thu nhỏ trình phát");
  $("compact").setAttribute("aria-pressed", String(settings.compact));
  renderSections();
  renderQueue(source);
  $("key-state").textContent = hasApiKey ? "Đã lưu một API key" : "Chưa có API key";
  $("key-clear").hidden = !hasApiKey;
  persist();
}

/** Brings the source on screen to life, with its current track cued but not playing. */
function activate(source) {
  const { current } = source.queue;
  if (!source.starting && current !== null) load(source, current, { autoplay: false });
  else ensurePlayer(source);
  resolveTitles(source);
}

function switchSource(name) {
  if (settings.source === name) return;
  const previous = active();
  // The hidden player must stop: YouTube does not allow playback while it is out of sight.
  previous.player?.pause();
  previous.playing = false;
  settings.source = name;
  render();
  activate(active());
}

// ---- search ----

function resultRow(track) {
  const youtube = sources.youtube;
  const item = document.createElement("li");
  const info = media(document.createElement("div"));
  info.image.src = thumbnail(track.id);
  info.title.textContent = track.title;
  info.channel.textContent = track.channel;
  info.element.title = track.title;
  item.append(
    info.element,
    iconButton("play", `Phát ngay ${track.title}`, () => playAt(youtube, Q.add(youtube.queue, [track]))),
    iconButton("add", `Thêm ${track.title} vào hàng đợi`, () => {
      enqueue(youtube, [track]);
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

// ---- seek scale ----

let seeking = false;
let duration = 0;

function clock(seconds) {
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

function showPosition(ratio) {
  $("scale").style.setProperty("--at", `${ratio * 100}%`);
  $("elapsed").textContent = clock(ratio * duration);
}

async function followPlayback() {
  const source = active();
  const track = source.queue.tracks[source.queue.current];
  const at = track && source.player ? await source.player.progress() : null;
  // The user may be dragging, or may have changed track or source while the player answered.
  if (seeking || source !== active() || track !== source.queue.tracks[source.queue.current]) return;
  duration = at?.duration > 0 ? at.duration : 0;
  const ratio = duration ? Math.min(at.time / duration, 1) : 0;
  $("seek").disabled = !duration;
  $("seek").value = Math.round(ratio * 1000);
  $("total").textContent = clock(duration);
  showPosition(ratio);
}

$("seek").addEventListener("input", (event) => {
  seeking = true;
  showPosition(event.target.value / 1000);
});
$("seek").addEventListener("change", (event) => {
  active().player?.seek((event.target.value / 1000) * duration);
  seeking = false;
});
setInterval(followPlayback, 500);

// ---- wiring ----

for (const element of document.querySelectorAll("[data-icon]")) setIcon(element, element.dataset.icon);

function onLinkForm(form, input, add) {
  $(form).addEventListener("submit", async (event) => {
    event.preventDefault();
    if (await add($(input).value)) $(input).value = "";
  });
}
onLinkForm("add", "link", addYouTube);
onLinkForm("sc-add", "sc-link", addSoundCloud);

/** Clearing cannot be undone, so it takes a second click while the button is asking for one. */
function onClearButton(source) {
  const button = $(source.elements.clear);
  const idle = button.textContent;
  let timer;
  const disarm = () => {
    clearTimeout(timer);
    button.textContent = idle;
    button.classList.remove("error");
  };
  button.addEventListener("click", () => {
    if (!button.classList.contains("error")) {
      button.textContent = "Chắc chưa?";
      button.classList.add("error");
      timer = setTimeout(disarm, 3000);
      return;
    }
    disarm();
    clearQueue(source);
  });
  button.addEventListener("blur", disarm);
}
Object.values(sources).forEach(onClearButton);

$("toggle").addEventListener("click", togglePlay);
$("next").addEventListener("click", () => skip(active()));
$("prev").addEventListener("click", () => back(active()));
$("shuffle").addEventListener("click", () => {
  const { queue } = active();
  queue.shuffle = !queue.shuffle;
  queue.history = [];
  render();
});
$("repeat").addEventListener("click", () => {
  const { queue } = active();
  queue.repeat = { off: "all", all: "one", one: "off" }[queue.repeat];
  render();
});
$("compact").addEventListener("click", async () => {
  const compact = !settings.compact;
  try {
    await invoke("set_compact", { compact });
  } catch (error) {
    return say(String(error), true);
  }
  settings.compact = compact;
  render();
});
$("volume").addEventListener("input", (event) => {
  settings.volume = Number(event.target.value);
  for (const source of Object.values(sources)) source.player?.setVolume(settings.volume);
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
for (const button of document.querySelectorAll("[data-source]")) {
  button.addEventListener("click", () => switchSource(button.dataset.source));
}
for (const button of document.querySelectorAll("[data-tab]")) {
  button.addEventListener("click", () => {
    youtubeTab = button.dataset.tab;
    renderSections();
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
  activate(active());
}

start();
