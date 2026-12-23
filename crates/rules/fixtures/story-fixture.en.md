# Home network: networks, devices, access

Taken from the router: **2026-09-20T05:35:49+00:00**. This file is built afresh from the latest snapshot on every request.

The map only ever reads the router and never changes anything in it. Everything below is a fact from the snapshot; where the facts ran out, it says so rather than guessing.

## Networks

The networks are named after the interfaces on the router: look them up by these names there.

| Name | Addresses | VLAN | Router in it | Online now | Lives |
|---|---|---|---|---|---|
| bridge_main | 192.168.88.0/24 | no VLAN | 192.168.88.1 | 6 of 26 | permanent |
| vlan20_lab | 192.168.20.0/24 | 20 | 192.168.20.1 | 4 of 14 | permanent |
| vlan30_iot | 192.168.30.0/24 | 30 | 192.168.30.1 | 1 of 1 | permanent |
| vlan40_homenet | 192.168.40.0/24 | 40 | 192.168.40.1 | 4 of 10 | permanent |
| back-to-home-vpn | 192.168.216.0/24 | no VLAN | 192.168.216.1 | 0 of 0 | appears with the VPN |

## Who may go where

Read a row like this: from the first network into the second, what the third column says is allowed. **Whatever is not in this table is forbidden:** between networks the default is deny.

