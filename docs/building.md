# Building Splat

Notes for working on the app. To just use it, see the [README](../README.md).

## Build it

You need the Xcode command line tools and [Rust](https://rustup.rs).

```sh
./build.sh        # Splat.app, in ~/Library/Caches/splat-build
./build.sh dmg    # also Splat.dmg, here
```

It builds for Apple silicon. For Intel too, run `rustup target add x86_64-apple-darwin` first. A build made this way isn't checked by Apple, so on another Mac you have to allow it under System Settings → Privacy & Security → Open Anyway. `./release.sh` makes the checked one.

## Find your way around

Everything is in `rust/src/`. No game engine, no image files, no sound files: the art and sounds are worked out in code.

| File | What it does |
| --- | --- |
| `sling.rs` | The slingshot: notch, stall, pulling, aiming, throwing |
| `mess.rs` | The splat on the receiving Mac: flight, impact, scraping, melting |
| `knock.rs` | The board that asks: catch or duck? |
| `install.rs` | Opened from the download: Splat throws itself into Applications and opens again from there |
| `hello.rs` | The board a newcomer gets, which has macOS ask for one thing at a time |
| `sheet.rs` | Pictures shared straight with the graphics chip, so wiping stays smooth |
| `stock.rs` | Draws everything reused in the background at launch, so opening is instant |
| `ink.rs` | The pen: flat colour, one black line, a wobble, hand-drawn letters |
| `art.rs` | Everything drawn with it: ammo, stall, signs, splats, scraping, melting |
| `signs.rs` | Painted boards and shouted words |
| `sound.rs` | Every sound, made from maths |
| `net.rs`, `bonjour.rs`, `identity.rs` | Finding friends and sending files, encrypted |
| `update.rs`, `web.rs` | New versions, the only thing Splat asks the internet |
| `app.rs` | Menu bar icon, and everything that opens the slingshot |
| `hotkey.rs`, `settings.rs`, `prefs.rs` | Shortcut, Settings window, saved choices |
| `pile.rs`, `parcel.rs` | File previews, zipping folders |
| `mac.rs` | Small helpers around macOS, including where the notch is |
| `checks.rs`, `uicheck.rs` | The checks below |

`Sources/` is the first version, in Swift. It's only there for reference.

## How sending works

Over local Wi-Fi, or Apple's direct Mac-to-Mac Wi-Fi when there's no shared network. Nothing goes through the internet.

- It isn't AirDrop. Files go straight from one Mac to the other, encrypted, with no copy kept anywhere else.
- Each Mac makes its own certificate.
- On the first throw both people see the same six-digit code, before anything can splat. After that the code is skipped, for that exact certificate only.
- The first question about someone new can't be answered by a stray key press, and strangers who get a no are kept quiet for a while.
- Every throw is asked about, every time. Until you say CATCH, all your Mac gets is the sender's name, the number and size of the files, and the first four file names. What arrives has to match that.
- If the connection drops before anything was sent, it tries again by itself.
- People on the same network can see the name you chose.
- Files land in Downloads, or the folder you choose. Several at once get their own folder, folders arrive zipped, nothing is overwritten, and macOS marks them as coming from someone else.
- Up to 200 files and 100 GB a throw. More files? Put them in a folder. If it doesn't fit on your friend's Mac, nothing is sent and you're told why.

## Check it

```sh
cd rust && cargo test --release
Splat --ui DIR --file A,B --do notch       # hover, leave, click-through
Splat --ui DIR --file A,B --do pick        # click the ball, choose a file, Load, and Cancel
Splat --ui DIR --file A,B --do service     # right-click → Throw with Splat
Splat --ui DIR --do cog                    # the cog on the stall opens Settings
Splat --ui DIR --file Splat.app --into DIR --do movein   # throwing itself into Applications
Splat --ui DIR --do hello                  # the first-time board, a yes and a no
Splat --ui DIR --do stranger               # typing can't answer the first question about someone new
Splat --ui DIR --file A,B --do practice    # a whole throw; also gift, scrape, snap, settings, shortcut
Splat --ui DIR --file A,B --do pace        # frames per second and the worst pause, stage by stage
Splat --ui DIR --file A,B --do look        # pictures of every state
Splat --art DIR                            # every drawing and sound
Splat --catch DIR                          # receive; send with --throw A,B --port N or --to NAME
```

Pictures are made of the check's own windows over a painted wallpaper, so nobody's screen can end up in one.

To play the real install without touching the Splat you use, open the disk and run `open -n /Volumes/Splat/Splat.app --args --into DIR`. It throws itself after a moment.

## The disk

`pack.sh` makes it: one painted window (`Splat --disk DIR` draws it) with only Splat in it. macOS can't open an app by itself after it's dragged to Applications, so there's nothing to drag: you double-click, and Splat does the moving. Where things sit in the window is saved in `disk.layout`; `./pack.sh layout APP` makes that again.

## Updates

- Updates download in the background. Only an app signed by our Apple team, and newer than this one, is ever put in place.

## Release it

`./release.sh` builds, signs, has Apple check it, and puts the download in the website. `./release.sh live` also publishes the website, which is where the app looks for updates. Raise the version in `Info.plist` and `rust/Cargo.toml` first. Everything secret stays in this Mac's Keychain, nothing is on GitHub.

The website is in `site/`. `python3 -m http.server 8790 -d site/public` shows it here. Its pictures come from the app (`Splat --site DIR` writes PNGs, `cwebp -near_lossless 60` makes them small).

The GIFs in the README are the website's demo, filmed frame by frame: with that running, run `docs/film.cjs` with `hero`, `notch`, `load`, `click`, `pull`, `hit`, `rub` or `catch`, and turn the frames into a GIF with ffmpeg.

## The look

Everything is a cartoon drawn in ink, and the scrape matters most.

- **One black line**, the same width everywhere, slightly wobbly.
- **Flat colours.** No gradients, no soft shadows. Shine is two ovals.
- **Loose marks:** creases, specks, woodgrain. Back walls are blue line doodles.
- **Hand-drawn capitals**, no font.

## How things move

- **Drawings change about 12 times a second, but everything moves on every screen frame.** Stepped movement felt laggy under a pointer.
- **The squash is one drawing.** Round, flat, burst, with nothing in between.
- **The splat grows in three drawings**, goes slightly too big, then holds still.
- **Goo runs down in steps**, as fat fingers.
- **Scraping leaves a clean edge** and the line is drawn again round whatever is left. What you scrape rolls up and drops off.

Avoid: plastic shine, heavy screen shake, confetti, faces, scores.
