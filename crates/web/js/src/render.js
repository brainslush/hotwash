// Draws the map and the layers of the plugins. The only code that knows deck.gl; what it takes is
// packed by ../../src/render.rs.

import { Deck, OrthographicView } from "@deck.gl/core";
import { PathStyleExtension } from "@deck.gl/extensions";
import { BitmapLayer, IconLayer, LineLayer, PathLayer, ScatterplotLayer, SolidPolygonLayer, TextLayer } from "@deck.gl/layers";

import { ARROW, symbols } from "./symbols.js";
import { colour, LOOKS } from "./tones.js";

const FONT = "'Commit Mono', ui-monospace, monospace";
const SYMBOL_PX = 26;
/** How much larger a thing is that stands out. */
const STRONG = 1.3;
const SIGN_PX = 12;
/** From the middle of a symbol to that of its first sign, and from one sign to the next. */
const SIGNS = [21, 13];
/** Corners of a circle. */
const ROUND = 72;
/** How see-through the inside of an area is. */
const INSIDE_SHARE = 0.28;
/** How see-through a symbol is by state: well, unconscious, dead. */
const STATES = [1, 0.7, 0.5];
const GRID_M = 1000;
const GRID_LINES = 60;
const DASHES = new PathStyleExtension({ dash: true });

/** Where a text begins, by the side of its thing it stands on. */
const SIDES = { 1: "start", [-1]: "end" };

/** How near to a thing a click or a resting mouse has to be. */
const PICK_PX = 8;
/** So long the mouse stands still before it rests on a thing. */
const REST_MS = 200;
const POINTER = ["pointermove", "pointerdown", "pointerleave"];

export function hasWebGl2() {
  return document.createElement("canvas").getContext("webgl2") !== null;
}

/** Bits of line from a flat list of their ends. */
const bits = (id, ends, color, width) =>
  new LineLayer({
    id,
    data: {
      length: ends.length / 4,
      attributes: {
        getSourcePosition: { value: ends, size: 2, stride: 16, offset: 0 },
        getTargetPosition: { value: ends, size: 2, stride: 16, offset: 8 },
      },
    },
    getColor: color,
    getWidth: width,
  });

/** Shapes of the map: a list with a part of the points each. */
function split(kind) {
  let from = 0;
  return Array.from(kind.counts, (count, i) => {
    const points = kind.points.subarray(from, (from += count * 2));
    const rings = kind.rings[i];
    return { points, holes: Array.from(rings.subarray(1), (n) => n * 2), area: rings.length > 0, width: kind.widths[i], class: kind.classes[i] };
  });
}

const polygon = (d) => (d.holes.length ? { positions: d.points, holeIndices: d.holes } : d.points);

/** Men who are picked with others stand close, so their rings are small. */
const SMALL_RING_PX = 11;

/** The thing at a place of a list of kinds and numbers, as one number. */
const code = (things, i) => things[i * 2] * 2 ** 32 + things[i * 2 + 1];

export class Drawing {
  constructor(parent, moved, clicked, rested, lost) {
    this.parent = parent;
    this.look = LOOKS.dark;
    this.pieces = new Map();
    this.shown = [];
    this.ends = null;
    this.isPlain = false;
    this.things = { areas: [], lines: [], symbols: [], labels: [] };
    this.places = { points: [], names: [], sizes: [] };
    this.list = [];
    /** The layers made of each entry of the list: the same one comes again while nothing changes. */
    this.made = new WeakMap();
    /** The picked things, as `code` gives them. */
    this.picked = new Set();
    this.book = symbols([]);
    this.view = { target: [0, 0, 0], zoom: 0, minZoom: -8, maxZoom: 5 };
    this.lost = (event) => {
      event.preventDefault();
      lost();
    };
    // The event does not rise from the canvas, but passes here on its way down.
    parent.addEventListener("webglcontextlost", this.lost, true);
    this.rested = rested;
    this.asked = 0;
    this.isResting = false;
    this.pointer = (event) => this.pointed(event);
    for (const name of POINTER) parent.addEventListener(name, this.pointer, true);
    this.deck = new Deck({
      parent,
      deviceProps: { type: "webgl" },
      views: new OrthographicView({ flipY: false }),
      controller: { inertia: 200 },
      viewState: this.view,
      pickingRadius: PICK_PX,
      // A long press is a click too. The time also counts how long finding the thing takes, which
      // is seconds for the first click on a slow machine.
      eventRecognizerOptions: { click: { time: Infinity } },
      layers: [],
      onViewStateChange: ({ viewState }) => {
        this.view = viewState;
        this.deck.setProps({ viewState });
        this.moveOn();
        moved(...this.camera().slice(0, 3));
      },
      onClick: ({ layer, index }) => {
        const things = layer?.props.things;
        if (things && index >= 0) clicked(things[index * 2], things[index * 2 + 1]);
        else clicked(0, 0);
      },
      onError: (error) => {
        console.error("map:", error.message);
        // It could not even start, so there will be no picture.
        if (!this.deck?.device) lost();
      },
      onResize: () => this.waiting && this.lookAt(...this.waiting),
      getCursor: ({ isDragging, isHovering }) => (isDragging ? "grabbing" : isHovering ? "pointer" : "grab"),
    });
    this.background();
  }

