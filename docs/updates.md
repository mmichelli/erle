# Updates

Erle keeps itself up to date. Nobody is asked, nothing is announced, and nobody is stopped in the
middle of a sentence. All of it is built.

## What the writer sees

Nothing, nearly always. The next time Erle opens, it is the new one. The version is in the settings.

There are two exceptions:

- **When the phone has to allow it.** The first time there is an update on Android, Erle has to be
  allowed to install. Home has one row, "Update Erle", which opens Android's own switch. After that
  Android 12 and newer do not ask again. Android 10 and 11 ask for every update, and other phones may
  too if they want: then the row is there when the download is, and opens Android's question.
- **When an update cannot be put in,** the same row, "Update Erle", opens the download. It is shown
  only when a newer version has been known for three days, so a bad network is not a message. On a
  computer it is at the top of the settings, and on a Mac in the menu "Erle". It is not shown when the signature or the sum is
  wrong: nobody is sent to fetch by hand what Erle itself would not take.

There is no window with news, no badge, no "later" and no choice of channel.

## When

Erle looks once a day, and when it opens if a day has passed. It downloads at once on a network that is
not metered. A computer does not ask what the network costs. It installs only when nothing would be lost:

- nothing is being recorded, heard or typed;
- everything typed is written down;
- the app is closed, or has not been touched for ten minutes with its window out of sight. On
  Android the keyboard and the floating button count as the app. In `~/.local/bin` the app may be
  open: it goes on as the old one until it is closed. There the service waits until nobody has
  written or said anything for a minute;
- on Android, the floating button could be put back: see below.

What was handed to Android is taken back when the writer begins something before it is in. Android
takes a second or less from there, and for the last part of it nothing can be taken back: a recording that
is begun in that moment is lost, as when a phone runs out of power. That is the one hole in "never in
the middle".

What waits to be sent (recordings, words) is on disk before the old one stops, and the new one
sends it. A new Erle reads everything the version before it left.

## What it trusts

A release has one more file, `latest.json`: the version, and for each download its size and SHA-256.
Beside it is `latest.sig`, made with a key that is only on the release computer, never on GitHub.
The public half is in the program.

```json
{"version": "0.1.3", "files": {"erle.apk": {"size": 41943040, "sha256": "…"}}}
```

The signature is ECDSA P-256 with SHA-256, as DER, because Android 10 has no Ed25519.

1. The signature is checked before anything in the file is read.
2. Only a higher version is taken. An old release cannot be offered as a new one.
3. The download has to have the size and the sum in the file, or it is deleted. After three of
   those that version is left alone. One that broke off is kept, and goes on where it was.

So somebody who takes over the GitHub account can stop updates, and cannot send one.
On Android the system checks too: it refuses an app that is not signed with the same key.

A version that the list says is there, and whose download is another file, or that Android does not
take, is tried three times, a day apart. One that Android says it can never take is tried once.

If the key is lost, no installed Erle can ever be updated by itself again. It needs a copy that is
not on the release computer.

## What leaves the computer

A request to GitHub for `latest.json`, and the download. GitHub sees the address it came from, as
it does when a person downloads Erle. No version, name, key or count is sent, and not the name of the
phone, which Android adds to a request by itself. `ERLE_UPDATES=off`
in the settings file stops it, for those who look after their computers themselves. Android has no
such setting: there the switch that allows Erle to install does it.

## Each system

| | How | Asked |
|---|---|---|
| **Android** | The app hands the file to Android as an update of itself, and says no question is needed. A receiver puts the floating button back afterwards if it was there. | Once, to allow it. On Android 10 and 11, every time. |
| **Windows** | The service runs `Erle-setup.exe /S /UPDATE` when the window is closed. It is under the person's own programs, so no administrator is needed. See below. | Never. |
| **Linux, from the package** | An apt source, signed with a key of our own, that the package adds: `packaging/linux/apt.sh` makes it, and it is in the release itself. Erle comes with the system's updates, by itself where the system does that. The service notices, answers what it is being asked, and goes on as the new one: `crates/service/src/renewed.rs`. | As the system does. |
| **Linux, in `~/.local/bin`** | The service takes the programs out of `erle.deb`, unpacks them beside the old, changes them with a rename and starts again: `crates/service/src/install.rs`. Both are changed or neither, and the app only if it is there. Not where the program is a link to somewhere else. | Never. |
| **Mac** | The new `Erle.app` is unpacked beside the old, checked, and changed with a rename when the app closes. | See below. |

