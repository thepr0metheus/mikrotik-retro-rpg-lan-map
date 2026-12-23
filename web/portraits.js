'use strict';

/*
 * Portraits: a larger picture of what is told about, in an iron frame. What is drawn is what stands on the map, only nearer.
 *
 * The castle, the Guardian and the road are painted by the map's own painters: keep.js, plaza.js and roads.js, which only
 * the map's page has.
 */

class Portrait {
  static framed(node, colour) {
    const box = Object.assign(document.createElement('span'), { className: 'portrait' });
    box.style.setProperty('--tone', colour);
    box.append(node);
    return box;
  }

  /** Part of something painted for the map: its left upper corner, width and height in pixels, each `scale` as large. */
  static part(node, box, scale) {
    return Icon.view(node, box.map((side) => side * Canvas.SIZE), scale / Canvas.SIZE);
  }

  /** A whole castle, its walls and flags as the network has them on the map. */
  static castle(colour) {
    const node = Gallery.picture(Keep, { box: { x: 0, y: 0, width: 92, height: 60 }, gate: { side: 'foot', at: 46, wide: 22 }, colour });
    return Portrait.framed(Portrait.part(node, [-13, -34, 72, 72], 1), '#7fb8d8');
  }

  /** The Guardian of the router's square: it is he who tells the news. */
  static guardian() {
    const node = Gallery.picture(Plaza, Plaza.box({ x: 0, y: 0 }, Corridor.TOWN), []);
    return Portrait.framed(Portrait.part(node, [-18, -40, 36, 36], 2), '#b4ab9b');
  }

  static road(dead) {
    const node = Gallery.picture(Road, [{ x: -60, y: 36 }, { x: 160, y: 36 }], Look.WIDTHS.all, dead, []);
    return Portrait.framed(Portrait.part(node, [0, 0, 36, 36], 2), Look.GRASS);
  }

  /** DSM's gate: the padlock off its stand. */
  static gate() {
    return Portrait.framed(Icon.drawn(GateStand.LOCK, GateStand.INKS, 4), GateStand.COLOUR);
  }

  /** The picture off a stand: a page begins with the one that was clicked on the map. */
  static stand(Kind) {
    return Portrait.framed(Icon.stand(Kind, 1.75), Kind.BACK || Kind.COLOUR);
  }

  static sign(name) {
    return Portrait.framed(Icon.of(name, 5), '#e4d3a2');
  }
}