  /** Only a mouse can rest on a thing without a click. */
  pointed({ type, pointerType, buttons, clientX, clientY }) {
    if (pointerType !== "mouse") return;
    const isMove = type === "pointermove" && !buttons;
    // Browsers say it again when only the page under the mouse has changed.
    if (isMove && this.mouse?.x === clientX && this.mouse.y === clientY) return;
    this.mouse = isMove ? { x: clientX, y: clientY } : null;
    this.moveOn();
    if (isMove) this.timer = setTimeout(() => this.rest(clientX, clientY), REST_MS);
  }

  moveOn() {
    clearTimeout(this.timer);
    this.asked++;
    if (this.isResting) this.rested(0, 0, 0, 0);
    this.isResting = false;
  }

  async rest(clientX, clientY) {
    const asked = this.asked;
    const box = this.parent.getBoundingClientRect();
    const [x, y] = [clientX - box.left, clientY - box.top];
    const failed = (error) => console.error("map:", error.message);
    const found = await this.deck.pickObjectAsync({ x, y, radius: PICK_PX }).catch(failed);
    const things = found?.layer?.props.things;
    if (asked !== this.asked || !things || !(found.index >= 0)) return;
    const [kind, number] = [things[found.index * 2], things[found.index * 2 + 1]];
    if (!kind) return;
    this.isResting = true;
    this.rested(kind, number, x, y);
  }

  close() {
    this.moveOn();
    this.parent.removeEventListener("webglcontextlost", this.lost, true);
    for (const name of POINTER) this.parent.removeEventListener(name, this.pointer, true);
    this.deck.finalize();
  }

  /** The size of the map. It is asked for several times in a picture, and each time the browser may
   * have to lay out the page again: so it is kept until the code that asks is through. */
  size() {
    if (!this.known) {
      this.known = [this.parent.clientWidth, this.parent.clientHeight];
      queueMicrotask(() => (this.known = null));
    }
    return this.known;
  }

  shorter() {
    return Math.max(Math.min(...this.size()), 1);
  }

  camera() {
    const [east, north] = this.view.target;
    return [east, north, this.shorter() / 2 ** this.view.zoom, ...this.size()];
  }

  lookAt(east, north, wide) {
    // The zoom depends on the size, which the element may not have yet.
    const [width, height] = this.size();
    this.waiting = width && height ? null : [east, north, wide];
    const zoom = Math.min(Math.max(Math.log2(this.shorter() / wide), this.view.minZoom), this.view.maxZoom);
    this.view = { ...this.view, target: [east, north, 0], zoom, transitionDuration: 0 };
    this.deck.setProps({ viewState: this.view });
  }

  /** The plugins' own symbols, behind the built-in ones. */
  symbolBook(own) {
    this.book = symbols(own);
    this.made = new WeakMap();
    this.thingLayers();
    this.show();
  }

  setLook(name) {
    if (this.look === LOOKS[name]) return;
    this.look = LOOKS[name];
    this.background();
    this.shapeLayers();
    this.placeLayer();
    this.lineLayers();
    this.made = new WeakMap();
    this.thingLayers();
    this.show();
  }

  background() {
    this.parent.style.backgroundColor = `rgb(${this.look.background.slice(0, 3)})`;
  }

  piece(id, pixels, cells, west, south, side) {
    // A sample is a point; its pixel lies around it.
    const half = side / cells / 2;
    const image = new ImageData(new Uint8ClampedArray(pixels), cells, cells);
    this.pieces.set(id, new BitmapLayer({ id: "ground-" + id, image, bounds: [west - half, south - half, west + side - half, south + side - half], textureParameters: { addressModeU: "clamp-to-edge", addressModeV: "clamp-to-edge", minFilter: "linear", magFilter: "linear" } }));
  }

