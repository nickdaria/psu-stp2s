use crate::{
    args::*,
    serial::{self, BusError},
};
use anyhow::{Result, anyhow};
use psu_stp2s::{Error, HoldingRegisters, Measurements, Settings, Status, Stp2s, Switch};
use std::time::{Duration, Instant};

fn units(n: u32) -> String {
    format!("{}.{:03}", n / 1000, n % 1000)
}
fn on(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}
fn measurements(m: Measurements) {
    println!(
        "{} V  {} A  {} W",
        units(m.voltage_mv),
        units(m.current_ma),
        units(m.power_mw)
    );
}
fn status(s: Status) {
    println!(
        "Output {}  {:?}  {} °C  auxiliary {} V",
        on(s.output),
        s.regulation(),
        s.temperature_c(),
        units(s.auxiliary_mv())
    );
    println!(
        "Flags 0x{:04X}  LOCK={} BEEP={} OVP={} OCP={} OPP={} OTP={} NO={}",
        s.flags,
        on(s.locked()),
        on(s.beep()),
        on(s.ovp()),
        on(s.ocp()),
        on(s.opp()),
        on(s.otp()),
        on(s.normally_open())
    );
}
fn settings(s: Settings) {
    println!(
        "Setpoint {} V  current limit {} A",
        units(s.voltage_mv),
        units(s.current_ma)
    );
    println!(
        "OVP {} V ({})  OCP {} A ({})",
        units(s.ovp_mv),
        on(s.ovp_enabled),
        units(s.ocp_ma),
        on(s.ocp_enabled)
    );
}

pub fn run(args: Args) -> Result<()> {
    if matches!(args.command, Command::List) {
        return serial::list();
    }
    let mut device = Stp2s::new(serial::open(&args)?);
    execute(&mut device, &args.command).map_err(|error| explain(error, args.unit))
}

fn explain(error: Error<BusError>, unit: u8) -> anyhow::Error {
    use commkit_modbus::{Error::Protocol, ResponseError::Exception};
    match error {
        Error::Bus(Protocol(Exception(code))) => {
            let message = psu_stp2s::exception_message(code);
            anyhow!("device exception 0x{code:02X} ({message})")
        }
        Error::Bus(e) => anyhow!(
            "communication failed on unit {unit} ({e:?}). If writing, check the device state before retrying."
        ),
        Error::InexactValue => anyhow!("value cannot be represented at the supply's resolution"),
        Error::OutOfRange => anyhow!("value exceeds the rating or register range"),
        Error::OutputOrOppEnabled => anyhow!("OPP threshold requires both OPP and output off"),
        Error::OppWriteUncertain(e) => anyhow!(
            "OPP write interrupted ({e:?}). Check both threshold words before enabling output."
        ),
        Error::OppVerificationFailed => {
            anyhow!("OPP readback mismatch. Check both threshold words before enabling output.")
        }
        other => anyhow!("device error {other:?}"),
    }
}

fn change<C: HoldingRegisters>(
    device: &mut Stp2s<C>,
    switch: Switch,
    state: Option<OnOff>,
) -> Result<(), Error<C::Error>> {
    if let Some(state) = state {
        device.set_switch(switch, matches!(state, OnOff::On))?;
        println!("{switch:?} {state:?} acknowledged");
    } else {
        println!("{switch:?} {}", on(device.switch(switch)?))
    }
    Ok(())
}

pub fn execute<C: HoldingRegisters<Error = BusError>>(
    psu: &mut Stp2s<C>,
    command: &Command,
) -> Result<(), Error<BusError>> {
    match *command {
        Command::List => unreachable!(),
        Command::Read { group } => match group {
            Group::All => {
                let snap = psu.snapshot()?;
                measurements(snap.measurements);
                status(snap.status);
                settings(snap.settings)
            }
            Group::Status => status(psu.status()?),
            Group::Settings => settings(psu.settings()?),
            Group::Measurements => measurements(psu.measurements()?),
            Group::Capabilities => {
                let c = psu.capabilities()?;
                println!(
                    "Maximum {} V  {} A",
                    units(c.max_voltage_mv),
                    units(c.max_current_ma)
                );
                println!(
                    "Decimals  V={} A={} W={}",
                    c.precision.voltage, c.precision.current, c.precision.power
                );
            }
            Group::Extras => {
                println!("Maximum power (raw) {}", psu.max_power_raw()?);
                println!("OPP threshold (raw) {}", psu.opp_threshold_raw()?);
                println!("OPP {}", on(psu.switch(Switch::Opp)?));
                println!("Device address {}", psu.address()?);
            }
        },
        Command::Watch {
            interval_ms,
            count,
            csv,
        } => {
            let interval = Duration::from_millis(u64::from(interval_ms.get()));
            let start = Instant::now();
            if csv {
                println!("elapsed_ms,voltage_mv,current_ma,power_mw")
            }
            for row in 1.. {
                let before = Instant::now();
                let m = psu.measurements()?;
                if csv {
                    println!(
                        "{},{},{},{}",
                        start.elapsed().as_millis(),
                        m.voltage_mv,
                        m.current_ma,
                        m.power_mw
                    )
                } else {
                    measurements(m)
                }
                if count.is_some_and(|n| row == n.get()) {
                    break;
                }
                std::thread::sleep(interval.saturating_sub(before.elapsed()));
            }
        }
        Command::Set { setting, value } => {
            match setting {
                Setting::Voltage => psu.set_voltage_mv(value)?,
                Setting::Current => psu.set_current_ma(value)?,
                Setting::Ovp => psu.set_ovp_mv(value)?,
                Setting::Ocp => psu.set_ocp_ma(value)?,
            }
            println!(
                "{setting:?} {} {} acknowledged",
                units(value),
                if matches!(setting, Setting::Voltage | Setting::Ovp) {
                    "V"
                } else {
                    "A"
                }
            );
        }
        Command::Output { state } => change(psu, Switch::Output, state)?,
        Command::Switch { name, state } => {
            let switch = match name {
                Toggle::Beep => Switch::Beep,
                Toggle::Lock => Switch::Lock,
                Toggle::Ovp => Switch::Ovp,
                Toggle::Ocp => Switch::Ocp,
                Toggle::Opp => Switch::Opp,
                Toggle::NormallyOpen => Switch::NormallyOpen,
            };
            change(psu, switch, state)?;
        }
        Command::Address { new_unit: None, .. } => println!("Device address {}", psu.address()?),
        Command::Address {
            new_unit: Some(id), ..
        } => {
            psu.set_address(id)?;
            println!("Address change acknowledged. Reconnect with --unit {id}.");
        }
        Command::SetOppRaw { value, .. } => {
            psu.set_opp_threshold_raw(value)?;
            println!("OPP threshold {value} (raw) verified");
        }
        Command::ReadRegister { address, count } => {
            let mut buf = [0; 4];
            let words = &mut buf[..usize::from(count)];
            psu.read_registers(address, words)?;
            for (i, v) in words.iter().enumerate() {
                println!("0x{:04X}  0x{v:04X}  {v}", address + i as u16)
            }
        }
        Command::WriteRegister { address, value, .. } => {
            psu.write_register(address, value)?;
            println!("0x{address:04X} = 0x{value:04X} acknowledged");
        }
    }
    Ok(())
}
