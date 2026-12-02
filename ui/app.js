const { invoke } = window.__TAURI__.core;

const pin = document.getElementById("pin");
pin.addEventListener("click", async () => {
  const enabled = pin.getAttribute("aria-pressed") !== "true";
  await invoke("set_always_on_top", { enabled });
  pin.setAttribute("aria-pressed", String(enabled));
});
