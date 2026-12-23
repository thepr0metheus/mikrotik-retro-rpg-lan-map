'use strict';

/* The map drawn without a browser, over several worlds: what stands where, as numbers, for the tests to judge. */

const fs = require('fs');
const { open } = require('./browser.js');

/** Runs in the page: everything the map has put somewhere. */
function facts() {
  const town = page.places.of('router');
  const square = page.square();
  const corridors = page.corridors(town);
  const round = new Round(Plaza.box(town, square));
  const between = corridors.flatMap((from) => corridors.filter((to) => to !== from).map((to) => [from, to]));
  return {
    trouble: document.getElementById('trouble').textContent,
    field: Look.FIELD,
    castles: page.castles.map((castle) => ({ key: castle.segment.key, area: castle.area(), box: castle.box, gate: castle.gate, plate: castle.plate() })),
    square: { x: town.x - square.width / 2, y: town.y - square.height / 2, ...square },
    guardian: { ...Plaza.box(town, square), feet: Plaza.FEET, label: Plaza.LABEL },
    roads: corridors.map((corridor) => ({ key: corridor.key, points: corridor.spine, ground: Roadwork.ground(corridor, page.access) })),
    stands: Object.fromEntries(Object.entries(MapPage.STANDS).map(([name, Kind]) => {
      const node = document.querySelector(`[data-move="${name}"]`);
      return [name, { ...Kind.ground(page.places.of(name)), foot: Kind.foot(page.places.of(name)), href: node.getAttribute('href'),
                      text: node.textContent }];
    })),
    ways: between.map(([from, to]) => ({ from: from.key, to: to.key, steps: new Track(round.path(from, to)).steps })),
    carts: page.carts.map((cart) => ({ key: cart.key, spot: cart.spot })),
    painted: [...Gallery.kept.keys()].map((key) => JSON.parse(key)).map(([kind, , ...given]) => ({ kind, given })),
  };
}

/** Runs in the page: the row of carts put in order, one of them held by the mouse. Whether the held one ever left its place. */
function queued() {
  const [one] = page.carts;
  const carts = [40, 10, 30, 20].map((y, order) => ({ ...one, key: `cart ${order}`, spot: { x: 0, y }, node: one.node.cloneNode(false) }));
  const row = document.createElement('g');
  row.append(...carts.map((cart) => cart.node));
  const held = carts[1];
  let left = 0;
  let parent = held.node.parentNode;
  Object.defineProperty(held.node, 'parentNode', { get: () => parent, set: (value) => { left += value === null ? 1 : 0; parent = value; } });
  page.held = { key: held.key, node: held.node, since: 0 };
  page.carts = [...carts];
  for (let turn = 0; turn < carts.length; turn += 1) page.queue();
  page.held = null;
  return { left, rows: page.carts.map((cart) => cart.spot.y), drawn: row.children.map((node) => carts.find((cart) => cart.node === node).spot.y) };
}

/** Runs in the page: an hour of the roads at ten frames a second would be long; a minute is enough for every cart to turn. */
function rolled() {
  const seen = new Set();
  for (let frame = 0; frame < 600; frame += 1) {
    clock += 100;
    page.roll();
    for (const cart of page.carts) seen.add(`${cart.key} ${cart.ride.view}`);
  }
  const { pupil } = page.guardian;
  return { seen: [...seen], eye: pupil.getAttribute('transform'), gaze: Guardian.GAZE };
}

/**
 * Runs in the page: every board that stands on the map while somebody looks through the guests' eyes, and one more with a list
 * of doors as long as a home may have. Where each begins and ends, and where each of its lines does, by what the drawing says.
 */
function boards(doors) {
  const number = (node, name) => Number(node.getAttribute(name));
  const line = (words) => {
    const [x, long] = [number(words, 'x'), number(words, 'textLength')];
    const from = words.getAttribute('text-anchor') === 'start' ? x : x - long / 2;
    return { from, to: from + long, letters: words.textContent.length, how: words.getAttribute('lengthAdjust') };
  };
  page.watching = page.world.segments.find((one) => one.title === 'Guests').key;
  page.draw();
  const signs = [...page.map.querySelectorAll('.sign'), page.board(600, 300, doors, Look.ROAD_EDGE, true)];
  return signs.map((sign) => {
    const x = number(sign, 'data-x');
    return { words: sign.textContent, from: x, to: x + number(sign, 'data-width'), lines: sign.querySelectorAll('text').map(line) };
  });
}

/**
 * Runs in the page: the map saved as a picture, with all its layers or with one switched off by its button in the menu. How many
 * things of each layer the picture shows. It is made of the drawing alone, so a thing is hidden there only if the drawing says so.
 */
async function saved(off = '') {
  let drawing = null;
  globalThis.XMLSerializer = class { serializeToString(node) { drawing = node; return ''; } };
  globalThis.Image = class { decode() { return Promise.resolve(); } };
  const press = () => page.layerList().querySelectorAll('button').find((button) => button.textContent === say(`layer.${off}`)).click();
  if (off) press();
  await page.snapshotPng();
  const shown = Object.keys(page.layers).map((layer) => {
    // The picture is made of a copy of the map: the copy's parts stand in the order of the map's own.
    const part = drawing.children[page.map.children.indexOf(page.groups[layer])];
    return [layer, part.getAttribute('display') === 'none' ? 0 : part.childElementCount];
  });
  if (off) press();
  return Object.fromEntries(shown);
}

async function main() {
  const { worlds, asks, doors } = JSON.parse(fs.readFileSync(0, 'utf8'));
  const found = {};
  for (const [name, answers] of Object.entries(worlds)) {
    const opened = await open('index.html', answers);
    found[name] = { ...opened.run(facts), unsaid: opened.unsaid };
    if (!asks.includes(name)) continue;
    // Somebody looks through the guests' eyes from here on, so there is a note on the map too: a sign by their road.
    found[name].boards = opened.run(boards, doors);
    const whole = await opened.run(saved);
    found[name].pictures = { whole };
    for (const layer of Object.keys(whole)) found[name].pictures[layer] = await opened.run(saved, layer);
    Object.assign(found[name], { queue: opened.run(queued), roll: (await open('index.html', answers)).run(rolled) });
  }
  process.stdout.write(JSON.stringify(found));
}

main().catch((error) => {
  process.stderr.write(`${error.stack}\n`);
  process.exit(1);
});
