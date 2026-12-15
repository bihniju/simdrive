# Expo / React Native with simdrive + simbox

The loop that works on a Linux laptop: build an iOS **dev client** with
EAS (cloud build — you cannot run Xcode locally), install it into the
simbox simulator through simdrive, then run Metro on the host and let
Fast Refresh talk to the sim.

## 1. Make sure the simulator side works first

    simbox native presets
    simbox native create myphone --preset <alias>
    simbox native boot myphone
    simdrive-desktop        # enter myphone, confirm the home screen renders

If the app already runs and takes input, the remaining steps are just
packaging your JS app.

## 2. Add EAS profiles you can build from Linux

EAS cloud builds are the supported path here: `eas build --local` needs
a Mac with Xcode. Add profiles like these to your project's `eas.json`
(adapt names, bundle id and channels to your project; this mirrors a
real-world setup):

```json
{
  "cli": { "version": ">= 12.0.0" },
  "build": {
    "development-simulator": {
      "developmentClient": true,
      "distribution": "internal",
      "ios": { "simulator": true }
    },
    "preview": {
      "distribution": "internal",
      "channel": "preview"
    }
  }
}
```

- `development-simulator` — dev client (expo-dev-client) built for the
  iOS Simulator. This is what you iterate with in simdrive.
- `preview` — signed build (`.ipa`) for a physical device/TestFlight.
  Requires your Apple team configured in EAS credentials; simdrive
  cannot install this into a simulator-useful form, but you can unzip
  the IPA and install the inner `.app` (next section) to sanity-check
  release bits.

For fully local builds there is also simbox's xtool-based toolchain:
`simbox dev status` inventories Swift/xtool/SDK, `simbox dev setup`
installs or repairs it, and `simbox dev build` / `simbox dev run`
build, install and launch RN/Expo apps on Linux with no cloud round
trip; `simbox dev metro` manages Metro for Fast Refresh and
`simbox dev ship` builds/signs/uploads releases. See `simbox dev --help`
and [SETTINGS.md](SETTINGS.md). Cloud EAS remains the least surprising
path on Linux if you do not want a local toolchain.

## 3. Build and install the dev client

    npx eas-cli build -p ios --profile development-simulator

When the build finishes, EAS gives you a download (`.app` artifact for
simulator builds). Install it into the running simulator any of these
ways:

- **Drag and drop:** drag the `.app` bundle onto the device card in
  simdrive (or onto the viewer while a device is open).
- **MCP / agent:** the `simdrive_install` tool with the bundle path.
- **CLI:** `simbox native install myphone /path/to/YourApp.app`
  (for an `.ipa`, unzip it and install `Payload/YourApp.app`).

Then launch it from the sim home screen, or
`simbox native launch myphone <bundleId>`.

## 4. Run Metro and connect

On the host, in your Expo project:

    npx expo start --port 8081

In the dev client inside the simulator, open the dev menu and confirm
the Metro host. Networking facts for simbox:

- **Native (darling) sims** share the host network stack, so
  `127.0.0.1:8081` from inside the sim normally reaches host Metro.
  Verify Metro is listening on all interfaces:
  `ss -tlnp | grep 8081` (look for `0.0.0.0:8081` or `[::]:8081`).
- **If localhost does not connect**, use your LAN IP instead (dev
  menu → Metro host): run `hostname -I` on the host and use
  `http://<that-ip>:8081`. Make sure Metro binds beyond loopback
  (`npx expo start` does by default) and your firewall allows it.
- **Full macOS VM profiles** in simbox forward Metro explicitly:
  simbox's builtin VM profiles forward 8081 (Metro), 19000 (Expo Go)
  and 19001 (Expo Dev Client) from guest loopback to the host. In
  that mode `127.0.0.1:8081` inside the guest is the documented path.

Reload/fast-refresh should now hit the sim. Drive it from simdrive:
touch, keyboard (canvas takes HID keys while focused), screenshots
(Controls tab), and AX snapshots (F5) for element-level debugging.

## 5. Iterate efficiently

- Keep Metro and simdrive in separate terminals/windows; simdrive is
  the only viewer you need (the browser page would double your RAM).
- Use the **Eco** stream preset while iterating JS-only changes;
  switch to Balanced/High before checking animations or layout.
- Installing a new native build over the old one is fine — install
  again and relaunch. JS-only changes never need a reinstall.
- Record a session (top-bar record button) when a bug is
  interaction-timing related; the log drawer has the simbox output.

## 6. Physical-device `.ipa` builds

    npx eas-cli build -p ios --profile preview

This produces a signed `.ipa` for your physical device/TestFlight.
Signing requires an Apple Developer team configured with EAS
(`eas credentials`); there is no way around Apple signing for real
hardware. simdrive/simbox target the simulator, so treat the IPA as a
distribution artifact, not something simdrive installs.

## Expo troubleshooting quick index

| Symptom | First moves |
| --- | --- |
| Dev client stuck on splash / "Unable to resolve" | Metro not reachable: check the host setting in the dev menu (step 4), `ss -tlnp \| grep 8081`, LAN IP fallback |
| Metro unreachable at LAN IP too | Metro bound to loopback only or firewall: restart `expo start`, allow the port, try `127.0.0.1` in native mode |
| RedBox but app runs | JS error — read it in Metro terminal; AX snapshot (F5) shows what the sim actually rendered |
| Fast Refresh not firing | Reload manually from dev menu; confirm no stale Metro on 8081 from another project (`ss -tlnp`) |
| Install fails: "executable is missing or not a Mach-O" | You dragged a folder without the real executable or an unzipped IPA payload — install the actual `.app` bundle (see TROUBLESHOOTING.md) |
| First launch very slow | AOT translation catching up after install; wait, then relaunch (`simbox native aot` shows state) |
| Stale bundle after JS change | Metro cache: `npx expo start --clear` |