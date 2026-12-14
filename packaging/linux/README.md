# Arch package

First [build the application](../../OMARCHY.md) from the repository root using the default target directory. This PKGBUILD packages the two locally compiled binaries, the share manager, the icon helper, desktop entry, icons and notices. It does not download prebuilt executables.

From the repository root run

```sh
cd packaging/linux
makepkg -si
```

Run makepkg as your regular user. Pacman prompts for permission to install the package. Use `makepkg -fsi` to rebuild an existing package after recompiling. Return to the repository root for the optional launcher theme hook.