  ground(ids) {
    this.shown = ids;
    const keep = new Set(ids);
    for (const id of this.pieces.keys()) if (!keep.has(id)) this.pieces.delete(id);
    this.show();
  }

  shapes(kinds) {
    this.map = Object.fromEntries(Object.entries(kinds).map(([kind, of]) => [kind, split(of)]));
    this.shapeLayers();
    this.show();
  }

  shapeLayers() {
    if (!this.map) return;
    const { look, map } = this;
    const area = (id, data, color) => new SolidPolygonLayer({ id, data, positionFormat: "XY", getPolygon: polygon, getFillColor: color, updateTriggers: { getFillColor: look.column } });
    const areas = (id, data, color) => area(id, data.filter((d) => d.area), color);
    const path = (id, data, color, least) =>
      new PathLayer({ id, data: data.filter((d) => !d.area && d.points.length > 2), positionFormat: "XY", getPath: (d) => d.points, getWidth: (d) => d.width, widthMinPixels: least, jointRounded: true, capRounded: true, getColor: color, updateTriggers: { getColor: look.column } });
    const road = (d) => look.roads[d.class] ?? look.roads.other;
    // Below the contour lines, and above them.
    this.low = [areas("forest", map.forest, look.forest), areas("water", map.water, look.water)];
    this.high = [
      areas("paved", map.road, road),
      path("roads", map.road, road, 0.8),
      areas("buildings", map.building, look.building),
      areas("wall-areas", map.wall, look.wall),
      path("walls", map.wall, look.wall, 0.6),
      areas("rocks", map.rock, look.rock),
    ];
  }

  placeLayer() {
    const { points, names, sizes } = this.places;
    this.names = new TextLayer({
      id: "places",
      data: names.map((name, i) => ({ name, i })),
      getPosition: ({ i }) => [points[i * 2], points[i * 2 + 1]],
      getText: (d) => d.name,
      getSize: ({ i }) => sizes[i],
      ...this.text(this.look.text),
    });
  }

  text(color) {
    const { look } = this;
    return { fontFamily: FONT, characterSet: "auto", fontWeight: 600, fontSettings: { sdf: true, fontSize: 32, buffer: 8, radius: 8, smoothing: 0.22 }, outlineWidth: 5, outlineColor: look.halo, getColor: color, updateTriggers: { getColor: look.column } };
  }

  contours(thin, strong, coast) {
    this.ends = { thin, strong, coast };
    this.lineLayers();
    this.show();
  }

  lineLayers() {
    const { ends, look } = this;
    if (ends) this.contourLayers = [bits("thin", ends.thin, look.thin, 1), bits("strong", ends.strong, look.strong, 1.3), bits("coast", ends.coast, look.coast, 1.5)];
  }

  plain(on) {
    this.isPlain = on;
    this.show();
  }

  grid() {
    const ends = [];
    const far = GRID_LINES * GRID_M;
    for (let i = -GRID_LINES; i <= GRID_LINES; i++) ends.push(i * GRID_M, -far, i * GRID_M, far, -far, i * GRID_M, far, i * GRID_M);
    return bits("grid", new Float32Array(ends), this.look.grid, 1);
  }

  /** The things are pairs of a kind and a number. Without places those of before stay. */
  draw(list, things, places) {
    if (places) {
      this.places = places;
      this.placeLayer();
    }
    this.list = list;
    this.picked = new Set(Array.from({ length: things.length / 2 }, (_, i) => code(things, i)));
    this.thingLayers();
    this.show();
  }

  thingLayers() {
    const layers = { areas: [], lines: [], symbols: [], labels: [] };
    for (const of of this.list) {
      of.length = of.tones.length;
      let made = this.made.get(of);
      if (!made) {
        const pick = { pickable: of.things.some((n, i) => i % 2 === 0 && n > 0), things: of.things };
        made = this[of.kind](of, pick);
        this.made.set(of, made);
      }
      // A layer that fades keeps what it has on the graphics card.
      if (made.some((layer) => layer.props.opacity !== of.opacity)) {
        made = made.map((layer) => layer.clone({ opacity: of.opacity }));
        this.made.set(of, made);
      }
      layers[of.kind === "points" ? "lines" : of.kind].push(...made);
      if (this.picked.size && (of.kind === "symbols" || of.kind === "points")) {
        const at = [];
        for (let i = 0; i < of.length; i++) if (of.marked?.[i] || this.picked.has(code(of.things, i))) at.push(i);
        if (at.length) layers.symbols.push(this.ring(of, at));
      }
    }
    this.things = layers;
  }

