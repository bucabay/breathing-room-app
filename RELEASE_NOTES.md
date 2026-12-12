# Breathing Room 0.1.0-preview.3

**Preview build for testing and development. Not a production-ready release.**

## What's new

- **Capacity alerts before disk space runs out.** Breathing Room now watches
  free space in the background. Below 10 GB it sends a notification, shows an
  in-app banner, and opens the menu-bar Activity overlay when the main window is
  not focused. Below 2 GB the alert escalates. The disk alert links directly to
  the Space cleanup flow.
- **High-swap alerts with restart guidance.** When macOS swap usage or swap
  files reach 2 GB, the alert explains that macOS owns swap and recommends a
  restart. Breathing Room never deletes swap files. The alert becomes critical
  at 8 GB and stays quiet until the situation clears or escalates.
- **AI Care reuses manual cleanup approvals.** Manual cleanup and scheduled AI
  Care now send the same discovery request. Locations approved in manual cleanup
  are remembered for AI Care, and locations approved in AI Care are remembered
  for later runs. Accepting a location once is enough for scheduled care to
  clean it automatically next time.
- **Approved locations reappear in manual reviews.** Manual cleanup still asks
  for explicit approval every time, but it now reattaches previously approved
  locations that the fresh scan missed (for example a recreated workspace
  `node_modules` tree or build output). Each location is revalidated and
  re-measured before it appears.
- **More reliable approval matching.** The saved approval log is reconciled on
  every read, normalizes equivalent native validation rules, migrates older
  keys without duplicates, and keeps revoked approvals revoked.

## Download

- Universal installer for Apple Silicon and Intel Macs, macOS 13 or later.
- Free DMG installer; no separate app purchase.
- Apple Development signed, **not Developer ID signed or notarized**. macOS
  may block this build. We do not recommend disabling Gatekeeper or system-wide
  security protections.
- Verify the DMG against `SHA256SUMS.txt` before installing.
- Open the DMG, drag Breathing Room to Applications, eject the DMG, then launch
  the Applications copy. Run it from Applications so later in-app updates can
  replace the installed bundle rather than a read-only disk-image copy.

## What is included

- Storage views, app/process activity, CPU and memory monitoring.
- Reviewable local cleanup with explicit approval boundaries.
- Optional hosted AI Care at $5 USD/month or $50 USD/year. A subscription is not
  required for the local tools. AI requests may send questions and relevant tool
  results, including paths, to the configured hosted service.
- Apache-2.0 app source with a NOTICE and preserved Seal MIT attribution.
- Google, GitHub, and email sign-in. The website asks for a free account before
  starting its download; public GitHub downloads and in-app updates remain public.

## Known limitations

- Intended for testing and development; expect bugs. Back up important data and
  review every cleanup action before approving it.
- Python 3.10+ is required for disk inventory and legacy cleanup scripts; it is
  not bundled. Supported locations: `/opt/homebrew/bin/python3`,
  `/usr/local/bin/python3`, or `/usr/bin/python3`.
- In-app updates are configured with a pinned public key and HTTPS preview feed.
  Downloads, installation, and restart require your approval. Update signatures
  do not mean the app is Apple-notarized. This preview continues the existing
  feed; a real cross-version installation from `0.1.0-preview.2` still needs to
  be performed before claiming that upgrade path was validated.
- Capacity alerts run while Breathing Room is running, including in the menu
  bar. Quitting the app stops the background checks.
- Scheduled care requires the app to remain running, including in the menu bar.
  Busy or low-battery Macs may run later.
- The direct-distribution build is not App Sandbox restricted. macOS privacy
  permissions still apply; inaccessible locations can produce partial results.
- Build and automated tests were verified on the development Mac, not a separate
  clean-machine installation. No claim of clean-machine release validation.
- Both Mach-O architectures are included; Intel runtime behavior has not been
  tested on a physical Intel Mac.

Source is app-only; the website and hosted service implementation remain private.
