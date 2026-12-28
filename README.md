<h1 align="center">Wazuh Aquarium</h1>

<p align="center">
  <b>A live screensaver that shows your Wazuh agents as fish.</b><br>
  A calm status board for a home lab: one look tells you who is online and who has alerts.
</p>

<p align="center"><img src="docs/background-wreck.jpg" width="100%" alt="The shipwreck background: agents as fish with their names, a diver, a turtle and a mermaid, and the status panel"></p>

Wazuh Aquarium is a fork of [PC Aquarium](https://github.com/ahmtsahin/pc-aquarium) by Ahmet Sahin,
where every running program is a fish. The water, the light, the fish and the way they swim come
from there. If you want an aquarium of your own PC, for Windows, macOS or Linux, use the original.

## What you see

- **Every Wazuh agent is a fish**, and each agent group is a different kind of fish.
  - Grey and near the bottom: offline.
  - Amber: high alerts in the last hour. Red: critical alerts in the last hour.
- **Scripts are figures.** A diver, a sea turtle or a mermaid swims in when a script (any systemd
  service you choose) starts on one of your servers, and leaves when it ends.
- **The panel** at the top right sums it up. If a server stops answering, the panel says so and its
  fish turn grey: old data is never shown as current.
- **Five backgrounds**: coral reef, kelp forest, shipwreck, sunken temple and deep sea, or a different
  one every day. The bubbles, and the jellyfish of the deep sea, are decoration.

| | |
|---|---|
| ![Coral reef](docs/preview.jpg) | ![Kelp forest](docs/background-kelp.jpg) |
| ![Sunken temple](docs/background-temple.jpg) | ![Deep sea](docs/background-deep.jpg) |

All pictures show sample data.

## What you need

- **Wazuh 5.** The alert counts come from its `wazuh-findings-v5-*` index. Wazuh 4 stores alerts
  differently and does not work yet.
- **A manager and an indexer on the same server** (an all-in-one installation), with systemd and Python 3.
- **A PC with a screen that runs Linux with the Cinnamon desktop** and a graphics card with a Vulkan
  driver. It is used daily on Linux Mint 22.3. Idle detection and screen lock use Cinnamon's own
  services, so other desktops do not work yet.

The Windows and macOS code of PC Aquarium is still in the source but is not built or tested here.

## Set it up

Download `wazuh-aquarium-…-linux-x86_64.tar.gz` from [Releases](../../releases) and unpack it, or
[build it](#build-it-yourself). In the commands below, `192.168.1.10` stands for the Wazuh server and
`192.168.1.50` for the PC with the screen.

### 1. The Wazuh server

Copy the `server` folder there and make your own configuration from the example:

```
cp example-wazuh.json my-wazuh.json
nano my-wazuh.json
sudo bash install_feed.sh my-wazuh.json
```

| Key | Meaning |
|---|---|
| `host` | The name shown under the figures |
| `allow` | IP addresses that may read the feed: the PC with the screen |
| `indexer` | The name (or IP address) in the indexer's certificate |
| `jobs` | Scripts to show: systemd unit, title, and `diver`, `turtle` or `mermaid` |
| `port` | Optional, 8787 by default |

See what it will send:

```
sudo python3 -I /opt/aquarium-feed/aquarium_feed.py once /opt/aquarium-feed/config.json
```

If the server has a firewall, let only the PC with the screen in, for example
`sudo ufw allow from 192.168.1.50 to any port 8787 proto tcp`.

### 2. Other servers (optional)

To see the scripts of another server, do the same there with `example-server.json`.

### 3. The PC with the screen

```
sudo bash install.sh
sudo nano /etc/wazuh-aquarium/settings.txt
```

Put one line per server in that file, such as `feed=192.168.1.10:8787`, then log out and back in.
The aquarium starts after 10 idle minutes.

Both installers take `--remove`.

## Settings

Open **Aquarium settings** from the menu, or press `O` inside the window: which fish for which group,
which figure for which script, background, bubbles, names, text size, time of day, when to start,
screen lock and screen off.

<img src="docs/preview-menu.jpg" width="70%" alt="The settings, on the Display page">

## Safety

- The feed is read-only. It sends agent names, groups, operating systems, online state and alert
  **counts**, and the names and state of the scripts you list. It sends no alert contents, addresses or keys.
- The part that needs root collects the data and does not listen on the network. The part that
  listens runs as a user without rights and can only hand out that one status file.
- The feed is plain HTTP and is protected only by the list of allowed addresses. Keep it inside your
  own network and never open its port to the internet.
- To count alerts, the collector uses the indexer's admin certificate that is already on the server.
  It asks only for counts, and only on the server itself.

## Build it yourself

You need [Rust](https://rustup.rs) and a C compiler (`sudo apt install build-essential`).

```
cargo build --release && cargo test
python3 -I server/test_feed.py
./tools/package_linux.sh dist
target/release/wazuh-aquarium --window --demo
```

The last line opens a window with sample data, without any server.

New here, compared with PC Aquarium: `server/`, `desktop/`, `src/menu.rs`, `src/status.rs`,
`src/sys/wazuh.rs`, `src/sys/linux/saver.rs`, `src/fish/critters.rs`, `src/scene/place.rs` and
`src/scene/env/props.rs`. The original's own description is in
[docs/PC-Aquarium-README.md](docs/PC-Aquarium-README.md).

Much of the code of this fork was written with the help of Claude, an AI model by Anthropic.

## Credits and license

- [PC Aquarium](https://github.com/ahmtsahin/pc-aquarium) by Ahmet Sahin and its contributors.
- Country data: [DB-IP](https://db-ip.com) IP to Country Lite, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- Rust crates: [THIRD-PARTY.md](THIRD-PARTY.md).

[MIT License](LICENSE), like the original. This is a private hobby project. It is not made, supported
or endorsed by Wazuh, Inc.; Wazuh is a trademark of Wazuh, Inc.
