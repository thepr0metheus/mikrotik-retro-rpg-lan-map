'use strict';

/*
 * The page of Docker: what runs on the map's host. Every compose project stands on the quay as a container with a lamp, and
 * opens as a leaf: what is in it, since when, and by what name or port it is reached.
 *
 * It is the container watcher's last snapshot, the very one agents read as /containers.md: this page only shows it to people.
 */

class DockerPage extends Scene {
  constructor() {
    super();
    this.pane = new Pane();
  }

  async ask() {
    return Api.request('GET', `/api/containers?lang=${tongue.code}`);
  }

  /** Nothing here is drawn by the map. */
  async map() {
    return Scene.NOWHERE;
  }

  nodes(face) {
    return new Harbour(this).nodes(face);
  }
}

/** The quay, as one answer of the server fills it. */
class Harbour {
  static SHELVES = [{ title: 'docker.works', states: ['running'] }, { title: 'docker.rest', states: ['partly', 'stopped', 'not-started'] }];
  //: The lamps, and the painted walls, of a project that runs; one that does not is grey all over.
  static TONES = { running: 'good', partly: 'half' };

  constructor({ answer, pane }) {
    Object.assign(this, { answer, pane });
    // A container outside compose lives on the quay like any other, only it has no folder.
    this.projects = [...answer.projects, ...answer.loose.map((one) => {
      const running = one.state === 'running';
      return { project: one.name, folder: '', compose: '', containers: [one], loose: true, running: Number(running), state: running ? 'running' : 'stopped' };
    })];
  }

  nodes(face) {
    const { missing } = this.answer;
    if (missing) return [Rows.speaker(face, Harbour.plain(say(missing))), this.foot()];
    return [
      Rows.speaker(face, ...this.lead()),
      ...Harbour.SHELVES.map(({ title, states }) => {
        // The sick ones first: they are what the page is opened for.
        const some = states.flatMap((state) => this.projects.filter((one) => one.state === state)).sort((one, other) => Boolean(Harbour.ill(other)) - Boolean(Harbour.ill(one)));
        return some.length ? Rows.node('section', 'shelf-of quay', Rows.heading(say(title), some.length),
                                       Rows.node('div', 'crates', ...some.map((one, order) => this.crate(one, order)))) : '';
      }),
      this.foot(),
    ];
  }

  // --- what is told first -------------------------------------------------------------------------
  /** How many run and whether they are well; before it, that all this is out of date, when it is. */
  lead() {
    const { projects } = this;
    const ill = projects.reduce((sum, one) => sum + Harbour.ill(one), 0);
    const told = [
      this.answer.stale && Rows.node('b', 'bad', say('docker.stale')),
      say('docker.lead', { running: projects.filter((one) => one.state === 'running').length, all: projects.length }),
      ill ? Rows.node('span', 'bad', say('docker.unhealthy', { count: ill })) : say('docker.ill.none'),
      ...this.free(),
    ].filter(Boolean);
    return told.flatMap((one, order) => (order ? [' ', one] : [one]));
  }

  /** The port for something new. When the map cannot vouch for one, or names none, it says why. */
  free() {
    const { port, listening, missing, ...span } = this.answer.free_port;
    if (port && listening) return [say('docker.free'), Rows.node('b', '', `${port}.`)];
    const why = missing && Harbour.plain(say(missing, span));
    if (missing === 'free-port.none-left') return [why];
    return [port ? say('docker.free.unchecked', { port, why }) : say('free-port.unknown', { why })];
  }

  /** Words the map has for agents: a command stands there between backticks, which is their way of writing and not ours. */
  static plain(words) {
    return words.split('`').join('');
  }

  /** Whose Docker this is, and the same list in words. */
  foot() {
    const { name, docker, os } = this.answer.host || {};
    const text = Rows.node('a', '', '/containers.md');
    text.setAttribute('href', tongue.href('/containers.md'));
    const host = [name, docker && `Docker ${docker}`, os].filter(Boolean).join(' · ');
    return Rows.node('footer', 'quiet foot', host && Rows.node('span', '', host), Rows.node('span', '', say('docker.as-text'), ' ', text));
  }

