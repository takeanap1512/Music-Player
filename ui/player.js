// Thin wrapper around the official YouTube IFrame API.

let api;

function loadApi() {
  api ??= new Promise((resolve, reject) => {
    window.onYouTubeIframeAPIReady = () => resolve(window.YT);
    const script = document.createElement("script");
    script.src = "https://www.youtube.com/iframe_api";
    script.onerror = () => {
      api = undefined;
      script.remove();
      reject(new Error("Không tải được player YouTube. Kiểm tra mạng."));
    };
    document.head.append(script);
  });
  return api;
}

/**
 * Resolves to {load, play, pause, stop, clear, destroy, setVolume, seek, progress}.
 * onState receives "playing", "buffering", "paused" or "ended", and with "playing" the video's details if known.
 */
export async function createPlayer(screen, { onState, onError }) {
  const YT = await loadApi();
  // The API swaps this element for its frame, so every new player needs its own.
  const element = document.createElement("div");
  screen.replaceChildren(element);
  return new Promise((resolve) => {
    let loaded = null;

    function details() {
      const data = player.getVideoData?.();
      if (data?.video_id !== loaded || !data.title) return null;
      return { id: loaded, title: data.title, channel: data.author ?? "" };
    }

    const adapter = {
      load(track, { autoplay, start = 0 }) {
        loaded = track.id;
        const video = { videoId: track.id, startSeconds: start };
        if (autoplay) player.loadVideoById(video);
        else player.cueVideoById(video);
      },
      play: () => player.playVideo(),
      pause: () => player.pauseVideo(),
      stop: () => player.stopVideo(),
      clear: () => player.stopVideo(),
      destroy() {
        player.destroy();
        screen.replaceChildren();
      },
      setVolume: (volume) => player.setVolume(volume),
      seek: (seconds) => player.seekTo(seconds, true),
      progress: async () => ({ time: player.getCurrentTime?.() ?? 0, duration: player.getDuration?.() ?? 0 }),
    };

    const player = new YT.Player(element, {
      width: "100%",
      height: "100%",
      playerVars: { playsinline: 1, rel: 0, origin: location.origin },
      events: {
        onReady: () => resolve(adapter),
        onStateChange: ({ data }) => {
          const { PLAYING, BUFFERING, ENDED } = YT.PlayerState;
          if (data === PLAYING) onState("playing", details());
          else if (data === BUFFERING) onState("buffering");
          else onState(data === ENDED ? "ended" : "paused");
        },
        onError: ({ data }) =>
          onError(data === 101 || data === 150 ? "chủ video không cho phát nhúng" : `lỗi ${data}`),
      },
    });
  });
}

/** Lists a playlist's video ids using a temporary off-screen player that never plays. */
export async function playlistIds(listId, timeout = 15000) {
  const YT = await loadApi();
  const holder = document.createElement("div");
  holder.className = "offscreen";
  const target = document.createElement("div");
  holder.append(target);
  document.body.append(holder);

  let player;
  let timer;
  try {
    return await new Promise((resolve, reject) => {
      const fail = () => reject(new Error("Không đọc được playlist. Playlist có thể ở chế độ riêng tư."));
      const deadline = Date.now() + timeout;
      const poll = () => {
        const ids = player?.getPlaylist?.();
        if (ids?.length) resolve(ids);
        else if (Date.now() > deadline) fail();
        else timer = setTimeout(poll, 250);
      };
      player = new YT.Player(target, {
        width: 200,
        height: 200,
        playerVars: { listType: "playlist", list: listId, origin: location.origin },
        events: { onError: fail },
      });
      poll();
    });
  } finally {
    clearTimeout(timer);
    player?.destroy();
    holder.remove();
  }
}
