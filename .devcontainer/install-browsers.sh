#!/bin/bash

set -e

if [ "$1" != "--user" ] && [ "$1" != "--system" ]; then
    echo Please provide --user or --system argument
    exit 1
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

# Disabled repo gpg check, it's causing issues on VM
ladybird_repo='
[ladybird]
name=Ladybird
baseurl=https://rpm.ladybird.org/
enabled=1
gpgcheck=1
repo_gpgcheck=0
gpgkey=https://rpm.ladybird.org/RPM-GPG-KEY-ladybird
metadata_expire=6h
'
echo "$ladybird_repo" | sudo tee /etc/yum.repos.d/ladybird.repo

sudo dnf install -y dnf-plugins-core fedora-workstation-repositories
sudo dnf config-manager setopt google-chrome.enabled=1

system_repos=(
    "https://brave-browser-rpm-release.s3.brave.com/brave-browser.repo"
    "https://repo.librewolf.net/librewolf.repo"
)

copr_repos=(
    "erizur/firefox-esr"
    "sneexy/zen-browser"
)

for repo in "${system_repos[@]}"; do
    sudo dnf config-manager addrepo -y --overwrite --from-repofile="$repo" || true
done
for repo in "${copr_repos[@]}"; do
    sudo dnf copr enable -y --overwrite "$repo" || true
done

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
    "ladybird"
)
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

flatpak_browsers=(
    "com.brave.Browser"
    "io.github.ungoogled_software.ungoogled_chromium"
    "com.google.Chrome"
    "org.gnome.Epiphany"
    "com.vivaldi.Vivaldi"
    "com.opera.Opera"
    "org.mozilla.firefox"
    "one.ablaze.floorp"
    "app.zen_browser.zen"
    "io.gitlab.librewolf-community"
    "org.garudalinux.firedragon"
)

flatpak_browsers_external=(
    https://flatpak.ladybird.org/ladybird.flatpakref
)

flatpak "$1" install -y flathub "${flatpak_browsers[@]}"

for external_browser in "${flatpak_browsers_external[@]}"; do
    sudo flatpak "$1" install -y "$external_browser" || :
done

sudo flatpak --installation=some_custom_installation install -y flathub org.chromium.Chromium

echo "==== Done"