  /** Colours of all entries, `share` of their strength. */
  colours(of, share = () => 1) {
    const out = new Uint8Array(of.length * 4);
    for (let i = 0; i < of.length; i++) {
      out.set(colour(this.look, of.tones[i]), i * 4);
      out[i * 4 + 3] = of.strengths[i] * 2.55 * share(i);
    }
    return out;
  }

  ring(of, at) {
    // A point is small itself, and men who are picked together stand close.
    const isAlone = (i) => this.picked.size === 1 && this.picked.has(code(of.things, i));
    const isSmall = (i) => of.kind === "points" || (of.marked?.[i] === 2 && !isAlone(i));
    return new ScatterplotLayer({ id: of.id + "-ring", data: at, getPosition: (i) => [of.places[i * 3], of.places[i * 3 + 1]], radiusUnits: "pixels", getRadius: (i) => (isSmall(i) ? SMALL_RING_PX : 17), filled: false, stroked: true, lineWidthUnits: "pixels", getLineWidth: (i) => (isSmall(i) ? 1 : 2), getLineColor: this.look.ring, updateTriggers: { getLineColor: this.look.column } });
  }

  points(of, pick) {
    const attributes = { getPosition: { value: of.places, size: 3 }, getRadius: { value: of.radii, size: 1 }, getFillColor: { value: this.colours(of), size: 4, normalized: true } };
    return [new ScatterplotLayer({ id: of.id, ...pick, data: { length: of.length, attributes }, radiusMinPixels: 2 })];
  }

  icons(id, props, of, color) {
    const { places, angles, icons, size } = of;
    return new IconLayer({ id, ...props, iconAtlas: this.book.atlas, billboard: false, sizeUnits: "pixels", data: { length: icons.length, attributes: { getPosition: { value: places, size: 3 }, getAngle: { value: angles, size: 1 }, getColor: { value: color, size: 4, normalized: true } } }, getIcon: (_, { index }) => icons[index], getSize: size, updateTriggers: { getIcon: Array.from(icons).join(), getSize: of.sizes ?? size, getPixelOffset: of.offsets } });
  }

  symbols(of, pick) {
    // Against the clock from north.
    const angles = Float32Array.from(of.headings, (h, i) => (this.book.turns[of.symbols[i]] ? -h : 0));
    const { inside, edge } = this.book;
    const size = (_, { index }) => SYMBOL_PX * (of.strong[index] ? STRONG : 1);
    const all = { places: of.places, angles, icons: of.symbols, size, sizes: of.strong.join() };
    const share = (i) => STATES[of.states[i]];
    const edges = new Uint8Array(of.length * 4);
    for (let i = 0; i < of.length; i++) {
      edges.set(this.look.edge, i * 4);
      edges[i * 4 + 3] *= (of.strengths[i] / 100) * share(i);
    }
    const layers = [this.icons(of.id + "-edge", { iconMapping: edge }, all, edges), this.icons(of.id, { ...pick, iconMapping: inside }, all, this.colours(of, share))];
    return of.signs.at.length ? [...layers, ...this.signs(of)] : layers;
  }

  /** The small symbols to the right of the symbols they belong to. */
  signs(of) {
    const { at, symbols: icons, tones, slots } = of.signs;
    const { inside, edge } = this.book;
    const places = new Float32Array(at.length * 3);
    at.forEach((i, k) => places.set(of.places.subarray(i * 3, i * 3 + 3), k * 3));
    const colours = this.colours({ length: at.length, tones, strengths: Uint8Array.from(at, (i) => of.strengths[i]) });
    const edges = new Uint8Array(at.length * 4);
    at.forEach((i, k) => {
      edges.set(this.look.edge, k * 4);
      edges[k * 4 + 3] *= of.strengths[i] / 100;
    });
    const all = { places, angles: new Float32Array(at.length), icons, size: SIGN_PX, offsets: slots.join() };
    const beside = { getPixelOffset: (_, { index }) => [SIGNS[0] + SIGNS[1] * slots[index], 0] };
    return [this.icons(of.id + "-sign-edge", { ...beside, iconMapping: edge }, all, edges), this.icons(of.id + "-signs", { ...beside, iconMapping: inside }, all, colours)];
  }

