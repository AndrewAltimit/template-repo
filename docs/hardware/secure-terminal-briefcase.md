# Secure Terminal Briefcase

**Tamper-responsive hardware for a field terminal**

| | |
|---|---|
| **Document** | BRIEFCASE-2026-HW-002 |
| **Version** | 2.0 (December 2026) |
| **What it is** | Design and implementation record for a Raspberry Pi 5 in a hard case that challenges whoever opens it and wipes its data volume on failure |
| **Status** | Logic and cryptography implemented and unit tested. Service integration has open defects; not ready to protect real data |
| **Source code** | [`packages/tamper_briefcase/`](../../packages/tamper_briefcase/) (Rust, systemd, Bash) |
| **PDF source** | [`latex/secure-terminal-briefcase.tex`](./latex/secure-terminal-briefcase.tex) |

## Contents

- [Executive Summary](#executive-summary)
- [1. Implementation Status](#1-implementation-status)
- [2. System Overview](#2-system-overview)
- [3. Tamper Detection](#3-tamper-detection)
- [4. Disk Encryption and Wipe](#4-disk-encryption-and-wipe)
- [5. Recovery USB](#5-recovery-usb)
- [6. Hardware](#6-hardware)
- [7. Security Analysis](#7-security-analysis)
- [8. Deployment and Testing](#8-deployment-and-testing)
- [9. Planned Work](#9-planned-work)
- [References](#references)
- [Revision History](#revision-history)

## Executive Summary

The briefcase carries an agent terminal, a Raspberry Pi 5, through places its owner does not control. A Hall effect sensor watches the lid. If the lid opens while the system is armed, whoever opened it has 120 seconds and three attempts to give a password. Failure destroys the encryption header of the data volume and powers the machine off. A separate recovery USB, protected by hybrid classical and post-quantum cryptography, is meant to rebuild the device afterwards.

**The code is not yet deployable as shipped.** The state machine, wipe fallback chain, password hashing, and recovery cryptography are implemented and pass their unit tests. Running the shipped systemd units and wipe script in a container for this revision showed that the services do not start on a clean boot, that the password prompt has no terminal and so fails at once, and that the wipe can hang. [Section 1](#1-implementation-status) lists each defect and the change it needs.

**What the design protects, once those are fixed.** It shortens the time an unlocked terminal stays usable in the wrong hands, and it makes a later disclosure of the passphrase much less useful. LUKS2 encryption, not the wipe, is what protects a device that is powered off.

**What it does not protect against.** The volume stays unlocked during the 120-second challenge. An external magnet in a dark room defeats both sensors. The boot partition is unencrypted and unauthenticated. Overwriting a header on an SD card may leave an old copy in spare flash. A false alarm with nobody present ends in a wipe, so the data volume must never hold the only copy of anything.

## 1. Implementation Status

### 1.1 What Exists

Table 1 separates working code from code with known defects and from ideas. "Tested" means the workspace's unit tests, all 78 of which passed on December 22, 2026. No test covers the hardware loop, the unit files, or the shell scripts, and the continuous integration stage `tamper-full` leaves out the `tamper-sensor` crate.

**Table 1.** Status of each part of the system, December 2026

| Part | Status | Notes |
|---|---|---|
| Arming state machine, watchdog | Implemented, tested | `tamper-gate`; [Section 3.2](#32-what-the-gate-does) |
| Wipe fallback chain | Implemented, tested | Tested against a mock; blocks if the wipe unit hangs (D6) |
| Sensor decision logic | Implemented, tested | The hardware loop around it compiles only for `aarch64` and has no tests |
| Password setup and check | Implemented, tested | The prompt cannot run under systemd as shipped (D5) |
| Recovery key generation, wrapping, signing | Implemented, tested | `tamper-recovery`; [Section 5](#5-recovery-usb) |
| systemd units | Defective | Do not start on a clean boot (D1 to D4) |
| `wipe_drive.sh` | Defective | Can hang before power-off, or before the overwrite (D6) |
| `recovery_launcher.sh` | Incomplete | Leaves an empty root filesystem (D7) |
| USB port locking, root encryption, recovery USB assembly | Manual | No script in the repository does these |
| Network alerts, always-on sensor MCU, TPM binding, Bluetooth headset | Planned | [Section 9](#9-planned-work); no code |

### 1.2 Known Defects

The defects marked *run* in Table 2 were reproduced with the shipped units and scripts in a Debian 13 container running systemd, with a stub in place of the sensor daemon and loop devices in place of the SD card. Those marked *read* come from the source and have not been tried on a Pi.

> **Do not arm the briefcase over real data yet**
>
> Working around D1 to D4 without also fixing D5 is the dangerous combination. The system then arms normally, and the next lid opening authorizes a wipe about a tenth of a second later, with no chance to type a password.

**Table 2.** Open defects in the shipped package

| ID | Defect and effect | Change needed | Basis |
|---|---|---|---|
| **D1** | Both units list `/run/tamper` in `ReadWritePaths=`, but nothing creates it before the sandbox is built. Both fail with `226/NAMESPACE`; the gate's own `mkdir` runs too late | Create the directory with `tmpfiles.d` or `RuntimeDirectory=` | Run |
| **D2** | `tamper-sensor` is ordered after `multi-user.target`, which itself waits for the gate, which waits for the sensor. systemd breaks the cycle by dropping the gate's start job | Remove `After=multi-user.target` from the sensor unit | Run |
| **D3** | The gate asks for FIFO mode 0620, but the default umask of 0022 reduces it to 0600. The `tamper` user is refused, and the gate waits forever | Set the mode explicitly after `mkfifo`, or set `UMask=` | Run |
| **D4** | The sensor unit grants read-only access to `/dev/i2c-1` and `/dev/gpiomem`. The `rppal` library opens both read-write, and on a Pi 5 it uses `/dev/gpiomem0`, which is not listed | Grant `rw` on `/dev/i2c-1` and `/dev/gpiomem0` | Read |
| **D5** | The gate starts `tamper-challenge` without a controlling terminal, so the password read fails immediately. The gate counts that as a failed challenge and authorizes the wipe | Give the prompt a terminal (`StandardInput=tty` with `TTYPath=`) or another input path, and test it | Run |
| **D6** | `luksSuspend` blocks all I/O to the mapping. With the data volume mounted, the later `sync` hangs: the header is overwritten but the machine never powers off. With a root mapping named `root_crypt`, the script hung before the overwrite and the header survived. The gate waits on the unit, so its fallbacks never run | Overwrite the header first, do not suspend root, bound every step with a timeout, and power off without a filesystem sync | Run |
| **D7** | The recovery launcher writes the base image, then reformats the root partition as LUKS and creates an empty filesystem. Only `/etc/tamper` is restored, so the result cannot boot. The data partition gets LUKS but no filesystem | Copy the root filesystem into the encrypted volume, set up the initramfs, and format the data volume | Read |
| **D8** | A `config.toml` that omits a required field is rejected whole and defaults are used, with only a log warning. `max_challenge_attempts`, `password_hash_file`, `password_salt_file`, and `data_partition` are never read | Default each field separately; pass the settings to the programs that need them | Run |
| **D9** | The gate always starts DISARMED and arms only on a lid-closed *transition*. If the Pi boots, or the gate restarts, with the lid already shut, the case stays unmonitored until it is opened and closed again | Arm from the lid state reported in heartbeats | Read |

## 2. System Overview

### 2.1 Physical Layout

The magnet is the only component in the lid (Figure 1). Everything else sits in the base, with both sensors at the latch edge, where an opening lid first moves away and first lets in light.

```mermaid
flowchart TB
    subgraph Lid
        M["Neodymium magnet<br/>12 mm N52 disc"]
    end
    subgraph Base
        H["Hall sensor A3144<br/>primary, lid state"]
        L["Light sensor BH1750<br/>secondary, faces the seam"]
        P["Raspberry Pi 5<br/>SD card: LUKS2 root and data volumes"]
        B["USB-C power bank<br/>slides out of a foam cradle"]
    end
    U["Recovery USB<br/>store apart from the case"]
    M -. 5 mm gap .-> H
    H -- GPIO 4 --> P
    L -- "I2C, 0x23" --> P
    B -- 5 V --> P
```

**Figure 1.** Layout inside the case. The recovery USB is drawn outside the case because it should not travel with the terminal, and its private keys must be kept apart from both.

### 2.2 Three Services, Three Privilege Levels

The software is split so that the process that talks to hardware cannot touch disks, and the process that destroys data runs only when told to (Figure 2).

```mermaid
flowchart LR
    S["tamper-sensor.service<br/>user tamper<br/>reads both sensors every 250 ms"]
    G["tamper-gate.service<br/>root, restricted paths<br/>arming logic, watchdog, wipe authorization"]
    W["tamper-wipe.service<br/>root, one-shot<br/>runs wipe_drive.sh only if the trigger file exists"]
    C["tamper-challenge<br/>password prompt"]
    S -- "FIFO (JSON)" --> G
    G -- "trigger file, start" --> W
    G <-- "child process, exit code" --> C
```

**Figure 2.** Service chain. The FIFO is `/run/tamper/events`; the trigger file is `/run/tamper/wipe-authorized`. A failed challenge is the only path to `tamper-wipe.service`.

The split limits damage but does not make the sensor harmless. A faulty or compromised sensor daemon cannot start a wipe itself, but it can report an open lid, and a challenge nobody answers ends in a wipe. The gate runs as root with its full capability set. Its sandbox restricts file paths (`ProtectSystem=strict`, write access to `/run/tamper`, `/var/log`, and `/etc/tamper`), so it guards against mistakes more than against a compromised gate.

The five Rust crates are `tamper-common` (shared types and configuration), `tamper-sensor`, `tamper-gate`, `tamper-challenge`, and `tamper-recovery`. Two Bash scripts do the raw system work: `wipe_drive.sh` and `recovery_launcher.sh`.

## 3. Tamper Detection

### 3.1 Why Two Sensors

A light sensor alone cannot tell an open lid from a case carried under a lamp with a leaking seam. The Hall sensor therefore decides whether the lid is open, and the light sensor looks for the case the Hall sensor cannot see: a lid that is open while a second magnet keeps the Hall sensor satisfied. Table 3 gives the rules.

**Table 3.** What each combination of readings means. "Bright" is above `light_threshold_lux`, 5 lux by default

| Hall | Light | Event sent | Effect while armed |
|---|---|---|---|
| Closed | Dark | Heartbeat every 5 s | None |
| Closed | Bright | `LightAnomaly` on every poll | Counted; the tenth starts a challenge |
| Closed | Read fails | `lux: null`; no heartbeats after 8 failures in a row | Watchdog starts a challenge |
| Opens | Bright | `LidOpened`, confidence High | Immediate challenge |
| Opens | Dark or unknown | `LidOpened`, confidence Medium | Immediate challenge |

**The anomaly count is cumulative.** It resets when the system arms and when a challenge passes, not when the light goes away. At four polls a second, ten bright readings are 2.5 seconds of light in total over the whole armed period, however far apart. Seal the seam well and test it in sunlight.

**A dead light sensor fails closed.** A failed read is never reported as darkness. After eight failures in a row (two seconds) the daemon stops sending heartbeats, and the gate's 15-second watchdog then starts a challenge. A sensor that is merely covered still reads as dark and is not noticed.

### 3.2 What the Gate Does

The gate moves through five states (Figure 3). Arming takes 15 seconds with the lid shut, so the latch and contents can be adjusted. It completes on the first sensor event after the delay, usually a heartbeat, so expect 15 to 20 seconds in practice.

```mermaid
stateDiagram-v2
    [*] --> DISARMED
    DISARMED --> ARMING: lid closed
    ARMING --> DISARMED: lid opened
    ARMING --> ARMED: 15 s elapsed
    ARMED --> CHALLENGING: any trigger
    CHALLENGING --> DISARMED: correct password
    CHALLENGING --> WIPING: wrong, timeout, or error
    WIPING --> [*]
```

**Figure 3.** Gate state machine. Any error in running the challenge, including a missing password file, counts as failure.

Four triggers start a challenge from ARMED, and the reason is recorded in the trigger file: `lid_opened`, `light_anomalies`, `heartbeat_timeout` (no valid sensor event for 15 seconds), and `sensor_disconnected` (the FIFO closed). Malformed lines do not reset the watchdog.

After a failed challenge the gate never returns to monitoring. It writes the trigger file and starts `tamper-wipe.service`, trying each step up to three times. If the unit cannot be started it runs the script directly, and if that fails it forces a power-off so that the volume keys leave memory. It repeats the chain until the machine goes down. This covers steps that *fail*; it does not yet cover a wipe script that *hangs* (D6).

### 3.3 Event Format

Events are JSON objects, one per line. The types are `LidOpened`, `LidClosed`, `LightAnomaly`, and `Heartbeat`; confidence is `High`, `Medium`, or `Anomaly`.

```json
{"timestamp":"2026-12-05T14:30:00Z","event_type":"LidOpened","hall_state":"Open","lux":42.5,"confidence":"High"}
```

### 3.4 Password Challenge

`tamper-challenge setup` asks for a password of at least eight characters and stores a scrypt hash (N = 2<sup>17</sup>, r = 8, p = 1, 64-byte output) in `/etc/tamper/password.hash`, with the salt also in `/etc/tamper/salt`. Both files are created with mode 0600. The cost parameters match OWASP's first-choice scrypt setting, which needs 128 MiB per guess [[1]](#references). Run without arguments, the program allows three attempts and exits 0 on success. The limit of three is fixed in the program; the 120-second limit is enforced by the gate, which kills the prompt when time runs out.

### 3.5 Configuration

Both services read `/etc/tamper/config.toml` if it exists. Because of D8, the file must contain every field except `wipe_script`. Table 4 lists the settings that take effect.

**Table 4.** Settings that take effect, with defaults

| Setting | Default | Meaning |
|---|---|---|
| `hall_gpio_pin` | 4 | BCM pin number |
| `i2c_bus`, `bh1750_i2c_addr` | 1, 0x23 | Light sensor address |
| `light_threshold_lux` | 5.0 | Above this counts as bright |
| `poll_interval_ms` | 250 | Sensor polling period |
| `arming_delay_secs` | 15 | Lid-shut time before arming |
| `anomaly_escalation_count` | 10 | Bright readings before a challenge |
| `heartbeat_interval_secs` | 5 | Heartbeat period |
| `heartbeat_timeout_secs` | 15 | Watchdog limit |
| `challenge_timeout_secs` | 120 | Challenge limit; the prompt text always says 120 |
| `event_fifo` | `/run/tamper/events` | Sensor-to-gate FIFO |
| `challenge_binary` | `/usr/local/bin/tamper-challenge` | Prompt program |
| `wipe_script` | `/usr/local/bin/wipe_drive.sh` | Used only by the direct fallback |

Leave `wipe_trigger_file` at `/run/tamper/wipe-authorized`. The path is also fixed in the wipe unit and script, so changing it stops the wipe from running.

## 4. Disk Encryption and Wipe

### 4.1 Volumes and Secrets

The scripts expect three partitions on `/dev/mmcblk0`: an unencrypted boot partition, a LUKS2 root (`p2`), and a LUKS2 data volume (`p3`), which is the only wipe target. Current Raspberry Pi OS images use a 512 MB boot partition [[2]](#references); the design gives root 8 GB and data the rest. Nothing in the repository creates this layout. Root cannot be encrypted while the Pi runs from it, so prepare the card on another machine. Table 5 lists the secrets involved.

```bash
# Data volume. The mapping must be called data_crypt: the wipe script looks for that name.
sudo cryptsetup luksFormat --type luks2 --cipher aes-xts-plain64 \
    --key-size 512 --hash sha512 --iter-time 5000 /dev/mmcblk0p3
sudo cryptsetup open /dev/mmcblk0p3 data_crypt
sudo mkfs.ext4 -L SECURE_DATA /dev/mapper/data_crypt
```

**Table 5.** The three secrets on the device

| Secret | Protects | Where it is held | Backup |
|---|---|---|---|
| Root passphrase | `/dev/mmcblk0p2` | Typed at boot | Paper, and wrapped on the recovery USB |
| Data passphrase | `/dev/mmcblk0p3` | Typed after boot | Paper, and wrapped on the recovery USB |
| Tamper password | The lid challenge | scrypt hash in `/etc/tamper` | None; choose a new one with `tamper-challenge setup` |

Do not put a root keyfile in the initramfs to avoid typing. The initramfs is on the unencrypted partition, so anyone holding the card could read the key.

### 4.2 Wipe Sequence

`wipe_drive.sh` refuses to run without the trigger file, then works through the phases in Table 6. It is meant to finish in seconds, because destroying the header makes the rest of the volume unreadable without touching it.

**Table 6.** What each wipe phase does and what it leaves

| Phase | Action | What it achieves |
|---|---|---|
| 0 | `luksSuspend` on `data_crypt`, then try to unmount and close it; also suspend `root_crypt` if present | Removes the volume key from kernel memory. The passphrase still opens the volume. Cached plaintext may remain [[3]](#references) |
| 1 | Overwrite the first 16 MB of `p3` with random data | Destroys the LUKS2 header and key slots; the passphrase no longer works |
| 2 | Overwrite the next 256 MB | Extra margin; no use without phase 1 |
| 3 | `sync`, delete the trigger file | Forces writes to the card. This is where the script hangs if the volume was mounted (D6) |
| 4 | `systemctl poweroff --force --force` | Clears remaining memory |

**Flash weakens the overwrite.** The `cryptsetup` FAQ warns that wear leveling can leave old headers and key slots in spare blocks, and calls fast erase by overwriting the header insecure on such devices [[4]](#references). An SD card has the same problem. An attacker with chip-level tools *and* the passphrase might still recover the data, so physical destruction is the only certain erase. Any header backup also defeats the wipe.

## 5. Recovery USB

### 5.1 What Post-Quantum Cryptography Adds

The disks do not need it: AES-256 has a wide margin against known quantum attacks. Public-key wrapping does. Someone who copies the recovery USB today could keep it until X25519 can be broken, and then unwrap the recovery secret. The hybrid scheme forces them to break X25519 *and* ML-KEM-1024.

The hybrid also hedges against surprises other than quantum computers. In December 2026 Anthropic and OpenAI reported weaknesses in the mathematics behind some cryptography, without naming the algorithms, and said NIST's post-quantum standards are not affected [[5]](#references). NIST also remains confident in those standards and plans a faster deprecation timeline for quantum-vulnerable ones [[6]](#references). Nothing public says X25519 is broken.

**In the current workflow the public-key layer is mostly preparation.** One `generate` run creates both sides of the key exchange, and the recovery secret is stored offline beside the private keys. That secret alone would be enough to recover. Public-key wrapping will earn its place when the tool can refresh a USB from the public keys, without the offline media present. It cannot do that yet.

### 5.2 Contents and Keys

Everything derives from one random recovery secret (Figure 4, Table 7).

```text
Partition 1 (512 MB, FAT32, unencrypted)
  recovery_public.json      public keys, salts, nonce, KEM ciphertext, format version
  wrapped_secret.bin        hybrid-wrapped recovery secret
Partition 2 (rest, LUKS2)
  base_image.img.zst        compressed OS image
  base_image.img.zst.sig    ML-DSA-87 signature
  device_secrets.json.enc   root and data passphrases, AES-256-GCM
  tamper_config/            copy of /etc/tamper
Offline media, never on the USB
  recovery_private.json     X25519, ML-KEM-1024, and ML-DSA-87 private keys
  recovery_secret.hex       the recovery secret itself
  USB passphrase            written down when generate prints it
```

```mermaid
flowchart LR
    R["Recovery secret<br/>64 random bytes"]
    R -- HKDF --> U["USB passphrase<br/>printed as 128 hex digits"] --> P["Opens USB partition 2 (LUKS2)"]
    R -- HKDF --> D["Device-secrets key<br/>AES-256"] --> S["Decrypts the root and data passphrases"]
    R -- "encrypted as" --> W["wrapped_secret.bin<br/>AES-256-GCM"]
    X["X25519 shared secret"] --> K["Wrapping key<br/>HKDF-SHA512"]
    M["ML-KEM-1024 shared secret"] --> K
    K -- encrypts --> W
```

**Figure 4.** How the recovery secret is used and protected. The wrapping key depends on both shared secrets, so breaking one scheme is not enough.

**Table 7.** Algorithms as implemented in `tamper-recovery`

| Purpose | Algorithm | Details |
|---|---|---|
| Classical key exchange | X25519 | Static recipient key, ephemeral sender key |
| Post-quantum KEM | ML-KEM-1024 | FIPS 203 [[7]](#references) |
| Combiner (format v2) | HKDF-SHA512 | Random salt; input is a domain label, the ML-KEM secret, the X25519 secret, and the X25519 ephemeral and recipient public keys |
| Key derivation | HKDF-SHA512 | Separate salts; info strings `briefcase-recovery-usb-luks` and `briefcase-recovery-device-secrets` |
| Encryption | AES-256-GCM | 12-byte nonce, 16-byte tag; the wrap also authenticates a version label |
| Image signature | ML-DSA-87 | FIPS 204 [[8]](#references); signs a domain label plus the image's SHA-512; the file starts with `BCSIGv2` |

The combiner is modeled on X-Wing [[9]](#references), which uses ML-KEM-768 and SHA3-256. The substitutions made here follow the same structure but have no published security proof of their own. The `ml-kem` and `ml-dsa` crates also state that they have never been independently audited.

### 5.3 Commands

Run `generate` and `sign` on an air-gapped workstation. `generate` prompts for both passphrases. The `--root-passphrase` and `--data-passphrase` options also exist, but they expose the values in the process list and shell history.

```bash
tamper-recovery generate --output-dir ./recovery_keys
tamper-recovery sign --image base_image.img.zst \
    --private-key-file ./recovery_keys/private/recovery_private.json \
    --output base_image.img.zst.sig

# In the recovery environment
tamper-recovery verify --image base_image.img.zst --signature base_image.img.zst.sig \
    --public-meta-file recovery_public.json
tamper-recovery unwrap --private-key-file /media/token/recovery_private.json \
    --public-meta-file /mnt/recovery_meta/recovery_public.json \
    --wrapped-secret-file /mnt/recovery_meta/wrapped_secret.bin \
    --encrypted-secrets-file /mnt/recovery/device_secrets.json.enc
```

`generate` writes three folders: `public/` for partition 1, `encrypted/` for partition 2, and `private/` for offline storage. It refuses to overwrite existing private files. `unwrap` writes the device passphrases in plain text to `/tmp/.device_secrets.json` unless `--output` says otherwise.

**Protect the offline media.** `recovery_private.json` and `recovery_secret.hex` are not encrypted (mode 0600 only). Whoever reads them can unwrap the recovery secret and sign images. Keep them on an encrypted, air-gapped token. The USB passphrase is shown once; no command derives it again.

**Check the signing key.** `verify` takes the public key from the unencrypted partition of the same USB, so on its own it does not prove who signed the image. Keep an offline copy of `recovery_public.json` and compare the two before trusting the result.

### 5.4 Recovery Procedure

`recovery_launcher.sh` runs as root from a live system with `tamper-recovery` installed in `/usr/local/bin`. It assumes the USB is `/dev/sda` and the card `/dev/mmcblk0`, and it works in this order:

1. Mount partition 1 read-only, ask for the USB passphrase, and open partition 2.
2. Verify the image signature. Stop on failure.
3. Ask for the path to `recovery_private.json` and unwrap the device passphrases, or continue without them if you agree.
4. Require the word `REIMAGE`, then write the image to the card.
5. Format `p2` and `p3` as LUKS2 with the recovered passphrases and restore `/etc/tamper`.
6. Shred the plaintext passphrase file and close everything.

Step 5 erases the operating system that step 4 has just written (D7). Until that is fixed, use the launcher only as a reference: verify and unwrap with the commands above, then rebuild the encrypted card by hand. If a step fails partway, delete `/tmp/.device_secrets.json` yourself. A Pi 5 on a 3 A supply disables USB boot by default, so recover from a 5 A supply or press the power button once at the failed boot [[10]](#references).

### 5.5 Older Media

`generate` writes wrap format v2. `unwrap` still reads v1, which hashed the two shared secrets with SHA-512 and did not bind the key-exchange transcript, but only if `recovery_public.json` says `"version": 1`, and it logs a warning. Unknown or missing versions are rejected, and relabeling a v2 bundle as v1 fails authentication. `verify` also accepts older bare signatures over the raw image, but it must load the whole image into memory to do so. Regenerate and re-sign old media when convenient.

## 6. Hardware

### 6.1 Bill of Materials

Parts cost about $300 to $400 (Table 8). Memory shortages raised the 4 GB Pi 5 to $85 in February 2026 [[11]](#references), so check current prices.

**Table 8.** Parts and estimated cost in US dollars. The Pi price is the February 2026 list price; the rest are estimates from early 2026

| Part | Choice | Cost |
|---|---|---|
| Computer | Raspberry Pi 5, 4 GB or more | 85 |
| Storage | High-endurance microSD, 128 GB (Samsung PRO Endurance) | 20 |
| Case | Pelican 1490 | 100-150 |
| Power | USB-C power bank, 10,000 mAh or more; 15 cm right-angle USB-C cable | 30-40 |
| Lid sensor | A3144 Hall effect switch, 10 kohm resistor, 12 mm N52 disc magnet | 3-5 |
| Light sensor | BH1750 breakout board | 3-5 |
| Recovery media | Encrypted USB drive or portable SSD, 32 GB or more | 50-80 |
| Mounting | Brass standoffs, M2.5 screws, foam, weatherstripping | 10-15 |

### 6.2 Wiring

**Power the A3144 from 5 V, not 3.3 V.** Earlier versions of this document put it on the 3.3 V rail. The datasheet specifies 4.5 to 24 V [[12]](#references). Its output is an open collector, so pulling it up to 3.3 V keeps the GPIO pin within its limits. The pull-up must never go to 5 V (Table 9).

**Table 9.** Sensor connections to the 40-pin header

| Sensor | Pin | Pi header | Notes |
|---|---|---|---|
| A3144 | VCC | Pin 2 (5 V) | Outside its specification at 3.3 V |
|  | GND | Pin 9 |  |
|  | OUT | Pin 7 (GPIO 4) | 10 kohm pull-up to pin 1 (3.3 V). Low means magnet present, lid closed |
| BH1750 | VCC | Pin 1 (3.3 V) |  |
|  | GND | Pin 6 |  |
|  | SDA, SCL | Pins 3 and 5 | I2C bus 1 |
|  | ADDR | GND | Sets address 0x23 |

The A3144 is a unipolar switch, not a latch: only one pole of the magnet operates it, so check which way up the disc goes before gluing. The part was discontinued in 2005 and the manufacturer names the A1104 as its replacement [[12]](#references). Parts sold as A3144 today are old stock or copies, so bench-test each one.

### 6.3 Mounting

**Keep the magnet gap at about 5 mm.** The A3144 may need up to 350 gauss to switch at room temperature and 450 across its temperature range [[12]](#references). A 12 mm by 3 mm N52 disc gives by calculation roughly 1,150 gauss at 5 mm but only about 370 at 10 mm, so a 10 mm gap may not work with every part. Fix both pieces with putty, test, mark, and then use epoxy.

**Seal the seam** with foam weatherstripping and aim for under 1 lux with the lid shut in bright light. Because anomalies accumulate, a small leak becomes a wipe on a long trip.

**Power and heat.** A 10,000 mAh bank holds about 37 Wh. Assuming 85% conversion efficiency and an average load of 5 to 8 W, that is roughly 4 to 6 hours; this is an estimate, not a measurement. Give the cable strain relief, because losing power also ends monitoring. The case is sealed, so limit sustained load or add a fan path that does not leak light.

## 7. Security Analysis

Table 10 assumes the defects in [Section 1.2](#12-known-defects) are fixed. The last column is what remains even then.

**Table 10.** Threats, responses, and what remains

| Threat | What the design does | What remains |
|---|---|---|
| Theft while powered off | LUKS2 on root and data | Strength of the passphrases. No wipe can run |
| Lid opened while armed | Challenge, then wipe | The system stays running and unlocked for up to 120 seconds, with its ports exposed |
| Card or power pulled during the challenge | Encryption at rest; lost power also clears the keys | The header survives, so a passphrase learned later still opens the data |
| Magnet held outside the case | Light sensor counts bright readings | Opening the case in the dark with a second magnet defeats both sensors |
| Case cut or drilled | Light, if any gets in | No mesh, pressure, or motion sensor |
| Sensor unplugged or daemon killed | Watchdog or closed FIFO starts a challenge | Root can stop the gate itself. A covered light sensor is not noticed |
| Power bank drained or removed | None; the Pi stops | Safe for data at rest, but nothing records the opening. After a reboot see D9 |
| Boot partition modified | None | A changed initramfs can capture the root passphrase. Needs signed boot or a TPM |
| Keys read from memory (cold boot, DMA) | Volume key dropped at wipe | Keys are in memory whenever the volumes are open. Encrypted swap does not help |
| Malicious USB device | None implemented | Restrict ports by hand, for example with `usbguard`, and allow only known devices |
| Recovery USB stolen | LUKS2 plus hybrid wrapping; private keys kept elsewhere | Loss of the offline media breaks everything |
| Password observed | Not addressed | Shield the entry; a small display is easier to hide than HDMI |
| False alarm, nobody present | Trigger file guards against accidental starts | The challenge times out and the data is destroyed |

Three conclusions follow. First, shut the terminal down before any handover or crossing where it might be taken: at-rest encryption is stronger than any response to opening. Second, treat the data volume as disposable and synchronize it elsewhere. Third, a remote network attacker is outside this design entirely; the companion containment framework [[13]](#references) covers that side.

## 8. Deployment and Testing

### 8.1 Installation

Build on the Pi so that the binaries land where the setup script looks for them. If you cross-compile for `aarch64-unknown-linux-gnu`, copy them into `target/release/` first. Enable I2C beforehand in `raspi-config`, under Interface Options.

```bash
cd packages/tamper_briefcase
cargo build --release
./deploy/setup.sh
```

`setup.sh` creates the `tamper` user and adds it to the `i2c` and `gpio` groups, stops if I2C is off, installs `cryptsetup`, `zstd`, and `i2c-tools`, scans for the light sensor, copies the binaries and `wipe_drive.sh` to `/usr/local/bin`, sets the tamper password if none exists, and installs, enables, and starts the services. It does not enable I2C, create LUKS volumes, build the recovery USB, or fix the defects in [Section 1.2](#12-known-defects).

### 8.2 Acceptance Tests

Before tests 1 to 5 in Table 11, replace `/usr/local/bin/wipe_drive.sh` with a script that only logs. The `wipe_script` setting is not enough, because the wipe unit uses the fixed path. Use a disposable card for tests 6 and 7.

**Table 11.** Tests to pass before the case carries real data

| No. | Test | Expected result |
|---|---|---|
| 1 | Cold boot | Both services active, FIFO writable by `tamper`, no ordering-cycle message in the journal |
| 2 | Arming | Close the lid: ARMING, then ARMED within 15 to 20 seconds. Reopen early: DISARMED |
| 3 | Challenge | Prompt appears on the intended screen. Correct password: DISARMED. Three wrong, or 120 seconds: trigger file written and stub called |
| 4 | Sensor loss | Unplug the light sensor while armed: challenge in under 20 seconds. Kill the daemon: immediate challenge |
| 5 | Bypass | Hold a second magnet in place and open the lid in light: `LIGHT_ANOMALY` logged, challenge on the tenth |
| 6 | Wipe, data mounted | `cryptsetup isLuks` fails afterwards *and* the machine powers off without help |
| 7 | Recovery | The rebuilt card boots, unlocks with the recovered passphrases, and passes test 1 |

As shipped, every test fails because the services do not start. Tests 3, 6, and 7 also have their own defects.

## 9. Planned Work

Nothing in this section is implemented. Closing the defects in [Section 1.2](#12-known-defects) comes first. After that, the additions that address the largest remaining gaps are:

- **Suspend the data volume when the challenge starts**, and resume it only on success.
- **Always-on microcontroller** (ATtiny85 or RP2040) that sounds an alarm if the case opens while the Pi is off.
- **TPM 2.0 module**, to tie the LUKS keys to this board and its boot state.
- **Motion sensor** (MPU6050), as a third signal that neither a magnet nor darkness defeats.
- **Alert on tamper** by Signal, Telegram, or webhook before the countdown starts.

The next feature planned is a **Bluetooth headset** that can be disconnected by voice command. Pairing it again would require opening the case, passing the challenge, and disarming the wipe, so that nobody can quietly attach another device. Further ideas are a dead man's switch that wipes after missed check-ins, a decoy volume, GPS geofencing, and a copper-mesh lining against radio attacks.

## References

Web sources were checked on December 22, 2026.

1. OWASP, *Password Storage Cheat Sheet*. <https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html>
2. Raspberry Pi, `pi-gen` image builder, `export-image/prerun.sh`. <https://github.com/RPi-Distro/pi-gen/blob/master/export-image/prerun.sh>
3. *cryptsetup-luksSuspend(8)* manual page. <https://man7.org/linux/man-pages/man8/cryptsetup-luksSuspend.8.html>
4. *Cryptsetup FAQ*, items 5.4 and 5.19. <https://gitlab.com/cryptsetup/cryptsetup/-/blob/main/FAQ.md>
5. Anthropic, joint statement with OpenAI on cryptography, December 5, 2026. <https://www.anthropic.com/news/joint-statement-cryptography>
6. NIST, statement on the implications of recent research for cryptographic security, December 3, 2026. <https://www.nist.gov/pqc/nist-statement-implications-recent-research-cryptographic-security>
7. NIST, FIPS 203, *Module-Lattice-Based Key-Encapsulation Mechanism Standard*, August 13, 2024. <https://csrc.nist.gov/pubs/fips/203/final>
8. NIST, FIPS 204, *Module-Lattice-Based Digital Signature Standard*, August 13, 2024. <https://csrc.nist.gov/pubs/fips/204/final>
9. *X-Wing: general-purpose hybrid post-quantum KEM*, Internet-Draft 11, September 23, 2026. <https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/>
10. Raspberry Pi, computer hardware documentation. <https://www.raspberrypi.com/documentation/computers/raspberry-pi.html>
11. Raspberry Pi, *More memory-driven price rises*, February 2, 2026 (4 GB model up $15), <https://www.raspberrypi.com/news/more-memory-driven-price-rises/>; resulting $85 price reported by OMG! Ubuntu, <https://www.omgubuntu.co.uk/2026/02/raspberry-pi-annouce-more-price-rises>
12. Allegro MicroSystems, *A3141, A3142, A3143, and A3144* datasheet 27621.6B, marked discontinued October 31, 2005. <https://www.allegromicro.com/~/media/Files/Datasheets/A3141-2-3-4-Datasheet.ashx>
13. [AI Agent Containment & Infrastructure Security Framework](./ai-agent-containment-infrastructure-security-framework.md), companion document

## Revision History

| Version | Date | Changes |
|---|---|---|
| 2.0 | December 2026 | Checked against the code and, for the services and wipe script, by running them. Added implementation status, nine open defects, and residual risks. Corrected: A3144 supply voltage, type, and magnet gap; the claims that each wipe phase is sufficient alone, that a sensor bug cannot lead to a wipe, that encrypted swap mitigates cold boot, and that light anomalies must be consecutive; recovery order; which settings take effect. Removed the option of a root keyfile in the initramfs and the unimplemented recovery manifest |
| 1.0 | February 2026 | Initial release |
