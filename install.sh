#!/bin/bash

# Configuration
APP_NAME="fileshare"
INSTALL_DIR="/opt/fileshare"
BIN_PATH="$INSTALL_DIR/local_share"
SERVICE_FILE="/etc/systemd/system/$APP_NAME.service"

# Colors
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m'

echo -e "${GREEN}>>> Local Share Installer (Fixed)${NC}"

# 1. Auto-Elevate to Root
if [ "$EUID" -ne 0 ]; then 
  echo -e "${YELLOW}Permissions required. Requesting sudo...${NC}"
  sudo "$0" "$@"
  exit $?
fi

# 2. Check for Rust
if ! command -v cargo &> /dev/null; then
    echo -e "${RED}Error: Rust (cargo) is not installed.${NC}"
    exit 1
fi

# 3. Detect Distribution & Install Dependencies
echo -e "${GREEN}>>> Installing System Dependencies...${NC}"
if [ -f /etc/arch-release ]; then
    echo "Detected: Arch Linux / Manjaro"
    # Reinstalling ensures configs are reset or present
    pacman -S --noconfirm avahi nss-mdns iptables
elif [ -f /etc/debian_version ]; then
    echo "Detected: Debian / Ubuntu"
    apt-get update && apt-get install -y avahi-daemon iptables iptables-persistent
fi

# 4. Build Project
echo -e "${GREEN}>>> Building Binary...${NC}"
# Attempt build (assuming user is in project root)
if ! cargo build --release; then
    echo -e "${RED}Build failed.${NC}"
    exit 1
fi

# 5. Install Files
echo -e "${GREEN}>>> Installing to $INSTALL_DIR...${NC}"
mkdir -p "$INSTALL_DIR/uploads"
cp target/release/local_share "$BIN_PATH"
chmod +x "$BIN_PATH"

# 6. Create Service
echo -e "${GREEN}>>> Creating Systemd Service...${NC}"
cat > $SERVICE_FILE <<EOF
[Unit]
Description=Local File Share Service
After=network.target avahi-daemon.service

[Service]
Type=simple
User=root
WorkingDirectory=$INSTALL_DIR
ExecStart=$BIN_PATH
Restart=on-failure
Environment=RUST_LOG=info

[Install]
WantedBy=multi-user.target
EOF

# 7. NETWORK MAGIC (The Fix)
echo -e "${GREEN}>>> Configuring Network Resolution...${NC}"

# A. Set Hostname
CURRENT_HOST=$(hostname)
TARGET_HOST="fileshare"

if [ "$CURRENT_HOST" != "$TARGET_HOST" ]; then
    echo -e "Setting hostname to '${YELLOW}$TARGET_HOST${NC}'..."
    hostnamectl set-hostname $TARGET_HOST
    
    # Update /etc/hosts to prevent sudo lag and ensure local resolution
    if ! grep -q "127.0.1.1 $TARGET_HOST" /etc/hosts; then
        echo "127.0.1.1 $TARGET_HOST.local $TARGET_HOST" >> /etc/hosts
    fi
fi

# B. Configure Avahi (mDNS)
AVAHI_CONF="/etc/avahi/avahi-daemon.conf"
if [ -f "$AVAHI_CONF" ]; then
    echo "Configuring Avahi to force IPv4..."
    # Ensure standard config
    sed -i 's/#use-ipv4=yes/use-ipv4=yes/' "$AVAHI_CONF"
    sed -i 's/use-ipv6=yes/use-ipv6=no/' "$AVAHI_CONF"
    sed -i 's/#use-ipv6=yes/use-ipv6=no/' "$AVAHI_CONF"
fi

# C. Patch nsswitch.conf (CRITICAL FOR MANJARO)
NSS_CONF="/etc/nsswitch.conf"
if [ -f "$NSS_CONF" ]; then
    if ! grep -q "mdns_minimal" "$NSS_CONF"; then
        echo -e "${YELLOW}Patching $NSS_CONF for .local support...${NC}"
        # Robust regex: Find 'hosts:', keep everything until 'resolve' or 'dns', and insert mdns_minimal before it.
        # This handles 'hosts: files mymachines dns' AND 'hosts: files mymachines resolve [!UNAVAIL=return] dns'
        
        sed -i -r 's/(hosts:.*?) (resolve|dns)/\1 mdns_minimal [NOTFOUND=return] \2/' "$NSS_CONF"
        
        # Fallback: if regex didn't fire (weird config), append it safely? 
        # For now, let's verify.
        if ! grep -q "mdns_minimal" "$NSS_CONF"; then
             echo -e "${RED}Warning: Could not auto-patch nsswitch.conf. You may need to edit it manually.${NC}"
        fi
    else
        echo "nsswitch.conf is already patched."
    fi
fi

# D. Port Forwarding
echo "Setting up Port Forwarding (80 -> 3912)..."
iptables -t nat -A PREROUTING -p tcp --dport 80 -j REDIRECT --to-port 3912
iptables -t nat -A OUTPUT -p tcp -o lo --dport 80 -j REDIRECT --to-port 3912

# Save IPTables
if command -v iptables-save &> /dev/null; then
    mkdir -p /etc/iptables
    iptables-save > /etc/iptables/iptables.rules
fi

# 8. Start Services
echo -e "${GREEN}>>> Restarting Services...${NC}"
systemctl daemon-reload
systemctl restart avahi-daemon
systemctl enable --now avahi-daemon
systemctl enable --now iptables 2>/dev/null || true
systemctl enable --now $APP_NAME
systemctl restart $APP_NAME

echo -e "${GREEN}==============================================${NC}"
echo -e "${GREEN}   INSTALLATION FIXED & COMPLETE!   ${NC}"
echo -e "${GREEN}==============================================${NC}"
echo -e "Try accessing: http://fileshare.local"
echo -e "(You might need to disconnect/reconnect Wi-Fi on your phone to clear cache)"