// Thin wrapper around SoundCloud's official embedded widget. It needs no API key.

const LOOK = { visual: true, show_teaser: false, hide_related: true, show_comments: false };

let api;

function loadApi() {
  api ??= new Promise((resolve, reject) => {
    const script = document.createElement("script");
    script.src = "https://w.soundcloud.com/player/api.js";
    script.onload = () => resolve(window.SC);
    script.onerror = () => {
      api = undefined;
      script.remove();
      reject(new Error("Không tải được player SoundCloud. Kiểm tra mạng."));
    };
    document.head.append(script);
  });
  return api;
}

function mount(holder, url) {
  const frame = document.createElement("iframe");
  frame.allow = "autoplay";
  frame.title = "Trình phát SoundCloud";
  frame.src = `https://w.soundcloud.com/player/?${new URLSearchParams({ url, ...LOOK, auto_play: false })}`;
  holder.append(frame);
  return frame;
}

/** Runs `start(done)` and fails if `done` is not called in time. */
function within(start, timeout = 15000) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("SoundCloud không trả lời")), timeout);
    start(() => {
      clearTimeout(timer);
      resolve();
    });
  });
}

/**
 * Returns {load, play, pause, stop, clear, destroy, setVolume, seek, progress}, matching the YouTube wrapper.
 * The widget is only created once there is something to load.
 */
export function createSoundCloud(holder, { onState, onError }) {
  let widget = null;
  let ready = null;
  let loaded = null;
  let wantsPlay = false;
  let volume = 70;
  let request = 0;
  let startAt = 0; // seconds to jump to once the track starts; the widget cannot cue at a position

  function clear() {
    request += 1;
    widget = ready = loaded = null;
    holder.replaceChildren();
  }

  function details(current) {
    const track = loaded;
    current.getCurrentSound((sound) => {
      if (current !== widget || track !== loaded) return;
      onState(
        "playing",
        sound?.title
          ? { id: track, title: sound.title, channel: sound.user?.username ?? "", art: sound.artwork_url ?? "" }
          : null,
      );
    });
  }

  function create(SC, url) {
    const created = SC.Widget(mount(holder, url));
    widget = created;
    ready = within((done) => created.bind(SC.Widget.Events.READY, done));
    const on = (event, handle) => created.bind(event, () => created === widget && handle());
    on(SC.Widget.Events.PLAY, () => {
      created.setVolume(volume);
      if (startAt) created.seekTo(startAt * 1000);
      startAt = 0;
      onState("playing");
      details(created);
    });
    on(SC.Widget.Events.PAUSE, () => onState("paused"));
    on(SC.Widget.Events.FINISH, () => onState("ended"));
    on(SC.Widget.Events.ERROR, () => onError("SoundCloud không phát được bài này"));
  }

  async function load(track, { autoplay, start = 0 }) {
    const run = ++request;
    wantsPlay = autoplay;
    startAt = start;
    try {
      const SC = await loadApi();
      if (run !== request) return;
      const fresh = !widget;
      loaded = track.id;
      if (fresh) create(SC, track.id);
      await ready;
      if (run !== request) return;
      if (!fresh) {
        await within((done) => widget.load(track.id, { ...LOOK, auto_play: false, callback: done }));
        if (run !== request) return;
      }
      widget.setVolume(volume);
      if (wantsPlay) widget.play();
    } catch (error) {
      if (run !== request) return;
      clear();
      onError(error.message);
    }
  }

  return {
    load,
    play() {
      wantsPlay = true;
      widget?.play();
    },
    pause() {
      wantsPlay = false;
      widget?.pause();
    },
    stop() {
      wantsPlay = false;
      widget?.pause();
      widget?.seekTo(0);
    },
    clear,
    destroy: clear,
    seek(seconds) {
      startAt = 0;
      widget?.seekTo(seconds * 1000);
    },
    progress() {
      const current = widget;
      if (!current) return Promise.resolve(null);
      return new Promise((resolve) => {
        current.getPosition((position) => {
          current.getDuration((duration) => resolve({ time: position / 1000, duration: duration / 1000 }));
        });
      });
    },
    setVolume(value) {
      volume = value;
      widget?.setVolume(value);
    },
  };
}

function toTrack(sound) {
  if (!sound.permalink_url) return { id: `https://api.soundcloud.com/tracks/${sound.id}` };
  return {
    id: sound.permalink_url.split(/[?#]/)[0],
    title: sound.title ?? "",
    channel: sound.user?.username ?? "",
    art: sound.artwork_url ?? "",
  };
}

/**
 * Lists a set's tracks using a temporary off-screen widget that never plays.
 * The widget fills in details gradually, so this waits until they stop arriving.
 */
export async function setTracks(url, timeout = 20000) {
  const SC = await loadApi();
  const holder = document.createElement("div");
  holder.className = "offscreen";
  document.body.append(holder);

  let timer;
  let readyLimit;
  try {
    return await new Promise((resolve, reject) => {
      const widget = SC.Widget(mount(holder, url));
      const deadline = Date.now() + timeout;
      let sounds = [];
      let known = "";
      let since = Date.now();
      const poll = () => {
        clearTimeout(readyLimit);
        widget.getSounds((list) => (sounds = list ?? []));
        const complete = sounds.filter((sound) => sound.permalink_url).length;
        const now = `${sounds.length}/${complete}`;
        if (now !== known) {
          known = now;
          since = Date.now();
        }
        const settled = sounds.length && (complete === sounds.length || Date.now() - since > 4000);
        if (settled || (sounds.length && Date.now() > deadline)) resolve(sounds.map(toTrack));
        else if (Date.now() > deadline) reject(new Error("Không đọc được playlist. Playlist có thể ở chế độ riêng tư."));
        else timer = setTimeout(poll, 400);
      };
      widget.bind(SC.Widget.Events.READY, poll);
      readyLimit = setTimeout(() => reject(new Error("Không đọc được playlist. Kiểm tra lại link.")), timeout);
    });
  } finally {
    clearTimeout(readyLimit);
    clearTimeout(timer);
    holder.remove();
  }
}
