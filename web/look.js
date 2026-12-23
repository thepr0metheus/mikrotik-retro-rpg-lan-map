'use strict';

/*
 * What everything drawn on the map is made with: SVG nodes, and the sizes and colours of things.
 *
 * It holds no drawing of its own. The painters of castles, roads and signs take it, and so do the pages beside the
 * map that show the same things.
 */

const NS = 'http://www.w3.org/2000/svg';

class Svg {
  static el(tag, attrs, ...children) {
    const node = document.createElementNS(NS, tag);
    for (const [name, value] of Object.entries(attrs || {})) {
      if (value === null || value === undefined || value === false) continue;
      node.setAttribute(name, value === true ? '' : String(value));
    }
    node.append(...children.filter((child) => child !== null && child !== undefined));
    return node;
  }

  static words(x, y, text, attrs) {
    const node = Svg.el('text', {
      x, y, 'text-anchor': 'middle', 'dominant-baseline': 'central',
      'font-family': 'ui-monospace, monospace', ...attrs,
    });
    node.textContent = text;
    return node;
  }

  /** Where a pointer event landed, in the coordinates the map is drawn in. */
  static point(svg, event) {
    const box = svg.getBoundingClientRect();
    const view = svg.viewBox.baseVal;
    const width = view.width || Look.FIELD.width;
    const height = view.height || Look.FIELD.height;
    return {
      x: view.x + (event.clientX - box.left) * (width / box.width),
      y: view.y + (event.clientY - box.top) * (height / box.height),
    };
  }
}

class Look {
  //: The island's size. It can be dragged by the edge, so it changes — but it lives in one place.
  static FIELD = { width: 1200, height: 860 };
  static ISLAND = { least: { width: 700, height: 500 }, most: { width: 3600, height: 2600 } };
  //: How wide the sea is around the island, the sand around the grass, and the strip of sea the pier stands in.
  static SHORE = 24;
  static BEACH = 14;
  static PIER = 60;
  /** The island `edge` in from the sea: at SHORE the sand begins, a BEACH further the grass. */
  static land(edge) {
    const { width, height } = Look.FIELD;
    return { x: edge, y: edge, width: width - edge * 2, height: height - edge * 2 - Look.PIER };
  }

  //: How far a yard's houses keep from its edge: the walls stand on that band.
  static MARGIN = 14;
  //: A house is a row: picture on the left, caption on the right. Many houses, several columns.
  static ROW = { width: 186, height: 32 };
  static COLUMN_ROWS = 8;
  //: How many units of the map a pixel of a picture takes: the houses' pictures and the painted ones alike.
  static HOUSE = 2;
  static SEA = '#2f6fbf';
  static SAND = '#e3cf8f';
  static GRASS = '#5fae45';
  static YARD = '#cdbb8b';
  static STONE = '#8b9099';
  static DARK = '#3b2a1a';
  static ROAD_EDGE = '#8a7248';
  static MOSS = '#4c9434';
  static FOG = '#9aa0a6';
  static GOLD = '#ffd34d';
  static INK = '#3b2a14';
  static BOARD = '#f3e6bf';
  //: From the widest road to the narrowest. A castle takes the width of its best road.
  static RANK = ['all', 'most', 'ports', 'puzzle'];

  //: How access is shown: by the width of the road, by a barrier at the gate, or by a flag.
  static SHOWS = ['width', 'barriers', 'flags'];
  //: Castle colours: the same ones the server offers, so the choice comes from one set.
  static PALETTE = ['#1d9e75', '#7f77dd', '#f0a020', '#3f6fb5', '#d4537e', '#639922'];
  static PLAIN = 16;
  //: How wide a road is for what it lets through. A road the map could not read is as narrow as one for ports only.
  static WIDTHS = { all: 22, most: 22, ports: 11, puzzle: 11 };

  /** How a road looks: how wide it is, and whether it is drawn as one nobody could read. null is no road at all. */
  static lane(width, show) {
    const size = Look.WIDTHS[width];
    if (!size) return null;
    return { size: show === 'width' ? size : Look.PLAIN, unread: width === 'puzzle' };
  }

  /** The colour of an access sign: open, ports only, could not be read. */
  static tone(width) {
    if (width === 'all' || width === 'most') return '#43a047';
    if (width === 'ports') return '#f0a020';
    return Look.FOG;
  }

  static widest(ways) {
    let best = null;
    for (const way of ways) {
      const rank = Look.RANK.indexOf(way.road.width);
      if (rank >= 0 && (best === null || rank < best)) best = rank;
    }
    return best === null ? null : Look.RANK[best];
  }
}
