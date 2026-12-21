# STP2S protocol

The STP2S uses Modbus RTU over USB serial. Factory defaults are **9600 baud, 8N1, unit 1**.

- `0x03` reads 1–4 consecutive 16-bit holding registers.
- `0x06` writes one register. The supply echoes the request on success.
- Register bytes and 32-bit word pairs are high-first. The CRC-16/MODBUS is low-byte first.

## V25 register map

Addresses are hexadecimal. Each row lists fields in wire order.

| Address | Access | Fields |
|---|---|---|
| `0001` | R/W | Output (0 off, 1 on) |
| `0002–0005` | R | Status, temperature, auxiliary voltage, decimal precision |
| `0010–0013` | R | Voltage, current, power (32-bit) |
| `0014–0017` | R | Maximum voltage, current and power (32-bit power) |
| `0020–0023` | R/W | Overvoltage, overcurrent and overpower thresholds (32-bit power) |
| `0030–0031` | R/W | Voltage setpoint, current limit |
| `0040–0045` | R/W | Panel lock, beeper, OVP, OCP, OPP, normally open mode |
| `9999` | R/W | Device address (1–250, including vendor IDs 248–250) |

**Status.** Bits 0–7 indicate lock, beep, OVP, OCP, OPP, overtemperature, CC/CV and normally open mode. Read the switches separately to check which protections are enabled.

**Scaling.** Register `0005` packs the voltage, current and power decimal counts into bits 11–8, 7–4 and 3–0. For voltage and current, divide the raw value by 10 raised to the corresponding count. The driver follows the V20 host in treating measured power as mW. Maximum power and OPP thresholds remain raw.

## Write precautions

- Raw writes bypass driver checks. A timeout can leave the outcome unknown. Check device state before retrying.
- The experimental OPP setter requires output and OPP off. It writes two words separately and verifies the pair. Firmware commit order is undocumented.
- Changing `--unit` selects a target. Writing `9999` changes the supply address. Reconnect at the new address.

The register map comes from the V25 protocol sheet. V20 display conversions have only been tested with simulated devices.