  // --- a project on the quay ------------------------------------------------------------------------
  crate(project, order) {
    const many = project.containers.length;
    const crate = Rows.button('', () => this.open(project), `crate ${project.state}`);
    crate.style.setProperty('--paint', `var(--art-wall-${Harbour.TONES[project.state] ? order % Material.PAINTS.length : 'idle'})`);
    const about = this.about(project);
    const count = [many > 1 && say('docker.of', { running: project.running, all: many }), Harbour.ill(project) && say('containers.health.unhealthy')]
      .filter(Boolean).join(' · ');
    crate.append(Rows.node('span', 'tag', Rows.node('b', '', Icon.lamp(Harbour.tone(project)), Rows.node('span', '', project.project)),
      Rows.node('small', '', Rows.node('span', '', about), count && Rows.node('span', '', count))));
    crate.title = [project.project, about, count].filter(Boolean).join('\n');
    return crate;
  }

  /** The second line of its plate: how to reach one that runs, what is with one that does not. */
  about(project) {
    if (Harbour.TONES[project.state]) return [this.way(project).text, project.loose && say('docker.loose')].filter(Boolean).join(' · ');
    if (!project.containers.length) return say('containers.idle.not-started');
    const [last] = project.containers.map((one) => one.finished).filter(Boolean).sort().reverse();
    return last ? say('docker.until', { day: Scene.day(last) }) : say('containers.idle.stopped');
  }

  /** How a project is reached: by a name, by its ports, or not at all. */
  way({ containers }) {
    const name = containers.map((one) => this.served(one)).find(Boolean) || '';
    if (name) return { name, text: name };
    const ports = [...new Set(containers.flatMap((one) => one.host_ports))].sort((one, other) => one - other);
    const key = ports.length > 1 ? 'docker.ports' : 'docker.port';
    return { name, text: ports.length ? say(key, { port: ports.join(', ') }) : say('docker.inner') };
  }

  /** The name DSM opens a container by: the one on its label, or the one that leads to its port on the NAS itself. */
  served(container) {
    if (container.proxy) return container.proxy.name;
    const door = this.answer.proxied.find((one) => one.nas && container.host_ports.includes(one.port));
    return door ? door.name : '';
  }

  /** How many of its containers are unhealthy. Only one that runs can be: a stopped one just stands. */
  static ill({ containers }) {
    return containers.filter((one) => one.state === 'running' && one.health === 'unhealthy').length;
  }

  static tone(project) {
    return Harbour.ill(project) ? 'bad' : Harbour.TONES[project.state] || 'off';
  }

  // --- a project as a whole -------------------------------------------------------------------------
  open(project) {
    const { name, text } = this.way(project);
    const link = name && Rows.node('a', 'button', say('docker.open', { name }));
    if (link) link.setAttribute('href', `https://${name}/`);
    const many = project.containers.length;
    // The running ones first, the rest in the order Docker names them.
    const running = (one) => one.state === 'running';
    const containers = [...project.containers.filter(running), ...project.containers.filter((one) => !running(one))];
    this.pane.show({
      face: Portrait.stand(DockerStand), title: project.project,
      under: [Rows.node('p', 'seat single', Icon.lamp(Harbour.tone(project)),
                        many ? `${say('docker.of', { running: project.running, all: many })} · ${text}` : say('containers.idle.not-started')),
              Rows.words(project.loose ? say('docker.loose') : [project.folder, project.compose].filter(Boolean).join('/'), 'quiet')],
      tools: link ? [link] : [],
      parts: many ? [Rows.part(say('docker.containers'), ...containers.map((one) => this.container(one)))] : [],
    });
  }

  container(one) {
    const tone = one.state === 'running' ? (one.health === 'unhealthy' ? 'bad' : 'good') : 'off';
    const doors = [...one.ports, one.network === 'host' && say('containers.host-network'), this.served(one)].filter(Boolean).join(' · ');
    // An image named by its digest is known by the first letters of it.
    const about = [one.image.replace(/@?sha256:(\w{8})\w+/, ' $1'), doors].filter(Boolean).map((line) => Rows.node('span', 'path', line));
    return Rows.row({ pic: Icon.lamp(tone), what: one.service || one.name, about, how: Harbour.how(one), name: 'rule thing' });
  }

  /** Since when it runs or stands, and what is wrong with it. What has never happened has no day: the watcher leaves it empty. */
  static how({ state, health, started, finished, exit_code: code }) {
    if (state === 'running') {
      return [started ? say('docker.since', { day: Scene.day(started) }) : say('containers.state.running'),
              health && say(`containers.health.${health}`)].filter(Boolean).join('\n');
    }
    if (state !== 'exited' || !finished) return say(`containers.state.${state}`);
    return [say('docker.until', { day: Scene.day(finished) }), code && say('docker.exit-code', { code })].filter(Boolean).join('\n');
  }
}

Tongue.start().then(() => new DockerPage().start());
