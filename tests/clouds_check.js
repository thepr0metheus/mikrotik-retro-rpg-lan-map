'use strict';

/*
 * The map looked at through somebody's eyes, without a browser: what lies over which network for every verdict, and what that
 * hides and leaves in sight, as numbers, for the tests to judge.
 *
 * One page is opened, and each look is taken on it in its turn: so a look also shows what is left of the one before.
 */

const fs = require('fs');
const path = require('path');
const { open } = require('./browser.js');

const STYLE = fs.readFileSync(path.join(__dirname, '..', 'web', 'style.css'), 'utf8');

/** How far the clouds drift to either side, in units of the map: the style sheet is what says it. */
function drift() {
  return STYLE.match(/@keyframes drift \{ from \{ transform: translateX\((-?\d+)px\); \} to \{ transform: translateX\((-?\d+)px\); \} \}/).slice(1).map(Number);
}

/** Runs in the page: from now on it is known what painter a picture on the map has come from. */
function remember() {
  const { picture } = Gallery;
  globalThis.painters = new Map();
  Gallery.picture = (Painter, ...given) => {
    const node = picture.call(Gallery, Painter, ...given);
    painters.set(node, { Painter, given });
    return node;
  };
}

/**
 * Runs in the page: one look at the map, through the `eyes` of a device or those of a whole network. `verdicts` are the
 * test's own; without them the page works them out by itself. `seed` is for every network at once: the clouds of others.
 * `asked` is what is being searched for, `pinned` are the machines pinned, and `layers` are those switched on or off.
 */
function look({ eyes = '', watching = '', asked = '', verdicts = null, seed = null, folded = [], empty = [], places = {}, pinned = [], layers = {} }) {
  const { sight } = Object.getPrototypeOf(page);
  page.sight = !verdicts ? sight : () => {
    const told = new Map(Object.entries(verdicts));
    return Object.assign(sight.call(page), { ofDevice: () => told, ofSegment: () => told });
  };
  globalThis.seedOf = globalThis.seedOf || Clouds.seed;
  Clouds.seed = seed === null ? seedOf : () => seed;
  page.places.looks = Object.fromEntries(folded.map((key) => [key, { folded: true }]));
  Object.assign(page.places.places, places);
  for (const device of page.world.devices) {
    Object.assign(device, { online: !device.homes.some((key) => empty.includes(key)), pinned: pinned.includes(device.key) });
  }
  Object.assign(page, { eyes, watching, asked });
  Object.assign(page.layers, { devices: true }, layers);
  painters.clear();
  const before = new Set(Gallery.kept.keys());
  // Between one look and the next some time goes by.
  clock += 1250;
  page.draw();
  return { painted: [...Gallery.kept.keys()].filter((key) => !before.has(key)).map((key) => JSON.parse(key)[0]),
           clock: clock / 1000, since: Number(page.clouds.node.style['--since'].replace(/s$/, '')) };
}

