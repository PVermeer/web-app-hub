#!/bin/bash

set -e

if [ "$1" != "--user" ] && [ "$1" != "--system" ] && [ "$1" != "--run-all-browsers" ]; then
    echo Please provide --user or --system argument
    exit 1
fi

system_browsers=(
    "chromium"
    "firefox"
    "brave-browser"
    "brave-origin"
    "google-chrome-stable"
    "vivaldi-stable"
    "opera-stable"
    "librewolf"
    "firefox-esr"
    "zen-browser"
    "waterfox"
)
system_browser_binaries=(
    "chromium-browser"
    "firefox"
    "brave-browser"
    "brave-origin"
    "google-chrome-stable"
    "vivaldi-stable"
    "opera"
    "librewolf"
    "firefox-esr"
    "zen-browser"
    "waterfox"
)

flatpak_browsers=(
    "com.brave.Browser"
    "io.github.ungoogled_software.ungoogled_chromium"
    "com.google.Chrome"
    "com.vivaldi.Vivaldi"
    "com.opera.Opera"
    "org.mozilla.firefox"
    "one.ablaze.floorp"
    "app.zen_browser.zen"
    "io.gitlab.librewolf-community"
    "org.garudalinux.firedragon"
    "net.waterfox.waterfox"
)

if [ "$1" = "--run-all-browsers" ]; then
    for browser in "${system_browser_binaries[@]}"; do
        $browser >/dev/null 2>&1 || echo "Failed to launch browser: $browser" &
    done

    for browser in "${flatpak_browsers[@]}"; do
        flatpak run "$browser" >/dev/null 2>&1 || echo "Failed to launch browser: $browser" &
    done

    exit 0
fi

echo "==== Starting browser installs"

# shellcheck disable=SC2016
vivaldi_repo='
[vivaldi]
name=vivaldi
enabled=1
baseurl=https://repo.vivaldi.com/archive/rpm/$basearch
gpgcheck=1
gpgkey=https://repo.vivaldi.com/archive/linux_signing_key.pub
'
echo "$vivaldi_repo" | sudo tee /etc/yum.repos.d/vivaldi-fedora.repo

opera_repo='
[opera]
name=Opera packages
type=rpm-md
baseurl=https://rpm.opera.com/rpm
gpgcheck=1
gpgkey=https://rpm.opera.com/rpmrepo.key
enabled=1
'
echo "$opera_repo" | sudo tee /etc/yum.repos.d/opera.repo

sudo dnf install -y dnf-plugins-core fedora-workstation-repositories
sudo dnf config-manager setopt google-chrome.enabled=1

system_repos=(
    "https://brave-browser-rpm-release.s3.brave.com/brave-browser.repo"
    "https://repo.librewolf.net/librewolf.repo"
    "https://download.opensuse.org/repositories/isv:/BrowserWorks/Fedora_Rawhide/isv:BrowserWorks.repo"
)

copr_repos=(
    "erizur/firefox-esr"
    "sneexy/zen-browser"
)

for repo in "${system_repos[@]}"; do
    sudo dnf config-manager addrepo -y --from-repofile="$repo" || true
done
for repo in "${copr_repos[@]}"; do
    sudo dnf copr enable -y "$repo" || true
done

sudo dnf install -y "${system_browsers[@]}"
mkdir -p ~/.local/bin
ln -sf "$(which brave-browser)" ~/.local/bin/brave # Install both brave-browser and brave

# Flatpaks
sudo mkdir -p /etc/flatpak/installations.d
sudo touch /etc/flatpak/installations.d/some_custom_installation.conf
echo -e '
[Installation "some_custom_installation"]
Path=/some_custom_installation/flatpak/
DisplayName=Some custom installation
StorageType=harddisk
' | sudo tee /etc/flatpak/installations.d/some_custom_installation.conf

flatpak remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak --installation="some_custom_installation" remote-add --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo

flatpak "$1" install -y flathub "${flatpak_browsers[@]}"
sudo flatpak --installation=some_custom_installation install -y flathub org.chromium.Chromium

echo "==== Done"
