use crate::{
    Capabilities, HoldingRegisters, Measurements, Precision, Settings, Snapshot, Status, Switch,
    registers as reg,
};

#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    Bus(E),
    InvalidRange,
    InvalidAddress,
    InvalidSwitch(u16),
    UnsupportedPrecision(u16),
    OutOfRange,
    InexactValue,
    OutputOrOppEnabled,
    OppVerificationFailed,
    /// One or both writes might have reached the device. Inspect both words before reuse.
    OppWriteUncertain(E),
}

pub struct Stp2s<C> {
    client: C,
    caps: Option<Capabilities>,
}
fn combine(hi: u16, lo: u16) -> u32 {
    (u32::from(hi) << 16) | u32::from(lo)
}
fn flag<E>(value: u16) -> Result<bool, Error<E>> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Error::InvalidSwitch(value)),
    }
}

impl<C: HoldingRegisters> Stp2s<C> {
    /// Bind a unit-specific client without I/O. Even an output-off command
    /// remains usable if optional capability reads are unsupported.
    pub fn new(client: C) -> Self {
        Self { client, caps: None }
    }
    pub fn into_inner(self) -> C {
        self.client
    }
    pub fn read_registers(&mut self, address: u16, out: &mut [u16]) -> Result<(), Error<C::Error>> {
        if !(1..=4).contains(&out.len()) || address.checked_add((out.len() - 1) as u16).is_none() {
            return Err(Error::InvalidRange);
        }
        self.client
            .read_holding_registers(address, out)
            .map_err(Error::Bus)
    }
    fn read<const N: usize>(&mut self, address: u16) -> Result<[u16; N], Error<C::Error>> {
        let mut buf = [0; N];
        self.read_registers(address, &mut buf)?;
        Ok(buf)
    }
    pub fn read_register(&mut self, address: u16) -> Result<u16, Error<C::Error>> {
        Ok(self.read::<1>(address)?[0])
    }
    /// Raw single-word write. Bypasses all unit conversions and device limits.
    pub fn write_register(&mut self, address: u16, value: u16) -> Result<(), Error<C::Error>> {
        if address == reg::ADDRESS {
            self.caps = None;
        }
        self.client
            .write_single_register(address, value)
            .map_err(Error::Bus)
    }
    pub fn capabilities(&mut self) -> Result<Capabilities, Error<C::Error>> {
        if let Some(caps) = self.caps {
            return Ok(caps);
        }
        let word = self.read_register(reg::PRECISION)?;
        let precision = Precision::decode(word).ok_or(Error::UnsupportedPrecision(word))?;
        let (v, i) = precision.factors();
        let [mv, ma] = self.read(reg::MAX_VOLTAGE)?;
        let caps = Capabilities {
            precision,
            max_voltage_mv: u32::from(mv) * v,
            max_current_ma: u32::from(ma) * i,
        };
        self.caps = Some(caps);
        Ok(caps)
    }
    pub fn max_power_raw(&mut self) -> Result<u32, Error<C::Error>> {
        let [hi, lo] = self.read(reg::MAX_POWER)?;
        Ok(combine(hi, lo))
    }
    pub fn measurements(&mut self) -> Result<Measurements, Error<C::Error>> {
        let (v, i) = self.capabilities()?.precision.factors();
        let [u, a, hi, lo] = self.read(reg::VOLTAGE)?;
        Ok(Measurements {
            voltage_mv: u32::from(u) * v,
            current_ma: u32::from(a) * i,
            power_mw: combine(hi, lo),
        })
    }
    pub fn status(&mut self) -> Result<Status, Error<C::Error>> {
        let [output, flags, temperature_raw, auxiliary_raw] = self.read(reg::OUTPUT)?;
        Ok(Status {
            output: flag(output)?,
            flags,
            temperature_raw,
            auxiliary_raw,
        })
    }
    pub fn settings(&mut self) -> Result<Settings, Error<C::Error>> {
        let (v, i) = self.capabilities()?.precision.factors();
        let [ovp, ocp] = self.read(reg::OVP_THRESHOLD)?;
        let [voltage, current] = self.read(reg::VOLTAGE_SETPOINT)?;
        let [ovp_enabled, ocp_enabled] = self.read(reg::OVP)?;
        Ok(Settings {
            voltage_mv: u32::from(voltage) * v,
            current_ma: u32::from(current) * i,
            ovp_mv: u32::from(ovp) * v,
            ocp_ma: u32::from(ocp) * i,
            ovp_enabled: flag(ovp_enabled)?,
            ocp_enabled: flag(ocp_enabled)?,
        })
    }
    /// Five separate read transactions once capabilities are cached.
    pub fn snapshot(&mut self) -> Result<Snapshot, Error<C::Error>> {
        self.capabilities()?;
        Ok(Snapshot {
            status: self.status()?,
            measurements: self.measurements()?,
            settings: self.settings()?,
        })
    }
    pub fn switch(&mut self, switch: Switch) -> Result<bool, Error<C::Error>> {
        flag(self.read_register(switch as u16)?)
    }
    pub fn set_switch(&mut self, switch: Switch, on: bool) -> Result<(), Error<C::Error>> {
        self.write_register(switch as u16, u16::from(on))
    }
    pub fn set_output(&mut self, on: bool) -> Result<(), Error<C::Error>> {
        self.set_switch(Switch::Output, on)
    }

