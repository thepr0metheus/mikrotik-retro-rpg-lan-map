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

async function main() {
  const { worlds, asks } = JSON.parse(fs.readFileSync(0, 'utf8'));
  const found = {};
  for (const [name, answers] of Object.entries(worlds)) {
    const opened = await open('index.html', answers);
    found[name] = { ...opened.run(facts), unsaid: opened.unsaid };
    if (asks.includes(name)) Object.assign(found[name], { queue: opened.run(queued) });
    if (asks.includes(name)) Object.assign(found[name], { roll: (await open('index.html', answers)).run(rolled) });
  }
  process.stdout.write(JSON.stringify(found));
}

main().catch((error) => {
  process.stderr.write(`${error.stack}\n`);
  process.exit(1);
});
