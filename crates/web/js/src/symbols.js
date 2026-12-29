// The symbols, drawn once into a picture: the shape, and below it the same wider for its edge.

const CELL = 64;

const man = (g) => {
  g.moveTo(0, -26);
  g.lineTo(13, -4);
  g.arc(0, 6, 15, -0.6, Math.PI + 0.6);
  g.closePath();
};
const dead = (g) => {
  g.moveTo(-14, -14);
  g.lineTo(14, 14);
  g.moveTo(14, -14);
  g.lineTo(-14, 14);
};
const vehicle = (g) => {
  g.moveTo(0, -26);
  g.lineTo(16, -12);
  g.lineTo(16, 24);
  g.lineTo(-16, 24);
  g.lineTo(-16, -12);
  g.closePath();
};
const group = (g) => g.arc(0, 0, 20, 0, Math.PI * 2);
const arrow = (g) => {
  g.moveTo(0, -20);
  g.lineTo(16, 14);
  g.lineTo(-16, 14);
  g.closePath();
};

// The order is that of `symbol_code` in ../../src/render.rs, then the end of a line. The plugins'
// own symbols follow.
const BUILT_IN = [
  { draw: man, turns: true },
  { draw: dead, turns: false, isLine: true },
  { draw: vehicle, turns: true },
  { draw: group, turns: false },
  { draw: arrow, turns: true },
];
export const ARROW = 4;
const IN_A_ROW = 16;
/** From the middle of a cell to the point 1 of a plugin's symbol. */
const REACH = 26;

/** A part of a plugin's symbol, whose points are to the right and to the front. */
function stroke(g, { points, closed }) {
  g.beginPath();
  for (let i = 0; i < points.length; i += 2) g.lineTo(points[i] * REACH, -points[i + 1] * REACH);
  if (closed) g.closePath();
}

/** All symbols: the picture, where each is in it and in that of the edges, and which point
 * somewhere; the others stand upright whatever the heading. */
export function symbols(own) {
  const all = [...BUILT_IN, ...own];
  const rows = Math.ceil(all.length / IN_A_ROW);
  const canvas = document.createElement("canvas");
  canvas.width = CELL * IN_A_ROW;
  canvas.height = CELL * rows * 2;
  const g = canvas.getContext("2d");
  g.fillStyle = g.strokeStyle = "#fff";
  g.lineJoin = g.lineCap = "round";
  const cell = (i, isEdge) => ({ x: (i % IN_A_ROW) * CELL, y: (Math.floor(i / IN_A_ROW) + isEdge * rows) * CELL });
  for (const isEdge of [0, 1]) {
    all.forEach(({ draw, isLine, strokes }, i) => {
      const { x, y } = cell(i, isEdge);
      const paint = (isLine) => {
        if (!isLine) g.fill();
        g.lineWidth = (isLine ? 8 : 1) + isEdge * 9;
        g.stroke();
      };
      g.save();
      g.translate(x + CELL / 2, y + CELL / 2);
      if (strokes) {
        for (const part of strokes) {
          stroke(g, part);
          paint(!part.closed);
        }
      } else {
        g.beginPath();
        draw(g);
        paint(isLine);
      }
      g.restore();
    });
  }
  const cells = (isEdge) => Object.fromEntries(all.map((_, i) => [i, { ...cell(i, isEdge), width: CELL, height: CELL, mask: true }]));
  return { atlas: canvas, inside: cells(0), edge: cells(1), turns: all.map((s) => s.turns) };
}