/** Runs in the page: what lies on the map now. */
function lies([from, to]) {
  const pixel = (units) => units / Canvas.SIZE;
  const kind = (node) => (painters.has(node) ? painters.get(node).Painter.name : node.localName);
  const corner = (node) => node.getAttribute('transform').match(/-?[\d.]+/g).map(Number);
  const drifts = Array.from({ length: pixel(to - from) + 1 }, (_, step) => pixel(from) + step);

  /** The pictures the clouds over a network are made of, each with the pixel its corner stands on. No wall and no padlock is one of them. */
  const sheets = (key) => page.clouds.node.children.filter((node) => node.dataset.cloud === key).flatMap((cloud) => cloud.children)
    .filter((node) => ['Heap', 'Mist'].includes(kind(node))).flatMap((node) => {
      const { Painter, given } = painters.get(node);
      const [x, y] = corner(node).map(pixel);
      return new Painter(...given).layers.map(({ canvas }) => ({ canvas, x, y }));
    });

  /** How many pixels of a box are hidden wherever the clouds drift to, how many are hidden at least sometimes, and how many there are. */
  const hidden = (clouds, { x, y, width, height }) => {
    const found = [0, 0, 0];
    for (let across = Math.floor(pixel(x)); across < pixel(x + width); across += 1) {
      for (let down = Math.floor(pixel(y)); down < pixel(y + height); down += 1) {
        // Each picture drifts by itself: a pixel is hidden for sure when one of them alone never leaves it.
        const under = clouds.map(({ canvas, ...at }) => drifts.map((aside) => canvas.cells[canvas.spot(across - at.x - aside, down - at.y)] > 0));
        found[0] += under.some((one) => one.every(Boolean)) ? 1 : 0;
        found[1] += under.some((one) => one.some(Boolean)) ? 1 : 0;
        found[2] += 1;
      }
    }
    return found;
  };

  const number = (node, name) => Number(node.getAttribute(name));
  /** The place a frame takes with its line. */
  const framed = (rect) => {
    const line = number(rect, 'stroke-width');
    return { x: number(rect, 'x') - line / 2, y: number(rect, 'y') - line / 2, width: number(rect, 'width') + line, height: number(rect, 'height') + line };
  };

  //: A letter of a caption: no wider than this, and no taller, with what hangs below its line.
  const LETTER = { width: 8, height: 13 };
  const houses = (castle) => {
    const clouds = sheets(castle.segment.key);
    const drawn = castle.houses(page).children;
    return castle.devices.map((device, order) => {
      const { x, y } = castle.spot(order);
      const name = { x: x + 30, y: y + 14 - LETTER.height / 2, width: Castle.label(device).length * LETTER.width, height: LETTER.height };
      return { key: device.key, picture: hidden(clouds, { x, y, width: 24, height: 24 }), name: hidden(clouds, name),
               frames: drawn[order].children.filter((node) => node.localName === 'rect').map((rect) => hidden(clouds, framed(rect))) };
    });
  };

  /** What part of each wall round a yard is hidden, if only sometimes. */
  const walls = ({ box, gate, segment: { key, colour } }) => {
    const [clouds, keep] = [sheets(key), new Keep({ box, gate, colour })];
    const part = (x, y, width, height) => {
      const [, ever, all] = hidden(clouds, { x: x * Canvas.SIZE, y: y * Canvas.SIZE, width: width * Canvas.SIZE, height: height * Canvas.SIZE });
      return ever / all;
    };
    const { left, right } = keep.flanks;
    const tall = keep.near - Keep.WALL - keep.back;
    return { left: part(left, keep.back, Keep.SIDE, tall), right: part(right, keep.back, Keep.SIDE, tall),
             back: part(keep.left, keep.back - Keep.WALL, keep.right - keep.left, Keep.WALL) };
  };

  /** How much of the words beside the pier has clouds behind it: both are white. */
  const lost = (words) => {
    const [size, x, y] = ['font-size', 'x', 'y'].map((name) => number(words, name));
    const width = words.textContent.length * size * 0.6;
    return hidden(sheets(page.world.ends.internet), { x: x - width / 2, y: y - size / 2, width, height: size })[1];
  };

  /** Where a house stands, by its caption. */
  const stands = (house) => ['x', 'y'].map((name) => number(house.querySelector('text'), name));

  /** Whether the pointer goes through a thing: the thing says so, or what it lies in does. */
  const through = (node) => node && (node.getAttribute('pointer-events') === 'none' || through(node.parentNode));

  const groups = Object.entries(page.groups);
  const aloft = page.groups.boards.querySelectorAll('.house');
  const boards = page.groups.boards.children.filter((node) => !aloft.some((house) => node.contains(house)));
  return {
    trouble: document.getElementById('trouble').textContent,
    layers: page.map.children.map((node) => groups.find(([, group]) => group === node)[0]),
    clouds: page.clouds.node.children.map((node) => ({ key: node.dataset.cloud, state: node.dataset.state, pictures: node.children.map(kind),
                                                       turn: node.classList.contains('fresh') ? node.style['--turn'] : null })),
    houses: Object.fromEntries(page.castles.filter((castle) => !castle.look.folded).map((castle) => [castle.segment.key, houses(castle)])),
    walls: Object.fromEntries(page.castles.filter((castle) => sheets(castle.segment.key).length).map((castle) => [castle.segment.key, walls(castle)])),
    lost: lost(page.pierWords()),
    plates: Object.fromEntries(page.castles.map((castle) => [castle.segment.key, castle.plate()])),
    aloft: aloft.map((house) => ({ key: house.dataset.device, at: stands(house),
                                   own: stands(page.groups.devices.querySelector(`[data-device="${house.dataset.device}"]`)) })),
    boards: boards.filter((node) => kind(node) !== 'Padlock').map((node) => node.textContent),
    locks: boards.filter((node) => kind(node) === 'Padlock').map((node) => ({ x: corner(node)[0], y: corner(node)[1],
                                                                              width: number(node, 'width') })),
    catching: [page.clouds.node, page.groups.boards].flatMap((group) => group.querySelectorAll('image,rect,text')).filter((node) => !through(node)).length,
  };
}

