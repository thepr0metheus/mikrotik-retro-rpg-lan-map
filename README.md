# lan-map

A map of the home network drawn as a retro RPG. Read-only — it changes nothing in the
network, ever.

The island is the whole network. A castle is an isolated subnet, and the houses in its yard are
devices. Roads are who may open a connection to whom, and every road between subnets goes through
the router in the middle: a paved square with a stone Guardian on it, whose one eye follows whoever
rides past.

## Screenshots

A made-up home network — Home, Guests, a NAS network, IoT, the VPN, and the provider's router
beyond the gateway — drawn by the map. Nothing in it is anybody's: see "Try it without a
router" below.

![The whole map: subnets as castles, devices as houses, roads through the router's square, carts for live connections, and the journal in the book beside it](docs/screenshots/map.png)

Through a device's eyes — a guest's old iPad: clouds over everything it may not reach, the NAS
in sight with the two ports it may use, and in the book its access, network by network, where it
goes right now and the doors that answered.

![Through a device's eyes: clouds in the castles where it may not go, its access in the book](docs/screenshots/device.png)

Through a whole subnet's eyes — the guests: the sign by their gate names what the road to the
NAS lets through, and the book says who is at home and where they may go.

![Through a subnet's eyes: the sign at its gate, its devices and its access in the book](docs/screenshots/subnet.png)

The same map in the dark theme.

![The dark theme](docs/screenshots/dark.png)

The pages around the map: the names the router answers itself, the services the house talks to,
the hardware, and what runs in Docker.

| DNS | Services |
|---|---|
| ![The board of names the router answers](docs/screenshots/names.png) | ![The signpost of services, and who goes to each](docs/screenshots/services.png) |
| **Hardware** | **Docker** |
| ![The machines at home as heroes of a game](docs/screenshots/hardware.png) | ![The quay with the containers](docs/screenshots/docker.png) |

## What the map shows

| On the map | In the network |
|---|---|
| Castle | a subnet: Home, Lab (VLAN 30), NAS (VLAN 20), guests (VLAN 10), UPS (VLAN 40). Its roofs, flags and banners are the subnet's colour, and its gate is where its road comes in |
| House in a castle's yard | a device online right now. The rest are counted on the sign: "Home · 9 of 28". A WireGuard peer counts as one: it has no lease and no ARP record, so the router's peer list is the only place it exists |
| Wide cobbled road | anything may pass |
| Narrow cobbled road | only certain ports |
| No road | shut |
| Grey broken road | a rule with a condition we could not read. Cobbles would say the map knows what may pass, so none are laid |
| Pier with a gate | out is open to everything except the listed networks |
| Mask at the gate | the name changes on the way: whoever is called sees the router |
| Bridge | two roads crossed: the upper one goes over, the lower one under |
| Cart | a live connection right now: the more of them, the more carts. It is painted the colour of the castle it left and carries its rider: the very picture of the device's house, or a crate for one the map does not know |
| Red flag | open with no rule: RouterOS lets through by default |
| Moss on a road | the rule has not fired in a long time |
| The Guardian on the square | the router. The carts ride round him, and his eye follows the nearest one |
| The same house in two yards | one device in several networks: it stands in each of them, and behind it lies the shadow of itself in the other one's colour. Point at it and every copy lights up |
| Tunnel | a network that comes and goes — the Back to Home VPN — while nobody is known to be in it. Once it has members it is drawn as a castle like any other, with a dashed line round it |
| Castle in a ring of loose stones | the private network beyond the gate — "beyond the gateway" — when the way out does not lead straight to the internet: not ours, so it has no lines of access of its own, no view through its eyes, and the map knocks at no doors in it. Its houses are those the router has met there, named like any other |

That is all that is on the map itself. Ports, rules and counters appear on hover, and in the
book beside the map on click.

A subnet has one road, and it runs at right angles only, as far as the router. Every
direction lives on it together: the width is taken from the freest, and the sign at the gate
shows the narrowest ("to Home: only the NAS"). The sign stands only while that subnet is looked
through — a click on its heading or walls — so that the map at rest is not covered in boards.
The full list is on hover and in the book.
When one side of the router's square gets crowded, the square grows: a busy crossroads ought to
look big. Where roads cross anyway, one goes over a bridge rather than merging.

The map can be laid out to taste: subnets, the router and the way out are dragged with a
mouse — a subnet by its name board alone, so that a click in its yard stays a click. The roads are
recalculated as you drag — they are tied to subnets, not to points on the canvas, and they follow:
two of them never run along one line. Houses stand in their subnet's yard and travel with it. What
nobody has moved finds a free place by itself: a castle keeps off its neighbours, a stand off the
castles and the roads. The layout lands in `data/layout.json` and is the same for everyone who opens the map: it
is shared, not one per viewer.

A device's house is drawn by its kind: a house by default, while "nas", "console", "ups" and
the rest are chosen in the atlas. Every picture is a character grid in `web/sprites.json`,
drawn by `web/sprites.js`. A kind that is not in the set the map does not invent: it draws a
house and says so among its notes, in the journal.

The interface around the map:

- **The bar** is one and the same on every page: the ways to the map, DNS, Services, Hardware and
  Docker, each with the picture that hangs on its stand; then when the snapshot was taken, the
  dark theme and the language. On the map there are also the search and the button that takes a
  fresh snapshot.
- **The book** beside the map has two bookmarks, and one of them lies open at a time. The
  **journal** is open while nothing is chosen. The Guardian says what has changed since the last
  snapshot, and under him stand the devices that came, left or are back, the networks and the
  rules that are new or gone; a click on a device leads to its house, and the bookmark counts them
  all. Then "worth a look": roads open with no rule, roads nobody has ever walked, rules that never
  fired. Beside a rule is a ready line that takes it away: a click on the rule shows it, a button
  copies it, and a human runs it.
  Then "good to know": addresses that are swapped on the way, what the map could not read or set
  aside, and who sees the map. The **details** are of whatever was clicked: a device, a subnet, a
  road, the router, a finding. The cross, `Esc` or a click on the grass leads back to the journal.
  What lies open is told anew with every snapshot, an old one too, and in whatever language: what
  was opened on it stays open, and a name or a note half-written stays in its field. What the
  snapshot does not have is put away, and the line over the map says so.
- **Who sees the map:** tick boxes per subnet, in the journal. Your own network cannot be
  unticked — nobody would be left to tick it back.
- **Layers** (rules, devices, findings, carts) and **how access is shown** (the width of the
  road, a barrier at the gate, or a flag) are switched in the right-click menu on the grass:
  the bar is no place for them, and they are on by default anyway. A layer that is switched off
  is not on a saved picture either.
- **A house:** a click tells all the map knows of a device. Its addresses, each with a lamp that
  is green while it is online, and under it when it was last seen there and how the router knows
  it — a lease, ARP, a VPN peer, its own netmap; where it may go; where it goes right now; the
  doors that opened when the map knocked; its hardware; and under a fold its name, its picture, and
  the buttons to pin it, hide it or copy its MAC. A knock is a deed in the network: it is made
  once for an address, and again only by a button or, when it failed, by a click on the house. By an
  old snapshot nobody is knocked at: the address may have been another's then.
- **Through its eyes:** the same click lays clouds over everything the device cannot reach. Where
  it may go is told in the book, one row for each place — the internet first, then the networks
  by their numbers: its pennant, its name and one word, "open", "shut" or "home" for its own.
  What goes the other way is counted — "shut, except 2" — and opens by a click: an address, or an
  address and a port, one to a line, ports in the order of their numbers, a short range such as
  25565-25567 written out port by port. What a word means shows under the pointer, together with
  the router's own name for the rule that shuts the way — «between networks, everything else —
  no». In a subnet's view, what one device of the subnet has on its own stands under its name,
  «for iPad 8». The router has no row of its own: its address in the onlooker's network is one of
  that network's, so it stands among that network's exceptions when it is not as open as the
  rest. A line carries what a human wrote down about it — what sits there and why it is open,
  «192.168.20.10 tcp 443 — the password vault»; a note written for a whole range says what each
  of its ports is until one has a note of its own. From a network that may move things, the ✎
  after the line writes it in place, and Escape leaves it as it was. The router's lines are noted
  once for every network, whichever of its addresses they show.
  A click on a subnet's heading or walls
  does the same for the whole subnet: in the clouds is what none of its devices may reach.
- **The clouds** of a shut network lie in the castle's yard, behind its front wall and its gate, and
  a golden padlock hangs under its name: who lives there is hidden, the castle is not. Where only
  some machines are reached, by rules of their own, the clouds lie over the houses of the rest, and
  each machine in sight has a board of its ports, one to a line, each with what its note says it is
  («tcp 5223 — SimpleX…»). A network reached whole but on some ports only has a mist at its walls
  and the ports on a board. A rule meant for a few devices of the subnet is not the subnet's reach:
  that network has the mist too, and its board says "only for" those devices. The clouds part while
  the pointer is on their castle; on a house, they part over every network that machine stands in.
  A click goes through them: it turns the eyes to that network or that house. A house that is
  pinned, or found by the search, stands over them. What may be reached is worked out in
  `web/sight.js`, how it looks is in `web/clouds.js`, and the tests check both without a browser.
  The clouds go with the choice; "Show everything" in the menu on the grass takes them away and
  leaves the details open.
- **Name and kind** of a device are chosen in the book, under "Name, picture and more", and land
  in the atlas next to the snapshot.
- **Refresh:** the router's snapshot and the NAS's containers, taken anew at once — the very
  call any reader can make, `POST /api/refresh` (see "For readers who are not people").
  Nothing takes them on a schedule: the page asks by itself when it opens on a snapshot older
  than ten minutes, and agents ask before they read.
- **Right click** — do something to this thing without taking your eyes off the map:
  a subnet — name, colour, fold the yard, sorting, columns;
  a road — the rules, "what shuts it", a line for the router;
  the router — take a fresh snapshot, who reaches the router, who sees the map; the grass —
  show everything, layers, how access is shown, "lay out again", save as a picture.
- **A cart stands still while the mouse is on it**, and for ten seconds after it leaves.
  Otherwise its caption cannot be read: the cart rolls out from under the cursor mid-sentence.
  The caption names what the cart carries, too: the doors its rider knocks at on the far end
  of that road — `192.168.88.1:53 udp — dns` and the like.
- **Where a walk goes is named, not numbered.** The router keeps a cache of every name he
  resolved for the network, so the map reads the far end back out of it and says who is there:
  `YouTube (213.157.200.141):443 — https`. Nothing is looked up — what he never resolved, and
  what a device resolved for itself behind encrypted dns, stays a number. An address with no
  name is read by the block it sits in, and that is a guess by range, so it says as much:
  `somewhere in Google (142.251.151.6)`.
- **Seven stands** lead from the island to what is not drawn on it. They are one of a kind — two posts, a
  tiled roof, a name — and told apart by the picture under the name. Each stands beside what it belongs
  to, goes where that goes, and can be dragged aside.
- **Who the network talks to, signed by itself** — `/houses.html`, the stand "Services" by the pier.
  Nothing on it is typed. Every far end of the live connections is an arrow on one post, by the
  house its name belongs to, or by the name itself grouped under its domain: the longer, the more
  connections it carries, and beside it stands who of the house goes there and, when there are
  several, how many addresses it answers from. A name from memory or a guess by range says so. The addresses the router has never named, now or in the last two
  weeks, are told by those who go there: a device that asks for names by itself, past him, is the
  one to look into. The moment he names one, it moves up to the arrows on its own. When there is
  nothing to look at — no snapshot, no connection table — the page says why rather than show an
  empty post as if nobody were out there.
  The stand's own three arrows name the busiest far ends, reckoned the same way; with no
  connections in the snapshot they stay blank rather than guess.
- **The names the router answers himself** — `/names.html`, the stand "DNS" off the lower right corner of
  his square, with an unrolled scroll on it.
  Every network's DHCP hands out the router as its DNS server, so his static records are the
  whole list of names that mean something at home; the NAS answers no names at all. The page
  pins them to boards, one for each address they answer with, and says who on the
  map holds that address: the router, a device, or nobody — a name leading to nobody hangs apart,
  above the rest, since its device is off or gone. A name DSM serves an app by is a link to it.
  What most names of a board share, their lifetime and their note, is said once under it, and only
  the odd one says its own, or that it has none. Below them, which DNS server each network's DHCP hands out: where it
  is not the router, those names do not work there. As JSON: `/api/names`.
- **What runs on the map's host** — `/docker.html` for people, `/containers.md` (`?lang=ru` too)
  and `/api/containers` for agents. On the page every compose project is a container on the quay
  with a lamp on it and the name or the port it is reached by; those with something unhealthy
  stand first, what does not run stands apart, and a click opens what is in it, since when and by
  what doors. Agents ask "is it there already?" before they put an application on the
  NAS, and not every agent may ssh there. The answer is every compose project beside the map's
  folder: its containers with image and tag, state, health and published ports, and apart from
  them what is present but not running. The snapshot's time is at the top: the watcher takes
  one at its start and each time it is asked, never on a schedule.
  It comes from the container watcher, the service `containers` of the map's own compose
  project: the same image and no network. Being part of the project, it runs on whatever host
  the map runs on. The map itself never touches Docker. Only names, images, states, ports and
  one label are copied: no environment, no command lines, no mounts.
  On the home NAS the watcher holds no Docker socket: it asks docker-window, the owner's
  read-only window into Docker that nas-deploy installs (`/volume1/@nas-deploy/window`). The
  window answers the same four GETs with the same fields only, and lists the names of the
  folders beside the map's (`--apps-window`), so none of the neighbours is mounted either.
  Another host may still mount Docker's socket and the folders, as `compose.example.yaml` does.
  That label is the home's own, `arpa.home.lan.name`: the name DSM's reverse proxy serves an
  app by (`map.lan.example` for the map, whose folder is `lan-map`). Docker knows no ports of
  a container in the host's network, so the list takes them from DSM's proxy, which the
  watcher reads anyway for the stand "DSM": a table «port → name → where it leads», and the
  port beside the container itself — by its label, or, with no label, by a proxy name that
  starts with its project's name, since an app has one name for everything. A label naming no
  door of the proxy finds none, rather than a guess. The label works in Docker's own network
  too: Forgejo publishes its ports, and its label adds the proxy's name beside them. A name
  alone does not there: a project in Docker's network is often many containers.
  The list also names the port a new app takes next: the first of 18150, 18160, … up to 18990
  that is not behind the proxy, not published by Docker, and not listened on by the host right
  now. For the last, the map reads the kernel's own TCP tables, /proc/net/tcp and tcp6: it
  lives in the host's network, so they are the host's. Only the numbers of listening ports are
  read, and they are shown nowhere — they only decide the answer. Without the tables the port
  is named but not called free; without a reading of the proxy no port is named at all, since
  a port behind the proxy is taken even while its app is stopped.
  On the island the way in is the stand "Docker" with shipping containers on it, by the
  lower left corner of the castle of the house the map lives in — the map finds it by its own address
  on the way to the router. Its name counts the running containers, and a red flag goes up when one
  is unhealthy or the snapshot is stale or missing.
- **Cards of characteristics** — `/specs.html`, the stand "Hardware" off the upper right corner of the
  router's square, an anvil and a hammer on it: what each machine at home is made of. The machines
  stand as the heroes of a game do: a portrait, a name, and three lines of strength — the
  processor, the memory, the disks; those nobody has written a card for wait below. A click opens
  the whole card: model,
  motherboard, system and version, architecture, processor and its highest clock, physical and
  logical cores, RAM with its size, type, speed and number of modules, graphics, disks, network
  adapters with their speed, role and notes, then who wrote it and when. The open card is in the
  address of the page, so it can be sent as a link. For comparing there is one table of them all:
  a row for each device of the map, a column for each line of a card. The card is written in the
  same window; the name is the map's own name, so changing it there renames the
  device on the map. A device's details on the map tell the main of its card and lead to the
  whole. The router knows none of this and the map never guesses it: every line was
  typed by the owner or an agent, and it is kept when each was last written and by whom. A card
  says at its foot the day most of its lines share and the last change of all; a line says its own
  day when it is another — the whole stamp under the pointer — so an old fact is seen as old. Save
  sends only the lines that changed, so one fix does not make the rest look freshly checked. The
  fields — keys, kinds, limits — are named once, in `crates/rules/src/specs.rs`, and the page builds its
  form and its table from them.
- **The network as text, and where an agent starts** — two stands by the pier: an open book, "As
  text", opens `/network.md`, and a robot, "For agents", opens `/llms.txt`. Both open in the page's
  language and in a tab of their own, the same texts agents read (see "For readers who are not
  people").
- **The NAS's own gate** — the stand "DSM" with a padlock on it, beside the castle of the house
  the map lives in. A road is the router's answer, but every `APP.lan.example` is served by
  DSM's reverse proxy on the NAS, and DSM asks again. An access profile on a name lets in only
  the networks it lists: the router lets a network reach the NAS, and DSM still answers it 403
  for that name. And a name the proxy leads on to another machine is a way past the router:
  whoever reaches the NAS reaches that machine too, so long as the NAS itself may — even from a
  network the router keeps away from it. The stand says it at a glance: a lock for a name that
  turns some away, an arrow for a name that leads past a road the router keeps shut, and how
  many names let in whoever the router lets in. A red flag goes up for a way past the router,
  for a reading that is missing, stale or unclear, and for DSM's firewall when it is on or
  unread. The hint tells it in sentences, a click lists every name in the book, and the
  details of a castle or a road say what DSM changes for that network.
  The facts come from the container watcher, which reads DSM's own files through read-only
  mounts — `/usr/local/etc/nginx` and `/usr/syno/etc/firewall.d` — in the same round,
  into the same `data/containers.json`. Only names, ports, targets and allow/deny lines are
  copied. Who is turned away and who gets past the router is worked out on the map's side
  (`crates/rules/src/gate.rs`) against the router's own roads, from the map's own address. With no
  reading the stand says "?" rather than draw the gate open. `/network.md` has a section on it,
  «The NAS's own gate», and `/llms.txt` sends agents there.
- **A cart bound for the router stops at his square.** Whoever calls the router is talking to him,
  not through him — asking the DNS, or the map's own collector reading the tables — so there is
  no road onwards to draw. Such a cart arrives at the square, stands pale for three seconds
  while the goods change hands, fades out, and another sets off from its subnet.
- **Find:** a name, an address or a MAC — the houses found are framed in gold and listed in the
  book.
- **Keys:** `Esc` drops the choice, `R` refreshes, `F` finds, `1`/`2`/`3` switch how access is shown.
- **Snapshot:** you can look at how things were before — the hour in the bar is a list of the last
  twelve.
- **Dark theme and the language** are chosen in the bar; the viewer's browser
  remembers both.
- **Zoom:** the `+` `−` buttons in the corner of the map, or the `+`, `−`, `0` keys. The wheel deliberately
  does not zoom: scrolling is scrolling. The map always opens on the whole of itself.
- **Pan:** grab an empty spot and pull; with the middle button, even by a subnet.
- **Map size:** the corner at the bottom right pulls with the mouse. The map grows,
  subnets get more room, and they stay exactly where they stood. The size is shared, like the
  layout.

## Language

The map is written in English and says everything in the reader's language. English is the
default and the one every other language falls back to, key by key: a half-translated
dictionary shows English in the gaps rather than showing nothing.

- A dictionary is one file, `web/lang/<code>.json`, and the server and the page read the very
  same file. Two copies would drift apart, and then the picture and the text would disagree.
- **Adding a language is adding a file.** Copy `web/lang/en.json`, translate the values, and
  the picker in the bar grows an entry by itself: it is filled from `/api/langs`, which simply
  lists that directory. Nothing in the code learns the new language's name.
- The page opens in English until somebody picks a language. The browser's own list is
  deliberately not listened to: a page that guesses would open differently for every viewer
  while nobody had asked it to.
- The choice is remembered by the browser (`localStorage`) and survives reopening the page. It
  is a habit of whoever is looking, not a fact about the network, so it has no business on the
  server next to the snapshot.
- Everything with words in it takes `?lang=`: `/api/map?lang=ru`, `/network.md?lang=ru`,
  `/llms.txt?lang=ru`. Fetched directly, without `?lang=`, the answer follows the request's
  own `Accept-Language`, and failing that it is English — an agent that says which language it
  reads should be answered in it.
- Inside the map nothing is ever said in words. A road is `shut`, a finding is `mossy`, a
  device is a `printer`; the language is chosen at the very edge, in `crates/rules/src/tongue.rs` and
  `web/lang.js`. That is why one snapshot can be told in two languages without counting
  anything twice.
- `tests/test_tongue.py` guards it: every key the code can ask for must exist in English,
  every language must hold the same keys, and the holes in a phrase (`{count}`, `{name}`) must
  match between languages.

## For readers who are not people

The same facts are given as text, because an agent cannot click a map and retelling a drawing
means making things up:

- `/llms.txt` — the signpost: what lies where, in one screen.
- `/network.md` — networks, devices and permissions as tables, built afresh on every request.
- `/api/map` — the same snapshot as JSON, with every detail of the rules.
- `/api/history` — the snapshots on the shelf; any of them opens as `/network.md?at=<name>`.
- `POST /api/refresh` — fresh data before reading. It takes the router's snapshot and the NAS's
  containers (with DSM's gate) anew and answers only once both are written, so a reader does
  not poll or guess when to read again. The map walks to the router itself; the container
  watcher, which has no network, it asks with a note in the shared data folder
  (`data/containers.ask`), which the watcher looks for every two seconds between rounds, and
  it waits for a snapshot taken after the note. Anyone who may see the map may call it, from a
  script too: `curl -X POST https://map.lan.example/api/refresh`. Two guards keep the
  router from a crowd: one walk at a time — whoever asks during a walk waits for it — and a
  snapshot younger than thirty seconds is not taken again. The answer says, for each
  snapshot, when it was taken and whether it was taken now; 503 when one could not be, with
  the reason. The watcher is waited for at most thirty seconds, since DSM's proxy gives up
  after sixty.
- `/specs.md` and `/api/specs` — the cards of characteristics: what the owner's machines are
  made of, for an agent who needs facts about the computers at home instead of asking. `PUT
  /api/specs` writes one, as JSON with an `Origin` header like any write: the lines sent are
  set, empty ones wiped, the rest kept. Every line sent is dated anew and signed with `by`, its
  value changed or not: an agent that checked a line and found it right sends it again, and the
  next one reads in `stamps` how old each fact is. From a network that may move things, any device's card
  and its name; from any other network the map is shown to, only the card of the device the
  request comes from — an agent writes down the machine it runs on — and never the name.
- `PUT /api/port` — what sits on a line of access and why it is open: `{key, note}`, the key as
  the map keeps it — the place, then the protocol and ports when there are any: `router udp
  53`, `192.168.20.10 tcp 443`, `192.168.20.x`. An empty note takes it away; at most 200
  characters. Only from a network that may move things, with an `Origin` header like any write.
  The notes come back in `/api/map` as `ports`.
- `/openapi.json` — every route the map answers, as OpenAPI 3.1, open like `/healthz`. It is
  read off the server's own route table (`crates/server/src/routes/`): each row says what its
  route does, which questions it reads, whom it turns away and what it answers with
  (`crates/server/src/api_spec.rs`). The tests fail when a route has no words or the
  description and the table disagree.
- `/api/packages` — what this copy is made of, for a check of known vulnerabilities: the
  crates the binary was built from (`Cargo.lock`) and Alpine's packages, each as `{ecosystem,
  name, version}` the way osv.dev names it, Alpine's by their source package (`openssl`, not
  `libcrypto3`), with the commit as `version`. Open like `/healthz`. `os.listed` false means
  the system's packages could not be read and were not checked
  (`crates/server/src/packages.rs`).

## How roads are worked out

A road answers "who may CALL": established and related connections do not change its width,
they are the answer inside a conversation already begun.

- Rules are read in order, the way the router reads them: the first match decides.
- The space of addresses and ports is cut along the rules' own bounds. That is why "open to
  the whole network" and "open to 192.168.40.107-192.168.40.108" are different roads, not one.
- An empty address list opens nothing: in the router such a rule never fires.
- `!LAN` and `!192.168.88.0/24` are read as "everything but", exactly as in the router.
- An unknown condition makes a road "unread". Not "open" and not "shut": a guess on a map
  would look like a fact.
- What the map does not count at all — `raw`, `mangle`, IPsec rules — it lists out loud among its
  notes, in the journal.

## How it is put together

1. **Access to the router.** A separate `lan-map` user, read-only, REST API over HTTPS. It may
   log in from the NAS only.
2. **The collector.** Takes a snapshot: addresses and VLANs, DHCP, ARP, Wi-Fi clients, the
   firewall rules with their counters, NAT.
3. **The model and the rule reader.** Builds subnets, devices, and the roads of "who may go
   where and on which ports". An unknown condition gives "unread", not "open".
4. **The atlas.** A file of names: what the subnets are called, machines with no name in DHCP,
   which kind to draw. Facts come from the router, names and looks from the atlas. The layout
   is a third thing: it is changed with a mouse on the map and lands in `data/layout.json`.
5. **The pages.** Draw the map from the model: pictures painted pixel by pixel in code, SVG, JS
   with no build step.

The server is one Rust binary, `lan-map`, built in layers — the rules, the files, what is asked
beyond the process, the routes — with few crates (`docs/rust-rewrite.md`); the same binary is the
container watcher. The page is JavaScript with no build step.

## Who sees the map

Home and the NAS network. Who else is decided by tick boxes in the map's own settings, and
they can only be changed from Home. These are settings of the map, not of the network: the map
never changes the router.

## Setting up the router from scratch

Everything below is run by the owner in the router's terminal. It is all the map needs, and
nothing more: **no write permission anywhere**.

### 1. A group that can only read

```
/user group add name=lan-map-read policy=read,api,rest-api comment="lan-map: read only"
```

The built-in `read` group will not do: it carries `reboot`, `password` and `sensitive`. This
one carries none of them, so the map cannot restart the router, cannot change a password, and
cannot see the router's own secrets — the PSKs and passwords stay invisible to it. `api` and
`rest-api` are both needed: without them the REST endpoint answers `not allowed`.

Check what it came out as:

```
/user group print detail where name="lan-map-read"
```

The `!`-marked policies in that output are the ones the group does **not** have. `!write`,
`!policy` and `!sensitive` are the three worth looking for.

### 2. A user tied to one address

```
/user add name=lan-map group=lan-map-read address=192.168.20.10/32 comment="lan-map: the NAS" inactivity-timeout=10m
```

`address=` is the real lock: even with the password, this account cannot log in from anywhere
else. Put the NAS's address here — and, while you are still setting things up, the machine you
debug from, comma-separated:

```
/user set [find name=lan-map] address=192.168.20.10/32,192.168.88.102/32
```

### 3. The password, typed into the terminal and nowhere else

```
/user edit [find name=lan-map] password
```

The terminal opens its own editor and waits for you to type the new password there. `Ctrl-O`
saves it, `Ctrl-C` cancels. Typed this way the password never appears in a command line, so it
does not end up in the router's history, in a scrollback buffer, or in any log.

(`/password` does the same thing for the account you are logged in as: it asks for the old
password, then the new one twice.)

### 4. A certificate of its own

The map trusts exactly one certificate — the router's — so a self-signed one is right here,
and a public CA would be beside the point.

```
/certificate add name=lan-map-https common-name=192.168.88.1 subject-alt-name=IP:192.168.88.1 days-valid=3650 key-usage=digital-signature,key-encipherment,tls-server
/certificate sign lan-map-https
```

Signing takes a few seconds and prints its progress. Then hand the public half to the map:

```
/certificate export-certificate lan-map-https
```

The file appears in the router's `/file` list; copy it out and put it in
`config/router-cert.pem`:

```bash
scp -O mikrotik:cert_export_lan-map-https.crt config/router-cert.pem
```

Only the public half leaves the router. The private key never does, and `export-certificate`
without `export-passphrase` cannot take it.

### 5. The REST endpoint, open to the same two addresses

```
/ip service set www-ssl certificate=lan-map-https available-from=192.168.20.10/32,192.168.88.102/32 disabled=no
```

`available-from` is a second lock, independent of the user's: the port simply does not answer
anyone else. While you are here, shut what nobody needs:

```
/ip service set telnet disabled=yes
/ip service set ftp disabled=yes
/ip service set www disabled=yes
```

### 6. A name for the map

```
/ip dns static add name=map.lan.example address=192.168.20.10 ttl=5m comment="lan-map"
```

### 7. Check it from the machine that will be reading

```bash
curl --cacert config/router-cert.pem -u lan-map:PASSWORD https://192.168.88.1/rest/ip/address
```

A list of addresses means everything is in place. `401` means the password; `not allowed`
means the group is missing `read`, `api` or `rest-api`; no answer at all means `available-from`
or the user's `address=`.

Two more things that are not on the router:

- The password lives outside this repository: `~/.config/lan-map/router.env`, one line
  `LAN_MAP_ROUTER_PASSWORD=…`, mode 600. On the NAS the same file is `data/router.env`.
- Cyrillic does not survive `ssh router '…'` — the shell mangles it on the way. Anything with
  Russian in it (a lease comment, for instance) goes as a file: `scp -O names.rsc router:` and
  then `/import file-name=names.rsc`.

## Deploying

The map runs in Docker, behind a reverse proxy on the same host that gives it a name and a
certificate. `compose.example.yaml` is a starting point: the map in the host's network,
listening on the loopback only — so the proxy is the one neighbour whose `X-Forwarded-For` it
believes — and its container watcher with no network at all.

- The proxy needs a certificate for the map's name. Without one, a Synology NAS serves its
  own for that name, and the browser complains.
- `--no-cache` is not optional here. In one evening a cached build lied four times out of six:
  the container came up on the previous image, health was green, the page served the old
  files, and none of it showed until someone looked inside. Build with
  `--pull --no-cache` for that reason, and for fresh packages.
- The router's password goes in `data/router.env`, one line
  `LAN_MAP_ROUTER_PASSWORD=…`, mode 600. Without it the map works on the last snapshot, and
  Refresh says plainly that there is nothing to take one with.

## What lives in data/

| File | Who writes it | What it is |
|---|---|---|
| `snapshot.json` | the collector | the latest snapshot of the router |
| `before-snapshot.json` | the collector | the previous one: "what changed" is worked out against it |
| `history/` | the collector | the last 12 snapshots, for looking at how the network was |
| `names.json` | the map, with every snapshot | which name the router gave which address, and when that was last seen; forgotten after two weeks |
| `layout.json` | the map, when a thing is dragged | where things stand, the same for everyone |
| `atlas.json` | the map, when a name, a kind or a note is chosen | what a device is called and which picture to draw; what sits on a port and why it is open |
| `settings.json` | the map, when the tick boxes change | who sees the map |
| `router.env` | the owner | the router's password; never goes into git |
| `specs.json` | the map, when the owner or an agent writes a card | what each machine is made of: device key → lines, each with when and by whom it was last written |
| `containers.json` | the container watcher, at its start and when asked | what runs on the map's host: containers, compose projects, the folders beside the map's; nothing secret |

The router keeps a name he resolved for minutes, and a snapshot sees only the names alive at
its moment. So with every snapshot the map writes the names down in `names.json`: an address,
the name, when it was last seen — no device, nobody's history. When the cache has since let a
name go, the map still signs the address with it, marked "from memory": a guess, since
addresses are re-let.

Nothing walks to the router on a schedule. Every walk is a login the router writes into its
log, three lines each, and on 5 October 2026 the map's rounds were 426 of the log's 1106
lines, read by nobody. So the map asks the router only on `POST /api/refresh`: the button, the
page opened on a snapshot older than ten minutes, an agent before it reads. The rounds are
still there, off: `LAN_MAP_REFRESH_MINUTES` takes a snapshot every so many minutes, and
`LAN_MAP_NAMES_MINUTES` reads the DNS cache alone in between. That look caught names a
snapshot misses — 982 of the 4648 learned in 5.8 hours, beside twelve snapshots — and the owner
chose the quiet log over them.

No snapshot keeps secrets. Private and preshared keys, passwords and passphrases are dropped
the moment a snapshot is made — the WireGuard peers table carries every VPN client's private
key, and on disk that is a key to the house. Snapshots written before this are cleaned on
every start of the map, and so is any copy put back from a backup.

## Development

The checks, all of them clean before a commit: the Rust tests, the code's own guard, and the HTTP
tests, which run against the binary built with its test doubles (`tests/binary.py`). The pages are
opened, clicked and read in node, with no browser (`tests/visitor.py`); without node those tests are
skipped.

```bash
cargo fmt && cargo clippy --workspace --all-targets && cargo test --workspace
python3 tools/check_rust_contract.py
cargo build -p lan-map --features test-doubles && python3 -m unittest discover -s tests -t .
```

Take a fresh snapshot of the router — the password lives outside the repository:

```bash
cargo build --release -p lan-map
LAN_MAP_ROUTER_PASSWORD_FILE=~/.config/lan-map/router.env target/release/lan-map snapshot
```

The snapshot lands in `data/snapshot.json` and never goes into git. The sample for the tests is
made from it, anonymised; the map reads it, `lan-map scrubbed`, so no secret gets that far:

```bash
python3 tools/make_fixture.py
```

In `fixtures/snapshot.json` the MAC addresses, device names and captions are invented. Network
addresses, rules and counters are real: the tests rest on them. People's names are taken out of
the rules' comments by the list in `data/people.txt`, one name a line, which stays out of git.

After changing the dictionaries, run the suite: `tests/test_tongue.py` will say which key is
missing and from which language.

### Try it without a router

`demo/` is a made-up network: a router's snapshot, the names and kinds of its devices, the
cards of a few machines, the NAS's containers and DSM's reverse proxy. `tools/make_demo.py`
writes it. The map writes into its data folder as it runs, so give it a copy:

```bash
cp -r demo /tmp/lan-map-demo
LAN_MAP_DATA_DIR=/tmp/lan-map-demo LAN_MAP_SHOW_NETWORKS=127.0.0.0/8 LAN_MAP_ROUTER_HOST=127.0.0.1 target/release/lan-map
```

The screenshots above are taken from it by `node tools/screenshots.mjs`: the map on a copy of
`demo/`, a headless Chrome, and the DevTools protocol over Node's own WebSocket — nothing to
install. A click on a device knocks at its doors, and a made-up address may be somebody's real
one, so the map there is the tests' build, which knocks at nobody. `CHROME=` points at another
Chrome, `LAN_MAP_BIN=` at another build of the map.
