'use strict';

/*
 * What every list of the site is put together from. A row is a picture, what it is, a few quiet words about it and, at the
 * right, what it is like. Rows make parts, and parts make a leaf: a portrait, a name, and what there is to tell.
 */

class Rows {
  /** A node, its class and what lies in it. What is not there — null, nothing, an empty line — takes no place. */
  static node(tag, name, ...inside) {
    const node = document.createElement(tag);
    if (name) node.className = name;
    node.append(...inside.flat().filter((one) => one !== null && one !== undefined && one !== ''));
    return node;
  }

  static words(text, name = '') {
    return Rows.node('p', name, text);
  }

  static button(text, press, name = '') {
    const button = Rows.node('button', name, text);
    button.type = 'button';
    button.addEventListener('click', press);
    return button;
  }

  /** What opens by a click on its line. `key` is what it is known by when its leaf is told anew, in whatever language that is. */
  static opens(key, name, line, ...inside) {
    const fold = Rows.node('details', name, line, ...inside);
    fold.dataset.fold = key;
    return fold;
  }

  /**
   * A row. `press` is what a click does, `href` where it leads, `more` what opens under it, by the `key`; with none of them a
   * row is only read. Without a picture no place is kept for one: the words start at the edge.
   */
  static row({ pic = null, what, about = '', how = '', tone = '', hint = '', press = null, href = '', more = null, key = '', name = '' }) {
    const told = [pic && Rows.node('span', 'pic', pic),
                  Rows.node('span', 'what', Rows.node('b', '', what), about.length ? Rows.node('small', '', about) : ''),
                  how ? Rows.node('span', `how ${tone}`.trim(), how) : ''];
    const row = Rows.node(more ? 'summary' : (href ? 'a' : (press ? 'button' : 'div')), `fact ${pic ? '' : 'bare '}${name}`.trim(), ...told);
    if (hint) row.title = hint;
    if (more) return Rows.opens(key, 'opens', row, Rows.node('div', 'inside', more));
    if (href) row.setAttribute('href', href);
    if (press) {
      row.type = 'button';
      row.addEventListener('click', press);
    }
    return row;
  }

  static heading(title, count = '') {
    return Rows.node('h3', '', title, count === '' ? '' : Rows.node('span', 'many', String(count)));
  }

  /** Part of what is told, under its own heading. */
  static part(title, ...inside) {
    return Rows.node('section', 'part', title ? Rows.heading(title) : '', ...inside);
  }

  /** A part that waits until somebody opens it. */
  static fold(key, title, count, ...inside) {
    return Rows.opens(key, 'part folded', Rows.node('summary', '', Rows.heading(title, count)), ...inside);
  }

  static list(lines) {
    return Rows.node('ul', 'plain', ...lines.map((line) => Rows.node('li', '', line)));
  }

  /** A whole leaf: a portrait, a name, the lines under it, buttons and parts. `close` is what its cross does; without it there is no cross. */
  static leaf({ face = null, title, under = [], tools = [], parts = [], close = null }) {
    const cross = close && Rows.button('×', close, 'shut');
    if (cross) cross.title = say('details.close');
    return [Rows.node('header', 'head', face, Rows.node('div', 'who', Rows.node('h2', '', title), ...under), cross),
            tools.length ? Rows.node('div', 'deeds', ...tools) : '', ...parts].filter(Boolean);
  }

  /** Somebody who tells: a portrait and what they say. */
  static speaker(face, ...words) {
    return Rows.node('div', 'speaker', face, Rows.node('p', 'speech', ...words));
  }

  /** The first rows are seen at once, the rest by a click, and how many there are is written. One more row is no reason to hide it. */
  static some(rows, most) {
    if (rows.length <= most + 1) return rows;
    const rest = Rows.node('summary', 'fact', Rows.node('span', 'pic'), Rows.node('span', 'what', say('rows.more', { count: rows.length - most })));
    return [...rows.slice(0, most), Rows.opens('rest', 'rest', rest, ...rows.slice(most))];
  }
}
