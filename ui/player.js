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

export async function createPlayer(element, { onState, onError }) {
  const YT = await loadApi();
  return new Promise((resolve) => {
    const player = new YT.Player(element, {
      width: "100%",
      height: "100%",
      playerVars: { playsinline: 1, rel: 0, origin: location.origin },
      events: {
        onReady: () => resolve(player),
        onStateChange: (event) => onState(event.data, YT.PlayerState),
        onError: (event) => onError(event.data),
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
