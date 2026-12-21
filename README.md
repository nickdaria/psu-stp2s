# psu-stp2s

A `no_std` Rust driver and CLI for SKY TOPPOWER STP2S bench power supplies over USB serial (Modbus RTU).

## Rust

Pass a CommKit `HoldingRegisters` client to `Stp2s::new`. The driver uses millivolts and milliamps.

```rust
use psu_stp2s::{Error, HoldingRegisters, Measurements, Stp2s};

fn sample<C: HoldingRegisters>(client: C) -> Result<Measurements, Error<C::Error>> {
    Stp2s::new(client).measurements()
}
```

## CLI

Run from the workspace root. Replace `COM7` with your port. The CLI accepts volts and amps.

```sh
cargo run --bin stp2s -- list
cargo run --bin stp2s -- -p COM7 read
cargo run --bin stp2s -- -p COM7 output off
cargo run --bin stp2s -- -p COM7 set voltage 3.30
```

[CLI commands](cli/README.md) · [Protocol and register map](PROTOCOL.md)
