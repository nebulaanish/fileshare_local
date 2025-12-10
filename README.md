# Local Share 🚀

A Vibe-Coded blazing fast, zero-config file sharing tool for your local network, written in Rust. 

Run this on a Linux machine (Laptop, Raspberry Pi, Server) and easily share files or folders with any device (Phone, Tablet, PC) on the same Wi-Fi.

## ✨ Features

*   **Zero Config:** Access via `http://fileshare.local`. No IP addresses needed.
*   **Folder Support:** Automatically zips folders before uploading.
*   **Auto-Cleanup:** Files are automatically deleted after 2 hours.
*   **Simple UI:** Embedded clean interface, no separate frontend files required.
*   **Persistent:** Uses SQLite to track file metadata.

## 🛠 Prerequisites

*   **OS:** Linux (Arch/Manjaro, Ubuntu/Debian, Fedora, etc.)
*   **Language:** Rust (Cargo) installed.
    ```bash
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
    ```

## 📦 Installation

1.  **Clone the repository:**
    ```bash
    git clone https://github.com/yourusername/local_share.git
    cd local_share
    ```

2.  **Make the installer executable:**
    ```bash
    chmod +x install.sh
    ```

3.  **Run the installer:**
    ```bash
    ./install.sh
    ```
    *Note: The script will ask for `sudo` permission to set up the system service and networking rules.*

## 🚀 How to Use

1.  Ensure your Linux machine and your Phone/Laptop are on the **same Wi-Fi**.
2.  Open a browser on your phone.
3.  Go to: **http://fileshare.local**
4.  Upload files or folders! 

## ⚙️ Management

Since the app runs as a system service, you manage it using `systemctl`:

*   **Check Status:** `systemctl status fileshare`
*   **View Logs:** `journalctl -u fileshare -f`
*   **Stop Service:** `sudo systemctl stop fileshare`
*   **Restart Service:** `sudo systemctl restart fileshare`

## 🗑 Uninstallation

To remove the application and service:

```bash
# Stop and disable service
sudo systemctl stop fileshare
sudo systemctl disable fileshare

# Remove files
sudo rm /etc/systemd/system/fileshare.service
sudo rm -rf /opt/fileshare
sudo rm /etc/iptables/iptables.rules # Optional: removes port forwarding

# Reload systemd
sudo systemctl daemon-reload
echo "Uninstalled successfully."
```

## 🔧 Troubleshooting

### “I can't access **fileshare.local**”

- **Manjaro/Arch Users:**  
  Ensure `nss-mdns` is installed and configured in `/etc/nsswitch.conf`. The installer attempts to set this up automatically.

- **Android Users:**  
  Some older Android versions don't support `.local` domains. Use the **IP address** instead.  
  Run `ip addr` on the host to find it (e.g., `http://192.168.1.50`).

---

### “Port 80 permission denied”

The installer sets up an **iptables redirect** from port **80 → 3912**.  
If this fails, try accessing:


## 📝 License

MIT License.