| From | To | What is allowed | For whom | Opened by |
|---|---|---|---|---|
| bridge_main | vlan20_lab | everything | any device | rule 60 «allow home to gpu-box Llama proxy 8100-8199» |
| bridge_main | vlan30_iot | everything | any device | no rule |
| bridge_main | vlan40_homenet | everything | any device | no rule |
| bridge_main | back-to-home-vpn | everything | any device | no rule |
| bridge_main | beyond the gateway | everything | any device | no rule |
| bridge_main | the internet | everything | any device | no rule |
| bridge_main | the router itself | everything | only 192.168.88.1 | rule 7 «defconf: accept ICMP»; rule 1 «back-to-home-vpn» |
| vlan20_lab | bridge_main | ports: icmp; tcp 2222; tcp 3000; tcp 443; tcp 445; tcp 8065 | only подпись-08 | rule 48 «allow bob to ping NAS»; rule 52 «allow worker to ping NAS»; rule 63 «allow Lab subnet to Forgejo SSH on NAS»; rule 46 «allow Mac mini to Forgejo SSH on NAS»; rule 59 «allow gpu-box to Forgejo SSH on NAS»; rule 56 «allow worker to Forgejo SSH on NAS»; rule 57 «allow workstation to Forgejo web on NAS»; rule 58 «allow gpu-box to Forgejo web on NAS»; rule 49 «allow bob to Forgejo web on NAS»; rule 55 «allow worker to Forgejo web on NAS»; rule 64 «allow Lab subnet to NAS HTTPS reverse proxy (*.lan.example)»; rule 61 «allow Lab subnet to NAS SMB»; rule 50 «allow workstation to NAS SMB»; rule 47 «allow bob to NAS SMB»; rule 53 «allow worker to NAS SMB»; rule 62 «allow Lab subnet to Mattermost on NAS»; rule 54 «allow workstation to Mattermost on NAS»; rule 51 «allow worker to Mattermost on NAS» |
| vlan20_lab | vlan40_homenet | everything | any device | no rule |
| vlan20_lab | back-to-home-vpn | everything | any device | no rule |
| vlan20_lab | beyond the gateway | everything | any device | no rule |
| vlan20_lab | the internet | everything | any device | no rule |
| vlan20_lab | the router itself | ports: icmp; tcp 53; udp 123; udp 37639; udp 53; udp 67-68 | only 192.168.20.1 | rule 7 «defconf: accept ICMP»; rule 11 «phase2-home88: allow Lab DNS to router TCP»; rule 19 «ntp: allow Lab NTP to router»; rule 1 «back-to-home-vpn»; rule 10 «phase2-home88: allow Lab DNS to router UDP»; rule 14 «phase2-home88: allow Lab DHCP to router» |
| vlan30_iot | bridge_main | ports: tcp 445; tcp 8065 | only подпись-08 | rule 66 «allow Agent subnet to NAS SMB»; rule 67 «allow Agent subnet to Mattermost on NAS» |
| vlan30_iot | vlan40_homenet | everything | any device | no rule |
| vlan30_iot | back-to-home-vpn | everything | any device | no rule |
| vlan30_iot | beyond the gateway | everything | any device | no rule |
| vlan30_iot | the internet | everything | any device | no rule |
| vlan30_iot | the router itself | ports: icmp; tcp 53; udp 123; udp 37639; udp 53; udp 67-68 | only 192.168.30.1 | rule 7 «defconf: accept ICMP»; rule 13 «phase2-home88: allow IoT DNS to router TCP»; rule 20 «ntp: allow IoT NTP to router»; rule 1 «back-to-home-vpn»; rule 12 «phase2-home88: allow IoT DNS to router UDP»; rule 9 «phase2-home88: allow IoT DHCP to router» |
| vlan40_homenet | bridge_main | ports: tcp 443; tcp 50001-50002; tcp 8000 | only подпись-08 | rule 42 «allow HomeNet to NAS HTTPS reverse proxy (*.lan.example)»; rule 32 «codex-vlan40: allow HomeNet to NAS DLNA»; rule 41 «chess: allow HomeNet to chess on NAS» |
| vlan40_homenet | vlan20_lab | ports: tcp 25565; tcp 25566; tcp 25567; udp 19132; udp 19133; udp 19134 | only подпись-08 | rule 33 «minecraft: allow mobile clients to NAS Java»; rule 31 «minecraft: allow имя-01 and имя-02 to NAS Java»; rule 36 «minecraft 26.2: allow mobile clients to NAS Java»; rule 35 «minecraft 26.2: allow имя-01 and имя-02 to NAS Java»; rule 39 «minecraft 26.2 clone: allow mobile clients to NAS Java»; rule 38 «minecraft 26.2 clone: allow имя-01 and имя-02 to NAS Java»; rule 34 «minecraft: allow mobile clients to NAS Bedrock Geyser»; rule 37 «minecraft 26.2: allow mobile clients to NAS Bedrock Geyser»; rule 40 «minecraft 26.2 clone: allow mobile clients to NAS Bedrock Geyser» |
| vlan40_homenet | the internet | everything but: any, except 10.0.0.0/8, 172.16.0.0/12, 192.168.1.0-192.168.19.255, 192.168.21.0-192.168.29.255, 192.168.31.0-192.168.39.255, 192.168.41.0-192.168.87.255, 192.168.89.0-192.168.215.255, 192.168.217.0-192.168.255.255 | any device | rule 44 «codex-vlan40: allow HomeNet to WAN» |
| vlan40_homenet | the router itself | ports: icmp; tcp 53; udp 123; udp 37639; udp 53; udp 5353; udp 67-68 | only 192.168.40.1 | rule 7 «defconf: accept ICMP»; rule 17 «codex-vlan40: allow HomeNet DNS TCP to router»; rule 21 «ntp: allow HomeNet NTP to router»; rule 1 «back-to-home-vpn»; rule 16 «codex-vlan40: allow HomeNet DNS UDP to router»; rule 3 «printer mdns: allow announcements from printer»; rule 15 «codex-vlan40: allow HomeNet DHCP to router» |
| back-to-home-vpn | bridge_main | everything | any device | no rule |
| back-to-home-vpn | vlan20_lab | everything | any device | no rule |
| back-to-home-vpn | vlan30_iot | everything | any device | no rule |
| back-to-home-vpn | vlan40_homenet | everything | any device | no rule |
| back-to-home-vpn | beyond the gateway | everything | any device | no rule |
| back-to-home-vpn | the internet | everything | any device | no rule |
| back-to-home-vpn | the router itself | everything | only 192.168.216.1 | rule 7 «defconf: accept ICMP»; rule 1 «back-to-home-vpn» |

## Devices

«Offline» means the router does not see the device right now: the address is reserved for it, but the device itself is silent.

### bridge_main · 192.168.88.0/24