/** Runs in the page: the pointer comes over a thing and leaves it: over which networks the clouds are parted each time. */
function hovered(things) {
  const parted = () => page.clouds.node.children.filter((node) => node.classList.contains('parted')).map((node) => node.dataset.cloud);
  return things.map((thing) => ['pointerenter', 'pointerleave'].map((kind) => {
    const node = document.querySelector(thing);
    (node.closest('.castle') || node).fire(kind);
    return parted();
  }));
}

/** Runs in the page: the front of a castle, with a gate on every side there is and with none, against the whole castle. */
function fronts() {
  const [{ box, segment: { colour } }] = page.castles;
  const [middle, level] = [box.x + box.width / 2, box.y + box.height / 2];
  const gates = [null, ...[['left', level], ['right', level], ['top', middle], ['foot', middle]].map(([side, at]) => ({ side, at, wide: 22 }))];
  return gates.map((gate) => {
    const [whole, front] = [Keep, Rampart].map((Kind) => {
      const one = new Kind({ box, gate, colour });
      return one.node && one.canvas;
    });
    const own = [...front.cells.keys()].filter((at) => front.cells[at]);
    // The passage through a side wall, in pixels: the wall's own strip as tall as the road is wide.
    const { flanks } = new Keep({ box, gate, colour });
    const way = gate && gate.side in flanks ? Array.from({ length: Keep.SIDE * 10 }, (_, order) => (
      front.spot(flanks[gate.side] + (order % Keep.SIDE), Math.round(level / Canvas.SIZE) - 5 + Math.floor(order / Keep.SIDE)))) : [];
    return { side: gate && gate.side, pixels: own.length, other: own.filter((at) => front.cells[at] !== whole.cells[at]).length,
             shadows: own.filter((at) => front.cells[at] >>> 24 < 255).length, way: [way.filter((at) => front.cells[at]).length, way.length] };
  });
}

async function main() {
  const { told, looks } = JSON.parse(fs.readFileSync(0, 'utf8'));
  const opened = await open('index.html', told);
  opened.run(remember);
  const found = {};
  for (const [name, { hover, ...about }] of Object.entries(looks)) {
    found[name] = { ...opened.run(look, about), ...opened.run(lies, drift()) };
    if (hover) found[name].parted = opened.run(hovered, hover);
  }
  process.stdout.write(JSON.stringify({ looks: found, fronts: opened.run(fronts), unsaid: opened.unsaid }));
}

main().catch((error) => {
  process.stderr.write(`${error.stack}\n`);
  process.exit(1);
});
