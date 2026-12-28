#!/bin/bash
# Installs the Wazuh Aquarium screensaver on this computer.   sudo bash install.sh
# Remove it again:                                             sudo bash install.sh --remove
set -euo pipefail
cd "$(dirname "$0")"
if [ "${1:-}" != "--remove" ] && ! command -v cinnamon-session >/dev/null; then
    echo "STOPPED: $(hostname) has no Cinnamon desktop. Nothing was installed. Run it on the computer with the screen."
    exit 1
fi
[ "$(id -u)" = 0 ] || { echo "Run it with sudo."; exit 1; }
D=/opt/wazuh-aquarium
if [ "${1:-}" = "--remove" ]; then
    rm -f /etc/xdg/autostart/wazuh-aquarium-watch.desktop /usr/share/applications/wazuh-aquarium.desktop
    rm -f /etc/wazuh-aquarium/settings.txt $D/wazuh-aquarium $D/wazuh-aquarium.png $D/LICENSE $D/THIRD-PARTY.md
    rmdir $D /etc/wazuh-aquarium
    echo "Removed. It stops for good at the next logout."
    exit
fi
need=""
dpkg -s libxkbcommon-x11-0 >/dev/null 2>&1 || need="$need libxkbcommon-x11-0"
dpkg -s mesa-vulkan-drivers >/dev/null 2>&1 || need="$need mesa-vulkan-drivers"
[ -z "$need" ] || apt-get install -y $need
install -d -m 755 $D /etc/wazuh-aquarium
# Replace instead of overwrite: the old version may be running.
install -m 755 wazuh-aquarium $D/wazuh-aquarium.new && mv $D/wazuh-aquarium.new $D/wazuh-aquarium
install -m 644 wazuh-aquarium.png LICENSE THIRD-PARTY.md $D/
[ -e /etc/wazuh-aquarium/settings.txt ] || install -m 644 settings.txt /etc/wazuh-aquarium/settings.txt
install -m 644 wazuh-aquarium.desktop /usr/share/applications/
install -m 644 wazuh-aquarium-watch.desktop /etc/xdg/autostart/
grep -qs "^feed=" /etc/wazuh-aquarium/settings.txt || echo "Next: put your servers into /etc/wazuh-aquarium/settings.txt, on lines that start with feed="
echo "Installed. It starts by itself after the next login; try it now from the menu: Aquarium settings."