| Name | Address | Kind | State | Lives in two networks |
|---|---|---|---|---|
| no name | 192.168.88.56 | unknown | online | — |
| name-03 | 192.168.88.60 | unknown | online | — |
| name-23 | 192.168.88.57 | unknown | online | — |
| подпись-01 | 192.168.88.2 | unknown | online | — |
| подпись-05 | 192.168.88.102 | unknown | online | — |
| подпись-08 | 192.168.88.200 | unknown | online | yes |
| no name | 192.168.88.59 | unknown | offline | — |
| no name | 192.168.88.58 | unknown | offline | — |
| подпись-02 | 192.168.88.243 | unknown | not seen at this address yet | — |
| подпись-03 | 192.168.88.109 | unknown | not seen at this address yet | — |
| подпись-04 | 192.168.88.101 | unknown | not seen at this address yet | — |
| подпись-06 | 192.168.88.103 | unknown | seen 33w 2d ago | — |
| подпись-07 | 192.168.88.107 | unknown | not seen at this address yet | — |
| подпись-09 | 192.168.88.205 | unknown | seen 11w 6d ago | — |
| подпись-10 | 192.168.88.206 | unknown | seen 11w 5d ago | — |
| подпись-11 | 192.168.88.204 | unknown | seen 11w 5d ago | — |
| подпись-12 | 192.168.88.4 | unknown | seen 27w 3d ago | — |
| подпись-14 | 192.168.88.110 | unknown | seen 10w 2d ago | — |
| подпись-15 | 192.168.88.112 | unknown | seen 32w 6d ago | — |
| подпись-16 | 192.168.88.111 | unknown | seen 11w 1d ago | — |
| подпись-17 | 192.168.88.207 | unknown | seen 21w 4d ago | — |
| подпись-18 | 192.168.88.7 | unknown | seen 27w 6d ago | — |
| подпись-20 | 192.168.88.9 | unknown | seen 15w 1d ago | — |
| подпись-23 | 192.168.88.105 | unknown | seen 11w 4d ago | — |
| подпись-27 | 192.168.20.22 | unknown | seen 18w 3d ago | — |
| подпись-29 | 192.168.88.31 | unknown | seen 10w 4d ago | — |

### vlan20_lab · 192.168.20.0/24

| Name | Address | Kind | State | Lives in two networks |
|---|---|---|---|---|
| подпись-08 | 192.168.88.200 | unknown | online | yes |
| подпись-19 | 192.168.20.40 | unknown | online | — |
| подпись-21 | 192.168.20.10 | unknown | online | — |
| подпись-26 | 192.168.20.20 | unknown | online | — |
| no name | 192.168.20.103 | unknown | offline | — |
| no name | 192.168.20.106 | unknown | offline | — |
| no name | 192.168.20.105 | unknown | offline | — |
| no name | 192.168.20.108 | unknown | offline | — |
| no name | 192.168.20.102 | unknown | offline | — |
| no name | 192.168.20.101 | unknown | offline | — |
| no name | 192.168.20.104 | unknown | offline | — |
| no name | 192.168.20.100 | unknown | offline | — |
| no name | 192.168.20.107 | unknown | offline | — |
| подпись-28 | 192.168.20.23 | unknown | seen 15w 6d ago | — |

### vlan30_iot · 192.168.30.0/24

| Name | Address | Kind | State | Lives in two networks |
|---|---|---|---|---|
| подпись-22 | 192.168.30.200 | unknown | online | — |

### vlan40_homenet · 192.168.40.0/24

| Name | Address | Kind | State | Lives in two networks |
|---|---|---|---|---|
| name-03 | 192.168.40.103 | unknown | online | — |
| name-22 | 192.168.40.101 | unknown | online | — |
| подпись-13 | 192.168.40.102 | unknown | online | — |
| подпись-33 | 192.168.40.100 | unknown | online | — |
| подпись-14 | 192.168.88.110 | unknown | seen 10w 2d ago | — |
| подпись-16 | 192.168.88.111 | unknown | seen 11w 1d ago | — |
| подпись-20 | 192.168.88.9 | unknown | seen 15w 1d ago | — |
| подпись-31 | 192.168.40.108 | unknown | seen 12h 55m ago | — |
| подпись-34 | 192.168.40.40 | unknown | seen 5w 3d ago | — |
| подпись-35 | 192.168.40.115 | unknown | seen 5h 15m ago | — |

## Beyond the gate

The way out does not lead straight to the internet but through one more private network, **192.168.0.0/24** (interface `ether5_to_internet`). Our address there is `192.168.0.2`; who is in charge there this snapshot does not show.

