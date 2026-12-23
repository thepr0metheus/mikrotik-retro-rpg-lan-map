'use strict';

/*
 * The bar, one and the same on every page: where one may go at the left, what one works with at the right. Each way has the
 * picture that hangs on its stand, so a page and the stand that leads to it are known by one sign.
 */

class Bar {
  static WAYS = [
    { page: 'main', href: '/', Kind: MapPicture },
    { page: 'names', href: '/names.html', Kind: NamesStand },
    { page: 'houses', href: '/houses.html', Kind: ArrowsPicture },
    { page: 'specs', href: '/specs.html', Kind: AnvilPicture },
    { page: 'docker', href: '/docker.html', Kind: DockerStand },
  ];

  /** The way this very page is. Which one, the page says itself: <html data-page>. */
  static here() {
    return Bar.WAYS.find((way) => way.page === document.documentElement.dataset.page);
  }

  /** Hangs the ways and the pictures of the buttons. */
  static dress() {
    const here = Bar.here();
    document.getElementById('tabs').replaceChildren(...Bar.WAYS.map((way) => Bar.tab(way, way === here)));
    for (const node of document.querySelectorAll('[data-icon]')) node.replaceChildren(Icon.of(node.dataset.icon));
  }

  /** A way carries the key of its name, so another language is put on it as on the rest of the furniture: see Tongue.dress(). */
  static tab({ page, href, Kind }, here) {
    const key = `nav.${page}`;
    const name = Rows.node('span', '', say(key));
    name.dataset.say = key;
    const tab = Rows.node('a', 'tab', Icon.stand(Kind), name);
    tab.setAttribute('href', href);
    // On a narrow screen only the picture is left of it: the name is then under the pointer.
    tab.setAttribute('title', say(key));
    tab.dataset.sayTitle = key;
    if (here) tab.setAttribute('aria-current', 'page');
    return tab;
  }
}