    fn scaled(&mut self, address: u16, value: u32) -> Result<(), Error<C::Error>> {
        let caps = self.capabilities()?;
        let (v, i) = caps.precision.factors();
        let factor = match address {
            reg::VOLTAGE_SETPOINT if value > caps.max_voltage_mv => return Err(Error::OutOfRange),
            reg::CURRENT_LIMIT if value > caps.max_current_ma => return Err(Error::OutOfRange),
            reg::VOLTAGE_SETPOINT | reg::OVP_THRESHOLD => v,
            _ => i,
        };
        if !value.is_multiple_of(factor) {
            return Err(Error::InexactValue);
        }
        let ticks = u16::try_from(value / factor).map_err(|_| Error::OutOfRange)?;
        self.write_register(address, ticks)
    }
    pub fn set_voltage_mv(&mut self, mv: u32) -> Result<(), Error<C::Error>> {
        self.scaled(reg::VOLTAGE_SETPOINT, mv)
    }
    pub fn set_current_ma(&mut self, ma: u32) -> Result<(), Error<C::Error>> {
        self.scaled(reg::CURRENT_LIMIT, ma)
    }
    pub fn set_ovp_mv(&mut self, mv: u32) -> Result<(), Error<C::Error>> {
        self.scaled(reg::OVP_THRESHOLD, mv)
    }
    pub fn set_ocp_ma(&mut self, ma: u32) -> Result<(), Error<C::Error>> {
        self.scaled(reg::OCP_THRESHOLD, ma)
    }
    pub fn opp_threshold_raw(&mut self) -> Result<u32, Error<C::Error>> {
        let [hi, lo] = self.read(reg::OPP_THRESHOLD)?;
        Ok(combine(hi, lo))
    }
    /// Experimental V25 operation. Non-atomic high then low writes, with readback.
    /// Both output and OPP must already be disabled. Neither is re-enabled here.
    pub fn set_opp_threshold_raw(&mut self, value: u32) -> Result<(), Error<C::Error>> {
        if self.switch(Switch::Output)? || self.switch(Switch::Opp)? {
            return Err(Error::OutputOrOppEnabled);
        }
        for (offset, word) in [(0, (value >> 16) as u16), (1, value as u16)] {
            self.client
                .write_single_register(reg::OPP_THRESHOLD + offset, word)
                .map_err(Error::OppWriteUncertain)?;
        }
        if self.opp_threshold_raw()? != value {
            return Err(Error::OppVerificationFailed);
        }
        Ok(())
    }
    pub fn address(&mut self) -> Result<u8, Error<C::Error>> {
        let id = self.read_register(reg::ADDRESS)?;
        if !(1..=250).contains(&id) {
            return Err(Error::InvalidAddress);
        }
        Ok(id as u8)
    }
    /// Reconnect at the new unit ID afterwards. The acknowledgement route
    /// is unspecified and a timeout can still mean the change took effect.
    pub fn set_address(&mut self, id: u8) -> Result<(), Error<C::Error>> {
        if !(1..=250).contains(&id) {
            return Err(Error::InvalidAddress);
        }
        self.write_register(reg::ADDRESS, u16::from(id))
    }
}
