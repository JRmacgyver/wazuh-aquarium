#!/bin/bash
# Installs the aquarium's data feed on this server.   sudo bash install_feed.sh my-server.json
# (Start from example-wazuh.json or example-server.json. Run it again after changing the file.)
# Remove it again:                                     sudo bash install_feed.sh --remove
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
UNITS="aquarium-collect.service aquarium-feed.service"
if [ "${1:-}" = "--remove" ]; then
    systemctl disable --now $UNITS || true
    rm -f /etc/systemd/system/aquarium-collect.service /etc/systemd/system/aquarium-feed.service
    rm -f /opt/aquarium-feed/aquarium_feed.py /opt/aquarium-feed/config.json
    rmdir /opt/aquarium-feed
    systemctl daemon-reload
    exit
fi
[ -f "${1:-}" ] || { echo "Usage: install_feed.sh CONFIG.json"; exit 1; }
# Only plain IP addresses may read the feed.
ALLOW="$(python3 -I -c 'import ipaddress, json, sys
print(*[ipaddress.ip_address(a) for a in json.load(open(sys.argv[1]))["allow"]])' "$1")"
[ -n "$ALLOW" ] || { echo "\"allow\" in $1 names no computer."; exit 1; }
install -d -m 755 /opt/aquarium-feed
install -m 644 "$HERE/aquarium_feed.py" /opt/aquarium-feed/aquarium_feed.py
install -m 644 "$1" /opt/aquarium-feed/config.json
install -m 644 "$HERE/aquarium-collect.service" /etc/systemd/system/
sed "s/@ALLOW@/$ALLOW/" "$HERE/aquarium-feed.service" > /etc/systemd/system/aquarium-feed.service
chmod 644 /etc/systemd/system/aquarium-feed.service
systemctl daemon-reload
systemctl enable $UNITS
systemctl restart $UNITS
