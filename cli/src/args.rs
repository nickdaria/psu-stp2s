use clap::{Parser, Subcommand, ValueEnum};
use std::num::{NonZeroU32, NonZeroU64};

#[derive(Parser, Debug)]
#[command(
    name = "stp2s",
    version,
    about = "Monitor and control SKY TOPPOWER STP2S supplies",
    after_help = "Examples:\n  stp2s list\n  stp2s -p COM7 read\n  stp2s -p COM7 set voltage 3.30\n  stp2s -p COM7 output off"
)]
pub struct Args {
    /// Serial port, e.g. COM7 or /dev/ttyUSB0. Required except for list.
    #[arg(short, long, global = true)]
    pub port: Option<String>,
    /// Target unit. IDs 248–250 are a vendor extension.
    #[arg(short,long,global=true,default_value_t=1,value_parser=clap::value_parser!(u8).range(1..=250))]
    pub unit: u8,
    /// Host baud rate, 8N1.
    #[arg(short, long, global = true, default_value = "9600")]
    pub baud: NonZeroU32,
    /// Timeout per transmit or response phase, in milliseconds.
    #[arg(long, global = true, default_value = "500")]
    pub timeout_ms: NonZeroU32,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// List serial ports and USB information without probing devices.
    #[command(alias = "enumerate")]
    List,
    /// Read a snapshot or one group. V25 extras are opt-in.
    Read {
        #[arg(value_enum, default_value = "all")]
        group: Group,
    },
    /// Repeated measurements. Omit --count to continue until interrupted.
    Watch {
        #[arg(long, default_value = "1000")]
        interval_ms: NonZeroU32,
        #[arg(long)]
        count: Option<NonZeroU64>,
        /// Emit elapsed milliseconds and integer mV, mA and mW.
        #[arg(long)]
        csv: bool,
    },
    /// Set one value in volts or amps. Up to three decimal places.
    Set {
        #[arg(value_enum)]
        setting: Setting,
        #[arg(value_parser=milli)]
        value: u32,
    },
    /// Read or explicitly change the output terminals.
    Output {
        #[arg(value_enum)]
        state: Option<OnOff>,
    },
    /// Read or change a device switch.
    Switch {
        #[arg(value_enum)]
        name: Toggle,
        #[arg(value_enum)]
        state: Option<OnOff>,
    },
    /// Read the device address or change it persistently if supported.
    Address {
        #[arg(value_parser=clap::value_parser!(u8).range(1..=250),requires="confirm")]
        new_unit: Option<u8>,
        #[arg(long, requires = "new_unit")]
        confirm: bool,
    },
    /// Experimental non-atomic OPP threshold write. Output and OPP must be off.
    SetOppRaw {
        value: u32,
        #[arg(long,required=true,action=clap::ArgAction::SetTrue)]
        confirm: bool,
    },
    /// Read 1–4 words by wire address. Decimal or 0x-prefixed hex.
    ReadRegister {
        #[arg(value_parser=word)]
        address: u16,
        #[arg(default_value_t=1,value_parser=clap::value_parser!(u8).range(1..=4))]
        count: u8,
    },
    /// Write one raw word, bypassing unit conversion and rating checks.
    WriteRegister {
        #[arg(value_parser=word)]
        address: u16,
        #[arg(value_parser=word)]
        value: u16,
        #[arg(long,required=true,action=clap::ArgAction::SetTrue)]
        confirm: bool,
    },
}

#[derive(Clone, Copy, ValueEnum, Debug)]
pub enum Group {
    All,
    Measurements,
    Status,
    Settings,
    Capabilities,
    Extras,
}
#[derive(Clone, Copy, ValueEnum, Debug)]
pub enum Setting {
    Voltage,
    Current,
    Ovp,
    Ocp,
}
#[derive(Clone, Copy, ValueEnum, Debug)]
pub enum OnOff {
    On,
    Off,
}
#[derive(Clone, Copy, ValueEnum, Debug)]
pub enum Toggle {
    Lock,
    Beep,
    Ovp,
    Ocp,
    Opp,
    NormallyOpen,
}

fn word(input: &str) -> Result<u16, String> {
    let value = if let Some(hex) = input
        .strip_prefix("0x")
        .or_else(|| input.strip_prefix("0X"))
    {
        u16::from_str_radix(hex, 16)
    } else {
        input.parse()
    };
    value.map_err(|_| "expected a 16-bit decimal or 0x-prefixed word".into())
}
fn milli(input: &str) -> Result<u32, String> {
    let (whole, frac) = input.split_once('.').unwrap_or((input, ""));
    if whole.is_empty()
        || !whole
            .bytes()
            .chain(frac.bytes())
            .all(|b| b.is_ascii_digit())
        || frac.len() > 3
    {
        return Err("expected a nonnegative decimal with at most three places".into());
    }
    let fraction = frac.bytes().fold(0u32, |n, b| n * 10 + u32::from(b - b'0'))
        * 10u32.pow(3 - frac.len() as u32);
    whole
        .parse::<u32>()
        .ok()
        .and_then(|v| v.checked_mul(1000))
        .and_then(|v| v.checked_add(fraction))
        .ok_or_else(|| "value too large".into())
}
