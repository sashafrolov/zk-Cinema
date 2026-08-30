#!/usr/bin/env bash
# Installs Docker Engine (docker-ce) + Compose plugin on Debian 12 (bookworm)
# following the official Docker apt-repo instructions.
#
# Usage: sudo ./install_docker.sh
set -euo pipefail

if [[ "${EUID}" -ne 0 ]]; then
    echo "This script needs root privileges (apt install, writing to /etc/apt). Re-run with sudo." >&2
    exit 1
fi

. /etc/os-release
if [[ "${ID:-}" != "debian" ]]; then
    echo "This script targets Debian; detected ID=${ID:-unknown}. Aborting to avoid a bad repo config." >&2
    exit 1
fi

if command -v docker >/dev/null 2>&1; then
    echo "docker is already installed: $(docker --version)"
    exit 0
fi

echo "==> Removing any old/conflicting Docker packages (safe if none installed)"
apt-get remove -y docker docker-engine docker.io containerd runc || true

echo "==> Installing prerequisites"
apt-get update
apt-get install -y ca-certificates curl gnupg

echo "==> Adding Docker's official GPG key"
install -m 0755 -d /etc/apt/keyrings
if [[ ! -f /etc/apt/keyrings/docker.gpg ]]; then
    curl -fsSL https://download.docker.com/linux/debian/gpg | gpg --dearmor -o /etc/apt/keyrings/docker.gpg
fi
chmod a+r /etc/apt/keyrings/docker.gpg

echo "==> Adding Docker's apt repository (${VERSION_CODENAME})"
echo \
  "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.gpg] https://download.docker.com/linux/debian \
  ${VERSION_CODENAME} stable" > /etc/apt/sources.list.d/docker.list

echo "==> Installing Docker Engine, CLI, containerd, buildx, compose plugin"
apt-get update
apt-get install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin

echo "==> Enabling and starting the docker service"
systemctl enable --now docker

echo "==> Done. Installed: $(docker --version)"
echo "Note: your user is already in the 'docker' group, so a fresh shell (or 'newgrp docker') should let you run docker without sudo."
