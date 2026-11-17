# Glide Passwords

The password manager of the [Glide desktop](https://github.com/Glide-Desktop):
a client of `glide-keychain` (from
[glide-auth](https://github.com/Glide-Desktop/glide-auth)) for local vaults,
Bitwarden / Vaultwarden accounts and KeePass files, with TOTP codes, Sends,
import and export, and a password check.

## Build

```sh
cargo build --release
```

The shared crates come from a tag of
[glide-libs](https://github.com/Glide-Desktop/glide-libs). To build against a
checkout of glide-libs next to this one, create `.cargo/config.toml` (ignored
by git):

```toml
[patch."https://github.com/Glide-Desktop/glide-libs"]
glide-app = { path = "../glide-libs/crates/glide-app" }
glide-config = { path = "../glide-libs/crates/glide-config" }
glide-ipc = { path = "../glide-libs/crates/glide-ipc" }
glide-sdk = { path = "../glide-libs/crates/glide-sdk" }
```

Split from the Glide monorepo with its history in November 2026.
