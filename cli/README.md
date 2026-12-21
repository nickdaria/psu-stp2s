# stp2s CLI

Keep the CommKit repositories `commkit`, `commkit-link-uart`, `commkit-hal-desktop`, `commkit-modbus` and `commkit-tp-modbus-rtu` alongside `psu-stp2s`.

Build with `cargo build --release --bin stp2s` from the parent workspace. Use `target/release/stp2s.exe` on Windows or `target/release/stp2s` on Unix. Run `stp2s help` or `stp2s help set` for usage.

## Discover and monitor

```sh
stp2s list
stp2s -p COM7 read capabilities
stp2s -p COM7 read
stp2s -p COM7 read measurements
stp2s -p COM7 read status
stp2s -p COM7 read settings
stp2s -p COM7 read extras
stp2s -p COM7 watch --interval-ms 500 --count 20 --csv > readings.csv
```

`list` enumerates serial ports without sending traffic. USB bridge descriptors cannot uniquely identify an STP2S. Supply `--port` explicitly for all other commands. The defaults are `--baud 9600 --unit 1 --timeout-ms 500` with 8N1. Unit 248–250 is a vendor extension. Use `read extras` to query V25 power registers and the stored address. Some firmware may reject these reads.

## Configure and control

Setpoints and protection thresholds take decimal V or A. Choose values appropriate to the attached load. The following example leaves output off.

```sh
stp2s -p COM7 output off
stp2s -p COM7 set voltage 3.30
stp2s -p COM7 set current 0.250
stp2s -p COM7 set ovp 3.60
stp2s -p COM7 set ocp 0.300
stp2s -p COM7 switch ovp on
stp2s -p COM7 switch ocp on
stp2s -p COM7 read settings
```

Use `output` to query terminal state and `output on` to energize the terminals. Disconnecting or exiting does not switch off the output. Use `switch NAME [on|off]` with `lock`, `beep`, `ovp`, `ocp`, `opp` or `normally-open`. Omitting the state reads the switch.

## Advanced operations

| Command after the port options | Effect |
|---|---|
| `address` | Read the stored unit ID |
| `address 2 --confirm` | Change the supply's ID. Use `--unit 2` subsequently |
| `read-register 0x10 4` | Read four words, printed in hexadecimal and decimal |
| `write-register ADDRESS VALUE --confirm` | Write one decimal or hexadecimal word with no device-level checks |
| `set-opp-raw VALUE --confirm` | Experimental decimal 32-bit threshold, written in two steps with readback |

Read the [write precautions](../PROTOCOL.md#write-precautions) before changing addresses or raw protection settings. The CLI never automatically retries writes.