  lines(of, pick) {
    let from = 0;
    const paths = Array.from(of.counts, (count) => of.places.subarray(from, (from += count * 3)));
    const colours = this.colours(of);
    const colourOf = (i) => colours.subarray(i * 4, i * 4 + 4);
    const dashed = of.dashed.some((d) => d);
    const layers = [
      new PathLayer({
        id: of.id,
        ...pick,
        data: paths,
        getPath: (d) => d,
        positionFormat: "XYZ",
        widthUnits: "pixels",
        getWidth: (_, { index }) => of.widths[index],
        getColor: (_, { index }) => colourOf(index),
        jointRounded: true,
        ...(dashed && { extensions: [DASHES], getDashArray: (_, { index }) => (of.dashed[index] ? [4, 3] : [0, 0]), dashJustified: true }),
      }),
    ];
    const ends = Array.from(of.arrows.keys()).filter((i) => of.arrows[i]);
    if (ends.length) {
      const places = new Float32Array(ends.length * 3);
      const angles = new Float32Array(ends.length);
      const color = new Uint8Array(ends.length * 4);
      ends.forEach((i, k) => {
        const path = paths[i];
        const [x, y] = path.subarray(-3);
        const [x0, y0] = path.subarray(-6, -3);
        places.set([x, y, 0], k * 3);
        angles[k] = (Math.atan2(y - y0, x - x0) * 180) / Math.PI - 90;
        color.set(colourOf(i), k * 4);
      });
      layers.push(this.icons(of.id + "-arrows", { iconMapping: this.book.inside }, { places, angles, icons: new Uint8Array(ends.length).fill(ARROW), size: 18 }, color));
    }
    return layers;
  }

  areas(of, pick) {
    const colours = this.colours(of);
    const shapes = of.shapes.map(({ middle, radius, rings }, i) => {
      if (!rings) {
        const round = new Float32Array(ROUND * 2);
        for (let k = 0; k < ROUND; k++) {
          const angle = (k / ROUND) * Math.PI * 2;
          round.set([middle[0] + Math.cos(angle) * radius, middle[1] + Math.sin(angle) * radius], k * 2);
        }
        rings = [round];
      }
      const points = new Float32Array(rings.reduce((n, r) => n + r.length, 0));
      const holes = [];
      let at = 0;
      for (const ring of rings) {
        if (at) holes.push(at);
        points.set(ring, at);
        at += ring.length;
      }
      return { i, rings, points, holes, color: colours.subarray(i * 4, i * 4 + 4) };
    });
    const inside = shapes.filter((s) => of.inside[s.i]);
    const edges = shapes.filter((s) => of.edge[s.i]).flatMap((s) => s.rings.map((ring) => ({ ...s, ring })));
    const things = (list) => ({ pickable: pick.pickable, things: list.flatMap((s) => [of.things[s.i * 2], of.things[s.i * 2 + 1]]) });
    return [
      new SolidPolygonLayer({ id: of.id, ...things(inside), data: inside, positionFormat: "XY", getPolygon: polygon, getFillColor: ({ color: [r, g, b, a] }) => [r, g, b, a * INSIDE_SHARE] }),
      new PathLayer({ id: of.id + "-edge", ...things(edges), data: edges, positionFormat: "XY", getPath: (s) => [...s.ring, s.ring[0], s.ring[1]], widthUnits: "pixels", getWidth: 1.6, jointRounded: true, getColor: (s) => s.color }),
    ];
  }

  labels(of) {
    const colours = this.colours(of);
    const data = of.texts.map((text, i) => ({ text, i }));
    const color = ({ i }) => colours.subarray(i * 4, i * 4 + 4);
    return [new TextLayer({ id: of.id, data, getText: (d) => d.text, getPosition: ({ i }) => [of.places[i * 3], of.places[i * 3 + 1]], getSize: 12, getPixelOffset: ({ i }) => [of.offsets[i * 2], of.offsets[i * 2 + 1]], getTextAnchor: ({ i }) => SIDES[Math.sign(of.offsets[i * 2])] ?? "middle", ...this.text(color) })];
  }

  show() {
    const { areas, lines, symbols, labels } = this.things;
    const ground = this.shown.map((id) => this.pieces.get(id)).filter(Boolean);
    const map = [this.isPlain ? [this.grid()] : [], ground, areas, this.low, this.contourLayers, this.high, lines, symbols, labels, this.names];
    this.deck.setProps({ layers: map.flat().filter(Boolean) });
  }
}
