// The only table from tone to colour, one column per look. The rows are the numbers that
// `tone_code` in ../../src/render.rs gives.

const TONES = [
  // dark, game
  [[92, 156, 235], [0, 76, 153]], // west
  [[226, 92, 84], [148, 0, 0]], // east
  [[104, 190, 104], [0, 112, 0]], // independent
  [[184, 122, 214], [102, 0, 128]], // civilian
  [[204, 184, 92], [140, 112, 0]], // unknown side
  [[222, 216, 200], [36, 34, 30]], // plain
  [[140, 134, 122], [120, 114, 102]], // muted
  [[112, 196, 120], [24, 128, 40]], // good
  [[240, 184, 64], [196, 112, 0]], // warning
  [[236, 92, 76], [190, 20, 12]], // bad
  [[255, 210, 110], [170, 60, 0]], // shot
  // The game's marker colours. Black and white swap their part on dark ground.
  [[150, 150, 150], [0, 0, 0]], // black
  [[128, 128, 128], [112, 112, 112]], // grey
  [[230, 60, 50], [205, 0, 0]], // red
  [[156, 116, 74], [112, 64, 0]], // brown
  [[230, 130, 40], [200, 90, 0]], // orange
  [[232, 216, 70], [180, 150, 0]], // yellow
  [[170, 166, 112], [112, 118, 70]], // khaki
  [[80, 190, 80], [0, 140, 0]], // green
  [[80, 110, 240], [0, 0, 215]], // blue
  [[240, 130, 170], [214, 60, 110]], // pink
  [[245, 245, 245], [250, 250, 250]], // white
];
const [GOOD, WARNING, BAD] = [7, 8, 9];
const SCALE = 100;

// What the map itself is drawn in; the ground is painted in Rust (../../src/look.rs).
export const LOOKS = {
  dark: {
    column: 0,
    background: [30, 32, 30, 255],
    forest: [84, 118, 62, 90],
    water: [32, 48, 60, 255],
    roads: { main: [150, 138, 110, 255], runway: [96, 96, 92, 255], taxi: [88, 88, 84, 255], bridge: [168, 156, 128, 255], other: [108, 100, 82, 255] },
    building: [142, 134, 116, 255],
    wall: [120, 114, 100, 255],
    rock: [96, 94, 86, 255],
    text: [214, 208, 190, 220],
    halo: [20, 20, 18, 220],
    thin: [190, 176, 136, 38],
    strong: [200, 186, 146, 85],
    coast: [128, 160, 180, 170],
    grid: [90, 92, 86, 255],
    edge: [12, 12, 10, 235],
    ring: [255, 255, 255, 255],
  },
  game: {
    column: 1,
    background: [240, 236, 224, 255],
    forest: [104, 160, 88, 110],
    water: [166, 202, 226, 255],
    roads: { main: [226, 128, 48, 255], runway: [176, 172, 162, 255], taxi: [190, 186, 176, 255], bridge: [200, 110, 40, 255], other: [186, 146, 96, 255] },
    building: [120, 112, 100, 255],
    wall: [130, 122, 108, 255],
    rock: [168, 160, 146, 255],
    text: [44, 40, 32, 255],
    halo: [244, 240, 228, 230],
    thin: [150, 104, 60, 90],
    strong: [138, 88, 44, 190],
    coast: [44, 96, 160, 255],
    grid: [180, 174, 158, 255],
    edge: [250, 248, 240, 255],
    ring: [20, 20, 20, 255],
  },
};

const mix = (a, b, share) => a.map((v, i) => Math.round(v + (b[i] - v) * share));

/** Red, green and blue of a tone. */
export function colour(look, tone) {
  const of = (row) => TONES[row][look.column];
  if (tone < SCALE) return of(tone);
  const share = (tone - SCALE) / 100;
  return share < 0.5 ? mix(of(BAD), of(WARNING), share * 2) : mix(of(WARNING), of(GOOD), share * 2 - 1);
}
