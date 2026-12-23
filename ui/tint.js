// Reads the colour of a cover, so that the whole app can take it on.

const WIDTH = 24;
const HEIGHT = 14;
const BINS = 24;

const canvas = document.createElement("canvas");
canvas.width = WIDTH;
canvas.height = HEIGHT;
const context = canvas.getContext("2d", { willReadFrequently: true });

const linear = (value) => ((value /= 255) <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);

/** sRGB to OKLab's two colour axes. */
function toAb(red, green, blue) {
  const [r, g, b] = [linear(red), linear(green), linear(blue)];
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
}

/** The hue with the most colour behind it. `strength` is 0 for a grey picture and 1 for a vivid one. */
export function dominant(pixels) {
  const bins = Array.from({ length: BINS }, () => [0, 0, 0]);
  let total = 0;
  for (let i = 0; i < pixels.length; i += 4) {
    const [a, b] = toAb(pixels[i], pixels[i + 1], pixels[i + 2]);
    const chroma = Math.hypot(a, b);
    const bin = bins[Math.floor(((Math.atan2(b, a) / (2 * Math.PI) + 1) % 1) * BINS) % BINS];
    bin[0] += a * chroma;
    bin[1] += b * chroma;
    bin[2] += chroma;
    total += chroma;
  }
  // Neighbours count too, so a colour that falls across two bins is not outvoted.
  const weight = (i) => bins[i][2] + (bins[(i + 1) % BINS][2] + bins[(i + BINS - 1) % BINS][2]) / 2;
  const best = bins[bins.reduce((top, _, i) => (weight(i) > weight(top) ? i : top), 0)];
  const hue = ((Math.atan2(best[1], best[0]) * 180) / Math.PI + 360) % 360;
  return { hue: Math.round(hue), strength: Math.min(total / (pixels.length / 4) / 0.05, 1) };
}

/** Resolves to the picture's colour, or to null if it cannot be read. */
export async function colourOf(url) {
  const image = new Image();
  image.crossOrigin = "anonymous";
  image.src = url;
  try {
    await image.decode();
    context.drawImage(image, 0, 0, WIDTH, HEIGHT);
    return dominant(context.getImageData(0, 0, WIDTH, HEIGHT).data);
  } catch {
    return null;
  }
}

/** A CSS colour as [red, green, blue], for the parts of the window that CSS does not reach. */
export function toRgb(colour) {
  context.fillStyle = colour;
  context.fillRect(0, 0, 1, 1);
  return [...context.getImageData(0, 0, 1, 1).data.slice(0, 3)];
}
