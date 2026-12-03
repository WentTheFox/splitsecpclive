## Desktop app (recommended)

A tray app that connects your unmodified game to the server, and reconnects when your network changes. It starts with your computer, which its menu can switch off. The builds are unsigned, so Windows may warn.

[Download for Windows](https://github.com/WentTheFox/splitsecpclive/releases/latest/download/splitsecpclive-windows-x86_64.exe)
[Download for Linux](https://github.com/WentTheFox/splitsecpclive/releases/latest/download/splitsecpclive-linux-x86_64.tar.gz)

<details>
<summary>Installing on Windows</summary>

1. Run the downloaded file. If Windows blocks it, choose *More info*, then *Run anyway*.
2. It installs itself and adds a tray icon. You can then delete the download.
3. Remove the hosts line if you added one, and start the game.

</details>

<details>
<summary>Installing on Linux</summary>

1. Extract it: `tar -xzf splitsecpclive-linux-x86_64.tar.gz`
2. Run `./splitsecpclive`. It installs itself to `~/.local/share/splitsecpclive`, adds a menu entry and starts at login.
3. Remove the hosts line if you added one, and start the game.

The tray icon needs StatusNotifier support (KDE has it, stock GNOME needs an extension), and its menu is untested. Without it, quit with `~/.local/share/splitsecpclive/splitsecpclive --stop`.

</details>

## Or without downloading anything

Add this line to your hosts file and restart the game. Edit `C:\Windows\System32\drivers\etc\hosts` as administrator on Windows, or `/etc/hosts` on Linux (Proton too).

```
168.119.255.17 splitsecpclive.quazal.net
```

Remove the line before using the desktop app. A hosts file takes only an IP address, so if this stops working, the server's address may have changed: check it with `nslookup splitsecpclive.went.tf`.

## Advanced: your own DNS

If your router or a DNS server on your network (such as Pi-hole or AdGuard Home) lets you add records, add this one there instead. Nothing changes on your PC, no administrator rights are needed on it, and every device on the network is covered.

```
splitsecpclive.quazal.net  CNAME  splitsecpclive.went.tf
```

A CNAME keeps working if the server's address changes. Not every DNS server takes one for a name it does not manage itself (Pi-hole and dnsmasq do not; AdGuard Home does, as a DNS rewrite). In that case, point `splitsecpclive.quazal.net` at `168.119.255.17` with an A record.