**On Windows** the installer unpacks the new Erle into a folder beside the old one, tries it there,
and then the two folders change names. Until that moment the old one is as it was. So if somebody
opens Erle again meanwhile, it opens, and the installer sees that and leaves: the new one is put
in the next time Erle is closed. The same goes for "Speak with Erle". If the computer goes off
between the two names, Windows starts the installer again at the next sign-in, and it puts the old
one back before anything else. How it went it writes in a file, for the service to read.

**On the Mac** the new app is unpacked into a hidden folder beside the old one and tried while Erle
is open. When Erle closes, its service lets the two change places in one step, so there is a whole
Erle at every moment. This is done only where people keep apps: `/Applications`, or the same
folder in their home.

**The Mac's permissions.** macOS remembers what was allowed together with who signed the app. With
no certificate that is the build itself, so each new one would have to ask for the microphone and
for typing again. So Erle is signed with a certificate of our own, the same for every release. No Mac
trusts it, and none has to. It was tried on macOS 15 and 26: what was allowed to one build counts
for the next, and without the certificate it does not. It does not take away the warning at the
first install. Only an Apple developer account does that. If the certificate is lost, each person is
asked once more. It has not been tried on a Mac with Apple's system protection on, because those
that GitHub lends have it off. If such a Mac does not let Erle change itself, nothing is changed,
and after three days "Update Erle" is in the menu.

**The floating button after an update.** The new Erle starts in the background, and Android 14 and
newer refuse the microphone to a service that begins there. There are two ways it is given, both tried
on Android 15: the accessibility service runs, or a window of Erle's can be seen. So without the
accessibility service the update waits while the phone is locked, where no window can be seen, and
an empty window is shown for a second until the button is there. If it is refused all the same, the
button is back when Erle is opened.

## If the new one does not work

It is tried before it is put in, and not after. On Windows, the Mac and in `~/.local/bin` the new
service is started from where it was unpacked, on a port and a folder of its own, and has to answer.
That is `erle try <version>`: an old Erle asks it of a new one, so it can never be called anything
else. In `~/.local/bin` the system is also asked whether it has all that the new app needs.
If it does not work, it is deleted, the old one stays as it was, and that version is not tried again.
Only an answer that does not come in time, as on a computer that is very busy, is tried three times.
Putting it in is a rename, so there is never half of one. Android and apt look after this
themselves.

## The phone and the computer

They update on different days. So each version has to work with the one before it, on both sides.
A test runs the service of the last release against the app of this one, and the other way round.
Only when a phone is too old to be understood does the computer say so, and the phone shows
"Update Erle".

## The promises

They are in `spec/Update.tla`.

- **Never in the middle.** No install starts while something is recorded, heard or unsaved.
- **Nothing lost.** What waited before an update waits after it, or has arrived.
- **Only ours.** Nothing is run that the key did not sign.
- **Never back.** And one that does not answer is never put in.
- **It ends.** No version is tried more than three times.

## In this order

1. The signed list and the check. Built: `crates/service/src/update.rs` for the computers, since
   only the service installs, and `Release.kt` for the phone. Both are tried on the same cases.
2. Android, tried from one version to the next on an emulator, with a recording waiting. Built:
   `Update.kt`.
3. Windows and `~/.local/bin`, with a version that is broken on purpose. Built: `install.rs` and
   `packaging/windows/erle.nsi`.
4. The apt source.
5. The Mac. Built: `install.rs`, tried in `scripts/ci-update-mac.sh`.

The first version that can update itself has to be installed by hand once.

## At a release

The key is made once: `openssl ecparam -name prime256v1 -genkey -noout -out key.pem`. Its public half,
`openssl pkey -in key.pem -pubout -outform DER | base64 -w0`, is `KEY` in `update.rs` and in
`Release.kt`. As long as the test key is there, a release does not look for updates at all.

1. Build everything, with the version in `Cargo.toml`.
2. Put all the files of the release in one folder, under the names they have there: the phone looks
   for `erle.apk`.
3. `scripts/sign-mac.sh folder/Erle-mac.zip mac.key mac.pem` signs the Mac app: GitHub builds it with no
   certificate. It comes before the list, which has the sum of the file. The certificate is made once:
   `openssl req -x509 -newkey rsa:2048 -nodes -days 7300 -keyout mac.key -out mac.pem -config packaging/mac/certificate.cnf`.
4. `scripts/release-list.py folder key.pem` writes `latest.json` and `latest.sig` beside them. It refuses
   a key that is not the one the programs have.
5. Publish them all as a draft, and only then as the latest release, so that nobody sees half of it.

A version that turns out to be bad is followed by a higher one. It cannot be called back.
