# Contributing to omArke

Start with the [Linux build guide](OMARCHY.md). Open a focused pull request against main. Explain the problem, how to reproduce it and how you verified the change.

Run relevant tests before submitting. For example, the following checks the desktop palette and icon rendering.

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked -p arke-app -p arke-ui --lib -- omarchy_colors omarke_tests file_art::
```

For interface changes, include screenshots using sample data. Check light and dark themes, keyboard navigation and folder previews. Remove usernames, private filenames, mount addresses and credentials from logs and screenshots.

Enable the [automatic patch version and changelog hook](packaging/linux/README.md#versioning-and-release-notes) in each development clone before committing functional changes.
