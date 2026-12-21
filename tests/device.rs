use psu_stp2s::{Error, HoldingRegisters, Regulation, Stp2s, Switch, registers::*};

struct Supply {
    words: [u16; 70],
    writes: Vec<(u16, u16)>,
    reads: Vec<(u16, usize)>,
}
impl HoldingRegisters for Supply {
    type Error = ();
    fn read_holding_registers(&mut self, address: u16, buf: &mut [u16]) -> Result<(), ()> {
        self.reads.push((address, buf.len()));
        let a = address as usize;
        buf.copy_from_slice(&self.words[a..a + buf.len()]);
        Ok(())
    }
    fn write_single_register(&mut self, address: u16, value: u16) -> Result<(), ()> {
        self.writes.push((address, value));
        if let Some(w) = self.words.get_mut(address as usize) {
            *w = value
        }
        Ok(())
    }
}
fn device() -> Stp2s<Supply> {
    let mut words = [0; 70];
    words[1..6].copy_from_slice(&[1, 0xff, 0x8007, 130, 0x0233]);
    words[16..24].copy_from_slice(&[330, 111, 2, 3, 3200, 10200, 1, 2]);
    words[32..36].copy_from_slice(&[3840, 321, 3, 4]);
    words[48..50].copy_from_slice(&[500, 1234]);
    words[66] = 1;
    Stp2s::new(Supply {
        words,
        writes: vec![],
        reads: vec![],
    })
}
#[test]
fn snapshot_matches_panel() {
    let mut d = device();
    let s = d.snapshot().unwrap();
    assert_eq!(s.status.regulation(), Regulation::ConstantCurrent);
    assert_eq!(s.status.temperature_c(), -7);
    assert_eq!(s.status.auxiliary_mv(), 13000);
    assert!(s.status.locked() && s.status.beep() && s.status.otp() && s.status.normally_open());
    assert_eq!(s.measurements.voltage_mv, 3300);
    assert_eq!(s.measurements.current_ma, 111);
    assert_eq!(s.measurements.power_mw, 131075);
    assert_eq!(s.settings.voltage_mv, 5000);
    assert_eq!(s.settings.current_ma, 1234);
    assert_eq!(s.settings.ovp_mv, 38400);
    assert_eq!(s.settings.ocp_ma, 321);
    assert!(s.settings.ovp_enabled && !s.settings.ocp_enabled);
    assert_eq!(
        d.into_inner().reads,
        [(5, 1), (20, 2), (1, 4), (16, 4), (32, 2), (48, 2), (66, 2)]
    );
}
#[test]
fn exact_units_and_limits() {
    let mut d = device();
    assert_eq!(d.set_voltage_mv(3301), Err(Error::InexactValue));
    assert_eq!(d.set_voltage_mv(32010), Err(Error::OutOfRange));
    assert_eq!(d.set_current_ma(10201), Err(Error::OutOfRange));
    assert_eq!(d.set_address(0), Err(Error::InvalidAddress));
    assert_eq!(d.read_registers(0, &mut [0; 5]), Err(Error::InvalidRange));
    d.set_voltage_mv(3300).unwrap();
    d.set_current_ma(500).unwrap();
    d.set_ovp_mv(38400).unwrap();
    d.set_ocp_ma(800).unwrap();
    d.set_address(250).unwrap();
    assert_eq!(
        d.into_inner().writes,
        [(48, 330), (49, 500), (32, 3840), (33, 800), (ADDRESS, 250)]
    );
}
#[test]
fn switches_and_opp_guards() {
    let mut d = device();
    assert_eq!(d.max_power_raw(), Ok(65538));
    assert_eq!(d.opp_threshold_raw(), Ok(196612));
    assert_eq!(d.set_opp_threshold_raw(5), Err(Error::OutputOrOppEnabled));
    d.set_output(false).unwrap();
    for s in [
        Switch::Lock,
        Switch::Beep,
        Switch::Ovp,
        Switch::Ocp,
        Switch::NormallyOpen,
        Switch::Opp,
    ] {
        d.set_switch(s, true).unwrap();
        assert!(d.switch(s).unwrap());
    }
    assert_eq!(d.set_opp_threshold_raw(5), Err(Error::OutputOrOppEnabled));
    d.set_switch(Switch::Opp, false).unwrap();
    d.set_opp_threshold_raw(0x12345678).unwrap();
    assert_eq!(d.opp_threshold_raw(), Ok(0x12345678));
    assert_eq!(d.status().unwrap().regulation(), Regulation::Off);
}
#[test]
fn output_off_has_no_setup_reads() {
    let mut d = device();
    d.set_output(false).unwrap();
    let c = d.into_inner();
    assert!(c.reads.is_empty());
    assert_eq!(c.writes, [(1, 0)]);
}
