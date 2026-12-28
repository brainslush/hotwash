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

// The order is that of `symbols` in ../../src/render.rs, then the end of a line.
const SHAPES = [man, dead, vehicle, group, arrow];
const STROKES = new Set([dead]);

/** Which shapes point somewhere; the others stand upright whatever the heading. */
export const TURNS = [true, false, true, false, true];
export const ARROW = SHAPES.indexOf(arrow);

export function picture() {
  const canvas = document.createElement("canvas");
  canvas.width = CELL * SHAPES.length;
  canvas.height = CELL * 2;
  const g = canvas.getContext("2d");
  g.fillStyle = g.strokeStyle = "#fff";
  g.lineJoin = g.lineCap = "round";
  for (const row of [0, 1]) {
    SHAPES.forEach((shape, i) => {
      const stroke = STROKES.has(shape);
      g.save();
      g.translate((i + 0.5) * CELL, (row + 0.5) * CELL);
      g.beginPath();
      shape(g);
      if (!stroke) g.fill();
      g.lineWidth = (stroke ? 8 : 1) + row * 9;
      g.stroke();
      g.restore();
    });
  }
  return canvas;
}

const cells = (row) => Object.fromEntries(SHAPES.map((_, i) => [i, { x: i * CELL, y: row * CELL, width: CELL, height: CELL, mask: true }]));
export const INSIDE = cells(0);
export const EDGE = cells(1);
