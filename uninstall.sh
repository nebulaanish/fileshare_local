#!/bin/bash
systemctl stop fileshare
systemctl disable fileshare
rm /etc/systemd/system/fileshare.service
rm -rf /opt/fileshare
echo "Uninstalled."