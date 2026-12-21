use crate::registers as reg;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Switch {
    Output = reg::OUTPUT,
    Lock = reg::LOCK,
    Beep = reg::BEEP,
    NormallyOpen = reg::NORMALLY_OPEN,
    Ovp = reg::OVP,
    Ocp = reg::OCP,
    Opp = reg::OPP,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Regulation {
    Off,
    ConstantVoltage,
    ConstantCurrent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub output: bool,
    pub flags: u16,
    pub temperature_raw: u16,
    pub auxiliary_raw: u16,
}
impl Status {
    pub fn locked(self) -> bool {
        self.flags & 1 != 0
    }
    pub fn beep(self) -> bool {
        self.flags & 2 != 0
    }
    pub fn ovp(self) -> bool {
        self.flags & 4 != 0
    }
    pub fn ocp(self) -> bool {
        self.flags & 8 != 0
    }
    pub fn opp(self) -> bool {
        self.flags & 16 != 0
    }
    pub fn otp(self) -> bool {
        self.flags & 32 != 0
    }
    pub fn normally_open(self) -> bool {
        self.flags & 128 != 0
    }
    /// Bit polarity inferred from the V20 display.
    pub fn regulation(self) -> Regulation {
        if !self.output {
            Regulation::Off
        } else if self.flags & 64 != 0 {
            Regulation::ConstantCurrent
        } else {
            Regulation::ConstantVoltage
        }
    }
    /// Reproduce the V20 negative-temperature sign and magnitude conversion.
    pub fn temperature_c(self) -> i16 {
        if self.temperature_raw & 0x8000 != 0 {
            -((self.temperature_raw & 0xfff) as i16)
        } else {
            self.temperature_raw as i16
        }
    }
    pub fn auxiliary_mv(self) -> u32 {
        u32::from(self.auxiliary_raw & 0xff) * 100
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Precision {
    pub voltage: u8,
    pub current: u8,
    pub power: u8,
}
impl Precision {
    pub fn decode(word: u16) -> Option<Self> {
        let voltage = ((word >> 8) & 15) as u8;
        let current = ((word >> 4) & 15) as u8;
        let power = (word & 15) as u8;
        (voltage <= 3 && current <= 3).then_some(Self {
            voltage,
            current,
            power,
        })
    }
    pub(crate) fn factors(self) -> (u32, u32) {
        (
            1000 / 10u32.pow(self.voltage.into()),
            1000 / 10u32.pow(self.current.into()),
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capabilities {
    pub precision: Precision,
    pub max_voltage_mv: u32,
    pub max_current_ma: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measurements {
    pub voltage_mv: u32,
    pub current_ma: u32,
    /// V20 interprets this raw value as milliwatts. Confirm on other firmware.
    pub power_mw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub voltage_mv: u32,
    pub current_ma: u32,
    pub ovp_mv: u32,
    pub ocp_ma: u32,
    pub ovp_enabled: bool,
    pub ocp_enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub status: Status,
    pub measurements: Measurements,
    pub settings: Settings,
}

/// V25 vendor interpretation. Other Modbus devices can assign different meanings.
pub fn exception_message(code: u8) -> &'static str {
    match code {
        1 => "invalid function",
        2 => "invalid register address",
        3 => "invalid transfer length",
        4 => "frame error",
        5 => "value outside device range",
        _ => "unknown exception",
    }
}
