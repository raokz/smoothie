#!/bin/sh
# rootfs.sh ROOT MINIROOTFS APK_LIST STAGE WALLPAPERS BOOT_FILES TAR, under fakeroot: the guest's
# tree in ROOT, written to TAR with BOOT_FILES (one path a line, may be empty) and the files a
# start reads first, so mkfs.erofs --sort=none lays them out at the front of the image
set -eu
root=$1 minirootfs=$2 apk_list=$3 stage=$4 wallpapers=$5 boot_files=$6 tar=$7
here=$(cd "$(dirname "$0")" && pwd)
user_home=$root/home/user

rm -rf "$root"
mkdir -p "$root"
tar -xzf "$minirootfs" -C "$root"
while read -r apk; do
  tar -xzf "$apk" -C "$root" --exclude=.PKGINFO --exclude='.SIGN*' --exclude='.pre-*' \
    --exclude='.post-*' --exclude=.trigger 2>/dev/null
done <"$apk_list"
rm -rf "$root/usr/lib/spa-0.2/libcamera"

grep -q '^messagebus:' "$root/etc/passwd" || {
  echo 'messagebus:x:100:101:messagebus:/var/empty:/sbin/nologin' >>"$root/etc/passwd"
  echo 'messagebus:x:101:messagebus' >>"$root/etc/group"
}
grep -q '^dnsmasq:' "$root/etc/passwd" || {
  echo 'dnsmasq:x:101:102:dnsmasq:/var/lib/misc:/sbin/nologin' >>"$root/etc/passwd"
  echo 'dnsmasq:x:102:dnsmasq' >>"$root/etc/group"
}
echo 'user:x:1000:1000:user:/home/user:/bin/bash' >>"$root/etc/passwd"
echo 'user:x:1000:' >>"$root/etc/group"
echo 'user:!::0:::::' >>"$root/etc/shadow"
sed -i 's/^audio:x:18:.*/audio:x:18:user/; s/^video:x:27:.*/video:x:27:root,user/; s/^input:x:23:.*/input:x:23:user/; s/^netdev:x:28:.*/netdev:x:28:user/' "$root/etc/group"

mkdir -p "$user_home/Pictures" "$root/var/lib/dbus" "$root/usr/lib/kw" "$root/usr/lib/smoothie-web" \
  "$root/etc/profile.d" "$root/etc/pipewire/pipewire.conf.d" "$root/usr/share/smoothie" \
  "$root/etc/smoothie-web" "$root/etc/iwd" "$root/var/lib/iwd"
echo smoothieweb >"$root/usr/lib/kw-distro"
cat >"$root/etc/inittab" <<'EOF'
::sysinit:/usr/lib/kw/rc
::sysinit:/usr/lib/smoothie-web/start
hvc0::respawn:/usr/bin/kwbox tty login
::respawn:/usr/bin/kwbox tty serve
::shutdown:/usr/lib/kw/shutdown
EOF
install -m755 "$here/files/start" "$root/usr/lib/smoothie-web/start"
install -m644 "$here/files/smoothie.sh" "$root/etc/profile.d/smoothie.sh"
install -m644 "$here/files/kwsnd.conf" "$root/etc/pipewire/pipewire.conf.d/kwsnd.conf"
install -m755 "$here/files/wifi/start" "$root/usr/lib/smoothie-web/wifi"
install -m644 "$here/files/wifi/hostapd.conf" "$here/files/wifi/dnsmasq.conf" "$root/etc/smoothie-web/"
install -m644 "$here/files/wifi/iwd.conf" "$root/etc/iwd/main.conf"
install -m600 "$here/files/wifi/My-Home.psk" "$root/var/lib/iwd/My-Home.psk"

cp -a "$stage/opt" "$root/"
cp -a "$wallpapers" "$root/usr/share/smoothie/wallpapers"
chown -R 0:0 "$root/opt" "$root/usr/share/smoothie"

theme_runtime=$(mktemp -d)
env -i PATH=/usr/bin:/bin HOME="$user_home" SMOOTHIE_PREFIX="$root/opt/smoothie" XDG_RUNTIME_DIR="$theme_runtime" \
  python3 -I "$root/opt/smoothie/lib/smoothie/bin/smoothie-theme" render >/dev/null
rm -rf "$theme_runtime"
grep -rlI -- "$root" "$user_home" | while read -r file; do sed -i "s|$root||g" "$file"; done
find "$user_home" -type l | while read -r link; do
  target=$(readlink "$link")
  case $target in "$root"*) ln -sfn "${target#"$root"}" "$link" ;; esac
done
chown -R 1000:1000 "$user_home"

cd "$root"
order=$(mktemp)
{
  find . -type d
  {
    cat "$boot_files"
    find etc usr/share/wireplumber usr/share/pipewire home/user opt/smoothie/share usr/lib/smoothie-web ! -type d | sed 's|^|/|'
  } | sed 's|^|.|' | while read -r file; do
    if [ -e "$file" ] || [ -L "$file" ]; then echo "$file"; fi
  done
  find . ! -type d
} | awk '!seen[$0]++' >"$order"
tar --numeric-owner --no-recursion -cf "$tar" -T "$order"
rm -f "$order"