That network is not ours: we set no rules there and do not know the devices in it. Only those the router has managed to talk to are visible.

| Address | MAC |
|---|---|
| 192.168.0.1 | 02:00:00:00:00:7E |

## What the map could not read

These rules and tables the map could not turn into permissions. So the real access may differ from the table above.

- open by default: bridge_main → vlan20_lab: open because there is no rule
- open by default: bridge_main → vlan30_iot: open because there is no rule
- open by default: bridge_main → vlan40_homenet: open because there is no rule
- open by default: bridge_main → back-to-home-vpn: open because there is no rule
- open by default: bridge_main → ether5_to_internet: open because there is no rule
- open by default: bridge_main → internet: open because there is no rule
- open by default: vlan20_lab → vlan40_homenet: open because there is no rule
- open by default: vlan20_lab → back-to-home-vpn: open because there is no rule
- open by default: vlan20_lab → ether5_to_internet: open because there is no rule
- open by default: vlan20_lab → internet: open because there is no rule
- open by default: vlan30_iot → vlan40_homenet: open because there is no rule
- open by default: vlan30_iot → back-to-home-vpn: open because there is no rule
- open by default: vlan30_iot → ether5_to_internet: open because there is no rule
- open by default: vlan30_iot → internet: open because there is no rule
- open by default: back-to-home-vpn → bridge_main: open because there is no rule
- open by default: back-to-home-vpn → vlan20_lab: open because there is no rule
- open by default: back-to-home-vpn → vlan30_iot: open because there is no rule
- open by default: back-to-home-vpn → vlan40_homenet: open because there is no rule
- open by default: back-to-home-vpn → ether5_to_internet: open because there is no rule
- open by default: back-to-home-vpn → internet: open because there is no rule
- access with no traffic: vlan30_iot → bridge_main: open, but never once needed
- access with no traffic: vlan40_homenet → vlan20_lab: open, but never once needed
- address swapped (NAT): bridge_main → ether5_to_internet: they will see the router, not the guest
- address swapped (NAT): vlan20_lab → bridge_main: they will see the router, not the guest
- address swapped (NAT): vlan20_lab → ether5_to_internet: they will see the router, not the guest
- address swapped (NAT): vlan30_iot → bridge_main: they will see the router, not the guest
- address swapped (NAT): vlan30_iot → ether5_to_internet: they will see the router, not the guest
- address swapped (NAT): vlan40_homenet → bridge_main: they will see the router, not the guest
- address swapped (NAT): vlan40_homenet → ether5_to_internet: they will see the router, not the guest
- address swapped (NAT): back-to-home-vpn → bridge_main: they will see the router, not the guest
- address swapped (NAT): back-to-home-vpn → vlan20_lab: they will see the router, not the guest
- address swapped (NAT): back-to-home-vpn → vlan30_iot: they will see the router, not the guest
- address swapped (NAT): back-to-home-vpn → vlan40_homenet: they will see the router, not the guest
- address swapped (NAT): back-to-home-vpn → ether5_to_internet: they will see the router, not the guest
- address swapped (NAT): back-to-home-vpn → router: they will see the router, not the guest
- rule never fired: rules that never fired once: 31
- empty address list: rules with an empty address list: 1
- unknown condition: rules with a condition I do not know: 1
- the snapshot holds no «ip/firewall/raw» table: raw rules fire before all the others, so the roads may be narrower
- the snapshot holds no «ip/firewall/mangle» table: mangle marks change a packet's path, so the roads may be narrower
- rule 24: an IPsec rule: traffic between subnets does not go through it
- rule 25: an IPsec rule: traffic between subnets does not go through it
- rule 45: the condition «connection-nat-state»

## The same thing for a program to read

- `GET /api/map` — the whole snapshot as JSON: networks, devices, roads, findings.
- `GET /api/history` — the list of kept snapshots.
- `GET /network.md?at=<snapshot name>` — this same text for an older snapshot.
- `POST /api/refresh` — the router's snapshot and the NAS's containers taken anew, answered once both are written
- `GET /api/specs`, `GET /specs.md` — what the machines are made of: board, processor, cores, memory, disks, network; `PUT /api/specs` — write it down

None of this changes the network: the map's access to the router is read-only.
