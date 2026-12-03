let lastUid = 0;

export function createQueue(saved = {}) {
  const tracks = (saved.queue ?? []).map(withUid);
  const current = Number.isInteger(saved.current) && tracks[saved.current] ? saved.current : null;
  return {
    tracks,
    current,
    shuffle: Boolean(saved.shuffle),
    repeat: ["off", "all", "one"].includes(saved.repeat) ? saved.repeat : "off",
    history: [], // uids already played, used by shuffle
  };
}

function withUid(track) {
  return { id: track.id, title: track.title ?? "", channel: track.channel ?? "", art: track.art ?? "", uid: ++lastUid };
}

/** Appends tracks and returns the index of the first one added. */
export function add(q, tracks) {
  const first = q.tracks.length;
  q.tracks.push(...tracks.map(withUid));
  return first;
}

export function select(q, index) {
  if (q.current !== null && q.current !== index) q.history.push(q.tracks[q.current].uid);
  q.current = index;
}

/** Removes a track. Returns true when it was the current one. */
export function remove(q, index) {
  const [gone] = q.tracks.splice(index, 1);
  q.history = q.history.filter((uid) => uid !== gone.uid);
  if (q.current === null) return false;
  if (index < q.current) {
    q.current -= 1;
    return false;
  }
  if (index > q.current) return false;
  if (q.current >= q.tracks.length) q.current = q.tracks.length ? q.tracks.length - 1 : null;
  return true;
}

/** Removes every track. Shuffle and repeat stay as they were. */
export function clear(q) {
  q.tracks.length = 0;
  q.current = null;
  q.history = [];
}

export function move(q, index, delta) {
  const to = index + delta;
  if (to < 0 || to >= q.tracks.length) return;
  [q.tracks[index], q.tracks[to]] = [q.tracks[to], q.tracks[index]];
  if (q.current === index) q.current = to;
  else if (q.current === to) q.current = index;
}

/** Index to play next, or null to stop. `auto` means the current track ended by itself. */
export function next(q, { auto = false, random = Math.random } = {}) {
  const count = q.tracks.length;
  if (!count) return null;
  if (q.current === null) return 0;
  if (auto && q.repeat === "one") return q.current;
  const wrap = q.repeat === "all" || !auto;

  if (q.shuffle) {
    const seen = new Set(q.history);
    let pool = [...q.tracks.keys()].filter((i) => i !== q.current && !seen.has(q.tracks[i].uid));
    if (!pool.length) {
      if (!wrap) return null;
      q.history = [];
      pool = [...q.tracks.keys()].filter((i) => i !== q.current);
    }
    return pool.length ? pool[Math.floor(random() * pool.length)] : q.current;
  }

  if (q.current + 1 < count) return q.current + 1;
  return wrap ? 0 : null;
}

/** Moves to the previous track and returns its index. */
export function previous(q) {
  const count = q.tracks.length;
  if (!count) return null;
  if (q.current === null) return 0;
  if (q.shuffle) {
    const uid = q.history.pop();
    const index = q.tracks.findIndex((t) => t.uid === uid);
    if (index >= 0) q.current = index;
    return q.current;
  }
  if (q.current > 0) q.current -= 1;
  else if (q.repeat === "all") q.current = count - 1;
  return q.current;
}
